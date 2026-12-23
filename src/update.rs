//! Checking GitHub Releases for a newer build, and swapping the executable at the next start.
//!
//! Windows will not let a running program be overwritten, but it does allow it to be *renamed*.
//! So a download is staged next to the data directory, and at the next start — before any window
//! exists — the running exe is renamed aside and the staged one takes its place.

use std::path::{Path, PathBuf};

use crate::i18n::tr;

/// Where releases are published.
const RELEASES_API: &str = "https://api.github.com/repos/MasterBougli/bBrowser/releases/latest";
/// The same for people, when the update has to be done by hand.
pub const RELEASES_PAGE: &str = "https://github.com/MasterBougli/bBrowser/releases/latest";

/// A release newer than what is running.
#[derive(Clone, Debug, PartialEq)]
pub struct Available {
    pub version: String,
    /// Direct download URL of the bare `bBrowser.exe` asset, if the release has one.
    pub exe_url: Option<String>,
    /// What GitHub says the SHA-256 of that file is, in lowercase hexadecimal.
    pub sha256: Option<String>,
    /// Where its signature is, once the author has made it.
    pub signature_url: Option<String>,
}

/// Splits "v1.2.3" into numbers, ignoring anything that is not a number.
fn version_parts(version: &str) -> Vec<u32> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map(|part| part.chars().take_while(char::is_ascii_digit).collect::<String>())
        .take_while(|digits| !digits.is_empty())
        .filter_map(|digits| digits.parse().ok())
        .collect()
}

/// True when `candidate` is a strictly newer version than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (a, b) = (version_parts(candidate), version_parts(current));
    if a.is_empty() {
        return false;
    }
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Reads a GitHub "latest release" response, returning it only when it is newer than `current`.
/// The updater needs its plain `.exe` asset; the zip is for people.
pub fn parse_release(json: &str, current: &str) -> Option<Available> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if value.get("draft").and_then(serde_json::Value::as_bool).unwrap_or(false) {
        return None;
    }
    let version = value.get("tag_name").and_then(serde_json::Value::as_str)?.to_string();
    if !is_newer(&version, current) {
        return None;
    }
    let asset = |wanted: &str| {
        value.get("assets").and_then(serde_json::Value::as_array).into_iter().flatten().find(|asset| {
            asset.get("name").and_then(serde_json::Value::as_str).is_some_and(|name| name.eq_ignore_ascii_case(wanted))
        })
    };
    let (exe, signature) = (asset("bBrowser.exe"), asset("bBrowser.exe.sig"));
    let text = |key: &str| exe.and_then(|asset| asset.get(key)).and_then(serde_json::Value::as_str);
    Some(Available {
        version,
        exe_url: text("browser_download_url").map(str::to_string),
        sha256: text("digest").and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase),
        signature_url: signature.and_then(|s| s.get("browser_download_url")).and_then(serde_json::Value::as_str).map(str::to_string),
    })
}

