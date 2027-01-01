# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PV5-T01: Pivot's updates, over its Updates1 door, against a local release
server and a stand-in for `pkexec pivot-update-helper` (debug builds read
PIVOT_UPDATE_URL, PIVOT_UPDATE_HELPER, PIVOT_EDITION and PIVOT_VERSION)."""

import json
import os
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest
from gi.repository import Gio, GLib

from conftest import APP, BUS_NAME, PATH, has_owner, wait_until

UPDATES1 = "io.github.m_umair_khan_dev.pivot.Updates1"
DEB = "pivot_9.9.9-1~ubuntu26.10_amd64.deb"


class Releases:
    """GitHub's latest-release answer for Pivot 9.9.9, and how often asked."""

    def __init__(self):
        self.hits = 0
        releases = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                releases.hits += 1
                base = f"http://127.0.0.1:{self.server.server_port}"
                body = json.dumps({
                    "tag_name": "v9.9.9", "html_url": f"{base}/page", "draft": False, "prerelease": False,
                    "assets": [{"name": n, "browser_download_url": f"{base}/{n}"} for n in (DEB, "SHA256SUMS")],
                }).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *args):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_port}/latest"

    def close(self):
        self.server.shutdown()


@pytest.fixture
def releases():
    r = Releases()
    yield r
    r.close()


@pytest.fixture
def helper(home):
    """A stand-in for pkexec and the helper: notes each call; refuses, as
    pkexec does when the password is not given, while `refuse` exists."""
    log = home / "helper.log"
    script = home / "helper.sh"
    script.write_text(f"#!/bin/sh\necho \"$1\" >> {log}\n"
                      f"[ -e {home / 'refuse'} ] && exit 126\nexit 0\n")
    script.chmod(0o755)
    return script, log


def calls(log):
    return log.read_text().split() if log.exists() else []


@pytest.fixture
def start(bus, home, releases, helper):
    """Starts pivot-app --service with the stand-ins; `settings` is written
    to Pivot's settings file first."""
    procs = []

    def run(edition="ubuntu-26.10", version="0.1.0", settings=None):
        if settings is not None:
            (home / "config" / "pivot").mkdir(parents=True, exist_ok=True)
            (home / "config" / "pivot" / "settings.json").write_text(json.dumps(settings))
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen",
                   XDG_CONFIG_HOME=str(home / "config"), XDG_CACHE_HOME=str(home / "cache"),
                   PIVOT_UPDATE_URL=releases.url, PIVOT_UPDATE_HELPER=str(helper[0]),
                   PIVOT_EDITION=edition, PIVOT_VERSION=version)
        log = open(home / "pivot-app.log", "w")
        proc = subprocess.Popen([APP, "--service"], env=env, stdout=log, stderr=log)
        procs.append((proc, log))
        assert wait_until(lambda: has_owner(bus) or proc.poll() is not None), "pivot-app did not start"
        assert proc.poll() is None, (home / "pivot-app.log").read_text()
        return proc

    yield run
    for proc, log in procs:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(10)
        log.close()
    assert wait_until(lambda: not has_owner(bus), 10)


def call(bus, method, args=None, reply=None):
    result = bus.call_sync(BUS_NAME, PATH, UPDATES1, method, args,
                           GLib.VariantType(reply) if reply else None,
                           Gio.DBusCallFlags.NONE, 5000, None)
    return result.unpack() if result is not None else None


def state(bus):
    return json.loads(call(bus, "State", reply="(s)")[0])


def wait_state(bus, test, what):
    found = {}

    def check():
        found["s"] = state(bus)
        return test(found["s"])
    assert wait_until(check), f"{what}: {found.get('s')}"
    return found["s"]


def saved(home):
    path = home / "config" / "pivot" / "settings.json"
    return json.loads(path.read_text()) if path.exists() else {}


def test_PV5_01_tell_me_finds_the_update_and_installs_it_when_asked(bus, home, start, releases, helper):
    start()
    s = wait_state(bus, lambda s: s["stage"] == "available", "the update found at start")
    assert s["mode"] == "ask" and s["latest"] == "9.9.9" and s["current"] == "0.1.0" and s["canInstall"]
    assert calls(helper[1]) == [], "nothing installed without the person"
    assert saved(home)["update-last-check"] > 0
    call(bus, "Install")
    wait_state(bus, lambda s: s["stage"] == "installed", "the update installed")
    assert calls(helper[1]) == ["install"]


def test_PV5_02_install_automatically_asks_once_then_installs(bus, home, start, helper):
    start()
    wait_state(bus, lambda s: s["stage"] == "available", "the update found")
    assert call(bus, "SetMode", GLib.Variant("(s)", ("auto",)), "(b)") == (True,)
    wait_state(bus, lambda s: s["stage"] == "installed", "installed once allowed")
    assert calls(helper[1]) == ["enable", "install"]
    assert saved(home)["updates"] == "auto"
    # Taking it back removes the permission.
    call(bus, "SetMode", GLib.Variant("(s)", ("ask",)), "(b)")
    assert wait_until(lambda: calls(helper[1]) == ["enable", "install", "disable"])
    assert saved(home)["updates"] == "ask"


def test_PV5_03_a_refused_password_keeps_the_setting(bus, home, start, helper):
    (home / "refuse").touch()
    start()
    wait_state(bus, lambda s: s["stage"] == "available", "the update found")
    call(bus, "SetMode", GLib.Variant("(s)", ("auto",)), "(b)")
    s = wait_state(bus, lambda s: not s["asking"] and s["problem"] == "refused", "the refusal")
    assert s["mode"] == "ask" and s["stage"] == "available"
    assert calls(helper[1]) == ["enable"], "nothing installed"
    # Refused at Install too: the update stays on offer.
    call(bus, "Install")
    s = wait_state(bus, lambda s: s["stage"] == "available" and calls(helper[1]) == ["enable", "install"],
                   "the install refused")
    assert s["problem"] == "refused"


def test_PV5_04_dont_check_makes_no_request(bus, home, start, releases):
    start(settings={"updates": "off"})
    s = state(bus)
    assert s["mode"] == "off" and s["stage"] == "idle"
    assert releases.hits == 0
    # Asked by the person, it checks anyway.
    call(bus, "Check")
    wait_state(bus, lambda s: s["stage"] == "available", "a check by hand")
    assert releases.hits == 1


def test_PV5_05_skip_this_version(bus, home, start, releases):
    start()
    wait_state(bus, lambda s: s["stage"] == "available", "the update found")
    call(bus, "Skip")
    assert state(bus)["stage"] == "idle"
    assert saved(home)["update-skipped"] == "9.9.9"


def test_PV5_06_up_to_date(bus, home, start, releases):
    start(version="9.9.9")
    wait_state(bus, lambda s: s["stage"] == "up-to-date", "nothing newer")
    assert releases.hits == 1


def test_PV5_07_the_arch_package_is_told_not_installed(bus, home, start, helper):
    start(edition="arch")
    s = wait_state(bus, lambda s: s["stage"] == "available", "the update found")
    assert not s["canInstall"] and s["edition"] == "arch" and s["page"].endswith("/page")
    assert call(bus, "SetMode", GLib.Variant("(s)", ("auto",)), "(b)") == (False,)
    call(bus, "Install")
    assert state(bus)["stage"] == "available"
    assert calls(helper[1]) == []
