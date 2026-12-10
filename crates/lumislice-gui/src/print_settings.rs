use lumislice_core::{LayerParams, Printer, ResinProfile};
use serde::{Deserialize, Serialize};

pub const MIN_LAYER_HEIGHT_MM: f32 = 0.01;
pub const MAX_LAYER_HEIGHT_MM: f32 = 0.3;
pub const MAX_EXPOSURE_S: f32 = 600.0;
pub const MAX_LAYER_COUNT: u32 = 1_000;
pub const MAX_LIFT_HEIGHT_MM: f32 = 100.0;
pub const MAX_SPEED_MM_MIN: f32 = 10_000.0;
pub const MAX_LIGHT_OFF_DELAY_S: f32 = 600.0;
pub const MAX_ANTI_ALIAS_LEVEL: u32 = 16;
pub const MAX_BLUR_LEVEL: u32 = 16;
pub const DEFAULT_RESIN_BOTTLE_VOLUME_ML: f32 = 1000.0;
pub const DEFAULT_RESIN_CURRENCY: &str = "USD";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PrintSettings {
    pub layer_height_mm: f32,
    pub exposure_s: f32,
    pub bottom_layers: u32,
    pub bottom_exposure_s: f32,
    pub transition_layers: u32,
    pub lift_height_mm: f32,
    pub lift_speed_mm_min: f32,
    pub retract_speed_mm_min: f32,
    pub bottom_lift_height_mm: f32,
    pub bottom_lift_speed_mm_min: f32,
    pub bottom_retract_speed_mm_min: f32,
    pub light_off_delay_s: f32,
    pub anti_alias_level: u32,
    pub blur_level: u32,
    pub resin_density_g_ml: f32,
    pub resin_bottle_price: f32,
    pub resin_bottle_volume_ml: f32,
    pub resin_currency: String,
}

impl PrintSettings {
    pub fn from_profiles(printer: &Printer, resin: Option<&ResinProfile>) -> Self {
        let defaults = &printer.defaults;
        let exposure_s = resin
            .map(|profile| profile.exposure_s)
            .or(defaults.default_exposure_s)
            .unwrap_or(2.5);
        let bottom_exposure_s = resin
            .map(|profile| profile.bottom_exposure_s)
            .or(defaults.default_bottom_exposure_s)
            .unwrap_or(30.0);
        let lift_height_mm = resin
            .map(|profile| profile.lift_height_mm)
            .or(defaults.default_lift_height_mm)
            .unwrap_or(6.0);
        let lift_speed_mm_min = resin
            .map(|profile| profile.lift_speed_mm_min)
            .or(defaults.default_lift_speed_mm_min)
            .unwrap_or(60.0);
        let retract_speed_mm_min = resin
            .map(|profile| profile.retract_speed_mm_min)
            .or(defaults.default_retract_speed_mm_min)
            .unwrap_or(150.0);
        let resin_density_g_ml = resin
            .map(|profile| profile.resin_density_g_ml)
            .or(defaults.default_resin_density_g_ml)
            .unwrap_or(1.1);
        let resin_cost_per_kg = resin
            .map(|profile| profile.resin_cost_per_kg)
            .or(defaults.default_resin_cost_per_kg)
            .unwrap_or(30.0);
        Self {
            layer_height_mm: defaults.default_layer_height_mm.unwrap_or(0.05),
            exposure_s,
            bottom_layers: defaults.default_bottom_layers.unwrap_or(5),
            bottom_exposure_s,
            transition_layers: 0,
            lift_height_mm,
            lift_speed_mm_min,
            retract_speed_mm_min,
            bottom_lift_height_mm: resin
                .map(|profile| profile.bottom_lift_height_mm)
                .unwrap_or(lift_height_mm),
            bottom_lift_speed_mm_min: resin
                .map(|profile| profile.bottom_lift_speed_mm_min)
                .unwrap_or(lift_speed_mm_min),
            bottom_retract_speed_mm_min: resin
                .map(|profile| profile.bottom_retract_speed_mm_min)
                .unwrap_or(retract_speed_mm_min),
            light_off_delay_s: defaults.default_light_off_delay_s.unwrap_or(0.5),
            anti_alias_level: 1,
            blur_level: 0,
            resin_density_g_ml,
            resin_bottle_price: resin_cost_per_kg * resin_density_g_ml,
            resin_bottle_volume_ml: DEFAULT_RESIN_BOTTLE_VOLUME_ML,
            resin_currency: DEFAULT_RESIN_CURRENCY.to_owned(),
        }
    }

    pub fn resin_cost_per_kg(&self) -> f32 {
        self.resin_bottle_price * 1000.0 / (self.resin_bottle_volume_ml * self.resin_density_g_ml)
    }

    pub fn resin_cost(&self, volume_ml: f64) -> f64 {
        volume_ml * f64::from(self.resin_bottle_price) / f64::from(self.resin_bottle_volume_ml)
    }

