//! Moving a whole Opera / Opera GX profile into bBrowser: saved passwords, cookies (signed-in
//! sessions), site storage (where many sites keep their tokens), form entries and open tabs.
//! Bookmarks and history go through `chromium.rs`, like for every other Chromium browser.
//!
//! Opera encrypts passwords and cookies with an AES key that Windows (DPAPI) only hands back to
//! the Windows account that created it, so this works for the user's own profile and no other.
//! Decrypted values stay in memory: passwords are re-encrypted with bBrowser's own key at once,
//! cookies go straight to WebView2, and neither is ever written to the log or to a file.
//!
//! Payment cards are deliberately not imported.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::crypto::{self, Key};
use super::{copy_db, open_db, ImportedLogin};

/// What still has to be moved, kept in `pending-import.json` across the restart. It names the
/// profile and the kinds of data, never the data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    /// Opera's profile folder, e.g. `…\Opera Software\Opera GX Stable\Default`.
    pub profile: PathBuf,
    pub passwords: bool,
    pub cookies: bool,
    pub site_data: bool,
    pub autofill: bool,
}

impl Job {
    pub fn is_empty(&self) -> bool {
        !(self.passwords || self.cookies || self.site_data || self.autofill)
    }

    /// `Local State`, which holds the encrypted key, sits next to the profile folder.
    pub fn local_state(&self) -> PathBuf {
        self.profile.parent().unwrap_or(&self.profile).join("Local State")
    }
}

/// Opera keeps its cookie database open for itself while it runs. Being able to open it is the
/// one check that covers Opera's background process too.
pub fn is_closed(profile: &Path) -> bool {
    let cookies = profile.join("Network/Cookies");
    !cookies.is_file() || std::fs::File::open(cookies).is_ok()
}

// ---------------------------------------------------------------------------------------------
// Passwords

/// The logins that could be read, and how many could not be decrypted.
pub fn read_logins(profile: &Path, key: &Key, scratch: &Path) -> Result<(Vec<ImportedLogin>, usize), String> {
    let conn = open_db(&copy_db(&profile.join("Login Data"), scratch, "opera-logins.sqlite")?)?;
    let mut stmt = conn
        .prepare("SELECT origin_url, signon_realm, username_value, password_value FROM logins WHERE blacklisted_by_user = 0")
        .map_err(|e| format!("Lecture des mots de passe impossible : {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                row.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default(),
            ))
        })
        .map_err(|e| format!("Lecture des mots de passe impossible : {e}"))?;
    let (mut logins, mut failed) = (Vec::new(), 0);
    for (origin, realm, username, value) in rows.filter_map(Result::ok) {
        match crypto::decrypt_v10(key, &value).and_then(|p| String::from_utf8(p).ok()) {
            Some(password) => {
                logins.push(ImportedLogin { origin: if origin.is_empty() { realm } else { origin }, username, password })
            }
            None => failed += 1,
        }
    }
    Ok((logins, failed))
}

// ---------------------------------------------------------------------------------------------
// Cookies

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SameSite {
    None,
    Lax,
    Strict,
}

#[derive(Clone, PartialEq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// ".example.com" for a whole domain, "example.com" for that host only.
    pub domain: String,
    pub path: String,
    /// Unix seconds; `None` for a cookie that lasts until the browser closes.
    pub expires: Option<f64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: SameSite,
}

#[derive(Default)]
pub struct Cookies {
    pub items: Vec<Cookie>,
    /// Could not be decrypted.
    pub failed: usize,
    /// Tied to the page they were embedded in; WebView2 has no way to set those.
    pub partitioned: usize,
}

/// From this version of the cookie database on, the encrypted text starts with the SHA-256 of
/// the cookie's host.
const HOST_HASH_SINCE: i64 = 24;
const HOST_HASH_LEN: usize = 32;

