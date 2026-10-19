//! The marks of the agents the panel integrates (`assets/brands/`, see ASSETS.md), drawn as
//! monochrome glyphs in the UI's text colour, like the one-colour versions their owners publish:
//! white on the dark theme, near-black on the light one. Their shapes are never changed. Hover
//! and disabled states only change opacity.
//!
//! Both symbols take up the same optical box. The Blossom's file carries its clear space (the
//! mark fills about half of the canvas), so it is drawn larger to match the spark's height. The
//! clear space stays empty.

use egui::{Color32, ImageSource, Rect, Ui, vec2};

use super::AgentKind;
use crate::icons;
use crate::theme::Tokens;

const CLAUDE_SPARK: &[u8] = include_bytes!("../../../../assets/brands/claude-spark-clay.svg");
const CLAUDE_CODE: &[u8] = include_bytes!("../../../../assets/brands/claude-code-logo-one-color.svg");
const OPENAI: &[u8] = include_bytes!("../../../../assets/brands/openai-blossom-white.svg");

/// The Blossom file's size over its mark's (716 / 356 points: its clear space around it).
const BLOSSOM_SCALE: f32 = 716.0 / 356.0;
/// Width over height of the Claude Code logo's artwork (its viewBox).
const CLAUDE_CODE_ASPECT: f32 = 14552.0 / 2000.0;

/// The marks as white glyphs, tinted when drawn (made once).
fn white(name: &'static str) -> &'static [u8] {
    use std::sync::OnceLock;
    static SPARK: OnceLock<Vec<u8>> = OnceLock::new();
    static LOCKUP: OnceLock<Vec<u8>> = OnceLock::new();
    let (cell, src) = match name {
        "claude-code" => (&LOCKUP, CLAUDE_CODE),
        "openai" => return OPENAI,
        _ => (&SPARK, CLAUDE_SPARK),
    };
    cell.get_or_init(|| String::from_utf8_lossy(src).replace("#D97757", "white").replace("#d97757", "white").replace("#fff", "white").into_bytes())
}

fn source(name: &'static str) -> ImageSource<'static> {
    ImageSource::Bytes { uri: format!("bytes://brand/{name}-mono.svg").into(), bytes: egui::load::Bytes::Static(white(name)) }
}

/// The colour marks take: the UI's strongest text colour at `opacity`.
pub fn ink(t: &Tokens, opacity: f32) -> Color32 {
    t.text_strong.gamma_multiply(opacity.clamp(0.0, 1.0))
}

/// The agent's mark in `rect` (a square at its centre): the brand symbol, or a terminal glyph
/// for a custom command. `opacity` < 1 for secondary or disabled marks.
pub fn paint_mark(ui: &Ui, kind: AgentKind, rect: Rect, opacity: f32) {
    let t = Tokens::get(ui.ctx());
    let side = rect.width().min(rect.height());
    let (name, side) = match kind {
        AgentKind::Claude => ("claude-spark", side),
        AgentKind::Codex => ("openai", side * BLOSSOM_SCALE),
        AgentKind::Custom => {
            icons::paint(ui, "square-terminal", Rect::from_center_size(rect.center(), egui::Vec2::splat(side)), ink(&t, opacity));
            return;
        }
    };
    let r = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
    egui::Image::new(source(name)).tint(ink(&t, opacity)).fit_to_exact_size(r.size()).paint_at(ui, r);
}

/// The agent's logo for the empty chat, centred in `ui`'s width and never wider than it: the
/// Claude Code lockup, or the mark over the agent's name.
pub fn hero(ui: &mut Ui, kind: AgentKind) {
    let t = Tokens::get(ui.ctx());
    let avail = ui.available_width();
    match kind {
        AgentKind::Claude => {
            let w = (24.0 * CLAUDE_CODE_ASPECT).min(avail - 24.0).max(60.0);
            let (rect, _) = ui.allocate_exact_size(vec2(w, w / CLAUDE_CODE_ASPECT), egui::Sense::hover());
            egui::Image::new(source("claude-code")).tint(ink(&t, 1.0)).fit_to_exact_size(rect.size()).paint_at(ui, rect);
        }
        _ => {
            let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
            paint_mark(ui, kind, rect, 1.0);
            ui.add_space(12.0);
            ui.label(egui::RichText::new(kind.label()).font(crate::theme::semibold(16.0)).color(t.text_strong));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The marks are the published files (Clay spark, white Blossom, one-colour lockup), turned
    /// into white glyphs for tinting with every colour replaced.
    #[test]
    fn the_marks_become_white_glyphs() {
        for (src, colour) in [(CLAUDE_SPARK, "#D97757"), (OPENAI, "white"), (CLAUDE_CODE, "#fff")] {
            assert!(std::str::from_utf8(src).unwrap().contains(colour));
        }
        for name in ["claude-spark", "claude-code", "openai"] {
            let s = std::str::from_utf8(white(name)).unwrap();
            assert!(s.contains("<svg") && s.contains("white"), "{name}");
            assert!(!s.to_ascii_lowercase().contains("#d97757") && !s.contains("#fff;"), "{name} keeps a colour");
        }
    }
}
