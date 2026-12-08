//! Lumislice shared types.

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
        Self { width, height, pixels: vec![0u8; (width as usize) * (height as usize)] }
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
