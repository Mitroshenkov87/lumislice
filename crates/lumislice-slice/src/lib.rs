//! Mesh -> per-layer contours -> rasterized layer images.
//! Geometry uses standard plane-triangle intersection and even-odd scanline fill.

use lumislice_core::LayerImage;

pub type Vec3 = [f32; 3];
pub type Tri = [Vec3; 3];

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub tris: Vec<Tri>,
}

impl Mesh {
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for t in &self.tris {
            for v in t {
                for a in 0..3 {
                    lo[a] = lo[a].min(v[a]);
                    hi[a] = hi[a].max(v[a]);
                }
            }
        }
        (lo, hi)
    }
}

/// A 2D line segment produced by slicing a triangle with a Z plane.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub a: [f32; 2],
    pub b: [f32; 2],
}

/// Intersect every triangle with plane z = `z`, returning cut segments.
pub fn slice_at_z(mesh: &Mesh, z: f32) -> Vec<Seg> {
    let mut segs = Vec::new();
    for t in &mesh.tris {
        let mut pts: Vec<[f32; 2]> = Vec::with_capacity(2);
        for e in 0..3 {
            let p = t[e];
            let q = t[(e + 1) % 3];
            let (zp, zq) = (p[2], q[2]);
            // Edge crosses the plane (half-open to avoid double counting vertices).
            if (zp <= z && zq > z) || (zq <= z && zp > z) {
                let d = zq - zp;
                if d.abs() < f32::EPSILON {
                    continue;
                }
                let tt = (z - zp) / d;
                pts.push([p[0] + (q[0] - p[0]) * tt, p[1] + (q[1] - p[1]) * tt]);
            }
        }
        if pts.len() == 2 {
            segs.push(Seg { a: pts[0], b: pts[1] });
        }
    }
    segs
}

/// Rasterize a set of plane segments into a layer image via even-odd scanline
/// fill. `origin_mm` is the (x,y) world coordinate of pixel (0,0); `px_per_mm`
/// is the display scale.
pub fn rasterize(
    segs: &[Seg],
    width: u32,
    height: u32,
    origin_mm: [f32; 2],
    px_per_mm: [f32; 2],
) -> LayerImage {
    let mut img = LayerImage::new(width, height);
    if segs.is_empty() {
        return img;
    }
    for py in 0..height {
        // sample at pixel centre
        let wy = origin_mm[1] + (py as f32 + 0.5) / px_per_mm[1];
        let mut xs: Vec<f32> = Vec::new();
        for s in segs {
            let (y0, y1) = (s.a[1], s.b[1]);
            if (y0 <= wy && y1 > wy) || (y1 <= wy && y0 > wy) {
                let tt = (wy - y0) / (y1 - y0);
                xs.push(s.a[0] + (s.b[0] - s.a[0]) * tt);
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut i = 0;
        while i + 1 < xs.len() {
            let xa = (xs[i] - origin_mm[0]) * px_per_mm[0];
            let xb = (xs[i + 1] - origin_mm[0]) * px_per_mm[0];
            let start = xa.max(0.0).ceil() as i64;
            let end = (xb.min(width as f32)).floor() as i64;
            for x in start..end {
                if x >= 0 && (x as u32) < width {
                    img.pixels[(py * width + x as u32) as usize] = 0xFF;
                }
            }
            i += 2;
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Axis-aligned cube [0,10]^3 as 12 triangles.
    fn cube() -> Mesh {
        let v = [
            [0., 0., 0.], [10., 0., 0.], [10., 10., 0.], [0., 10., 0.],
            [0., 0., 10.], [10., 0., 10.], [10., 10., 10.], [0., 10., 10.],
        ];
        let quad = |a: usize, b: usize, c: usize, d: usize| {
            vec![[v[a], v[b], v[c]], [v[a], v[c], v[d]]]
        };
        let mut tris = Vec::new();
        tris.extend(quad(0, 1, 2, 3)); // bottom
        tris.extend(quad(4, 5, 6, 7)); // top
        tris.extend(quad(0, 1, 5, 4));
        tris.extend(quad(1, 2, 6, 5));
        tris.extend(quad(2, 3, 7, 6));
        tris.extend(quad(3, 0, 4, 7));
        Mesh { tris }
    }

    #[test]
    fn cube_slices_to_filled_square() {
        let m = cube();
        let segs = slice_at_z(&m, 5.0);
        assert!(segs.len() >= 4, "expected a closed contour, got {segs:?}");
        // 1 px per mm, origin at world (0,0): 10x10 world -> fill most of 12x12 img
        let img = rasterize(&segs, 12, 12, [0.0, 0.0], [1.0, 1.0]);
        let filled = img.nonzero();
        // interior 0..10 in both axes -> ~100 px, allow raster edge slack
        assert!(filled >= 80 && filled <= 120, "filled={filled}");
    }

    #[test]
    fn above_top_is_empty() {
        let m = cube();
        assert!(slice_at_z(&m, 20.0).is_empty());
    }
}
