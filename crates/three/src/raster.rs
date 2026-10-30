//! A z-buffer triangle rasteriser for scripted 3D scenes (`splinx.Scene3D`): opaque triangles with
//! per-corner colours into an RGBA image and a depth buffer, both owned by the caller.
//!
//! The rules match the Python reference (`Scene3D._opaque`) exactly: a pixel belongs to a triangle
//! when its centre's barycentric weights are all ≥ −1e-6, depth and colour are interpolated with
//! those weights, larger depth is nearer, the nearest triangle wins and among equal depths the
//! first one drawn; colours are truncated to bytes. Work is split into horizontal bands of rows,
//! one per thread; every band visits the triangles in order, so the result does not depend on the
//! number of threads.

/// Triangles in pixel coordinates: `x`, `y`, `z` hold three values per triangle (its corners),
/// `rgb` nine (the corners' colours, 0–255).
pub struct Triangles<'a> {
    pub x: &'a [f64],
    pub y: &'a [f64],
    pub z: &'a [f64],
    pub rgb: &'a [f64],
}

impl Triangles<'_> {
    /// How many whole triangles every array holds.
    pub fn len(&self) -> usize {
        (self.x.len() / 3).min(self.y.len() / 3).min(self.z.len() / 3).min(self.rgb.len() / 9)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// One triangle made ready: its bounding box in pixels and what the per-pixel test needs.
struct Prepared {
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    index: usize,
}

fn prepare(t: &Triangles, w: usize, h: usize) -> Vec<Prepared> {
    let n = t.len();
    let mut out = Vec::with_capacity(n);
    if w == 0 || h == 0 {
        return out;
    }
    for i in 0..n {
        let (xs, ys, zs) = (&t.x[3 * i..3 * i + 3], &t.y[3 * i..3 * i + 3], &t.z[3 * i..3 * i + 3]);
        if !xs.iter().chain(ys).chain(zs).all(|v| v.is_finite()) {
            continue;
        }
        let den = (ys[1] - ys[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (ys[0] - ys[2]);
        if !den.is_finite() || den.abs() < 1e-9 {
            continue;
        }
        let lo_x = xs[0].min(xs[1]).min(xs[2]).floor();
        let hi_x = xs[0].max(xs[1]).max(xs[2]).ceil();
        let lo_y = ys[0].min(ys[1]).min(ys[2]).floor();
        let hi_y = ys[0].max(ys[1]).max(ys[2]).ceil();
        let (wm, hm) = ((w - 1) as f64, (h - 1) as f64);
        if hi_x < 0.0 || lo_x > wm || hi_y < 0.0 || lo_y > hm {
            continue;
        }
        out.push(Prepared { x0: lo_x.max(0.0) as usize, x1: hi_x.min(wm) as usize, y0: lo_y.max(0.0) as usize, y1: hi_y.min(hm) as usize, index: i });
    }
    out
}

/// Draw `tris` into `rgba` (w × h × 4 bytes) and `depth` (w × h), keeping what is nearer.
/// Buffers of the wrong size are left alone.
pub fn rasterize(tris: &Triangles, rgba: &mut [u8], depth: &mut [f64], w: usize, h: usize, threads: usize) {
    if rgba.len() != w * h * 4 || depth.len() != w * h || tris.is_empty() {
        return;
    }
    let prepared = prepare(tris, w, h);
    if prepared.is_empty() {
        return;
    }
    let threads = threads.clamp(1, 64).min(h);
    let band = h.div_ceil(threads);
    std::thread::scope(|s| {
        let mut rgba_rest = rgba;
        let mut depth_rest = depth;
        let mut row = 0;
        while row < h {
            let rows = band.min(h - row);
            let (rgba_band, r) = std::mem::take(&mut rgba_rest).split_at_mut(rows * w * 4);
            let (depth_band, d) = std::mem::take(&mut depth_rest).split_at_mut(rows * w);
            rgba_rest = r;
            depth_rest = d;
            let prepared = &prepared;
            let start = row;
            if row + rows >= h {
                draw_band(tris, prepared, rgba_band, depth_band, w, start, start + rows); // the last band here
            } else {
                s.spawn(move || draw_band(tris, prepared, rgba_band, depth_band, w, start, start + rows));
            }
            row += rows;
        }
    });
}

fn draw_band(t: &Triangles, prepared: &[Prepared], rgba: &mut [u8], depth: &mut [f64], w: usize, r0: usize, r1: usize) {
    for p in prepared {
        if p.y1 < r0 || p.y0 >= r1 {
            continue;
        }
        let i = p.index;
        let (x0, x1, x2) = (t.x[3 * i], t.x[3 * i + 1], t.x[3 * i + 2]);
        let (y0, y1, y2) = (t.y[3 * i], t.y[3 * i + 1], t.y[3 * i + 2]);
        let (z0, z1, z2) = (t.z[3 * i], t.z[3 * i + 1], t.z[3 * i + 2]);
        let c = &t.rgb[9 * i..9 * i + 9];
        let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
        for py in p.y0.max(r0)..=p.y1.min(r1 - 1) {
            let ys = py as f64 + 0.5;
            let row = (py - r0) * w;
            for px in p.x0..=p.x1 {
                let xs = px as f64 + 0.5;
                let w0 = ((y1 - y2) * (xs - x2) + (x2 - x1) * (ys - y2)) / den;
                let w1 = ((y2 - y0) * (xs - x2) + (x0 - x2) * (ys - y2)) / den;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                    continue;
                }
                let z = w0 * z0 + w1 * z1 + w2 * z2;
                let k = row + px;
                if z > depth[k] {
                    depth[k] = z;
                    for ch in 0..3 {
                        let v = w0 * c[ch] + w1 * c[3 + ch] + w2 * c[6 + ch];
                        rgba[4 * k + ch] = v as u8;
                    }
                    rgba[4 * k + 3] = 255;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(xs: [f64; 3], ys: [f64; 3], z: f64, rgb: [f64; 3]) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        (xs.to_vec(), ys.to_vec(), vec![z; 3], [rgb, rgb, rgb].concat())
    }

    fn draw(list: &[(Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>)], w: usize, h: usize, threads: usize) -> (Vec<u8>, Vec<f64>) {
        let cat = |f: fn(&(Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>)) -> &Vec<f64>| list.iter().flat_map(|t| f(t).clone()).collect::<Vec<_>>();
        let (x, y, z, rgb) = (cat(|t| &t.0), cat(|t| &t.1), cat(|t| &t.2), cat(|t| &t.3));
        let mut img = vec![0u8; w * h * 4];
        let mut zb = vec![f64::NEG_INFINITY; w * h];
        rasterize(&Triangles { x: &x, y: &y, z: &z, rgb: &rgb }, &mut img, &mut zb, w, h, threads);
        (img, zb)
    }

    #[test]
    fn the_nearest_wins_and_the_first_drawn_on_a_tie() {
        let far = tri([0.0, 10.0, 0.0], [0.0, 0.0, 10.0], 1.0, [10.0, 0.0, 0.0]);
        let near = tri([0.0, 10.0, 0.0], [0.0, 0.0, 10.0], 2.0, [0.0, 20.0, 0.0]);
        let tie = tri([0.0, 10.0, 0.0], [0.0, 0.0, 10.0], 2.0, [0.0, 0.0, 30.0]);
        let (img, zb) = draw(&[far, near, tie], 10, 10, 1);
        assert_eq!(&img[0..4], &[0, 20, 0, 255]);
        assert_eq!(zb[0], 2.0);
        assert_eq!(&img[4 * 99..4 * 100], &[0, 0, 0, 0], "outside the triangle");
    }

    #[test]
    fn bands_do_not_change_the_picture() {
        let list: Vec<_> = (0..40)
            .map(|k| {
                let a = k as f64 * 0.7;
                tri(
                    [5.0 + 30.0 * a.cos().abs(), 60.0, 3.0 + k as f64],
                    [2.0, 10.0 + k as f64, 55.0],
                    (a * 1.3).sin(),
                    [k as f64 * 6.0, 255.0 - k as f64 * 6.0, 128.0],
                )
            })
            .collect();
        let one = draw(&list, 64, 61, 1);
        for threads in [2, 3, 7, 64] {
            assert_eq!(draw(&list, 64, 61, threads), one);
        }
    }

    #[test]
    fn bad_input_is_skipped() {
        let nan = tri([f64::NAN, 1.0, 0.0], [0.0, 0.0, 1.0], 0.0, [1.0; 3]);
        let flat = tri([0.0, 1.0, 2.0], [0.0, 1.0, 2.0], 0.0, [1.0; 3]);
        let (img, _) = draw(&[nan, flat], 4, 4, 2);
        assert!(img.iter().all(|&v| v == 0));
        let mut small = vec![0u8; 3];
        let mut zb = vec![0.0; 1];
        rasterize(&Triangles { x: &[0.0; 3], y: &[0.0; 3], z: &[0.0; 3], rgb: &[0.0; 9] }, &mut small, &mut zb, 4, 4, 1);
    }
}