/// Whether the program can be replaced: its folder may be one only an administrator writes to.
pub fn can_replace(exe: &Path) -> Result<(), String> {
    let probe = exe.with_extension("probe");
    std::fs::write(&probe, b"").map_err(|e| tr!("program_folder_read_only", e = e))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// Where a downloaded build waits for the next start.
pub fn staged_exe(data_dir: &Path) -> PathBuf {
    data_dir.join("update").join("bBrowser.exe")
}

/// The name the outgoing executable is renamed to.
fn retired_exe(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

/// Result of trying to install a staged update at startup.
#[derive(Debug, PartialEq)]
pub enum Applied {
    /// Nothing was waiting.
    Nothing,
    /// The executable was replaced; the caller should relaunch and exit.
    Replaced,
    Failed(String),
}

/// Installs a staged update over `exe`. Call this before creating any window.
pub fn apply_staged(data_dir: &Path, exe: &Path) -> Applied {
    // A leftover from a previous update: it is no longer running, so it can go now.
    let _ = std::fs::remove_file(retired_exe(exe));

    let staged = staged_exe(data_dir);
    if !staged.is_file() {
        return Applied::Nothing;
    }
    // Refuse to install something that is obviously not a program.
    match std::fs::metadata(&staged) {
        Ok(meta) if meta.len() > 1024 => {}
        _ => {
            let _ = std::fs::remove_file(&staged);
            return Applied::Failed(tr!("incomplete_download_deleted").into());
        }
    }

    let retired = retired_exe(exe);
    if let Err(e) = std::fs::rename(exe, &retired) {
        let _ = std::fs::remove_file(&staged);
        return Applied::Failed(tr!("cannot_move_old_version", e = e));
    }
    match std::fs::rename(&staged, exe).or_else(|_| std::fs::copy(&staged, exe).map(|_| ())) {
        Ok(()) => {
            let _ = std::fs::remove_file(&staged);
            Applied::Replaced
        }
        Err(e) => {
            // Put the old one back so the browser still starts.
            let _ = std::fs::rename(&retired, exe);
            let _ = std::fs::remove_file(&staged);
            Applied::Failed(tr!("cannot_install_new_version", e = e))
        }
    }
}

/// Whether the author has yet to sign this version, which takes a moment after it is published.
#[cfg(windows)]
pub fn waits_for_signature(release: &Available) -> bool {
    crate::signature::is_required() && release.signature_url.is_none()
}

/// Downloads `release` into the staging slot. Windows-only: it needs WinHTTP.
#[cfg(windows)]
pub fn download(release: &Available, data_dir: &Path) -> Result<(), String> {
    let url = release.exe_url.as_deref().ok_or(tr!("release_without_program"))?;
    // 200 MB is far more than the real binary and still bounded.
    let bytes = crate::net::get(url, "application/octet-stream", 200 * 1024 * 1024)?;
    if bytes.len() < 1024 || &bytes[..2] != b"MZ" {
        return Err(tr!("downloaded_file_not_windows_program").into());
    }
    if release.sha256.as_ref().is_some_and(|expected| sha256(&bytes).as_ref() != Some(expected)) {
        return Err(tr!("downloaded_file_damaged").into());
    }
    if crate::signature::is_required() {
        let signature = release.signature_url.as_deref().ok_or(tr!("update_not_signed")).map_err(str::to_string)?;
        let signature = crate::net::get(signature, "application/octet-stream", 4096)?;
        let print = sha256(&bytes).unwrap_or_default();
        if !crate::signature::is_valid(&release.version, &print, &String::from_utf8_lossy(&signature)) {
            return Err(tr!("update_badly_signed").into());
        }
    }
    let staged = staged_exe(data_dir);
    if let Some(parent) = staged.parent() {
        std::fs::create_dir_all(parent).map_err(|e| tr!("cannot_create_update_folder", e = e))?;
    }
    crate::paths::write_atomic(&staged, &bytes).map_err(|e| tr!("cannot_write_update", e = e))
}

/// In lowercase hexadecimal; `None` if Windows cannot compute it.
#[cfg(windows)]
pub fn sha256(bytes: &[u8]) -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut hash = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash) }.is_ok().then(|| hash.iter().map(|b| format!("{b:02x}")).collect())
}

