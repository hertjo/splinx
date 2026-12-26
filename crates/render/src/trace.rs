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
/// About how long one GPU call of an export may take (same units as [`BUDGET`]).
const EXPORT_CALL: u64 = 400_000;
/// At most this many pixels per ray-traced solid on the canvas (a larger view renders coarser) ...
const MAX_PIXELS: f64 = 3.0e6;
/// ... and in an export (a 4K frame's whole page and more).
const MAX_EXPORT_PIXELS: f64 = 16.0e6;
/// Renders kept at once (more objects than this: the oldest are dropped and render again when shown).
const KEEP: usize = 16;
/// The side of a pixmap is a u16.
const MAX_SIDE: f64 = 4096.0;

/// A solid's render so far. On the canvas a moving view renders coarse enough that a pass takes about [`PASS`];
/// once still, after [`COARSE_SAMPLES`] samples, the full resolution takes over. The picture before stays up until
/// a new film can take over (its first sample while turning; six for the full resolution).
struct Traced {
    signature: u64,
    film: Film,
    image: Option<(u32, Arc<Pixmap>)>,
    preview: Option<(Region, Arc<Pixmap>)>,
    /// The samples the film needs before it replaces the picture before.
    takes_over: u32,
    /// How much coarser than the output the film is (1: full resolution).
    level: f64,
    /// What a sample of a pixel has cost lately, in microseconds (sets the level of the next view).
    cost: f64,
    /// What making the picture from a pixel's samples has cost lately (its noise smoothed, its colours encoded).
    finish: f64,
    /// Traced with the light glass and metal focus (its photons): once the view holds still, and in exports.
    focused: bool,
    /// Its last samples came from the GPU (a turning view then aims at a few samples a frame, not one pass).
    gpu: bool,
}

/// Time all the traced pictures of a frame may take together while one of them moves (turned, lit, dragged), in
/// microseconds: with the rest of the page drawn, a new picture for every frame of a 60 Hz screen. A moving film is
/// made as coarse as lets its passes fit.
const MOVING: f64 = 9_000.0;
/// What making a picture of a film takes however small it is (its passes handed to threads), in microseconds.
const SET_UP: f64 = 1_500.0;
/// The coarsest a moving film gets (output pixels per film pixel).
const COARSEST: f64 = 6.0;
/// On the GPU, a moving view's film is as coarse as lets this many samples fit a frame: one noisy sample at full
/// resolution, denoised, shows grain; a few at a coarser one look clean.
const GPU_SAMPLES: f64 = 4.0;
/// Samples a coarse film collects before the full-resolution one takes over.
const COARSE_SAMPLES: u32 = 8;

/// Can a render of `have` stand for `want` as it is: it covers all of it, at least as fine (and not more than three
/// times finer, past which drawing it smaller would alias)? Zooming out then keeps the render instead of starting
/// over.
fn serves(have: &Region, want: &Region) -> bool {
    // regions round up to whole pixels, so one may reach past the other by less than a pixel of the new size
    let eps = want.px;
    let (hx1, hy1) = (have.x0 + f64::from(have.w) * have.px, have.y0 + f64::from(have.h) * have.px);
    let (wx1, wy1) = (want.x0 + f64::from(want.w) * want.px, want.y0 + f64::from(want.h) * want.px);
    let covers = have.x0 <= want.x0 + eps && have.y0 <= want.y0 + eps && hx1 + eps >= wx1 && hy1 + eps >= wy1;
    covers && have.px <= want.px * (1.0 + 1e-6) && have.px * 3.0 >= want.px
}

/// `area` made `level` times coarser.
fn coarser(area: &Region, level: f64) -> Region {
    if level <= 1.0 {
        return *area;
    }
    Region {
        px: area.px * level,
        w: (f64::from(area.w) / level).ceil().max(1.0) as u32,
        h: (f64::from(area.h) / level).ceil().max(1.0) as u32,
        ..*area
    }
}

/// The film as a pixmap the canvas can paint.
fn pixmap(film: &Film) -> Arc<Pixmap> {
    let bytes = film.rgba8();
    let px: Vec<vello_cpu::color::PremulRgba8> =
        bytes.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| vello_cpu::color::PremulRgba8 { r, g, b, a }).collect();
    Arc::new(Pixmap::from_parts(px, film.region.w as u16, film.region.h as u16))
}

