fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set("ProductName", "Stage Manager")
            .set(
                "LegalCopyright",
                "Copyright (c) 2026 Stage Manager prototype contributors",
            )
            .set("FileDescription", "Stage Manager native window manager")
            .set("OriginalFilename", "stage-manager-prototype.exe")
            .compile()
            .expect("Compile Windows version metadata");
    }
}
