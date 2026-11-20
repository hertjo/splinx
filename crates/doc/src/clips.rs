//! Clips: animated symbols, each instance playing on a clock of its own.
//!
//! A [`Clip`] is a symbol's own animation: tracks on the objects inside the symbol's art, with their own length and
//! loop. Every instance of the symbol plays it at its own time, given by the instance's [`ClipClock`]: it starts at
//! `offset`, runs `rate` times as fast, loops or holds at its ends, or follows a `remap` curve from document time to
//! clip time (a slow-motion stretch, a hold, playing backwards). Three instances of one pulsing dot, started a third
//! of a second apart, are a ripple; editing the clip changes all three.
//!
//! [`expand`] runs after a frame is posed: each instance of an animated symbol becomes a group holding the symbol's
//! art posed at that instance's clip time, placed by the instance's transform. The rest pose is untouched.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::animation::Animation;
use crate::{Document, Node, NodeKind};

/// How deeply clips may hold clips.
const MAX_DEPTH: usize = 8;

/// A symbol's animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    /// The symbol's name.
    pub symbol: String,
    pub animation: Animation,
}

/// An instance's time: where the clip is when the document is at `t`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipClock {
    /// Document time at which the clip starts, seconds.
    pub offset: f64,
    /// Clip seconds per document second (2: twice as fast; negative: backwards).
    pub rate: f64,
    /// Play again from the start at the end (none: as the clip itself says).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub looping: Option<bool>,
    /// Points (document time, clip time), in time order: the clip time between them is interpolated linearly and
    /// held outside them; when given, it replaces offset and rate.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub remap: Vec<[f64; 2]>,
}

impl Default for ClipClock {
    fn default() -> Self {
        Self { offset: 0.0, rate: 1.0, looping: None, remap: vec![] }
    }
}

impl ClipClock {
    /// The clip time at document time `t` for a clip of `duration` that loops if `looping` (unless the clock says).
    pub fn local(&self, t: f64, duration: f64, looping: bool) -> f64 {
        let raw = if self.remap.is_empty() { (t - self.offset) * self.rate } else { remap_at(&self.remap, t) };
        let d = duration.max(1e-6);
        if self.looping.unwrap_or(looping) { raw.rem_euclid(d) } else { raw.clamp(0.0, d) }
    }
}

/// The piecewise-linear remap at `t`.
fn remap_at(points: &[[f64; 2]], t: f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if t <= first[0] {
        return first[1];
    }
    if t >= last[0] {
        return last[1];
    }
    for w in points.windows(2) {
        let ([t0, v0], [t1, v1]) = (w[0], w[1]);
        if t <= t1 {
            let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
            return v0 + (v1 - v0) * f;
        }
    }
    last[1]
}

impl Document {
    /// The clip of symbol `name`, if it is animated.
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.symbol == name)
    }
}

/// Replace every instance of an animated symbol in `out` (a frame posed from `rest` at `t`) by the symbol's art
/// posed at the instance's clip time.
pub fn expand(out: &mut Document, rest: &Document, t: f64) {
    if rest.clips.is_empty() {
        return;
    }
    let mut layers = std::mem::take(&mut out.layers);
    expand_list(&mut layers, rest, t, 0);
    out.layers = layers;
}

/// Does `n` hold an instance of an animated symbol?
fn holds_clip(n: &Node, rest: &Document) -> bool {
    match &n.kind {
        NodeKind::SymbolInstance { symbol, .. } => rest.clip(symbol).is_some(),
        _ => n.children().is_some_and(|c| c.iter().any(|k| holds_clip(k, rest))),
    }
}

