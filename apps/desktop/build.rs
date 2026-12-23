fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../../assets/clutch.ico");
        winresource::WindowsResource::new()
            .set_icon("../../assets/clutch.ico")
            .set("ProductName", "Clutch")
            .set("FileDescription", "Clutch gaming companion")
            .set("OriginalFilename", "clutch.exe")
            .set("LegalCopyright", "Copyright 2026 Vaishnav Pandey")
            .compile()
            .expect("embed the Windows application icon and version");
    }
}
