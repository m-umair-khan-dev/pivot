// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot's updates in the app (PV5-T01, docs/updates.md).
//!
//! The setting `updates` (settings.rs) says what to do:
//!
//! - `ask` (the default): once a day, when Pivot starts, ask GitHub whether
//!   a newer Pivot is out. If so, the window shows it with Install and
//!   Skip This Version; with no window open, a notification says so, with
//!   an Install button. Installing asks for the administrator password.
//! - `auto`: choosing it runs `pkexec pivot-update-helper enable`, which
//!   asks for the password once and lets this person install Pivot's own
//!   updates from then on without it. A newer Pivot is then installed as
//!   soon as it is found, and a notification says so.
//! - `off`: no request is ever made.
//!
//! Only the .deb installs its own updates. The Arch package and source
//! builds are told a newer version is out, with a link to it.
//!
//! Work happens on a thread; its result comes back to the main loop. While
//! Pivot checks or installs it does not end for being idle.

use std::process::Command;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use pivot_update::{self as update, Edition};
use serde_json::{Value, json};

use crate::settings::{self, Updates};
use crate::{host, notify};

/// How often Pivot checks, at most.
const DAY: i64 = 24 * 60 * 60;
/// What pkexec runs.
const HELPER: &str = "/usr/libexec/pivot-update-helper";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Checking,
    UpToDate,
    Available,
    Installing,
    Installed,
    Failed,
}

impl Stage {
    fn word(self) -> &'static str {
        match self {
            Stage::Idle => "idle",
            Stage::Checking => "checking",
            Stage::UpToDate => "up-to-date",
            Stage::Available => "available",
            Stage::Installing => "installing",
            Stage::Installed => "installed",
            Stage::Failed => "failed",
        }
    }
}

