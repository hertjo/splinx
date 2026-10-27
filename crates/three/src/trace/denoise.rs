//! Denoising a film with few samples: the edge-avoiding À-trous wavelet filter (Dammertz et al., "Edge-Avoiding
//! À-Trous Wavelet Transform for fast Global Illumination Filtering", 2010). The light is divided by the surface's
//! colour first, so the filter smooths the lighting and not the textures, and multiplied back after. Five passes of
//! a 5 × 5 B3-spline kernel with holes (steps 1, 2, 4, 8, 16) reach 61 pixels across; each tap is weighed down
//! where the normal, the colour, the distance or the lighting differ, so edges stay sharp. The filtered image is
//! blended with the plain average by 1 / (1 + samples / 64): strong at first, faint once the render has converged.
//!
//! Then the colour alone is smoothed ([`chroma`]): each pixel's departure from grey (its colour minus its
//! luminance) is averaged with its neighbours' on the same surface, its brightness left as it is. Paths that split
//! into one colour at dispersive glass leave red, green and blue grains that average to white only slowly; the eye
//! barely sees colour blurred over a few pixels (as photo denoisers smooth colour noise more than brightness), so
//! the grains go while every edge and highlight stays sharp. Differences of colour larger than the noise to expect
//! (a rainbow's bands) are kept.

use super::film::Film;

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
    let plain: Vec<[f32; 4]> = film.sum.iter().map(|p| p.light.map(|v| v / n)).collect();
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

/// Passes of the colour filter (steps 1, 2, 4: 15 pixels across).
const CHROMA_PASSES: u32 = 3;

/// `img` (linear, premultiplied) with its colour noise smoothed: each pixel's chroma (colour − luminance) averaged
/// over its neighbours on the same surface (normal, colour and distance alike), weighed down where the chroma
/// differs by more than the image's own colour noise; its luminance and coverage kept.
fn chroma(img: Vec<[f32; 4]>, g: &Guides) -> Vec<[f32; 4]> {
    let (w, h) = (g.w, g.h);
    let lum = |c: &[f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let luma: Vec<f32> = img.iter().map(lum).collect();
    let mut cur: Vec<[f32; 3]> = img.iter().zip(&luma).map(|(c, y)| [c[0] - y, c[1] - y, c[2] - y]).collect();
    // the colour noise there is, measured: the median chroma difference between neighbouring pixels of one surface
    // (relative to their brightness), so real colour edges, being few, don't count
    let mut diffs: Vec<f32> = (0..w * h)
        .step_by(3)
        .filter_map(|i| {
            let j = i + 1;
            (i % w + 1 < w && g.cover[i] > 0.0 && g.cover[j] > 0.0 && (g.depth[i] - g.depth[j]).abs() < 4.0 * g.px).then(|| {
                let d = (0..3).map(|k| (cur[i][k] - cur[j][k]).powi(2)).sum::<f32>().sqrt();
                d / (luma[i].abs() + 0.05)
            })
        })
        .collect();
    if diffs.len() < 16 {
        return img;
    }
    let mid = diffs.len() / 2;
    let noise = *diffs.select_nth_unstable_by(mid, f32::total_cmp).1;
    if noise < 1e-4 {
        return img;
    }
    let mut sigma = 2.5 * noise;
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
                let scale = luma[i].abs() + 0.05;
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
                        let ec = (0..3).map(|k| (cp[k] - src[j][k]).powi(2)).sum::<f32>() / (sigma * sigma * scale * scale + 1e-8);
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
        sigma *= 0.7;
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
