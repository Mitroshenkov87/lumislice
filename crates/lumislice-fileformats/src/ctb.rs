//! Unencrypted CTB v4 writer (canonical magic 0x12FD0106, version 4).
//!
//! Byte layout and RLE codec follow the public CTB format description
//! documented by UVtools.
//!
//! Layout written here (all little-endian, unencrypted):
//!   - CTB Header (0x70 bytes)
//!   - Small preview block (32-byte header + 2-byte 1x1 black RGB565 pixel)
//!   - Large preview block (32-byte header + 2-byte 1x1 black RGB565 pixel)
//!   - PrintParameters block (0x3C bytes)
//!   - SlicerInfo block (0x4C bytes, packed fields)
//!   - Machine name UTF-8 bytes (if non-empty)
//!   - Zero-filled 320-byte notice area
//!   - PrintParametersV4 block (0x1D0 bytes)
//!   - Per-layer definition table (`layer_count * 36` bytes)
//!   - Per-layer 84-byte extended definition followed by CTB RLE image data
//!
//! The writer emits AA=1. `encode_rle_grayscale` also exposes the verified
//! 7-bit grayscale encoding used when anti-aliasing is enabled.
//! See `docs/ctb-v4-format.md` for the compatibility and validation limits.

use byteorder::{LittleEndian, WriteBytesExt};
use lumislice_core::{Error, Layer, LayerParams, PrintJob, Result};
use std::io::Write;

/// Legacy CTB magic used by versions 1-3; accepted by UVtools when reading v4.
pub const MAGIC_CTB: u32 = 0x12FD0086;
/// Canonical magic written for CTB versions 4 and 5.
pub const MAGIC_CTB_V4: u32 = 0x12FD0106;
pub const VERSION: u32 = 4;

const HEADER_LEN: u32 = 0x70; // 112 bytes, including total model height
const PREVIEW_HEADER_LEN: u32 = 32; // 8 * u32
const PRINT_PARAMS_LEN: u32 = 0x3C; // 60 bytes (15 * 4)
const SLICER_INFO_LEN: u32 = 0x4C; // 76 packed bytes, excluding machine name
const NOTICE_LEN: u32 = 320;
const PRINT_PARAMS_V4_LEN: u32 = 0x1D0; // 21 fields (84 bytes) + 380 reserved
const LAYER_DEF_LEN: u32 = 36; // 9 * 4
const LAYER_DATA_EX_LEN: u32 = LAYER_DEF_LEN + 48;

const MAX_RLE_RUN: usize = 0x0FFF_FFFF;

/// Encode an AA=1 layer, thresholding pixels at `0x80` to gray7 0 or 127.
pub fn encode_rle(pixels: &[u8]) -> Vec<u8> {
    encode_rle_with(pixels, |pixel| if pixel >= 0x80 { 0x7F } else { 0 })
}

/// Encode 8-bit grayscale as CTB gray7 using the public UVtools `pixel >> 1`
/// quantization. The RLE grammar is identical for AA=1 and AA>1.
pub fn encode_rle_grayscale(pixels: &[u8]) -> Vec<u8> {
    encode_rle_with(pixels, |pixel| pixel >> 1)
}

/// Each run starts with gray7 in bits 0..=6. Bit 7 clear means one pixel; set
/// means a 1-4 byte big-endian length follows, with a 7/14/21/28-bit prefix.
fn encode_rle_with(pixels: &[u8], to_gray7: impl Fn(u8) -> u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() / 8 + 1);
    if pixels.is_empty() {
        return out;
    }

    let flush = |out: &mut Vec<u8>, gray7: u8, mut run: usize| {
        while run > 0 {
            let chunk = run.min(MAX_RLE_RUN);
            if chunk == 1 {
                out.push(gray7);
            } else {
                out.push(gray7 | 0x80);
                if chunk <= 0x7F {
                    out.push(chunk as u8);
                } else if chunk <= 0x3FFF {
                    out.push(0x80 | ((chunk >> 8) as u8));
                    out.push((chunk & 0xFF) as u8);
                } else if chunk <= 0x001F_FFFF {
                    out.push(0xC0 | ((chunk >> 16) as u8));
                    out.push(((chunk >> 8) & 0xFF) as u8);
                    out.push((chunk & 0xFF) as u8);
                } else {
                    out.push(0xE0 | ((chunk >> 24) as u8));
                    out.push(((chunk >> 16) & 0xFF) as u8);
                    out.push(((chunk >> 8) & 0xFF) as u8);
                    out.push((chunk & 0xFF) as u8);
                }
            }
            run -= chunk;
        }
    };

    let mut cur = to_gray7(pixels[0]);
    let mut run: usize = 0;
    for &p in pixels {
        let g = to_gray7(p);
        if g == cur {
            run += 1;
        } else {
            flush(&mut out, cur, run);
            cur = g;
            run = 1;
        }
    }
    flush(&mut out, cur, run);
    out
}

