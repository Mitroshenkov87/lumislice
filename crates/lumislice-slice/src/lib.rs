//! Mesh -> per-layer contours -> rasterized layer images.
//! Geometry uses standard plane-triangle intersection and even-odd scanline fill.

use lumislice_core::LayerImage;

pub mod stl;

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
    if !z.is_finite() {
        return Vec::new();
    }
    let mut segs = Vec::new();
    for t in &mesh.tris {
        let mut pts: Vec<[f32; 2]> = Vec::with_capacity(2);
        for e in 0..3 {
            let p = t[e];
            let q = t[(e + 1) % 3];
            if !p.iter().all(|c| c.is_finite()) || !q.iter().all(|c| c.is_finite()) {
                continue;
            }
            let (zp, zq) = (p[2], q[2]);
            // Edge crosses the plane (half-open to avoid double counting vertices).
            if (zp <= z && zq > z) || (zq <= z && zp > z) {
                let d = zq - zp;
                if !d.is_finite() || d.abs() < f32::EPSILON {
                    continue;
                }
                let tt = ((z - zp) / d).clamp(0.0, 1.0);
                let x = p[0] + (q[0] - p[0]) * tt;
                let y = p[1] + (q[1] - p[1]) * tt;
                if x.is_finite() && y.is_finite() {
                    pts.push([x, y]);
                }
            }
        }
        if pts.len() == 2 {
            segs.push(Seg {
                a: pts[0],
                b: pts[1],
            });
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
    if segs.is_empty()
        || width == 0
        || height == 0
        || !origin_mm[0].is_finite()
        || !origin_mm[1].is_finite()
        || !px_per_mm[0].is_finite()
        || !px_per_mm[1].is_finite()
        || px_per_mm[0] <= 0.0
        || px_per_mm[1] <= 0.0
    {
        return img;
    }
    for py in 0..height {
        // sample at pixel centre
        let wy = origin_mm[1] + (py as f32 + 0.5) / px_per_mm[1];
        if !wy.is_finite() {
            continue;
        }
        let mut xs: Vec<f32> = Vec::new();
        for s in segs {
            if !s.a[0].is_finite()
                || !s.a[1].is_finite()
                || !s.b[0].is_finite()
                || !s.b[1].is_finite()
            {
                continue;
            }
            let (y0, y1) = (s.a[1], s.b[1]);
            if (y0 <= wy && y1 > wy) || (y1 <= wy && y0 > wy) {
                let dy = y1 - y0;
                if !dy.is_finite() || dy == 0.0 {
                    continue;
                }
                let tt = (wy - y0) / dy;
                let x = s.a[0] + (s.b[0] - s.a[0]) * tt;
                if x.is_finite() {
                    xs.push(x);
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        let mut i = 0;
        while i + 1 < xs.len() {
            let xa = (xs[i] - origin_mm[0]) * px_per_mm[0];
            let xb = (xs[i + 1] - origin_mm[0]) * px_per_mm[0];
            // Fill pixel x whose centre (x + 0.5) lies in [xa, xb).
            let start = (xa - 0.5).ceil().max(0.0) as i64;
            let end = (xb - 0.5).ceil().min(width as f32).max(0.0) as i64;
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
            [0., 0., 0.],
            [10., 0., 0.],
            [10., 10., 0.],
            [0., 10., 0.],
            [0., 0., 10.],
            [10., 0., 10.],
            [10., 10., 10.],
            [0., 10., 10.],
        ];
        let quad =
            |a: usize, b: usize, c: usize, d: usize| vec![[v[a], v[b], v[c]], [v[a], v[c], v[d]]];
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
        // 1 px per mm, origin at world (0,0): [0,10]x[0,10] -> exactly 100 pixels
        let img = rasterize(&segs, 12, 12, [0.0, 0.0], [1.0, 1.0]);
        assert_eq!(img.nonzero(), 100);
    }

    #[test]
    fn subpixel_span_uses_pixel_centres() {
        // Rectangle [0.1, 1.9] x [0.0, 1.0] covers pixel centres 0.5 and 1.5 -> 2 pixels.
        let segs = vec![
            Seg {
                a: [0.1, 0.0],
                b: [0.1, 1.0],
            },
            Seg {
                a: [1.9, 0.0],
                b: [1.9, 1.0],
            },
        ];
        let img = rasterize(&segs, 4, 2, [0.0, 0.0], [1.0, 1.0]);
        assert_eq!(img.nonzero(), 2);
        assert_eq!(img.pixels[0], 0xFF);
        assert_eq!(img.pixels[1], 0xFF);
        assert_eq!(img.pixels[2], 0x00);
    }

    #[test]
    fn non_finite_and_degenerate_inputs_do_not_panic() {
        let m = cube();
        assert!(slice_at_z(&m, f32::NAN).is_empty());
        assert!(slice_at_z(&m, f32::INFINITY).is_empty());

        let bad_mesh = Mesh {
            tris: vec![[[f32::NAN, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]]],
        };
        assert!(slice_at_z(&bad_mesh, 0.5).is_empty());

        let bad_segs = vec![
            Seg {
                a: [f32::NAN, 0.0],
                b: [1.0, 1.0],
            },
            Seg {
                a: [0.0, f32::INFINITY],
                b: [1.0, 1.0],
            },
        ];
        let img = rasterize(&bad_segs, 4, 4, [0.0, 0.0], [1.0, 1.0]);
        assert_eq!(img.nonzero(), 0);

        let good_segs = slice_at_z(&m, 5.0);
        assert_eq!(
            rasterize(&good_segs, 4, 4, [f32::NAN, 0.0], [1.0, 1.0]).nonzero(),
            0
        );
        assert_eq!(
            rasterize(&good_segs, 4, 4, [0.0, 0.0], [f32::NAN, 1.0]).nonzero(),
            0
        );
        assert_eq!(
            rasterize(&good_segs, 4, 4, [0.0, 0.0], [0.0, 1.0]).nonzero(),
            0
        );
        assert_eq!(
            rasterize(&good_segs, 4, 4, [0.0, 0.0], [-1.0, 1.0]).nonzero(),
            0
        );
    }

    #[test]
    fn above_top_is_empty() {
        let m = cube();
        assert!(slice_at_z(&m, 20.0).is_empty());
    }
}
