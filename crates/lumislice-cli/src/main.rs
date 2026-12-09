use lumislice_core::{Layer, LayerParams, PrintJob};
use lumislice_fileformats::{cbddlp, ctb, ctb_encrypted};
use lumislice_slice::{rasterize, slice_at_z, stl};
use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "Usage: lumislice <input.stl> <output> [options]

Options:
  --layer-height <mm>     Layer height (default: 0.05)
  --exposure <seconds>    Normal layer exposure (default: 2.5)
  --bottom-exposure <s>   Bottom layer exposure (default: 30)
  --bottom-layers <n>     Number of bottom layers (default: 5)
  --anti-alias-level <n>  CTB anti-alias level, 1-16 (default: 1)
  --resin-density <g/ml>  Resin density (default: 1.1)
  --resin-cost-per-kg <n> Resin price per kilogram (default: 30)
  --resolution-x <px>     Display width (default: 2560)
  --resolution-y <px>     Display height (default: 1440)
  --display-mm-x <mm>     Physical display width (default: 120.96)
  --display-mm-y <mm>     Physical display height (default: 68.04)
  --machine-z <mm>        Maximum build height (default: 160)
  --format <ctb|ctb-encrypted|cbddlp>
                          Output format (default: ctb)
  --encryption-material <path>
                          Optional 52-byte key/IV/layer-seed override for
                          ctb-encrypted; UVtools-compatible derivation is default
  -h, --help              Show this help";

#[derive(Clone, Copy, Debug, PartialEq)]
enum OutputFormat {
    Ctb,
    CtbEncrypted,
    Cbddlp,
}

#[derive(Debug)]
struct Config {
    input: PathBuf,
    output: PathBuf,
    layer_height: f32,
    exposure: f32,
    bottom_exposure: f32,
    bottom_layers: u32,
    anti_alias_level: u32,
    resin_density_g_ml: f32,
    resin_cost_per_kg: f32,
    resolution_x: u32,
    resolution_y: u32,
    display_mm_x: f32,
    display_mm_y: f32,
    machine_z: f32,
    format: OutputFormat,
    encryption_material: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            input: PathBuf::new(),
            output: PathBuf::new(),
            layer_height: 0.05,
            exposure: 2.5,
            bottom_exposure: 30.0,
            bottom_layers: 5,
            anti_alias_level: 1,
            resin_density_g_ml: 1.1,
            resin_cost_per_kg: 30.0,
            resolution_x: 2560,
            resolution_y: 1440,
            display_mm_x: 120.96,
            display_mm_y: 68.04,
            machine_z: 160.0,
            format: OutputFormat::Ctb,
            encryption_material: None,
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let config = match parse_args(env::args().skip(1)).map_err(invalid_input)? {
        Some(config) => config,
        None => {
            println!("{USAGE}");
            return Ok(());
        }
    };

    let mut mesh = stl::load_stl(&config.input)?;
    if mesh.tris.is_empty() {
        return Err(invalid_input("the input mesh has no triangles").into());
    }
    let (lo, hi) = mesh.bounds();
    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    if size[0] > config.display_mm_x || size[1] > config.display_mm_y {
        return Err(invalid_input(format!(
            "model footprint {:.3} x {:.3} mm exceeds build plate {:.3} x {:.3} mm",
            size[0], size[1], config.display_mm_x, config.display_mm_y
        ))
        .into());
    }
    if size[2] > config.machine_z {
        return Err(invalid_input(format!(
            "model height {:.3} mm exceeds machine Z {:.3} mm",
            size[2], config.machine_z
        ))
        .into());
    }

    let offset = [
        config.display_mm_x * 0.5 - (lo[0] + hi[0]) * 0.5,
        config.display_mm_y * 0.5 - (lo[1] + hi[1]) * 0.5,
        -lo[2],
    ];
    for tri in &mut mesh.tris {
        for vertex in tri {
            for axis in 0..3 {
                vertex[axis] += offset[axis];
            }
        }
    }

    let layer_count = (size[2] / config.layer_height).ceil();
    if !layer_count.is_finite() || layer_count <= 0.0 || layer_count > u32::MAX as f32 {
        return Err(invalid_input("model height produces an invalid layer count").into());
    }
    let layer_count = layer_count as u32;