/// Decode CTB RLE bytes back into an 8-bit grayscale buffer of exactly
/// `expected` pixels (`0x00` -> `0x00`, `0x7F` -> `0xFF`).
pub fn decode_rle(data: &[u8], expected: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(expected);
    let mut i = 0usize;

    while i < data.len() {
        let color_byte = data[i];
        i += 1;

        let gray7 = color_byte & 0x7F;
        let gray8 = if gray7 == 0 { 0x00u8 } else { (gray7 << 1) | 1 };

        let run: usize = if (color_byte & 0x80) == 0 {
            1
        } else {
            if i >= data.len() {
                return Err(Error::Invalid(
                    "CTB RLE truncated before run-length byte".into(),
                ));
            }
            let b0 = data[i];
            i += 1;
            if (b0 & 0x80) == 0 {
                b0 as usize
            } else if (b0 & 0xC0) == 0x80 {
                if i >= data.len() {
                    return Err(Error::Invalid(
                        "CTB RLE truncated in 2-byte run length".into(),
                    ));
                }
                let b1 = data[i];
                i += 1;
                (((b0 & 0x3F) as usize) << 8) | (b1 as usize)
            } else if (b0 & 0xE0) == 0xC0 {
                if i + 1 >= data.len() {
                    return Err(Error::Invalid(
                        "CTB RLE truncated in 3-byte run length".into(),
                    ));
                }
                let b1 = data[i];
                let b2 = data[i + 1];
                i += 2;
                (((b0 & 0x1F) as usize) << 16) | ((b1 as usize) << 8) | (b2 as usize)
            } else if (b0 & 0xF0) == 0xE0 {
                if i + 2 >= data.len() {
                    return Err(Error::Invalid(
                        "CTB RLE truncated in 4-byte run length".into(),
                    ));
                }
                let b1 = data[i];
                let b2 = data[i + 1];
                let b3 = data[i + 2];
                i += 3;
                (((b0 & 0x0F) as usize) << 24)
                    | ((b1 as usize) << 16)
                    | ((b2 as usize) << 8)
                    | (b3 as usize)
            } else {
                return Err(Error::Invalid(format!(
                    "CTB RLE invalid run-length prefix byte {:#04x}",
                    b0
                )));
            }
        };

        if run == 0 {
            return Err(Error::Invalid("CTB RLE encountered zero-length run".into()));
        }
        if out.len().checked_add(run).map_or(true, |n| n > expected) {
            return Err(Error::Invalid(format!(
                "CTB RLE run of {} pixels exceeds expected length {}",
                run, expected
            )));
        }
        out.extend(std::iter::repeat(gray8).take(run));
    }

    if out.len() != expected {
        return Err(Error::Invalid(format!(
            "CTB RLE decoded {} pixels, expected {}",
            out.len(),
            expected
        )));
    }
    Ok(out)
}

fn write_preview<W: Write>(w: &mut W, preview_off: u32) -> Result<u32> {
    // Minimal 1x1 black RGB565 preview: 32-byte preview header + 2-byte pixel data.
    let data: [u8; 2] = [0, 0];
    let image_data_offset = preview_off
        .checked_add(PREVIEW_HEADER_LEN)
        .ok_or_else(|| Error::Invalid("preview image offset overflow".into()))?;
    let image_data_len = data.len() as u32;
    let total_size = PREVIEW_HEADER_LEN
        .checked_add(image_data_len)
        .ok_or_else(|| Error::Invalid("preview block size overflow".into()))?;

    w.write_u32::<LittleEndian>(1)?; // width
    w.write_u32::<LittleEndian>(1)?; // height
    w.write_u32::<LittleEndian>(image_data_offset)?; // image data offset
    w.write_u32::<LittleEndian>(image_data_len)?; // image data length
    for _ in 0..4 {
        w.write_u32::<LittleEndian>(0)?; // reserved
    }
    w.write_all(&data)?;
    Ok(total_size)
}

