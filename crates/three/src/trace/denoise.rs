//! Denoising a film with few samples: the edge-avoiding À-trous wavelet filter (Dammertz et al., "Edge-Avoiding
//! À-Trous Wavelet Transform for fast Global Illumination Filtering", 2010). The light is divided by the surface's
//! colour first, so the filter smooths the lighting and not the textures, and multiplied back after. Five passes of
//! a 5 × 5 B3-spline kernel with holes (steps 1, 2, 4, 8, 16) reach 61 pixels across; each tap is weighed down
//! where the normal, the colour, the distance or the lighting differ, so edges stay sharp. The filtered image is
//! blended with the plain average by 1 / (1 + samples / 64): strong at first, faint once the render has converged.
//!
//! Before that, fireflies go ([`fireflies`]): a pixel far brighter than its neighbours on its surface typically are (a rare path
//! that found a softbox or the sun through a bounce) is brought down to a few times that. The edge
//! weights would otherwise keep it as it is (it differs from all its neighbours), a white dot the filter can't
//! touch. How far above its neighbours a pixel may be grows with the samples, so a converged render keeps every
//! highlight.
//!
//! Then the colour alone is smoothed ([`chroma`]): each pixel's departure from grey (its colour minus its
//! luminance) is averaged with its neighbours' on the same surface, its brightness left as it is. Paths that split
//! into one colour at dispersive glass leave red, green and blue grains that average to white only slowly; the eye
//! barely sees colour blurred over a few pixels (as photo denoisers smooth colour noise more than brightness), so
//! the grains go while every edge and highlight stays sharp. Differences of colour larger than the noise to expect
//! (a rainbow's bands) are kept.

use super::film::Film;

/// Bring each pixel brighter than `1.5 + samples / 16` times what its neighbours on the same surface (normals within
/// about 25°) typically show (their median) down to that, in the lighting and in the plain average alike.
fn fireflies(light: &mut [[f32; 3]], plain: &mut [[f32; 4]], cover: &[f32], normal: &[[f32; 3]], w: usize, h: usize, n: f32) {
    let lum = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let limit = 1.5 + n / 16.0;
    let scale: Vec<f32> = (0..w * h)
        .map(|i| {
            if cover[i] <= 0.0 {
                return 1.0;
            }
            let (x, y) = (i % w, i / w);
            let np = normal[i];
            let mut around = [0.0f32; 8];
            let mut k = 0;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let (xx, yy) = (x as isize + dx, y as isize + dy);
                    if (dx == 0 && dy == 0) || xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize {
                        continue;
                    }
                    let j = yy as usize * w + xx as usize;
                    let nq = normal[j];
                    if cover[j] <= 0.0 || np[0] * nq[0] + np[1] * nq[1] + np[2] * nq[2] < 0.9 {
                        continue;
                    }
                    around[k] = lum(&light[j]);
                    k += 1;
                }
            }
            // too few neighbours on its surface (a thin edge, a speck of glint): left as it is
            if k < 3 {
                return 1.0;
            }
            let near = &mut around[..k];
            near.sort_unstable_by(f32::total_cmp);
            let typical = near[k / 2];
            let l = lum(&light[i]);
            if l <= limit * typical + 0.02 { 1.0 } else { (limit * typical + 0.02) / l }
        })
        .collect();
    for ((l, p), s) in light.iter_mut().zip(plain.iter_mut()).zip(&scale) {
        if *s < 1.0 {
            *l = l.map(|v| v * s);
            for v in &mut p[..3] {
                *v *= s;
            }
        }
    }
}

/// The B3-spline kernel's weights.
const KERNEL: [f32; 5] = [1.0 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];
const PASSES: u32 = 5;

