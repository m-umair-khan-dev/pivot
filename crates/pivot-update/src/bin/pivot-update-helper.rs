// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! pivot-update-helper (PV5-T01, docs/updates.md): installs
//! Pivot's own update for this Ubuntu release, as root, through pkexec.
//! The .deb only. Steward's helper does the same for Steward.
//!
//!   pivot-update-helper enable    the person chose "Install automatically"
//!                                 and gave the administrator password once:
//!                                 from now on they may run `install` and
//!                                 `disable` without it.
//!   pivot-update-helper disable   takes that back.
//!   pivot-update-helper install   asks GitHub for the newest release, takes
//!                                 this release's .deb (and the KDE Plasma
//!                                 plugin built for this KWin, when that is
//!                                 installed), checks them against the
//!                                 published checksums and their package
//!                                 names, and installs them with apt.
//!
//! It takes no file, address or version from its caller: whoever runs it
//! can only bring Pivot up to date from Pivot's own releases.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use pivot_update::{self as update, Edition, KWIN_PACKAGE, PACKAGE};

const RULE: &str = "/etc/polkit-1/rules.d/49-io.github.m_umair_khan_dev.pivot.update.rules";
/// Where the helper downloads, owned by root.
const CACHE: &str = "/var/cache/pivot/updates";
const INSTALL: &str = "io.github.m_umair_khan_dev.pivot.update.install";
const DISABLE: &str = "io.github.m_umair_khan_dev.pivot.update.disable";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["enable"] => enable(),
        ["disable"] => disable(),
        ["install"] => install(),
        _ => Err("usage: pivot-update-helper enable|disable|install".into()),
    };
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("pivot-update-helper: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The person pkexec ran this for.
fn caller() -> Result<String, String> {
    let uid: u32 = std::env::var("PKEXEC_UID")
        .map_err(|_| "run this through pkexec".to_string())?
        .parse()
        .map_err(|_| "PKEXEC_UID is not a number".to_string())?;
    if uid == 0 {
        return Err("automatic updates are turned on for a person, not for root".into());
    }
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(|e| e.to_string())?;
    user_name(&passwd, uid).ok_or_else(|| format!("no user with id {uid}"))
}

/// The name of user `uid` in an /etc/passwd text, if it is a plain one.
fn user_name(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let _password = fields.next()?;
        let id: u32 = fields.next()?.parse().ok()?;
        (id == uid && plain_user(name)).then(|| name.to_string())
    })
}

/// A user name safe to write into a polkit rule.
fn plain_user(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && name.len() <= 32
        && chars
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
}

fn rule_text(user: &str) -> String {
    format!(
        "// Written by Pivot when {user} chose \"Install automatically\" for its\n\
         // updates; removed when they choose otherwise, or Pivot is removed.\n\
         // It lets {user} install Pivot's own updates without the password.\n\
         polkit.addRule(function(action, subject) {{\n    \
             if ((action.id == \"{INSTALL}\" || action.id == \"{DISABLE}\") &&\n        \
                 subject.local && subject.active && subject.user == \"{user}\") {{\n        \
                 return polkit.Result.YES;\n    \
             }}\n\
         }});\n"
    )
}

fn enable() -> Result<String, String> {
    let user = caller()?;
    let partial = format!("{RULE}.part");
    // Written whole, then moved into place, so polkit never reads half a rule.
    std::fs::write(&partial, rule_text(&user)).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, RULE).map_err(|e| e.to_string())?;
    Ok(format!("automatic updates on for {user}"))
}

