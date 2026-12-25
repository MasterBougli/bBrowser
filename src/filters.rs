//! The ad blocker: Brave's filter engine, fed with uBlock Origin's lists, scriptlets and stand-ins.
//!
//! The lists are downloaded every few days and compiled once into `filters/engine.dat`; every start
//! just reads that file. Until the first download is done, only the domains of `adblock` are blocked.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::resources::{PermissionMask, Resource};
use adblock::Engine;
use base64::Engine as _;

const CDN: [&str; 2] = ["https://ublockorigin.pages.dev/", "https://cdn.jsdelivr.net/gh/uBlockOrigin/uAssetsCDN@main/"];
/// Path on the CDN, and whether the list may use the "trusted" scriptlets: only uBlock's own may.
const LISTS: [(&str, bool); 7] = [
    ("filters/filters.min.txt", true),
    ("filters/quick-fixes.min.txt", true),
    ("filters/privacy.min.txt", true),
    ("filters/badware.min.txt", true),
    ("filters/unbreak.min.txt", true),
    ("thirdparties/easylist.txt", false),
    ("thirdparties/easyprivacy.txt", false),
];
const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 3600);
/// Made by `tools/scriptlets.mjs`.
const RESOURCES: &str = include_str!("../assets/filters/scriptlets.json");

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Allow,
    Block,
    /// Answer with this harmless stand-in, so that a page which insists on the file keeps working.
    Replace { mime: String, body: Vec<u8> },
}

pub struct Filters {
    file: PathBuf,
    engine: RefCell<Option<Engine>>,
}

impl Filters {
    pub fn load(dir: &Path) -> Self {
        let filters = Self { file: dir.join("engine.dat"), engine: RefCell::new(None) };
        filters.reload();
        filters
    }

    /// Reads the compiled lists again, after an update.
    pub fn reload(&self) {
        let Ok(bytes) = std::fs::read(&self.file) else { return };
        let mut engine = Engine::default();
        if engine.deserialize(&bytes).is_ok() {
            engine.use_resources(resources());
            *self.engine.borrow_mut() = Some(engine);
        } else {
            // Compiled by another version of the engine: made again from the lists.
            let _ = std::fs::remove_file(&self.file);
        }
    }

    pub fn is_ready(&self) -> bool {
        self.engine.borrow().is_some()
    }

