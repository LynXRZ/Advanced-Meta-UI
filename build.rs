fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        let ver_u64: u64 = (0u64 << 48) | (1u64 << 32) | (2u64 << 16) | 3u64;
        res.set_version_info(winres::VersionInfo::FILEVERSION, ver_u64);
        res.set_version_info(winres::VersionInfo::PRODUCTVERSION, ver_u64);
        res.set("FileVersion", "0.1.2.3");
        res.set("ProductVersion", "0.1.2.3");
        res.set("ProductName", "Advanced Meta UI");
        res.set("FileDescription", "Advanced Meta UI");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres failed: {}", e);
        }
    }
}
