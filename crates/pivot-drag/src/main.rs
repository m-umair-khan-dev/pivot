// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pivot-drag`: Pivot's drag wheel on X11 desktops (PV4-T03). While you
//! drag files from any app, tap Shift (or hold it before the drag starts)
//! and Pivot's wheel opens under the pointer; drop on a format to convert.
//!
//! GNOME has the Shell extension for this (`shell/`). On X11 any program may
//! see what the extension sees, so this small helper does the same for
//! MATE, Xfce, LXQt, Cinnamon and KDE on X11. It starts with the session
//! (`/etc/xdg/autostart`) and waits:
//!
//! 1. A drag takes the `XdndSelection` selection; XFixes tells the helper,
//!    so between drags it sleeps in one blocking read.
//! 2. During the drag it reads Shift and the pointer every 40 ms
//!    (`QueryPointer`), and the drag lasts while a mouse button is held.
//! 3. On the gesture it calls Pivot's `Shell1.ShowDropTarget(x, y)` on the
//!    session bus (Pivot starts on demand), which places its drop wheel
//!    under the pointer; the drop lands in Pivot. When the drag ends it
//!    calls `HideDropTarget`.
//!
//! It quits at once on Wayland and on GNOME (the extension's job), and does
//! nothing while Pivot's settings say `"drag_gesture": false`.

mod gesture;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gio::prelude::*;
use glib::Variant;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask, Window};

use gesture::{Gesture, Step};

const BUS_NAME: &str = "io.github.m_umair_khan_dev.pivot";
const OBJECT_PATH: &str = "/io/github/m_umair_khan_dev/pivot";
const SHELL1: &str = "io.github.m_umair_khan_dev.pivot.Shell1";
const POLL: Duration = Duration::from_millis(40);
/// A selection taken with no mouse button down for this long is not a drag.
const NO_BUTTON: Duration = Duration::from_millis(300);

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() {
    if let Some(why) = not_here() {
        eprintln!("pivot-drag: {why}; nothing to do");
        return;
    }
    if let Err(e) = watch() {
        eprintln!("pivot-drag: {e}");
        std::process::exit(1);
    }
}

/// Why this session has no use for the helper, if it has none.
fn not_here() -> Option<&'static str> {
    if std::env::var_os("PIVOT_DRAG_ANYWHERE").is_some() {
        return None; // tests
    }
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    if session == "wayland" || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Some("a Wayland session");
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktop.split(':').any(|d| d.eq_ignore_ascii_case("GNOME")) {
        return Some("GNOME has Pivot's Shell extension");
    }
    if std::env::var_os("DISPLAY").is_none() {
        return Some("no X display");
    }
    None
}

fn watch() -> Result<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    conn.xfixes_query_version(5, 0)?.reply()?;
    let xdnd = conn.intern_atom(false, b"XdndSelection")?.reply()?.atom;
    conn.xfixes_select_selection_input(root, xdnd, SelectionEventMask::SET_SELECTION_OWNER)?;
    conn.flush()?;
    eprintln!("pivot-drag: watching for drags");
    loop {
        if let Event::XfixesSelectionNotify(e) = conn.wait_for_event()?
            && e.owner != x11rb::NONE
        {
            if !enabled() {
                eprintln!("pivot-drag: a drag, but the gesture is off in Pivot's settings");
                continue;
            }
            drag(&conn, root)?;
            // Selection events that came during the drag belong to it.
            while conn.poll_for_event()?.is_some() {}
        }
    }
}

struct Pointer {
    x: i32,
    y: i32,
    shift: bool,
    button: bool,
}

fn pointer(conn: &impl Connection, root: Window) -> Result<Pointer> {
    let p = conn.query_pointer(root)?.reply()?;
    let mask = u16::from(p.mask);
    let has = |flag: KeyButMask| mask & u16::from(flag) != 0;
    Ok(Pointer {
        x: i32::from(p.root_x),
        y: i32::from(p.root_y),
        shift: has(KeyButMask::SHIFT),
        button: has(KeyButMask::BUTTON1) || has(KeyButMask::BUTTON2) || has(KeyButMask::BUTTON3),
    })
}

/// One drag, from the selection taken to the last button let go.
fn drag(conn: &impl Connection, root: Window) -> Result<()> {
    let start = Instant::now();
    let first = pointer(conn, root)?;
    let (mut gesture, step) = Gesture::begin(first.shift && first.button);
    if step == Step::Show {
        show(first.x, first.y);
    }
    let mut pressed = first.button;
    loop {
        std::thread::sleep(POLL);
        let now = pointer(conn, root)?;
        if now.button {
            pressed = true;
        } else if pressed || start.elapsed() > NO_BUTTON {
            break;
        } else {
            continue;
        }
        let ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        if gesture.sample(ms, now.shift) == Step::Show {
            show(now.x, now.y);
        }
    }
    if gesture.is_open() {
        // Let Pivot take the drop first; it hides the wheel itself after one.
        std::thread::sleep(Duration::from_millis(300));
        call("HideDropTarget", None);
    }
    eprintln!("pivot-drag: the drag ended");
    Ok(())
}

fn show(x: i32, y: i32) {
    eprintln!("pivot-drag: the wheel at {x},{y}");
    call("ShowDropTarget", Some(&(x, y).to_variant()));
}

fn call(method: &str, args: Option<&Variant>) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return;
    };
    // Without Pivot installed the call fails; stay quiet.
    let _ = bus.call_sync(
        Some(BUS_NAME),
        OBJECT_PATH,
        SHELL1,
        method,
        args,
        None,
        gio::DBusCallFlags::NONE,
        5000,
        None::<&gio::Cancellable>,
    );
}

fn settings_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pivot")
        .join("settings.json")
}

/// Pivot's settings can turn the gesture off (`"drag_gesture": false`).
fn enabled() -> bool {
    std::fs::read(settings_file())
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("drag_gesture").and_then(serde_json::Value::as_bool))
        .unwrap_or(true)
}
