#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rust_embed::RustEmbed;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Icon, Window, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

#[derive(RustEmbed)]
#[folder = "www/"]
struct WebAssets;

const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../icons/icon-192.png");

const INIT_BRIDGE_SCRIPT: &str = r#"
(function() {
  if (window.ChivalryChessDesktop) return;
  window.ChivalryChessNative = {
    openExternalUrl: function(url) {
      if (typeof url === 'string' && (url.indexOf('https://') === 0 || url.indexOf('http://') === 0)) {
        window.ipc.postMessage('open:' + url);
      }
    }
  };
  window.ChivalryChessDesktop = {
    isDesktop: true,
    runtime: 'rust',
    platform: 'win32',
    toggleFullscreen: function() {
      window.ipc.postMessage('fullscreen');
    }
  };
})();
"#;

#[derive(Debug)]
enum UserEvent {
    ToggleFullscreen,
    OAuthCallback(String),
}

struct WindowState {
    width: f64,
    height: f64,
    maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1440.0,
            height: 900.0,
            maximized: false,
        }
    }
}

fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("ChivalryChess");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn load_window_state(data_dir: &Path) -> WindowState {
    let mut state = WindowState::default();
    let path = data_dir.join("window-state.txt");
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "width" => {
                        if let Ok(n) = v.trim().parse::<f64>() {
                            if (820.0..=7680.0).contains(&n) {
                                state.width = n;
                            }
                        }
                    }
                    "height" => {
                        if let Ok(n) = v.trim().parse::<f64>() {
                            if (540.0..=4320.0).contains(&n) {
                                state.height = n;
                            }
                        }
                    }
                    "maximized" => {
                        state.maximized = v.trim() == "true";
                    }
                    _ => {}
                }
            }
        }
    }
    state
}

fn save_window_state(data_dir: &Path, window: &Window) {
    let maximized = window.is_maximized();
    let scale = window.scale_factor().max(0.5);
    let phys = window.inner_size();
    let logical_w = (phys.width as f64 / scale).clamp(820.0, 7680.0).round();
    let logical_h = (phys.height as f64 / scale).clamp(540.0, 4320.0).round();
    let content = format!(
        "width={}\nheight={}\nmaximized={}\n",
        logical_w, logical_h, maximized
    );
    let _ = fs::write(data_dir.join("window-state.txt"), content);
}

