//! Text animators (`type.animate`): letters, words or lines of a text moved, turned, scaled and faded by how much a
//! selector chooses each.
//!
//! Each `type.animate` effect on a text object is one animator: a selector ([`crate::selectors`]: a range, or
//! wiggly noise) gives every unit (character, character without spaces, word or line) a selection `s`, and the
//! animator's change is applied to the unit's glyphs in that proportion: moved by `s·(x, y)`, turned by
//! `s·rotation` and scaled by `1 + s·(scale − 1)` about the glyph's own centre on the baseline, and faded to
//! `1 + s·(opacity − 1)`; its fill and stroke colours mixed a share `s` of the way to the animator's `fill` and
//! `stroke` (in OKLab); spaced out by `tracking` (each glyph moved along the baseline by `tracking` times the
//! selections of the glyphs before it on its line, so the letters spread apart from the start of the line); and
//! given a depth `s·z`, which places each glyph at its own depth inside a 3D scene. Several animators stack: their
//! moves compose in order and their fades multiply. Every
//! number is an effect parameter, so keys and expressions animate it (`effect:type.animate:/offset` from −100 to
//! 100 sends a wave through the text).
//!
//! The text is drawn as its glyph outlines, one path per glyph, so it stays vector in every export.

use std::sync::Arc;

use serde_json::Value;
use splinx_doc::{Appearance, AppearanceItem, Effect, Node, NodeKind, TextObject};
use splinx_geom::{Affine, PathData, Vec2};

use crate::selectors::{self, Mode, Range, Shape, Unit, Wiggly};

/// The effect id.
pub const ID: &str = "type.animate";

/// One animator's settings, read from its effect parameters (percent → fractions).
#[derive(Clone, Debug, PartialEq)]
pub struct Animator {
    pub unit: Unit,
    pub range: Range,
    /// The wiggly selector instead of the range.
    pub wiggly: Option<Wiggly>,
    pub time: f64,
    pub random: Option<u64>,
    pub mode: Mode,
    pub dx: f64,
    pub dy: f64,
    pub rotation: f64,
    pub scale: f64,
    pub opacity: f64,
    /// Colours at full selection (none: the glyph keeps its own).
    pub fill: Option<splinx_doc::color::Color>,
    pub stroke: Option<splinx_doc::color::Color>,
    /// Extra space after each selected glyph, pt.
    pub tracking: f64,
    /// Depth at full selection, pt (in a 3D scene).
    pub z: f64,
}

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

impl Animator {
    /// The animator an effect's parameters describe.
    pub fn from_params(p: &Value) -> Self {
        let s = |k: &str| p.get(k).and_then(Value::as_str);
        let pct = |k: &str, d: f64| num(p, k, d) / 100.0;
        let range = Range {
            start: pct("start", 0.0),
            end: pct("end", 100.0),
            offset: pct("offset", 0.0),
            amount: pct("amount", 100.0).clamp(-1.0, 1.0),
            shape: s("shape").and_then(Shape::parse).unwrap_or_default(),
            smoothness: pct("smoothness", 100.0),
            ease_high: pct("easeHigh", 0.0),
            ease_low: pct("easeLow", 0.0),
        };
        let wiggly = (s("selector") == Some("wiggly")).then(|| Wiggly {
            max: pct("maxAmount", 100.0),
            min: pct("minAmount", -100.0),
            per_second: num(p, "perSecond", 2.0),
            correlation: pct("correlation", 50.0),
            temporal_phase: num(p, "temporalPhase", 0.0),
            spatial_phase: num(p, "spatialPhase", 0.0),
            seed: num(p, "seed", 0.0).max(0.0) as u64,
        });
        Animator {
            unit: s("based").and_then(Unit::parse).unwrap_or_default(),
            range,
            wiggly,
            time: num(p, "time", 0.0),
            random: (s("order") == Some("random")).then(|| num(p, "seed", 0.0).max(0.0) as u64),
            mode: s("mode").and_then(Mode::parse).unwrap_or_default(),
            dx: num(p, "x", 0.0),
            dy: num(p, "y", 0.0),
            rotation: num(p, "rotation", 0.0),
            scale: pct("scale", 100.0),
            opacity: pct("opacity", 100.0),
            fill: s("fill").and_then(splinx_doc::color::Color::from_hex),
            stroke: s("stroke").and_then(splinx_doc::color::Color::from_hex),
            tracking: num(p, "tracking", 0.0),
            z: num(p, "z", 0.0),
        }
    }

