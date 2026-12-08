//! CBDDLP writer (magic 0x12FD0019), the simplest unencrypted file in the
//! Chitubox/Photon family. Field layout follows the public format description
//! documented by UVtools. Anti-alias level 1, single image set.
//!
//! Layout written here (all little-endian):
//!   Header (0x70 bytes) -> small preview -> large preview -> layer table ->
//!   per-layer RLE1 data.

use crate::rle;
use byteorder::{LittleEndian, WriteBytesExt};
use lumislice_core::{PrintJob, Result};
use std::io::Write;

pub const MAGIC_CBDDLP: u32 = 0x12FD0019;
pub const VERSION: u32 = 2;
const HEADER_LEN: u32 = 0x70;
const LAYER_DEF_LEN: u32 = 36; // 9 * u32/f32

fn write_preview<W: Write>(w: &mut W) -> Result<(u32, u32)> {
    // Minimal 1x1 empty preview (RLE15 run of one transparent-ish pixel pair).
    // offset/size returned so the header can point at it.
    let offset = 0u32; // patched by caller
    let data: [u8; 4] = [0, 0, 0, 0];
    w.write_u32::<LittleEndian>(1)?; // width
    w.write_u32::<LittleEndian>(1)?; // height
    w.write_u32::<LittleEndian>(0)?; // image data offset (patched later if used)
    w.write_u32::<LittleEndian>(data.len() as u32)?;
    w.write_all(&data)?;
    Ok((offset, 16 + data.len() as u32))
}

/// Serialize a [`PrintJob`] to CBDDLP bytes.
pub fn write(job: &PrintJob) -> Result<Vec<u8>> {
    let (px_w, px_h) = job.resolution;
    let n = job.layers.len() as u32;

    // Encode all layers first so we know sizes.
    let encoded: Vec<Vec<u8>> = job
        .layers
        .iter()
        .map(|l| rle::encode(&l.image.pixels))
        .collect();

    // Preview blocks.
    let mut previews = Vec::new();
    let small_off = HEADER_LEN;
    let (_a, small_size) = write_preview(&mut previews)?;
    let large_off = small_off + small_size;
    let (_b, large_size) = write_preview(&mut previews)?;

    let layer_table_off = large_off + large_size;
    let layer_data_off = layer_table_off + n * LAYER_DEF_LEN;

    // Header.
    let mut buf = Vec::new();
    buf.write_u32::<LittleEndian>(MAGIC_CBDDLP)?;
    buf.write_u32::<LittleEndian>(VERSION)?;
    buf.write_f32::<LittleEndian>(job.display_mm.0)?;
    buf.write_f32::<LittleEndian>(job.display_mm.1)?;
    buf.write_f32::<LittleEndian>(job.machine_z_mm)?;
    buf.write_f32::<LittleEndian>(0.0)?; // unknown/reserved
    buf.write_f32::<LittleEndian>(0.0)?;
    buf.write_f32::<LittleEndian>(job.layer_height_mm)?;
    buf.write_f32::<LittleEndian>(job.normal.exposure_s)?;
    buf.write_f32::<LittleEndian>(job.bottom.exposure_s)?;
    buf.write_f32::<LittleEndian>(job.normal.light_off_delay_s)?;
    buf.write_u32::<LittleEndian>(job.bottom_layers)?;
    buf.write_u32::<LittleEndian>(px_w)?;
    buf.write_u32::<LittleEndian>(px_h)?;
    buf.write_u32::<LittleEndian>(large_off)?; // large preview offset
    buf.write_u32::<LittleEndian>(layer_table_off)?;
    buf.write_u32::<LittleEndian>(n)?;
    buf.write_u32::<LittleEndian>(small_off)?; // small preview offset
    buf.write_u32::<LittleEndian>(0)?; // print time (s), filled later if known
    buf.write_u32::<LittleEndian>(1)?; // projector type
    buf.write_u32::<LittleEndian>(1)?; // AA level
    // pad header out to HEADER_LEN
    while (buf.len() as u32) < HEADER_LEN {
        buf.write_u8(0)?;
    }

    buf.extend_from_slice(&previews);

    // Layer definition table.
    let mut running = layer_data_off;
    for (i, enc) in encoded.iter().enumerate() {
        let z = job.layers[i].z_mm;
        let p = &job.layers[i].params;
        buf.write_f32::<LittleEndian>(z)?;
        buf.write_f32::<LittleEndian>(p.exposure_s)?;
        buf.write_f32::<LittleEndian>(p.light_off_delay_s)?;
        buf.write_u32::<LittleEndian>(running)?;
        buf.write_u32::<LittleEndian>(enc.len() as u32)?;
        buf.write_u32::<LittleEndian>(0)?; // reserved
        buf.write_u32::<LittleEndian>(0)?;
        buf.write_u32::<LittleEndian>(0)?;
        buf.write_u32::<LittleEndian>(0)?;
        running += enc.len() as u32;
    }

    // Layer image data.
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
            .map(|i| Layer { image: img.clone(), z_mm: 0.05 * (i + 1) as f32, params: lp })
            .collect();
        PrintJob {
            machine_name: "Demo".into(),
            resolution: (64, 64),
            display_mm: (68.04, 120.96),
            machine_z_mm: 160.0,
            layer_height_mm: 0.05,
            bottom_layers: 4,
            bottom: LayerParams { exposure_s: 30.0, ..lp },
            normal: lp,
            layers,
        }
    }

    #[test]
    fn header_and_layers_round_trip() {
        let job = demo_job();
        let bytes = write(&job).unwrap();
        let mut c = Cursor::new(&bytes);
        assert_eq!(c.read_u32::<LittleEndian>().unwrap(), MAGIC_CBDDLP);
        assert_eq!(c.read_u32::<LittleEndian>().unwrap(), VERSION);

        // layer count field at offset 0x40 (see header layout).
        c.seek(SeekFrom::Start(0x40)).unwrap();
        let n = c.read_u32::<LittleEndian>().unwrap();
        assert_eq!(n, 3);

        // layer table offset at 0x3C.
        c.seek(SeekFrom::Start(0x3C)).unwrap();
        let table_off = c.read_u32::<LittleEndian>().unwrap();

        // Read first layer def and decode its RLE back to the thresholded image.
        c.seek(SeekFrom::Start(table_off as u64)).unwrap();
        let _z = c.read_f32::<LittleEndian>().unwrap();
        let _exp = c.read_f32::<LittleEndian>().unwrap();
        let _off_delay = c.read_f32::<LittleEndian>().unwrap();
        let data_off = c.read_u32::<LittleEndian>().unwrap();
        let data_len = c.read_u32::<LittleEndian>().unwrap();

        c.seek(SeekFrom::Start(data_off as u64)).unwrap();
        let mut raw = vec![0u8; data_len as usize];
        c.read_exact(&mut raw).unwrap();
        let decoded = rle::decode(&raw, 64 * 64).unwrap();
        let expect: Vec<u8> = job.layers[0]
            .image
            .pixels
            .iter()
            .map(|&p| if p >= 0x80 { 0xFF } else { 0x00 })
            .collect();
        assert_eq!(decoded, expect);
    }
}
