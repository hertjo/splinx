//! Live domain colourings on the page ([`splinx_effects::domain_job`]): rendered at the output's own resolution, only
//! the part in view, and kept until f, its parameters or the view change. On the canvas a picture that keeps
//! changing (a parameter dragged, an animation) renders at half resolution so it follows at once, and the full
//! resolution takes over a frame after it holds still. Exports colour on the CPU, the same pixels on every machine.

use std::collections::HashMap;
use std::sync::Arc;

use splinx_doc::{Node, NodeId};
use splinx_effects::DomainJob;
use splinx_three::trace::Region;
use vello_cpu::{Pixmap, RenderContext};

use crate::{Frame, Renderer};

/// Renders kept at once (more objects than this: they render again when shown).
const KEEP: usize = 16;

struct Kept {
    signature: u64,
    region: Region,
    image: Arc<Pixmap>,
    coarse: bool,
}

/// The renders kept, per object.
#[derive(Default)]
pub(crate) struct DomainCache {
    kept: HashMap<NodeId, Kept>,
}

/// Opaque RGBA8 as a pixmap the canvas can paint.
fn pixmap(rgba: &[u8], w: u32, h: u32) -> Arc<Pixmap> {
    let px: Vec<vello_cpu::color::PremulRgba8> =
        rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| vello_cpu::color::PremulRgba8 { r, g, b, a }).collect();
    Arc::new(Pixmap::from_parts(px, w as u16, h as u16))
}

impl Renderer {
    /// Draw `a`'s domain colouring (`job`).
    pub(crate) fn draw_domain(&mut self, ctx: &mut RenderContext, f: &Frame, a: &Arc<Node>, job: &DomainJob) {
        let Some(area) = crate::trace::region(&job.frame, f) else { return };
        if self.domains.kept.len() >= KEEP && !self.domains.kept.contains_key(&a.id) {
            self.domains.kept.clear();
        }
        let progressive = f.opts.progressive;
        let kept = self.domains.kept.get(&a.id);
        if let Some(k) = kept
            && k.signature == job.signature
            && k.region == area
            && !k.coarse
        {
            crate::trace::paint(ctx, f, &k.region, Some(k.image.clone()));
            return;
        }
        let changing = progressive && kept.is_some_and(|k| k.signature != job.signature);
        let region = if changing { Region { px: area.px * 2.0, w: area.w.div_ceil(2), h: area.h.div_ceil(2), ..area } } else { area };
        let view = job.view(region.x0, region.y0, region.px, region.w, region.h);
        // on the canvas the GPU colours when there is one (exports: the CPU, the same pixels everywhere)
        let gpu = if progressive && f.opts.progressive_gpu { splinx_math::domain::accelerator() } else { None };
        let rgba = gpu.and_then(|g| g.render(&job.domain, &view)).or_else(|| job.domain.render(&view));
        let Some(rgba) = rgba else { return };
        let image = pixmap(&rgba, region.w, region.h);
        crate::trace::paint(ctx, f, &region, Some(image.clone()));
        if changing {
            self.stats.refining = true;
        }
        self.domains.kept.insert(a.id, Kept { signature: job.signature, region, image, coarse: changing });
    }
}
