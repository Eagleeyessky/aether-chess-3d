fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../icons/icon.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("../icons/icon.ico");
        res.set("ProductName", "Chivalry Chess");
        res.set("FileDescription", "Chivalry Chess — 4K 3D, HD-2D & Lichess Chess");
        res.set("CompanyName", "Chivalry Chess Tabletop");
        res.set("LegalCopyright", "Chivalry Chess Tabletop");
        res.compile().expect("Failed to embed Windows icon & version resources");
    }
}
