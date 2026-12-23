//! What the user chose for one site: the parts of its pages to hide, JavaScript without compilation,
//! and no forced dark look. Kept per host, like the zoom.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::url_input::host_of;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    /// CSS selectors of the parts to hide.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// Scripts are run without being compiled: slower, but most attacks on the engine need its compiler.
    pub strict: bool,
    /// Left out of the forced dark look.
    pub keep_colors: bool,
}

#[derive(Default)]
pub struct SiteRules {
    file: PathBuf,
    sites: RefCell<BTreeMap<String, Site>>,
    dirty: Cell<bool>,
}

impl SiteRules {
    pub fn load(file: &Path) -> Self {
        let sites = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file: file.to_path_buf(), sites: RefCell::new(sites), dirty: Cell::new(false) }
    }

    pub fn get(&self, host: &str) -> Site {
        self.sites.borrow().get(host).cloned().unwrap_or_default()
    }

    pub fn change(&self, host: &str, change: impl FnOnce(&mut Site)) {
        let mut site = self.get(host);
        change(&mut site);
        let mut sites = self.sites.borrow_mut();
        if site == Site::default() {
            sites.remove(host);
        } else {
            sites.insert(host.to_string(), site);
        }
        self.dirty.set(true);
    }

    pub fn save_if_dirty(&self) {
        if !self.dirty.get() {
            return;
        }
        let Ok(json) = serde_json::to_vec_pretty(&*self.sites.borrow()) else { return };
        self.dirty.set(crate::paths::write_atomic(&self.file, &json).is_err());
    }

    /// The hosts whose scripts are not to be compiled.
    pub fn strict_hosts(&self) -> Vec<String> {
        self.sites.borrow().iter().filter(|(_, s)| s.strict).map(|(host, _)| host.clone()).collect()
    }

    /// The script that hides the chosen parts of this page, before anything of the page itself.
    pub fn hide_script(&self, url: &str) -> Option<String> {
        let host = host_of(url)?;
        let hidden = self.get(&host).hidden;
        if hidden.is_empty() {
            return None;
        }
        let css: String = hidden.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect();
        Some(format!(
            "(() => {{\nif (location.hostname !== {}) return;\nconst sheet = new CSSStyleSheet();\nsheet.replaceSync({});\n\
             document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];\n}})();",
            serde_json::json!(host),
            serde_json::json!(css)
        ))
    }
}

/// Whether what the page answered can be used as a selector: it comes from the page, and must not be
/// able to become a style of its own.
pub fn is_selector(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 1000 && !text.contains(['{', '}', '<', '@', ';', '\n']) && !text.contains("/*")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_kept_per_host_and_dropped_when_empty() {
        let file = std::env::temp_dir().join(format!("bbrowser-sites-{}.json", std::process::id()));
        let rules = SiteRules::load(&file);
        rules.change("a.fr", |s| s.hidden.push(".pub".into()));
        rules.change("b.fr", |s| s.strict = true);
        rules.save_if_dirty();
        let again = SiteRules::load(&file);
        assert_eq!(again.strict_hosts(), ["b.fr"]);
        assert!(again.hide_script("https://a.fr/x").unwrap().contains(".pub{display:none!important}"));
        assert!(again.hide_script("https://b.fr/").is_none());
        again.change("a.fr", |s| s.hidden.clear());
        assert!(again.sites.borrow().get("a.fr").is_none());
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_page_cannot_pass_a_style_for_a_selector() {
        assert!(is_selector("#ad > div:nth-of-type(2)"));
        for bad in ["", "a{color:red}", "@import x", "a;b", "a/*", "</style>"] {
            assert!(!is_selector(bad), "{bad}");
        }
    }
}
