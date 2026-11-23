//! SVG filters (`svg.filter` effects) in the renderer.
//!
//! The object's content is drawn offscreen on a pixel grid aligned with the document (one grid
//! pixel is one output pixel, or coarser when the region would exceed [`MAX_PIXELS`]), the
//! filter's primitives run on it ([`run`]), and the result is drawn back with the view's
//! transform. Results are cached per object, effect and zoom: panning, and redrawing an unchanged
//! object, reuse the pixels; the filter runs again only when the object, its effect or the zoom
//! changes, or the view moves past the part computed. A filter whose pixels depend only on their
//! neighbourhood is computed for the visible part of its region (plus room to pan); one with
//! `feTile` for the whole region.

pub(crate) mod noise;
pub(crate) mod run;

use std::sync::Arc;

use splinx_doc::Node;
use splinx_effects::SvgFilterFx;
use splinx_geom::{Affine, Rect};
use vello_cpu::{Pixmap, RenderContext, peniko};

use crate::{Frame, Renderer};
use run::{Img, Space};

/// Most pixels one filter computes on; past it the grid gets coarser.
pub(crate) const MAX_PIXELS: f64 = 4.0e6;

/// Most bytes of cached filter results a renderer keeps between frames.
const MAX_CACHED_BYTES: usize = 256 << 20;

/// A filter result: the pixels over `covered` (document), for `node` seen at view scale `linear`.
pub(crate) struct FilterEntry {
    node: Node,
    linear: [u64; 4],
    /// The grid: its top-left corner (document) and pixel size (document units).
    corner: (f64, f64),
    px: f64,
    /// Where the pixels are right (the grid minus the margin a cropped filter can't see past).
    covered: Rect,
    image: Arc<Pixmap>,
    pub(crate) stamp: u64,
}

impl FilterEntry {
    pub(crate) fn bytes(&self) -> usize {
        self.image.width() as usize * self.image.height() as usize * 4
    }
}

/// Drop cached results not drawn for a few frames when they take more than their share.
pub(crate) fn evict(cache: &mut crate::PtrMap<(usize, usize, crate::ink::Ink), FilterEntry>, now: u64) {
    let total: usize = cache.values().map(FilterEntry::bytes).sum();
    if total > MAX_CACHED_BYTES || cache.len() > 256 {
        cache.retain(|_, e| now - e.stamp <= 3);
    }
}

/// Does `outer` hold all of `inner` (edges included)?
fn covers(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && inner.x1 <= outer.x1 && inner.y1 <= outer.y1
}

fn premul_to_img(pm: &Pixmap) -> Img {
    let px = pm.data().iter().map(|p| [p.r as f32 / 255.0, p.g as f32 / 255.0, p.b as f32 / 255.0, p.a as f32 / 255.0]).collect();
    Img { w: pm.width() as usize, h: pm.height() as usize, px, linear: false }
}

fn img_to_pixmap(img: &Img) -> Pixmap {
    let mut pm = Pixmap::new(img.w as u16, img.h as u16);
    for (o, p) in pm.data_mut().iter_mut().zip(&img.px) {
        let a = (p[3].clamp(0.0, 1.0) * 255.0).round();
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round().min(a) as u8;
        *o = vello_cpu::color::PremulRgba8 { r: c(p[0]), g: c(p[1]), b: c(p[2]), a: a as u8 };
    }
    pm
}

/// The pixels of `fx` run on `source` (drawn on a grid whose top-left corner is `corner` in the
/// document, `px` document units per pixel), for an object whose box is `bbox`.
pub(crate) fn filter_pixels(fx: &SvgFilterFx, source: &Pixmap, corner: (f64, f64), px: f64, bbox: Rect) -> Pixmap {
    let from_doc = fx.to_doc().inverse();
    let c = from_doc * splinx_geom::Point::new(corner.0, corner.1);
    let space = Space { ppu: fx.scale / px, corner: (c.x, c.y), bbox: fx.user_box(bbox), region: from_doc.transform_rect_bbox(fx.region(bbox)) };
    img_to_pixmap(&run::run(&fx.filter, premul_to_img(source), &space))
}

