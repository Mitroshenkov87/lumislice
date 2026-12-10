use eframe::egui;
use std::sync::Arc;

const ICON_PNG: &[u8] = include_bytes!("../../../assets/branding/lumislice-icon-256.png");
const SPLASH_PNG: &[u8] =
    include_bytes!("../../../assets/branding/lumislice-splash-en-1280x720.png");

/// Version as people say it: "10.11" for 10.11.0, the full string otherwise.
pub fn display_version() -> String {
    let full = env!("CARGO_PKG_VERSION");
    full.strip_suffix(".0").unwrap_or(full).to_owned()
}

pub fn window_icon() -> Option<Arc<egui::IconData>> {
    eframe::icon_data::from_png_bytes(ICON_PNG)
        .ok()
        .map(Arc::new)
}

pub fn splash_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let image = image::load_from_memory(SPLASH_PNG).ok()?.into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Some(ctx.load_texture("Lumislice splash", image, egui::TextureOptions::LINEAR))
}
