fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../icons/icon.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("../icons/icon.ico");
        res.set("ProductName", "CROWNBREAKER");
        res.set("FileDescription", "CROWNBREAKER — 4K 3D, HD-2D & Lichess Chess");
        res.set("CompanyName", "Crownbreaker Tabletop");
        res.set("LegalCopyright", "Crownbreaker Tabletop");
        res.compile().expect("Failed to embed Windows icon & version resources");
    }
}