/// `now` (Unix seconds) leaves out cookies that have expired.
pub fn read_cookies(profile: &Path, key: &Key, scratch: &Path, now: u64) -> Result<Cookies, String> {
    let conn = open_db(&copy_db(&profile.join("Network/Cookies"), scratch, "opera-cookies.sqlite")?)?;
    let err = |e: rusqlite::Error| format!("Lecture des cookies impossible : {e}");
    let version: i64 = conn
        .query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut stmt = conn
        .prepare(
            "SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly, samesite, \
             has_expires, top_frame_site_key FROM cookies",
        )
        .map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    let mut out = Cookies::default();
    while let Some(row) = rows.next().map_err(err)? {
        let expires_utc: i64 = row.get(5).map_err(err)?;
        let has_expires: bool = row.get(9).map_err(err)?;
        let expires = has_expires.then(|| expires_utc as f64 / 1e6 - super::chromium::WINDOWS_TO_UNIX_SECS as f64);
        if expires.is_some_and(|t| t <= now as f64) {
            continue;
        }
        if !row.get::<_, String>(10).map_err(err)?.is_empty() {
            out.partitioned += 1;
            continue;
        }
        let encrypted: Vec<u8> = row.get(3).map_err(err)?;
        let value = if encrypted.is_empty() {
            Some(row.get::<_, String>(2).map_err(err)?)
        } else {
            crypto::decrypt_v10(key, &encrypted)
                .and_then(|p| if version >= HOST_HASH_SINCE { p.get(HOST_HASH_LEN..).map(<[u8]>::to_vec) } else { Some(p) })
                .and_then(|p| String::from_utf8(p).ok())
        };
        let Some(value) = value else {
            out.failed += 1;
            continue;
        };
        out.items.push(Cookie {
            domain: row.get(0).map_err(err)?,
            name: row.get(1).map_err(err)?,
            value,
            path: row.get(4).map_err(err)?,
            expires,
            secure: row.get(6).map_err(err)?,
            http_only: row.get(7).map_err(err)?,
            same_site: match row.get::<_, i64>(8).map_err(err)? {
                0 => SameSite::None,
                2 => SameSite::Strict,
                // 1 is Lax; -1 ("not said") is treated as Lax by Chromium.
                _ => SameSite::Lax,
            },
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Site storage

/// Copies Local Storage and IndexedDB into bBrowser's own WebView2 profile. Must run before
/// WebView2 starts. Returns how many sites' databases were copied.
///
/// Local Storage is one database for all sites, so it can only be taken whole: what bBrowser had
/// is moved to `backup`. IndexedDB has a folder per site, and sites bBrowser already has are kept.
pub fn copy_site_data(profile: &Path, own_profile: &Path, backup: &Path) -> Result<usize, String> {
    let source = profile.join("Local Storage/leveldb");
    if source.is_dir() {
        let target = own_profile.join("Local Storage/leveldb");
        // Copied next to the target first: a failed copy must not leave bBrowser without either.
        let incoming = own_profile.join("Local Storage/leveldb-import");
        let _ = std::fs::remove_dir_all(&incoming);
        copy_dir(&source, &incoming)?;
        if target.is_dir() {
            let _ = std::fs::remove_dir_all(backup);
            std::fs::create_dir_all(backup).map_err(|e| e.to_string())?;
            std::fs::rename(&target, backup.join("Local Storage")).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&incoming, &target).map_err(|e| e.to_string())?;
    }

    let mut sites = 0;
    let Ok(entries) = std::fs::read_dir(profile.join("IndexedDB")) else { return Ok(sites) };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        // "https_example.com_0.indexeddb.leveldb", and ".blob" for its files. The rest belongs to
        // Opera's own pages and extensions.
        let web = name.starts_with("https_") || name.starts_with("http_");
        let Some(site) = name.strip_suffix(".indexeddb.leveldb").filter(|_| web) else { continue };
        let target_dir = own_profile.join("IndexedDB");
        let target = target_dir.join(&name);
        if target.exists() {
            continue;
        }
        copy_dir(&entry.path(), &target)?;
        let blobs = format!("{site}.indexeddb.blob");
        let blob_source = profile.join("IndexedDB").join(&blobs);
        if blob_source.is_dir() {
            copy_dir(&blob_source, &target_dir.join(&blobs))?;
        }
        sites += 1;
    }
    Ok(sites)
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("Copie impossible de {} : {e}", from.display());
    std::fs::create_dir_all(to).map_err(err)?;
    for entry in std::fs::read_dir(from).map_err(err)? {
        let entry = entry.map_err(err)?;
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(err)?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if entry.file_name() != "LOCK" {
            std::fs::copy(entry.path(), target).map_err(err)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Form entries

/// Adds what the user typed in forms (names, e-mail addresses, searches) to bBrowser's own
/// `Web Data`. Must run before WebView2 starts.
pub fn copy_autofill(profile: &Path, own_web_data: &Path, scratch: &Path) -> Result<usize, String> {
    if !own_web_data.is_file() {
        return Err("La base de saisie automatique de WebView2 n'existe pas encore.".into());
    }
    let err = |e: rusqlite::Error| format!("Import de la saisie automatique impossible : {e}");
    let source = open_db(&copy_db(&profile.join("Web Data"), scratch, "opera-webdata.sqlite")?)?;
    let own = open_db(own_web_data)?;
    let mut stmt = source
        .prepare("SELECT name, value, value_lower, date_created, date_last_used, count FROM autofill")
        .map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    let tx = own.unchecked_transaction().map_err(err)?;
    let mut added = 0;
    while let Some(r) = rows.next().map_err(err)? {
        added += tx
            .execute(
                "INSERT OR IGNORE INTO autofill (name, value, value_lower, date_created, date_last_used, count) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    r.get::<_, rusqlite::types::Value>(0).map_err(err)?,
                    r.get::<_, rusqlite::types::Value>(1).map_err(err)?,
                    r.get::<_, rusqlite::types::Value>(2).map_err(err)?,
                    r.get::<_, rusqlite::types::Value>(3).map_err(err)?,
                    r.get::<_, rusqlite::types::Value>(4).map_err(err)?,
                    r.get::<_, rusqlite::types::Value>(5).map_err(err)?,
                ],
            )
            .map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(added)
}

// ---------------------------------------------------------------------------------------------
// Open tabs

#[derive(Clone, Debug, PartialEq)]
pub struct OpenTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
}

/// The tabs of Opera's last session that had any web page open.
pub fn read_open_tabs(profile: &Path) -> Vec<OpenTab> {
    let Ok(entries) = std::fs::read_dir(profile.join("Sessions")) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Session_")))
        .collect();
    // The name ends in the time the session started, always with the same number of digits.
    files.sort();
    files
        .iter()
        .rev()
        .filter_map(|p| std::fs::read(p).ok())
        .map(|bytes| parse_session(&bytes))
        .find(|tabs| !tabs.is_empty())
        .unwrap_or_default()
}

/// Commands of Chromium's session log (`session_service_commands.cc`) that matter here. The log
/// replays everything that happened: the state is whatever is left at the end.
mod command {
    pub const SET_TAB_WINDOW: u8 = 0;
    pub const SET_TAB_INDEX: u8 = 2;
    pub const PRUNED_FROM_BACK: u8 = 5;
    pub const UPDATE_NAVIGATION: u8 = 6;
    pub const SET_SELECTED_NAVIGATION: u8 = 7;
    pub const SET_PINNED: u8 = 12;
    pub const TAB_CLOSED: u8 = 16;
    pub const WINDOW_CLOSED: u8 = 17;
}

#[derive(Default)]
struct TabState {
    window: i32,
    position: i32,
    pinned: bool,
    /// The navigation being shown, by its index.
    selected: i32,
    pages: BTreeMap<i32, (String, String)>,
}

pub fn parse_session(bytes: &[u8]) -> Vec<OpenTab> {
    // "SNSS", then a version: 1 and 3 are plain, 2 and 4 are encrypted.
    let version = i32_at(bytes, 4);
    if !bytes.starts_with(b"SNSS") || !matches!(version, Some(1 | 3)) {
        return Vec::new();
    }
    let mut tabs: HashMap<i32, TabState> = HashMap::new();
    let mut closed_windows = BTreeSet::new();
    let mut at = 8;
    while let Some(head) = bytes.get(at..at + 2) {
        let size = usize::from(u16::from_le_bytes([head[0], head[1]]));
        at += 2;
        // The browser may have been stopped in the middle of the last command.
        let Some(record) = bytes.get(at..at + size).filter(|r| !r.is_empty()) else { break };
        at += size;
        let (id, data) = (record[0], &record[1..]);
        let (Some(first), second) = (i32_at(data, 0), i32_at(data, 4)) else { continue };
        match (id, second) {
            (command::SET_TAB_WINDOW, Some(tab)) => {
                closed_windows.remove(&first);
                tabs.entry(tab).or_default().window = first;
            }
            (command::SET_TAB_INDEX, Some(position)) => tabs.entry(first).or_default().position = position,
            (command::SET_SELECTED_NAVIGATION, Some(index)) => tabs.entry(first).or_default().selected = index,
            (command::PRUNED_FROM_BACK, Some(count)) => {
                tabs.entry(first).or_default().pages.retain(|&i, _| i < count);
            }
            (command::SET_PINNED, _) => tabs.entry(first).or_default().pinned = data.get(4).is_some_and(|&b| b != 0),
            (command::TAB_CLOSED, _) => {
                tabs.remove(&first);
            }
            (command::WINDOW_CLOSED, _) => {
                closed_windows.insert(first);
            }
            (command::UPDATE_NAVIGATION, _) => {
                if let Some((tab, index, url, title)) = parse_navigation(data) {
                    tabs.entry(tab).or_default().pages.insert(index, (url, title));
                }
            }
            _ => {}
        }
    }

    let mut open: Vec<TabState> = tabs.into_values().filter(|t| !closed_windows.contains(&t.window)).collect();
    open.sort_by_key(|t| (t.window, t.position));
    open.into_iter()
        .filter_map(|t| {
            let (url, title) = t.pages.get(&t.selected).or_else(|| t.pages.values().next_back())?.clone();
            let web = url.starts_with("http://") || url.starts_with("https://");
            web.then_some(OpenTab { url, title, pinned: t.pinned })
        })
        .collect()
}

fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    data.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A pickled navigation: payload size, tab, index, URL (UTF-8), title (UTF-16). Every field starts
/// on a multiple of four bytes.
fn parse_navigation(data: &[u8]) -> Option<(i32, i32, String, String)> {
    let (tab, index) = (i32_at(data, 4)?, i32_at(data, 8)?);
    let url_len = usize::try_from(i32_at(data, 12)?).ok()?;
    let url = String::from_utf8(data.get(16..16usize.checked_add(url_len)?)?.to_vec()).ok()?;
    let title_at = 16 + url_len.next_multiple_of(4);
    let title = i32_at(data, title_at)
        .and_then(|n| usize::try_from(n).ok()?.checked_mul(2))
        .and_then(|n| data.get(title_at + 4..(title_at + 4).checked_add(n)?))
        .map(|b| b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<u16>>())
        .map(|units| String::from_utf16_lossy(&units))
        .unwrap_or_default();
    Some((tab, index, url, title))
}

#[cfg(test)]
mod tests {
    use super::super::test_dir;
    use super::*;

    const KEY: Key = [7u8; 32];

    fn command(id: u8, data: &[u8]) -> Vec<u8> {
        let mut out = ((data.len() + 1) as u16).to_le_bytes().to_vec();
        out.push(id);
        out.extend_from_slice(data);
        out
    }

    fn ints(values: &[i32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn navigation(tab: i32, index: i32, url: &str, title: &str) -> Vec<u8> {
        let mut data = ints(&[0, tab, index, url.len() as i32]);
        data.extend_from_slice(url.as_bytes());
        data.resize(data.len().next_multiple_of(4), 0);
        let units: Vec<u16> = title.encode_utf16().collect();
        data.extend(ints(&[units.len() as i32]));
        data.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        command(command::UPDATE_NAVIGATION, &data)
    }

    fn session(commands: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"SNSS".to_vec();
        out.extend(ints(&[3]));
        out.extend(commands.concat());
        out
    }

    #[test]
    fn session_log_gives_the_tabs_left_open_in_order() {
        let log = session(&[
            command(command::SET_TAB_WINDOW, &ints(&[1, 10])),
            command(command::SET_TAB_WINDOW, &ints(&[1, 11])),
            command(command::SET_TAB_WINDOW, &ints(&[1, 12])),
            command(command::SET_TAB_WINDOW, &ints(&[2, 13])),
            command(command::SET_TAB_INDEX, &ints(&[10, 1])),
            command(command::SET_TAB_INDEX, &ints(&[11, 0])),
            navigation(10, 0, "https://a.com/first", "First"),
            navigation(10, 1, "https://a.com/élan", "Été"),
            command(command::SET_SELECTED_NAVIGATION, &ints(&[10, 1])),
            navigation(11, 0, "https://b.com/", "B"),
            command(command::SET_PINNED, &[11, 0, 0, 0, 1, 0, 0, 0]),
            navigation(12, 0, "https://closed.com/", "closed tab"),
            command(command::TAB_CLOSED, &ints(&[12, 0, 0, 0])),
            navigation(13, 0, "https://gone.com/", "closed window"),
            command(command::WINDOW_CLOSED, &ints(&[2, 0, 0, 0])),
        ]);
        let expected = vec![
            OpenTab { url: "https://b.com/".into(), title: "B".into(), pinned: true },
            OpenTab { url: "https://a.com/élan".into(), title: "Été".into(), pinned: false },
        ];
        assert_eq!(parse_session(&log), expected);
        // Cut anywhere, it must neither panic nor invent tabs.
        for end in 0..log.len() {
            assert!(parse_session(&log[..end]).len() <= 4);
        }
    }

    #[test]
    fn going_back_shows_the_earlier_page_and_internal_pages_are_left_out() {
        let log = session(&[
            navigation(1, 0, "https://a.com/", "A"),
            navigation(1, 1, "https://b.com/", "B"),
            command(command::SET_SELECTED_NAVIGATION, &ints(&[1, 0])),
            navigation(2, 0, "opera://startpage/", "Start"),
        ]);
        let urls: Vec<String> = parse_session(&log).into_iter().map(|t| t.url).collect();
        assert_eq!(urls, vec!["https://a.com/"]);
    }

    #[test]
    fn encrypted_or_foreign_session_files_give_nothing() {
        let mut encrypted = session(&[navigation(1, 0, "https://a.com/", "A")]);
        encrypted[4] = 4;
        assert!(parse_session(&encrypted).is_empty());
        assert!(parse_session(b"not a session").is_empty());
    }

    #[test]
    fn cookies_are_decrypted_and_the_unusable_ones_counted() {
        let dir = test_dir("opera-cookies");
        std::fs::create_dir_all(dir.join("Network")).unwrap();
        let conn = rusqlite::Connection::open(dir.join("Network/Cookies")).unwrap();
        conn.execute_batch(
            "CREATE TABLE meta(key TEXT, value TEXT); INSERT INTO meta VALUES('version','24');
             CREATE TABLE cookies(host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT,
               expires_utc INT, is_secure INT, is_httponly INT, samesite INT, has_expires INT, top_frame_site_key TEXT);",
        )
        .unwrap();
        let sealed = |value: &str| {
            let mut plain = vec![0xAB; HOST_HASH_LEN];
            plain.extend_from_slice(value.as_bytes());
            crypto::encrypt_v10(&KEY, &plain).unwrap()
        };
        let later = (2_000_000_000 + super::super::chromium::WINDOWS_TO_UNIX_SECS) * 1_000_000;
        let past = (1_000_000_000 + super::super::chromium::WINDOWS_TO_UNIX_SECS) * 1_000_000;
        let add = |name: &str, blob: Vec<u8>, expires: i64, has: bool, same_site: i64, partition: &str| {
            conn.execute(
                "INSERT INTO cookies VALUES('.a.com', ?1, '', ?2, '/', ?3, 1, 1, ?4, ?5, ?6)",
                rusqlite::params![name, blob, expires, same_site, has, partition],
            )
            .unwrap();
        };
        add("sid", sealed("secret"), later, true, 0, "");
        add("session", sealed("s"), 0, false, -1, "");
        add("old", sealed("x"), past, true, 1, "");
        add("embedded", sealed("x"), later, true, 0, "https://b.com");
        add("broken", crypto::encrypt_v10(&[1u8; 32], b"x").unwrap(), later, true, 1, "");
        drop(conn);

        let got = read_cookies(&dir, &KEY, &dir.join("scratch"), 1_800_000_000).unwrap();
        assert_eq!((got.items.len(), got.failed, got.partitioned), (2, 1, 1));
        let sid = &got.items[0];
        assert!(sid.name == "sid" && sid.value == "secret" && sid.expires == Some(2_000_000_000.0));
        assert!(sid.secure && sid.http_only && sid.same_site == SameSite::None);
        assert!(got.items[1].expires.is_none() && got.items[1].same_site == SameSite::Lax);
    }

    #[test]
    fn logins_are_read_with_operas_key() {
        let dir = test_dir("opera-logins");
        let conn = rusqlite::Connection::open(dir.join("Login Data")).unwrap();
        conn.execute_batch(
            "CREATE TABLE logins(origin_url TEXT, signon_realm TEXT, username_value TEXT, password_value BLOB, blacklisted_by_user INT);",
        )
        .unwrap();
        let mut add = |realm: &str, blob: Vec<u8>, never: bool| {
            conn.execute(
                "INSERT INTO logins VALUES(?1, ?1, 'me', ?2, ?3)",
                rusqlite::params![realm, blob, never],
            )
            .unwrap();
        };
        add("https://a.com/", crypto::encrypt_v10(&KEY, "pâsse".as_bytes()).unwrap(), false);
        add("https://b.com/", crypto::encrypt_v10(&[1u8; 32], b"x").unwrap(), false);
        add("https://never.com/", Vec::new(), true);
        let (logins, failed) = read_logins(&dir, &KEY, &dir.join("scratch")).unwrap();
        assert_eq!(failed, 1);
        assert_eq!(
            logins,
            vec![ImportedLogin { origin: "https://a.com/".into(), username: "me".into(), password: "pâsse".into() }]
        );
    }

    #[test]
    fn site_data_replaces_local_storage_and_keeps_sites_already_there() {
        let dir = test_dir("opera-site-data");
        let (opera, own, backup) = (dir.join("opera"), dir.join("own"), dir.join("backup"));
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(opera.join("Local Storage/leveldb/000001.log"), "opera");
        write(opera.join("Local Storage/leveldb/LOCK"), "");
        write(opera.join("IndexedDB/https_a.com_0.indexeddb.leveldb/CURRENT"), "opera");
        write(opera.join("IndexedDB/https_a.com_0.indexeddb.blob/1/00/1"), "blob");
        write(opera.join("IndexedDB/https_b.com_0.indexeddb.leveldb/CURRENT"), "opera");
        write(opera.join("IndexedDB/chrome-extension_x_0.indexeddb.leveldb/CURRENT"), "opera");
        write(own.join("Local Storage/leveldb/000001.log"), "own");
        write(own.join("IndexedDB/https_b.com_0.indexeddb.leveldb/CURRENT"), "own");

        assert_eq!(copy_site_data(&opera, &own, &backup), Ok(1));
        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
        assert_eq!(read(own.join("Local Storage/leveldb/000001.log")), "opera");
        assert!(!own.join("Local Storage/leveldb/LOCK").exists());
        assert_eq!(read(backup.join("Local Storage/000001.log")), "own");
        assert_eq!(read(own.join("IndexedDB/https_a.com_0.indexeddb.blob/1/00/1")), "blob");
        assert_eq!(read(own.join("IndexedDB/https_b.com_0.indexeddb.leveldb/CURRENT")), "own");
        assert!(!own.join("IndexedDB/chrome-extension_x_0.indexeddb.leveldb").exists());
    }

    #[test]
    fn autofill_entries_are_added_once() {
        let dir = test_dir("opera-autofill");
        std::fs::create_dir_all(dir.join("opera")).unwrap();
        let table = "CREATE TABLE autofill(name TEXT, value TEXT, value_lower TEXT, date_created INT, date_last_used INT, count INT, PRIMARY KEY(name, value));";
        let opera = rusqlite::Connection::open(dir.join("opera/Web Data")).unwrap();
        opera.execute_batch(table).unwrap();
        opera.execute_batch("INSERT INTO autofill VALUES('city','Lyon','lyon',1,2,3),('city','Nice','nice',1,2,3);").unwrap();
        let own = dir.join("Web Data");
        assert!(copy_autofill(&dir.join("opera"), &own, &dir.join("scratch")).is_err());
        rusqlite::Connection::open(&own).unwrap().execute_batch(table).unwrap();
        assert_eq!(copy_autofill(&dir.join("opera"), &own, &dir.join("scratch")), Ok(2));
        assert_eq!(copy_autofill(&dir.join("opera"), &own, &dir.join("scratch")), Ok(0));
    }
}
