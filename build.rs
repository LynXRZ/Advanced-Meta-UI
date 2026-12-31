fn main() {
    let build_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    println!("cargo:rustc-env=APP_BUILD_UNIX_TS={build_ts}");

    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        let ver_u64: u64 = (0u64 << 48) | (2u64 << 32) | (0u64 << 16) | 0u64;
        res.set_version_info(winres::VersionInfo::FILEVERSION, ver_u64);
        res.set_version_info(winres::VersionInfo::PRODUCTVERSION, ver_u64);
        res.set("FileVersion", "0.2.0.0");
        res.set("ProductVersion", "0.2.0-Beta");
        res.set("ProductName", "Advanced Meta UI");
        res.set("FileDescription", "Advanced Meta UI");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres failed: {}", e);
        }
    }
}
