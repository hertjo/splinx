//! A blur whose radius changes across the picture: depth of field along a member reaching through depth
//! ([`effects::RasterFx::DepthBlur`]).
//!
//! The content is drawn once into premultiplied pixels and blurred at a few radii
//! $\sigma_0 < \dots < \sigma_{L-1}$ spanning the radii it needs ([`blur_levels`]). Each pixel $p$ takes the
//! hat-weighted (linear B-spline) mix of the two levels around its own radius $\sigma(p)$:
//! $\mathrm{out}(p) = \sum_i w_i(\sigma(p))\,I_i(p)$ with $\sum_i w_i = 1$. A weighted sum of premultiplied pictures
//! keeps colour and coverage together: the blur grows without seams, and no part is drawn twice, so the see-through
//! edges are as light as one blur's. Where $\sigma(p)$ is 0 the level is the content itself, pixel for pixel.

use std::sync::Arc;

use splinx_geom::{Affine, Rect};
use vello_cpu::RenderContext;
use vello_cpu::color::PremulRgba8;

use crate::effects::{RadiusField, blur_levels, level_weight};
use crate::fx::blur_plane;
use crate::{Frame, Renderer};

/// The largest picture (pixels) blurred this way; larger ones fall back to one radius.
const MAX_PIXELS: f64 = 16.0e6;

/// `src` (premultiplied, `w` × `h`) blurred at each pixel by its own Gaussian σ (pixels), `sigma[y·w + x]`.
pub(crate) fn blur_varying(src: &[PremulRgba8], w: usize, h: usize, sigma: &[f32]) -> Vec<PremulRgba8> {
    let (lo, hi) = sigma.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), s| (a.min(*s), b.max(*s)));
    if w == 0 || h == 0 || !lo.is_finite() {
        return src.to_vec();
    }
    let lv = blur_levels(lo as f64, hi as f64);
    let planes: [Vec<f32>; 4] = std::array::from_fn(|c| {
        src.iter()
            .map(|p| match c {
                0 => p.r,
                1 => p.g,
                2 => p.b,
                _ => p.a,
            } as f32)
            .collect()
    });
    let mut acc: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; w * h]);
    let mut wk = vec![0.0f32; w * h];
    for (k, rho) in lv.iter().enumerate() {
        // the pixels this level weighs in on, and the box around them (with the blur's reach) it is blurred over
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..h {
            for x in 0..w {
                let v = level_weight(&lv, k, sigma[y * w + x] as f64) as f32;
                wk[y * w + x] = v;
                if v > 0.0 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                }
            }
        }
        if x1 <= x0 {
            continue;
        }
        let reach = (3.0 * rho).ceil() as usize + 2;
        let (bx0, by0, bx1, by1) = (x0.saturating_sub(reach), y0.saturating_sub(reach), (x1 + reach).min(w), (y1 + reach).min(h));
        let (bw, bh) = (bx1 - bx0, by1 - by0);
        let crop = |p: &Vec<f32>| -> Vec<f32> { (by0..by1).flat_map(|y| p[y * w + bx0..y * w + bx1].iter().copied()).collect() };
        let mut level: [Vec<f32>; 4] = std::array::from_fn(|c| crop(&planes[c]));
        blur_channels(&mut level, bw, bh, *rho);
        for (a, l) in acc.iter_mut().zip(&level) {
            for y in y0..y1 {
                let (row, lrow) = (y * w, (y - by0) * bw);
                for x in x0..x1 {
                    let v = wk[row + x];
                    if v > 0.0 {
                        a[row + x] += v * l[lrow + x - bx0];
                    }
                }
            }
        }
    }
    (0..w * h)
        .map(|i| {
            let a = acc[3][i].round().clamp(0.0, 255.0);
            let c = |v: f32| v.round().clamp(0.0, a) as u8;
            PremulRgba8 { r: c(acc[0][i]), g: c(acc[1][i]), b: c(acc[2][i]), a: a as u8 }
        })
        .collect()
}

/// Blur the four planes by σ `rho` (pixels), side by side where threads are available.
fn blur_channels(planes: &mut [Vec<f32>; 4], w: usize, h: usize, rho: f64) {
    #[cfg(not(target_arch = "wasm32"))]
    if w * h >= 16_384 {
        std::thread::scope(|s| {
            for p in planes.iter_mut() {
                s.spawn(move || blur_plane(p, w, h, rho));
            }
        });
        return;
    }
    for p in planes.iter_mut() {
        blur_plane(p, w, h, rho);
    }
}

impl Renderer {
    /// Paint `paint`'s content blurred by `field` (plus a uniform `extra` radius, pt) as one picture: drawn offscreen,
    /// blurred by [`blur_varying`] and placed back on whole pixels. False when the picture would be too large (the
    /// caller falls back to one radius).
    pub(crate) fn draw_depth_blurred(
        &mut self,
        ctx: &mut RenderContext,
        f: &Frame,
        reach: Rect,
        field: &RadiusField,
        extra: f64,
        paint: &mut dyn FnMut(&mut Self, &mut RenderContext, &Frame),
    ) -> bool {
        let spread = (field.max + extra) * 1.5 / f.px + 2.0;
        let screen = Rect::new(0.0, 0.0, ctx.width() as f64, ctx.height() as f64).inflate(spread, spread);
        let r = f.view.transform_rect_bbox(reach).inflate(spread, spread).intersect(screen);
        let (x0, y0) = (r.x0.floor(), r.y0.floor());
        let (w, h) = (r.x1.ceil() - x0, r.y1.ceil() - y0);
        if w < 1.0 || h < 1.0 {
            return true;
        }
        if w > u16::MAX as f64 || h > u16::MAX as f64 || w * h > MAX_PIXELS {
            return false;
        }
        let (w, h) = (w as u16, h as u16);
        let crop = Frame { mt: false, view: Affine::translate((-x0, -y0)) * f.view, ..*f };
        let mut off = f.offscreen_context(w, h);
        self.inside_layer(|r| paint(r, &mut off, &crop));
        off.flush();
        let mut pm = vello_cpu::Pixmap::new(w, h);
        off.render(&mut pm, &mut self.resources);
        // σ at each pixel's centre: the field is linear in the page point before its absolute value and clamp
        let back = crop.view.inverse();
        let signed = |x: f64, y: f64| {
            let q = back * splinx_geom::Point::new(x, y);
            field.signed([q.x, q.y])
        };
        let s0 = signed(0.5, 0.5);
        let (sx, sy) = (signed(1.5, 0.5) - s0, signed(0.5, 1.5) - s0);
        let (wu, hu) = (w as usize, h as usize);
        let k = 1.0 / (2.0 * f.px);
        let sigma: Vec<f32> = (0..wu * hu)
            .map(|i| {
                let (x, y) = ((i % wu) as f64, (i / wu) as f64);
                let r = (s0 + sx * x + sy * y).abs();
                let r = if r.is_finite() { r.clamp(field.min, field.max) } else { field.max };
                ((r + extra) * k) as f32
            })
            .collect();
        let out = blur_varying(pm.data(), wu, hu, &sigma);
        pm.data_mut().copy_from_slice(&out);
        crate::group::draw_pixmap(ctx, Arc::new(pm), (x0, y0));
        true
    }
}