    /// The selection of unit `i` of `n`, for property channel `dim` (wiggly selectors wiggle each apart).
    pub fn selection(&self, i: usize, n: usize, order: Option<&[usize]>, dim: usize) -> f64 {
        let at = order.and_then(|o| o.get(i).copied()).unwrap_or(i);
        let v = match &self.wiggly {
            Some(w) => selectors::wiggly_value(w, self.time, at, dim),
            None => selectors::range_value(&self.range, at, n),
        };
        self.mode.combine(self.mode.initial(), v)
    }
}

/// The animators among `effects` (visible `type.animate` effects, in order).
pub fn animators(effects: &[Effect]) -> Vec<Animator> {
    effects.iter().filter(|e| e.visible && e.id == ID).map(|e| Animator::from_params(&e.params)).collect()
}

/// Each glyph's unit index for `unit`, and the number of units, from the plain text and the glyphs' source bytes and
/// lines. A space belongs to the word before it; without spaces counted, it takes the number of the character
/// before it.
fn units(text: &str, glyphs: &[splinx_text::PositionedGlyph], lines: usize, unit: Unit) -> (Vec<usize>, usize) {
    // per byte: the character's number, its number among non-spaces, its word's number
    let mut ch = vec![0usize; text.len() + 1];
    let mut solid = vec![0usize; text.len() + 1];
    let mut word = vec![0usize; text.len() + 1];
    let (mut chars, mut solids, mut words, mut after_space) = (0usize, 0usize, 0usize, true);
    for (b, x) in text.char_indices() {
        let space = x.is_whitespace();
        if !space && after_space {
            words += 1;
        }
        after_space = space;
        if !space {
            solids += 1;
        }
        for k in b..b + x.len_utf8() {
            ch[k] = chars;
            solid[k] = solids.saturating_sub(1);
            word[k] = words.saturating_sub(1);
        }
        chars += 1;
    }
    let at = |v: &[usize], g: &splinx_text::PositionedGlyph| v.get(g.byte).copied().unwrap_or(0);
    match unit {
        Unit::Characters => (glyphs.iter().map(|g| at(&ch, g)).collect(), chars.max(1)),
        Unit::CharactersExcludingSpaces => (glyphs.iter().map(|g| at(&solid, g)).collect(), solids.max(1)),
        Unit::Words => (glyphs.iter().map(|g| at(&word, g)).collect(), words.max(1)),
        Unit::Lines => (glyphs.iter().map(|g| g.line).collect(), lines.max(1)),
    }
}

/// Text `n` with its animators applied: a group of glyph paths (each glyph a group when it fades), in document
/// space, painted as [`crate::outline_text`] paints type. `None` when `n` isn't text or has no animator.
pub fn animate(n: &Node) -> Option<Node> {
    let NodeKind::Text(t) = &n.kind else { return None };
    let anims = animators(&n.appearance.effects);
    if anims.is_empty() {
        return None;
    }
    Some(animated_glyphs(n, t, &anims))
}

