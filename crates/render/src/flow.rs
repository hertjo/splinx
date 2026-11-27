//! Flowing particles on the page ([`splinx_effects::flow_job`]): drawn at the output's own resolution, only the part
//! in view, and kept until the time, the settings or the view change. On the canvas the GPU moves and draws them when
//! there is one; exports draw on the CPU, the same pixels on every machine.

use std::collections::HashMap;
use std::sync::Arc;

use splinx_doc::{Node, NodeId};
use splinx_effects::FlowJob;
use splinx_three::trace::Region;
use vello_cpu::{Pixmap, RenderContext};

use crate::{Frame, Renderer};

/// Pictures kept at once.
const KEEP: usize = 16;

struct Kept {
    key: (u64, u64),
    region: Region,
    image: Arc<Pixmap>,
}

/// The pictures kept, per object.
#[derive(Default)]
pub(crate) struct FlowCache {
    kept: HashMap<NodeId, Kept>,
}

fn pixmap(rgba: &[u8], w: u32, h: u32) -> Arc<Pixmap> {
    let px: Vec<vello_cpu::color::PremulRgba8> =
        rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| vello_cpu::color::PremulRgba8 { r, g, b, a }).collect();
    Arc::new(Pixmap::from_parts(px, w as u16, h as u16))
}

impl Renderer {
    /// Draw `a`'s particles (`job`).
    pub(crate) fn draw_flow(&mut self, ctx: &mut RenderContext, f: &Frame, a: &Arc<Node>, job: &FlowJob) {
        let Some(area) = crate::trace::region(&job.frame, f) else { return };
        if self.flows.kept.len() >= KEEP && !self.flows.kept.contains_key(&a.id) {
            self.flows.kept.clear();
        }
        let key = (job.signature, job.tau.to_bits());
        if let Some(k) = self.flows.kept.get(&a.id)
            && k.key == key
            && k.region == area
        {
            crate::trace::paint(ctx, f, &k.region, Some(k.image.clone()));
            return;
        }
        let view = job.view(area.x0, area.y0, area.px, area.w, area.h);
        // on the canvas the GPU draws when there is one (exports: the CPU, the same pixels everywhere)
        let gpu = if f.opts.progressive && f.opts.progressive_gpu { splinx_math::particles::accelerator() } else { None };
        let rgba = gpu.and_then(|g| g.render(&job.swarm, job.tau, &view, &job.look)).or_else(|| job.render_cpu(&view));
        let Some(rgba) = rgba else { return };
        let image = pixmap(&rgba, area.w, area.h);
        crate::trace::paint(ctx, f, &area, Some(image.clone()));
        self.flows.kept.insert(a.id, Kept { key, region: area, image });
    }
}