fn write_layer_def<W: Write>(
    w: &mut W,
    z: f32,
    params: &LayerParams,
    data_offset: u32,
    data_len: u32,
) -> Result<()> {
    w.write_f32::<LittleEndian>(z)?;
    w.write_f32::<LittleEndian>(params.exposure_s)?;
    w.write_f32::<LittleEndian>(params.light_off_delay_s)?;
    w.write_u32::<LittleEndian>(data_offset)?;
    w.write_u32::<LittleEndian>(data_len)?;
    w.write_u32::<LittleEndian>(0)?; // page number (files below 4 GiB)
    w.write_u32::<LittleEndian>(LAYER_DATA_EX_LEN)?;
    w.write_u32::<LittleEndian>(0)?;
    w.write_u32::<LittleEndian>(0)?;
    Ok(())
}

fn write_layer_data_ex<W: Write>(
    w: &mut W,
    layer: &Layer,
    data_offset: u32,
    data_len: u32,
) -> Result<()> {
    write_layer_def(w, layer.z_mm, &layer.params, data_offset, data_len)?;
    w.write_u32::<LittleEndian>(LAYER_DATA_EX_LEN + data_len)?;
    let params = &layer.params;
    w.write_f32::<LittleEndian>(params.lift_height_mm)?;
    w.write_f32::<LittleEndian>(params.lift_speed_mm_min)?;
    w.write_f32::<LittleEndian>(0.0)?; // lift height 2
    w.write_f32::<LittleEndian>(0.0)?; // lift speed 2
    w.write_f32::<LittleEndian>(params.retract_speed_mm_min)?;
    w.write_f32::<LittleEndian>(0.0)?; // retract height 2
    w.write_f32::<LittleEndian>(0.0)?; // retract speed 2
    w.write_f32::<LittleEndian>(0.0)?; // rest before lift
    w.write_f32::<LittleEndian>(0.0)?; // rest after lift
    w.write_f32::<LittleEndian>(0.0)?; // rest after retract
    w.write_f32::<LittleEndian>(255.0)?; // light PWM
    Ok(())
}

