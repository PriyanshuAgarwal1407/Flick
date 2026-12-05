fn main() {
    // Windows Explorer / taskbar show the PE icon resource — not an SVG.
    #[cfg(windows)]
    {
        let ico =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/brand/flick.ico");
        if ico.is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(ico.to_str().expect("utf-8 icon path"));
            res.set("ProductName", "Flick");
            res.set("FileDescription", "Flick — local video player");
            res.set("CompanyName", "Priyanshu Agarwal");
            res.set("LegalCopyright", "Copyright (c) 2026 Priyanshu Agarwal");
            res.set("OriginalFilename", "flick.exe");
            // FileVersion / ProductVersion (four-part) for Explorer Details.
            let version = env!("CARGO_PKG_VERSION");
            let file_version = format!("{version}.0");
            res.set("FileVersion", &file_version);
            res.set("ProductVersion", version);
            if let Err(error) = res.compile() {
                println!("cargo:warning=Could not embed Windows icon: {error}");
            }
        } else {
            println!(
                "cargo:warning=Missing {}; run `node scripts/make-ico.mjs`",
                ico.display()
            );
        }
        println!("cargo:rerun-if-changed={}", ico.display());
    }
}