fn expand_list(nodes: &mut [Arc<Node>], rest: &Document, t: f64, depth: usize) {
    for n in nodes.iter_mut() {
        if !holds_clip(n, rest) {
            continue;
        }
        if let NodeKind::SymbolInstance { symbol, xf } = &n.kind {
            let (Some(clip), Some(sym)) = (rest.clip(symbol), rest.symbols.iter().find(|s| s.name == *symbol)) else { continue };
            let a = &clip.animation;
            let local = n.clip.clone().unwrap_or_default().local(t, a.duration, a.looping);
            // the symbol's art as a document of its own, posed at the clip time (and its own clips inside it)
            let mut own = Document::new(1.0, 1.0);
            own.symbols = rest.symbols.clone();
            own.clips = rest.clips.clone();
            own.layers[0] = Arc::new({
                let mut l = (*own.layers[0]).clone();
                if let Some(c) = l.children_mut() {
                    c.push(sym.art.clone());
                }
                l
            });
            let mut posed = a.frame(&own, local);
            if depth + 1 < MAX_DEPTH {
                let mut inner = std::mem::take(&mut posed.layers);
                expand_list(&mut inner, &own, local, depth + 1);
                posed.layers = inner;
            }
            let Some(art) = posed.layers[0].children().and_then(|c| c.first()).cloned() else { continue };
            let mut art = (*art).clone();
            art.transform(*xf, true);
            let mut group = (**n).clone();
            group.kind = NodeKind::Group { children: vec![Arc::new(art)], clip: false };
            *n = Arc::new(group);
        } else if depth < MAX_DEPTH
            && let Some(children) = Arc::make_mut(n).children_mut()
        {
            expand_list(children, rest, t, depth);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AnimValue, Ease, Prop};
    use crate::{Appearance, NodeId, Symbol};
    use kurbo::Affine;
    use splinx_color::{Color, Paint};
    use splinx_geom::shapes;

    #[test]
    fn a_clock_offsets_scales_loops_holds_and_remaps() {
        let c = ClipClock { offset: 1.0, rate: 2.0, ..Default::default() };
        assert_eq!(c.local(0.5, 2.0, false), 0.0, "before it starts: its first moment");
        assert_eq!(c.local(1.5, 2.0, false), 1.0);
        assert_eq!(c.local(9.0, 2.0, false), 2.0, "held at its end");
        assert_eq!(c.local(2.5, 2.0, true), 1.0, "3 clip seconds in a 2 s loop");
        let r = ClipClock { remap: vec![[0.0, 0.0], [1.0, 1.0], [3.0, 1.5]], ..Default::default() };
        assert_eq!(r.local(2.0, 2.0, false), 1.25, "half speed after 1 s");
        let back = ClipClock { offset: 0.0, rate: -1.0, looping: Some(true), remap: vec![] };
        assert!((back.local(0.5, 2.0, false) - 1.5).abs() < 1e-12, "backwards, looping");
    }

    #[test]
    fn instances_play_the_clip_each_at_its_own_time() {
        let mut d = Document::new(300.0, 100.0);
        let dot = d.alloc_id();
        let look = Appearance::basic(Paint::solid(Color::rgb(0.0, 0.0, 1.0)), Paint::None, 0.0);
        let art = Node::path(dot, shapes::rectangle(kurbo::Rect::new(-5.0, -5.0, 5.0, 5.0)), look);
        d.symbols.push(Symbol { name: "Dot".into(), art: Arc::new(art) });
        let mut a = Animation { duration: 1.0, ..Default::default() };
        a.track_mut(dot, &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(dot, &Prop::X).set(1.0, AnimValue::Number(40.0), None);
        d.clips.push(Clip { symbol: "Dot".into(), animation: a });
        let layer = d.layers[0].id;
        let mut ids = vec![];
        for (k, offset) in [(0, 0.0), (1, 0.5)] {
            let id = d.alloc_id();
            let mut inst =
                Node::new(id, NodeKind::SymbolInstance { symbol: "Dot".into(), xf: Affine::translate((50.0 + 100.0 * f64::from(k), 50.0)) });
            inst.clip = Some(ClipClock { offset, ..Default::default() });
            d.insert(Some(layer), usize::MAX, inst).unwrap();
            ids.push(id);
        }
        let mut f = Animation::default().frame(&d, 0.75);
        expand(&mut f, &d, 0.75);
        let x = |id: NodeId| f.node(id).unwrap().geometric_bounds().unwrap().center().x;
        // clip times 0.75 and 0.25: 30 and 10 pt along, from 50 and 150
        assert!((x(ids[0]) - 80.0).abs() < 1e-6, "{}", x(ids[0]));
        assert!((x(ids[1]) - 160.0).abs() < 1e-6, "{}", x(ids[1]));
        assert!(matches!(d.node(ids[0]).unwrap().kind, NodeKind::SymbolInstance { .. }), "the rest pose keeps its instances");
    }
}
