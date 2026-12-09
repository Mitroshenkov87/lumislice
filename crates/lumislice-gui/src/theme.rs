use eframe::egui::{self, Color32, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(0x1A, 0x0F, 0x22);
pub const PURPLE_LIGHT: Color32 = Color32::from_rgb(0x8A, 0x52, 0xB0);
pub const PURPLE: Color32 = Color32::from_rgb(0x6E, 0x3A, 0x93);
pub const PURPLE_DARK: Color32 = Color32::from_rgb(0x53, 0x29, 0x6E);
pub const PANEL_ALT: Color32 = Color32::from_rgb(0x3E, 0x1B, 0x4F);
pub const PANEL: Color32 = Color32::from_rgb(0x2A, 0x12, 0x33);
pub const GOLD: Color32 = Color32::from_rgb(0xF2, 0xB2, 0x33);
pub const GOLD_DARK: Color32 = Color32::from_rgb(0xD9, 0x92, 0x1C);
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xEA, 0xDC);
pub const MUTED: Color32 = Color32::from_rgb(0xC9, 0xB9, 0xD0);
pub const VIEWPORT: Color32 = BACKGROUND;

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.faint_bg_color = PANEL_ALT;
    visuals.code.bg_color = PURPLE_DARK;
    visuals.override_text_color = None;
    visuals.hyperlink_color = GOLD;
    visuals.selection.bg_fill = GOLD;
    visuals.selection.stroke = Stroke::new(1.0, GOLD_DARK);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, PURPLE_DARK);
    visuals.widgets.inactive.bg_fill = GOLD;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, BACKGROUND);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, GOLD);
    visuals.widgets.hovered.bg_fill = GOLD_DARK;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, BACKGROUND);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, GOLD);
    visuals.widgets.active.bg_fill = GOLD_DARK;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, BACKGROUND);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, GOLD);
    visuals.widgets.open.bg_fill = PURPLE;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, PURPLE_LIGHT);
    visuals.window_stroke = Stroke::new(1.0, PURPLE_DARK);

    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(9.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 30.0;
    ctx.set_style_of(egui::Theme::Dark, style);
}
