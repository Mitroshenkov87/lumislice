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
    /// Row-major, `width * height` bytes. The buffer may hold the pixels
    /// verbatim or in a lossless run-length form (see [`PixelData`]).
    pub pixels: PixelData,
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
            pixels: vec![0u8; len].into(),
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
        self.pixels.nonzero()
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

/// Pixel storage of a [`LayerImage`].
///
/// Sliced jobs of tall, detailed models hold thousands of full-LCD bitmaps, and
/// keeping every one of them verbatim exhausts memory on a 16 GB machine. Most
/// pixels of a layer are long runs of one value, so a finished layer can be
/// stored run-length encoded without loss and decoded on demand.
///
/// The type behaves like `Vec<u8>` for readers: it dereferences to `[u8]`,
/// can be indexed, iterated and compared with `Vec<u8>` and slices. Mutable
/// access (`DerefMut`, `IndexMut`) decodes the data first, so writers that edit
/// pixels in place keep working.
///
/// Encoded form: a sequence of runs. Each run starts with the pixel value,
/// followed by the run length as an unsigned LEB128 varint (at least 1).
#[derive(Clone, Debug, Default)]
pub struct PixelData {
    storage: PixelStorage,
}

#[derive(Clone, Debug, Default)]
enum PixelStorage {
    #[default]
    Raw,
    RawBytes(Vec<u8>),
    Rle {
        data: Vec<u8>,
        len: usize,
        nonzero: u64,
        /// Decoded copy kept for borrowed reads (`Deref`, indexing). It is
        /// filled on first use and shared by clones, so cloning a job does not
        /// duplicate decoded layers. Decoding never happens while slicing.
        decoded: std::sync::Arc<std::sync::OnceLock<Vec<u8>>>,
    },
}

impl PixelData {
    /// Number of pixels.
    pub fn len(&self) -> usize {
        match &self.storage {
            PixelStorage::Raw => 0,
            PixelStorage::RawBytes(raw) => raw.len(),
            PixelStorage::Rle { len, .. } => *len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the pixels are stored run-length encoded.
    pub fn is_compressed(&self) -> bool {
        matches!(self.storage, PixelStorage::Rle { .. })
    }

    /// Bytes currently held by the storage (encoded size when compressed).
    pub fn stored_bytes(&self) -> usize {
        match &self.storage {
            PixelStorage::Raw => 0,
            PixelStorage::RawBytes(raw) => raw.capacity(),
            PixelStorage::Rle { data, .. } => data.capacity(),
        }
    }

    /// Decoded pixels. Borrows when stored verbatim, decodes otherwise.
    pub fn to_vec(&self) -> Vec<u8> {
        self.as_slice_cow().into_owned()
    }

    fn as_slice_cow(&self) -> std::borrow::Cow<'_, [u8]> {
        match &self.storage {
            PixelStorage::Raw => std::borrow::Cow::Borrowed(&[]),
            PixelStorage::RawBytes(raw) => std::borrow::Cow::Borrowed(raw),
            PixelStorage::Rle { decoded, .. } if decoded.get().is_some() => {
                std::borrow::Cow::Borrowed(decoded.get().map_or(&[][..], Vec::as_slice))
            }
            PixelStorage::Rle { data, len, .. } => {
                std::borrow::Cow::Owned(decode_runs(data, *len))
            }
        }
    }

    /// Decoded pixels as a contiguous slice. Only valid for verbatim storage;
    /// use [`PixelData::to_vec`] for a decoded copy in either form.
    fn raw_slice(&self) -> &[u8] {
        match &self.storage {
            PixelStorage::Raw => &[],
            PixelStorage::RawBytes(raw) => raw,
            PixelStorage::Rle { .. } => &[],
        }
    }

    /// Replaces verbatim storage with the lossless run-length form. Layers
    /// that do not shrink stay verbatim.
    pub fn compress(&mut self) {
        let raw = match &self.storage {
            PixelStorage::Raw => return,
            PixelStorage::RawBytes(raw) => raw,
            PixelStorage::Rle { .. } => return,
        };
        let (data, nonzero) = encode_runs(raw);
        if data.len() < raw.len() {
            let len = raw.len();
            self.storage = PixelStorage::Rle {
                data,
                len,
                nonzero,
                decoded: std::sync::Arc::default(),
            };
        }
    }

    /// Converts back to verbatim storage.
    pub fn decompress(&mut self) {
        if let PixelStorage::Rle { data, len, decoded, .. } = &self.storage {
            let raw = match decoded.get() {
                Some(raw) => raw.clone(),
                None => decode_runs(data, *len),
            };
            self.storage = PixelStorage::RawBytes(raw);
        }
    }

    /// Non-zero pixel count without decoding when compressed.
    pub fn nonzero(&self) -> u64 {
        match &self.storage {
            PixelStorage::Raw => 0,
            PixelStorage::RawBytes(raw) => raw.iter().filter(|&&p| p != 0).count() as u64,
            PixelStorage::Rle { nonzero, .. } => *nonzero,
        }
    }

    pub fn clear(&mut self) {
        self.storage = PixelStorage::Raw;
    }

    pub fn pop(&mut self) -> Option<u8> {
        self.decompress();
        match &mut self.storage {
            PixelStorage::RawBytes(raw) => raw.pop(),
            _ => None,
        }
    }
}

fn encode_runs(raw: &[u8]) -> (Vec<u8>, u64) {
    let mut out = Vec::with_capacity(raw.len() / 8 + 2);
    let mut nonzero = 0_u64;
    let mut i = 0;
    while i < raw.len() {
        let value = raw[i];
        let mut j = i + 1;
        while j < raw.len() && raw[j] == value {
            j += 1;
        }
        let run = j - i;
        if value != 0 {
            nonzero += run as u64;
        }
        out.push(value);
        let mut n = run as u64;
        loop {
            let byte = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                out.push(byte);
                break;
            }
            out.push(byte | 0x80);
        }
        i = j;
    }
    (out, nonzero)
}