fn animated_glyphs(n: &Node, t: &TextObject, anims: &[Animator]) -> Node {
    let layout = splinx_text::layout(splinx_text::FontDb::global(), t);
    let text = t.plain_text();
    let (below, above) = n.appearance.split_contents();
    // per animator: each glyph's unit and the unit count, and the shuffled order
    let per: Vec<(Vec<usize>, usize, Option<Vec<usize>>)> = anims
        .iter()
        .map(|a| {
            let (u, count) = units(&text, &layout.glyphs, layout.lines.len(), a.unit);
            let order = a.random.map(|seed| selectors::random_order(count, seed));
            (u, count, order)
        })
        .collect();
    let mut children: Vec<Arc<Node>> = Vec::with_capacity(layout.glyphs.len());
    // tracking: how far each animator has pushed the glyphs so far on the current line (spaces count too)
    let mut pushed = vec![0.0f64; anims.len()];
    let mut line = usize::MAX;
    let base_z = n.place3d.map_or(0.0, |p| p.z);
    let tracks = anims.iter().any(|a| a.tracking != 0.0);
    for (gi, g) in layout.glyphs.iter().enumerate() {
        if g.line != line {
            line = g.line;
            pushed.iter_mut().for_each(|p| *p = 0.0);
        }
        let shift: Vec<f64> = pushed.clone();
        if tracks {
            for (k, (a, (u, count, order))) in anims.iter().zip(&per).enumerate() {
                pushed[k] += a.selection(u[gi], *count, order.as_deref(), 6) * a.tracking;
            }
        }
        if g.outline.elements().is_empty() {
            continue;
        }
        let dir = Vec2::new(g.angle.cos(), g.angle.sin());
        let pivot = g.origin + dir * (g.advance / 2.0);
        let mut m = Affine::IDENTITY;
        let mut fade = 1.0f64;
        let mut depth = 0.0f64;
        let mut look = t.runs.get(g.run).map(|r| r.style.appearance()).unwrap_or_default();
        for (k, (a, (u, count, order))) in anims.iter().zip(&per).enumerate() {
            let i = u[gi];
            let sel = |dim| a.selection(i, *count, order.as_deref(), dim);
            let (sx, sy, sr, ss, so) = if a.wiggly.is_some() {
                (sel(0), sel(1), sel(2), sel(3), sel(4))
            } else {
                let v = sel(0);
                (v, v, v, v, v)
            };
            let local = Affine::translate(Vec2::new(sx * a.dx, sy * a.dy) + dir * shift[k])
                * Affine::translate(pivot.to_vec2())
                * Affine::rotate(-(sr * a.rotation).to_radians())
                * Affine::scale((1.0 + ss * (a.scale - 1.0)).max(0.0))
                * Affine::translate(-pivot.to_vec2());
            m = local * m;
            fade *= (1.0 + so * (a.opacity - 1.0)).clamp(0.0, 1.0);
            if a.fill.is_some() || a.stroke.is_some() {
                recolour(&mut look, a.fill.as_ref(), a.stroke.as_ref(), sel(5).clamp(0.0, 1.0));
            }
            depth += sel(7) * a.z;
        }
        if fade <= 1e-4 {
            continue;
        }
        let path = PathData::from_bezpath(&g.outline).transformed(t.xf * m);
        let run = look;
        let leaf = |look: Appearance| Arc::new(Node::path(n.id, path.clone(), look));
        let own = |items: &[AppearanceItem]| Appearance { items: items.to_vec(), ..Default::default() };
        let mut parts: Vec<Arc<Node>> = vec![];
        if !below.is_empty() {
            parts.push(leaf(own(below)));
        }
        parts.push(leaf(run));
        if !above.is_empty() {
            parts.push(leaf(own(above)));
        }
        let mut glyph = if parts.len() == 1 && fade >= 1.0 - 1e-6 {
            parts.pop().unwrap_or_else(|| leaf(Appearance::default()))
        } else {
            let mut gnode = Node::group(n.id, parts);
            gnode.opacity = fade as f32;
            Arc::new(gnode)
        };
        // a depth of its own: a 3D scene places each glyph by it
        if depth != 0.0 {
            let place = Some(splinx_doc::Place3d { z: base_z + depth, face: n.place3d.is_some_and(|p| p.face) });
            let g = Arc::make_mut(&mut glyph);
            g.place3d = place;
            // a faded glyph is a group, which a scene opens: its parts carry the depth too
            for part in g.children_mut().into_iter().flatten() {
                Arc::make_mut(part).place3d = place;
            }
        }
        children.push(glyph);
    }
    Node::group(n.id, children)
}

