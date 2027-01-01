# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PV2-T17: the wheel fits on every common screen, at every desktop scale and
text size, and stays whole at the screen's edges.

The real Wheel.qml is drawn by Qt's offscreen platform in a window the size of
a work area (the screen less a 48 px top bar, in logical pixels: a 4K screen
at 200% is 1920x1032). Pictures go to artifacts/render/ for a person to look
at."""

import json
import os
import pathlib
import subprocess

import pytest

HERE = pathlib.Path(__file__).parent
OUT = pathlib.Path(os.environ.get("RENDER_OUT", HERE.parent.parent / "artifacts" / "render"))
QML = os.environ.get("QML_TOOL", "/usr/lib/qt6/bin/qml")

# (name, physical width, physical height)
SCREENS = [("720p", 1280, 720), ("1080p", 1920, 1080), ("1440p", 2560, 1440), ("4k", 3840, 2160)]
SCALES = [1, 1.5, 2]
TEXT = [1, 1.5, 2]
BAR = 48


def render(name, w, h, scale, text, kind, x, y):
    OUT.mkdir(parents=True, exist_ok=True)
    lw, lh = round(w / scale), round(h / scale) - BAR
    png = OUT / f"wheel-{name}-x{scale}-text{text}-{kind}-{x}x{y}.png"
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_SCALE_FACTOR=str(scale),
               QT_SCALE_FACTOR_ROUNDING_POLICY="PassThrough", LANG="C.UTF-8")
    args = [QML, str(HERE / "WheelRender.qml"), "--", str(lw), str(lh), str(text), kind,
            str(x if x >= 0 else lw + x), str(y if y >= 0 else lh + y), str(png)]
    done = subprocess.run(args, env=env, capture_output=True, text=True, timeout=30)
    lines = [l for l in (done.stdout + done.stderr).splitlines() if "RING " in l]
    assert lines, done.stdout + done.stderr
    box = json.loads(lines[0].split("RING ", 1)[1])
    assert png.exists(), png
    return box, lw, lh


def inside(box, lw, lh):
    slack = 0.5
    return (box["left"] >= -slack and box["top"] >= -slack
            and box["right"] <= lw + slack and box["bottom"] <= lh + slack)


@pytest.mark.parametrize("kind", ["convert", "tools"])
@pytest.mark.parametrize("text", TEXT)
@pytest.mark.parametrize("scale", SCALES)
@pytest.mark.parametrize("screen", SCREENS, ids=[s[0] for s in SCREENS])
def test_PV2_17_the_wheel_fits_the_screen(screen, scale, text, kind):
    name, w, h = screen
    # In the middle of the work area.
    box, lw, lh = render(name, w, h, scale, text, kind, round(w / scale) // 2, (round(h / scale) - BAR) // 2)
    assert inside(box, lw, lh), (box, lw, lh)
    # Asked for at a corner: it is moved in, never cut off.
    box, lw, lh = render(name, w, h, scale, text, kind, 2, 2)
    assert inside(box, lw, lh), (box, lw, lh)


def test_PV2_17_the_wheel_is_never_shrunk_when_it_fits():
    """A 1080p screen at 100% and normal text: full size."""
    box, _, _ = render("1080p", 1920, 1080, 1, 1, "convert", 960, 500)
    assert box["fit"] == 1, box


def test_PV2_17_a_small_screen_with_large_text_shrinks_the_wheel():
    """720p at text scale 2, the case that used to be cut off."""
    box, lw, lh = render("720p", 1280, 720, 1, 2, "tools", 640, 336)
    assert box["fit"] < 1, box
    assert inside(box, lw, lh), (box, lw, lh)
