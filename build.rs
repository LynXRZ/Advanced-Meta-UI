fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        // winres already derives the numeric FILEVERSION/PRODUCTVERSION (0,1,2,0) from Cargo.
        res.set("FileVersion", concat!(env!("CARGO_PKG_VERSION"), ".0"));
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("ProductName", "Advanced Meta UI");
        res.set("FileDescription", "Advanced Meta UI");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres failed: {}", e);
        }
    }
}