fn decode_runs(data: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < data.len() && out.len() < len {
        let value = data[i];
        i += 1;
        let mut run = 0_u64;
        let mut shift = 0;
        while i < data.len() {
            let byte = data[i];
            i += 1;
            run |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                break;
            }
        }
        let run = usize::try_from(run).unwrap_or(usize::MAX).min(len - out.len());
        out.resize(out.len() + run, value);
    }
    out
}

impl From<Vec<u8>> for PixelData {
    fn from(raw: Vec<u8>) -> Self {
        Self {
            storage: if raw.is_empty() {
                PixelStorage::Raw
            } else {
                PixelStorage::RawBytes(raw)
            },
        }
    }
}

impl From<&[u8]> for PixelData {
    fn from(raw: &[u8]) -> Self {
        Self::from(raw.to_vec())
    }
}

impl std::ops::Deref for PixelData {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match &self.storage {
            PixelStorage::Rle { data, len, decoded, .. } => {
                decoded.get_or_init(|| decode_runs(data, *len))
            }
            _ => self.raw_slice(),
        }
    }
}

impl std::ops::DerefMut for PixelData {
    fn deref_mut(&mut self) -> &mut [u8] {
        self.decompress();
        match &mut self.storage {
            PixelStorage::RawBytes(raw) => raw,
            _ => &mut [],
        }
    }
}

impl PartialEq for PixelData {
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        match (&self.storage, &other.storage) {
            (PixelStorage::Rle { data: a, .. }, PixelStorage::Rle { data: b, .. }) => a == b,
            _ => self.as_slice_cow() == other.as_slice_cow(),
        }
    }
}

impl Eq for PixelData {}

impl PartialEq<Vec<u8>> for PixelData {
    fn eq(&self, other: &Vec<u8>) -> bool {
        *self.as_slice_cow() == other[..]
    }
}

impl PartialEq<PixelData> for Vec<u8> {
    fn eq(&self, other: &PixelData) -> bool {
        self[..] == *other.as_slice_cow()
    }
}

impl PartialEq<[u8]> for PixelData {
    fn eq(&self, other: &[u8]) -> bool {
        *self.as_slice_cow() == *other
    }
}

impl<'a> PartialEq<&'a [u8]> for PixelData {
    fn eq(&self, other: &&'a [u8]) -> bool {
        *self.as_slice_cow() == **other
    }
}

impl<'a> IntoIterator for &'a PixelData {
    type Item = &'a u8;
    type IntoIter = std::slice::Iter<'a, u8>;
    fn into_iter(self) -> Self::IntoIter {
        // Compressed data cannot be borrowed as a slice; callers that iterate
        // compressed layers use `to_vec`. Iteration over verbatim data is the
        // common path inside rasterisation, which always produces raw pixels.
        self.raw_slice().iter()
    }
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
            pixels: vec![0; 10].into(),
        };
        assert!(img.validate().is_err());
    }

    #[test]
    fn validate_rejects_dimension_overflow() {
        let img = LayerImage {
            width: u32::MAX,
            height: 2,
            pixels: Vec::<u8>::new().into(),
        };
        assert!(img.validate().is_err());
    }
}