    pub fn needs_update(&self) -> bool {
        let age = std::fs::metadata(&self.file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        age.is_none_or(|age| age > MAX_AGE)
    }

    /// What to do with a request for `url` made by `page`. `kind` is a filter-list type: "script",
    /// "image", "xhr", "sub_frame"…
    pub fn check(&self, url: &str, page: &str, kind: &str) -> Verdict {
        let engine = self.engine.borrow();
        let Some(engine) = engine.as_ref() else { return Verdict::Allow };
        let Ok(request) = Request::new(url, page, kind, "GET") else { return Verdict::Allow };
        let result = engine.check_network_request(&request);
        if !result.should_block() {
            return Verdict::Allow;
        }
        result.redirect.as_deref().and_then(data_url).unwrap_or(Verdict::Block)
    }

    /// The script that hides what the lists hide on this site and runs their scriptlets, before
    /// anything of the page itself.
    pub fn page_script(&self, url: &str) -> Option<String> {
        let engine = self.engine.borrow();
        let host = crate::url_input::host_of(url)?;
        let found = engine.as_ref()?.url_cosmetic_resources(url);
        if found.hide_selectors.is_empty() && found.injected_script.is_empty() {
            return None;
        }
        // One rule each: a selector this engine does not know then only loses itself.
        let css: String = found.hide_selectors.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect();
        Some(format!(
            "(() => {{\nif (location.hostname !== {}) return;\nconst scriptletGlobals = {{}};\n\
             const sheet = new CSSStyleSheet();\nsheet.replaceSync({});\n\
             document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];\n{}\n}})();",
            serde_json::json!(host),
            serde_json::json!(css),
            found.injected_script
        ))
    }
}

/// Downloads the lists and compiles them. Takes seconds: not for the UI thread.
pub fn update(dir: &Path) -> Result<(), String> {
    let mut lists = Vec::new();
    for (path, trusted) in LISTS {
        let mut last_error = String::new();
        let text = CDN.iter().find_map(|cdn| {
            let answer = crate::net::get(&format!("{cdn}{path}"), "text/plain", 32 << 20);
            answer.and_then(|b| String::from_utf8(b).map_err(|e| e.to_string())).map_err(|e| last_error = e).ok()
        });
        lists.push((text.ok_or(last_error)?, trusted));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&dir.join("engine.dat"), &compile(lists)).map_err(|e| e.to_string())
}

fn compile(lists: impl IntoIterator<Item = (String, bool)>) -> Vec<u8> {
    let mut set = FilterSet::new(false);
    for (text, trusted) in lists {
        let permissions = PermissionMask::from_bits(trusted as u8);
        let _ = set.add_filter_list(text, ParseOptions { permissions, ..Default::default() });
    }
    Engine::new_with_filter_set(set).serialize()
}

fn resources() -> Vec<Resource> {
    serde_json::from_str(RESOURCES).expect("assets/filters/scriptlets.json")
}

/// Takes `data:<mime>;base64,<body>` apart.
fn data_url(url: &str) -> Option<Verdict> {
    let (mime, body) = url.strip_prefix("data:")?.split_once(";base64,")?;
    let body = base64::engine::general_purpose::STANDARD.decode(body).ok()?;
    Some(Verdict::Replace { mime: mime.into(), body })
}

/// The headers that let the page read a stand-in. A request made with cookies is only satisfied when the answer
/// names its site: with "*" it fails, and a page that looks for an ad blocker notices.
pub fn allowed_reader(kind: &str, referrer: &str) -> String {
    let site = referrer.split('/').take(3).collect::<Vec<_>>().join("/");
    if kind == "xhr" && site.starts_with("http") {
        format!("Access-Control-Allow-Origin: {site}\r\nAccess-Control-Allow-Credentials: true")
    } else {
        "Access-Control-Allow-Origin: *".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filters(rules: &str, trusted: bool) -> Filters {
        let mut engine = Engine::default();
        engine.deserialize(&compile([(rules.to_string(), trusted)])).unwrap();
        engine.use_resources(resources());
        Filters { file: PathBuf::new(), engine: RefCell::new(Some(engine)) }
    }

    #[test]
    fn a_stand_in_names_the_site_that_asked() {
        let named = allowed_reader("xhr", "https://www.youtube.com/watch?v=x");
        assert_eq!(named, "Access-Control-Allow-Origin: https://www.youtube.com\r\nAccess-Control-Allow-Credentials: true");
        assert_eq!(allowed_reader("xhr", ""), "Access-Control-Allow-Origin: *");
        assert_eq!(allowed_reader("script", "https://www.youtube.com/"), "Access-Control-Allow-Origin: *");
    }

    #[test]
    fn blocks_allows_and_replaces() {
        let f = filters("||ads.example^$third-party\n@@||ads.example/ok.js\n||ads.example/gpt.js$script,redirect=noop.js\n", true);
        let page = "https://news.example.org/";
        assert_eq!(f.check("https://ads.example/a.js", page, "script"), Verdict::Block);
        assert_eq!(f.check("https://ads.example/ok.js", page, "script"), Verdict::Allow);
        assert_eq!(f.check("https://news.example.org/a.js", page, "script"), Verdict::Allow);
        assert!(matches!(f.check("https://ads.example/gpt.js", page, "script"), Verdict::Replace { mime, .. } if mime == "application/javascript"));
    }

    #[test]
    fn scriptlets_and_hidden_elements_are_for_their_site_only() {
        let f = filters("site.example##.banner\nsite.example##+js(set, adsOn, false)\n", true);
        let script = f.page_script("https://site.example/page").unwrap();
        assert!(script.contains(".banner{display:none!important}") && script.contains("adsOn"));
        assert!(f.page_script("https://other.example/").is_none());
    }

    #[test]
    fn only_trusted_lists_get_trusted_scriptlets() {
        let rule = "site.example##+js(trusted-set-cookie, a, b)\n";
        assert!(filters(rule, true).page_script("https://site.example/").is_some());
        assert!(filters(rule, false).page_script("https://site.example/").is_none_or(|s| !s.contains("trustedSetCookie")));
    }

    #[test]
    fn nothing_is_blocked_before_the_lists_arrive() {
        let f = Filters { file: PathBuf::new(), engine: RefCell::new(None) };
        assert_eq!(f.check("https://doubleclick.net/", "https://a.example/", "script"), Verdict::Allow);
        assert!(!f.is_ready() && f.needs_update());
    }
}
