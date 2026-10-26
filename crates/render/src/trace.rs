//! Ray-traced 3D solids on the page ([`splinx_effects::ray_job`]): rendered at the output's own resolution,
//! only the part in view, and kept between frames. On the canvas (`RenderOptions::progressive`) each frame adds
//! samples for a few milliseconds and shows the image so far, so a turn shows a noisy picture at once that clears
//! while the view stays still; an export renders to the end.

use std::collections::HashMap;
use std::sync::Arc;

use splinx_doc::{Node, NodeId};
use splinx_effects::RayJob;
use splinx_geom::{Affine, Rect};
use splinx_three::trace::{Film, Region, render};
use vello_cpu::{Pixmap, RenderContext};

use crate::{Frame, Renderer};

/// Time a frame spends refining, in microseconds (the first pass always runs whole).
const BUDGET: u64 = 24_000;
/// At most this many pixels per ray-traced solid (a larger view renders coarser).
const MAX_PIXELS: f64 = 3.0e6;
/// Renders kept at once (more objects than this: the oldest are dropped and render again when shown).
const KEEP: usize = 16;
/// The side of a pixmap is a u16.
const MAX_SIDE: f64 = 4096.0;

/// A solid's render so far.
struct Traced {
    signature: u64,
    film: Film,
    image: Option<(u32, Arc<Pixmap>)>,
}

/// The renders kept, per object.
#[derive(Default)]
pub(crate) struct TraceCache {
    kept: HashMap<NodeId, Traced>,
}

impl Renderer {
    /// Draw `a` ray traced (`job`): refine its render and paint what there is.
    pub(crate) fn draw_traced(&mut self, ctx: &mut RenderContext, f: &Frame, a: &Arc<Node>, job: &RayJob) {
        let Some(area) = region(&job.bounds, f) else { return };
        // renders of objects gone (deleted, turned vector) don't pile up
        if self.traced.kept.len() >= KEEP && !self.traced.kept.contains_key(&a.id) {
            self.traced.kept.clear();
        }
        let entry = self.traced.kept.entry(a.id).or_insert_with(|| Traced { signature: job.signature, film: Film::new(area), image: None });
        if entry.signature != job.signature || entry.film.region != area {
            *entry = Traced { signature: job.signature, film: Film::new(area), image: None };
        }
        entry.film.denoise = job.denoise;
        let t0 = crate::now();
        while entry.film.samples < job.samples {
            render(&job.scene, &job.view, &job.lights, &job.options, &mut entry.film, 1);
            // the canvas: as many passes as fit the frame (one where time can't be read)
            if f.opts.progressive && (t0 == 0 || crate::now().saturating_sub(t0) > BUDGET) {
                break;
            }
        }
        if entry.film.samples < job.samples {
            self.stats.refining = true;
        }
        let samples = entry.film.samples;
        if entry.image.as_ref().is_none_or(|(n, _)| *n != samples) {
            let bytes = entry.film.rgba8();
            let px: Vec<vello_cpu::color::PremulRgba8> =
                bytes.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| vello_cpu::color::PremulRgba8 { r, g, b, a }).collect();
            entry.image = Some((samples, Arc::new(Pixmap::from_parts(px, area.w as u16, area.h as u16))));
        }
        let Some((_, pm)) = &entry.image else { return };
        ctx.set_paint(vello_cpu::Image { image: vello_cpu::ImageSource::Pixmap(pm.clone()), sampler: vello_cpu::peniko::ImageSampler::default() });
        ctx.set_transform(f.view * Affine::translate((area.x0, area.y0)) * Affine::scale(area.px));
        ctx.fill_rect(&Rect::new(0.0, 0.0, f64::from(area.w), f64::from(area.h)));
        ctx.set_transform(Affine::IDENTITY);
    }
}

/// The pixels to render for a solid showing in `bounds`: all of it at the output's resolution when that's not
/// too many, else the part in view (coarser, if still too many).
fn region(bounds: &Rect, f: &Frame) -> Option<Region> {
    let px = f.px;
    if !(px.is_finite() && px > 0.0) {
        return None;
    }
    let count = |r: &Rect, px: f64| (r.width() / px).ceil() * (r.height() / px).ceil();
    let shown = bounds.intersect(f.visible);
    if shown.width() <= 0.0 || shown.height() <= 0.0 {
        return None;
    }
    let mut r = if count(bounds, px) <= MAX_PIXELS { *bounds } else { shown };
    let mut px = px;
    if count(&r, px) > MAX_PIXELS {
        px *= (count(&r, px) / MAX_PIXELS).sqrt();
    }
    px = px.max(r.width() / MAX_SIDE).max(r.height() / MAX_SIDE);
    // on the pixel grid, so panning keeps the same pixels (and the render)
    let snap = |v: f64| (v / px).floor() * px;
    r = Rect::new(snap(r.x0), snap(r.y0), r.x1, r.y1);
    let (w, h) = ((r.width() / px).ceil().max(1.0) as u32, (r.height() / px).ceil().max(1.0) as u32);
    Some(Region { x0: r.x0, y0: r.y0, px, w, h })
}
