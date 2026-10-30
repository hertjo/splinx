//! The finish pass ([`splinx_doc::Finish`]): an artboard's rendered pixels graded, tone mapped,
//! bloomed, fringed, vignetted and grained, after everything on it is drawn.
//!
//! The pass works on the pixels covering the artboard (premultiplied RGBA8, as rendered), in two
//! colour spaces: exposure, white balance, bloom and the tone curve in linear light (light adds up
//! there), contrast, saturation and the rest on the display values. Lengths come in points and are
//! turned into pixels with the view's scale, and positions (vignette, grain, fringing) are taken in
//! artboard coordinates, so the canvas at any zoom and every export show the same look. Bloom is
//! blurred on a downsampled copy (three box passes, close to a Gaussian), so a wide glow costs
//! little; rows are processed in bands on several threads.

use splinx_doc::{Finish, Tone};
use splinx_geom::{Affine, Point, Rect};

/// sRGB byte → linear light.
fn lin_table() -> &'static [f32; 256] {
    static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0.0; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        }
        t
    })
}

/// Linear light (0…1) → display value (0…1).
fn to_display(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A filmic curve (Narkowicz's fit of the ACES curve): highlights roll off instead of clipping.
fn filmic(x: f32) -> f32 {
    let x = x.max(0.0) * 0.8;
    (x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

/// A hash of a grain cell to −1…1.
fn hash(x: i64, y: i64, seed: u32) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (seed as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    ((h >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
}

/// Smooth value noise at `p` (in grain cells): the cell corners' hashes blended.
fn grain_at(p: Point, seed: u32) -> f32 {
    let (fx, fy) = (p.x.floor(), p.y.floor());
    let (tx, ty) = ((p.x - fx) as f32, (p.y - fy) as f32);
    let (ix, iy) = (fx as i64, fy as i64);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let a = hash(ix, iy, seed) + (hash(ix + 1, iy, seed) - hash(ix, iy, seed)) * sx;
    let b = hash(ix, iy + 1, seed) + (hash(ix + 1, iy + 1, seed) - hash(ix, iy + 1, seed)) * sx;
    a + (b - a) * sy
}

/// Three box blurs of radius `r` along rows then columns of a w × h × 3 image (≈ a Gaussian).
fn blur3(img: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0.0f32; img.len()];
    for _ in 0..3 {
        box_pass(img, &mut tmp, w, h, r, true);
        box_pass(&tmp, img, w, h, r, false);
    }
}

/// One box blur along rows (`rows`) or columns, edges clamped.
fn box_pass(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, rows: bool) {
    let (n, lines) = if rows { (w, h) } else { (h, w) };
    let idx = |line: usize, i: usize| if rows { (line * w + i) * 3 } else { (i * w + line) * 3 };
    let norm = 1.0 / (2 * r + 1) as f32;
    for line in 0..lines {
        let mut acc = [0.0f32; 3];
        for k in 0..=2 * r {
            let i = (k as isize - r as isize).clamp(0, n as isize - 1) as usize;
            for c in 0..3 {
                acc[c] += src[idx(line, i) + c];
            }
        }
        for i in 0..n {
            for c in 0..3 {
                dst[idx(line, i) + c] = acc[c] * norm;
            }
            let out = (i as isize - r as isize).clamp(0, n as isize - 1) as usize;
            let inn = (i as isize + r as isize + 1).clamp(0, n as isize - 1) as usize;
            for c in 0..3 {
                acc[c] += src[idx(line, inn) + c] - src[idx(line, out) + c];
            }
        }
    }
}

/// Run `f(first_row, rows)` over `h` rows in bands on up to `threads` threads.
fn bands<T: Send>(data: &mut [T], row_len: usize, h: usize, threads: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let threads = threads.clamp(1, 32).min(h.max(1));
    let band = h.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (i, chunk) in data.chunks_mut(band * row_len).enumerate() {
            let f = &f;
            s.spawn(move || f(i * band, chunk));
        }
    });
}

/// Apply `finish` to the pixels of `pixels` (premultiplied RGBA8, `w` × `h`) that show the artboard
/// `board` (document points) through `view` (document → pixel). `threads`: how many to use.
pub fn apply(pixels: &mut [u8], w: u32, h: u32, view: Affine, board: Rect, finish: &Finish, threads: usize) {
    let f = finish.clone().clamped();
    let (w, h) = (w as usize, h as usize);
    if f.is_neutral() || pixels.len() != w * h * 4 || w == 0 || h == 0 {
        return;
    }
    let px_per_pt = view.determinant().abs().sqrt();
    if !(px_per_pt.is_finite() && px_per_pt > 0.0) {
        return;
    }
    let bb = view.transform_rect_bbox(board);
    let x0 = bb.x0.floor().max(0.0) as usize;
    let y0 = bb.y0.floor().max(0.0) as usize;
    let x1 = (bb.x1.ceil().min(w as f64) as usize).max(x0);
    let y1 = (bb.y1.ceil().min(h as f64) as usize).max(y0);
    let (rw, rh) = (x1 - x0, y1 - y0);
    if rw == 0 || rh == 0 {
        return;
    }
    let inv = view.inverse();
    let lin = lin_table();
    let centre = board.center();
    let (hw, hh) = (board.width() / 2.0, board.height() / 2.0);
    let threads = threads.max(1);

    // 1. Linear light, unpremultiplied, with exposure and white balance; alpha kept aside.
    let gain = 2f32.powf(f.exposure as f32);
    let (t, g) = (f.temperature as f32, f.tint as f32);
    let wb = [gain * (1.0 + 0.3 * t) * (1.0 + 0.1 * g), gain * (1.0 - 0.2 * g), gain * (1.0 - 0.3 * t) * (1.0 + 0.1 * g)];
    let mut rgb = vec![0.0f32; rw * rh * 3];
    let mut alpha = vec![0.0f32; rw * rh];
    for y in 0..rh {
        for x in 0..rw {
            let p = &pixels[((y0 + y) * w + x0 + x) * 4..][..4];
            let a = p[3];
            let o = (y * rw + x) * 3;
            alpha[y * rw + x] = a as f32 / 255.0;
            if a == 0 {
                continue;
            }
            for c in 0..3 {
                let straight = if a == 255 { p[c] } else { ((p[c] as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
                rgb[o + c] = lin[straight as usize] * wb[c];
            }
        }
    }

    // 2. Bloom: the parts above the threshold, blurred on a smaller copy, added back.
    if f.bloom > 0.0 {
        let radius_px = (f.bloom_radius * px_per_pt).max(1.0);
        let down = ((radius_px / 6.0).floor() as usize).clamp(1, 16);
        let (bw, bh) = (rw.div_ceil(down), rh.div_ceil(down));
        let mut small = vec![0.0f32; bw * bh * 3];
        let thr = f.bloom_threshold as f32;
        let knee = 0.1f32;
        for y in 0..rh {
            for x in 0..rw {
                let o = (y * rw + x) * 3;
                let a = alpha[y * rw + x];
                let (r, gg, b) = (rgb[o] * a, rgb[o + 1] * a, rgb[o + 2] * a);
                let l = 0.2126 * r + 0.7152 * gg + 0.0722 * b;
                let over = smoothstep(thr - knee, thr + knee, l) * (l - thr * 0.5).max(0.0) / l.max(1e-6);
                if over <= 0.0 {
                    continue;
                }
                let s = ((y / down) * bw + x / down) * 3;
                let share = 1.0 / (down * down) as f32;
                small[s] += r * over * share;
                small[s + 1] += gg * over * share;
                small[s + 2] += b * over * share;
            }
        }
        blur3(&mut small, bw, bh, ((radius_px / down as f64) / 2.0).round().max(1.0) as usize);
        let k = 1.5 * f.bloom as f32;
        for y in 0..rh {
            // bilinear upsampling from the small copy's pixel centres
            let sy = ((y as f32 + 0.5) / down as f32 - 0.5).clamp(0.0, (bh - 1) as f32);
            let (yi, ty) = (sy.floor() as usize, sy - sy.floor());
            let yj = (yi + 1).min(bh - 1);
            for x in 0..rw {
                let sx = ((x as f32 + 0.5) / down as f32 - 0.5).clamp(0.0, (bw - 1) as f32);
                let (xi, tx) = (sx.floor() as usize, sx - sx.floor());
                let xj = (xi + 1).min(bw - 1);
                let o = (y * rw + x) * 3;
                let i = y * rw + x;
                let mut add = [0.0f32; 3];
                for (c, v) in add.iter_mut().enumerate() {
                    let at = |yy: usize, xx: usize| small[(yy * bw + xx) * 3 + c];
                    let top = at(yi, xi) + (at(yi, xj) - at(yi, xi)) * tx;
                    let bot = at(yj, xi) + (at(yj, xj) - at(yj, xi)) * tx;
                    *v = (top + (bot - top) * ty) * k;
                }
                // light falling on transparent parts makes them partly opaque
                let a = alpha[i];
                let glow = add.iter().cloned().fold(0.0f32, f32::max).min(1.0);
                let na = (a + glow * (1.0 - a)).min(1.0);
                for c in 0..3 {
                    rgb[o + c] = if na > 0.0 { (rgb[o + c] * a + add[c]) / na } else { 0.0 };
                }
                alpha[i] = na;
            }
        }
    }

    // 3. Tone curve, then display values with contrast and saturation.
    let (contrast, sat) = (1.0 + f.contrast as f32, 1.0 + f.saturation as f32);
    let tone = f.tone;
    bands(&mut rgb, rw * 3, rh, threads, |_, chunk| {
        for px in chunk.as_chunks_mut::<3>().0 {
            let mut c = [px[0], px[1], px[2]];
            for v in &mut c {
                *v = to_display(if tone == Tone::Filmic { filmic(*v) } else { *v });
            }
            let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            for v in &mut c {
                *v = ((l + (*v - l) * sat - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
            }
            px.copy_from_slice(&c);
        }
    });

    // 4. Fringing, vignette and grain, by position on the artboard; written back premultiplied.
    let ab_px = (f.aberration * px_per_pt) as f32;
    let src = if ab_px > 0.0 { Some(rgb.clone()) } else { None };
    let sample = |img: &[f32], fx: f32, fy: f32, c: usize| -> f32 {
        let fx = fx.clamp(0.0, (rw - 1) as f32);
        let fy = fy.clamp(0.0, (rh - 1) as f32);
        let (xi, yi) = (fx.floor() as usize, fy.floor() as usize);
        let (xj, yj) = ((xi + 1).min(rw - 1), (yi + 1).min(rh - 1));
        let (tx, ty) = (fx - xi as f32, fy - yi as f32);
        let at = |yy: usize, xx: usize| img[(yy * rw + xx) * 3 + c];
        let top = at(yi, xi) + (at(yi, xj) - at(yi, xi)) * tx;
        let bot = at(yj, xi) + (at(yj, xj) - at(yj, xi)) * tx;
        top + (bot - top) * ty
    };
    let (vig, inner) = (f.vignette as f32, 1.0 - f.vignette_softness as f32);
    let grain = f.grain as f32 * 0.22;
    let (cell, seed) = (f.grain_size, f.grain_seed);
    let region = &mut pixels[..];
    let row_bytes = w * 4;
    let rows: Vec<&mut [u8]> = region.chunks_mut(row_bytes).skip(y0).take(rh).collect();
    let threads_n = threads.clamp(1, 32).min(rh);
    let per = rh.div_ceil(threads_n);
    let mut rows = rows;
    std::thread::scope(|s| {
        let mut start = 0;
        while !rows.is_empty() {
            let take = per.min(rows.len());
            let mine: Vec<&mut [u8]> = rows.drain(..take).collect();
            let (rgb, alpha, src) = (&rgb, &alpha, &src);
            let row0 = start;
            s.spawn(move || {
                for (dy, row) in mine.into_iter().enumerate() {
                    let y = row0 + dy;
                    for x in 0..rw {
                        let i = y * rw + x;
                        let a = alpha[i];
                        if a <= 0.0 {
                            continue;
                        }
                        let doc = inv * Point::new((x0 + x) as f64 + 0.5, (y0 + y) as f64 + 0.5);
                        let (nx, ny) = (((doc.x - centre.x) / hw) as f32, ((doc.y - centre.y) / hh) as f32);
                        let mut c = [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]];
                        if let Some(src) = src {
                            // red outward, blue inward, by the distance from the centre
                            let (dx, dy2) = (nx * ab_px * std::f32::consts::FRAC_1_SQRT_2, ny * ab_px * std::f32::consts::FRAC_1_SQRT_2);
                            c[0] = sample(src, x as f32 + dx, y as f32 + dy2, 0);
                            c[2] = sample(src, x as f32 - dx, y as f32 - dy2, 2);
                        }
                        if vig > 0.0 {
                            let d = ((nx * nx + ny * ny) * 0.5).sqrt();
                            let k = 1.0 - vig * smoothstep(inner * 0.95, 1.0 + 0.05 * (1.0 - inner), d);
                            for v in &mut c {
                                *v *= k;
                            }
                        }
                        if grain > 0.0 {
                            let n = grain_at(Point::new(doc.x / cell, doc.y / cell), seed);
                            let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                            let k = grain * n * (0.35 + 2.6 * l * (1.0 - l));
                            for v in &mut c {
                                *v += k;
                            }
                        }
                        let p = &mut row[(x0 + x) * 4..(x0 + x) * 4 + 4];
                        for ch in 0..3 {
                            p[ch] = (c[ch].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
                        }
                        p[3] = (a * 255.0 + 0.5) as u8;
                    }
                }
            });
            start += take;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        (0..w * h).flat_map(|_| rgba).collect()
    }

    fn board(w: u32, h: u32) -> Rect {
        Rect::new(0.0, 0.0, w as f64, h as f64)
    }

    #[test]
    fn a_neutral_finish_changes_nothing() {
        let mut px: Vec<u8> = (0..64 * 48 * 4).map(|i| (i * 37 % 256) as u8).collect();
        let before = px.clone();
        apply(&mut px, 64, 48, Affine::IDENTITY, board(64, 48), &Finish::default(), 4);
        assert_eq!(px, before);
    }

    #[test]
    fn the_vignette_darkens_corners_not_the_centre() {
        let mut px = flat(101, 81, [200, 200, 200, 255]);
        apply(&mut px, 101, 81, Affine::IDENTITY, board(101, 81), &Finish { vignette: 0.8, ..Default::default() }, 3);
        let at = |x: usize, y: usize| px[(y * 101 + x) * 4];
        assert!((at(50, 40) as i32 - 200).abs() <= 1, "centre {}", at(50, 40));
        assert!(at(0, 0) < 120 && at(100, 80) < 120);
    }

    #[test]
    fn bloom_spreads_light_from_bright_parts() {
        let (w, h) = (80u32, 60u32);
        let mut px = flat(w, h, [10, 10, 30, 255]);
        for y in 28..32 {
            for x in 38..42 {
                px[(y * w as usize + x) * 4..][..3].copy_from_slice(&[255, 255, 255]);
            }
        }
        let dark_before = px[(30 * w as usize + 50) * 4];
        apply(&mut px, w, h, Affine::IDENTITY, board(w, h), &Finish { bloom: 1.0, bloom_radius: 12.0, ..Default::default() }, 2);
        assert!(px[(30 * w as usize + 50) * 4] > dark_before + 10, "light reaches 10 px away");
        assert!(px[(2 * w as usize + 2) * 4] <= dark_before + 2, "far corners stay dark");
    }

    #[test]
    fn grain_follows_its_seed_and_the_threads_do_not_matter() {
        let run = |seed: u32, threads: usize| {
            let mut px = flat(64, 64, [128, 128, 128, 255]);
            apply(
                &mut px,
                64,
                64,
                Affine::IDENTITY,
                board(64, 64),
                &Finish { grain: 0.6, grain_size: 2.0, grain_seed: seed, ..Default::default() },
                threads,
            );
            px
        };
        assert_eq!(run(3, 1), run(3, 5));
        assert_ne!(run(3, 2), run(4, 2));
        let p = run(3, 2);
        assert!(p.chunks(4).map(|c| c[0]).collect::<std::collections::HashSet<_>>().len() > 10, "grain varies");
    }

    #[test]
    fn the_same_look_at_twice_the_zoom() {
        // a vignette measured at the same artboard point is the same at scale 1 and 2
        let f = Finish { vignette: 0.7, ..Default::default() };
        let mut a = flat(50, 40, [180, 180, 180, 255]);
        apply(&mut a, 50, 40, Affine::IDENTITY, board(50, 40), &f, 2);
        let mut b = flat(100, 80, [180, 180, 180, 255]);
        apply(&mut b, 100, 80, Affine::scale(2.0), board(50, 40), &f, 2);
        // pixel (5, 5) at scale 1 is the point (5.5, 5.5); at scale 2 it lies between pixels 10 and 11
        let va = a[(5 * 50 + 5) * 4] as i32;
        let vb = (b[(10 * 100 + 10) * 4] as i32 + b[(11 * 100 + 11) * 4] as i32) / 2;
        assert!((va - vb).abs() <= 3, "{va} vs {vb}");
    }

    #[test]
    fn only_the_artboard_is_touched_and_transparent_stays_transparent() {
        let mut px = flat(40, 40, [0, 0, 0, 0]);
        px[(20 * 40 + 20) * 4..][..4].copy_from_slice(&[100, 50, 25, 255]);
        let outside = flat(40, 40, [90, 90, 90, 255]);
        let mut o = outside.clone();
        apply(&mut o, 40, 40, Affine::IDENTITY, Rect::new(100.0, 100.0, 140.0, 140.0), &Finish { exposure: 1.0, ..Default::default() }, 2);
        assert_eq!(o, outside, "an artboard off screen leaves the pixels alone");
        apply(&mut px, 40, 40, Affine::IDENTITY, board(40, 40), &Finish { exposure: 1.0, contrast: 0.3, ..Default::default() }, 2);
        assert_eq!(&px[0..4], &[0, 0, 0, 0]);
        assert!(px[(20 * 40 + 20) * 4] > 100, "exposure brightens");
    }
}