/// The film's averaged light and coverage (linear, premultiplied), denoised.
pub(crate) fn denoised(film: &Film) -> Vec<[f32; 4]> {
    let (w, h) = (film.region.w as usize, film.region.h as usize);
    let n = film.samples.max(1) as f32;
    // per pixel: coverage, the lighting (light ÷ colour, unpremultiplied), the colour, normal and distance
    let mut cover = Vec::with_capacity(w * h);
    let mut light: Vec<[f32; 3]> = Vec::with_capacity(w * h);
    let mut albedo: Vec<[f32; 3]> = Vec::with_capacity(w * h);
    let mut normal: Vec<[f32; 3]> = Vec::with_capacity(w * h);
    let mut depth: Vec<f32> = Vec::with_capacity(w * h);
    for p in &film.sum {
        let a = p.light[3] / n;
        let hits = p.hits.max(1.0);
        let alb = p.albedo.map(|v| v / hits);
        cover.push(a);
        albedo.push(alb);
        normal.push(p.normal.map(|v| v / hits));
        depth.push(p.depth / hits);
        light.push([0, 1, 2].map(|k| if a > 0.0 { p.light[k] / n / a / alb[k].max(0.02) } else { 0.0 }));
    }
    let mut plain: Vec<[f32; 4]> = film.sum.iter().map(|p| p.light.map(|v| v / n)).collect();
    if w >= 3 && h >= 3 {
        fireflies(&mut light, &mut plain, &cover, &normal, w, h, n);
    }
    let mix = 1.0 / (1.0 + n / 64.0);
    if w < 3 || h < 3 {
        return plain;
    }
    let guides = Guides { w, h, cover: &cover, albedo: &albedo, normal: &normal, depth: &depth, px: film.region.px as f32 };
    if mix < 0.02 {
        return chroma(plain, &guides);
    }
    // how far apart distances may be and still count as one surface: a few pixels' worth of the scene
    let px = film.region.px as f32;
    let lum = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    // the noise to expect in the lighting: falls as the square root of the samples
    let mut sigma_l = 0.8 / n.sqrt();
    let mut cur = light;
    for pass in 0..PASSES {
        let step = 1usize << pass;
        let mut next = cur.clone();
        let filter_row = |y: usize, out: &mut [[f32; 3]]| {
            for (x, cell) in out.iter_mut().enumerate() {
                let i = y * w + x;
                if cover[i] <= 0.0 {
                    continue;
                }
                let (lp, ap, np, zp) = (lum(&cur[i]), albedo[i], normal[i], depth[i]);
                let (mut sum, mut total) = ([0.0f32; 3], 0.0f32);
                for (dy, ky) in KERNEL.iter().enumerate() {
                    let yy = y as isize + (dy as isize - 2) * step as isize;
                    if yy < 0 || yy >= h as isize {
                        continue;
                    }
                    for (dx, kx) in KERNEL.iter().enumerate() {
                        let xx = x as isize + (dx as isize - 2) * step as isize;
                        if xx < 0 || xx >= w as isize {
                            continue;
                        }
                        let j = yy as usize * w + xx as usize;
                        if cover[j] <= 0.0 {
                            continue;
                        }
                        let nq = normal[j];
                        let wn = (np[0] * nq[0] + np[1] * nq[1] + np[2] * nq[2]).max(0.0).powi(32);
                        if wn < 1e-4 {
                            continue;
                        }
                        // the distance, colour and lighting weights in one exponential
                        let ez = (zp - depth[j]).abs() / (4.0 * px * step as f32 + 1e-6);
                        let ea = [0, 1, 2].iter().map(|&k| (ap[k] - albedo[j][k]).powi(2)).sum::<f32>() / 0.02;
                        let dl = lp - lum(&cur[j]);
                        let el = (dl * dl) / (sigma_l * sigma_l * (lp + 0.05) + 1e-6);
                        let e = ez + ea + el;
                        if e > 12.0 {
                            continue;
                        }
                        let wgt = ky * kx * wn * (-e).exp();
                        for k in 0..3 {
                            sum[k] += cur[j][k] * wgt;
                        }
                        total += wgt;
                    }
                }
                if total > 0.0 {
                    *cell = sum.map(|v| v / total);
                }
            }
        };
        rows_in_parallel(&mut next, w, &filter_row);
        cur = next;
        sigma_l *= 0.5;
    }
    // the lighting times the colour again, premultiplied, blended with the plain average
    let out = (0..w * h)
        .map(|i| {
            let a = cover[i];
            if a <= 0.0 {
                return plain[i];
            }
            let f = [0, 1, 2].map(|k| cur[i][k] * albedo[i][k].max(0.02) * a);
            [0, 1, 2, 3].map(|k| if k == 3 { plain[i][3] } else { f[k] * mix + plain[i][k] * (1.0 - mix) })
        })
        .collect();
    chroma(out, &guides)
}

/// What the filters read per pixel besides the light: coverage, surface colour, normal and distance.
struct Guides<'a> {
    w: usize,
    h: usize,
    cover: &'a [f32],
    albedo: &'a [[f32; 3]],
    normal: &'a [[f32; 3]],
    depth: &'a [f32],
    px: f32,
}

/// Passes of the colour filter (steps 1 and 2: 7 pixels across, short enough to keep a rainbow's bands).
const CHROMA_PASSES: u32 = 2;

