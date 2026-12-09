use lumislice_fileformats::ctb;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[test]
fn sample_cube_produces_valid_ctb_v4() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let output_path = std::env::temp_dir().join(format!(
        "lumislice-cube-{}-{unique}.ctb",
        std::process::id()
    ));

    let result = Command::new(env!("CARGO_BIN_EXE_lumislice"))
        .current_dir(workspace)
        .arg("assets/cube.stl")
        .arg(&output_path)
        .args([
            "--resolution-x",
            "64",
            "--resolution-y",
            "64",
            "--display-mm-x",
            "12.8",
            "--display-mm-y",
            "12.8",
            "--machine-z",
            "20",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "CLI failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("Layers: 200"));

    let bytes = fs::read(&output_path).unwrap();
    assert_eq!(read_u32(&bytes, 0), ctb::MAGIC_CTB_V4);
    assert_eq!(read_u32(&bytes, 0x64), 0);
    assert_eq!(read_u32(&bytes, 4), 4);
    let layer_count = read_u32(&bytes, 0x44);
    assert!(layer_count > 0);
    assert_eq!(layer_count, 200);

    let table_offset = read_u32(&bytes, 0x40) as usize;
    for layer_index in 0..layer_count as usize {
        let entry = table_offset + layer_index * 36;
        let data_offset = read_u32(&bytes, entry + 12) as usize;
        let data_len = read_u32(&bytes, entry + 16) as usize;
        let encoded = &bytes[data_offset..data_offset + data_len];
        let decoded = ctb::decode_rle(encoded, 64 * 64).unwrap();
        assert!(
            decoded.iter().any(|&pixel| pixel == 0xFF),
            "layer {layer_index} is empty"
        );
    }

    let last_entry = table_offset + (layer_count as usize - 1) * 36;
    let last_z = f32::from_le_bytes(bytes[last_entry..last_entry + 4].try_into().unwrap());
    assert_eq!(last_z, 10.0);

    for (header_field, width, height) in [(0x48, 200, 125), (0x3C, 400, 300)] {
        let preview_offset = read_u32(&bytes, header_field) as usize;
        assert_eq!(read_u32(&bytes, preview_offset), width);
        assert_eq!(read_u32(&bytes, preview_offset + 4), height);
        let image_offset = read_u32(&bytes, preview_offset + 8) as usize;
        let image_len = read_u32(&bytes, preview_offset + 12) as usize;
        assert_eq!(image_offset, preview_offset + 32);
        let preview = ctb::decode_preview_rle(
            &bytes[image_offset..image_offset + image_len],
            width,
            height,
        )
        .unwrap();
        assert!(preview.iter().any(|&pixel| pixel != 0));
        assert!(preview.iter().any(|&pixel| pixel == 0));
    }

    fs::remove_file(output_path).unwrap();
}
