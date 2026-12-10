use lumislice_core::{Error, Result};
use lumislice_mesh_ops::{check_manifold, from_manifold, to_manifold};
use lumislice_slice::{Mesh, Tri};
use manifold_rust::{linalg::Vec3, manifold::Manifold};
use std::collections::BTreeSet;
use std::str::FromStr;

const PROFILE_DATA: &str = include_str!("../../lumislice-core/data/supports/profiles.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportLevel {
    Light,
    Medium,
    Heavy,
}

impl SupportLevel {
    fn profile_name(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Medium => "Middle",
            Self::Heavy => "Heavy",
        }
    }
}

impl FromStr for SupportLevel {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "light" => Ok(Self::Light),
            "medium" | "middle" => Ok(Self::Medium),
            "heavy" => Ok(Self::Heavy),
            _ => Err(Error::Invalid(format!(
                "unsupported support level: {value}; expected light, medium, or heavy"
            ))),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SupportProfile {
    pub contact_tip_diameter_mm: f32,
    pub contact_tip_length_mm: f32,
    pub pillar_diameter_mm: f32,
    pub overhang_angle_degrees: f32,
    pub density_percent: f32,
    pub raft_area_ratio_percent: f32,
    pub raft_thickness_mm: f32,
    pub raft_height_mm: f32,
}

impl SupportProfile {
    pub fn load(level: SupportLevel) -> Result<Self> {
        let document = PROFILE_DATA.parse::<toml::Value>().map_err(|error| {
            Error::Invalid(format!("failed to parse support profiles: {error}"))
        })?;
        let entries = document
            .get("support_profile")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| Error::Invalid("support_profile array is missing".into()))?;
        let entry = entries
            .iter()
            .find(|entry| {
                entry.get("name").and_then(toml::Value::as_str) == Some(level.profile_name())
            })
            .ok_or_else(|| {
                Error::Invalid(format!("missing {} support profile", level.profile_name()))
            })?;
        let values = entry
            .get("values")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| Error::Invalid("support profile has no values".into()))?;
        let number = |index: usize| -> Result<f32> {
            values
                .get(index)
                .and_then(|value| {
                    value
                        .as_float()
                        .or_else(|| value.as_integer().map(|integer| integer as f64))
                })
                .map(|value| value as f32)
                .ok_or_else(|| Error::Invalid(format!("support profile value {index} is invalid")))
        };
        Ok(Self {
            contact_tip_diameter_mm: number(70)?,
            contact_tip_length_mm: number(66)?,
            pillar_diameter_mm: number(7)?,
            overhang_angle_degrees: number(28)?,
            density_percent: number(53)?,
            raft_area_ratio_percent: number(20)?,
            raft_thickness_mm: number(25)?,
            raft_height_mm: number(23)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactKind {
    Overhang,
    Island,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint {
    pub position: [f32; 3],
    pub kind: ContactKind,
}

pub fn detect_overhangs(mesh: &Mesh, overhang_angle_degrees: f32) -> Vec<ContactPoint> {
    if !overhang_angle_degrees.is_finite() || !(0.0..90.0).contains(&overhang_angle_degrees) {
        return Vec::new();
    }
    let threshold = -overhang_angle_degrees.to_radians().cos();
    let platform_z = mesh.bounds().0[2] + 0.05;
    mesh.tris
        .iter()
        .filter_map(|triangle| {
            let normal = triangle_normal(triangle)?;
            if normal[2] >= threshold || triangle_centroid(triangle)[2] <= platform_z {
                return None;
            }
            Some(ContactPoint {
                position: triangle_centroid(triangle),
                kind: ContactKind::Overhang,
            })
        })
        .collect()
}

pub fn detect_islands(mesh: &Mesh, layer_height_mm: f32) -> Vec<ContactPoint> {
    detect_islands_with_spacing(mesh, layer_height_mm, None)
}

fn detect_islands_with_spacing(
    mesh: &Mesh,
    layer_height_mm: f32,
    spacing_mm: Option<f32>,
) -> Vec<ContactPoint> {
    if !layer_height_mm.is_finite() || layer_height_mm <= 0.0 {
        return Vec::new();
    }
    let components = connected_components(mesh);
    let platform_z = components
        .iter()
        .map(|component| component.min_z)
        .fold(f32::INFINITY, f32::min);
    let mut points = Vec::new();
    for component in components
        .iter()
        .filter(|component| component.min_z > platform_z + layer_height_mm)
    {
        let samples = spacing_mm
            .map(|spacing| sample_bottom(&component.bottom, spacing))
            .unwrap_or_default();
        if samples.is_empty() {
            points.push(ContactPoint {
                position: component.contact,
                kind: ContactKind::Island,
            });
        } else {
            points.extend(samples.into_iter().map(|position| ContactPoint {
                position,
                kind: ContactKind::Island,
            }));
        }
    }
    points
}

/// Grid-samples the downward bottom faces of an island so that every part of the
/// bottom is within `spacing / sqrt(2)` of a contact point.
fn sample_bottom(bottom: &[Tri], spacing_mm: f32) -> Vec<[f32; 3]> {
    if bottom.is_empty() || !spacing_mm.is_finite() || spacing_mm <= 0.0 {
        return Vec::new();
    }
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for triangle in bottom {
        for vertex in triangle {
            for axis in 0..3 {
                lo[axis] = lo[axis].min(vertex[axis]);
                hi[axis] = hi[axis].max(vertex[axis]);
            }
        }
    }
    let z = lo[2];
    let cells = |extent: f32| ((extent / spacing_mm).ceil() as usize).max(1);
    let nx = cells(hi[0] - lo[0]);
    let ny = cells(hi[1] - lo[1]);
    if nx.saturating_mul(ny) > 4096 {
        return Vec::new();
    }
    let step_x = (hi[0] - lo[0]) / nx as f32;
    let step_y = (hi[1] - lo[1]) / ny as f32;
    let mut samples = Vec::new();
    for ix in 0..nx {
        for iy in 0..ny {
            let x = lo[0] + (ix as f32 + 0.5) * step_x;
            let y = lo[1] + (iy as f32 + 0.5) * step_y;
            if bottom
                .iter()
                .any(|triangle| point_in_triangle_xy([x, y], triangle))
            {
                samples.push([x, y, z]);
            }
        }
    }
    samples
}

fn point_in_triangle_xy(point: [f32; 2], triangle: &Tri) -> bool {
    let sign = |a: [f32; 3], b: [f32; 3]| {
        (point[0] - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (point[1] - b[1])
    };
    let d1 = sign(triangle[0], triangle[1]);
    let d2 = sign(triangle[1], triangle[2]);
    let d3 = sign(triangle[2], triangle[0]);
    let has_negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_negative && has_positive)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportPoint {
    pub position: [f32; 3],
    pub level: SupportLevel,
}

pub fn auto_support_points(
    mesh: &Mesh,
    level: SupportLevel,
    layer_height_mm: f32,
) -> Result<Vec<ContactPoint>> {
    let profile = SupportProfile::load(level)?;
    let mut contacts = detect_overhangs(mesh, profile.overhang_angle_degrees);
    contacts.extend(detect_islands(mesh, layer_height_mm));
    contacts.sort_by(|left, right| {
        left.position[2]
            .total_cmp(&right.position[2])
            .then_with(|| left.position[0].total_cmp(&right.position[0]))
            .then_with(|| left.position[1].total_cmp(&right.position[1]))
    });
    let spacing = profile.pillar_diameter_mm * (100.0 / profile.density_percent).max(1.2);
    // Islands are re-sampled densely enough that the contact tips cover their bottom face.
    let island_spacing = profile.contact_tip_diameter_mm.max(0.3);
    contacts.retain(|contact| contact.kind != ContactKind::Island);
    let islands = detect_islands_with_spacing(mesh, layer_height_mm, Some(island_spacing));
    let mut selected: Vec<ContactPoint> = Vec::new();
    for contact in islands {
        selected.push(contact);
    }
    for contact in contacts {
        if selected.iter().all(|existing| {
            let dx = existing.position[0] - contact.position[0];
            let dy = existing.position[1] - contact.position[1];
            let dz = existing.position[2] - contact.position[2];
            dx * dx + dy * dy + dz * dz >= spacing * spacing
        }) {
            selected.push(contact);
        }
    }
    Ok(selected)
}

pub fn add_support_points(mesh: &Mesh, points: &[SupportPoint]) -> Result<Mesh> {
    add_support_points_on_platform(mesh, points, mesh.bounds().0[2])
}

pub fn add_support_points_on_platform(
    mesh: &Mesh,
    points: &[SupportPoint],
    platform_z: f32,
) -> Result<Mesh> {
    if points.is_empty() {
        return Ok(mesh.clone());
    }
    let mut result = to_manifold(mesh)?;
    for point in points {
        if !point.position.iter().all(|value| value.is_finite()) {
            return Err(Error::Invalid("support position must be finite".into()));
        }
        let profile = SupportProfile::load(point.level)?;
        let support = support_column(&profile, platform_z, point.position);
        result = result.union(&support);
        check_manifold(&result, "support union")?;
    }
    from_manifold(&result, "support union")
}

pub fn add_supports(mesh: &Mesh, level: SupportLevel) -> Result<Mesh> {
    let points: Vec<_> = auto_support_points(mesh, level, 0.05)?
        .into_iter()
        .map(|contact| SupportPoint {
            position: contact.position,
            level,
        })
        .collect();
    add_support_points(mesh, &points)
}

#[derive(Debug)]
struct Component {
    min_z: f32,
    contact: [f32; 3],
    /// Downward-facing triangles lying on the bottom plane of this component.
    bottom: Vec<Tri>,
}

fn connected_components(mesh: &Mesh) -> Vec<Component> {
    let mut visited = BTreeSet::new();
    let mut components = Vec::new();
    for start in 0..mesh.tris.len() {
        if visited.contains(&start) {
            continue;
        }
        let mut stack = vec![start];
        let mut indices = BTreeSet::new();
        while let Some(index) = stack.pop() {
            if !visited.insert(index) {
                continue;
            }
            indices.insert(index);
            for (other, triangle) in mesh.tris.iter().enumerate() {
                if !visited.contains(&other) && shares_vertex(mesh.tris[index], *triangle) {
                    stack.push(other);
                }
            }
        }
        let mut min_z = f32::INFINITY;
        let mut contact = [0.0; 3];
        let mut vertex_min_z = f32::INFINITY;
        for &index in &indices {
            let triangle = mesh.tris[index];
            let z = triangle_centroid(&triangle)[2];
            if z < min_z {
                min_z = z;
                contact = triangle_centroid(&triangle);
            }
            for vertex in triangle {
                vertex_min_z = vertex_min_z.min(vertex[2]);
            }
        }
        let mut bottom = Vec::new();
        for &index in &indices {
            let triangle = mesh.tris[index];
            let downward = triangle_normal(&triangle).is_some_and(|normal| normal[2] < -0.5);
            let on_bottom = triangle
                .iter()
                .all(|vertex| vertex[2] <= vertex_min_z + 1.0e-3);
            if downward && on_bottom {
                bottom.push(triangle);
            }
        }
        components.push(Component {
            min_z,
            contact,
            bottom,
        });
    }
    components
}

fn shares_vertex(left: Tri, right: Tri) -> bool {
    left.iter().any(|left_vertex| {
        right.iter().any(|right_vertex| {
            left_vertex
                .iter()
                .zip(right_vertex.iter())
                .all(|(left, right)| left.to_bits() == right.to_bits())
        })
    })
}

fn triangle_normal(triangle: &Tri) -> Option<[f32; 3]> {
    let a = sub(triangle[1], triangle[0]);
    let b = sub(triangle[2], triangle[0]);
    let normal = cross(a, b);
    let length = dot(normal, normal).sqrt();
    if length <= f32::EPSILON || !length.is_finite() {
        return None;
    }
    Some([normal[0] / length, normal[1] / length, normal[2] / length])
}

fn triangle_centroid(triangle: &Tri) -> [f32; 3] {
    [
        (triangle[0][0] + triangle[1][0] + triangle[2][0]) / 3.0,
        (triangle[0][1] + triangle[1][1] + triangle[2][1]) / 3.0,
        (triangle[0][2] + triangle[1][2] + triangle[2][2]) / 3.0,
    ]
}

fn sub(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn support_column(profile: &SupportProfile, platform_z: f32, contact: [f32; 3]) -> Manifold {
    const CONTACT_EMBED_MM: f32 = 0.5;

    let pillar_radius = profile.pillar_diameter_mm * 0.5;
    let tip_radius = profile.contact_tip_diameter_mm * 0.5;
    let tip_start = contact[2] - profile.contact_tip_length_mm;
    let tip_end = contact[2] + CONTACT_EMBED_MM;
    let body_start = platform_z + profile.raft_height_mm;
    let mut support = Manifold::cylinder_centered(
        f64::from(tip_end - tip_start),
        f64::from(pillar_radius),
        f64::from(tip_radius),
        64,
        true,
    )
    .translate(Vec3::new(
        f64::from(contact[0]),
        f64::from(contact[1]),
        f64::from((tip_start + tip_end) * 0.5),
    ));
    if tip_start > body_start {
        let body = Manifold::cylinder_centered(
            f64::from(tip_start - body_start),
            f64::from(pillar_radius),
            f64::from(pillar_radius),
            64,
            true,
        )
        .translate(Vec3::new(
            f64::from(contact[0]),
            f64::from(contact[1]),
            f64::from(body_start + (tip_start - body_start) * 0.5),
        ));
        support = support.union(&body);
    }

    let raft_radius = pillar_radius * profile.raft_area_ratio_percent / 100.0;
    let inner_radius = raft_radius - profile.raft_thickness_mm;
    if raft_radius > 0.0 && inner_radius > 0.0 && profile.raft_height_mm > 0.0 {
        let outer = Manifold::cylinder_centered(
            f64::from(profile.raft_height_mm),
            f64::from(raft_radius),
            f64::from(raft_radius),
            64,
            true,
        )
        .translate(Vec3::new(
            f64::from(contact[0]),
            f64::from(contact[1]),
            f64::from(platform_z + profile.raft_height_mm * 0.5),
        ));
        let inner = Manifold::cylinder_centered(
            f64::from(profile.raft_height_mm),
            f64::from(inner_radius),
            f64::from(inner_radius),
            64,
            true,
        )
        .translate(Vec3::new(
            f64::from(contact[0]),
            f64::from(contact[1]),
            f64::from(platform_z + profile.raft_height_mm * 0.5),
        ));
        support = support.union(&outer.difference(&inner));
    }
    support
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(size: f32, z: f32) -> Mesh {
        let a = [0.0, 0.0, z];
        let b = [size, 0.0, z];
        let c = [size, size, z];
        let d = [0.0, size, z];
        let e = [0.0, 0.0, z + size];
        let f = [size, 0.0, z + size];
        let g = [size, size, z + size];
        let h = [0.0, size, z + size];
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
    fn medium_profile_comes_from_embedded_data() {
        let profile = SupportProfile::load(SupportLevel::Medium).unwrap();
        assert_eq!(profile.contact_tip_diameter_mm, 0.8);
        assert_eq!(profile.pillar_diameter_mm, 1.2);
        assert_eq!(profile.overhang_angle_degrees, 45.0);
        assert_eq!(profile.density_percent, 50.0);
        assert_eq!(profile.raft_area_ratio_percent, 110.0);
        assert_eq!(profile.raft_thickness_mm, 0.2);
        assert_eq!(profile.raft_height_mm, 0.5);
    }

    #[test]
    fn overhang_detection_finds_downward_faces() {
        let mesh = Mesh {
            tris: vec![[[0.0, 0.0, 2.5], [0.0, 2.0, 2.0], [2.0, 0.0, 2.0]]],
        };
        let contacts = detect_overhangs(&mesh, 45.0);
        assert_eq!(contacts.len(), 1);
        assert_eq!(contacts[0].kind, ContactKind::Overhang);
        assert!(detect_overhangs(&cube(2.0, 0.0), 45.0).is_empty());
    }

    #[test]
    fn island_detection_finds_new_disconnected_body() {
        let mut mesh = cube(4.0, 0.0);
        mesh.tris.extend(cube(1.0, 6.0).tris);
        let contacts = detect_islands(&mesh, 0.05);
        assert_eq!(contacts.len(), 1);
        assert_eq!(contacts[0].kind, ContactKind::Island);
        assert_eq!(contacts[0].position[2], 6.0);
        assert!(detect_islands(&cube(4.0, 0.0), 0.05).is_empty());
    }

    #[test]
    fn support_tip_embeds_into_the_contact_surface() {
        let profile = SupportProfile::load(SupportLevel::Medium).unwrap();
        let support = support_column(&profile, 0.0, [2.0, 3.0, 6.0]);
        let mesh = from_manifold(&support, "test support").unwrap();
        let (lo, hi) = mesh.bounds();
        assert!(lo[2] >= 0.0);
        assert!((hi[2] - 6.5).abs() < 0.0001);
    }

    #[test]
    fn supports_add_manifold_volume() {
        let mut mesh = cube(4.0, 0.0);
        mesh.tris.extend(cube(1.0, 6.0).tris);
        let original_volume = to_manifold(&mesh).unwrap().volume();
        let supported = add_supports(&mesh, SupportLevel::Medium).unwrap();
        let manifold = to_manifold(&supported).unwrap();
        assert!(manifold.volume() > original_volume);
        check_manifold(&manifold, "test supports").unwrap();
    }
}
