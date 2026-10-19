//! TeX in the agent's answers (`$…$`, `$$…$$`): typeset by the app's LaTeX pipeline on its worker
//! threads ([`crate::equations::TexJobs`]), then rendered once into a texture in the text colour.
//! Until a formula is ready (or when LaTeX isn't installed or rejects it) its source shows in
//! monospace, so the UI never waits.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, TextureHandle, Vec2};
use splinx_engine::tex::{TexKey, Typesetter};

use crate::equations::TexJobs;

/// Formulas kept as textures; the least recently shown go first.
const MAX_TEXTURES: usize = 400;
/// Pixels a formula's texture may have on a side.
const MAX_SIDE: f32 = 4096.0;

/// A formula as the chat can show it.
pub enum Shown {
    /// Its texture and size in points; `baseline`: the baseline's distance below the top.
    Ready { texture: TextureHandle, size: Vec2, baseline: f32 },
    /// Still typesetting (or no LaTeX here): show the source.
    Pending,
    /// LaTeX rejected it: show the source, with the error on hover.
    Failed(String),
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    latex: String,
    display: bool,
    color: [u8; 4],
    /// Text size and pixels per point, in hundredths.
    size: u32,
    ppp: u32,
}

/// Background typesetting and the textures made from it.
#[derive(Default)]
pub struct Math {
    jobs: TexJobs,
    textures: HashMap<Key, (TextureHandle, Vec2, f32, u64)>,
    renderer: Option<splinx_render::Renderer>,
    clock: u64,
}

/// The LaTeX a formula is typeset from: inline math as is, display math in display style.
pub fn tex_key(latex: &str, display: bool) -> TexKey {
    let src = if display { format!("$\\displaystyle {}$", latex.trim()) } else { format!("${}$", latex.trim()) };
    TexKey::new(splinx_doc::equation::default_head(), src)
}

impl Math {
    /// `latex` at text size `size` (points) in `color`, or why it can't show yet. Never blocks:
    /// a formula not typeset yet goes to the worker threads, which wake the UI when it is done.
    pub fn show(&mut self, ctx: &egui::Context, ts: &Arc<Typesetter>, latex: &str, display: bool, size: f32, color: Color32) -> Shown {
        let ppp = ctx.pixels_per_point();
        let key = Key { latex: latex.to_string(), display, color: color.to_array(), size: (size * 100.0) as u32, ppp: (ppp * 100.0) as u32 };
        self.clock += 1;
        if let Some(entry) = self.textures.get_mut(&key) {
            entry.3 = self.clock;
            return Shown::Ready { texture: entry.0.clone(), size: entry.1, baseline: entry.2 };
        }
        let tex_key = tex_key(latex, display);
        let typeset = match ts.cached(&tex_key) {
            Some(Ok(t)) => t,
            Some(Err(e)) => return Shown::Failed(e),
            None => {
                self.jobs.submit(ts, ctx, [tex_key]);
                return Shown::Pending;
            }
        };
        // TeX set it at 10 pt: scale to the text size.
        let k = size / 10.0;
        let (w, h) = (typeset.bx.width.max(0.5) as f32 * k, typeset.bx.height.max(0.5) as f32 * k);
        let px_per_pt = (ppp * k).min(MAX_SIDE / (w.max(h) / k).max(1.0));
        let Some(image) = self.render(&typeset, f64::from(px_per_pt.max(0.05)), color) else {
            return Shown::Failed("The formula could not be drawn".into());
        };
        let texture = ctx.load_texture(format!("agent-math-{}", self.clock), image, egui::TextureOptions::LINEAR);
        let size = egui::vec2(w, h);
        let baseline = typeset.bx.baseline as f32 * k;
        if self.textures.len() >= MAX_TEXTURES
            && let Some(oldest) = self.textures.iter().min_by_key(|(_, v)| v.3).map(|(k, _)| k.clone())
        {
            self.textures.remove(&oldest);
        }
        self.textures.insert(key, (texture.clone(), size, baseline, self.clock));
        Shown::Ready { texture, size, baseline }
    }

    /// The outlines in `color` on transparent pixels, `scale` pixels per typeset point.
    fn render(&mut self, ty: &splinx_engine::tex::Typeset, scale: f64, color: Color32) -> Option<egui::ColorImage> {
        let (w, h) = (ty.bx.width.max(0.5), ty.bx.height.max(0.5));
        let mut doc = splinx_doc::Document::new(w, h);
        let layer = doc.default_layer();
        let id = doc.alloc_id();
        let [r, g, b, _] = color.to_array();
        let fill = splinx_color::Paint::solid(splinx_color::Color::rgb(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0));
        let node = splinx_doc::Node::path(
            id,
            splinx_geom::PathData::from_bezpath(&ty.path),
            splinx_doc::Appearance::basic(fill, splinx_color::Paint::None, 0.0),
        );
        doc.insert(layer, usize::MAX, node).ok()?;
        let region = splinx_geom::Rect::new(0.0, 0.0, w, h);
        splinx_render::raster_size(region, scale).ok()?;
        let renderer = self.renderer.get_or_insert_with(splinx_render::Renderer::new);
        let img = renderer.render_region(&doc, region, scale, false);
        Some(egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_wrap_the_source_in_math_mode() {
        assert_eq!(tex_key(" x^2 ", false).latex, "$x^2$");
        assert_eq!(tex_key("\\int f", true).latex, "$\\displaystyle \\int f$");
        assert!(tex_key("x", false).head.contains("\\begin{document}"));
    }

    /// With the test typesetter (a box per character) a formula becomes a texture without
    /// blocking; one LaTeX rejects shows as failed.
    #[test]
    fn formulas_become_textures() {
        let ctx = egui::Context::default();
        let ts = Arc::new(Typesetter::new(Some(Arc::new(splinx_testkit::fixtures::BoxTypesetter))));
        let mut m = Math::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match m.show(&ctx, &ts, "ab", false, 13.0, Color32::WHITE) {
                Shown::Ready { size, .. } => {
                    assert!(size.x > 0.0 && size.y > 0.0);
                    break;
                }
                Shown::Pending => assert!(std::time::Instant::now() < deadline, "never typeset"),
                Shown::Failed(e) => panic!("{e}"),
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(m.show(&ctx, &ts, "ab", false, 13.0, Color32::WHITE), Shown::Ready { .. }), "cached");
        loop {
            match m.show(&ctx, &ts, "\\bad", true, 13.0, Color32::WHITE) {
                Shown::Failed(_) => break,
                Shown::Pending => assert!(std::time::Instant::now() < deadline, "never failed"),
                Shown::Ready { .. } => panic!("\\bad typeset"),
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