/// Serialize a [`PrintJob`] to unencrypted CTB v4 bytes.
pub fn write(job: &PrintJob) -> Result<Vec<u8>> {
    let (px_w, px_h) = job.resolution;
    if px_w == 0 || px_h == 0 {
        return Err(Error::Invalid(format!(
            "invalid CTB resolution: {}x{}",
            px_w, px_h
        )));
    }
    px_w.checked_mul(px_h).ok_or_else(|| {
        Error::Invalid(format!(
            "CTB resolution {}x{} overflows pixel count",
            px_w, px_h
        ))
    })?;

    let n = u32::try_from(job.layers.len())
        .map_err(|_| Error::Invalid("layer count exceeds u32::MAX".into()))?;

    // Validate and encode all layers first so we know exact sizes.
    let mut encoded: Vec<Vec<u8>> = Vec::with_capacity(job.layers.len());
    for (i, layer) in job.layers.iter().enumerate() {
        layer.image.validate()?;
        if layer.image.width != px_w || layer.image.height != px_h {
            return Err(Error::Invalid(format!(
                "layer {} dimensions {}x{} do not match job resolution {}x{}",
                i, layer.image.width, layer.image.height, px_w, px_h
            )));
        }
        encoded.push(encode_rle(&layer.image.pixels));
    }

    // Preview blocks immediately follow the header.
    let mut previews = Vec::new();
    let small_off = HEADER_LEN;
    let small_size = write_preview(&mut previews, small_off)?;
    let large_off = small_off
        .checked_add(small_size)
        .ok_or_else(|| Error::Invalid("large preview offset overflow".into()))?;
    let large_size = write_preview(&mut previews, large_off)?;

    // PrintParameters and SlicerInfo blocks.
    let print_params_off = large_off
        .checked_add(large_size)
        .ok_or_else(|| Error::Invalid("print parameters offset overflow".into()))?;
    let slicer_info_off = print_params_off
        .checked_add(PRINT_PARAMS_LEN)
        .ok_or_else(|| Error::Invalid("slicer info offset overflow".into()))?;

    // Optional UTF-8 machine name right after SlicerInfo.
    let machine_name_bytes = job.machine_name.as_bytes();
    let machine_name_size = u32::try_from(machine_name_bytes.len())
        .map_err(|_| Error::Invalid("machine_name exceeds u32::MAX bytes".into()))?;
    let after_slicer_info = slicer_info_off
        .checked_add(SLICER_INFO_LEN)
        .ok_or_else(|| Error::Invalid("slicer info end offset overflow".into()))?;
    let machine_name_off = if machine_name_size > 0 {
        after_slicer_info
    } else {
        0
    };

    // Version 4 places a notice area and an additional parameter block between
    // the machine name and layer table. The notice bytes are intentionally zero.
    let notice_off = after_slicer_info
        .checked_add(machine_name_size)
        .ok_or_else(|| Error::Invalid("notice offset overflow".into()))?;
    let print_params_v4_off = notice_off
        .checked_add(NOTICE_LEN)
        .ok_or_else(|| Error::Invalid("v4 print parameters offset overflow".into()))?;
    let layer_table_off = print_params_v4_off
        .checked_add(PRINT_PARAMS_V4_LEN)
        .ok_or_else(|| Error::Invalid("layer table offset overflow".into()))?;
    let table_bytes = n
        .checked_mul(LAYER_DEF_LEN)
        .ok_or_else(|| Error::Invalid("layer table size overflow".into()))?;
    let layer_data_off = layer_table_off
        .checked_add(table_bytes)
        .ok_or_else(|| Error::Invalid("layer data offset overflow".into()))?;

    // 1. CTB v4 Header (0x70 bytes).
    let mut buf = Vec::new();
    buf.write_u32::<LittleEndian>(MAGIC_CTB_V4)?; // 0x00
    buf.write_u32::<LittleEndian>(VERSION)?; // 0x04
    buf.write_f32::<LittleEndian>(job.display_mm.0)?; // 0x08
    buf.write_f32::<LittleEndian>(job.display_mm.1)?; // 0x0C
    buf.write_f32::<LittleEndian>(job.machine_z_mm)?; // 0x10
    buf.write_u32::<LittleEndian>(0)?; // 0x14 unknown
    buf.write_u32::<LittleEndian>(0)?; // 0x18 unknown
    let total_height = job
        .layers
        .iter()
        .map(|layer| layer.z_mm)
        .fold(0.0, f32::max);
    buf.write_f32::<LittleEndian>(total_height)?; // 0x1C total model height (mm)
    buf.write_f32::<LittleEndian>(job.layer_height_mm)?; // 0x20
    buf.write_f32::<LittleEndian>(job.normal.exposure_s)?; // 0x24
    buf.write_f32::<LittleEndian>(job.bottom.exposure_s)?; // 0x28
    buf.write_f32::<LittleEndian>(job.normal.light_off_delay_s)?; // 0x2C
    buf.write_u32::<LittleEndian>(job.bottom_layers)?; // 0x30
    buf.write_u32::<LittleEndian>(px_w)?; // 0x34
    buf.write_u32::<LittleEndian>(px_h)?; // 0x38
    buf.write_u32::<LittleEndian>(large_off)?; // 0x3C
    buf.write_u32::<LittleEndian>(layer_table_off)?; // 0x40
    buf.write_u32::<LittleEndian>(n)?; // 0x44
    buf.write_u32::<LittleEndian>(small_off)?; // 0x48
    buf.write_u32::<LittleEndian>(0)?; // 0x4C print time (s)
    buf.write_u32::<LittleEndian>(1)?; // 0x50 projection type (LCD mirror)
    buf.write_u32::<LittleEndian>(print_params_off)?; // 0x54
    buf.write_u32::<LittleEndian>(PRINT_PARAMS_LEN)?; // 0x58
    buf.write_u32::<LittleEndian>(1)?; // 0x5C image group count (CTB = 1)
    buf.write_u16::<LittleEndian>(255)?; // 0x60 light PWM
    buf.write_u16::<LittleEndian>(255)?; // 0x62 bottom light PWM
    buf.write_u32::<LittleEndian>(0)?; // 0x64 encryption key (0 = unencrypted)
    buf.write_u32::<LittleEndian>(slicer_info_off)?; // 0x68
    buf.write_u32::<LittleEndian>(SLICER_INFO_LEN)?; // 0x6C
    debug_assert_eq!(buf.len() as u32, HEADER_LEN);

    // 2. Preview blocks.
    buf.extend_from_slice(&previews);

    // 3. PrintParameters block (0x3C bytes).
    debug_assert_eq!(buf.len() as u32, print_params_off);
    buf.write_f32::<LittleEndian>(job.bottom.lift_height_mm)?; // 0x00
    buf.write_f32::<LittleEndian>(job.bottom.lift_speed_mm_min)?; // 0x04
    buf.write_f32::<LittleEndian>(job.normal.lift_height_mm)?; // 0x08
    buf.write_f32::<LittleEndian>(job.normal.lift_speed_mm_min)?; // 0x0C
    buf.write_f32::<LittleEndian>(job.normal.retract_speed_mm_min)?; // 0x10
    buf.write_f32::<LittleEndian>(0.0)?; // 0x14 resin volume (ml)
    buf.write_f32::<LittleEndian>(0.0)?; // 0x18 resin weight (g)
    buf.write_f32::<LittleEndian>(0.0)?; // 0x1C resin cost
    buf.write_f32::<LittleEndian>(job.bottom.light_off_delay_s)?; // 0x20
    buf.write_f32::<LittleEndian>(job.normal.light_off_delay_s)?; // 0x24
    buf.write_u32::<LittleEndian>(job.bottom_layers)?; // 0x28
    buf.write_u32::<LittleEndian>(0)?; // 0x2C padding
    buf.write_u32::<LittleEndian>(0)?; // 0x30 padding
    buf.write_u32::<LittleEndian>(0)?; // 0x34 padding
    buf.write_u32::<LittleEndian>(0)?; // 0x38 padding

    // 4. SlicerInfo block (0x4C packed bytes).
    debug_assert_eq!(buf.len() as u32, slicer_info_off);
    buf.write_f32::<LittleEndian>(0.0)?; // 0x00 bottom lift height 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x04 bottom lift speed 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x08 lift height 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x0C lift speed 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x10 retract height 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x14 retract speed 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x18 rest time after lift
    buf.write_u32::<LittleEndian>(machine_name_off)?; // 0x1C
    buf.write_u32::<LittleEndian>(machine_name_size)?; // 0x20
    buf.write_u8(0x07)?; // 0x24 CTB anti-alias flag: no AA
    buf.write_u16::<LittleEndian>(0)?; // 0x25 padding
    buf.write_u8(0x40)?; // 0x27 per-layer settings, v4
    buf.write_u32::<LittleEndian>(0)?; // 0x28 modified timestamp (deterministic)
    buf.write_u32::<LittleEndian>(1)?; // 0x2C slicer anti-alias level
    buf.write_u32::<LittleEndian>(0)?; // 0x30 software version (not claimed)
    buf.write_f32::<LittleEndian>(0.0)?; // 0x34 rest time after retract
    buf.write_f32::<LittleEndian>(0.0)?; // 0x38 rest time after lift 2
    buf.write_u32::<LittleEndian>(0)?; // 0x3C transition layer count
    buf.write_u32::<LittleEndian>(print_params_v4_off)?; // 0x40
    buf.write_u32::<LittleEndian>(0)?; // 0x44 padding
    buf.write_u32::<LittleEndian>(0)?; // 0x48 padding

    // 5. Machine name and zero-filled notice area.
    buf.write_all(machine_name_bytes)?;
    debug_assert_eq!(buf.len() as u32, notice_off);
    buf.resize(buf.len() + NOTICE_LEN as usize, 0);

    // 6. PrintParametersV4 (21 fields plus 380 reserved bytes).
    debug_assert_eq!(buf.len() as u32, print_params_v4_off);
    buf.write_f32::<LittleEndian>(job.bottom.retract_speed_mm_min)?; // 0x00
    buf.write_f32::<LittleEndian>(0.0)?; // 0x04 bottom retract speed 2
    buf.write_u32::<LittleEndian>(0)?; // 0x08 padding
    buf.write_f32::<LittleEndian>(4.0)?; // 0x0C observed constant 4
    buf.write_u32::<LittleEndian>(0)?; // 0x10 padding
    buf.write_f32::<LittleEndian>(4.0)?; // 0x14 observed constant 4
    buf.write_f32::<LittleEndian>(0.0)?; // 0x18 rest time after retract
    buf.write_f32::<LittleEndian>(0.0)?; // 0x1C rest time after lift
    buf.write_f32::<LittleEndian>(0.0)?; // 0x20 rest time before lift
    buf.write_f32::<LittleEndian>(0.0)?; // 0x24 bottom retract height 2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x28 unknown
    buf.write_u32::<LittleEndian>(0)?; // 0x2C unknown
    buf.write_u32::<LittleEndian>(5)?; // 0x30 observed constant 5
    buf.write_u32::<LittleEndian>(n.saturating_sub(1))?; // 0x34 last layer index
    for _ in 0..4 {
        buf.write_u32::<LittleEndian>(0)?; // 0x38..=0x44 padding
    }
    buf.write_u32::<LittleEndian>(notice_off)?; // 0x48 notice address
    buf.write_u32::<LittleEndian>(NOTICE_LEN)?; // 0x4C notice length
    buf.write_u32::<LittleEndian>(0)?; // 0x50 resin parameters (v5 only)
    buf.resize(buf.len() + 380, 0); // 0x54 reserved

    // 7. Layer definition table (36 bytes per layer).
    debug_assert_eq!(buf.len() as u32, layer_table_off);
    let mut running = layer_data_off;
    for (i, enc) in encoded.iter().enumerate() {
        let enc_len = u32::try_from(enc.len())
            .map_err(|_| Error::Invalid(format!("layer {} encoded size exceeds u32::MAX", i)))?;
        let layer = &job.layers[i];
        let data_offset = running
            .checked_add(LAYER_DATA_EX_LEN)
            .ok_or_else(|| Error::Invalid(format!("layer {} data offset overflow", i)))?;
        write_layer_def(&mut buf, layer.z_mm, &layer.params, data_offset, enc_len)?;
        running = data_offset
            .checked_add(enc_len)
            .ok_or_else(|| Error::Invalid(format!("layer {} data offset overflow", i)))?;
    }

    // 8. Per-layer extended definition followed by CTB RLE image data.
    debug_assert_eq!(buf.len() as u32, layer_data_off);
    for (i, enc) in encoded.iter().enumerate() {
        let layer = &job.layers[i];
        let data_offset = buf.len() as u32 + LAYER_DATA_EX_LEN;
        let data_len = enc.len() as u32;
        write_layer_data_ex(&mut buf, layer, data_offset, data_len)?;
        buf.write_all(enc)?;
    }
    debug_assert_eq!(buf.len() as u32, running);

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::ReadBytesExt;
    use lumislice_core::LayerImage;
    use std::io::{Cursor, Read, Seek, SeekFrom};

    fn demo_job() -> PrintJob {
        let lp = LayerParams {
            exposure_s: 2.5,
            lift_height_mm: 6.0,
            lift_speed_mm_min: 60.0,
            retract_speed_mm_min: 150.0,
            light_off_delay_s: 0.5,
        };
        let mut img = LayerImage::new(64, 64);
        for y in 20..40 {
            for x in 20..40 {
                img.pixels[(y * 64 + x) as usize] = 0xFF;
            }
        }
        let layers = (0..3)
            .map(|i| Layer {
                image: img.clone(),
                z_mm: 0.05 * (i + 1) as f32,
                params: lp,
            })
            .collect();
        PrintJob {
            machine_name: "LumisliceDemo".into(),
            resolution: (64, 64),
            display_mm: (68.04, 120.96),
            machine_z_mm: 160.0,
            layer_height_mm: 0.05,
            bottom_layers: 4,
            bottom: LayerParams {
                exposure_s: 30.0,
                ..lp
            },
            normal: lp,
            layers,
        }
    }

    #[test]
    fn header_magic_version_and_blocks_round_trip() {
        let job = demo_job();
        let bytes = write(&job).unwrap();
        let mut c = Cursor::new(&bytes);

        assert_eq!(c.read_u32::<LittleEndian>().unwrap(), MAGIC_CTB_V4);
        assert_eq!(c.read_u32::<LittleEndian>().unwrap(), VERSION);

        // Verify PrintParameters and SlicerInfo offsets/sizes are in bounds.
        c.seek(SeekFrom::Start(0x54)).unwrap();
        let pp_off = c.read_u32::<LittleEndian>().unwrap();
        let pp_size = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(pp_size, PRINT_PARAMS_LEN);
        assert!((pp_off as usize) + (pp_size as usize) <= bytes.len());

        c.seek(SeekFrom::Start(0x64)).unwrap();
        let enc_key = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(enc_key, 0);
        let si_off = c.read_u32::<LittleEndian>().unwrap();
        let si_size = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(si_size, SLICER_INFO_LEN);
        assert!((si_off as usize) + (si_size as usize) <= bytes.len());

        // Verify packed SlicerInfo fields and machine name.
        c.seek(SeekFrom::Start(si_off as u64 + 0x1C)).unwrap();
        let name_off = c.read_u32::<LittleEndian>().unwrap();
        let name_len = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(bytes[si_off as usize + 0x24], 0x07);
        assert_eq!(bytes[si_off as usize + 0x27], 0x40);
        assert_eq!(
            &bytes[name_off as usize..(name_off + name_len) as usize],
            b"LumisliceDemo"
        );

        c.seek(SeekFrom::Start(si_off as u64 + 0x40)).unwrap();
        let pp_v4_off = c.read_u32::<LittleEndian>().unwrap() as usize;
        assert_eq!(pp_v4_off, (name_off + name_len + NOTICE_LEN) as usize);
        assert_eq!(
            (&bytes[pp_v4_off..pp_v4_off + 4])
                .read_f32::<LittleEndian>()
                .unwrap(),
            150.0
        );
        c.seek(SeekFrom::Start(0x40)).unwrap();
        assert_eq!(
            pp_v4_off + PRINT_PARAMS_V4_LEN as usize,
            c.read_u32::<LittleEndian>().unwrap() as usize
        );
    }

    #[test]
    fn header_and_block_byte_vector() {
        let bytes = write(&demo_job()).unwrap();
        let u32_at =
            |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        let f32_at =
            |offset: usize| f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());

        assert_eq!(&bytes[0..8], &[0x06, 0x01, 0xFD, 0x12, 4, 0, 0, 0]);
        assert_eq!(MAGIC_CTB, 0x12FD0086);
        assert_eq!(f32_at(0x08), 68.04);
        assert_eq!(f32_at(0x0C), 120.96);
        assert_eq!(f32_at(0x10), 160.0);
        assert_eq!(u32_at(0x14), 0);
        assert_eq!(u32_at(0x18), 0);
        assert_eq!(f32_at(0x1C), 0.15);
        assert_eq!(f32_at(0x20), 0.05);
        assert_eq!(f32_at(0x24), 2.5);
        assert_eq!(f32_at(0x28), 30.0);
        assert_eq!(f32_at(0x2C), 0.5);
        assert_eq!(u32_at(0x30), 4);
        assert_eq!(u32_at(0x34), 64);
        assert_eq!(u32_at(0x38), 64);
        assert_eq!(u32_at(0x3C), 146);
        assert_eq!(u32_at(0x40), 1113);
        assert_eq!(u32_at(0x44), 3);
        assert_eq!(u32_at(0x48), 112);
        assert_eq!(u32_at(0x4C), 0);
        assert_eq!(u32_at(0x50), 1);
        assert_eq!(u32_at(0x54), 180);
        assert_eq!(u32_at(0x58), 60);
        assert_eq!(u32_at(0x5C), 1);
        assert_eq!(u16::from_le_bytes([bytes[0x60], bytes[0x61]]), 255);
        assert_eq!(u16::from_le_bytes([bytes[0x62], bytes[0x63]]), 255);
        assert_eq!(u32_at(0x64), 0);
        assert_eq!(u32_at(0x68), 240);
        assert_eq!(u32_at(0x6C), 76);
    }

    #[test]
    fn layer_table_offsets_in_bounds_and_rle_round_trip() {
        let job = demo_job();
        let bytes = write(&job).unwrap();
        let mut c = Cursor::new(&bytes);

        c.seek(SeekFrom::Start(0x40)).unwrap();
        let table_off = c.read_u32::<LittleEndian>().unwrap();
        let layer_count = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(layer_count, 3);
        assert!(
            (table_off as usize) + (layer_count as usize) * (LAYER_DEF_LEN as usize) <= bytes.len()
        );

        for i in 0..layer_count {
            c.seek(SeekFrom::Start(
                table_off as u64 + (i * LAYER_DEF_LEN) as u64,
            ))
            .unwrap();
            let z = c.read_f32::<LittleEndian>().unwrap();
            let _exp = c.read_f32::<LittleEndian>().unwrap();
            let _off_delay = c.read_f32::<LittleEndian>().unwrap();
            let data_off = c.read_u32::<LittleEndian>().unwrap();
            let data_len = c.read_u32::<LittleEndian>().unwrap();
            let page_number = c.read_u32::<LittleEndian>().unwrap();
            let table_size = c.read_u32::<LittleEndian>().unwrap();

            assert!((z - job.layers[i as usize].z_mm).abs() < 1e-6);
            assert_eq!(page_number, 0);
            assert_eq!(table_size, LAYER_DATA_EX_LEN);
            assert!((data_off as usize) + (data_len as usize) <= bytes.len());

            let ex_off = data_off - LAYER_DATA_EX_LEN;
            assert_eq!(
                u32::from_le_bytes(
                    bytes[(ex_off + 12) as usize..(ex_off + 16) as usize]
                        .try_into()
                        .unwrap()
                ),
                data_off
            );
            assert_eq!(
                u32::from_le_bytes(
                    bytes[(ex_off + 36) as usize..(ex_off + 40) as usize]
                        .try_into()
                        .unwrap()
                ),
                LAYER_DATA_EX_LEN + data_len
            );
            c.seek(SeekFrom::Start(data_off as u64)).unwrap();
            let mut raw = vec![0u8; data_len as usize];
            c.read_exact(&mut raw).unwrap();

            let decoded = decode_rle(&raw, 64 * 64).unwrap();
            let expect: Vec<u8> = job.layers[i as usize]
                .image
                .pixels
                .iter()
                .map(|&p| if p >= 0x80 { 0xFF } else { 0x00 })
                .collect();
            assert_eq!(decoded, expect);
        }
    }

    #[test]
    fn rle_multi_byte_run_lengths_round_trip() {
        // Test 1-pixel, 1-byte (127), 2-byte (128 & 16383), and 3-byte (20000) runs.
        let mut pixels = Vec::new();
        pixels.push(0xFF); // 1 pixel
        pixels.extend(std::iter::repeat(0x00).take(127)); // 1-byte length
        pixels.extend(std::iter::repeat(0xFF).take(128)); // 2-byte length
        pixels.extend(std::iter::repeat(0x00).take(16_383)); // max 2-byte length
        pixels.extend(std::iter::repeat(0xFF).take(20_000)); // 3-byte length

        let enc = encode_rle(&pixels);
        let dec = decode_rle(&enc, pixels.len()).unwrap();
        assert_eq!(dec, pixels);
    }

    #[test]
    fn grayscale_rle_matches_public_vectors() {
        assert_eq!(encode_rle_grayscale(&[255]), [0x7F]);
        assert_eq!(encode_rle_grayscale(&[255; 42]), [0xFF, 0x2A]);
        assert_eq!(encode_rle_grayscale(&[128; 500]), [0xC0, 0x81, 0xF4]);
        assert_eq!(
            encode_rle_grayscale(&[0, 1, 128, 200, 255]),
            [0x80, 2, 64, 100, 127]
        );
        assert_eq!(decode_rle(&[0x01, 0x40, 0x41], 3).unwrap(), [3, 129, 131]);
    }

    #[test]
    fn rle_rejects_invalid_streams() {
        // Zero-length run (continuation set, length 0).
        assert!(decode_rle(&[0xFF, 0x00], 1).is_err());
        // Truncated continuation.
        assert!(decode_rle(&[0x80], 1).is_err());
        // Invalid prefix byte >= 0xF0.
        assert!(decode_rle(&[0x80, 0xF0], 1).is_err());
        // Overlong payload.
        assert!(decode_rle(&[0xFF, 10], 5).is_err());
    }

    #[test]
    fn rejects_invalid_inputs() {
        let mut job = demo_job();
        job.resolution = (0, 64);
        assert!(write(&job).is_err());

        let mut job = demo_job();
        job.resolution = (64, 0);
        assert!(write(&job).is_err());

        let mut job = demo_job();
        job.layers[0].image = LayerImage::new(32, 64);
        assert!(write(&job).is_err());

        let mut job = demo_job();
        job.layers[0].image.pixels.pop();
        assert!(write(&job).is_err());
    }
}