/// Asks GitHub whether there is a newer release. Windows-only: it needs WinHTTP.
#[cfg(windows)]
pub fn check(current: &str) -> Result<Option<Available>, String> {
    // Only builds for trying things out may be sent elsewhere.
    let elsewhere = std::env::var("BBROWSER_RELEASES").ok().filter(|_| cfg!(debug_assertions));
    let address = elsewhere.as_deref().unwrap_or(RELEASES_API);
    // GitHub answers 404 as long as nothing was released.
    let body = crate::net::get_if_found(address, "application/vnd.github+json", 4 * 1024 * 1024)?;
    Ok(body.and_then(|body| parse_release(&String::from_utf8_lossy(&body), current)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_ordering() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("v0.2", "0.1.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        // Garbage never counts as an upgrade.
        assert!(!is_newer("", "0.1.0"));
        assert!(!is_newer("latest", "0.1.0"));
    }

    const RELEASE: &str = r#"{
        "tag_name": "v0.3.0",
        "draft": false,
        "assets": [
            {"name": "bBrowser-windows-x64.zip", "browser_download_url": "https://x/zip"},
            {"name": "bBrowser.exe", "browser_download_url": "https://x/exe", "digest": "sha256:AB12"}
        ]
    }"#;

    #[test]
    fn picks_the_exe_asset_of_a_newer_release() {
        let found = parse_release(RELEASE, "0.1.0").unwrap();
        assert_eq!(found, Available { version: "v0.3.0".into(), exe_url: Some("https://x/exe".into()), sha256: Some("ab12".into()), signature_url: None });
    }

    #[test]
    fn ignores_releases_that_are_not_upgrades() {
        assert!(parse_release(RELEASE, "0.3.0").is_none());
        assert!(parse_release(RELEASE, "1.0.0").is_none());
    }

    #[test]
    fn ignores_drafts_and_tells_of_releases_without_an_exe() {
        let draft = RELEASE.replace("\"draft\": false", "\"draft\": true");
        assert!(parse_release(&draft, "0.1.0").is_none());
        let zip_only = r#"{"tag_name":"v9.0.0","assets":[{"name":"x.zip","browser_download_url":"https://x/zip"}]}"#;
        assert_eq!(parse_release(zip_only, "0.1.0"), Some(Available { version: "v9.0.0".into(), exe_url: None, sha256: None, signature_url: None }));
        assert!(parse_release("not json", "0.1.0").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn hashes_like_everyone_else() {
        assert_eq!(sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn tells_a_folder_it_cannot_write_to() {
        let dir = scratch("probe");
        assert_eq!(can_replace(&dir.join("bBrowser.exe")), Ok(()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing is left behind");
        assert!(can_replace(&dir.join("missing").join("bBrowser.exe")).is_err());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lb-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nothing_staged_is_not_an_error() {
        let dir = scratch("none");
        let exe = dir.join("bBrowser.exe");
        std::fs::write(&exe, b"MZ current").unwrap();
        assert_eq!(apply_staged(&dir, &exe), Applied::Nothing);
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZ current");
    }

    #[test]
    fn a_staged_build_replaces_the_running_one() {
        let dir = scratch("apply");
        let exe = dir.join("bBrowser.exe");
        std::fs::write(&exe, b"MZ old").unwrap();
        let staged = staged_exe(&dir);
        std::fs::create_dir_all(staged.parent().unwrap()).unwrap();
        std::fs::write(&staged, vec![b'M'; 2048]).unwrap();

        assert_eq!(apply_staged(&dir, &exe), Applied::Replaced);
        assert_eq!(std::fs::read(&exe).unwrap().len(), 2048);
        assert!(!staged.exists(), "the staging slot is cleared");

        // The retired copy is removed on the following start.
        assert_eq!(apply_staged(&dir, &exe), Applied::Nothing);
        assert!(!retired_exe(&exe).exists());
    }

    #[test]
    fn a_truncated_download_is_discarded_and_the_old_build_kept() {
        let dir = scratch("short");
        let exe = dir.join("bBrowser.exe");
        std::fs::write(&exe, b"MZ good").unwrap();
        let staged = staged_exe(&dir);
        std::fs::create_dir_all(staged.parent().unwrap()).unwrap();
        std::fs::write(&staged, b"tiny").unwrap();

        assert!(matches!(apply_staged(&dir, &exe), Applied::Failed(_)));
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZ good");
        assert!(!staged.exists());
    }
}