/// `img` (linear, premultiplied) with its colour noise smoothed: each pixel's chroma (colour − luminance) averaged
/// over its neighbours on the same surface (normal, colour and distance alike), weighed down where the chroma
/// differs by more than the image's own colour noise; its luminance and coverage kept.
fn chroma(img: Vec<[f32; 4]>, g: &Guides) -> Vec<[f32; 4]> {
    let (w, h) = (g.w, g.h);
    let lum = |c: &[f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let luma: Vec<f32> = img.iter().map(lum).collect();
    let mut cur: Vec<[f32; 3]> = img.iter().zip(&luma).map(|(c, y)| [c[0] - y, c[1] - y, c[2] - y]).collect();
    // the colour noise there is, measured: per pixel, the chroma difference to its right and lower neighbours on the
    // same surface (relative to brightness), averaged over the 5 × 5 pixels round it, so a glass full of colour
    // grains gets a high threshold and a clean wall a low one; never below the image's median, so a real colour edge
    // on a clean surface stays
    let same = |i: usize, j: usize| g.cover[i] > 0.0 && g.cover[j] > 0.0 && (g.depth[i] - g.depth[j]).abs() < 4.0 * g.px;
    let rel = |i: usize, j: usize| (0..3).map(|k| (cur[i][k] - cur[j][k]).powi(2)).sum::<f32>().sqrt() / (luma[i].abs() + 0.05);
    let raw: Vec<Option<f32>> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let mut ds = vec![];
            if x + 1 < w && same(i, i + 1) {
                ds.push(rel(i, i + 1));
            }
            if y + 1 < h && same(i, i + w) {
                ds.push(rel(i, i + w));
            }
            (!ds.is_empty()).then(|| ds.iter().sum::<f32>() / ds.len() as f32)
        })
        .collect();
    let mut all: Vec<f32> = raw.iter().flatten().copied().collect();
    if all.len() < 16 {
        return img;
    }
    let mid = all.len() / 2;
    let floor = *all.select_nth_unstable_by(mid, f32::total_cmp).1;
    let local: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            let (mut sum, mut count) = (0.0f32, 0.0f32);
            for yy in (y - 2).max(0)..(y + 3).min(h as isize) {
                for xx in (x - 2).max(0)..(x + 3).min(w as isize) {
                    if let Some(d) = raw[yy as usize * w + xx as usize] {
                        sum += d;
                        count += 1.0;
                    }
                }
            }
            2.5 * (if count > 0.0 { sum / count } else { 0.0 }).max(floor).max(1e-4)
        })
        .collect();
    let mut shrink = 1.0f32;
    for pass in 0..CHROMA_PASSES {
        let step = 1isize << pass;
        let mut next = cur.clone();
        let src = &cur;
        let filter_row = |y: usize, out: &mut [[f32; 3]]| {
            for (x, cell) in out.iter_mut().enumerate() {
                let i = y * w + x;
                if g.cover[i] <= 0.0 {
                    continue;
                }
                let (np, ap, zp, cp) = (g.normal[i], g.albedo[i], g.depth[i], src[i]);
                let scale = (luma[i].abs() + 0.05) * local[i] * shrink;
                let (mut sum, mut total) = ([0.0f32; 3], 0.0f32);
                for (dy, ky) in KERNEL.iter().enumerate() {
                    let yy = y as isize + (dy as isize - 2) * step;
                    if yy < 0 || yy >= h as isize {
                        continue;
                    }
                    for (dx, kx) in KERNEL.iter().enumerate() {
                        let xx = x as isize + (dx as isize - 2) * step;
                        if xx < 0 || xx >= w as isize {
                            continue;
                        }
                        let j = yy as usize * w + xx as usize;
                        if g.cover[j] <= 0.0 {
                            continue;
                        }
                        let nq = g.normal[j];
                        let wn = (np[0] * nq[0] + np[1] * nq[1] + np[2] * nq[2]).max(0.0).powi(32);
                        if wn < 1e-4 {
                            continue;
                        }
                        let ez = (zp - g.depth[j]).abs() / (4.0 * g.px * step as f32 + 1e-6);
                        let ea = (0..3).map(|k| (ap[k] - g.albedo[j][k]).powi(2)).sum::<f32>() / 0.02;
                        let ec = (0..3).map(|k| (cp[k] - src[j][k]).powi(2)).sum::<f32>() / (scale * scale + 1e-8);
                        let e = ez + ea + ec;
                        if e > 12.0 {
                            continue;
                        }
                        let wgt = ky * kx * wn * (-e).exp();
                        for k in 0..3 {
                            sum[k] += src[j][k] * wgt;
                        }
                        total += wgt;
                    }
                }
                if total > 0.0 {
                    *cell = sum.map(|v| v / total);
                }
            }
        };
        rows_in_parallel(&mut next, w, &filter_row);
        cur = next;
        shrink *= 0.7;
    }
    img.iter().zip(&luma).zip(&cur).map(|((c, y), d)| if c[3] <= 0.0 && *y <= 0.0 { *c } else { [y + d[0], y + d[1], y + d[2], c[3]] }).collect()
}

/// `f(y, row)` for every row of `img` (`w` wide), the rows shared among the machine's threads.
fn rows_in_parallel(img: &mut [[f32; 3]], w: usize, f: &(dyn Fn(usize, &mut [[f32; 3]]) + Sync)) {
    let rows: Vec<(usize, &mut [[f32; 3]])> = img.chunks_mut(w).enumerate().collect();
    let threads = if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) };
    if threads <= 1 {
        for (y, out) in rows {
            f(y, out);
        }
        return;
    }
    let queue = std::sync::Mutex::new(rows);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(64) {
            scope.spawn(|| {
                loop {
                    let job = queue.lock().ok().and_then(|mut q| q.pop());
                    let Some((y, out)) = job else { break };
                    f(y, out);
                }
            });
        }
    });
}
