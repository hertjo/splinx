//! A tile-based CPU splat renderer.
//!
//! The projected splats are sorted by depth once and binned into 16 × 16 px tiles by their 3σ
//! boxes, so each tile's list is front to back. Each tile composites its list front to back:
//! `C += c · α · T`, `T ← T · (1 − α)` with `α = min(0.99, o · exp(−½ dᵀ Σ'⁻¹ d))`, cut at 3σ
//! (`½ dᵀ Σ'⁻¹ d > 4.5`) and below `α = 1/255`, stopping a pixel once `T < 10⁻⁴`. Tiles render
//! in parallel on native targets (std threads), sequentially on wasm. Pixel `(i, j)` covers
//! `[i, i + 1] × [j, j + 1]` and is sampled at its centre.

use crate::camera::{Camera, View};
use crate::project::{Projected, project};
use crate::{Result, SplatError, Splats};

pub const TILE: usize = 16;
/// The most pixels one render may have.
pub const MAX_PIXELS: u64 = 64 * 1024 * 1024;

/// Somewhere faster to composite splats: an [`Accelerator`] (the GPU, from the `splinx-gpu` crate) the app registers
/// once. [`render`] and [`render_projected`] ask it first; it renders what it can (None: the CPU renders). The
/// weighted renders ([`render_with_weights`], [`footprint_colours`]) stay on the CPU.
pub trait Accelerator: Send + Sync {
    /// `splats` composited front to back as [`render_projected`] does (same cut-offs and output), or None.
    fn composite(&self, splats: &[Projected], width: u32, height: u32, background: Option<[f32; 3]>) -> Option<Image>;
}

static ACCELERATOR: std::sync::OnceLock<Box<dyn Accelerator>> = std::sync::OnceLock::new();

/// Register the accelerator (once; later calls are ignored).
pub fn set_accelerator(a: Box<dyn Accelerator>) {
    let _ = ACCELERATOR.set(a);
}

/// Straight-alpha RGBA8 pixels, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let p = self.rgba.get(i..i + 4)?;
        Some([*p.first()?, *p.get(1)?, *p.get(2)?, *p.get(3)?])
    }
}

/// Run `f` over `0..n` split into contiguous ranges, one per worker thread on native targets (in
/// order); on wasm, one range.
pub fn parallel<R: Send>(n: usize, f: impl Fn(std::ops::Range<usize>) -> R + Sync) -> Vec<R> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let workers = std::thread::available_parallelism().map_or(1, |w| w.get()).clamp(1, 64);
        if workers > 1 && n >= 2 * workers {
            let chunk = n.div_ceil(workers);
            let f = &f;
            return std::thread::scope(|scope| {
                let handles: Vec<_> = (0..workers).map(|w| scope.spawn(move || f(w * chunk..((w + 1) * chunk).min(n)))).collect();
                // A worker that panicked is a bug; its share is redone on this thread rather than lost.
                handles.into_iter().enumerate().map(|(w, h)| h.join().unwrap_or_else(|_| f(w * chunk..((w + 1) * chunk).min(n)))).collect()
            });
        }
    }
    vec![f(0..n)]
}

/// Render `s` through `cam` at `width` × `height` px; `background` (0..1 RGB) fills behind,
/// else the image is transparent where nothing covers it.
pub fn render(s: &Splats, cam: &Camera, width: u32, height: u32, background: Option<[f32; 3]>) -> Result<Image> {
    let view = cam.view(width, height);
    render_projected(&project(s, &view), &view, width, height, background)
}

/// Render already projected splats (any order).
pub fn render_projected(splats: &[Projected], view: &View, width: u32, height: u32, background: Option<[f32; 3]>) -> Result<Image> {
    if width > 0
        && height > 0
        && width as u64 * height as u64 <= MAX_PIXELS
        && let Some(img) = ACCELERATOR.get().and_then(|a| a.composite(splats, width, height, background))
    {
        return Ok(img);
    }
    cpu_projected(splats, view, width, height, background)
}

/// [`render_projected`] on the CPU, whatever accelerator is registered (the reference).
pub fn cpu_projected(splats: &[Projected], view: &View, width: u32, height: u32, background: Option<[f32; 3]>) -> Result<Image> {
    Ok(composite(splats, view, width, height, background, false, None)?.0)
}

/// Render already projected splats and measure each one's contribution to the picture: the sum of
/// `α · T` over the pixels it covers (what it adds to the image's coverage, after occlusion by the
/// splats in front of it). The weights follow `splats`' order.
pub fn render_with_weights(splats: &[Projected], view: &View, width: u32, height: u32, background: Option<[f32; 3]>) -> Result<(Image, Vec<f32>)> {
    let (img, acc) = composite(splats, view, width, height, background, true, None)?;
    Ok((img, acc.iter().map(|a| a[3]).collect()))
}

