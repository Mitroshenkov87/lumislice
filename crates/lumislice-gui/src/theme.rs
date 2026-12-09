use eframe::egui::{self, Color32, Response, Stroke, Vec2};

pub const BACKGROUND: Color32 = Color32::from_rgb(0x1A, 0x0F, 0x22);
pub const PURPLE_LIGHT: Color32 = Color32::from_rgb(0x8A, 0x52, 0xB0);
pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(0x89, 0x51, 0xAF);
pub const PURPLE: Color32 = Color32::from_rgb(0x6E, 0x3A, 0x93);
pub const PURPLE_DARK: Color32 = Color32::from_rgb(0x53, 0x29, 0x6E);
pub const PANEL_ALT: Color32 = Color32::from_rgb(0x3E, 0x1B, 0x4F);
pub const PANEL: Color32 = Color32::from_rgb(0x2A, 0x12, 0x33);
pub const FIELD: Color32 = Color32::from_rgb(0x12, 0x0A, 0x18);
pub const GOLD: Color32 = Color32::from_rgb(0xF2, 0xB2, 0x33);
pub const GOLD_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xD1, 0x66);
pub const GOLD_DARK: Color32 = Color32::from_rgb(0xD9, 0x92, 0x1C);
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xEA, 0xDC);
pub const MUTED: Color32 = Color32::from_rgb(0xC9, 0xB9, 0xD0);
pub const DISABLED_TEXT: Color32 = Color32::from_rgb(0xB9, 0xA9, 0xC4);
pub const VIEWPORT: Color32 = BACKGROUND;

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = FIELD;
    visuals.text_edit_bg_color = Some(FIELD);
    visuals.faint_bg_color = PANEL_ALT;
    visuals.code.bg_color = PURPLE_DARK;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(MUTED);
    visuals.disabled_alpha = 1.0;
    visuals.hyperlink_color = GOLD;
    visuals.selection.bg_fill = GOLD;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, PURPLE_DARK);
    visuals.widgets.inactive.bg_fill = PANEL_ALT;
    visuals.widgets.inactive.weak_bg_fill = PANEL_ALT;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, GOLD);
    visuals.widgets.hovered.bg_fill = PURPLE_DARK;
    visuals.widgets.hovered.weak_bg_fill = PURPLE_DARK;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.active.bg_fill = PURPLE_DARK;
    visuals.widgets.active.weak_bg_fill = PURPLE_DARK;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, GOLD_DARK);
    visuals.widgets.open.bg_fill = PANEL_ALT;
    visuals.widgets.open.weak_bg_fill = PANEL_ALT;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, PURPLE);
    visuals.window_stroke = Stroke::new(1.0, PURPLE_DARK);

    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(9.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 30.0;
    ctx.set_style_of(egui::Theme::Dark, style);
}

pub fn secondary_button(
    ui: &mut egui::Ui,
    text: impl Into<egui::WidgetText>,
    enabled: bool,
    min_size: Option<Vec2>,
) -> Response {
    ui.scope(|ui| {
        if !enabled {
            apply_disabled_button_style(ui.visuals_mut());
        }
        ui.add_enabled(
            enabled,
            egui::Button::new(text).min_size(min_size.unwrap_or_default()),
        )
    })
    .inner
}

pub fn primary_button(
    ui: &mut egui::Ui,
    text: &str,
    enabled: bool,
    min_size: Option<Vec2>,
) -> Response {
    ui.scope(|ui| {
        if enabled {
            apply_primary_button_style(ui.visuals_mut());
        } else {
            apply_disabled_button_style(ui.visuals_mut());
        }
        ui.add_enabled(
            enabled,
            egui::Button::new(text).min_size(min_size.unwrap_or_default()),
        )
    })
    .inner
}

fn apply_primary_button_style(visuals: &mut egui::Visuals) {
    set_state(&mut visuals.widgets.inactive, PURPLE, TEXT, GOLD);
    set_state(&mut visuals.widgets.hovered, PRIMARY_HOVER, TEXT, GOLD);
    set_state(&mut visuals.widgets.active, PURPLE_DARK, TEXT, GOLD);
    set_state(&mut visuals.widgets.open, PURPLE, TEXT, GOLD);
}

fn apply_disabled_button_style(visuals: &mut egui::Visuals) {
    visuals.disabled_alpha = 1.0;
    visuals.widgets.noninteractive.bg_fill = PANEL_ALT;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL_ALT;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, DISABLED_TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, PURPLE_LIGHT);
}

fn set_state(
    state: &mut egui::style::WidgetVisuals,
    background: Color32,
    foreground: Color32,
    border: Color32,
) {
    state.bg_fill = background;
    state.weak_bg_fill = background;
    state.fg_stroke = Stroke::new(1.0, foreground);
    state.bg_stroke = Stroke::new(1.5, border);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f64 {
        fn linear(channel: u8) -> f64 {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    fn contrast(foreground: Color32, background: Color32) -> f64 {
        let foreground = luminance(foreground);
        let background = luminance(background);
        (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
    }

    #[test]
    fn key_color_pairs_meet_wcag_contrast_targets() {
        for background in [FIELD, PANEL, PANEL_ALT, PURPLE, PRIMARY_HOVER, PURPLE_DARK] {
            let ratio = contrast(TEXT, background);
            assert!(
                ratio >= 4.5,
                "ivory contrast {ratio:.2} is below 4.5 on {background:?}"
            );
        }
        assert!(contrast(DISABLED_TEXT, PANEL_ALT) >= 3.0);
    }

    #[test]
    fn button_foregrounds_are_light_in_every_state() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let style = ctx.style_of(egui::Theme::Dark);
        let visuals = &style.visuals;
        for state in [
            visuals.widgets.noninteractive,
            visuals.widgets.inactive,
            visuals.widgets.hovered,
            visuals.widgets.active,
            visuals.widgets.open,
        ] {
            assert_eq!(state.fg_stroke.color, TEXT);
        }
        assert_eq!(visuals.selection.stroke.color, TEXT);

        let mut primary = egui::Visuals::dark();
        apply_primary_button_style(&mut primary);
        for state in [
            primary.widgets.inactive,
            primary.widgets.hovered,
            primary.widgets.active,
            primary.widgets.open,
        ] {
            assert_eq!(state.fg_stroke.color, TEXT);
        }

        let mut disabled = egui::Visuals::dark();
        apply_disabled_button_style(&mut disabled);
        assert_eq!(
            disabled.widgets.noninteractive.fg_stroke.color,
            DISABLED_TEXT
        );
    }
}
