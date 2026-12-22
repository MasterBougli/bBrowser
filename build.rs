fn main() {
    // The icon, version info and DPI/UTF-8 manifest are a Windows-only resource.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/bbrowser.rc");
        println!("cargo:rerun-if-changed=assets/app.manifest");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        embed_resource::compile("assets/bbrowser.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("embedding Windows resources failed");
    }
}