/// The renders kept, per object.
#[derive(Default)]
pub(crate) struct TraceCache {
    kept: HashMap<NodeId, Traced>,
    /// The frame being drawn, the pictures traced in it so far, and in the one before: they share a frame's time, so a
    /// source and its detail views refine at the same rate.
    frame: u64,
    now: u32,
    before: u32,
    /// The time (microseconds) working out the frame's 3D objects took, and the one before's: a detail view's traced
    /// corners come out of the same frame.
    pub(crate) working: u64,
    worked: u64,
}

impl TraceCache {
    /// At the first 3D object of frame `stamp`: what was counted belongs to the frame before.
    pub(crate) fn turn_over(&mut self, stamp: u64) {
        if self.frame != stamp {
            (self.before, self.now) = (self.now, 0);
            (self.worked, self.working) = (self.working, 0);
            self.frame = stamp;
        }
    }
}

impl Renderer {
    /// Draw `a` ray traced (`job`): refine its render and paint what there is.
    pub(crate) fn draw_traced(&mut self, ctx: &mut RenderContext, f: &Frame, a: &Arc<Node>, job: &RayJob) {
        let Some(area) = region(&job.bounds, f) else { return };
        // renders of objects gone (deleted, turned vector) don't pile up
        if self.traced.kept.len() >= KEEP && !self.traced.kept.contains_key(&a.id) {
            self.traced.kept.clear();
        }
        let progressive = f.opts.progressive;
        self.traced.turn_over(self.stamp);
        self.traced.now += 1;
        let share = f64::from(self.traced.now.max(self.traced.before));
        let moving_time = (MOVING - self.traced.working.max(self.traced.worked) as f64).max(0.4 * MOVING);
        let known = self.traced.kept.get(&a.id).map(|e| (e.cost, e.finish, e.gpu));
        // a new view on the canvas starts as coarse as a pass of PASS allows (on the GPU: as lets GPU_SAMPLES samples
        // fit a frame), from what samples cost lately
        let level_for = |cost: f64, finish: f64, gpu: bool| {
            let each = finish + cost * if gpu { GPU_SAMPLES } else { 1.0 };
            // (what is left of its part of the frame once the picture's passes are set going, but never less than a third)
            let part = moving_time / share;
            let time = (part - SET_UP).max(part / 3.0);
            if progressive { (f64::from(area.w) * f64::from(area.h) * each / time).sqrt().clamp(1.0, COARSEST) } else { 1.0 }
        };
        let fresh = |(cost, finish, gpu): (f64, f64, bool)| {
            let level = level_for(cost, finish, gpu);
            Traced {
                signature: job.signature,
                film: Film::new(coarser(&area, level)),
                image: None,
                preview: None,
                takes_over: 1,
                level,
                cost,
                finish,
                focused: false,
                gpu,
            }
        };
        let entry = self.traced.kept.entry(a.id).or_insert_with(|| fresh(known.unwrap_or((1.5, 0.2, false))));
        let mut moving = progressive;
        if entry.signature != job.signature {
            // the scene or the view turned: a new render, coarse at first so the turn answers at once
            let (cost, old) = ((entry.cost, entry.finish, entry.gpu), entry.image.take().map(|(_, pm)| (entry.film.region, pm)));
            *entry = fresh(cost);
            // the last picture stays up until the new one has a couple of samples
            entry.preview = old;
        } else if coarser(&area, entry.level) != entry.film.region && !(entry.level <= 1.0 && serves(&entry.film.region, &area)) {
            // zoomed in (or far out, or panned onto parts not rendered): the new resolution renders whole at once
            // (nothing moves, so no coarse stage), and the picture so far stays up, scaled, until the new one is
            // about as clean; zooming out within reach keeps the render as it is
            let old_samples = entry.film.samples;
            let old =
                entry.image.take().or_else(|| (old_samples > 0).then(|| (old_samples, pixmap(&entry.film)))).map(|(_, pm)| (entry.film.region, pm));
            let (cost, finish, gpu) = (entry.cost, entry.finish, entry.gpu);
            *entry = Traced {
                signature: job.signature,
                film: Film::new(area),
                image: None,
                preview: old,
                takes_over: 1,
                level: 1.0,
                cost,
                finish,
                focused: false,
                gpu,
            };
            entry.takes_over = old_samples.clamp(1, 48);
        } else {
            // the same view as the frame before: it may take its time
            moving = false;
        }
        // still and coarse enough for a while: the full resolution takes over
        let unfocused = job.focused.is_some() && !entry.focused;
        if progressive && (entry.level > 1.0 || unfocused) && entry.film.samples >= COARSE_SAMPLES.min(job.samples) {
            let old = entry.image.take().map(|(_, pm)| (entry.film.region, pm));
            entry.film = Film::new(area);
            entry.level = 1.0;
            entry.preview = old;
            // the sharp film replaces the coarse picture once it is about as clean
            entry.takes_over = 6.min(job.samples);
            entry.focused = true;
        }
        entry.focused |= !progressive;
        let options = if entry.focused { job.with_caustics() } else { job.options.clone() };
        let budget = if moving { (moving_time / share) as u64 } else { (BUDGET as f64 / share) as u64 };
        entry.film.denoise = job.denoise;
        let t0 = crate::now();
        let pixels = f64::from(entry.film.region.w) * f64::from(entry.film.region.h);
        let mut passes = 0u32;
        // on the canvas the GPU renders, when there is one and it takes the scene (exports: the CPU, the same pixels
        // on every machine, unless GPU exports are on); several samples a call, as many as about fit the frame
        let canvas_gpu = progressive && f.opts.progressive_gpu;
        let mut gpu = if canvas_gpu || f.opts.gpu || splinx_three::trace::gpu_exports() { splinx_three::trace::accelerator() } else { None };
        // an export's time per sample on the GPU (whole film)
        let mut export_cost = 0.0f64;
        while entry.film.samples < job.samples {
            let left = job.samples - entry.film.samples;
            if let Some(a) = gpu {
                // (an export: about EXPORT_CALL a call, timed as it goes, so no one call keeps the GPU long at a large
                // size, nor is the film read back after every sample)
                let fit = if progressive {
                    (0.6 * budget as f64 / (entry.cost * pixels).max(1e-9)).floor()
                } else if export_cost > 0.0 {
                    (EXPORT_CALL as f64 / export_cost).floor()
                } else {
                    1.0
                };
                let n = (fit.clamp(1.0, 64.0) as u32).min(left);
                let started = crate::now();
                if a.render(&job.scene, &job.view, &job.lights, &options, &mut entry.film, n) {
                    export_cost = crate::now().saturating_sub(started) as f64 / f64::from(n);
                    passes += n;
                    entry.gpu = true;
                    if progressive && (t0 == 0 || crate::now().saturating_sub(t0) > budget) {
                        break;
                    }
                    continue;
                }
                gpu = None;
                entry.gpu = false;
            }
            render(&job.scene, &job.view, &job.lights, &options, &mut entry.film, 1);
            passes += 1;
            // the canvas: as many passes as fit the frame (one where time can't be read)
            if progressive && (t0 == 0 || crate::now().saturating_sub(t0) > budget) {
                break;
            }
        }
        let spent = crate::now().saturating_sub(t0) as f64;
        if t0 != 0 && passes > 0 && pixels > 0.0 {
            entry.cost = 0.5 * entry.cost + 0.5 * spent / (pixels * f64::from(passes));
        }
        if entry.film.samples < job.samples || (progressive && (entry.level > 1.0 || (job.focused.is_some() && !entry.focused))) {
            self.stats.refining = true;
        }
        let samples = entry.film.samples;
        // the picture before stays until the new film can take over
        if samples < entry.takes_over
            && let Some((quick, pm)) = &entry.preview
        {
            paint(ctx, f, quick, Some(pm.clone()));
            return;
        }
        entry.preview = None;
        // the image again (denoised) at 1, 2, 3, 4, 6, 8, 12, 16 … samples and at the end: steps of about 1.5×,
        // so refining spends its time on samples rather than on redrawing
        let due = |n: u32| n == job.samples || n <= 2 || n.is_power_of_two() || (n.is_multiple_of(3) && (n / 3).is_power_of_two());
        if entry.image.is_none() || (entry.image.as_ref().is_some_and(|(n, _)| *n != samples) && due(samples)) {
            let t0 = crate::now();
            entry.image = Some((samples, pixmap(&entry.film)));
            if t0 != 0 && pixels > 0.0 {
                let spent = (crate::now().saturating_sub(t0) as f64 - SET_UP).max(0.0);
                entry.finish = 0.5 * entry.finish + 0.5 * spent / pixels;
            }
        }
        let shown = entry.film.region;
        paint(ctx, f, &shown, entry.image.as_ref().map(|i| i.1.clone()));
    }
}

