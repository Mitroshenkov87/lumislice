//! Lumislice shared types.

pub mod estimate;
pub mod material;
pub mod printer;

pub use estimate::PrintEstimate;
pub use material::{ResinDatabase, ResinProfile};
pub use printer::{MachineProfile, Printer, PrinterDatabase, PrinterDefaults};

/// A monochrome (8-bit grayscale) layer bitmap. `0` = cured off, `255` = full cure.
#[derive(Clone, Debug)]
pub struct LayerImage {
    pub width: u32,
    pub height: u32,
    /// Row-major, `width * height` bytes.
    pub pixels: Vec<u8>,
}

impl LayerImage {
    pub fn new(width: u32, height: u32) -> Self {
        Self::try_new(width, height).expect("LayerImage dimensions overflow usize")
    }

    /// Construct a zeroed `LayerImage`, returning `Error::Invalid` if
    /// `width * height` overflows `u32` or `usize`.
    pub fn try_new(width: u32, height: u32) -> Result<Self> {
        let len = Self::checked_len(width, height)?;
        Ok(Self {
            width,
            height,
            pixels: vec![0u8; len],
        })
    }

    /// Verify that `width * height` does not overflow `u32` or `usize` and that
    /// `self.pixels.len() == width * height`.
    pub fn validate(&self) -> Result<()> {
        let expected = Self::checked_len(self.width, self.height)?;
        if self.pixels.len() != expected {
            return Err(Error::Invalid(format!(
                "LayerImage pixel buffer length {} does not match {}x{} ({})",
                self.pixels.len(),
                self.width,
                self.height,
                expected
            )));
        }
        Ok(())
    }

    fn checked_len(width: u32, height: u32) -> Result<usize> {
        width
            .checked_mul(height)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| {
                Error::Invalid(format!(
                    "LayerImage dimensions {}x{} overflow pixel count",
                    width, height
                ))
            })
    }

    /// Non-zero (cured) pixel count, used for layer area/exposure stats.
    pub fn nonzero(&self) -> u64 {
        self.pixels.iter().filter(|&&p| p != 0).count() as u64
    }
}

/// Per-layer exposure and motion parameters.
#[derive(Clone, Copy, Debug)]
pub struct LayerParams {
    pub exposure_s: f32,
    pub lift_height_mm: f32,
    pub lift_speed_mm_min: f32,
    pub retract_speed_mm_min: f32,
    pub light_off_delay_s: f32,
}

/// The whole job handed to a file writer: machine geometry, global params, layers.
#[derive(Clone, Debug)]
pub struct PrintJob {
    pub machine_name: String,
    /// LCD resolution in pixels.
    pub resolution: (u32, u32),
    /// Physical build area in millimetres (x, y) and max Z height.
    pub display_mm: (f32, f32),
    pub machine_z_mm: f32,
    pub layer_height_mm: f32,
    pub bottom_layers: u32,
    pub bottom: LayerParams,
    pub normal: LayerParams,
    pub transition_layers: u32,
    pub anti_alias_level: u32,
    pub blur_level: u32,
    pub resin_density_g_ml: f32,
    pub resin_cost_per_kg: f32,
    pub support_volume_ml: f64,
    pub modified_timestamp_minutes: u32,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub image: LayerImage,
    pub z_mm: f32,
    pub params: LayerParams,
}

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported format version: {0:#x}")]
    UnsupportedVersion(u32),
    #[error("invalid data: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_new_succeeds_for_valid_dimensions() {
        let img = LayerImage::try_new(16, 8).unwrap();
        assert_eq!(img.width, 16);
        assert_eq!(img.height, 8);
        assert_eq!(img.pixels.len(), 128);
        assert!(img.validate().is_ok());
    }

    #[test]
    fn try_new_rejects_overflow() {
        let err = LayerImage::try_new(u32::MAX, u32::MAX);
        assert!(err.is_err());
    }

    #[test]
    fn validate_rejects_length_mismatch() {
        let img = LayerImage {
            width: 4,
            height: 4,
            pixels: vec![0; 10],
        };
        assert!(img.validate().is_err());
    }

    #[test]
    fn validate_rejects_dimension_overflow() {
        let img = LayerImage {
            width: u32::MAX,
            height: 2,
            pixels: Vec::new(),
        };
        assert!(img.validate().is_err());
    }
}
