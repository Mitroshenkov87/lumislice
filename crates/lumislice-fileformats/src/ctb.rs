//! Unencrypted CTB v4 writer (magic 0x12FD0086, version 4).
//!
//! Byte layout and RLE codec follow the public CTB format description
//! documented by UVtools.
//!
//! Layout written here (all little-endian, unencrypted):
//!   - CTB Header (0x6C bytes)
//!   - Small preview block (32-byte header + 2-byte 1x1 black RGB565 pixel)
//!   - Large preview block (32-byte header + 2-byte 1x1 black RGB565 pixel)
//!   - PrintParameters block (0x3C bytes)
//!   - SlicerInfo block (0x4C bytes)
//!   - Machine name UTF-8 bytes (if non-empty)
//!   - Per-layer definition table (`layer_count * 36` bytes)
//!   - Per-layer CTB RLE image data
//!
//! Anti-aliasing: currently writes AA=1 (1-bit thresholded at 0x80 -> 7-bit
//! grayscale 0x00 or 0x7F).
//! TODO: support AA > 1 multi-level grayscale encoding (0x00..=0x7F) once
//! grayscale gamma/quantisation behaviour is verified against public specs.

use byteorder::{LittleEndian, WriteBytesExt};
use lumislice_core::{Error, PrintJob, Result};
use std::io::Write;

pub const MAGIC_CTB: u32 = 0x12FD0086;
pub const VERSION: u32 = 4;

const HEADER_LEN: u32 = 0x6C; // 108 bytes
const PREVIEW_HEADER_LEN: u32 = 32; // 8 * u32
const PRINT_PARAMS_LEN: u32 = 0x3C; // 60 bytes (15 * 4)
const SLICER_INFO_LEN: u32 = 0x4C; // 76 bytes (19 * 4)
const LAYER_DEF_LEN: u32 = 36; // 9 * 4

const MAX_RLE_RUN: usize = 0x0FFF_FFFF;