/// Paint `pm` over the pixels of `area`.
pub(crate) fn paint(ctx: &mut RenderContext, f: &Frame, area: &Region, pm: Option<Arc<Pixmap>>) {
    let Some(pm) = pm else { return };
    ctx.set_paint(vello_cpu::Image { image: vello_cpu::ImageSource::Pixmap(pm), sampler: vello_cpu::peniko::ImageSampler::default() });
    ctx.reset_paint_transform();
    ctx.set_transform(f.view * Affine::translate((area.x0, area.y0)) * Affine::scale(area.px));
    ctx.fill_rect(&Rect::new(0.0, 0.0, f64::from(area.w), f64::from(area.h)));
    ctx.set_transform(Affine::IDENTITY);
}

/// The pixels to render for a solid showing in `bounds`: all of it at the output's resolution when that's not
/// too many (more in an export than on the canvas), else the part in view (coarser, if still too many).
pub(crate) fn region(bounds: &Rect, f: &Frame) -> Option<Region> {
    let px = f.px;
    if !(px.is_finite() && px > 0.0) {
        return None;
    }
    let count = |r: &Rect, px: f64| (r.width() / px).ceil() * (r.height() / px).ceil();
    let shown = bounds.intersect(f.visible);
    if shown.width() <= 0.0 || shown.height() <= 0.0 {
        return None;
    }
    let most = if f.opts.progressive { MAX_PIXELS } else { MAX_EXPORT_PIXELS };
    let mut r = if count(bounds, px) <= most { *bounds } else { shown };
    let mut px = px;
    if count(&r, px) > most {
        px *= (count(&r, px) / most).sqrt();
    }
    px = px.max(r.width() / MAX_SIDE).max(r.height() / MAX_SIDE);
    // on the pixel grid, so panning keeps the same pixels (and the render)
    let snap = |v: f64| (v / px).floor() * px;
    r = Rect::new(snap(r.x0), snap(r.y0), r.x1, r.y1);
    let (w, h) = ((r.width() / px).ceil().max(1.0) as u32, (r.height() / px).ceil().max(1.0) as u32);
    Some(Region { x0: r.x0, y0: r.y0, px, w, h })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_render_stands_for_a_zoom_out_but_not_a_zoom_in() {
        // rendered at 0.5 pt per pixel over 0..100 × 0..50
        let have = Region { x0: 0.0, y0: 0.0, px: 0.5, w: 200, h: 100 };
        // zoomed out to 1 pt per pixel (and 1.5): the render serves, drawn smaller
        assert!(serves(&have, &Region { x0: 0.0, y0: 0.0, px: 1.0, w: 100, h: 50 }));
        assert!(serves(&have, &Region { x0: 0.0, y0: 0.0, px: 1.5, w: 67, h: 34 }));
        // far out (4× coarser): drawing it that much smaller would alias, so it renders anew
        assert!(!serves(&have, &Region { x0: 0.0, y0: 0.0, px: 2.0, w: 50, h: 25 }));
        // zoomed in: too coarse for the new resolution
        assert!(!serves(&have, &Region { x0: 0.0, y0: 0.0, px: 0.25, w: 400, h: 200 }));
        // panned onto parts it doesn't cover
        assert!(!serves(&have, &Region { x0: 40.0, y0: 0.0, px: 1.0, w: 100, h: 50 }));
    }
}
