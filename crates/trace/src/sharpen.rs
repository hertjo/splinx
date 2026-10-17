//! Edge sharpening before colour clustering.
//!
//! Anti-aliased and slightly blurred edges contain pixels whose colour is a mix of the two sides.
//! Clustered as they are, they form thin slivers of in-between colour along every edge. This
//! filter (a colour variant of the classic toggle-mapping contrast enhancement) moves each pixel
//! that lies on a strong colour ramp to the nearer end of the ramp: for every pixel the pair of
//! opposite neighbours (at distance 1 or 2, in four directions) with the highest contrast is
//! found; if the contrast is strong and the pixel's colour lies between the two, it takes the
//! nearer colour. Flat areas, soft gradients and thin lines (whose colour is not between their
//! neighbours) are left alone.

use crate::cluster::color_dist;

/// Sharpen `rgb` (`w × h`; `opaque[i]` false for pixels to leave out). `min_contrast` is the
/// colour distance a ramp needs to count as an edge.
pub(crate) fn sharpen(rgb: &[[u8; 3]], opaque: &[bool], w: usize, h: usize, min_contrast: f64) -> Vec<[u8; 3]> {
    let mut out = rgb.to_vec();
    if rgb.len() != w * h || opaque.len() != w * h {
        return out;
    }
    let f = |c: [u8; 3]| c.map(|v| v as f64);
    const DIRS: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !opaque[i] {
                continue;
            }
            let at = |dx: isize, dy: isize| -> Option<[u8; 3]> {
                let (xx, yy) = (x as isize + dx, y as isize + dy);
                if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize {
                    return None;
                }
                let j = yy as usize * w + xx as usize;
                opaque[j].then_some(rgb[j])
            };
            let mut best: Option<(f64, [u8; 3], [u8; 3])> = None;
            for (dx, dy) in DIRS {
                for r in 1..=2 {
                    let (Some(a), Some(b)) = (at(-dx * r, -dy * r), at(dx * r, dy * r)) else { continue };
                    let c = color_dist(f(a), f(b));
                    if best.is_none_or(|bb| c > bb.0) {
                        best = Some((c, a, b));
                    }
                }
            }
            let Some((contrast, a, b)) = best else { continue };
            if contrast < min_contrast {
                continue;
            }
            // Position of the pixel along the ramp a → b, and its distance from it.
            let (pa, pb, p) = (f(a), f(b), f(rgb[i]));
            let ab = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let ap = [p[0] - pa[0], p[1] - pa[1], p[2] - pa[2]];
            let l2 = ab.iter().map(|v| v * v).sum::<f64>();
            if l2 <= 0.0 {
                continue;
            }
            let t = ab.iter().zip(&ap).map(|(u, v)| u * v).sum::<f64>() / l2;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let proj = [pa[0] + ab[0] * t, pa[1] + ab[1] * t, pa[2] + ab[2] * t];
            if color_dist(proj, p) > 0.3 * contrast {
                continue;
            }
            out[i] = if t < 0.5 { a } else { b };
        }
    }
    out
}
