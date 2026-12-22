//! The interface's texts, one `lang/<code>.toml` file per language. `tr!("key")` gives a text in the
//! language in use, `tr!("key", name = value)` fills its `{name}` too.
//!
//! To add a language, copy `lang/fr.toml`, translate it and add it to [`BUILT_IN`]. A file dropped
//! in `data/lang` does the same, or replaces a built-in one, without compiling anything.

use std::collections::HashMap;
use std::fmt::Display;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

type Texts = HashMap<String, String>;

/// French comes first: it is what a text missing from another language falls back to.
const BUILT_IN: [(&str, &str); 2] = [("fr", include_str!("../lang/fr.toml")), ("en", include_str!("../lang/en.toml"))];

static LANGUAGES: OnceLock<Vec<(String, Texts)>> = OnceLock::new();
static CURRENT: RwLock<Option<&'static Texts>> = RwLock::new(None);

macro_rules! tr {
    ($key:literal) => { $crate::i18n::text($key) };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::text($key), &[$((stringify!($name), &$value as &dyn std::fmt::Display)),+])
    };
}
pub(crate) use tr;

fn languages() -> &'static [(String, Texts)] {
    LANGUAGES.get_or_init(|| built_in().collect())
}

fn built_in() -> impl Iterator<Item = (String, Texts)> {
    BUILT_IN.iter().map(|(code, file)| (code.to_string(), toml::from_str(file).expect("built-in language file")))
}

/// Reads the languages, the user's own files included. Returns the files that could not be read.
pub fn load(dir: &Path) -> Vec<String> {
    let mut all: Vec<_> = built_in().collect();
    let mut errors = Vec::new();
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(code) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".toml")) else { continue };
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
            Ok(texts) => match all.iter_mut().find(|(c, _)| c == code) {
                Some((_, existing)) => existing.extend::<Texts>(texts),
                None => all.push((code.to_string(), texts)),
            },
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    let _ = LANGUAGES.set(all);
    errors
}

/// Switches to a language: a code such as "fr", or "auto" for the one Windows is in.
pub fn select(code: &str, system: &str) {
    let find = |code: &str| languages().iter().find(|(c, _)| c == code).map(|(_, texts)| texts);
    let wanted = if code == "auto" { system.split(['-', '_']).next().unwrap_or_default() } else { code };
    *CURRENT.write().unwrap() = find(wanted).or_else(|| find("en"));
}

/// Every language as (code, its own name).
pub fn available() -> Vec<(&'static str, &'static str)> {
    languages().iter().map(|(code, texts)| (code.as_str(), texts.get("language").map_or(code.as_str(), String::as_str))).collect()
}

/// The text behind a key; French when the language in use lacks it, the key itself as a last resort.
pub fn text(key: &'static str) -> &'static str {
    let current = *CURRENT.read().unwrap();
    current.and_then(|texts| texts.get(key)).or_else(|| languages()[0].1.get(key)).map_or(key, String::as_str)
}

pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find('}') else { break };
        match values.iter().find(|(name, _)| *name == &rest[1..end]) {
            Some((_, value)) => out.push_str(&value.to_string()),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(text: &str) -> Vec<&str> {
        let mut found: Vec<_> = text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect();
        found.sort();
        found.dedup();
        found
    }

    #[test]
    fn every_language_has_every_text() {
        let all: Vec<_> = built_in().collect();
        let (_, french) = &all[0];
        for (code, texts) in &all[1..] {
            for (key, text) in french {
                let other = texts.get(key).unwrap_or_else(|| panic!("{code}.toml lacks {key}"));
                assert_eq!(placeholders(text), placeholders(other), "{code}.toml: {key}");
            }
            assert_eq!(texts.len(), french.len(), "{code}.toml has texts fr.toml lacks");
        }
    }

    #[test]
    fn every_key_in_the_code_exists() {
        fn visit(dir: &Path, french: &Texts) {
            for path in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
                if path.is_dir() {
                    visit(&path, french);
                } else if !path.ends_with("i18n.rs") {
                    let code = std::fs::read_to_string(&path).unwrap().replace("include_str!", "");
                    for (key, rest) in code.split("tr!(\"").skip(1).filter_map(|p| p.split_once('"')) {
                        let text = french.get(key).unwrap_or_else(|| panic!("{}: {key} is not in fr.toml", path.display()));
                        let values: String = rest.chars().take(300).collect();
                        for name in placeholders(text) {
                            assert!(values.contains(&format!("{name} =")), "{}: {key} is not given {name}", path.display());
                        }
                    }
                }
            }
        }
        visit(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &built_in().next().unwrap().1);
    }

    #[test]
    fn every_key_in_the_interface_exists() {
        let french = built_in().next().unwrap().1;
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        for file in [ui.clone(), ui.join("pages")].iter().flat_map(|d| std::fs::read_dir(d).unwrap().flatten()).map(|e| e.path()) {
            if file.extension().is_some_and(|e| e == "slint") {
                for key in std::fs::read_to_string(&file).unwrap().split(" T.").skip(1) {
                    let key: String = key.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                    assert!(french.contains_key(&key.replace('-', "_")), "{}: {key} is not in fr.toml", file.display());
                }
            }
        }
    }

    #[test]
    fn fills_placeholders() {
        assert_eq!(fill("{a} sur {b}, {a} {inconnu}", &[("a", &1), ("b", &"x")]), "1 sur x, 1 {inconnu}");
        assert_eq!(fill("sans fin {", &[]), "sans fin {");
        // Text that comes from a page is never read as a placeholder.
        assert_eq!(fill("{name} {e}", &[("name", &"{e}"), ("e", &2)]), "{e} 2");
    }
}
