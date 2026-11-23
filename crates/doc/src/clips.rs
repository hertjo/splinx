//! Clips: animated symbols, each instance playing on a clock of its own.
//!
//! A [`Clip`] is a symbol's own animation: tracks on the objects inside the symbol's art, with their own length and
//! loop. Every instance of the symbol plays it at its own time, given by the instance's [`ClipClock`]: it starts at
//! `offset`, runs `rate` times as fast, loops or holds at its ends, or follows a `remap` curve from document time to
//! clip time (a slow-motion stretch, a hold, playing backwards). Three instances of one pulsing dot, started a third
//! of a second apart, are a ripple; editing the clip changes all three.
//!
//! A clip may expose **controls** ([`Control`]): named properties of objects inside it (a title's text, a badge's
//! colour, a bar's length, whether an icon shows) that each instance sets for itself and may key on the Timeline
//! (`control:<name>`), so one lower third or callout serves many places with different words and colours.
//!
//! [`expand`] runs after a frame is posed: each instance of an animated symbol becomes a group holding the symbol's
//! art posed at that instance's clip time with its control values, placed by the instance's transform. The rest
//! pose is untouched.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::animation::{AnimValue, Animation, Ease, Prop};
use crate::{Document, Node, NodeId, NodeKind};

/// How deeply clips may hold clips.
const MAX_DEPTH: usize = 8;

/// A symbol's animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    /// The symbol's name.
    pub symbol: String,
    pub animation: Animation,
    /// What each instance may set for itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<Control>,
}

/// A clip's named control: one property of one object inside the clip, set per instance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    pub name: String,
    /// The object inside the clip's art it sets.
    pub target: NodeId,
    /// The property it sets; none: whether the object shows (a checkbox, 1 or 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<Prop>,
    /// The value an instance has unless it says otherwise (the object's own when the control was made).
    pub default: AnimValue,
}

/// What kind of value a control takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Number,
    Color,
    Text,
    Checkbox,
}

impl ControlKind {
    pub fn name(self) -> &'static str {
        match self {
            ControlKind::Number => "number",
            ControlKind::Color => "color",
            ControlKind::Text => "text",
            ControlKind::Checkbox => "checkbox",
        }
    }
}

impl Control {
    pub fn kind(&self) -> ControlKind {
        match &self.prop {
            None => ControlKind::Checkbox,
            Some(Prop::Text) => ControlKind::Text,
            Some(p) if p.is_color() => ControlKind::Color,
            Some(_) => ControlKind::Number,
        }
    }
}

impl Clip {
    pub fn control(&self, name: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.name == name)
    }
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
    /// The instance's own values of the clip's controls, by name (the rest take the clip's defaults).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, AnimValue>,
}

