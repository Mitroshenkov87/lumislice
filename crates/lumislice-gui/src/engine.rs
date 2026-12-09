use crate::scene::SceneModel;
use lumislice_core::{Layer, LayerParams, PrintJob, Printer};
use lumislice_fileformats::{anycubic, cbddlp, ctb, ctb_encrypted};
use lumislice_slice::{rasterize, slice_at_z, Mesh};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const BOUNDS_EPSILON_MM: f32 = 0.0001;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Ctb,
    CtbEncrypted,
    Cbddlp,
    Anycubic(&'static str),
    Unsupported(String),
}

impl OutputFormat {
    pub fn native(printer: &Printer) -> Self {
        match printer.file_format.as_str() {
            "ctb" => {
                if printer.encryption_required == Some(true) || printer.format_version >= Some(5) {
                    Self::CtbEncrypted
                } else {
                    Self::Ctb
                }
            }
            "cbddlp" => Self::Cbddlp,
            "pm4u" => Self::Anycubic("pm4u"),
            "pm7" => Self::Anycubic("pm7"),
            "pm7m" => Self::Anycubic("pm7m"),
            "pwsz" => Self::Anycubic("pwsz"),
            "pp1" => Self::Anycubic("pp1"),
            "pp1m" => Self::Anycubic("pp1m"),
            format => Self::Unsupported(format.to_owned()),
        }
    }

    pub fn extension(&self) -> &str {
        match self {
            Self::Ctb | Self::CtbEncrypted => "ctb",
            Self::Cbddlp => "cbddlp",
            Self::Anycubic(extension) => extension,
            Self::Unsupported(extension) => extension,
        }
    }

    pub fn is_supported(&self) -> bool {
        !matches!(self, Self::Unsupported(_))
    }
}

pub fn slice_models(
    models: &[SceneModel],
    printer: &Printer,
    layer_height: f32,
) -> Result<PrintJob, String> {
    if !layer_height.is_finite() || layer_height <= 0.0 {
        return Err("Layer height must be greater than zero".into());
    }
    if models.is_empty() {
        return Err("There are no models to slice".into());
    }
    let mut triangles = Vec::new();
    for model in models {
        triangles.extend(model.world_mesh().tris);
    }
    let mesh = Mesh { tris: triangles };
    let (lo, hi) = mesh.bounds();
    if lo[0] < -BOUNDS_EPSILON_MM
        || lo[1] < -BOUNDS_EPSILON_MM
        || lo[2] < -BOUNDS_EPSILON_MM
        || hi[0] > printer.display_mm_x + BOUNDS_EPSILON_MM
        || hi[1] > printer.display_mm_y + BOUNDS_EPSILON_MM
        || hi[2] > printer.build_height_mm + BOUNDS_EPSILON_MM
    {
        return Err("A model exceeds the selected printer's build volume".into());
    }
    let layer_count = (hi[2] / layer_height).ceil();
    if !layer_count.is_finite() || layer_count <= 0.0 || layer_count > u32::MAX as f32 {
        return Err("The scene height produces an invalid layer count".into());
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

pub fn export_native(job: &PrintJob, printer: &Printer, path: &Path) -> Result<usize, String> {
    let format = OutputFormat::native(printer);
    let bytes = match format {
        OutputFormat::Ctb => ctb::write(job),
        OutputFormat::CtbEncrypted => ctb_encrypted::write(
            job,
            &ctb_encrypted::EncryptionMaterial::uvtools_compatible(),
        ),
        OutputFormat::Cbddlp => cbddlp::write(job),
        OutputFormat::Anycubic(extension) => anycubic::write(job, extension),
        OutputFormat::Unsupported(extension) => {
            return Err(format!("The native .{extension} writer is not implemented"))
        }
    }
    .map_err(|error| error.to_string())?;
    std::fs::write(path, &bytes).map_err(|error| error.to_string())?;
    Ok(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use std::sync::Arc;

    fn small_printer() -> Printer {
        let database = lumislice_core::PrinterDatabase::built_in().unwrap();
        let mut printer = database.lookup("Elegoo Mars 3 Pro").unwrap().clone();
        printer.resolution_x = 64;
        printer.resolution_y = 64;
        printer.display_mm_x = 30.0;
        printer.display_mm_y = 30.0;
        printer.build_height_mm = 20.0;
        printer
    }

    fn cube() -> Arc<Mesh> {
        Arc::new(
            lumislice_slice::stl::load_stl(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cube.stl"),
            )
            .unwrap(),
        )
    }

    #[test]
    fn slices_scene_models_at_their_world_positions_and_exports_native_ctb() {
        let printer = small_printer();
        let mut scene = Scene::default();
        scene.add_model(
            "Cube 1".into(),
            None,
            cube(),
            [printer.display_mm_x, printer.display_mm_y],
        );
        scene.add_model(
            "Cube 2".into(),
            None,
            cube(),
            [printer.display_mm_x, printer.display_mm_y],
        );
        scene
            .auto_arrange([printer.display_mm_x, printer.display_mm_y])
            .unwrap();
        let job = slice_models(scene.models(), &printer, 0.25).unwrap();
        assert_eq!(job.layers.len(), 40);
        assert_eq!(job.resolution, (64, 64));
        assert!(job.layers.iter().all(|layer| layer.image.nonzero() > 0));
        assert!(job.layers[20].image.nonzero() > 100);
        let output = std::env::temp_dir().join(format!("lumislice-gui-{}.ctb", std::process::id()));
        let written = export_native(&job, &printer, &output).unwrap();
        let bytes = std::fs::read(&output).unwrap();
        let profile = lumislice_fileformats::profile::read_machine_profile(&bytes).unwrap();
        std::fs::remove_file(output).unwrap();
        assert_eq!(written, bytes.len());
        assert_eq!(profile.resolution, (64, 64));
        assert_eq!(profile.display_mm, (30.0, 30.0));
    }

    #[test]
    fn slicing_rejects_geometry_outside_the_plate() {
        let printer = small_printer();
        let mut scene = Scene::default();
        let id = scene.add_model(
            "Cube".into(),
            None,
            cube(),
            [printer.display_mm_x, printer.display_mm_y],
        );
        let mut transform = scene.selected_model().unwrap().transform;
        transform.position[0] = -20.0;
        scene.set_transform(id, transform).unwrap();
        assert!(slice_models(scene.models(), &printer, 0.25).is_err());
    }

    #[test]
    fn native_output_format_tracks_the_printer_profile() {
        let mut printer = small_printer();
        printer.file_format = "pm4u".into();
        assert_eq!(
            OutputFormat::native(&printer),
            OutputFormat::Anycubic("pm4u")
        );
        printer.file_format = "cbddlp".into();
        assert_eq!(OutputFormat::native(&printer), OutputFormat::Cbddlp);
        printer.file_format = "goo".into();
        assert_eq!(
            OutputFormat::native(&printer),
            OutputFormat::Unsupported("goo".into())
        );
        printer.file_format = "ctb".into();
        printer.format_version = Some(5);
        assert_eq!(OutputFormat::native(&printer), OutputFormat::CtbEncrypted);
    }
}
