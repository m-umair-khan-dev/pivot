// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivot's updates (PV5-T01, docs/updates.md): is there a newer
//! Pivot for *this* installation?
//!
//! The same way as Steward's (its ADR 0023 and 0024). Pivot asks GitHub for
//! the newest release of its own repository and looks for the .deb made for
//! this Ubuntu release: a 26.10 .deb is only ever offered the next 26.10
//! .deb. The download is checked against the release's `SHA256SUMS`. Other
//! editions (the Arch package, built from source) are told that a newer
//! version exists, with a link to it, and install it their own way.
//!
//! Nothing is sent but the request itself (GitHub sees an address and the
//! "Pivot/<version>" user agent). When GitHub's API fails (60 requests an
//! hour per address, or blocked), the release's web page and its
//! `SHA256SUMS` are read instead. Every request goes through the system's
//! proxy setting.

#![forbid(unsafe_code)]

use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use gio::prelude::*;
use serde_json::Value;
use ureq::ResponseExt;

/// The repository releases come from.
pub const REPOSITORY: &str = "m-umair-khan-dev/pivot";
/// The package this .deb is, and the KWin plugin built for one KWin.
pub const PACKAGE: &str = "pivot";
pub const KWIN_PACKAGE: &str = "pivot-kwin";

/// GitHub's "latest release" address (drafts and pre-releases left out),
/// or, in a debug build, `PIVOT_UPDATE_URL` (the tests' own server).
pub fn latest_url() -> String {
    if let Some(url) = test_override("PIVOT_UPDATE_URL") {
        return url;
    }
    format!("https://api.github.com/repos/{REPOSITORY}/releases/latest")
}

/// The same release's web page, the fallback when the API fails. None when
/// the tests point Pivot at their own server.
pub fn latest_page_url() -> Option<String> {
    if test_override("PIVOT_UPDATE_URL").is_some() {
        return None;
    }
    Some(format!("https://github.com/{REPOSITORY}/releases/latest"))
}

/// A variable the tests set; ignored by release builds, so nobody can point
/// an installed Pivot at another server or installer.
pub fn test_override(name: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    } else {
        None
    }
}

/// How this copy of Pivot was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edition {
    /// The .deb for one Ubuntu release ("24.04", "26.10").
    Deb(String),
    /// The Arch package: pacman installs its updates.
    Arch,
    /// Built from source: nothing packaged to install.
    Source,
}

impl Edition {
    /// From the build's label (`PIVOT_EDITION`: "ubuntu-26.10", "arch").
    pub fn from_label(label: Option<&str>) -> Edition {
        match label.unwrap_or("").trim() {
            "arch" => Edition::Arch,
            other => match other.strip_prefix("ubuntu-") {
                Some(release) if is_release(release) => Edition::Deb(release.to_string()),
                _ => Edition::Source,
            },
        }
    }

    /// This build's edition (a debug build also reads `PIVOT_EDITION` at
    /// run time, for the tests).
    pub fn current() -> Edition {
        match test_override("PIVOT_EDITION") {
            Some(label) => Edition::from_label(Some(&label)),
            None => Edition::from_label(option_env!("PIVOT_EDITION")),
        }
    }

    pub fn id(&self) -> String {
        match self {
            Edition::Deb(release) => format!("ubuntu-{release}"),
            Edition::Arch => "arch".into(),
            Edition::Source => "source".into(),
        }
    }

    /// Whether Pivot can install its own updates here.
    pub fn installs(&self) -> bool {
        matches!(self, Edition::Deb(_))
    }
}

/// "24.04"-shaped: two numbers and a dot.
fn is_release(text: &str) -> bool {
    let mut parts = text.split('.');
    matches!((parts.next(), parts.next(), parts.next()),
             (Some(a), Some(b), None) if !a.is_empty() && !b.is_empty()
                 && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()))
}

/// Why a check found no release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// GitHub is limiting requests from this network.
    RateLimited,
    /// The computer's clock is so far off that the certificate looks wrong.
    Clock,
    /// No connection.
    Offline,
    Other(String),
}

impl Problem {
    pub fn id(&self) -> &'static str {
        match self {
            Problem::RateLimited => "rate-limited",
            Problem::Clock => "clock",
            Problem::Offline => "offline",
            Problem::Other(_) => "other",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::RateLimited => write!(f, "GitHub is limiting requests from this network"),
            Problem::Clock => write!(f, "the computer's clock is wrong"),
            Problem::Offline => write!(f, "no connection"),
            Problem::Other(text) => write!(f, "{text}"),
        }
    }
}

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
}

