//! Background removal for photographed or scanned drawings (whiteboards, paper sketches).
//!
//! Uneven lighting, glare and paper tone make the background of a photo many shades of grey, so a
//! tracer turns it into large blotchy shapes. The background is estimated on a coarse grid: in
//! every cell the colour of a bright percentile of the pixels (ink covers only a small part of a
//! cell, so this is the board or paper there), smoothed over the neighbouring cells and
//! interpolated bilinearly. Dividing each pixel by its local background (a flat-field correction)
//! makes the background uniformly white and keeps the ink's hue; pixels that end up almost white
//! become pure white so `ignoreWhite` drops them.

use crate::Raster;

/// Grid cells along the longer side.
const CELLS: usize = 32;
/// After correction, pixels whose darkest channel is at least this are background (white).
const WHITE_POINT: f64 = 215.0;

fn luma(p: &[u8]) -> u32 {
    (p.first().copied().unwrap_or(0) as u32 * 299 + p.get(1).copied().unwrap_or(0) as u32 * 587 + p.get(2).copied().unwrap_or(0) as u32 * 114) / 1000
}

/// `img` with its background flattened to white (transparent pixels are kept as they are).
pub(crate) fn remove(img: &Raster) -> Raster {
    let (w, h) = (img.width as usize, img.height as usize);
    if w == 0 || h == 0 || img.rgba.len() != w * h * 4 {
        return img.clone();
    }
    let cell = (w.max(h).div_ceil(CELLS)).max(4);
    let (gw, gh) = (w.div_ceil(cell), h.div_ceil(cell));
    // Background colour per cell: mean colour of the pixels at or above the 80th luminance
    // percentile.
    let mut grid = vec![[255.0f64; 3]; gw * gh];
    let mut have = vec![false; gw * gh];
    let mut px: Vec<(u32, usize)> = Vec::with_capacity(cell * cell);
    for gy in 0..gh {
        for gx in 0..gw {
            px.clear();
            for y in gy * cell..((gy + 1) * cell).min(h) {
                for x in gx * cell..((gx + 1) * cell).min(w) {
                    let i = (y * w + x) * 4;
                    let Some(p) = img.rgba.get(i..i + 4) else { continue };
                    if p[3] >= 128 {
                        px.push((luma(p), i));
                    }
                }
            }
            if px.is_empty() {
                continue;
            }
            px.sort_unstable();
            let from = px.len() * 4 / 5;
            let top = px.get(from..).unwrap_or(&[]);
            let mut s = [0.0f64; 3];
            for &(_, i) in top {
                for (k, a) in s.iter_mut().enumerate() {
                    *a += img.rgba.get(i + k).copied().unwrap_or(0) as f64;
                }
            }
            let n = top.len().max(1) as f64;
            grid[gy * gw + gx] = s.map(|v| v / n);
            have[gy * gw + gx] = true;
        }
    }
    // Smooth: per cell the brightest of the 3×3 neighbourhood's median-ish estimate (the mean of
    // the neighbours that are within reach of the brightest), which overrides cells full of ink.
    let mut smooth = grid.clone();
    for gy in 0..gh {
        for gx in 0..gw {
            let mut v: Vec<[f64; 3]> = Vec::with_capacity(9);
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (x, y) = (gx as i64 + dx, gy as i64 + dy);
                    if x < 0 || y < 0 || x >= gw as i64 || y >= gh as i64 {
                        continue;
                    }
                    let j = y as usize * gw + x as usize;
                    if have[j] {
                        v.push(grid[j]);
                    }
                }
            }
            v.sort_by(|a, b| (b[0] + b[1] + b[2]).total_cmp(&(a[0] + a[1] + a[2])));
            let take = v.len().div_ceil(2).max(1);
            let part = v.get(..take.min(v.len())).unwrap_or(&[]);
            if !part.is_empty() {
                let mut s = [0.0; 3];
                for c in part {
                    for k in 0..3 {
                        s[k] += c[k];
                    }
                }
                smooth[gy * gw + gx] = s.map(|t| t / part.len() as f64);
            }
        }
    }
    let at = |x: usize, y: usize| smooth.get(y.min(gh - 1) * gw + x.min(gw - 1)).copied().unwrap_or([255.0; 3]);
    let mut out = img.rgba.clone();
    for y in 0..h {
        let fy = ((y as f64 + 0.5) / cell as f64 - 0.5).max(0.0);
        let (y0, ty) = (fy.floor() as usize, fy.fract());
        for x in 0..w {
            let i = (y * w + x) * 4;
            let Some(p) = out.get_mut(i..i + 4) else { continue };
            if p[3] < 128 {
                continue;
            }
            let fx = ((x as f64 + 0.5) / cell as f64 - 0.5).max(0.0);
            let (x0, tx) = (fx.floor() as usize, fx.fract());
            let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
            let mut q = [0.0f64; 3];
            for k in 0..3 {
                let bg = (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty;
                q[k] = (p[k] as f64 * 255.0 / bg.max(16.0)).min(255.0);
            }
            if q.iter().copied().fold(f64::INFINITY, f64::min) >= WHITE_POINT {
                q = [255.0; 3];
            }
            for k in 0..3 {
                p[k] = q[k].round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Raster { width: img.width, height: img.height, rgba: out }
}
