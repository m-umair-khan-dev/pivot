<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Pivot Drag Wheel (GNOME Shell extension, P4)

While you drag files from any app (Files, the desktop, a browser's
downloads), press and release Shift, or hold Shift before you start the
drag: Pivot's wheel opens under the pointer. Drop on a format to convert.
The original stays: Pivot takes the drop as a copy, even though Shift
usually asks for a move.

## How it works

GNOME Shell sees every drag start and end, for Wayland and X11 apps alike,
but not what is being dragged. So the extension does only the gesture:

1. During a drag it reads Shift every 40 ms (`global.get_pointer()`); between
   drags it does nothing but keep two signal connections.
2. With Shift held as the drag starts, or on a tap (Shift pressed and
   released within 450 ms), it calls
   `io.github.m_umair_khan_dev.pivot.Shell1.ShowDropTarget(x, y)` on the
   session bus (Pivot starts on demand) and moves Pivot's "Pivot Drop Wheel"
   window under the pointer, above other windows.
3. The drag enters that window, so Pivot learns which files they are and
   shows the formats that fit; the drop lands in Pivot, which converts.
4. When the drag ends anywhere else, `HideDropTarget` closes the window.

Without Pivot installed the D-Bus call fails quietly and nothing appears.
`"drag_gesture": false` in `~/.config/pivot/settings.json` turns the
gesture off.

## Other desktops

On X11 desktops (MATE, Xfce, LXQt, Cinnamon, KDE on X11) the helper
`pivot-drag` does the same. It starts with the session from
`/etc/xdg/autostart`, sleeps until a drag takes the `XdndSelection`
selection (XFixes tells it), then reads Shift and the pointer every 40 ms
until the mouse button is let go. On X11 Pivot places its drop wheel under
the pointer itself. The helper quits at once on Wayland and on GNOME, and
follows the same `drag_gesture` setting.

On KDE Plasma with Wayland there is no gesture yet. KWin does track drags,
but only in its C++ code (`SeatInterface::dragStarted` and `dragEnded`). A
KWin script never hears about a drag: it can read the pointer and call
D-Bus, but it cannot start the mouse polling that reports Shift. Doing it
would need a compiled KWin plugin built against KWin's internal API, which
changes with each Plasma release. Until that is worth it, Plasma users
right-click → Convert with Pivot…, which opens the same floating wheel.

## Install (development)

```sh
make shell-install   # from pivot/: copies the extension to ~/.local/share/gnome-shell/extensions
gnome-extensions enable pivot@m-umair-khan-dev.github.io
```

On Wayland, GNOME Shell loads a new extension after you log out and in.

## Checked by a person (HUMAN)

The drag gesture needs a real GNOME session; it is listed in
`docs/tangerine-integration` and in Steward's `docs/progress/human-checks.md`.