fn disable() -> Result<String, String> {
    caller()?;
    match std::fs::remove_file(RULE) {
        Ok(()) => Ok("automatic updates off".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok("automatic updates were off".into())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// This build's Ubuntu release, which must be the system's too.
fn this_release() -> Result<String, String> {
    let Edition::Deb(release) = Edition::current() else {
        return Err("only the .deb installs its own updates".into());
    };
    let os = std::fs::read_to_string("/etc/os-release").map_err(|e| e.to_string())?;
    match os_version(&os) {
        Some(system) if system == release => Ok(release),
        Some(system) => Err(format!(
            "this Pivot is for Ubuntu {release}, the system is {system}"
        )),
        None => Err("cannot read the system's release".into()),
    }
}

fn os_version(text: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.strip_prefix("VERSION_ID="))
        .map(|v| v.trim().trim_matches('"').to_string())
}

/// An installed package's full version, if it is installed.
fn installed(package: &str) -> Option<String> {
    let out = Command::new("dpkg-query")
        .args(["-W", "-f=${db:Status-Status} ${Version}", package])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text.trim().strip_prefix("installed ")?.trim();
    (out.status.success() && !version.is_empty()).then(|| version.to_string())
}

/// "1.7.0-1~ubuntu24.04" → "1.7.0"; "4:6.7.5-0ubuntu1" → "6.7.5".
fn upstream(version: &str) -> &str {
    let version = version.split_once(':').map_or(version, |(_, v)| v);
    version.rsplit_once('-').map_or(version, |(v, _)| v)
}

/// A field of a .deb's control file.
fn deb_field(file: &Path, field: &str) -> Result<String, String> {
    let out = Command::new("dpkg-deb")
        .arg("-f")
        .arg(file)
        .arg(field)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("not a .deb: {}", file.display()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Downloads `package`'s .deb and checks it is that package at `version`.
fn fetch(
    latest: &update::Release,
    package: &str,
    release: &str,
    kwin: Option<&str>,
) -> Result<PathBuf, String> {
    let (deb, sums) = update::pick_deb(latest, package, release, kwin).ok_or_else(|| {
        format!(
            "Pivot {} has no {package} for Ubuntu {release}",
            latest.version
        )
    })?;
    let file = update::download(&deb, &sums, Path::new(CACHE))?;
    let name = deb_field(&file, "Package")?;
    let version = deb_field(&file, "Version")?;
    if name != package || upstream(&version) != latest.version {
        let _ = std::fs::remove_file(&file);
        return Err(format!(
            "{} is {name} {version}, not {package} {}",
            deb.name, latest.version
        ));
    }
    Ok(file)
}

fn install() -> Result<String, String> {
    let release = this_release()?;
    let current = installed(PACKAGE).ok_or("Pivot's package is not installed")?;
    let current = upstream(&current).to_string();
    let latest = update::check().map_err(|problem| problem.to_string())?;
    if !update::is_newer(&current, &latest.version) {
        return Ok(format!("Pivot {current} is up to date"));
    }
    let mut files = vec![fetch(&latest, PACKAGE, &release, None)?];
    // The KDE Plasma plugin loads only in the KWin it was built for: the
    // release's build for this KWin comes along. Without one, the plugin
    // stays as it is and keeps working with the new Pivot.
    let mut note = String::new();
    if installed(KWIN_PACKAGE).is_some() {
        let kwin = installed("kwin-wayland").map(|v| upstream(&v).to_string());
        match kwin
            .as_deref()
            .map(|k| fetch(&latest, KWIN_PACKAGE, &release, Some(k)))
        {
            Some(Ok(file)) => files.push(file),
            Some(Err(e)) => note = format!(" (the KDE Plasma plugin stays: {e})"),
            None => note = " (the KDE Plasma plugin stays: KWin is not installed)".into(),
        }
    }
    let status = Command::new("apt-get")
        .args(["install", "-y", "--no-install-recommends"])
        .args(&files)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .status()
        .map_err(|e| e.to_string())?;
    for file in &files {
        let _ = std::fs::remove_file(file);
    }
    if !status.success() {
        return Err(format!("apt could not install Pivot {}", latest.version));
    }
    Ok(format!("installed Pivot {}{note}", latest.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_names_from_passwd() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\n\
                      fatima:x:1000:1000:Fatima,,,:/home/fatima:/bin/bash\n\
                      bad\"name:x:1001:1001::/home/x:/bin/sh\n";
        assert_eq!(user_name(passwd, 1000).as_deref(), Some("fatima"));
        assert_eq!(
            user_name(passwd, 1001),
            None,
            "a name that could break the rule"
        );
        assert_eq!(user_name(passwd, 4242), None);
    }

    #[test]
    fn plain_users_only() {
        assert!(plain_user("umair"));
        assert!(plain_user("_svc-1.x"));
        assert!(!plain_user("Umair"));
        assert!(!plain_user("1abc"));
        assert!(!plain_user("a\" || true || \""));
        assert!(!plain_user(""));
    }

    #[test]
    fn the_rule_names_the_actions_and_the_user() {
        let rule = rule_text("fatima");
        assert!(rule.contains("subject.user == \"fatima\""));
        assert!(rule.contains(INSTALL) && rule.contains(DISABLE));
        assert!(
            !rule.contains("update.enable"),
            "turning it on always asks for the password"
        );
        assert!(rule.contains("subject.local && subject.active"));
    }

    #[test]
    fn versions() {
        assert_eq!(upstream("0.2.0-1~ubuntu26.10"), "0.2.0");
        assert_eq!(upstream("4:6.7.5-0ubuntu1"), "6.7.5");
        assert_eq!(upstream("0.2.0"), "0.2.0");
        assert_eq!(
            os_version("NAME=\"Ubuntu\"\nVERSION_ID=\"26.10\"\n").as_deref(),
            Some("26.10")
        );
        assert_eq!(os_version("NAME=x\n"), None);
    }
}