fn load_window_icon() -> Option<Icon> {
    let mut decoder = png::Decoder::new(Cursor::new(WINDOW_ICON_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in bytes.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

#[cfg(target_os = "windows")]
fn apply_windows_dark_titlebar(window: &Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

    let hwnd = window.hwnd() as HWND;
    let dark: i32 = 1;
    unsafe {
        // Windows 11 & Windows 10 20H1+ (DWMWA_USE_IMMERSIVE_DARK_MODE = 20)
        let hr = DwmSetWindowAttribute(
            hwnd,
            20,
            &dark as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if hr != 0 {
            // Fallback for older Windows 10 1903/1909 builds (attribute 19)
            let _ = DwmSetWindowAttribute(
                hwnd,
                19,
                &dark as *const i32 as *const core::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_windows_dark_titlebar(_window: &Window) {}

#[cfg(target_os = "windows")]
fn show_error_dialog(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let msg_w: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            msg_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn show_error_dialog(_title: &str, _message: &str) {}

// Parse dotted numeric version directory names (e.g. "159.0.4402.55") so we always pick the newest runtime
fn parse_version_tuple(name: &str) -> Option<Vec<u32>> {
    let mut parts = Vec::new();
    for seg in name.split('.') {
        parts.push(seg.parse::<u32>().ok()?);
    }
    if parts.is_empty() { None } else { Some(parts) }
}

// Auto-discover installed WebView2 / Edge runtime folders on Windows when EdgeUpdate registry keys are missing
fn discover_webview2_folders() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            roots.push(dir.join("WebView2"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        roots.push(local.join("Microsoft").join("EdgeWebView").join("Application"));
        roots.push(local.join("Microsoft").join("Edge").join("Application"));
        roots.push(local.join("Microsoft").join("Edge SxS").join("Application"));
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from) {
        roots.push(pf86.join("Microsoft").join("EdgeWebView").join("Application"));
        roots.push(pf86.join("Microsoft").join("Edge").join("Application"));
        roots.push(pf86.join("Microsoft").join("Edge Beta").join("Application"));
        roots.push(pf86.join("Microsoft").join("Edge Dev").join("Application"));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
        roots.push(pf.join("Microsoft").join("EdgeWebView").join("Application"));
        roots.push(pf.join("Microsoft").join("Edge").join("Application"));
    }

    let mut found: Vec<PathBuf> = Vec::new();
    for root in roots {
        if root.join("msedgewebview2.exe").is_file() {
            found.push(root);
            continue;
        }
        let Ok(entries) = fs::read_dir(&root) else { continue };
        let mut versioned: Vec<(Vec<u32>, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join("msedgewebview2.exe").is_file() {
                let ver = entry
                    .file_name()
                    .to_str()
                    .and_then(parse_version_tuple)
                    .unwrap_or_else(|| vec![0]);
                versioned.push((ver, path));
            }
        }
        versioned.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, p) in versioned {
            found.push(p);
        }
    }
    found
}

fn build_webview(
    window: &Window,
    web_context: &mut WebContext,
    server_url: &str,
    proxy: &EventLoopProxy<UserEvent>,
) -> wry::Result<wry::WebView> {
    let ipc_proxy = proxy.clone();
    WebViewBuilder::with_web_context(web_context)
        .with_background_color((10, 12, 18, 255))
        .with_initialization_script(INIT_BRIDGE_SCRIPT)
        .with_ipc_handler(move |req| {
            let msg = req.body().as_str();
            if msg == "fullscreen" {
                let _ = ipc_proxy.send_event(UserEvent::ToggleFullscreen);
            } else if let Some(url) = msg.strip_prefix("open:") {
                open_external_url(url);
            }
        })
        .with_new_window_req_handler(|url: String| {
            open_external_url(&url);
            false
        })
        .with_url(server_url)
        .build(window)
}

#[cfg(target_os = "windows")]
fn open_external_url(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn open_external_url(_url: &str) {}

fn js_string_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn mime_for_path(path: &str) -> &'static str {
    let ext = path
        .rsplit('.')
        .next()
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn write_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_http_client(mut stream: TcpStream, port: u16, proxy: EventLoopProxy<UserEvent>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    let req_str = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");

    if method != "GET" && method != "HEAD" {
        write_http_response(&mut stream, "405 Method Not Allowed", "text/plain", b"Method Not Allowed");
        return;
    }

    let (raw_path, raw_query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (raw_target, None),
    };

    // Intercept Lichess OAuth2 PKCE loopback redirect returned from the user's system browser
    if let Some(q) = raw_query {
        let has_oauth = q.contains("code=") || q.contains("error=");
        if has_oauth && (raw_path == "/" || raw_path == "/index.html") {
            let full_url = format!("http://127.0.0.1:{}{}", port, raw_target);
            let _ = proxy.send_event(UserEvent::OAuthCallback(full_url));
            let html = b"<!doctype html><html><body style=\"background:#0a0c12;color:#f5c451;font-family:system-ui,sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;text-align:center\"><div><h2>CHIVALRY CHESS Connected</h2><p style=\"color:#cbd5e1\">You may close this browser tab and return to Chivalry Chess PC.</p></div><script>setTimeout(function(){window.close();},900);</script></body></html>";
            write_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", html);
            return;
        }
    }

    let decoded = percent_decode(raw_path);
    let trimmed = decoded.trim_start_matches('/');
    let rel_path = if trimmed.is_empty() { "index.html" } else { trimmed };

    if rel_path.contains("..") {
        write_http_response(&mut stream, "403 Forbidden", "text/plain", b"Forbidden");
        return;
    }

    if let Some(file) = WebAssets::get(rel_path) {
        let mime = mime_for_path(rel_path);
        if method == "HEAD" {
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
                mime,
                file.data.len()
            );
            let _ = stream.write_all(header.as_bytes());
        } else {
            write_http_response(&mut stream, "200 OK", mime, file.data.as_ref());
        }
    } else {
        write_http_response(&mut stream, "404 Not Found", "text/plain", b"Not Found");
    }
}

fn start_embedded_server(proxy: EventLoopProxy<UserEvent>) -> std::io::Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    thread::spawn(move || {
        for incoming in listener.incoming().flatten() {
            let p = proxy.clone();
            thread::spawn(move || handle_http_client(incoming, port, p));
        }
    });
    Ok(port)
}

fn main() -> wry::Result<()> {
    // Enable hardware-accelerated WebGL2 & high-refresh WebView2 rendering (clean Windows ANGLE D3D11 flags!)
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--enable-gpu-rasterization --ignore-gpu-blocklist --disable-renderer-backgrounding",
        );
    }

    let data_dir = app_data_dir();
    let saved = load_window_state(&data_dir);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let port = start_embedded_server(proxy.clone())
        .expect("Failed to bind local ChivalryChess loopback server");
    let server_url = format!("http://127.0.0.1:{}/", port);

    let mut builder = WindowBuilder::new()
        .with_title("CHIVALRY CHESS — 4K 3D, HD-2D & Lichess War-Table")
        .with_inner_size(LogicalSize::new(saved.width, saved.height))
        .with_min_inner_size(LogicalSize::new(820.0, 540.0))
        .with_maximized(saved.maximized)
        .with_visible(false);

    if let Some(icon) = load_window_icon() {
        builder = builder.with_window_icon(Some(icon));
    }

    let window = builder.build(&event_loop).expect("Failed to create ChivalryChess window");
    apply_windows_dark_titlebar(&window);

    // Clamp non-maximized initial size to 90% of the active monitor's logical resolution (ideal for 1080p/1220p HiDPI!)
    if !saved.maximized {
        if let Some(mon) = window.current_monitor().or_else(|| window.primary_monitor()) {
            let scale = mon.scale_factor().max(1.0);
            let mon_w = mon.size().width as f64 / scale;
            let mon_h = mon.size().height as f64 / scale;
            let clamped_w = saved.width.min((mon_w * 0.90).max(820.0));
            let clamped_h = saved.height.min((mon_h * 0.88).max(540.0));
            if clamped_w < saved.width || clamped_h < saved.height {
                window.set_inner_size(LogicalSize::new(clamped_w, clamped_h));
            }
        }
    }

    let webview_data = data_dir.join("WebView2");
    let _ = fs::create_dir_all(&webview_data);
    let mut web_context = WebContext::new(Some(webview_data));

    // Try standard OS-registered WebView2 first; if registry keys are missing (0x80070002),
    // automatically scan installed EdgeWebView / Edge folders and retry seamlessly!
    let mut webview_res = build_webview(&window, &mut web_context, &server_url, &proxy);
    if webview_res.is_err() && std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").is_none() {
        for folder in discover_webview2_folders() {
            std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &folder);
            webview_res = build_webview(&window, &mut web_context, &server_url, &proxy);
            if webview_res.is_ok() {
                break;
            }
        }
    }

    let webview = match webview_res {
        Ok(wv) => wv,
        Err(err) => {
            let msg = format!(
                "Chivalry Chess could not initialize Microsoft Edge WebView2.\n\nDetails: {}\n\nInstall the Microsoft Edge WebView2 Evergreen Runtime from:\nhttps://developer.microsoft.com/en-us/microsoft-edge/webview2/",
                err
            );
            show_error_dialog("Chivalry Chess — WebView2 Runtime Required", &msg);
            return Err(err);
        }
    };

    window.set_visible(true);
    window.set_focus();

    let save_dir = data_dir.clone();
    event_loop.run(move |event, _, control_flow| {
        let _ = &web_context;
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_window_state(&save_dir, &window);
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::ToggleFullscreen) => {
                if window.fullscreen().is_some() {
                    window.set_fullscreen(None);
                } else {
                    window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                }
            }
            Event::UserEvent(UserEvent::OAuthCallback(cb_url)) => {
                window.set_focus();
                let script = format!(
                    "if (window.__chivalryChessOAuthCallback) {{ window.__chivalryChessOAuthCallback({}); }}",
                    js_string_literal(&cb_url)
                );
                let _ = webview.evaluate_script(&script);
            }
            _ => {}
        }
    });
}