    let normal = LayerParams {
        exposure_s: config.exposure,
        lift_height_mm: 6.0,
        lift_speed_mm_min: 60.0,
        retract_speed_mm_min: 150.0,
        light_off_delay_s: 0.5,
    };
    let bottom = LayerParams {
        exposure_s: config.bottom_exposure,
        ..normal
    };
    let px_per_mm = [
        config.resolution_x as f32 / config.display_mm_x,
        config.resolution_y as f32 / config.display_mm_y,
    ];

    let mut layers = Vec::with_capacity(layer_count as usize);
    for index in 1..=layer_count {
        let z_top = (index as f32 * config.layer_height).min(size[2]);
        let z_bottom = (index - 1) as f32 * config.layer_height;
        let slice_z = (z_bottom + z_top) * 0.5;
        let segments = slice_at_z(&mesh, slice_z);
        let image = rasterize(
            &segments,
            config.resolution_x,
            config.resolution_y,
            [0.0, 0.0],
            px_per_mm,
        );
        layers.push(Layer {
            image,
            z_mm: z_top,
            params: if index <= config.bottom_layers {
                bottom
            } else {
                normal
            },
        });
    }

    let job = PrintJob {
        machine_name: "Lumislice CLI".into(),
        resolution: (config.resolution_x, config.resolution_y),
        display_mm: (config.display_mm_x, config.display_mm_y),
        machine_z_mm: config.machine_z,
        layer_height_mm: config.layer_height,
        bottom_layers: config.bottom_layers,
        bottom,
        normal,
        anti_alias_level: config.anti_alias_level,
        resin_density_g_ml: config.resin_density_g_ml,
        resin_cost_per_kg: config.resin_cost_per_kg,
        modified_timestamp_minutes: unix_timestamp_minutes()?,
        layers,
    };
    let bytes = match config.format {
        OutputFormat::Ctb => ctb::write(&job)?,
        OutputFormat::CtbEncrypted => {
            let material = match &config.encryption_material {
                Some(path) => {
                    let bytes = fs::read(path)?;
                    ctb_encrypted::EncryptionMaterial::from_bytes(&bytes)?
                }
                None => ctb_encrypted::EncryptionMaterial::uvtools_compatible(),
            };
            ctb_encrypted::write(&job, &material)?
        }
        OutputFormat::Cbddlp => cbddlp::write(&job)?,
    };
    fs::write(&config.output, &bytes)?;

    println!("Layers: {layer_count}");
    println!("Output size: {} bytes", bytes.len());
    println!("Output: {}", config.output.display());
    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Config>, String> {
    let mut config = Config::default();
    let mut positional = Vec::new();
    let mut args = args.into_iter();
    let mut options = true;

    while let Some(argument) = args.next() {
        if options && matches!(argument.as_str(), "-h" | "--help") {
            return Ok(None);
        }
        if options && argument == "--" {
            options = false;
            continue;
        }
        if options && argument.starts_with("--") {
            let (name, inline_value) = argument
                .split_once('=')
                .map_or((argument.as_str(), None), |(name, value)| {
                    (name, Some(value))
                });
            let value = match inline_value {
                Some(value) => value.to_owned(),
                None => args
                    .next()
                    .ok_or_else(|| format!("missing value for {name}"))?,
            };
            match name {
                "--layer-height" => config.layer_height = positive_f32(name, &value)?,
                "--exposure" => config.exposure = positive_f32(name, &value)?,
                "--bottom-exposure" => config.bottom_exposure = positive_f32(name, &value)?,
                "--bottom-layers" => config.bottom_layers = parse_value(name, &value)?,
                "--anti-alias-level" => {
                    config.anti_alias_level = positive_u32(name, &value)?;
                    if config.anti_alias_level > 16 {
                        return Err(format!("{name} must be between 1 and 16"));
                    }
                }
                "--resin-density" => config.resin_density_g_ml = positive_f32(name, &value)?,
                "--resin-cost-per-kg" => config.resin_cost_per_kg = positive_f32(name, &value)?,
                "--resolution-x" => config.resolution_x = positive_u32(name, &value)?,
                "--resolution-y" => config.resolution_y = positive_u32(name, &value)?,
                "--display-mm-x" => config.display_mm_x = positive_f32(name, &value)?,
                "--display-mm-y" => config.display_mm_y = positive_f32(name, &value)?,
                "--machine-z" => config.machine_z = positive_f32(name, &value)?,
                "--format" => {
                    config.format = match value.as_str() {
                        "ctb" => OutputFormat::Ctb,
                        "ctb-encrypted" => OutputFormat::CtbEncrypted,
                        "cbddlp" => OutputFormat::Cbddlp,
                        _ => return Err(format!("unsupported format: {value}")),
                    }
                }
                "--encryption-material" => {
                    config.encryption_material = Some(PathBuf::from(value));
                }
                _ => return Err(format!("unknown option: {name}\n\n{USAGE}")),
            }
        } else {
            positional.push(argument);
        }
    }

    if positional.len() != 2 {
        return Err(format!("expected an input STL and output path\n\n{USAGE}"));
    }
    config.input = PathBuf::from(&positional[0]);
    config.output = PathBuf::from(&positional[1]);
    Ok(Some(config))
}

fn parse_value<T>(name: &str, value: &str) -> Result<T, String>
where
    T: std::str::FromStr,
{
    value
        .parse()
        .map_err(|_| format!("invalid value for {name}: {value}"))
}

fn positive_f32(name: &str, value: &str) -> Result<f32, String> {
    let value: f32 = parse_value(name, value)?;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(format!("{name} must be a finite number greater than zero"))
    }
}