struct State {
    stage: Stage,
    latest: String,
    page: String,
    /// Why the last check or install failed, for the window and the log.
    problem: String,
    /// The helper is asking for the password to turn on automatic updates.
    asking: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    stage: Stage::Idle,
    latest: String::new(),
    page: String::new(),
    problem: String::new(),
    asking: false,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// This Pivot's version (a debug build takes `PIVOT_VERSION`, for tests).
fn current() -> String {
    update::test_override("PIVOT_VERSION").unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

/// Runs `work` on a thread and `done` with its result on the main loop.
fn spawn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: fn(T)) {
    std::thread::spawn(move || {
        let result = work();
        glib::MainContext::default().invoke(move || done(result));
    });
}

/// The helper with one argument: pkexec and the installed helper, or in a
/// debug build the tests' stand-in (`PIVOT_UPDATE_HELPER`). Ok when it
/// succeeded; Err(true) when the person refused the password.
fn helper(argument: &str) -> Result<(), (bool, String)> {
    let mut command = match update::test_override("PIVOT_UPDATE_HELPER") {
        Some(stand_in) => Command::new(stand_in),
        None => {
            let mut c = Command::new("pkexec");
            c.arg(HELPER);
            c
        }
    };
    let out = command
        .arg(argument)
        .output()
        .map_err(|e| (false, e.to_string()))?;
    if out.status.success() {
        return Ok(());
    }
    // pkexec: 126 when the password was refused or the dialog dismissed,
    // 127 when not authorised.
    let refused = matches!(out.status.code(), Some(126 | 127));
    Err((
        refused,
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
}

/// True while a check or an install runs: Pivot waits for it.
pub fn busy() -> bool {
    let s = state();
    s.asking || matches!(s.stage, Stage::Checking | Stage::Installing)
}

/// At start: checks if the setting allows it and a day has passed.
pub fn start() {
    if settings::updates() != Updates::Off && now() - settings::last_check() >= DAY {
        check(false);
    }
}

/// Asks GitHub now. `manual` (the person asked) also reports a skipped
/// version and checks with updates off.
pub fn check(manual: bool) {
    {
        let mut s = state();
        if matches!(s.stage, Stage::Checking | Stage::Installing) {
            return;
        }
        if !manual && settings::updates() == Updates::Off {
            return;
        }
        s.stage = Stage::Checking;
        s.problem.clear();
    }
    let done: fn((bool, Result<update::Release, update::Problem>)) =
        |(manual, result)| checked(manual, result);
    spawn(move || (manual, update::check()), done);
}

fn checked(manual: bool, result: Result<update::Release, update::Problem>) {
    let _ = settings::set_last_check(now());
    let release = match result {
        Ok(release) => release,
        Err(problem) => {
            eprintln!("pivot: update check: {problem}");
            let mut s = state();
            s.stage = Stage::Failed;
            s.problem = problem.id().to_string();
            return;
        }
    };
    let newer = update::is_newer(&current(), &release.version);
    let skipped = !manual && settings::skipped() == release.version;
    {
        let mut s = state();
        s.latest = release.version.clone();
        s.page = release.page.clone();
        s.stage = if newer && !skipped {
            Stage::Available
        } else {
            Stage::UpToDate
        };
        if s.stage != Stage::Available {
            return;
        }
    }
    let edition = Edition::current();
    if settings::updates() == Updates::Auto && edition.installs() {
        install();
    } else if !host::window_visible() {
        let summary = format!("Pivot {} is available", release.version);
        if edition.installs() {
            notify::send_action(&summary, "", "Install", install);
        } else {
            notify::send(&summary, "Update it with your package manager.", None, "");
        }
    }
}

/// Installs the newer Pivot through the helper (.deb only).
pub fn install() {
    if !Edition::current().installs() {
        return;
    }
    {
        let mut s = state();
        if matches!(s.stage, Stage::Checking | Stage::Installing) {
            return;
        }
        s.stage = Stage::Installing;
        s.problem.clear();
    }
    spawn(|| helper("install"), installed);
}

fn installed(result: Result<(), (bool, String)>) {
    let (latest, quiet) = {
        let mut s = state();
        match &result {
            Ok(()) => s.stage = Stage::Installed,
            Err((refused, error)) => {
                eprintln!("pivot: update install: {error}");
                // A refused password leaves the update on offer.
                s.stage = if *refused {
                    Stage::Available
                } else {
                    Stage::Failed
                };
                s.problem = if *refused {
                    "refused".into()
                } else {
                    "install".into()
                };
            }
        }
        (s.latest.clone(), !host::window_visible())
    };
    if quiet {
        match result {
            Ok(()) => notify::send(
                &format!("Pivot {latest} is installed"),
                "It starts the next time Pivot opens.",
                None,
                "",
            ),
            Err((false, _)) => notify::send("Pivot could not install its update", "", None, ""),
            Err((true, _)) => {}
        }
    }
}

/// The person's choice. Choosing `auto` asks for the password once (the
/// helper's `enable`); if that is refused, the setting stays as it was.
/// Leaving `auto` takes the permission back. False when `word` is not a
/// choice, or `auto` here, where Pivot cannot install its own updates.
pub fn set_mode(word: &str) -> bool {
    let Some(mode) = Updates::from_word(word) else {
        return false;
    };
    let before = settings::updates();
    if mode == before {
        return true;
    }
    if mode == Updates::Auto {
        if !Edition::current().installs() {
            return false;
        }
        state().asking = true;
        spawn(|| helper("enable"), enabled);
        return true;
    }
    if before == Updates::Auto {
        // Taking it back needs no password (the rule allows it); if it
        // fails, the rule stays, which only allows what Pivot would ask.
        std::thread::spawn(|| {
            if let Err((_, e)) = helper("disable") {
                eprintln!("pivot: update disable: {e}");
            }
        });
    }
    let _ = settings::set_updates(mode);
    if mode == Updates::Ask && now() - settings::last_check() >= DAY {
        check(false);
    }
    true
}

fn enabled(result: Result<(), (bool, String)>) {
    let available = {
        let mut s = state();
        s.asking = false;
        if let Err((refused, e)) = &result {
            eprintln!("pivot: update enable: {e}");
            s.problem = if *refused {
                "refused".into()
            } else {
                "enable".into()
            };
            return;
        }
        s.problem.clear();
        s.stage == Stage::Available
    };
    let _ = settings::set_updates(Updates::Auto);
    if available {
        install();
    } else {
        check(false);
    }
}

/// Skip This Version: not mentioned again until a newer one is out.
pub fn skip() {
    let mut s = state();
    if s.stage == Stage::Available {
        let _ = settings::set_skipped(&s.latest);
        s.stage = Stage::Idle;
    }
}

/// Everything the window and the tests need to know.
pub fn state_json() -> Value {
    let edition = Edition::current();
    let s = state();
    json!({
        "mode": settings::updates().word(),
        "stage": s.stage.word(),
        "current": current(),
        "latest": s.latest,
        "page": s.page,
        "problem": s.problem,
        "asking": s.asking,
        "edition": edition.id(),
        "canInstall": edition.installs(),
    })
}
