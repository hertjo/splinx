//! Live Gaussian splat scenes on the page ([`splinx_effects::splat_job`]): rendered at the output's own resolution,
//! only the part in view, and kept until the camera, the clean-up or the view changes. On the canvas a picture that
//! keeps changing (a turn being dragged, an animation) renders at half resolution so it follows at once, and the
//! full resolution takes over a frame after it holds still; exports render on the CPU, the same pixels everywhere.

use std::collections::HashMap;
use std::sync::Arc;

use splinx_doc::{Node, NodeId};
use splinx_effects::SplatJob;
use splinx_three::trace::Region;
use vello_cpu::{Pixmap, RenderContext};

use crate::{Frame, Renderer};

/// Renders kept at once (more objects than this: the oldest are dropped and render again when shown).
const KEEP: usize = 16;

struct Kept {
    signature: u64,
    /// The region rendered, and the picture.
    region: Region,
    image: Arc<Pixmap>,
    /// Rendered coarse (the picture was changing): the full resolution follows when it holds still.
    coarse: bool,
}

/// The renders kept, per object.
#[derive(Default)]
pub(crate) struct SplatCache {
    kept: HashMap<NodeId, Kept>,
}

/// A straight-alpha RGBA8 image as a pixmap the canvas can paint (premultiplied).
fn pixmap(img: &splinx_splat::Image) -> Arc<Pixmap> {
    let px: Vec<vello_cpu::color::PremulRgba8> = img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| {
            let m = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            vello_cpu::color::PremulRgba8 { r: m(r), g: m(g), b: m(b), a }
        })
        .collect();
    Arc::new(Pixmap::from_parts(px, img.width as u16, img.height as u16))
}

impl Renderer {
    /// Draw `a`'s splat scene (`job`).
    pub(crate) fn draw_splats(&mut self, ctx: &mut RenderContext, f: &Frame, a: &Arc<Node>, job: &SplatJob) {
        let Some(area) = crate::trace::region(&job.frame, f) else { return };
        if self.splats.kept.len() >= KEEP && !self.splats.kept.contains_key(&a.id) {
            self.splats.kept.clear();
        }
        let progressive = f.opts.progressive;
        let kept = self.splats.kept.get(&a.id);
        // the same picture: shown as it is (a coarse one once more frame, then sharp)
        if let Some(k) = kept
            && k.signature == job.signature
            && k.region == area
            && !k.coarse
        {
            crate::trace::paint(ctx, f, &k.region, Some(k.image.clone()));
            return;
        }
        // changing while shown on the canvas: half resolution; still (or exported): full
        let changing = progressive && kept.is_some_and(|k| k.signature != job.signature);
        let region = if changing { Region { px: area.px * 2.0, w: area.w.div_ceil(2), h: area.h.div_ceil(2), ..area } } else { area };
        let Some(img) = splinx_effects::splat_render_region(job, (region.x0, region.y0, region.px, region.w, region.h), !progressive) else {
            return;
        };
        let image = pixmap(&img);
        crate::trace::paint(ctx, f, &region, Some(image.clone()));
        if changing {
            // the sharp one next frame, if the picture holds
            self.stats.refining = true;
        }
        self.splats.kept.insert(a.id, Kept { signature: job.signature, region, image, coarse: changing });
    }
}
