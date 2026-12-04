fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "YTDownloader");
        res.set("FileDescription", "YouTube Audio & Video Downloader");
        res.set("OriginalFilename", "YTDownloader.exe");
        res.set("InternalName", "YTDownloader");
        res.set("CompanyName", "hmy0901");
        res.set("FileVersion", "7.4.2.0");
        res.set("ProductVersion", "7.4.2.0");
        res.set("LegalCopyright", "Copyright (C) 2024-2026 hmy0901");

        // Use requireAdministrator in release builds; keep asInvoker in debug/test so `cargo test` runs unprivileged.
        let level = if std::env::var("PROFILE").as_deref() == Ok("release") {
            "requireAdministrator"
        } else {
            "asInvoker"
        };

        res.set_manifest(&format!(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{level}" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>"#
        ));
        res.compile().expect("Failed to compile Windows resources");
    }
}
