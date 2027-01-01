// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot's own settings, `$XDG_CONFIG_HOME/pivot/settings.json` (PX-T06).
//! A host that embeds Pivot shows them too (Steward's Preferences ›
//! Extensions) and writes the same file, so the choice is one, wherever it
//! is made.
//!
//! `colours`: `"host"` (the default) wears the colours of the program Pivot
//! works in: inside Steward, Steward's; Pivot's own windows follow the look
//! Steward leaves in `$XDG_CONFIG_HOME/steward/appearance.json` while
//! Pivot is turned on there. `"own"` keeps Pivot's own colours everywhere.
//!
//! `opens`: `"wheel"` (the default) shows the wheel on its own, under the
//! pointer, when files come from a file manager or another program
//! (PV2-T15). `"window"` opens Pivot's window with the wheel in it instead.
//!
//! `updates` (PV5-T01): `"ask"` (the default) checks once a day and tells
//! the person when a newer Pivot is out, to install with a click; `"auto"`
//! installs it by itself (chosen, with the administrator password once,
//! that is the consent); `"off"` never checks. `update-last-check` (seconds
//! since 1970) and `update-skipped` (a version not to mention again) go
//! with it.

use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colours {
    Host,
    Own,
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The settings file.
pub fn file() -> PathBuf {
    config_dir().join("pivot").join("settings.json")
}

/// The look Steward leaves for Pivot.
pub fn host_look_file() -> PathBuf {
    config_dir().join("steward").join("appearance.json")
}

fn read(path: &Path) -> Option<Value> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

fn text_in(path: &Path, key: &str) -> Option<String> {
    read(path)?.get(key)?.as_str().map(str::to_owned)
}

pub fn colours_in(path: &Path) -> Colours {
    match text_in(path, "colours").as_deref() {
        Some("own") => Colours::Own,
        _ => Colours::Host,
    }
}

/// How Pivot shows the wheel for files another program hands it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// On its own, under the pointer (the default).
    Wheel,
    /// In Pivot's window.
    Window,
}

pub fn opens_in(path: &Path) -> Opens {
    match text_in(path, "opens").as_deref() {
        Some("window") => Opens::Window,
        _ => Opens::Wheel,
    }
}

pub fn opens() -> Opens {
    opens_in(&file())
}

/// Writes one setting and keeps every other in the file (a host writes the
/// same file). Written whole to a new file, then renamed over.
pub fn set_in(path: &Path, key: &str, new: Value) -> std::io::Result<()> {
    let mut value = match read(path) {
        Some(Value::Object(map)) => Value::Object(map),
        _ => Value::Object(Default::default()),
    };
    value[key] = new;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("json.new");
    std::fs::write(&temporary, serde_json::to_vec_pretty(&value)?)?;
    std::fs::rename(&temporary, path)
}

pub fn set_opens_in(path: &Path, opens: Opens) -> std::io::Result<()> {
    let word = match opens {
        Opens::Wheel => "wheel",
        Opens::Window => "window",
    };
    set_in(path, "opens", Value::from(word))
}

/// What Pivot does about its updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Updates {
    /// Check daily and tell the person (the default).
    Ask,
    /// Install by itself.
    Auto,
    /// Never check.
    Off,
}

impl Updates {
    pub fn word(self) -> &'static str {
        match self {
            Updates::Ask => "ask",
            Updates::Auto => "auto",
            Updates::Off => "off",
        }
    }

    pub fn from_word(word: &str) -> Option<Updates> {
        match word {
            "ask" => Some(Updates::Ask),
            "auto" => Some(Updates::Auto),
            "off" => Some(Updates::Off),
            _ => None,
        }
    }
}

pub fn updates_in(path: &Path) -> Updates {
    text_in(path, "updates")
        .as_deref()
        .and_then(Updates::from_word)
        .unwrap_or(Updates::Ask)
}

pub fn updates() -> Updates {
    updates_in(&file())
}

pub fn set_updates(updates: Updates) -> std::io::Result<()> {
    set_in(&file(), "updates", Value::from(updates.word()))
}

/// When updates were last checked, seconds since 1970 (0: never).
pub fn last_check_in(path: &Path) -> i64 {
    read(path)
        .and_then(|v| v.get("update-last-check")?.as_i64())
        .unwrap_or(0)
}

pub fn last_check() -> i64 {
    last_check_in(&file())
}

pub fn set_last_check(when: i64) -> std::io::Result<()> {
    set_in(&file(), "update-last-check", Value::from(when))
}

/// The version the person chose not to hear about again.
pub fn skipped() -> String {
    text_in(&file(), "update-skipped").unwrap_or_default()
}