impl Default for ClipClock {
    fn default() -> Self {
        Self { offset: 0.0, rate: 1.0, looping: None, remap: vec![], values: BTreeMap::new() }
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

    /// The clip instance `n` plays, if it is an instance of one.
    pub fn clip_of(&self, n: &Node) -> Option<&Clip> {
        match &n.kind {
            NodeKind::SymbolInstance { symbol, .. } => self.clip(symbol),
            _ => None,
        }
    }
}

/// Instance `inst`'s value of its clip's control `name` without keys: its own, else the clip's default.
pub fn instance_value(doc: &Document, inst: &Node, name: &str) -> Option<AnimValue> {
    let c = doc.clip_of(inst)?.control(name)?;
    Some(inst.clip.as_ref().and_then(|k| k.values.get(name)).cloned().unwrap_or_else(|| c.default.clone()))
}

/// Instance `inst`'s value of control `c` at document time `t`: keyed on the Timeline (`control:<name>`), else its
/// own, else the clip's default.
fn value_at(rest: &Document, inst: &Node, c: &Control, t: f64) -> AnimValue {
    let keyed = rest.animation.as_deref().and_then(|a| a.track(inst.id, &Prop::Control { name: c.name.clone() })).and_then(|tr| tr.at(t));
    keyed.or_else(|| inst.clip.as_ref().and_then(|k| k.values.get(&c.name)).cloned()).unwrap_or_else(|| c.default.clone())
}

/// `a` (a clip's animation, or none) with the instance's control values as held tracks, and the objects the
/// checkboxes hide.
fn with_controls(a: &Animation, clip: &Clip, rest: &Document, inst: &Node, t: f64) -> (Animation, Vec<NodeId>) {
    let mut a = a.clone();
    let mut hidden = vec![];
    for c in &clip.controls {
        let v = value_at(rest, inst, c, t);
        match &c.prop {
            Some(p) => {
                let tr = a.track_mut(c.target, p);
                tr.keys.clear();
                tr.expr = None;
                tr.set(0.0, v, Some(Ease::Hold));
            }
            None if v.number().is_some_and(|x| x < 0.5) => hidden.push(c.target),
            None => {}
        }
    }
    (a, hidden)
}

/// Replace every instance of an animated symbol in `out` (a frame posed from `rest` at `t`) by the symbol's art
/// posed at the instance's clip time.
pub fn expand(out: &mut Document, rest: &Document, t: f64) {
    if rest.clips.is_empty() {
        return;
    }
    let mut layers = std::mem::take(&mut out.layers);
    expand_list(&mut layers, rest, t, 0, true);
    out.layers = layers;
}

/// Does any clip of `doc` have controls?
pub fn has_controls(doc: &Document) -> bool {
    doc.clips.iter().any(|c| !c.controls.is_empty())
}

/// The still view of `out` (the drawing at rest, or paused): each instance of a clip with controls drawn as the
/// symbol's art as drawn with the instance's control values at `t` (keys of `rest`'s animation), its clip not
/// played. Other instances are left as they are.
pub fn show_controls(out: &mut Document, rest: &Document, t: f64) {
    if !has_controls(rest) {
        return;
    }
    let mut layers = std::mem::take(&mut out.layers);
    expand_list(&mut layers, rest, t, 0, false);
    out.layers = layers;
}

/// Does `n` hold an instance of an animated symbol?
fn holds_clip(n: &Node, rest: &Document) -> bool {
    match &n.kind {
        NodeKind::SymbolInstance { symbol, .. } => rest.clip(symbol).is_some(),
        _ => n.children().is_some_and(|c| c.iter().any(|k| holds_clip(k, rest))),
    }
}

fn expand_list(nodes: &mut [Arc<Node>], rest: &Document, t: f64, depth: usize, play: bool) {
    for n in nodes.iter_mut() {
        if !holds_clip(n, rest) {
            continue;
        }
        if let NodeKind::SymbolInstance { symbol, xf } = &n.kind {
            let (Some(clip), Some(sym)) = (rest.clip(symbol), rest.symbols.iter().find(|s| s.name == *symbol)) else { continue };
            if !play && clip.controls.is_empty() {
                continue;
            }
            let still = Animation::default();
            let base = if play { &clip.animation } else { &still };
            let controlled = (!clip.controls.is_empty()).then(|| with_controls(base, clip, rest, n, t));
            let a = controlled.as_ref().map_or(&clip.animation, |c| &c.0);
            let local = if play { n.clip.clone().unwrap_or_default().local(t, a.duration, a.looping) } else { 0.0 };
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
                expand_list(&mut inner, &own, local, depth + 1, play);
                posed.layers = inner;
            }
            if let Some((_, hidden)) = &controlled {
                for id in hidden {
                    if let Some(h) = posed.node_mut(*id) {
                        h.visible = false;
                    }
                }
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
            expand_list(children, rest, t, depth, play);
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
        let back = ClipClock { offset: 0.0, rate: -1.0, looping: Some(true), ..Default::default() };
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
        d.clips.push(Clip { symbol: "Dot".into(), animation: a, controls: vec![] });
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

    /// Controls: each instance sets the clip's exposed colour, number and checkbox for itself, keys them, and the
    /// still view shows the values without playing the clip.
    #[test]
    fn instances_set_and_key_their_clip_controls() {
        let mut d = Document::new(300.0, 100.0);
        let (dot, ring) = (d.alloc_id(), d.alloc_id());
        let look = Appearance::basic(Paint::solid(Color::rgb(0.0, 0.0, 1.0)), Paint::None, 0.0);
        let art = Node::group(
            d.alloc_id(),
            vec![
                Arc::new(Node::path(dot, shapes::rectangle(kurbo::Rect::new(-5.0, -5.0, 5.0, 5.0)), look.clone())),
                Arc::new(Node::path(ring, shapes::rectangle(kurbo::Rect::new(-9.0, -9.0, 9.0, 9.0)), look)),
            ],
        );
        d.symbols.push(Symbol { name: "Badge".into(), art: Arc::new(art) });
        let mut a = Animation { duration: 1.0, ..Default::default() };
        a.track_mut(dot, &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(dot, &Prop::X).set(1.0, AnimValue::Number(40.0), None);
        let blue = AnimValue::Color(Color::rgb(0.0, 0.0, 1.0));
        let controls = vec![
            Control { name: "Colour".into(), target: dot, prop: Some(Prop::Fill), default: blue },
            Control { name: "Lift".into(), target: dot, prop: Some(Prop::Y), default: AnimValue::Number(0.0) },
            Control { name: "Ring".into(), target: ring, prop: None, default: AnimValue::Number(1.0) },
        ];
        d.clips.push(Clip { symbol: "Badge".into(), animation: a, controls });
        let layer = d.layers[0].id;
        let mut ids = vec![];
        for k in 0..2 {
            let id = d.alloc_id();
            let inst = Node::new(id, NodeKind::SymbolInstance { symbol: "Badge".into(), xf: Affine::translate((50.0 + 100.0 * f64::from(k), 50.0)) });
            d.insert(Some(layer), usize::MAX, inst).unwrap();
            ids.push(id);
        }
        // the second instance: red, lifted 10 pt, no ring; its lift keyed to 30 pt at 1 s
        let red = AnimValue::Color(Color::rgb(1.0, 0.0, 0.0));
        let mut c = ClipClock::default();
        c.values.insert("Colour".into(), red.clone());
        c.values.insert("Lift".into(), AnimValue::Number(-10.0));
        c.values.insert("Ring".into(), AnimValue::Number(0.0));
        d.node_mut(ids[1]).unwrap().clip = Some(c);
        assert_eq!(instance_value(&d, d.node(ids[1]).unwrap(), "Colour"), Some(red.clone()));
        assert_eq!(instance_value(&d, d.node(ids[0]).unwrap(), "Lift"), Some(AnimValue::Number(0.0)), "the default");
        let mut doc_anim = Animation::default();
        let lift = Prop::Control { name: "Lift".into() };
        doc_anim.track_mut(ids[1], &lift).set(0.0, AnimValue::Number(-10.0), Some(Ease::Linear));
        doc_anim.track_mut(ids[1], &lift).set(1.0, AnimValue::Number(-30.0), None);
        d.animation = Some(Box::new(doc_anim.clone()));
        let mut f = doc_anim.frame(&d, 0.5);
        expand(&mut f, &d, 0.5);
        let fill =
            |f: &Document, id: NodeId| f.node(id).unwrap().children().unwrap()[0].children().unwrap()[0].appearance.fill().unwrap().paint.color();
        let dot_at =
            |f: &Document, id: NodeId| f.node(id).unwrap().children().unwrap()[0].children().unwrap()[0].geometric_bounds().unwrap().center();
        assert_eq!(fill(&f, ids[0]), Some(Color::rgb(0.0, 0.0, 1.0)));
        assert_eq!(fill(&f, ids[1]), Some(Color::rgb(1.0, 0.0, 0.0)));
        let (p0, p1) = (dot_at(&f, ids[0]), dot_at(&f, ids[1]));
        assert!((p0.x - 70.0).abs() < 1e-6 && (p0.y - 50.0).abs() < 1e-6, "{p0:?}");
        assert!((p1.x - 170.0).abs() < 1e-6 && (p1.y - 30.0).abs() < 1e-6, "keyed lift halfway: {p1:?}");
        let ring_shown = |f: &Document, id: NodeId| f.node(id).unwrap().children().unwrap()[0].children().unwrap()[1].visible;
        assert!(ring_shown(&f, ids[0]) && !ring_shown(&f, ids[1]));
        // still: the values, the clip not played (the dot where it is drawn)
        let mut still = d.clone();
        show_controls(&mut still, &d, 0.0);
        assert_eq!(fill(&still, ids[1]), Some(Color::rgb(1.0, 0.0, 0.0)));
        let q = dot_at(&still, ids[1]);
        assert!((q.x - 150.0).abs() < 1e-6 && (q.y - 40.0).abs() < 1e-6, "{q:?}");
        let json = serde_json::to_string(&d).unwrap();
        let back: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(back.clips[0].controls.len(), 3, "saved");
        assert_eq!(back.node(ids[1]).unwrap().clip.as_ref().unwrap().values.len(), 3);
    }
}
