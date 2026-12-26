fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winres::WindowsResource::new();
            let icon_path = "../icons/icon.ico";
            if std::path::Path::new(icon_path).exists() {
                res.set_icon(icon_path);
            }
            res.set("ProductName", "Chivalry Chess");
            res.set(
                "FileDescription",
                "Chivalry Chess — Pure Native Rust DX12/Vulkan 3D Chess & Lichess Client",
            );
            res.set("LegalCopyright", "Chivalry Chess");
            res.set("OriginalFilename", "ChivalryChess-PC-Native.exe");
            let _ = res.compile();
        }
    }
}