/// What GitHub says about a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub assets: Vec<Asset>,
}

/// Reads GitHub's release JSON. None for drafts, pre-releases and anything
/// without a version-shaped tag.
pub fn parse_release(json: &Value) -> Option<Release> {
    if json["draft"].as_bool() == Some(true) || json["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let version = json["tag_name"]
        .as_str()?
        .trim_start_matches('v')
        .to_string();
    parts(&version)?;
    let assets = json["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Asset {
                        name: a["name"].as_str()?.to_string(),
                        url: a["browser_download_url"].as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Release {
        version,
        page: json["html_url"].as_str().unwrap_or("").to_string(),
        assets,
    })
}

/// "0.2.0" as numbers; a pre-release ("0.3.0-rc1") is not offered.
fn parts(version: &str) -> Option<[u64; 3]> {
    if version.contains(['-', '+']) {
        return None;
    }
    let mut out = [0u64; 3];
    let mut count = 0;
    for (i, part) in version.split('.').enumerate() {
        if i >= 3 {
            return None;
        }
        out[i] = part.parse().ok()?;
        count += 1;
    }
    (count >= 2).then_some(out)
}

/// Whether `latest` is newer than `current` ("0.10.0" > "0.9.2").
pub fn is_newer(current: &str, latest: &str) -> bool {
    let current = current.split(['-', '+']).next().unwrap_or(current);
    match (parts(current), parts(latest)) {
        (Some(a), Some(b)) => b > a,
        _ => false,
    }
}

/// The .deb of `package` for Ubuntu `ubuntu` in a release, with the
/// release's SHA256SUMS. `kwin` picks the pivot-kwin build for that KWin
/// version (`pivot-kwin_0.2.0-1~ubuntu26.10+kwin6.7.5_amd64.deb`).
pub fn pick_deb(
    release: &Release,
    package: &str,
    ubuntu: &str,
    kwin: Option<&str>,
) -> Option<(Asset, Asset)> {
    let prefix = format!("{package}_");
    let tag = match kwin {
        Some(kwin) => format!("ubuntu{ubuntu}+kwin{kwin}_"),
        None => format!("ubuntu{ubuntu}_"),
    };
    let find = |test: &dyn Fn(&str) -> bool| release.assets.iter().find(|a| test(&a.name)).cloned();
    let deb = find(&|n| n.starts_with(&prefix) && n.ends_with("_amd64.deb") && n.contains(&tag))?;
    let sums = find(&|n| n == "SHA256SUMS")?;
    Some((deb, sums))
}

/// The sum for `file` in a SHA256SUMS text ("<hex>  <name>" lines).
pub fn expected_sum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let hex = fields.next()?;
        let name = fields.next()?.trim_start_matches('*');
        (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) && name == file)
            .then(|| hex.to_ascii_lowercase())
    })
}

/// SHA-256 of a file, lower-case hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256)
        .ok_or_else(|| std::io::Error::other("no SHA-256 in GLib"))?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        sum.update(&buffer[..read]);
    }
    Ok(sum.string().map(|s| s.to_string()).unwrap_or_default())
}

// --- the network ------------------------------------------------------------------

/// The proxy the system would use for `url` (GNOME's setting through GIO,
/// which also reads the `*_proxy` variables).
fn proxy_for(url: &str) -> Option<ureq::Proxy> {
    let found = gio::ProxyResolver::default()
        .lookup(url, gio::Cancellable::NONE)
        .ok()?;
    found
        .iter()
        .map(|p| p.as_str())
        .find(|p| *p != "direct://")
        .and_then(|p| ureq::Proxy::new(p).ok())
}

fn agent(url: &str, timeout: Duration, lenient: bool) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(10)
        .http_status_as_error(!lenient)
        .user_agent(concat!("Pivot/", env!("CARGO_PKG_VERSION")));
    if let Some(proxy) = proxy_for(url) {
        config = config.proxy(Some(proxy));
    }
    config.build().into()
}

/// What a failed request means for the person.
fn classify(error: &ureq::Error) -> Problem {
    use rustls::CertificateError as C;
    let clock = |e: &rustls::Error| {
        matches!(
            e,
            rustls::Error::InvalidCertificate(
                C::Expired
                    | C::ExpiredContext { .. }
                    | C::NotValidYet
                    | C::NotValidYetContext { .. }
            )
        )
    };
    match error {
        ureq::Error::Rustls(e) if clock(e) => Problem::Clock,
        ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::Timeout(_)
        | ureq::Error::Io(_)
        | ureq::Error::ConnectProxyFailed(_) => Problem::Offline,
        other => Problem::Other(other.to_string()),
    }
}

