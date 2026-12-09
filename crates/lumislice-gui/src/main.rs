mod analysis;
mod app;
mod branding;
mod custom_printer;
mod engine;
mod i18n;
mod icons;
mod layer_preview;
mod layout;
mod mesh_io;
mod print_settings;
mod scene;
mod startup;
mod theme;
mod tools;
mod viewport;

use eframe::egui;

fn main() -> eframe::Result {
    let initial_model = startup::initial_model_from_env().unwrap_or_else(|error| {
        eprintln!("Lumislice: {error}");
        std::process::exit(2);
    });
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([1100.0, 700.0]);
    let viewport = match branding::window_icon() {
        Some(icon) => viewport.with_icon(icon),
        None => viewport,
    };
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Lumislice",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            match app::LumisliceApp::new(cc, initial_model) {
                Ok(app) => Ok(Box::new(app)),
                Err(error) => {
                    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, error).into())
                }
            }
        }),
    )
}