/// What the picture `image` (a render of `splats` through `view` at its size) shows under each
/// splat: the mean of its pixels' colours weighted by the splat's own `α · T` there. A splat that
/// adds nothing keeps its colour. Used to recolour a few vector splats so that they sum up the many
/// splats they stand in for.
pub fn footprint_colours(splats: &[Projected], view: &View, image: &Image) -> Result<Vec<[f32; 3]>> {
    let (_, acc) = composite(splats, view, image.width, image.height, None, true, Some(image))?;
    Ok(acc
        .iter()
        .zip(splats)
        .map(|(a, p)| if a[3] > 1e-6 { [a[0] / a[3], a[1] / a[3], a[2] / a[3]].map(|c| c.clamp(0.0, 1.0)) } else { p.colour })
        .collect())
}

/// Per splat: `[Σ w·r, Σ w·g, Σ w·b, Σ w]` with `w = α · T` and the colour sampled from a picture.
type Acc = [f32; 4];

#[allow(clippy::too_many_arguments)]
fn composite(
    splats: &[Projected],
    view: &View,
    width: u32,
    height: u32,
    background: Option<[f32; 3]>,
    weigh: bool,
    sample: Option<&Image>,
) -> Result<(Image, Vec<Acc>)> {
    if width == 0 || height == 0 || width as u64 * height as u64 > MAX_PIXELS {
        return Err(SplatError::TooLarge(format!("a {width} × {height} px render (at most {MAX_PIXELS} px)")));
    }
    let _ = view;
    let (w, h) = (width as usize, height as usize);
    let (tw, th) = (w.div_ceil(TILE), h.div_ceil(TILE));
    // Front to back: indices into `splats`.
    let mut order: Vec<u32> = (0..splats.len() as u32).filter(|&i| splats.get(i as usize).is_some_and(|p| p.depth.is_finite())).collect();
    order.sort_unstable_by(|&a, &b| {
        let d = |i: u32| splats.get(i as usize).map_or(0.0, |p| p.depth);
        d(a).total_cmp(&d(b))
    });
    let mut tiles: Vec<Vec<u32>> = vec![Vec::new(); tw * th];
    for &k in &order {
        let Some(p) = splats.get(k as usize) else { continue };
        // The 3σ box: 3 √a across, 3 √c down.
        let (ex, ey) = (3.0 * p.cov[0].max(0.0).sqrt(), 3.0 * p.cov[2].max(0.0).sqrt());
        let span = |c: f32, e: f32, n: usize| -> Option<(usize, usize)> {
            let (lo, hi) = (((c - e) / TILE as f32).floor(), ((c + e) / TILE as f32).floor());
            if !(lo.is_finite() && hi.is_finite()) || hi < 0.0 || lo >= n as f32 {
                return None;
            }
            Some((lo.max(0.0) as usize, (hi as usize).min(n - 1)))
        };
        let (Some((x0, x1)), Some((y0, y1))) = (span(p.mean[0], ex, tw), span(p.mean[1], ey, th)) else { continue };
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if let Some(t) = tiles.get_mut(ty * tw + tx) {
                    t.push(k);
                }
            }
        }
    }
    let bg = background.map(|b| b.map(|c| c.clamp(0.0, 1.0)));
    let rendered = parallel(tiles.len(), |range| {
        let mut weights: Vec<Acc> = if weigh { vec![[0.0; 4]; splats.len()] } else { Vec::new() };
        let px: Vec<(usize, Vec<u8>)> = range
            .map(|t| {
                let (tx, ty) = (t % tw, t / tw);
                let list = tiles.get(t).map(Vec::as_slice).unwrap_or_default();
                (t, shade_tile(splats, list, tx * TILE, ty * TILE, w, h, bg, &mut weights, sample))
            })
            .collect();
        (px, weights)
    });
    let mut rgba = vec![0u8; w * h * 4];
    let mut weights: Vec<Acc> = if weigh { vec![[0.0; 4]; splats.len()] } else { Vec::new() };
    for (tiles_px, part) in rendered {
        for (acc, v) in weights.iter_mut().zip(part) {
            for (a, b) in acc.iter_mut().zip(v) {
                *a += b;
            }
        }
        for (t, px) in tiles_px {
            let (x0, y0) = ((t % tw) * TILE, (t / tw) * TILE);
            let tile_w = TILE.min(w - x0);
            for (row, line) in px.as_chunks::<{ TILE * 4 }>().0.iter().enumerate() {
                let y = y0 + row;
                if y >= h {
                    break;
                }
                let at = (y * w + x0) * 4;
                if let (Some(dst), Some(src)) = (rgba.get_mut(at..at + tile_w * 4), line.get(..tile_w * 4)) {
                    dst.copy_from_slice(src);
                }
            }
        }
    }
    Ok((Image { width, height, rgba }, weights))
}

