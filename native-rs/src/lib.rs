pub mod app;
pub mod audio;
pub mod board2d;
pub mod chess_core;
pub mod geometry;
pub mod lichess;
pub mod lichess_sprites;
pub mod pixel_art;
pub mod renderer;
pub mod shaders;
pub mod storage;
pub mod uci;

use app::ChivalryApp;

#[cfg(not(target_os = "android"))]
pub fn run_desktop() {
    let _ = env_logger::try_init();
    let data_dir = storage::desktop_data_dir();
    let event_loop = winit::event_loop::EventLoop::new().expect("create event loop");
    let mut app = ChivalryApp::new(data_dir);
    let _ = event_loop.run_app(&mut app);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(android_app: winit::platform::android::activity::AndroidApp) {
    use winit::event_loop::EventLoop;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("ChivalryChess"),
    );
    let vm_ptr = android_app.vm_as_ptr();
    let act_ptr = android_app.activity_as_ptr();
    let data_dir = android_app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from("/data/data/com.chivalrychess.chess/files"));
    let event_loop = EventLoop::builder()
        .with_android_app(android_app)
        .build()
        .expect("create android event loop");
    let mut app = ChivalryApp::new(data_dir);
    app.attach_android_haptics(vm_ptr, act_ptr);
    let _ = event_loop.run_app(&mut app);
}