/// Mix the solid fills and strokes of `look` a share `f` of the way to `fill` and `stroke` (in OKLab).
fn recolour(look: &mut Appearance, fill: Option<&splinx_doc::color::Color>, stroke: Option<&splinx_doc::color::Color>, f: f64) {
    use splinx_doc::color::Paint;
    if f <= 0.0 {
        return;
    }
    for item in &mut look.items {
        let (paint, to) = match item {
            AppearanceItem::Fill(x) => (&mut x.paint, fill),
            AppearanceItem::Stroke(x) => (&mut x.paint, stroke),
        };
        if let (Some(to), Some(c)) = (to, paint.color()) {
            *paint = Paint::solid(splinx_doc::animation::mix(&c, to, f));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use splinx_doc::{CharStyle, NodeId};
    use splinx_geom::Point;

    fn text(s: &str, params: Value) -> Node {
        let style = CharStyle { size: 40.0, ..Default::default() };
        let mut n = Node::new(NodeId(7), NodeKind::Text(Box::new(TextObject::point(Point::new(10.0, 100.0), s, style))));
        n.appearance.effects.push(Effect { id: ID.into(), params, visible: true });
        n
    }

    fn glyph_centres(n: &Node) -> Vec<(f64, f64, f32)> {
        let g = animate(n).expect("animated");
        g.children()
            .unwrap()
            .iter()
            .map(|c| {
                let b = c.geometric_bounds().unwrap();
                (b.center().x, b.center().y, c.opacity)
            })
            .collect()
    }

    #[test]
    fn a_range_moves_and_fades_only_the_chosen_letters() {
        let plain = glyph_centres(&text("ABCD", json!({"end": 0.0})));
        // the first half of four letters raised 20 pt and faded to a quarter
        let half = glyph_centres(&text("ABCD", json!({"end": 50.0, "smoothness": 0.0, "y": -20.0, "opacity": 25.0})));
        for k in 0..4 {
            let chosen = k < 2;
            assert!((half[k].1 - plain[k].1 - if chosen { -20.0 } else { 0.0 }).abs() < 1e-6, "letter {k}");
            assert!((half[k].2 - if chosen { 0.25 } else { 1.0 }).abs() < 1e-6);
            assert!((half[k].0 - plain[k].0).abs() < 1e-6, "x unchanged");
        }
    }

    #[test]
    fn words_are_units_and_an_offset_slides_the_range() {
        // two words, the range a quarter wide slid by half: only the second word's letters move
        let n = text("ab cd", json!({"based": "words", "end": 25.0, "offset": 50.0, "smoothness": 0.0, "x": 10.0}));
        let plain = glyph_centres(&text("ab cd", json!({"end": 0.0})));
        let moved = glyph_centres(&n);
        let dx: Vec<f64> = moved.iter().zip(&plain).map(|(a, b)| a.0 - b.0).collect();
        assert_eq!(dx.len(), 4, "the space draws nothing");
        assert!(dx[0].abs() < 1e-6 && dx[1].abs() < 1e-6 && (dx[2] - 10.0).abs() < 1e-6 && (dx[3] - 10.0).abs() < 1e-6, "{dx:?}");
    }

    #[test]
    fn animators_stack_and_scale_turns_about_each_glyph() {
        let mut n = text("OO", json!({"scale": 200.0}));
        n.appearance.effects.push(Effect { id: ID.into(), params: json!({"x": 5.0}), visible: true });
        let plain = text("OO", json!({"end": 0.0}));
        let (a, b) = (animate(&n).unwrap(), animate(&plain).unwrap());
        let w = |g: &Node, k: usize| g.children().unwrap()[k].geometric_bounds().unwrap();
        assert!((w(&a, 0).width() - 2.0 * w(&b, 0).width()).abs() < 1e-6, "twice as wide");
        // about its own centre on the baseline: the centre moves only by the second animator's 5 pt
        assert!((w(&a, 1).center().x - w(&b, 1).center().x - 5.0).abs() < 1.5, "the O is near the middle of its advance");
        assert!(animate(&Node::new(NodeId(1), NodeKind::Group { children: vec![], clip: false })).is_none());
    }

    #[test]
    fn colour_tracking_and_depth_follow_the_selection() {
        // the first half of "ABCD" turned orange, spread 10 pt per letter and lifted 30 pt in depth
        let n = text("ABCD", json!({"end": 50.0, "smoothness": 0.0, "fill": "#E8590C", "tracking": 10.0, "z": 30.0}));
        let plain = glyph_centres(&text("ABCD", json!({"end": 0.0})));
        let moved = glyph_centres(&n);
        let dx: Vec<f64> = moved.iter().zip(&plain).map(|(a, b)| ((a.0 - b.0) * 1e6).round() / 1e6).collect();
        assert_eq!(dx, vec![0.0, 10.0, 20.0, 20.0], "each selected letter pushes the ones after it");
        let all = animate(&n).unwrap();
        let glyphs = all.children().unwrap();
        let fill = |g: &Node| g.appearance.fill_paint().color().map(|c| c.to_hex().to_uppercase());
        assert_eq!(fill(&glyphs[0]).as_deref(), Some("#E8590C"));
        assert_ne!(fill(&glyphs[3]).as_deref(), Some("#E8590C"));
        assert_eq!(glyphs[0].place3d.map(|p| p.z), Some(30.0));
        assert_eq!(glyphs[3].place3d, None);
    }

}
