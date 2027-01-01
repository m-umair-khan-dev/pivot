// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A desktop notification when a job that the floating wheel started ends
//! while no Pivot window is open (PV2-T15). The wheel has gone by then, so
//! this is how the person learns what happened. "Show in Folder" asks the
//! file manager (org.freedesktop.FileManager1) to show the result.
//!
//! Pivot ends by itself when idle; it stays a minute after a notification,
//! so the button still works.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gio::prelude::*;
use glib::{Variant, VariantTy};

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
const FILE_MANAGER: &str = "org.freedesktop.FileManager1";
const FILE_MANAGER_PATH: &str = "/org/freedesktop/FileManager1";
const DESKTOP_ID: &str = "io.github.m_umair_khan_dev.pivot";
const SHOW: &str = "show";
const RUN: &str = "run";
/// How long Pivot waits after a notification before it may end.
const KEEP: Duration = Duration::from_secs(60);

struct State {
    alive_until: Option<Instant>,
    /// Notification id → the file "Show in Folder" shows.
    shown: BTreeMap<u32, String>,
    /// Notification id → what its button does (Install, for an update).
    actions: BTreeMap<u32, fn()>,
    listening: Option<gio::SignalSubscription>,
}

static STATE: Mutex<State> = Mutex::new(State {
    alive_until: None,
    shown: BTreeMap::new(),
    actions: BTreeMap::new(),
    listening: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// True while a notification's button may still be pressed.
pub fn pending() -> bool {
    state().alive_until.is_some_and(|t| Instant::now() < t)
}

/// Shows `summary` and `body`. With `reveal` (a `file://` URI), the
/// notification has a "Show in Folder" button, labelled `show_label`. A
/// desktop without a notification server shows nothing; that is fine.
pub fn send(summary: &str, body: &str, reveal: Option<&str>, show_label: &str) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return;
    };
    listen(&bus);
    let actions: Vec<String> = match reveal {
        Some(_) => vec![SHOW.into(), show_label.into()],
        None => Vec::new(),
    };
    let mut hints: HashMap<String, Variant> = HashMap::new();
    hints.insert("desktop-entry".into(), DESKTOP_ID.to_variant());
    let params = (
        "Pivot", 0u32, DESKTOP_ID, summary, body, actions, hints, -1i32,
    )
        .to_variant();
    let reveal = reveal.map(str::to_owned);
    state().alive_until = Some(Instant::now() + KEEP);
    bus.call(
        Some(NOTIFICATIONS),
        NOTIFICATIONS_PATH,
        NOTIFICATIONS,
        "Notify",
        Some(&params),
        Some(VariantTy::new("(u)").expect("valid type")),
        gio::DBusCallFlags::NONE,
        5000,
        None::<&gio::Cancellable>,
        move |reply| {
            if let (Ok(reply), Some(uri)) = (reply, reveal) {
                let id = reply.child_get::<u32>(0);
                state().shown.insert(id, uri);
            }
        },
    );
}

/// Shows `summary` with one button, `label`, that runs `run` on the main
/// loop (Install, for an update).
pub fn send_action(summary: &str, body: &str, label: &str, run: fn()) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return;
    };
    listen(&bus);
    let actions: Vec<String> = vec![RUN.into(), label.into()];
    let mut hints: HashMap<String, Variant> = HashMap::new();
    hints.insert("desktop-entry".into(), DESKTOP_ID.to_variant());
    let params = (
        "Pivot", 0u32, DESKTOP_ID, summary, body, actions, hints, -1i32,
    )
        .to_variant();
    state().alive_until = Some(Instant::now() + KEEP);
    bus.call(
        Some(NOTIFICATIONS),
        NOTIFICATIONS_PATH,
        NOTIFICATIONS,
        "Notify",
        Some(&params),
        Some(VariantTy::new("(u)").expect("valid type")),
        gio::DBusCallFlags::NONE,
        5000,
        None::<&gio::Cancellable>,
        move |reply| {
            if let Ok(reply) = reply {
                state().actions.insert(reply.child_get::<u32>(0), run);
            }
        },
    );
}

/// Listens once for the notification server's button presses.
fn listen(bus: &gio::DBusConnection) {
    let mut s = state();
    if s.listening.is_some() {
        return;
    }
    s.listening = Some(bus.subscribe_to_signal(
        Some(NOTIFICATIONS),
        Some(NOTIFICATIONS),
        None,
        Some(NOTIFICATIONS_PATH),
        None,
        gio::DBusSignalFlags::NONE,
        |signal| match signal.signal_name {
            "ActionInvoked" => {
                let Some((id, action)) = signal.parameters.get::<(u32, String)>() else {
                    return;
                };
                let uri = state().shown.remove(&id);
                if let (SHOW, Some(uri)) = (action.as_str(), uri) {
                    show_in_folder(signal.connection, &uri);
                }
                let run = state().actions.remove(&id);
                if let (RUN, Some(run)) = (action.as_str(), run) {
                    run();
                }
            }
            "NotificationClosed" => {
                if let Some((id, _)) = signal.parameters.get::<(u32, u32)>() {
                    state().shown.remove(&id);
                    state().actions.remove(&id);
                }
            }
            _ => {}
        },
    ));
}

fn show_in_folder(bus: &gio::DBusConnection, uri: &str) {
    let params = (vec![uri.to_owned()], "").to_variant();
    bus.call(
        Some(FILE_MANAGER),
        FILE_MANAGER_PATH,
        FILE_MANAGER,
        "ShowItems",
        Some(&params),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        None::<&gio::Cancellable>,
        |_| {},
    );
}
