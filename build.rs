fn main() {
    let build_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    println!("cargo:rustc-env=APP_BUILD_UNIX_TS={build_ts}");

    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=Cargo.toml");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let major: u64 = env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap_or(0);
        let minor: u64 = env!("CARGO_PKG_VERSION_MINOR").parse().unwrap_or(0);
        let patch: u64 = env!("CARGO_PKG_VERSION_PATCH").parse().unwrap_or(0);
        let ver_u64: u64 = (major << 48) | (minor << 32) | (patch << 16);
        let file_ver = format!("{major}.{minor}.{patch}.0");
        let prod_ver = env!("CARGO_PKG_VERSION");

        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set_version_info(winres::VersionInfo::FILEVERSION, ver_u64);
        res.set_version_info(winres::VersionInfo::PRODUCTVERSION, ver_u64);
        res.set("FileVersion", &file_ver);
        res.set("ProductVersion", prod_ver);
        res.set("ProductName", "Advanced Meta UI");
        res.set("FileDescription", "Advanced Meta UI");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres failed: {}", e);
        }
    }
}
