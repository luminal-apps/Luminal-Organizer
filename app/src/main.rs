//! Desktop preview at a phone's size. Data goes to the folder given as the first argument,
//! or to `luminal-organizer-preview` in the system's temporary folder.
fn main() -> eframe::Result {
    let dir = std::env::args_os().nth(1).map_or_else(|| std::env::temp_dir().join("luminal-organizer-preview"), Into::into);
    let lang = organizer_core::Lang::from_code(&std::env::var("LANG").unwrap_or_default());
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([400.0, 840.0]),
        ..Default::default()
    };
    eframe::run_native("Luminal Organizer", options, Box::new(move |cc| Ok(Box::new(organizer::App::new(cc, &dir, lang)))))
}
