use lumislice_core::{Layer, LayerParams, PrintJob, Printer};
use lumislice_fileformats::{ctb, ctb_encrypted};
use lumislice_slice::{rasterize, slice_at_z, Mesh};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn centered_mesh(mesh: &Mesh, printer: &Printer) -> Mesh {
    let (lo, hi) = mesh.bounds();
    let offset = [
        printer.display_mm_x * 0.5 - (lo[0] + hi[0]) * 0.5,
        printer.display_mm_y * 0.5 - (lo[1] + hi[1]) * 0.5,
        -lo[2],
    ];
    Mesh {
        tris: mesh
            .tris
            .iter()
            .map(|triangle| {
                triangle.map(|vertex| {
                    [
                        vertex[0] + offset[0],
                        vertex[1] + offset[1],
                        vertex[2] + offset[2],
                    ]
                })
            })
            .collect(),
    }
}

pub fn slice_model(mesh: &Mesh, printer: &Printer, layer_height: f32) -> Result<PrintJob, String> {
    if !layer_height.is_finite() || layer_height <= 0.0 {
        return Err("Layer height must be greater than zero".into());
    }
    let mesh = centered_mesh(mesh, printer);
    let (_, hi) = mesh.bounds();
    if hi[0] > printer.display_mm_x
        || hi[1] > printer.display_mm_y
        || hi[2] > printer.build_height_mm
    {
        return Err("The model exceeds the selected printer's build volume".into());
    }
    let layer_count = (hi[2] / layer_height).ceil();
    if !layer_count.is_finite() || layer_count <= 0.0 || layer_count > u32::MAX as f32 {
        return Err("The model height produces an invalid layer count".into());
    }
    let layer_count = layer_count as u32;
    let normal = LayerParams {
        exposure_s: printer.defaults.default_exposure_s.unwrap_or(2.5),
        lift_height_mm: printer.defaults.default_lift_height_mm.unwrap_or(6.0),
        lift_speed_mm_min: printer.defaults.default_lift_speed_mm_min.unwrap_or(60.0),
        retract_speed_mm_min: printer
            .defaults
            .default_retract_speed_mm_min
            .unwrap_or(150.0),
        light_off_delay_s: printer.defaults.default_light_off_delay_s.unwrap_or(0.5),
    };
    let bottom = LayerParams {
        exposure_s: printer.defaults.default_bottom_exposure_s.unwrap_or(30.0),
        ..normal
    };
    let bottom_layers = printer.defaults.default_bottom_layers.unwrap_or(5);
    let px_per_mm = [
        printer.resolution_x as f32 / printer.display_mm_x,
        printer.resolution_y as f32 / printer.display_mm_y,
    ];
    let mut layers = Vec::with_capacity(layer_count as usize);
    for index in 1..=layer_count {
        let z_top = (index as f32 * layer_height).min(hi[2]);
        let z_bottom = (index - 1) as f32 * layer_height;
        let image = rasterize(
            &slice_at_z(&mesh, (z_bottom + z_top) * 0.5),
            printer.resolution_x,
            printer.resolution_y,
            [0.0, 0.0],
            px_per_mm,
        );
        layers.push(Layer {
            image,
            z_mm: z_top,
            params: if index <= bottom_layers {
                bottom
            } else {
                normal
            },
        });
    }
    let modified_timestamp_minutes = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs()
        / 60;
    Ok(PrintJob {
        machine_name: printer.full_name(),
        resolution: (printer.resolution_x, printer.resolution_y),
        display_mm: (printer.display_mm_x, printer.display_mm_y),
        machine_z_mm: printer.build_height_mm,
        layer_height_mm: layer_height,
        bottom_layers,
        bottom,
        normal,
        anti_alias_level: 1,
        resin_density_g_ml: printer.defaults.default_resin_density_g_ml.unwrap_or(1.1),
        resin_cost_per_kg: printer.defaults.default_resin_cost_per_kg.unwrap_or(30.0),
        modified_timestamp_minutes: u32::try_from(modified_timestamp_minutes)
            .map_err(|_| "The current timestamp is out of range".to_owned())?,
        layers,
    })
}

pub fn export_ctb(job: &PrintJob, printer: &Printer, path: &Path) -> Result<usize, String> {
    let bytes = if printer.encryption_required == Some(true) {
        ctb_encrypted::write(
            job,
            &ctb_encrypted::EncryptionMaterial::uvtools_compatible(),
        )
    } else {
        ctb::write(job)
    }
    .map_err(|error| error.to_string())?;
    std::fs::write(path, &bytes).map_err(|error| error.to_string())?;
    Ok(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_a_centered_cube_with_printer_defaults() {
        let database = lumislice_core::PrinterDatabase::built_in().unwrap();
        let mut printer = database.lookup("Elegoo Mars 3 Pro").unwrap().clone();
        printer.resolution_x = 64;
        printer.resolution_y = 64;
        printer.display_mm_x = 12.8;
        printer.display_mm_y = 12.8;
        printer.build_height_mm = 20.0;
        let mesh = Mesh {
            tris: lumislice_slice::stl::load_stl(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cube.stl"),
            )
            .unwrap()
            .tris,
        };
        let job = slice_model(&mesh, &printer, 0.25).unwrap();
        assert_eq!(job.layers.len(), 40);
        assert_eq!(job.resolution, (64, 64));
        assert!(job.layers.iter().all(|layer| layer.image.nonzero() > 0));
        let output = std::env::temp_dir().join(format!("lumislice-gui-{}.ctb", std::process::id()));
        let written = export_ctb(&job, &printer, &output).unwrap();
        let bytes = std::fs::read(&output).unwrap();
        let profile = lumislice_fileformats::profile::read_machine_profile(&bytes).unwrap();
        std::fs::remove_file(output).unwrap();
        assert_eq!(written, bytes.len());
        assert_eq!(profile.resolution, (64, 64));
        assert_eq!(profile.display_mm, (12.8, 12.8));
    }
}
