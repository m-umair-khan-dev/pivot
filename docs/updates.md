<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Updates (PV5-T01)

Pivot keeps itself up to date the way Steward does (Steward's ADR 0023 and
0024), for people who installed Pivot on its own.

## What the person chooses

In Pivot's window, under **Updates**:

| Choice | What happens |
|---|---|
| **Tell me** (the default) | Once a day, when Pivot starts, it asks GitHub for its newest release. A newer one shows in the window with **Install** and **Skip This Version**; with no window open, a notification says so, with an **Install** button. Installing asks for the administrator password. |
| **Install automatically** | Choosing it asks for the administrator password once; that is the consent. From then on a newer Pivot is installed as soon as it is found, and a notification says so. The new version starts the next time Pivot opens. |
| **Don't check** | Pivot never asks GitHub. |

The choice is `updates` (`ask`, `auto`, `off`) in
`$XDG_CONFIG_HOME/pivot/settings.json`, with `update-last-check` and
`update-skipped`.

## How it installs (the .deb)

- The package installs `/usr/libexec/pivot-update-helper` and a polkit policy
  with three actions, picked by the helper's one argument: `enable` (always
  the password), `install` and `disable` (the password, kept for a while).
- `enable` writes a rule,
  `/etc/polkit-1/rules.d/49-io.github.m_umair_khan_dev.pivot.update.rules`,
  that lets that person (by name, active local session only) run `install`
  and `disable` without the password. Leaving **Install automatically** runs
  `disable`, which removes it; removing the package removes it too.
- `install` takes **no file, address or version from Pivot**. It asks GitHub
  for the newest release itself, takes this Ubuntu release's .deb, checks it
  against the release's `SHA256SUMS`, checks it is the `pivot` package at
  that version, and installs it with apt. When the KDE Plasma plugin
  (`pivot-kwin`) is installed, the release's build for this KWin comes
  along; without one, the plugin stays as it is.
- Whoever runs the helper can only bring Pivot up to date from Pivot's own
  releases. A malicious program running as that person could start an
  update, but not choose what is installed. Trust rests on GitHub's TLS and
  the checksums; signed releases would be the next step.

## Other editions

The build says which edition it is (`PIVOT_EDITION`: `ubuntu-26.10` from
`make dist`, `arch` from the PKGBUILD). The Arch package and source builds
are told a newer Pivot is out, with a link to the release; pacman (or a
rebuild) installs it. **Install automatically** is not offered there.

## Requests

Nothing is sent but the request itself: GitHub sees an address and the
`Pivot/<version>` user agent. When the API fails (60 requests an hour per
address, or blocked), the release's web page and `SHA256SUMS` are read
instead. Requests go through the system's proxy setting.

## The D-Bus door and tests

`io.github.m_umair_khan_dev.pivot.Updates1` on Pivot's bus name (standalone
app only): `State` (the JSON the window shows), `Check`, `Install`, `Skip`
and `SetMode`. Steward's Extensions page can use it to show Pivot's updates.

`make dbus-test` runs Pivot against a local release server and a stand-in
for `pkexec pivot-update-helper`. Debug builds read `PIVOT_UPDATE_URL`,
`PIVOT_UPDATE_HELPER`, `PIVOT_EDITION` and `PIVOT_VERSION`; release builds
ignore them, so nobody can point an installed Pivot at another server or
installer.
