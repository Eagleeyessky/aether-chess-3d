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

use app::ChivalryApp;

#[cfg(not(target_os = "android"))]
pub fn run_desktop() {
    let _ = env_logger::try_init();
    let event_loop = winit::event_loop::EventLoop::new().expect("create event loop");
    let mut app = ChivalryApp::new();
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
    let event_loop = EventLoop::builder()
        .with_android_app(android_app)
        .build()
        .expect("create android event loop");
    let mut app = ChivalryApp::new();
    let _ = event_loop.run_app(&mut app);
}
