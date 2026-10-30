//! Depth of field for scripted 3D scenes (`Scene3D.depth_of_field`): an RGBA image blurred by how far
//! each pixel's depth lies from the focus, as a camera lens with a wide aperture would.
//!
//! Each pixel's blur radius is `max_radius · min(1, |depth − focus| / range)`; pixels without depth
//! (the background) get the full radius. The image is blurred at a few fixed radii (two box passes
//! each, close to a tent filter, on premultiplied colour), and every pixel takes the two levels
//! around its own radius, blended, so only one blurred copy is held at a time.

/// One box blur of radius `r` along rows (`rows`) or columns of a w × h × 4 image, edges clamped.
fn box_pass(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, rows: bool) {
    let (n, lines) = if rows { (w, h) } else { (h, w) };
    let idx = |line: usize, i: usize| if rows { (line * w + i) * 4 } else { (i * w + line) * 4 };
    let norm = 1.0 / (2 * r + 1) as f32;
    for line in 0..lines {
        let mut acc = [0.0f32; 4];
        for k in 0..=2 * r {
            let i = (k as isize - r as isize).clamp(0, n as isize - 1) as usize;
            for c in 0..4 {
                acc[c] += src[idx(line, i) + c];
            }
        }
        for i in 0..n {
            for c in 0..4 {
                dst[idx(line, i) + c] = acc[c] * norm;
            }
            let out = (i as isize - r as isize).clamp(0, n as isize - 1) as usize;
            let inn = (i as isize + r as isize + 1).clamp(0, n as isize - 1) as usize;
            for c in 0..4 {
                acc[c] += src[idx(line, inn) + c] - src[idx(line, out) + c];
            }
        }
    }
}

/// `img` blurred twice along rows and columns with radius `r` into `out` (`tmp` scratch).
fn blur(img: &[f32], out: &mut [f32], tmp: &mut [f32], w: usize, h: usize, r: usize) {
    box_pass(img, tmp, w, h, r, true);
    box_pass(tmp, out, w, h, r, false);
    box_pass(out, tmp, w, h, r, true);
    box_pass(tmp, out, w, h, r, false);
}

/// Blur `rgba` (w × h × 4 bytes, straight alpha) in place by depth: `depth` (w × h, larger nearer,
/// −∞ where nothing is drawn), sharp at `focus`, fully blurred `range` away, up to `max_radius`
/// pixels. Buffers of the wrong size, or a radius under half a pixel, leave it as it is.
pub fn depth_of_field(rgba: &mut [u8], depth: &[f64], w: usize, h: usize, focus: f64, range: f64, max_radius: f64) {
    if rgba.len() != w * h * 4 || depth.len() != w * h || w == 0 || h == 0 || !(max_radius.is_finite() && max_radius >= 0.5) {
        return;
    }
    let max_radius = max_radius.min(200.0);
    let range = if range.is_finite() && range > 0.0 { range } else { 1.0 };
    let radius: Vec<f32> = depth
        .iter()
        .map(|&z| if z.is_finite() && focus.is_finite() { (((z - focus).abs() / range).min(1.0) * max_radius) as f32 } else { max_radius as f32 })
        .collect();
    // premultiplied colour, so transparent background doesn't darken the edges it blurs into
    let pre: Vec<f32> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
        })
        .collect();
    let levels = ((max_radius / 3.0).ceil() as usize + 1).clamp(2, 10);
    let step = max_radius as f32 / (levels - 1) as f32;
    let mut out = vec![0.0f32; w * h * 4];
    let mut level = vec![0.0f32; w * h * 4];
    let mut tmp = vec![0.0f32; w * h * 4];
    for j in 0..levels {
        let lr = step * j as f32;
        // tent weights: each pixel uses the two levels around its radius
        let used = radius.iter().any(|&r| (r - lr).abs() < step);
        if !used {
            continue;
        }
        let src: &[f32] = if j == 0 {
            &pre
        } else {
            // two box passes of radius r/2 spread about as far as a blur of radius r
            blur(&pre, &mut level, &mut tmp, w, h, ((lr / 2.0).round() as usize).max(1));
            &level
        };
        for (i, &r) in radius.iter().enumerate() {
            let wt = 1.0 - (r - lr).abs() / step;
            if wt > 0.0 {
                for c in 0..4 {
                    out[i * 4 + c] += wt * src[i * 4 + c];
                }
            }
        }
    }
    for (p, o) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(out.as_chunks::<4>().0) {
        let a = o[3].clamp(0.0, 255.0);
        let k = if a > 0.0 { 255.0 / a } else { 0.0 };
        for c in 0..3 {
            p[c] = (o[c] * k).clamp(0.0, 255.0).round() as u8;
        }
        p[3] = a.round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white vertical bar on black, near at the left half and far at the right.
    fn scene(w: usize, h: usize) -> (Vec<u8>, Vec<f64>) {
        let mut img = vec![0u8; w * h * 4];
        let mut z = vec![0.0; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                img[i * 4 + 3] = 255;
                if x % 16 < 2 {
                    img[i * 4..i * 4 + 3].copy_from_slice(&[255, 255, 255]);
                }
                z[i] = if x < w / 2 { 1.0 } else { 0.0 };
            }
        }
        (img, z)
    }

    fn sharpness(img: &[u8], w: usize, x0: usize, x1: usize, y: usize) -> u32 {
        (x0..x1 - 1).map(|x| (img[(y * w + x) * 4] as i32 - img[(y * w + x + 1) * 4] as i32).unsigned_abs()).sum()
    }

    #[test]
    fn the_focus_stays_sharp_and_the_rest_blurs() {
        let (w, h) = (128, 32);
        let (mut img, z) = scene(w, h);
        let before = img.clone();
        depth_of_field(&mut img, &z, w, h, 1.0, 0.5, 8.0);
        assert_eq!(&img[..(w / 2 - 8) * 4], &before[..(w / 2 - 8) * 4], "the near half is in focus");
        assert!(sharpness(&img, w, w / 2 + 8, w, 16) * 3 < sharpness(&before, w, w / 2 + 8, w, 16), "the far half is soft");
    }

    #[test]
    fn transparent_stays_transparent_and_tiny_radii_do_nothing() {
        let (w, h) = (20, 10);
        let mut img = vec![0u8; w * h * 4];
        let z = vec![f64::NEG_INFINITY; w * h];
        depth_of_field(&mut img, &z, w, h, 0.0, 1.0, 6.0);
        assert!(img.iter().all(|&v| v == 0));
        let (mut a, z2) = scene(64, 8);
        let b = a.clone();
        depth_of_field(&mut a, &z2, 64, 8, 0.0, 1.0, 0.2);
        assert_eq!(a, b);
    }
}
