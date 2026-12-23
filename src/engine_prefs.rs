//! Settings of the engine that WebView2 has no call for: they are written in its profile before it
//! starts.

use std::path::Path;

use serde_json::{json, Map, Value};

const BLOCK: u8 = 2;

/// Has the engine run the scripts of these hosts without compiling them, and of no other.
pub fn set_strict_hosts(webview_data: &Path, hosts: &[String]) -> std::io::Result<()> {
    let file = webview_data.join("EBWebView").join("Default").join("Preferences");
    let mut prefs = match std::fs::read(&file) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !hosts.is_empty() => json!({}),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if !with_strict_hosts(&mut prefs, hosts) {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    crate::paths::write_atomic(&file, &serde_json::to_vec(&prefs)?)
}

/// Whether that changed anything.
fn with_strict_hosts(prefs: &mut Value, hosts: &[String]) -> bool {
    let wanted: Map<String, Value> =
        hosts.iter().map(|h| (format!("https://{h}:443,*"), json!({ "last_modified": "13400000000000000", "setting": BLOCK }))).collect();
    let mut at = prefs;
    for key in ["profile", "content_settings", "exceptions"] {
        if at.get(key).is_none_or(|v| !v.is_object()) {
            if wanted.is_empty() || !at.is_object() {
                return false;
            }
            at[key] = json!({});
        }
        at = &mut at[key];
    }
    let same = match at.get("javascript_jit").and_then(Value::as_object) {
        Some(now) => now.keys().eq(wanted.keys()),
        None => wanted.is_empty(),
    };
    if !same {
        at["javascript_jit"] = Value::Object(wanted);
    }
    !same
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hosts_change() {
        let mut prefs = json!({ "profile": { "name": "x" }, "other": 1.5 });
        assert!(!with_strict_hosts(&mut prefs, &[]));
        assert!(with_strict_hosts(&mut prefs, &["a.fr".into()]));
        assert!(!with_strict_hosts(&mut prefs, &["a.fr".into()]));
        assert_eq!(prefs["profile"]["content_settings"]["exceptions"]["javascript_jit"]["https://a.fr:443,*"]["setting"], 2);
        assert_eq!((&prefs["profile"]["name"], &prefs["other"]), (&json!("x"), &json!(1.5)));
        assert!(with_strict_hosts(&mut prefs, &[]));
        assert_eq!(prefs["profile"]["content_settings"]["exceptions"]["javascript_jit"], json!({}));
    }
}