    pub fn normal_params(&self) -> LayerParams {
        LayerParams {
            exposure_s: self.exposure_s,
            lift_height_mm: self.lift_height_mm,
            lift_speed_mm_min: self.lift_speed_mm_min,
            retract_speed_mm_min: self.retract_speed_mm_min,
            light_off_delay_s: self.light_off_delay_s,
        }
    }

    pub fn bottom_params(&self) -> LayerParams {
        LayerParams {
            exposure_s: self.bottom_exposure_s,
            lift_height_mm: self.bottom_lift_height_mm,
            lift_speed_mm_min: self.bottom_lift_speed_mm_min,
            retract_speed_mm_min: self.bottom_retract_speed_mm_min,
            light_off_delay_s: self.light_off_delay_s,
        }
    }

    pub fn params_for_layer(&self, one_based_index: u32) -> LayerParams {
        let bottom = self.bottom_params();
        let normal = self.normal_params();
        if one_based_index <= self.bottom_layers {
            return bottom;
        }
        let transition_index = one_based_index - self.bottom_layers;
        if transition_index > self.transition_layers {
            return normal;
        }
        let fraction = transition_index as f32 / (self.transition_layers + 1) as f32;
        LayerParams {
            exposure_s: bottom.exposure_s + (normal.exposure_s - bottom.exposure_s) * fraction,
            ..normal
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_float(
            "layer height",
            self.layer_height_mm,
            MIN_LAYER_HEIGHT_MM,
            MAX_LAYER_HEIGHT_MM,
        )?;
        validate_float("exposure", self.exposure_s, f32::EPSILON, MAX_EXPOSURE_S)?;
        validate_float(
            "bottom exposure",
            self.bottom_exposure_s,
            f32::EPSILON,
            MAX_EXPOSURE_S,
        )?;
        if self.bottom_layers > MAX_LAYER_COUNT {
            return Err(format!("bottom layers must be at most {MAX_LAYER_COUNT}"));
        }
        if self.transition_layers > MAX_LAYER_COUNT {
            return Err(format!(
                "transition layers must be at most {MAX_LAYER_COUNT}"
            ));
        }
        for (name, value) in [
            ("lift height", self.lift_height_mm),
            ("bottom lift height", self.bottom_lift_height_mm),
        ] {
            validate_float(name, value, 0.0, MAX_LIFT_HEIGHT_MM)?;
        }
        for (name, value) in [
            ("lift speed", self.lift_speed_mm_min),
            ("retract speed", self.retract_speed_mm_min),
            ("bottom lift speed", self.bottom_lift_speed_mm_min),
            ("bottom retract speed", self.bottom_retract_speed_mm_min),
        ] {
            validate_float(name, value, 0.0, MAX_SPEED_MM_MIN)?;
        }
        validate_float(
            "light-off delay",
            self.light_off_delay_s,
            0.0,
            MAX_LIGHT_OFF_DELAY_S,
        )?;
        if !(1..=MAX_ANTI_ALIAS_LEVEL).contains(&self.anti_alias_level) {
            return Err(format!(
                "anti-alias level must be between 1 and {MAX_ANTI_ALIAS_LEVEL}"
            ));
        }
        if self.blur_level > MAX_BLUR_LEVEL {
            return Err(format!("blur level must be at most {MAX_BLUR_LEVEL}"));
        }
        validate_float("resin density", self.resin_density_g_ml, f32::EPSILON, 10.0)?;
        validate_float(
            "resin bottle price",
            self.resin_bottle_price,
            0.0,
            1_000_000.0,
        )?;
        validate_float(
            "resin bottle volume",
            self.resin_bottle_volume_ml,
            f32::EPSILON,
            1_000_000.0,
        )?;
        if self.resin_currency.trim().is_empty() {
            return Err("resin currency must not be empty".into());
        }
        Ok(())
    }
}

fn validate_float(name: &str, value: f32, minimum: f32, maximum: f32) -> Result<(), String> {
    if !value.is_finite() || value < minimum || value > maximum {
        return Err(format!(
            "{name} must be finite and between {minimum} and {maximum}"
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectPrintProfile {
    pub printer_id: String,
    pub resin_id: Option<String>,
    settings: PrintSettings,
}

impl ProjectPrintProfile {
    pub fn new(printer: &Printer, resin: Option<&ResinProfile>) -> Self {
        Self {
            printer_id: printer.id.clone(),
            resin_id: resin.map(|profile| profile.id.clone()),
            settings: PrintSettings::from_profiles(printer, resin),
        }
    }

    pub fn from_parts(
        printer: &Printer,
        resin_id: Option<String>,
        settings: PrintSettings,
    ) -> Self {
        Self {
            printer_id: printer.id.clone(),
            resin_id,
            settings,
        }
    }

    pub fn settings(&self) -> &PrintSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut PrintSettings {
        &mut self.settings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumislice_core::{PrinterDatabase, ResinDatabase};

    fn profiles() -> (Printer, ResinProfile) {
        let printers = PrinterDatabase::built_in().unwrap();
        let printer = printers.get("elegoo-mars-3-pro").unwrap().clone();
        let resins = ResinDatabase::built_in().unwrap();
        let resin = resins.matching_printer(&printer).unwrap().clone();
        (printer, resin)
    }

    #[test]
    fn loads_editable_values_from_printer_and_resin_profiles() {
        let (printer, resin) = profiles();
        let project = ProjectPrintProfile::new(&printer, Some(&resin));
        let settings = project.settings();
        assert_eq!(project.printer_id, printer.id);
        assert_eq!(project.resin_id, Some(resin.id.clone()));
        assert_eq!(settings.layer_height_mm, 0.05);
        assert_eq!(settings.bottom_layers, 5);
        assert_eq!(settings.light_off_delay_s, 0.0);
        assert_eq!(settings.exposure_s, resin.exposure_s);
        assert_eq!(settings.bottom_exposure_s, resin.bottom_exposure_s);
        assert_eq!(settings.lift_height_mm, resin.lift_height_mm);
        assert_eq!(settings.lift_speed_mm_min, resin.lift_speed_mm_min);
        assert_eq!(settings.retract_speed_mm_min, resin.retract_speed_mm_min);
        assert_eq!(settings.bottom_lift_height_mm, resin.bottom_lift_height_mm);
        assert_eq!(
            settings.bottom_retract_speed_mm_min,
            resin.bottom_retract_speed_mm_min
        );
        assert_eq!(settings.resin_density_g_ml, resin.resin_density_g_ml);
        assert_eq!(
            settings.resin_bottle_price,
            resin.resin_cost_per_kg * resin.resin_density_g_ml
        );
        assert_eq!(
            settings.resin_bottle_volume_ml,
            DEFAULT_RESIN_BOTTLE_VOLUME_ML
        );
        assert_eq!(settings.resin_currency, DEFAULT_RESIN_CURRENCY);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn bottle_price_and_volume_determine_resin_cost() {
        let (printer, resin) = profiles();
        let mut settings = PrintSettings::from_profiles(&printer, Some(&resin));
        settings.resin_density_g_ml = 1.2;
        settings.resin_bottle_price = 90.0;
        settings.resin_bottle_volume_ml = 750.0;
        settings.resin_currency = "EUR".into();

        assert!((settings.resin_cost_per_kg() - 100.0).abs() < 0.0001);
        assert!((settings.resin_cost(250.0) - 30.0).abs() < 0.000_000_001);
        assert!(settings.validate().is_ok());
        settings.resin_bottle_volume_ml = 0.0;
        assert!(settings.validate().is_err());
    }

    #[test]
    fn edits_remain_in_the_in_memory_project_profile() {
        let (printer, resin) = profiles();
        let mut project = ProjectPrintProfile::new(&printer, Some(&resin));
        project.settings_mut().layer_height_mm = 0.1;
        project.settings_mut().exposure_s = 4.25;
        project.settings_mut().bottom_layers = 7;
        project.settings_mut().transition_layers = 3;
        project.settings_mut().anti_alias_level = 4;
        project.settings_mut().blur_level = 2;
        assert_eq!(project.settings().layer_height_mm, 0.1);
        assert_eq!(project.settings().exposure_s, 4.25);
        assert_eq!(project.settings().bottom_layers, 7);
        assert_eq!(project.settings().transition_layers, 3);
        assert_eq!(project.settings().anti_alias_level, 4);
        assert_eq!(project.settings().blur_level, 2);
        assert!(project.settings().validate().is_ok());
    }

    #[test]
    fn transition_layers_interpolate_bottom_and_normal_exposure() {
        let (printer, resin) = profiles();
        let mut settings = PrintSettings::from_profiles(&printer, Some(&resin));
        settings.bottom_layers = 2;
        settings.bottom_exposure_s = 30.0;
        settings.exposure_s = 2.0;
        settings.transition_layers = 2;
        assert_eq!(settings.params_for_layer(2).exposure_s, 30.0);
        assert!((settings.params_for_layer(3).exposure_s - 20.666_666).abs() < 0.0001);
        assert!((settings.params_for_layer(4).exposure_s - 11.333_333).abs() < 0.0001);
        assert_eq!(settings.params_for_layer(5).exposure_s, 2.0);
    }

    #[test]
    fn validation_rejects_out_of_range_and_non_finite_values() {
        let (printer, resin) = profiles();
        let mut settings = PrintSettings::from_profiles(&printer, Some(&resin));
        settings.layer_height_mm = 0.0;
        assert!(settings.validate().is_err());
        settings.layer_height_mm = f32::NAN;
        assert!(settings.validate().is_err());
        settings.layer_height_mm = 0.05;
        settings.light_off_delay_s = -0.1;
        assert!(settings.validate().is_err());
        settings.light_off_delay_s = 0.0;
        settings.anti_alias_level = 17;
        assert!(settings.validate().is_err());
    }
}