impl Renderer {
    /// Draw what `paint` draws through SVG filter `fx`, for `node` whose box is `bbox`; `key`:
    /// the cache slot (`None`: don't cache).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_svg_filter(
        &mut self,
        ctx: &mut RenderContext,
        f: &Frame,
        node: &Node,
        key: Option<usize>,
        fx: &SvgFilterFx,
        bbox: Rect,
        paint: &mut dyn FnMut(&mut Self, &mut RenderContext, &Frame),
    ) {
        let region = fx.region(bbox);
        if region.width() <= 0.0 || region.height() <= 0.0 {
            return;
        }
        let margin = fx.reach(bbox);
        // What must be right: the visible part of the region (all of it for feTile).
        let need = match margin {
            Some(_) => region.intersect(f.visible),
            None => region,
        };
        if need.width() <= 0.0 || need.height() <= 0.0 {
            return;
        }
        let c = f.view.as_coeffs();
        let linear = [c[0].to_bits(), c[1].to_bits(), c[2].to_bits(), c[3].to_bits()];
        let slot = key.map(|k| (node as *const Node as usize, k, f.ink));
        let stamp = self.stamp;
        let hit = slot.and_then(|s| self.svg_filters.get_mut(&s)).filter(|e| e.linear == linear && covers(e.covered, need) && e.node == *node);
        let (image, corner, px) = match hit {
            Some(e) => {
                e.stamp = stamp;
                (e.image.clone(), e.corner, e.px)
            }
            None => {
                // Room to pan: half a view each way, within the region.
                let area = match margin {
                    Some(_) => f.visible.inflate(f.visible.width() / 2.0, f.visible.height() / 2.0).intersect(region),
                    None => region,
                };
                let grid = match margin {
                    Some(m) => area.inflate(m, m).intersect(region),
                    None => region,
                };
                let mut px = f.px;
                let n = grid.width() * grid.height() / (px * px);
                if n > MAX_PIXELS {
                    px *= (n / MAX_PIXELS).sqrt();
                }
                let (gx, gy) = ((grid.x0 / px).floor(), (grid.y0 / px).floor());
                let (w, h) = (((grid.x1 / px).ceil() - gx).max(1.0), ((grid.y1 / px).ceil() - gy).max(1.0));
                if w > u16::MAX as f64 || h > u16::MAX as f64 {
                    return;
                }
                let (w, h) = (w as u16, h as u16);
                let corner = (gx * px, gy * px);
                let mut off = f.offscreen_context(w, h);
                let view = Affine::translate((-gx, -gy)) * Affine::scale(1.0 / px);
                let sub = Frame { mt: false, view, visible: grid, px, ..*f };
                self.inside_layer(|r| paint(r, &mut off, &sub));
                off.flush();
                let mut pm = Pixmap::new(w, h);
                off.render(&mut pm, &mut self.resources);
                let image = Arc::new(filter_pixels(fx, &pm, corner, px, bbox));
                if let Some(s) = slot {
                    let entry = FilterEntry { node: node.clone(), linear, corner, px, covered: area, image: image.clone(), stamp };
                    self.svg_filters.insert(s, entry);
                }
                (image, corner, px)
            }
        };
        let place = f.view * Affine::translate(corner) * Affine::scale(px);
        let exact = place.as_coeffs()[..4] == [1.0, 0.0, 0.0, 1.0];
        let quality = if exact { peniko::ImageQuality::Low } else { peniko::ImageQuality::Medium };
        let (w, h) = (image.width() as f64, image.height() as f64);
        ctx.set_transform(place);
        ctx.set_paint(vello_cpu::Image {
            image: vello_cpu::ImageSource::Pixmap(image),
            sampler: peniko::ImageSampler { quality, ..Default::default() },
        });
        ctx.reset_paint_transform();
        ctx.fill_rect(&Rect::new(0.0, 0.0, w, h));
        ctx.set_transform(Affine::IDENTITY);
    }
}

#[cfg(test)]
mod tests;
