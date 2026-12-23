fn main() {
    // The icon, version info and DPI/UTF-8 manifest are a Windows-only resource.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/bbrowser.rc");
        println!("cargo:rerun-if-changed=assets/app.manifest");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        // The version Windows shows for the exe comes from Cargo.toml, through a header the .rc includes.
        let [major, minor, patch] = ["MAJOR", "MINOR", "PATCH"].map(|part| std::env::var(format!("CARGO_PKG_VERSION_{part}")).expect("set by Cargo"));
        let out = std::env::var("OUT_DIR").expect("set by Cargo");
        let header = format!("#define VERSION_NUMBERS {major},{minor},{patch},0\n#define VERSION_TEXT \"{major}.{minor}.{patch}.0\"\n");
        std::fs::write(std::path::Path::new(&out).join("version.h"), header).expect("writing version.h failed");
        embed_resource::compile("assets/bbrowser.rc", embed_resource::ParamsIncludeDirs([&out]))
            .manifest_optional()
            .expect("embedding Windows resources failed");
    }
}