fn positive_u32(name: &str, value: &str) -> Result<u32, String> {
    let value: u32 = parse_value(name, value)?;
    if value > 0 {
        Ok(value)
    } else {
        Err(format!("{name} must be greater than zero"))
    }
}

fn unix_timestamp_minutes() -> io::Result<u32> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
        .as_secs();
    u32::try_from(seconds / 60)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "timestamp exceeds u32 minutes"))
}

fn invalid_input(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_defaults_and_all_options() {
        let defaults = parse_args(["in.stl".into(), "out.ctb".into()])
            .unwrap()
            .unwrap();
        assert_eq!(defaults.layer_height, 0.05);
        assert_eq!(defaults.format, OutputFormat::Ctb);

        let configured = parse_args([
            "in.stl".into(),
            "out.cbddlp".into(),
            "--layer-height=0.1".into(),
            "--exposure".into(),
            "3".into(),
            "--bottom-exposure".into(),
            "25".into(),
            "--bottom-layers".into(),
            "4".into(),
            "--anti-alias-level".into(),
            "4".into(),
            "--resin-density".into(),
            "1.2".into(),
            "--resin-cost-per-kg".into(),
            "35".into(),
            "--resolution-x".into(),
            "64".into(),
            "--resolution-y".into(),
            "32".into(),
            "--display-mm-x".into(),
            "16".into(),
            "--display-mm-y".into(),
            "8".into(),
            "--machine-z".into(),
            "20".into(),
            "--format".into(),
            "cbddlp".into(),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(configured.layer_height, 0.1);
        assert_eq!(configured.exposure, 3.0);
        assert_eq!(configured.bottom_exposure, 25.0);
        assert_eq!(configured.bottom_layers, 4);
        assert_eq!(configured.anti_alias_level, 4);
        assert_eq!(configured.resin_density_g_ml, 1.2);
        assert_eq!(configured.resin_cost_per_kg, 35.0);
        assert_eq!(configured.resolution_x, 64);
        assert_eq!(configured.resolution_y, 32);
        assert_eq!(configured.display_mm_x, 16.0);
        assert_eq!(configured.display_mm_y, 8.0);
        assert_eq!(configured.machine_z, 20.0);
        assert_eq!(configured.format, OutputFormat::Cbddlp);
    }

    #[test]
    fn encrypted_ctb_uses_self_contained_default() {
        let configured = parse_args([
            "in.stl".into(),
            "out.ctb".into(),
            "--format".into(),
            "ctb-encrypted".into(),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(configured.format, OutputFormat::CtbEncrypted);
        assert_eq!(configured.encryption_material, None);
    }

    #[test]
    fn rejects_invalid_arguments() {
        assert!(parse_args(Vec::<String>::new()).is_err());
        assert!(parse_args(["in.stl".into(), "out.ctb".into(), "--bad".into()]).is_err());
        assert!(parse_args([
            "in.stl".into(),
            "out.ctb".into(),
            "--layer-height".into(),
            "0".into()
        ])
        .is_err());
        assert!(parse_args([
            "in.stl".into(),
            "out.ctb".into(),
            "--anti-alias-level".into(),
            "17".into()
        ])
        .is_err());
    }
}
