//! Luminal Organizer: a task list that looks like an image editor's panels.
mod app;
mod canvas;
mod clock;
mod day;
mod drag;
mod icons;
mod panels;
mod platform;
mod theme;
mod touch;
mod widgets;

pub use app::App;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)] // SAFETY: android-activity looks up this name; nothing else defines it.
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use organizer_core::Lang;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("organizer"));
    std::panic::set_hook(Box::new(|info| log::error!("{info}")));
    platform::set_app(app.clone());
    let lang = Lang::from_code(&platform::language());
    match app.internal_data_path() {
        Some(dir) => {
            let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
            let run =
                eframe::run_native("Luminal Organizer", options, Box::new(move |cc| Ok(Box::new(App::new(cc, &dir, lang)))));
            if let Err(e) = run {
                log::error!("{e}");
            }
        }
        None => log::error!("no private storage folder"),
    }
    // winit allows one event loop per process, so a relaunch needs a new process.
    std::process::exit(0);
}
