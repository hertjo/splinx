//! Diamond gradients in the renderer.
//!
//! vello has no diamond gradient, so it is sampled on a grid of cells over the painted box (a cell
//! per device pixel, in power-of-two steps so zooming reuses the grid, at most [`MAX_CELLS`] along
//! the longer side) and drawn as an image paint (bilinear, edges padded) that the fill or stroke
//! being painted clips. Grids are cached by the gradient's content, so panning and redraws don't
//! resample them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use splinx_color::GradientPaint;
use splinx_color::freeform::painted_box;
use splinx_geom::{Affine, Rect};
use vello_cpu::peniko::{Extend, ImageQuality, ImageSampler};
use vello_cpu::{Pixmap, RenderContext};

use crate::ink::Ink;

/// Fewest and most cells along the painted box's longer side.
const MIN_CELLS: f64 = 16.0;
pub(crate) const MAX_CELLS: f64 = 1024.0;
/// Grids kept before the cache starts over (at most 4 MiB each).
const MAX_GRIDS: usize = 24;

thread_local! {
    static GRIDS: RefCell<HashMap<u64, Arc<Pixmap>>> = RefCell::new(HashMap::new());
}

/// The grid (columns, rows) a diamond on box `b` is sampled on when the box's longer side spans
/// `device` pixels.
fn grid_size(b: Rect, device: f64) -> (u16, u16) {
    let side = b.width().max(b.height());
    let cells = 2f64.powf(device.max(1.0).log2().ceil()).clamp(MIN_CELLS, MAX_CELLS);
    let along = |len: f64| (cells * len / side).ceil().clamp(2.0, MAX_CELLS) as u16;
    (along(b.width()), along(b.height()))
}

/// Cache key of `g` on box `b` sampled at `cols` × `rows`, painted with `ink` (and the active
/// colour settings).
fn key(g: &GradientPaint, b: Rect, cols: u16, rows: u16, ink: Ink) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let gr = &g.gradient;
    (gr.method, gr.painted_spread()).hash(&mut h);
    for s in &gr.stops {
        (s.offset.to_bits(), s.opacity.to_bits(), s.midpoint.to_bits()).hash(&mut h);
        crate::freeform::hash_color(&s.color, &mut h);
    }
    let geom = g.resolve(b);
    (geom.start.x.to_bits(), geom.start.y.to_bits(), geom.end.x.to_bits(), geom.end.y.to_bits(), geom.aspect.to_bits()).hash(&mut h);
    (b.x0.to_bits(), b.y0.to_bits(), b.x1.to_bits(), b.y1.to_bits(), cols, rows).hash(&mut h);
    (Arc::as_ptr(&splinx_color::cms::active()) as usize, ink).hash(&mut h);
    h.finish()
}

/// Sample `g` placed on `b` at the centres of a `cols` × `rows` grid over `b` (premultiplied,
/// colours as `ink` paints them).
fn rasterize(g: &GradientPaint, b: Rect, cols: u16, rows: u16, ink: Ink) -> Pixmap {
    let data = g
        .pixels(b, b, cols, rows, &|c| ink.rgb(c))
        .map(|[r, gr, bl, a]| {
            let pm = |v: u8| ((u16::from(v) * u16::from(a) + 127) / 255) as u8;
            vello_cpu::color::PremulRgba8 { r: pm(r), g: pm(gr), b: pm(bl), a }
        })
        .collect();
    Pixmap::from_parts(data, cols, rows)
}

/// Set diamond gradient `g` on box `bounds` (in the paint's space, which the context's current
/// transform maps to pixels) as the context paint. Returns false for an empty box.
pub(crate) fn set_diamond_paint(ctx: &mut RenderContext, g: &GradientPaint, bounds: Rect, ink: Ink) -> bool {
    let Some(b) = painted_box(bounds) else { return false };
    let device = b.width().max(b.height()) * ctx.transform().determinant().abs().sqrt();
    if !device.is_finite() {
        return false;
    }
    let (cols, rows) = grid_size(b, device);
    let k = key(g, b, cols, rows, ink);
    let pm = GRIDS.with(|c| c.borrow().get(&k).cloned()).unwrap_or_else(|| {
        let pm = Arc::new(rasterize(g, b, cols, rows, ink));
        GRIDS.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= MAX_GRIDS {
                c.clear();
            }
            c.insert(k, pm.clone());
        });
        pm
    });
    let sampler = ImageSampler { x_extend: Extend::Pad, y_extend: Extend::Pad, quality: ImageQuality::Medium, alpha: 1.0 };
    ctx.set_paint(vello_cpu::Image { image: vello_cpu::ImageSource::Pixmap(pm), sampler });
    ctx.set_paint_transform(
        Affine::translate(b.origin().to_vec2()) * Affine::scale_non_uniform(b.width() / f64::from(cols), b.height() / f64::from(rows)),
    );
    true
}
