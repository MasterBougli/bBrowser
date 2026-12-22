//! Compiles the `.slint` files. Their texts are `T.some-key`; the `T` global is generated here from
//! the keys they use, with French as the default, so a text is only ever written in `lang/*.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn main() {
    let texts: BTreeMap<String, String> =
        toml::from_str(&std::fs::read_to_string("../lang/fr.toml").expect("lang/fr.toml")).expect("lang/fr.toml");
    println!("cargo:rerun-if-changed=../lang/fr.toml");

    let mut keys = BTreeSet::new();
    collect_keys(Path::new("."), &mut keys);
    let mut slint = String::from("export global T {\n");
    let mut rust = String::from("/// Puts every text of the interface in the language `text` gives them in.\npub fn set_texts(t: &T<'_>, text: impl Fn(&'static str) -> &'static str) {\n");
    for key in keys {
        let default = texts.get(&key).unwrap_or_else(|| panic!("T.{key} is used in a .slint file but {key} is not in lang/fr.toml"));
        slint += &format!("    in property <string> {key}: {default:?};\n");
        rust += &format!("    t.set_{key}(text({key:?}).into());\n");
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    write(&out.join("text.slint"), &(slint + "}\n"));
    write(&out.join("texts.rs"), &(rust + "}\n"));

    // On every host, so the markup is validated even where the browser itself cannot be built.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into()).with_include_paths(vec![out]);
    slint_build::compile_with_config("app.slint", config).expect("Slint UI build failed");
}

fn collect_keys(dir: &Path, keys: &mut BTreeSet<String>) {
    for path in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
        if path.is_dir() {
            collect_keys(&path, keys);
        } else if path.extension().is_some_and(|e| e == "slint") {
            println!("cargo:rerun-if-changed={}", path.display());
            let code = std::fs::read_to_string(&path).unwrap();
            for (at, _) in code.match_indices("T.") {
                let before = code[..at].chars().next_back().unwrap_or(' ');
                let key: String = code[at + 2..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                if !before.is_alphanumeric() && before != '-' && before != '_' && key.starts_with(|c: char| c.is_ascii_lowercase()) {
                    keys.insert(key.replace('-', "_"));
                }
            }
        }
    }
}

/// Leaves an unchanged file alone, so that nothing is compiled again for it.
fn write(path: &Path, text: &str) {
    if std::fs::read_to_string(path).ok().as_deref() != Some(text) {
        std::fs::write(path, text).unwrap();
    }
}