/// One tile's pixels (TILE × TILE × RGBA8, straight alpha), compositing `list` (indices into
/// `splats`, front to back); adds each splat's `α · T` (and, with `sample`, `α · T` times the
/// sampled picture's colour) to `weights` when it isn't empty.
#[allow(clippy::too_many_arguments)]
fn shade_tile(
    splats: &[Projected],
    list: &[u32],
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    bg: Option<[f32; 3]>,
    weights: &mut [Acc],
    sample: Option<&Image>,
) -> Vec<u8> {
    const N: usize = TILE * TILE;
    let mut t = [1.0f32; N];
    let mut c = [[0.0f32; 3]; N];
    let mut done = [false; N];
    let (tile_w, tile_h) = (TILE.min(w.saturating_sub(x0)), TILE.min(h.saturating_sub(y0)));
    let mut remaining = tile_w * tile_h;
    for &k in list {
        if remaining == 0 {
            break;
        }
        let Some(p) = splats.get(k as usize) else { continue };
        let [ca, cb, cc] = p.conic;
        let mut contribution: Acc = [0.0; 4];
        // Only the pixels inside the splat's 3σ box.
        let (ex, ey) = (3.0 * p.cov[0].max(0.0).sqrt(), 3.0 * p.cov[2].max(0.0).sqrt());
        let lo = |m: f32, e: f32, o: usize| ((m - e - o as f32 - 0.5).floor().max(0.0) as usize).min(TILE);
        let hi = |m: f32, e: f32, o: usize, n: usize| ((m + e - o as f32 - 0.5).ceil().max(-1.0) + 1.0).clamp(0.0, n as f32) as usize;
        let (px0, px1) = (lo(p.mean[0], ex, x0), hi(p.mean[0], ex, x0, tile_w));
        let (py0, py1) = (lo(p.mean[1], ey, y0), hi(p.mean[1], ey, y0, tile_h));
        for py in py0..py1 {
            let dy = (y0 + py) as f32 + 0.5 - p.mean[1];
            for px in px0..px1 {
                let i = py * TILE + px;
                let (Some(ti), Some(di)) = (t.get(i).copied(), done.get(i).copied()) else { continue };
                if di {
                    continue;
                }
                let dx = (x0 + px) as f32 + 0.5 - p.mean[0];
                let power = 0.5 * (ca * dx * dx + cc * dy * dy) + cb * dx * dy;
                if !(0.0..=4.5).contains(&power) {
                    continue;
                }
                let alpha = (p.opacity * (-power).exp()).min(0.99);
                if alpha < 1.0 / 255.0 {
                    continue;
                }
                let wgt = alpha * ti;
                contribution[3] += wgt;
                if let Some(px) = sample.and_then(|img| img.pixel((x0 + px) as u32, (y0 + py) as u32)) {
                    for (acc, v) in contribution.iter_mut().take(3).zip(px) {
                        *acc += wgt * v as f32 / 255.0;
                    }
                }
                if let Some(ci) = c.get_mut(i) {
                    ci[0] += p.colour[0] * wgt;
                    ci[1] += p.colour[1] * wgt;
                    ci[2] += p.colour[2] * wgt;
                }
                let nt = ti * (1.0 - alpha);
                if let Some(s) = t.get_mut(i) {
                    *s = nt;
                }
                if nt < 1e-4
                    && let Some(d) = done.get_mut(i)
                {
                    *d = true;
                    remaining -= 1;
                }
            }
        }
        if let Some(wk) = weights.get_mut(k as usize) {
            for (a, b) in wk.iter_mut().zip(contribution) {
                *a += b;
            }
        }
    }
    let mut out = vec![0u8; N * 4];
    let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (Some(ti), Some(ci)) = (t.get(i), c.get(i)) else { continue };
        let a = 1.0 - ti;
        let rgba = match bg {
            Some(b) => [ci[0] + ti * b[0], ci[1] + ti * b[1], ci[2] + ti * b[2], 1.0],
            None if a > 1e-6 => [ci[0] / a, ci[1] / a, ci[2] / a, a],
            None => [0.0; 4],
        };
        for (o, v) in px.iter_mut().zip(rgba) {
            *o = to8(v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{covariance, sigmoid};

    fn splat(s: &mut Splats, mean: [f32; 3], sigma: f32, colour: [f32; 3], opacity: f32) {
        s.means.push(mean);
        s.covariances.push(covariance([sigma; 3], [1.0, 0.0, 0.0, 0.0]));
        s.colours.push(colour);
        s.opacities.push(opacity);
    }

    #[test]
    fn a_single_splat_is_a_centred_gaussian_blob() {
        let mut s = Splats::default();
        let o = sigmoid(1.0);
        splat(&mut s, [0.0; 3], 0.5, [1.0, 0.0, 0.0], o);
        // Orthographic, 10 units over 100 px: σ = 5 px.
        let cam = Camera { distance: 10.0, orthographic: true, fov_y: 2.0 * (0.5f64).atan().to_degrees(), ..Camera::default() };
        let img = render(&s, &cam, 100, 100, None).unwrap();
        // The peak (pixel centres at 49.5 / 50.5 are 0.5 px off the centre).
        let peak = img.pixel(50, 50).unwrap();
        let sigma2 = 25.0 + crate::project::LOW_PASS as f32;
        let want = o * (-0.25 / sigma2).exp();
        assert!((peak[3] as f32 / 255.0 - want).abs() < 2.0 / 255.0, "{peak:?} vs {want}");
        assert_eq!(&peak[..3], &[255, 0, 0]);
        // Symmetric, falling off as a Gaussian: at 5 px out (1σ, from the pixel centre) …
        let at = |x: u32, y: u32| img.pixel(x, y).unwrap()[3] as f32 / 255.0;
        assert_eq!(at(45, 50), at(54, 50));
        assert_eq!(at(50, 45), at(50, 54));
        let d2 = 4.5f32 * 4.5 + 0.25;
        assert!((at(45, 50) - o * (-0.5 * d2 / sigma2).exp()).abs() < 2.0 / 255.0);
        // … and nothing past 3σ.
        assert_eq!(at(50, 33), 0.0);
        assert_eq!(at(0, 0), 0.0);
    }

    #[test]
    fn nearer_splats_cover_farther_ones() {
        let mut s = Splats::default();
        splat(&mut s, [0.0, 0.0, 2.0], 1.0, [0.0, 0.0, 1.0], 0.99);
        splat(&mut s, [0.0, 0.0, -2.0], 1.0, [1.0, 0.0, 0.0], 0.99);
        let cam = Camera { distance: 10.0, ..Camera::default() };
        let img = render(&s, &cam, 64, 64, Some([1.0; 3])).unwrap();
        let p = img.pixel(32, 32).unwrap();
        assert!(p[0] > 240 && p[2] < 10, "red is nearer: {p:?}");
        // Seen from behind, blue is.
        let back = Camera { azimuth: 180.0, ..cam };
        let p = render(&s, &back, 64, 64, Some([1.0; 3])).unwrap().pixel(32, 32).unwrap();
        assert!(p[2] > 240 && p[0] < 10, "{p:?}");
    }

    #[test]
    fn hidden_splats_weigh_nothing() {
        let mut s = Splats::default();
        splat(&mut s, [0.0, 0.0, -2.0], 1.0, [1.0, 0.0, 0.0], 0.99);
        splat(&mut s, [0.0, 0.0, 2.0], 0.5, [0.0, 0.0, 1.0], 0.99);
        let cam = Camera { distance: 10.0, ..Camera::default() };
        let v = cam.view(64, 64);
        let p = project(&s, &v);
        let (_, w) = render_with_weights(&p, &v, 64, 64, None).unwrap();
        // Hidden behind a near-opaque splat (α is capped at 0.99, so ~1% shows through).
        assert!(w[0] > 100.0 && w[1] < 0.02 * w[0], "{w:?}");
    }

    #[test]
    fn footprint_colours_sum_up_what_shows() {
        // A red splat partly covered by a nearer, smaller blue one: the red one's footprint shows
        // some blue; the blue one's is mostly blue (its faint fringe lets the red through).
        let mut s = Splats::default();
        splat(&mut s, [0.0, 0.0, 1.0], 1.0, [1.0, 0.0, 0.0], 0.99);
        splat(&mut s, [0.4, 0.0, -1.0], 0.4, [0.0, 0.0, 1.0], 0.99);
        let cam = Camera { distance: 10.0, ..Camera::default() };
        let v = cam.view(64, 64);
        let p = project(&s, &v);
        let img = render_projected(&p, &v, 64, 64, None).unwrap();
        let c = footprint_colours(&p, &v, &img).unwrap();
        assert!(c[0][0] > 0.6 && c[0][2] > 0.02 && c[0][2] < 0.4, "{c:?}");
        assert!(c[1][2] > 0.5 && c[1][2] > c[1][0] && c[1][1] == 0.0, "{c:?}");
    }

    #[test]
    fn sizes_are_capped() {
        let s = Splats::default();
        assert!(render(&s, &Camera::default(), 0, 10, None).is_err());
        assert!(render(&s, &Camera::default(), 100_000, 100_000, None).is_err());
        assert_eq!(render(&s, &Camera::default(), 17, 33, None).unwrap().rgba.len(), 17 * 33 * 4);
    }
}
