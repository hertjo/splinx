//! Ambient occlusion for scripted 3D scenes (`Scene3D.ambient_occlusion`), from the depth buffer alone: a pixel
//! darkens by how much of what lies around it on screen is nearer the viewer than it, within a reach, as creases,
//! hollows and the places where objects meet catch less light from the sky.
//!
//! For each drawn pixel, 16 samples on a spiral within `radius` pixels compare their depth with the pixel's tangent
//! plane (from the local depth slope, so a tilted surface doesn't shade itself): one nearer than the plane by more
//! than a small bias and less than `reach` (depth units) occludes, weighted down as it gets farther
//! in depth (so a near object far in front doesn't darken the background). The occlusion is smoothed with a small
//! depth-aware blur, then multiplies the colour by `1 − strength · occlusion`.

/// How ambient occlusion samples and shades.
#[derive(Clone, Copy, Debug)]
pub struct Occlusion {
    /// How far round each pixel to look, in pixels.
    pub radius: f64,
    /// How much nearer (depth units) a neighbour may be and still shade it.
    pub reach: f64,
    /// 0…1: how dark fully occluded parts get.
    pub strength: f64,
}

/// Darken `rgba` (w × h × 4, straight alpha) in place by ambient occlusion from `depth` (larger nearer, −∞ empty),
/// as `o` says, in `threads` bands.
pub fn ambient_occlusion(rgba: &mut [u8], depth: &[f64], w: usize, h: usize, o: Occlusion, threads: usize) {
    let Occlusion { radius, reach, strength } = o;
    if rgba.len() != w * h * 4 || depth.len() != w * h || w == 0 || h == 0 {
        return;
    }
    if !(radius.is_finite() && radius >= 1.0 && reach.is_finite() && reach > 0.0 && strength.is_finite() && strength > 0.0) {
        return;
    }
    let radius = radius.min(256.0);
    let strength = strength.min(1.0) as f32;
    let bias = reach * 0.02;
    // 16 samples on a golden-angle spiral, each with its own rotation per pixel (hash) to break up banding
    const N: usize = 16;
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let taps: Vec<(f64, f64)> = (0..N)
        .map(|i| {
            let r = ((i as f64 + 0.5) / N as f64).sqrt();
            let a = i as f64 * golden;
            (r * a.cos(), r * a.sin())
        })
        .collect();
    let mut occ = vec![0.0f32; w * h];
    let threads = threads.clamp(1, 32).min(h);
    let band = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (bi, chunk) in occ.chunks_mut(band * w).enumerate() {
            let taps = &taps;
            s.spawn(move || {
                for (k, o) in chunk.iter_mut().enumerate() {
                    let i = bi * band * w + k;
                    let (x, y) = ((i % w) as f64, (i / w) as f64);
                    let z = depth[i];
                    if !z.is_finite() {
                        continue;
                    }
                    // the surface's slope here (its tangent plane), so a tilted surface doesn't shade itself
                    let (xi, yi) = (i % w, i / w);
                    let slope = |a: Option<usize>, b: Option<usize>, span: f64| -> f64 {
                        let za = a.map(|j| depth[j]).filter(|v| v.is_finite() && (v - z).abs() < reach);
                        let zb = b.map(|j| depth[j]).filter(|v| v.is_finite() && (v - z).abs() < reach);
                        match (za, zb) {
                            (Some(p), Some(q)) => (q - p) / (2.0 * span),
                            (Some(p), None) => (z - p) / span,
                            (None, Some(q)) => (q - z) / span,
                            (None, None) => 0.0,
                        }
                    };
                    let gx = slope((xi > 0).then(|| i - 1), (xi + 1 < w).then_some(i + 1), 1.0);
                    let gy = slope((yi > 0).then(|| i - w), (yi + 1 < h).then_some(i + w), 1.0);
                    let spin = ((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f64 / (1u64 << 24) as f64 * std::f64::consts::TAU;
                    let (c, sn) = (spin.cos(), spin.sin());
                    let mut sum = 0.0;
                    for &(tx, ty) in taps {
                        let (dx, dy) = ((tx * c - ty * sn) * radius, (tx * sn + ty * c) * radius);
                        let (sx, sy) = ((x + dx).round(), (y + dy).round());
                        if sx < 0.0 || sy < 0.0 || sx >= w as f64 || sy >= h as f64 {
                            continue;
                        }
                        let zs = depth[sy as usize * w + sx as usize];
                        if !zs.is_finite() {
                            continue;
                        }
                        let dz = zs - (z + gx * (sx - x) + gy * (sy - y));
                        if dz > bias {
                            sum += (1.0 - (dz / reach).min(1.0)).max(0.0) * if dz < reach * 2.0 { 1.0 } else { 0.0 };
                        }
                    }
                    *o = (sum / N as f64) as f32;
                }
            });
        }
    });
    // a small blur that stays on its surface (only neighbours of similar depth)
    let mut smooth = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let z = depth[i];
            if !z.is_finite() {
                continue;
            }
            let (mut acc, mut n) = (0.0f32, 0.0f32);
            for yy in y.saturating_sub(2)..(y + 3).min(h) {
                for xx in x.saturating_sub(2)..(x + 3).min(w) {
                    let j = yy * w + xx;
                    if (depth[j] - z).abs() < reach * 0.5 {
                        acc += occ[j];
                        n += 1.0;
                    }
                }
            }
            smooth[i] = if n > 0.0 { acc / n } else { occ[i] };
        }
    }
    for (p, o) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(&smooth) {
        let k = (1.0 - strength * (o * 2.0).min(1.0)).max(0.0);
        for c in p.iter_mut().take(3) {
            *c = (*c as f32 * k).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_darkens_where_a_box_stands_on_it() {
        // a floor at depth 0 with a block in front (depth 0.3) in the middle
        let (w, h) = (80, 60);
        let mut img = vec![200u8; w * h * 4];
        let mut z = vec![0.0; w * h];
        for y in 20..40 {
            for x in 30..50 {
                z[y * w + x] = 0.3;
            }
        }
        ambient_occlusion(&mut img, &z, w, h, Occlusion { radius: 10.0, reach: 0.5, strength: 1.0 }, 3);
        let at = |x: usize, y: usize| img[(y * w + x) * 4];
        assert!(at(28, 30) < 170, "the floor next to the block is shaded: {}", at(28, 30));
        assert!(at(5, 5) >= 198, "open floor stays lit: {}", at(5, 5));
        assert!(at(40, 30) >= 195, "the block's own face isn't occluded: {}", at(40, 30));
    }

    #[test]
    fn empty_pixels_and_bad_input_are_left_alone() {
        let mut img = vec![9u8; 16 * 4];
        let z = vec![f64::NEG_INFINITY; 16];
        ambient_occlusion(&mut img, &z, 4, 4, Occlusion { radius: 3.0, reach: 1.0, strength: 1.0 }, 2);
        assert!(img.iter().all(|&v| v == 9));
        ambient_occlusion(&mut img, &z[..3], 4, 4, Occlusion { radius: 3.0, reach: 1.0, strength: 1.0 }, 2);
        ambient_occlusion(&mut img, &z, 4, 4, Occlusion { radius: f64::NAN, reach: 1.0, strength: 1.0 }, 2);
    }
}