/// GETs `url` as text: (body, the address it ended at).
fn get_text(url: &str, accept: Option<&str>, limit: u64) -> Result<(String, String), Problem> {
    let mut request = agent(url, Duration::from_secs(20), true).get(url);
    if let Some(accept) = accept {
        request = request.header("Accept", accept);
    }
    let mut response = request.call().map_err(|e| classify(&e))?;
    let status = response.status().as_u16();
    if status == 429 || status == 403 {
        return Err(Problem::RateLimited);
    }
    if !(200..300).contains(&status) {
        return Err(Problem::Other(format!("http status: {status}")));
    }
    let landed = response.get_uri().to_string();
    let text = response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_string()
        .map_err(|e| classify(&e))?;
    Ok((text, landed))
}

/// The newest release: from GitHub's API or, when that fails for any reason
/// but the clock, from the release's web page.
pub fn check() -> Result<Release, Problem> {
    match fetch_latest(&latest_url()) {
        Ok(release) => Ok(release),
        Err(Problem::Clock) => Err(Problem::Clock),
        Err(first) => match latest_page_url() {
            Some(page) => fetch_from_page(&page).map_err(|_| first),
            None => Err(first),
        },
    }
}

fn fetch_latest(url: &str) -> Result<Release, Problem> {
    let (text, _) = get_text(url, Some("application/vnd.github+json"), 4 * 1024 * 1024)?;
    let json: Value = serde_json::from_str(&text).map_err(|e| Problem::Other(e.to_string()))?;
    parse_release(&json).ok_or_else(|| Problem::Other("no release in the answer".into()))
}

/// The newest release from its web page: it redirects to
/// `<base>/releases/tag/v<version>`, and the files are those its
/// SHA256SUMS lists.
fn fetch_from_page(url: &str) -> Result<Release, Problem> {
    let (_, landed) = get_text(url, None, 8 * 1024 * 1024)?;
    let (version, page, download) = release_from_address(&landed)
        .ok_or_else(|| Problem::Other(format!("no release at {landed}")))?;
    let (sums, _) = get_text(&format!("{download}SHA256SUMS"), None, 1024 * 1024)?;
    Ok(release_from_sums(&version, &page, &download, &sums))
}

/// `<base>/releases/tag/v0.2.0` as (version, page, download folder).
pub fn release_from_address(address: &str) -> Option<(String, String, String)> {
    let address = address.split(['?', '#']).next().unwrap_or(address);
    let (base, tag) = address.rsplit_once("/releases/tag/")?;
    let tag = tag.trim_end_matches('/');
    let version = tag.trim_start_matches('v').to_string();
    parts(&version)?;
    if tag.contains('/') {
        return None;
    }
    Some((
        version,
        address.to_string(),
        format!("{base}/releases/download/{tag}/"),
    ))
}

pub fn release_from_sums(version: &str, page: &str, download: &str, sums: &str) -> Release {
    let asset = |name: &str| Asset {
        name: name.to_string(),
        url: format!("{download}{name}"),
    };
    let mut assets: Vec<Asset> = sums
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|name| name.trim_start_matches('*'))
        .filter(|name| !name.is_empty() && !name.contains(['/', '\\']))
        .map(asset)
        .collect();
    assets.push(asset("SHA256SUMS"));
    Release {
        version: version.to_string(),
        page: page.to_string(),
        assets,
    }
}