pub fn set_skipped(version: &str) -> std::io::Result<()> {
    set_in(&file(), "update-skipped", Value::from(version))
}

pub fn set_opens(opens: Opens) -> std::io::Result<()> {
    set_opens_in(&file(), opens)
}

pub fn colours() -> Colours {
    colours_in(&file())
}

/// The host's look to wear (appearance.schema.json), if Pivot follows its
/// host and the host left one that reads as such.
pub fn host_look_in(settings: &Path, look: &Path) -> Option<String> {
    if colours_in(settings) == Colours::Own {
        return None;
    }
    let text = std::fs::read_to_string(look).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let schema = value.get("schema")?.as_str()?;
    (schema.starts_with("pivot.appearance/") && value.get("colors").is_some_and(Value::is_object))
        .then_some(text)
}

pub fn host_look() -> Option<String> {
    host_look_in(&file(), &host_look_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pivot-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const LOOK: &str = r##"{"schema":"pivot.appearance/1","source":"steward","dark":false,"colors":{"accent":"#77216f"}}"##;

    #[test]
    fn pivot_follows_its_host_unless_told_not_to() {
        let d = dir("follow");
        let (settings, look) = (d.join("settings.json"), d.join("appearance.json"));
        assert_eq!(colours_in(&settings), Colours::Host, "no file: follow");
        assert_eq!(host_look_in(&settings, &look), None, "no look left: none");
        std::fs::write(&look, LOOK).unwrap();
        assert_eq!(host_look_in(&settings, &look).as_deref(), Some(LOOK));
        std::fs::write(&settings, r#"{"colours":"own"}"#).unwrap();
        assert_eq!(colours_in(&settings), Colours::Own);
        assert_eq!(host_look_in(&settings, &look), None, "own colours");
        std::fs::write(&settings, r#"{"colours":"host"}"#).unwrap();
        assert!(host_look_in(&settings, &look).is_some());
    }

    #[test]
    fn the_wheel_opens_on_its_own_unless_the_window_is_chosen() {
        let d = dir("opens");
        let settings = d.join("settings.json");
        assert_eq!(opens_in(&settings), Opens::Wheel, "no file: the wheel");
        std::fs::write(&settings, r#"{"colours":"own"}"#).unwrap();
        set_opens_in(&settings, Opens::Window).unwrap();
        assert_eq!(opens_in(&settings), Opens::Window);
        assert_eq!(
            colours_in(&settings),
            Colours::Own,
            "the other setting is kept"
        );
        set_opens_in(&settings, Opens::Wheel).unwrap();
        assert_eq!(opens_in(&settings), Opens::Wheel);
        std::fs::write(&settings, "not json").unwrap();
        assert_eq!(
            opens_in(&settings),
            Opens::Wheel,
            "a broken file: the default"
        );
        set_opens_in(&settings, Opens::Window).unwrap();
        assert_eq!(
            opens_in(&settings),
            Opens::Window,
            "a broken file is replaced"
        );
        let fresh = d.join("new").join("settings.json");
        set_opens_in(&fresh, Opens::Window).unwrap();
        assert_eq!(opens_in(&fresh), Opens::Window, "the folder is made");
    }

    #[test]
    fn updates_ask_unless_chosen_otherwise() {
        let d = dir("updates");
        let settings = d.join("settings.json");
        assert_eq!(updates_in(&settings), Updates::Ask, "no file: ask");
        assert_eq!(last_check_in(&settings), 0);
        set_opens_in(&settings, Opens::Window).unwrap();
        set_in(&settings, "updates", Value::from("auto")).unwrap();
        set_in(
            &settings,
            "update-last-check",
            Value::from(1_800_000_000i64),
        )
        .unwrap();
        assert_eq!(updates_in(&settings), Updates::Auto);
        assert_eq!(last_check_in(&settings), 1_800_000_000);
        assert_eq!(
            opens_in(&settings),
            Opens::Window,
            "the other settings are kept"
        );
        set_in(&settings, "updates", Value::from("sometimes")).unwrap();
        assert_eq!(
            updates_in(&settings),
            Updates::Ask,
            "an unknown word: the default"
        );
    }

    #[test]
    fn a_broken_or_foreign_file_is_not_worn() {
        let d = dir("broken");
        let (settings, look) = (d.join("settings.json"), d.join("appearance.json"));
        std::fs::write(&settings, "not json").unwrap();
        assert_eq!(colours_in(&settings), Colours::Host);
        std::fs::write(&look, r#"{"schema":"something.else/1","colors":{}}"#).unwrap();
        assert_eq!(host_look_in(&settings, &look), None);
        std::fs::write(&look, "{").unwrap();
        assert_eq!(host_look_in(&settings, &look), None);
    }
}