/// Encode a grayscale layer buffer into CTB RLE bytes (AA=1, thresholded at
/// `0x80`).
///
/// Format per the public UVtools CTB specification:
/// - Each run starts with a colour byte: bits `0..=6` hold the 7-bit grayscale
///   level (`0x00` = off, `0x7F` = full cure), and bit 7 is the run-length
///   continuation flag.
/// - Bit 7 = `0`: run length is 1 (no length bytes follow).
/// - Bit 7 = `1`: 1 to 4 big-endian length bytes follow, prefixed in the first
///   length byte:
///   - `0xxxxxxx` -> 1 byte  (`1..=127`)
///   - `10xxxxxx` -> 2 bytes (`128..=16_383`)
///   - `110xxxxx` -> 3 bytes (`16_384..=2_097_151`)
///   - `1110xxxx` -> 4 bytes (`2_097_152..=268_435_455`)
///
/// TODO: support AA > 1 by quantising 8-bit pixels to 7-bit `0x00..=0x7F`
/// instead of thresholding at `0x80`.
pub fn encode_rle(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() / 8 + 1);
    if pixels.is_empty() {
        return out;
    }

    let to_gray7 = |p: u8| -> u8 {
        if p >= 0x80 {
            0x7F
        } else {
            0x00
        }
    };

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
        let gray8 = if gray7 == 0 {
            0x00u8
        } else if gray7 == 0x7F {
            0xFFu8
        } else {
            (gray7 << 1) | (gray7 >> 6)
        };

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

    // Layer definition table and layer RLE payloads.
    let layer_table_off = after_slicer_info
        .checked_add(machine_name_size)
        .ok_or_else(|| Error::Invalid("layer table offset overflow".into()))?;
    let table_bytes = n
        .checked_mul(LAYER_DEF_LEN)
        .ok_or_else(|| Error::Invalid("layer table size overflow".into()))?;
    let layer_data_off = layer_table_off
        .checked_add(table_bytes)
        .ok_or_else(|| Error::Invalid("layer data offset overflow".into()))?;

    // 1. CTB v4 Header (0x6C bytes).
    let mut buf = Vec::new();
    buf.write_u32::<LittleEndian>(MAGIC_CTB)?; // 0x00
    buf.write_u32::<LittleEndian>(VERSION)?; // 0x04
    buf.write_f32::<LittleEndian>(job.display_mm.0)?; // 0x08
    buf.write_f32::<LittleEndian>(job.display_mm.1)?; // 0x0C
    buf.write_f32::<LittleEndian>(job.machine_z_mm)?; // 0x10
    buf.write_u32::<LittleEndian>(0)?; // 0x14 reserved
    buf.write_u32::<LittleEndian>(0)?; // 0x18 reserved
    buf.write_f32::<LittleEndian>(job.layer_height_mm)?; // 0x1C
    buf.write_f32::<LittleEndian>(job.normal.exposure_s)?; // 0x20
    buf.write_f32::<LittleEndian>(job.bottom.exposure_s)?; // 0x24
    buf.write_f32::<LittleEndian>(job.normal.light_off_delay_s)?; // 0x28
    buf.write_u32::<LittleEndian>(job.bottom_layers)?; // 0x2C
    buf.write_u32::<LittleEndian>(px_w)?; // 0x30
    buf.write_u32::<LittleEndian>(px_h)?; // 0x34
    buf.write_u32::<LittleEndian>(large_off)?; // 0x38
    buf.write_u32::<LittleEndian>(layer_table_off)?; // 0x3C
    buf.write_u32::<LittleEndian>(n)?; // 0x40
    buf.write_u32::<LittleEndian>(small_off)?; // 0x44
    buf.write_u32::<LittleEndian>(0)?; // 0x48 print time (s)
    buf.write_u32::<LittleEndian>(1)?; // 0x4C projection type (LCD mirror)
    buf.write_u32::<LittleEndian>(print_params_off)?; // 0x50
    buf.write_u32::<LittleEndian>(PRINT_PARAMS_LEN)?; // 0x54
    buf.write_u32::<LittleEndian>(1)?; // 0x58 anti-alias level (AA=1)
    buf.write_u16::<LittleEndian>(255)?; // 0x5C light PWM
    buf.write_u16::<LittleEndian>(255)?; // 0x5E bottom light PWM
    buf.write_u32::<LittleEndian>(0)?; // 0x60 encryption key (0 = unencrypted)
    buf.write_u32::<LittleEndian>(slicer_info_off)?; // 0x64
    buf.write_u32::<LittleEndian>(SLICER_INFO_LEN)?; // 0x68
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

    // 4. SlicerInfo block (0x4C bytes).
    debug_assert_eq!(buf.len() as u32, slicer_info_off);
    buf.write_f32::<LittleEndian>(0.0)?; // 0x00 bottom_lift_height_2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x04 bottom_lift_speed_2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x08 lift_height_2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x0C lift_speed_2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x10 retract_height_2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x14 retract_speed_2
    buf.write_f32::<LittleEndian>(0.0)?; // 0x18 rest_time_before_lift
    buf.write_f32::<LittleEndian>(0.0)?; // 0x1C rest_time_after_lift
    buf.write_f32::<LittleEndian>(0.0)?; // 0x20 rest_time_after_retract
    buf.write_f32::<LittleEndian>(job.bottom.retract_speed_mm_min)?; // 0x24 bottom_retract_speed
    buf.write_f32::<LittleEndian>(0.0)?; // 0x28 bottom_retract_speed_2
    buf.write_u32::<LittleEndian>(0)?; // 0x2C reserved
    buf.write_u32::<LittleEndian>(0)?; // 0x30 reserved
    buf.write_u32::<LittleEndian>(0)?; // 0x34 reserved
    buf.write_u32::<LittleEndian>(machine_name_off)?; // 0x38 machine name offset
    buf.write_u32::<LittleEndian>(machine_name_size)?; // 0x3C machine name size
    buf.write_u32::<LittleEndian>(0)?; // 0x40 encryption mode (0 = unencrypted)
    buf.write_u32::<LittleEndian>(0)?; // 0x44 slicer version
    buf.write_u32::<LittleEndian>(0)?; // 0x48 transition layer count

    // 5. Machine name bytes.
    if !machine_name_bytes.is_empty() {
        buf.write_all(machine_name_bytes)?;
    }

    // 6. Layer definition table (36 bytes per layer).
    debug_assert_eq!(buf.len() as u32, layer_table_off);
    let mut running = layer_data_off;
    for (i, enc) in encoded.iter().enumerate() {
        let enc_len = u32::try_from(enc.len())
            .map_err(|_| Error::Invalid(format!("layer {} encoded size exceeds u32::MAX", i)))?;
        let next_running = running
            .checked_add(enc_len)
            .ok_or_else(|| Error::Invalid(format!("layer {} data offset overflow", i)))?;
        let z = job.layers[i].z_mm;
        let p = &job.layers[i].params;
        buf.write_f32::<LittleEndian>(z)?; // 0x00 z height
        buf.write_f32::<LittleEndian>(p.exposure_s)?; // 0x04 exposure time
        buf.write_f32::<LittleEndian>(p.light_off_delay_s)?; // 0x08 light-off delay
        buf.write_u32::<LittleEndian>(running)?; // 0x0C image data offset
        buf.write_u32::<LittleEndian>(enc_len)?; // 0x10 image data length
        buf.write_u32::<LittleEndian>(0)?; // 0x14 reserved
        buf.write_u32::<LittleEndian>(0)?; // 0x18 extended table size (0 = none)
        buf.write_u32::<LittleEndian>(0)?; // 0x1C reserved
        buf.write_u32::<LittleEndian>(0)?; // 0x20 reserved
        running = next_running;
    }

    // 7. Per-layer CTB RLE image data.
    debug_assert_eq!(buf.len() as u32, layer_data_off);
    for enc in &encoded {
        buf.write_all(enc)?;
    }

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::ReadBytesExt;
    use lumislice_core::{Layer, LayerImage, LayerParams};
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

        assert_eq!(c.read_u32::<LittleEndian>().unwrap(), MAGIC_CTB);
        assert_eq!(c.read_u32::<LittleEndian>().unwrap(), VERSION);

        // Verify PrintParameters and SlicerInfo offsets/sizes are in bounds.
        c.seek(SeekFrom::Start(0x50)).unwrap();
        let pp_off = c.read_u32::<LittleEndian>().unwrap();
        let pp_size = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(pp_size, PRINT_PARAMS_LEN);
        assert!((pp_off as usize) + (pp_size as usize) <= bytes.len());

        c.seek(SeekFrom::Start(0x60)).unwrap();
        let enc_key = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(enc_key, 0);
        let si_off = c.read_u32::<LittleEndian>().unwrap();
        let si_size = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(si_size, SLICER_INFO_LEN);
        assert!((si_off as usize) + (si_size as usize) <= bytes.len());

        // Verify machine name stored via SlicerInfo.
        c.seek(SeekFrom::Start(si_off as u64 + 0x38)).unwrap();
        let name_off = c.read_u32::<LittleEndian>().unwrap();
        let name_len = c.read_u32::<LittleEndian>().unwrap();
        let enc_mode = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(enc_mode, 0);
        assert_eq!(
            &bytes[name_off as usize..(name_off + name_len) as usize],
            b"LumisliceDemo"
        );
    }

    #[test]
    fn layer_table_offsets_in_bounds_and_rle_round_trip() {
        let job = demo_job();
        let bytes = write(&job).unwrap();
        let mut c = Cursor::new(&bytes);

        c.seek(SeekFrom::Start(0x3C)).unwrap();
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

            assert!((z - job.layers[i as usize].z_mm).abs() < 1e-6);
            assert!((data_off as usize) + (data_len as usize) <= bytes.len());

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