/// Downloads `asset` into `folder` and checks it against `sums`. The file
/// gets its own name only once its checksum matches.
pub fn download(asset: &Asset, sums: &Asset, folder: &Path) -> Result<PathBuf, String> {
    if asset.name.is_empty() || asset.name.starts_with('.') || asset.name.contains(['/', '\\']) {
        return Err(format!("not a file name: {}", asset.name));
    }
    let list = agent(&sums.url, Duration::from_secs(30), false)
        .get(&sums.url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let expected = expected_sum(&list, &asset.name)
        .ok_or_else(|| format!("no checksum for {}", asset.name))?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = folder.join(&asset.name);
    let partial = folder.join(format!("{}.part", asset.name));
    let mut response = agent(&asset.url, Duration::from_secs(600), false)
        .get(&asset.url)
        .call()
        .map_err(|e| e.to_string())?;
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(512 * 1024 * 1024)
        .reader();
    let mut file = std::fs::File::create(&partial).map_err(|e| e.to_string())?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let actual = sha256_file(&partial).map_err(|e| e.to_string())?;
    if actual != expected {
        let _ = std::fs::remove_file(&partial);
        return Err(format!(
            "the download does not match its checksum ({actual})"
        ));
    }
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(names: &[&str]) -> Release {
        parse_release(&json!({
            "tag_name": "v0.2.0", "html_url": "https://example.invalid/r", "draft": false, "prerelease": false,
            "assets": names.iter().map(|n| json!({"name": n, "browser_download_url": format!("https://example.invalid/{n}")})).collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    #[test]
    fn editions_from_the_build_label() {
        assert_eq!(
            Edition::from_label(Some("ubuntu-26.10")),
            Edition::Deb("26.10".into())
        );
        assert_eq!(Edition::from_label(Some("arch")), Edition::Arch);
        assert_eq!(Edition::from_label(Some("ubuntu-latest")), Edition::Source);
        assert_eq!(Edition::from_label(None), Edition::Source);
        assert!(Edition::Deb("24.04".into()).installs());
        assert!(!Edition::Arch.installs() && !Edition::Source.installs());
    }

    #[test]
    fn the_deb_for_this_release_and_this_kwin() {
        let r = release(&[
            "pivot_0.2.0-1~ubuntu24.04_amd64.deb",
            "pivot_0.2.0-1~ubuntu26.10_amd64.deb",
            "pivot-kwin_0.2.0-1~ubuntu26.10+kwin6.7.5_amd64.deb",
            "SHA256SUMS",
        ]);
        let (deb, sums) = pick_deb(&r, PACKAGE, "26.10", None).unwrap();
        assert_eq!(deb.name, "pivot_0.2.0-1~ubuntu26.10_amd64.deb");
        assert_eq!(sums.name, "SHA256SUMS");
        assert!(pick_deb(&r, PACKAGE, "26.04", None).is_none());
        let (kwin, _) = pick_deb(&r, KWIN_PACKAGE, "26.10", Some("6.7.5")).unwrap();
        assert_eq!(
            kwin.name,
            "pivot-kwin_0.2.0-1~ubuntu26.10+kwin6.7.5_amd64.deb"
        );
        assert!(
            pick_deb(&r, KWIN_PACKAGE, "26.10", Some("6.8.0")).is_none(),
            "another KWin's plugin never"
        );
        assert!(
            pick_deb(
                &release(&["pivot_0.2.0-1~ubuntu26.10_amd64.deb"]),
                PACKAGE,
                "26.10",
                None
            )
            .is_none()
        );
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("0.9.2", "0.10.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.0", "0.2.0-rc1"));
        assert!(is_newer("0.1.0-1~ubuntu26.10", "0.1.1"));
    }

    #[test]
    fn drafts_and_pre_releases_are_not_offered() {
        assert!(parse_release(&json!({"tag_name": "v0.3.0", "draft": true})).is_none());
        assert!(parse_release(&json!({"tag_name": "v0.3.0", "prerelease": true})).is_none());
        assert!(parse_release(&json!({"tag_name": "nightly"})).is_none());
    }

    #[test]
    fn sums_and_the_page_fallback() {
        let sums = format!(
            "{}  pivot_0.2.0-1~ubuntu26.10_amd64.deb\n{}  other.deb\n",
            "A".repeat(64),
            "b".repeat(64)
        );
        assert_eq!(
            expected_sum(&sums, "pivot_0.2.0-1~ubuntu26.10_amd64.deb"),
            Some("a".repeat(64))
        );
        assert_eq!(expected_sum(&sums, "missing.deb"), None);
        let (version, _, download) =
            release_from_address("https://github.com/m-umair-khan-dev/pivot/releases/tag/v0.2.0")
                .unwrap();
        assert_eq!(version, "0.2.0");
        assert_eq!(
            download,
            "https://github.com/m-umair-khan-dev/pivot/releases/download/v0.2.0/"
        );
        let r = release_from_sums(&version, "page", &download, &sums);
        assert!(pick_deb(&r, PACKAGE, "26.10", None).is_some());
        assert!(release_from_address("https://github.com/x/y/releases/tag/v0.2.0-rc1").is_none());
    }
}
