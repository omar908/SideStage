fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=assets/branding/SideStage.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/branding/SideStage.ico")
            .set("ProductName", "SideStage")
            .set(
                "LegalCopyright",
                "Copyright (c) 2026 Stage Manager prototype contributors",
            )
            .set("FileDescription", "SideStage native window manager")
            .set("OriginalFilename", "SideStage.exe")
            .compile()
            .expect("Compile Windows version metadata");
    }
}
