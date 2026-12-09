use lumislice_core::{Error, Result};
use lumislice_slice::{Mesh, Tri};
use manifold_rust::{linalg::Vec3, manifold::Manifold, types::Error as ManifoldError};

pub const DEFAULT_WALL_THICKNESS_MM: f32 = 2.0;
pub const DEFAULT_DRAIN_HOLE_DIAMETER_MM: f32 = 5.0;
pub const DEFAULT_INFILL_DENSITY_PERCENT: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrainHole {
    pub center_xy: [f32; 2],
    pub z_min: f32,
    pub z_max: f32,
}

impl DrainHole {
    pub fn new(center_xy: [f32; 2], z_min: f32, z_max: f32) -> Self {
        Self {
            center_xy,
            z_min,
            z_max,
        }
    }
}

pub fn hollow(mesh: &Mesh, wall_thickness_mm: f32) -> Result<Mesh> {
    if !wall_thickness_mm.is_finite() || wall_thickness_mm <= 0.0 {
        return Err(Error::Invalid(
            "wall thickness must be a finite number greater than zero".into(),
        ));
    }
    let original = to_manifold(mesh)?;
    let inner = original.minkowski_difference(&Manifold::sphere(f64::from(wall_thickness_mm), 32));
    check_manifold(&inner, "inner offset")?;
    let shell = original.difference(&inner);
    from_manifold(&shell, "hollowing")
}

pub fn drain_holes(mesh: &Mesh, diameter_mm: f32, holes: &[DrainHole]) -> Result<Mesh> {
    if !diameter_mm.is_finite() || diameter_mm <= 0.0 {
        return Err(Error::Invalid(
            "drain-hole diameter must be a finite number greater than zero".into(),
        ));
    }
    if holes.is_empty() {
        return Err(Error::Invalid("at least one drain hole is required".into()));
    }

    let mut result = to_manifold(mesh)?;
    let original_volume = result.volume();
    for hole in holes {
        if !hole.center_xy.iter().all(|value| value.is_finite())
            || !hole.z_min.is_finite()
            || !hole.z_max.is_finite()
            || hole.z_max <= hole.z_min
        {
            return Err(Error::Invalid(
                "drain-hole Z bounds must be finite and increasing".into(),
            ));
        }
        let height = hole.z_max - hole.z_min;
        let center_z = (hole.z_min + hole.z_max) * 0.5;
        let cylinder = Manifold::cylinder_centered(
            f64::from(height),
            f64::from(diameter_mm) * 0.5,
            f64::from(diameter_mm) * 0.5,
            64,
            true,
        )
        .translate(Vec3::new(
            f64::from(hole.center_xy[0]),
            f64::from(hole.center_xy[1]),
            f64::from(center_z),
        ));
        result = result.difference(&cylinder);
        check_manifold(&result, "drain-hole subtraction")?;
    }
    if (original_volume - result.volume()).abs() < 1e-9 {
        return Err(Error::Invalid(
            "drain-hole cylinders do not intersect the mesh".into(),
        ));
    }
    from_manifold(&result, "drain holes")
}

pub fn to_manifold(mesh: &Mesh) -> Result<Manifold> {
    if mesh.tris.is_empty() {
        return Err(Error::Invalid("the input mesh has no triangles".into()));
    }
    let mut vert_properties = Vec::with_capacity(mesh.tris.len() * 9);
    let mut tri_verts = Vec::with_capacity(mesh.tris.len() * 3);
    let mut welded = std::collections::BTreeMap::new();
    for triangle in &mesh.tris {
        for vertex in triangle {
            if !vertex.iter().all(|value| value.is_finite()) {
                return Err(Error::Invalid(
                    "the input mesh contains a non-finite vertex".into(),
                ));
            }
            let key = [
                vertex[0].to_bits(),
                vertex[1].to_bits(),
                vertex[2].to_bits(),
            ];
            let index = *welded.entry(key).or_insert_with(|| {
                let index = vert_properties.len() as u32 / 3;
                vert_properties.extend_from_slice(vertex);
                index
            });
            tri_verts.push(index);
        }
    }
    let mesh_gl = manifold_rust::types::MeshGLP {
        num_prop: 3,
        vert_properties,
        tri_verts,
        ..Default::default()
    };
    let manifold = Manifold::from_mesh_glp(&mesh_gl);
    check_manifold(&manifold, "mesh import")?;
    Ok(manifold)
}

pub fn from_manifold(manifold: &Manifold, operation: &str) -> Result<Mesh> {
    check_manifold(manifold, operation)?;
    if manifold.is_empty() {
        return Err(Error::Invalid(format!(
            "{operation} produced an empty mesh"
        )));
    }
    let mesh_gl = manifold.get_mesh_glp::<f32, u32>(-1);
    let tris = mesh_gl
        .tri_verts
        .chunks_exact(3)
        .map(|indices| {
            let mut triangle: Tri = [[0.0; 3]; 3];
            for (corner, index) in indices.iter().enumerate() {
                let position = mesh_gl.get_vert_pos(*index as usize);
                triangle[corner] = position;
            }
            triangle
        })
        .collect();
    Ok(Mesh { tris })
}

pub fn check_manifold(manifold: &Manifold, operation: &str) -> Result<()> {
    if manifold.status() != ManifoldError::NoError {
        return Err(Error::Invalid(format!(
            "{operation} failed with manifold status {:?}",
            manifold.status()
        )));
    }
    if !manifold.as_impl().is_manifold() || !manifold.matches_tri_normals() {
        return Err(Error::Invalid(format!(
            "{operation} did not produce an oriented manifold mesh"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(size: f32) -> Mesh {
        let a = [0.0, 0.0, 0.0];
        let b = [size, 0.0, 0.0];
        let c = [size, size, 0.0];
        let d = [0.0, size, 0.0];
        let e = [0.0, 0.0, size];
        let f = [size, 0.0, size];
        let g = [size, size, size];
        let h = [0.0, size, size];
        Mesh {
            tris: vec![
                [a, c, b],
                [a, d, c],
                [e, f, g],
                [e, g, h],
                [a, b, f],
                [a, f, e],
                [b, c, g],
                [b, g, f],
                [c, d, h],
                [c, h, g],
                [d, a, e],
                [d, e, h],
            ],
        }
    }

    #[test]
    fn hollow_reduces_volume_and_preserves_manifold_shell() {
        let original = cube(10.0);
        let shell = hollow(&original, 2.0).unwrap();
        let original_volume = to_manifold(&original).unwrap().volume();
        let shell_volume = to_manifold(&shell).unwrap().volume();
        assert!(shell_volume > 0.0);
        assert!(shell_volume < original_volume);
        check_manifold(&to_manifold(&shell).unwrap(), "test shell").unwrap();
    }

    #[test]
    fn drain_hole_passes_through_shell_wall() {
        let shell = hollow(&cube(10.0), 2.0).unwrap();
        let before = to_manifold(&shell).unwrap();
        let holed = drain_holes(&shell, 5.0, &[DrainHole::new([5.0, 5.0], -1.0, 11.0)]).unwrap();
        let after = to_manifold(&holed).unwrap();
        assert!(after.volume() < before.volume());
        assert!(after.genus() > before.genus());
        check_manifold(&after, "test drain hole").unwrap();
    }

    #[test]
    fn invalid_parameters_are_rejected() {
        assert!(hollow(&cube(10.0), 0.0).is_err());
        assert!(drain_holes(&cube(10.0), 0.0, &[]).is_err());
        assert!(drain_holes(&cube(10.0), 5.0, &[]).is_err());
    }
}
