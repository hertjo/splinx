//! Lottie export: a document's animation as Lottie JSON (Bodymovin 5), for web pages and apps.
//!
//! **Sample, then key.** Every animated property is evaluated at every frame by Splinx itself (keys, expressions,
//! parents, followed paths, clip clocks), and each list of values is written as the fewest Lottie keyframes that
//! draw the same frames ([`keys`]): the document's own eases where they fit, a hold key per frame where nothing does
//! (expressions such as a wiggle are baked that way). Nothing is approximated by re-implementing the evaluator.
//!
//! **Layers.** The document is walked in paint order. Each animated object gets a null layer carrying its motion
//! (its transform as anchor, position, rotation and scale about the centre of its rest bounds); its art is drawn
//! by shape layers parented to that null, so a group's animation carries its members, and an object following
//! another (Animation › Parent) is parented to the other's null. Art that doesn't move is gathered into as few shape
//! layers as the stacking order allows. Opacity, fill and stroke colours, stroke widths, Trim Path (Lottie's trim
//! paths) and step and radial repeats (Lottie's repeater) are keyed natively. Clips become precompositions whose
//! time is remapped by the instance's clock. Type is written as glyph outlines; a clip group becomes a masked
//! layer. What changes shape in ways Lottie can't key (other live effects, text animators, grid repeats) is written
//! frame by frame: one layer per run of identical frames, shown only for those frames.

pub mod keys;
mod shapes;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::animation::{AnimValue, Animation, Prop};
use splinx_doc::posecache::PoseCache;
use splinx_doc::{Document, Node, NodeId, NodeKind, RepeatKind};
use splinx_geom::{Affine, Point, Rect, Vec2};

use keys::{Ease, LINEAR, property};

/// Tolerances of the fit: points, degrees, percent, colour channels (0–1).
const TOL_PT: f64 = 0.01;
const TOL_DEG: f64 = 0.01;
const TOL_PCT: f64 = 0.02;
const TOL_RGB: f64 = 0.002;

/// What an export wrote, for the caller.
#[derive(Debug, Default)]
pub struct Summary {
    pub layers: usize,
    pub keyed: usize,
    pub frame_by_frame: usize,
    pub precomps: usize,
}

/// One composition being written: the document, its animation and frames, and where stage coordinates start.
struct Comp<'a> {
    doc: &'a Document,
    anim: Animation,
    /// Frame times (seconds), one per Lottie frame from 0.
    times: Vec<f64>,
    /// Stage coordinates = document coordinates − origin.
    origin: Vec2,
    eases: Vec<Ease>,
    /// Objects with motion of their own.
    animated: Vec<NodeId>,
    /// Their null layers' indices.
    nulls: HashMap<NodeId, i64>,
    layers: Vec<Value>,
    next: i64,
    assets: Vec<Value>,
    summary: Summary,
    /// The frame-by-frame poses, made once and shared.
    poses: Option<Vec<Document>>,
}

/// The Lottie JSON of `doc`'s animation over its artboard `rect`, `fps` frames a second from `from` to `to`.
pub fn export(doc: &Document, rect: Rect, fps: f64, from: f64, to: f64, name: &str) -> (Value, Summary) {
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let n = ((to - from) * fps + 1e-6).floor() as usize + 1;
    let times: Vec<f64> = (0..n).map(|k| from + k as f64 / fps).collect();
    let mut assets = vec![];
    let mut summary = Summary::default();
    let layers = comp_layers(doc, &anim, &times, rect.origin().to_vec2(), &mut assets, &mut summary, 0);
    let op = (n.max(2) - 1) as f64;
    let out = json!({
        "v": "5.7.4",
        "fr": fps,
        "ip": 0,
        "op": op,
        "w": rect.width().round() as i64,
        "h": rect.height().round() as i64,
        "nm": name,
        "ddd": 0,
        "assets": assets,
        "layers": layers,
        "meta": {"g": "Splinx"},
    });
    (out, summary)
}

/// The layers of one composition (the document, or a clip's symbol art for a precomposition).
fn comp_layers(
    doc: &Document,
    anim: &Animation,
    times: &[f64],
    origin: Vec2,
    assets: &mut Vec<Value>,
    summary: &mut Summary,
    depth: usize,
) -> Vec<Value> {
    let mut eases: Vec<Ease> = vec![LINEAR];
    for tr in &anim.tracks {
        for k in &tr.keys {
            let e = ease_cubic(k.ease);
            if let Some(e) = e
                && !eases.contains(&e)
                && eases.len() < 64
            {
                eases.push(e);
            }
        }
    }
    let mut animated: Vec<NodeId> = anim.nodes().into_iter().filter(|id| doc.node(*id).is_some()).collect();
    for p in &anim.parents {
        if doc.node(p.parent).is_some() && !animated.contains(&p.parent) {
            animated.push(p.parent);
        }
    }
    let mut c = Comp {
        doc,
        anim: anim.clone(),
        times: times.to_vec(),
        origin,
        eases,
        animated,
        nulls: HashMap::new(),
        layers: vec![],
        next: 1,
        assets: std::mem::take(assets),
        summary: std::mem::take(summary),
        poses: None,
    };
    c.make_nulls();
    let mut run = Run::default();
    for l in &doc.layers {
        if l.visible {
            c.walk(l, None, &mut run, depth);
        }
    }
    c.flush(&mut run);
    // Lottie draws its first layer on top; nulls draw nothing
    let mut layers = std::mem::take(&mut c.layers);
    layers.reverse();
    *assets = std::mem::take(&mut c.assets);
    *summary = std::mem::take(&mut c.summary);
    summary.layers += layers.len();
    layers
}

/// A Splinx ease as a cubic Bézier (all of them are; a hold has none).
fn ease_cubic(e: splinx_doc::animation::Ease) -> Option<Ease> {
    use splinx_doc::animation::Ease as E;
    Some(match e {
        E::Linear => LINEAR,
        E::Smooth => [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0],
        E::In => [1.0 / 3.0, 0.0, 2.0 / 3.0, 0.0],
        E::Out => [1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0],
        E::Bezier(h) => h,
        // no single cubic draws these: their frames are written as keys of their own
        E::Hold | E::Back(_) | E::Elastic { .. } | E::Bounce | E::Spring { .. } => return None,
    })
}

/// Static art gathered for one shape layer: the shape items (bottom first) under one moving ancestor.
#[derive(Default)]
struct Run {
    owner: Option<NodeId>,
    items: Vec<Value>,
}

/// An affine as Lottie's anchor, position, rotation (degrees, clockwise on screen) and scale (percent) about `c`.
fn decompose(a: Affine, c: Point) -> ([f64; 2], f64, [f64; 2]) {
    let [m0, m1, m2, m3, _, _] = a.as_coeffs();
    let p = a * c;
    let sx = m0.hypot(m1);
    let rot = m1.atan2(m0);
    let det = m0 * m3 - m1 * m2;
    let sy = if sx > 1e-12 { det / sx } else { 0.0 };
    ([p.x, p.y], rot.to_degrees(), [sx * 100.0, sy * 100.0])
}

/// Angles unwrapped so neighbours differ by less than half a turn.
fn unwrap(v: &mut [f64]) {
    for i in 1..v.len() {
        let d = (v[i] - v[i - 1] + 180.0).rem_euclid(360.0) - 180.0;
        v[i] = v[i - 1] + d;
    }
}

impl Comp<'_> {
    fn ind(&mut self) -> i64 {
        let i = self.next;
        self.next += 1;
        i
    }

    fn last_frame(&self) -> f64 {
        (self.times.len().max(2) - 1) as f64
    }

    /// The nearest ancestor of `id` (not itself) with motion of its own.
    fn moving_ancestor(&self, id: NodeId) -> Option<NodeId> {
        let chain = self.doc.ancestry(id)?;
        chain.into_iter().rev().filter(|a| *a != id).find(|a| self.animated.contains(a))
    }

    /// A null layer per animated object, carrying its transform; parented to its Animation parent's null, or to its
    /// nearest moving ancestor's (its transform then includes its parents').
    fn make_nulls(&mut self) {
        let ids = self.animated.clone();
        for id in &ids {
            let ind = self.ind();
            self.nulls.insert(*id, ind);
        }
        for id in ids {
            let Some(n) = self.doc.node(id) else { continue };
            // the anchor: where it turns and scales (the centre, moved by its anchor offset)
            let off = n.anchor.unwrap_or([0.0, 0.0]);
            let c = n.geometric_bounds().map_or(Point::ZERO, |b| b.center()) + Vec2::new(off[0], off[1]);
            let structural = self.moving_ancestor(id);
            let parent = self.anim.parent(id).filter(|p| self.nulls.contains_key(p));
            let (lottie_parent, own) = match (structural, parent) {
                (None, Some(p)) => (Some(p), true),
                (s, _) => (s, false),
            };
            let (mut pos, mut rot, mut scl) = (vec![], vec![], vec![]);
            for t in self.times.clone() {
                let a = if own { self.anim.transform_at(self.doc, id, t) } else { self.anim.world_transform_at(self.doc, id, t) };
                let (p, r, s) = decompose(a, c);
                pos.push(vec![p[0] - self.origin.x, p[1] - self.origin.y]);
                rot.push(r);
                scl.push(s.to_vec());
            }
            unwrap(&mut rot);
            let rot: Vec<Vec<f64>> = rot.into_iter().map(|r| vec![r]).collect();
            let ks = json!({
                "o": {"a": 0, "k": 100},
                "a": {"a": 0, "k": [c.x - self.origin.x, c.y - self.origin.y]},
                "p": property(&pos, TOL_PT, &self.eases, false),
                "r": property(&rot, TOL_DEG, &self.eases, true),
                "s": property(&scl, TOL_PCT, &self.eases, false),
            });
            let mut layer = json!({
                "ddd": 0, "ind": self.nulls[&id], "ty": 3, "nm": format!("{} motion", name_of(n)), "sr": 1,
                "ks": ks, "ao": 0, "ip": 0, "op": self.last_frame() + 1.0, "st": 0, "bm": 0,
            });
            if let Some(p) = lottie_parent {
                layer["parent"] = json!(self.nulls[&p]);
            }
            if layer["ks"]["p"]["a"] == 1 || layer["ks"]["r"]["a"] == 1 || layer["ks"]["s"]["a"] == 1 {
                self.summary.keyed += 1;
            }
            self.layers.push(layer);
        }
    }

    /// The opacity of the art of `owner` at each frame, in percent: the product of its own and its moving
    /// ancestors' animated opacities (0 outside their spans).
    fn opacity_of(&self, owner: Option<NodeId>) -> Option<Value> {
        let mut chain = vec![];
        let mut at = owner;
        while let Some(id) = at {
            // an object with in and out points is at 0 % outside them
            if self.anim.track(id, &Prop::Opacity).is_some_and(|tr| !tr.keys.is_empty() || tr.expr.is_some()) || self.anim.span(id).is_some() {
                chain.push(id);
            }
            at = self.moving_ancestor(id);
        }
        if chain.is_empty() {
            return None;
        }
        let vals: Vec<Vec<f64>> = self
            .times
            .iter()
            .map(|t| {
                let o: f64 = chain
                    .iter()
                    .map(|id| if self.anim.span(*id).is_some_and(|sp| !sp.shows(*t)) { 0.0 } else { self.number(*id, &Prop::Opacity, *t).clamp(0.0, 1.0) })
                    .product();
                vec![o * 100.0]
            })
            .collect();
        Some(property(&vals, TOL_PCT, &self.eases, true))
    }

    fn number(&self, id: NodeId, prop: &Prop, t: f64) -> f64 {
        self.anim.value(self.doc, id, prop, t).and_then(|v| v.number()).unwrap_or(prop.rest())
    }

    /// Per-frame values of a number property of `id`, mapped by `f`.
    fn series(&self, id: NodeId, prop: &Prop, f: impl Fn(f64) -> f64) -> Vec<Vec<f64>> {
        self.times.iter().map(|t| vec![f(self.number(id, prop, *t))]).collect()
    }

    fn has(&self, id: NodeId, prop: &Prop) -> bool {
        self.anim.track(id, prop).is_some_and(|tr| !tr.keys.is_empty() || tr.expr.is_some())
    }

    /// Does `id` change shape in a way Lottie can't key (written frame by frame)?
    fn reshapes(&self, n: &Node) -> bool {
        self.anim.tracks.iter().filter(|tr| tr.node == n.id && (!tr.keys.is_empty() || tr.expr.is_some())).any(|tr| match &tr.prop {
            Prop::Effect { effect, .. } => effect != "path.trim",
            Prop::Repeat { param } => match &n.kind {
                NodeKind::Repeat(spec) => !native_repeat(&spec.kind) || matches!(param.as_str(), "radius" | "startAngle"),
                _ => true,
            },
            Prop::Z | Prop::Text | Prop::Path | Prop::MaskPath => true,
            _ => false,
        })
    }

    /// Close the current run: one shape layer for its art.
    fn flush(&mut self, run: &mut Run) {
        if run.items.is_empty() {
            return;
        }
        let mut items = std::mem::take(&mut run.items);
        items.reverse();
        let ind = self.ind();
        let opacity = self.opacity_of(run.owner).unwrap_or(json!({"a": 0, "k": 100}));
        let mut layer = shape_layer(ind, "Art", items, opacity, self.last_frame());
        if let Some(o) = run.owner {
            layer["parent"] = json!(self.nulls[&o]);
        }
        self.layers.push(layer);
    }

    fn start(&mut self, run: &mut Run, owner: Option<NodeId>) {
        if run.owner != owner {
            self.flush(run);
            run.owner = owner;
        }
    }

    /// Walk `n` in paint order, `owner` the nearest moving object it belongs to.
    fn walk(&mut self, n: &Arc<Node>, owner: Option<NodeId>, run: &mut Run, depth: usize) {
        if !n.visible {
            return;
        }
        let owner = if self.animated.contains(&n.id) { Some(n.id) } else { owner };
        let ctx = shapes::Ctx { origin: self.origin, doc: self.doc };
        // frame by frame
        if self.animated.contains(&n.id) && self.reshapes(n) {
            self.flush(run);
            self.frame_by_frame(n);
            return;
        }
        match &n.kind {
            NodeKind::Layer { children, .. } | NodeKind::Group { children, clip: false } => {
                for c in children {
                    self.walk(c, owner, run, depth);
                }
            }
            NodeKind::Group { children, clip: true } => {
                // a clip group: its own layer, masked by the clipping path
                self.flush(run);
                let mask = children.iter().find_map(|c| match &c.kind {
                    NodeKind::Path { path, clipping: true, .. } => Some(path.clone()),
                    _ => None,
                });
                let mut inner = Run { owner, items: vec![] };
                for c in children.iter().filter(|c| !matches!(c.kind, NodeKind::Path { clipping: true, .. })) {
                    inner.items.extend(shapes::art(&ctx, c, None));
                }
                if !inner.items.is_empty() {
                    let mut items = inner.items;
                    items.reverse();
                    let ind = self.ind();
                    let opacity = self.opacity_of(owner).unwrap_or(json!({"a": 0, "k": 100}));
                    let mut layer = shape_layer(ind, &name_of(n), items, opacity, self.last_frame());
                    if let Some(m) = mask {
                        layer["hasMask"] = json!(true);
                        layer["masksProperties"] = json!([{
                            "inv": false, "mode": "a", "nm": "Clip",
                            "pt": {"a": 0, "k": shapes::path_value(&m, self.origin, 0)},
                            "o": {"a": 0, "k": 100}, "x": {"a": 0, "k": 0},
                        }]);
                    }
                    if let Some(o) = owner {
                        layer["parent"] = json!(self.nulls[&o]);
                    }
                    self.layers.push(layer);
                }
            }
            NodeKind::SymbolInstance { symbol, xf } if self.doc.clip(symbol).is_some() && depth < 8 => {
                self.flush(run);
                self.precomp(n, symbol, *xf, owner, depth);
            }
            NodeKind::Repeat(spec) if native_repeat(&spec.kind) => {
                self.start(run, owner);
                let keyed: Option<&dyn Keyed> = if self.animated.contains(&n.id) { Some(&*self) } else { None };
                let items = shapes::repeat(&ctx, n, spec, keyed);
                run.items.extend(items);
            }
            _ => {
                self.start(run, owner);
                let keyed: Option<&dyn Keyed> = if self.animated.contains(&n.id) { Some(&*self) } else { None };
                let items = shapes::art(&ctx, n, keyed);
                run.items.extend(items);
            }
        }
    }

    /// `n` written frame by frame: its posed art at each frame, one layer per run of identical frames.
    fn frame_by_frame(&mut self, n: &Node) {
        if self.poses.is_none() {
            let mut cache = PoseCache::new();
            self.poses = Some(self.times.iter().map(|t| cache.pose(&self.anim, self.doc, *t).doc).collect());
        }
        let ctx = shapes::Ctx { origin: self.origin, doc: self.doc };
        let mut runs: Vec<(usize, usize, Vec<Value>)> = vec![];
        let poses = self.poses.take().unwrap_or_default();
        for (f, pose) in poses.iter().enumerate() {
            let Some(posed) = pose.node(n.id) else { continue };
            let items = shapes::art(&ctx, posed, None);
            match runs.last_mut() {
                Some((_, end, last)) if *last == items && *end + 1 == f => *end = f,
                _ => runs.push((f, f, items)),
            }
        }
        self.poses = Some(poses);
        for (a, b, items) in runs {
            if items.is_empty() {
                continue;
            }
            let mut items = items;
            items.reverse();
            let ind = self.ind();
            let mut layer = shape_layer(ind, &format!("{} {a}", name_of(n)), items, json!({"a": 0, "k": 100}), self.last_frame());
            layer["ip"] = json!(a);
            layer["op"] = json!(b + 1);
            self.layers.push(layer);
        }
        self.summary.frame_by_frame += 1;
    }

    /// A clip instance: its symbol's animated art as a precomposition, its time remapped by the instance's clock.
    fn precomp(&mut self, n: &Node, symbol: &str, xf: Affine, owner: Option<NodeId>, depth: usize) {
        let (Some(clip), Some(sym)) = (self.doc.clip(symbol), self.doc.symbols.iter().find(|s| s.name == symbol)) else { return };
        let mut own = Document::new(1.0, 1.0);
        own.symbols = self.doc.symbols.clone();
        own.clips = self.doc.clips.clone();
        if let Some(c) = Arc::make_mut(&mut own.layers[0]).children_mut() {
            c.push(sym.art.clone());
        }
        let a = &clip.animation;
        let fps = self.fps();
        let frames = ((a.duration * fps).ceil() as usize).max(1) + 1;
        let local_times: Vec<f64> = (0..frames).map(|k| k as f64 / fps).collect();
        // the art sits about the symbol's origin: the precomposition is a square around it, roomy enough for its motion
        let r = sym.art.geometric_bounds().map_or(100.0, |b| b.x0.abs().max(b.x1.abs()).max(b.y0.abs()).max(b.y1.abs()) * 3.0 + 50.0);
        let half = r.ceil();
        let id = format!("clip_{}", self.assets.len() + 1);
        let mut assets = std::mem::take(&mut self.assets);
        let mut summary = std::mem::take(&mut self.summary);
        let layers = comp_layers(&own, a, &local_times, Vec2::new(-half, -half), &mut assets, &mut summary, depth + 1);
        self.assets = assets;
        self.summary = summary;
        self.assets.push(json!({"id": id, "nm": symbol, "fr": fps, "layers": layers}));
        self.summary.precomps += 1;
        // the clip's time at each document frame, in seconds
        let clock = n.clip.clone().unwrap_or_default();
        let tm: Vec<Vec<f64>> = self.times.iter().map(|t| vec![clock.local(*t, a.duration, a.looping)]).collect();
        let (p, rot, s) = decompose(xf, Point::ZERO);
        let ind = self.ind();
        let mut layer = json!({
            "ddd": 0, "ind": ind, "ty": 0, "nm": name_of(n), "refId": id, "sr": 1,
            "ks": {
                "o": self.opacity_of(owner).unwrap_or(json!({"a": 0, "k": f64::from(n.opacity) * 100.0})),
                "a": {"a": 0, "k": [half, half]},
                "p": {"a": 0, "k": [p[0] - self.origin.x, p[1] - self.origin.y]},
                "r": {"a": 0, "k": rot},
                "s": {"a": 0, "k": s},
            },
            "ao": 0, "w": (2.0 * half) as i64, "h": (2.0 * half) as i64, "ip": 0, "op": self.last_frame() + 1.0, "st": 0, "bm": 0,
            "tm": property(&tm, 1e-4, &self.eases, true),
        });
        if let Some(o) = owner {
            layer["parent"] = json!(self.nulls[&o]);
        }
        self.layers.push(layer);
    }

    fn fps(&self) -> f64 {
        match self.times.as_slice() {
            [a, b, ..] if b > a => 1.0 / (b - a),
            _ => self.anim.fps,
        }
    }
}

/// Can Lottie's repeater draw this arrangement (each copy one fixed transform of the one before)?
fn native_repeat(k: &RepeatKind) -> bool {
    matches!(k, RepeatKind::Step { .. } | RepeatKind::Radial { reverse_overlap: false, .. })
}

fn name_of(n: &Node) -> String {
    n.name.clone().unwrap_or_else(|| format!("{} {}", n.kind_label(), n.id.0))
}

fn shape_layer(ind: i64, name: &str, items: Vec<Value>, opacity: Value, last: f64) -> Value {
    json!({
        "ddd": 0, "ind": ind, "ty": 4, "nm": name, "sr": 1,
        "ks": {
            "o": opacity,
            "r": {"a": 0, "k": 0},
            "p": {"a": 0, "k": [0, 0]},
            "a": {"a": 0, "k": [0, 0]},
            "s": {"a": 0, "k": [100, 100]},
        },
        "ao": 0, "shapes": items, "ip": 0, "op": last + 1.0, "st": 0, "bm": 0,
    })
}

/// The per-frame values the shape writer keys for an animated object.
pub(crate) trait Keyed {
    fn animates(&self, id: NodeId, prop: &Prop) -> bool;
    fn colour(&self, id: NodeId, prop: &Prop) -> Option<Value>;
    fn number_prop(&self, id: NodeId, prop: &Prop, scale: f64, tol: f64) -> Option<Value>;
    fn repeat_series(&self, id: NodeId, f: &dyn Fn(&splinx_doc::RepeatSpec) -> Vec<f64>, tol: f64, scalar: bool) -> Option<Value>;
}

impl Keyed for Comp<'_> {
    fn animates(&self, id: NodeId, prop: &Prop) -> bool {
        self.has(id, prop)
    }

    fn colour(&self, id: NodeId, prop: &Prop) -> Option<Value> {
        if !self.has(id, prop) {
            return None;
        }
        let vals: Vec<Vec<f64>> = self
            .times
            .iter()
            .map(|t| match self.anim.value(self.doc, id, prop, *t) {
                Some(AnimValue::Color(c)) => {
                    let [r, g, b] = c.to_rgb();
                    vec![f64::from(r), f64::from(g), f64::from(b), 1.0]
                }
                _ => vec![0.0, 0.0, 0.0, 1.0],
            })
            .collect();
        Some(property(&vals, TOL_RGB, &self.eases, false))
    }

    fn number_prop(&self, id: NodeId, prop: &Prop, scale: f64, tol: f64) -> Option<Value> {
        self.has(id, prop).then(|| property(&self.series(id, prop, |v| v * scale), tol, &self.eases, true))
    }

    fn repeat_series(&self, id: NodeId, f: &dyn Fn(&splinx_doc::RepeatSpec) -> Vec<f64>, tol: f64, scalar: bool) -> Option<Value> {
        let NodeKind::Repeat(rest) = &self.doc.node(id)?.kind else { return None };
        let vals: Vec<Vec<f64>> = self
            .times
            .iter()
            .map(|t| {
                let mut spec = rest.clone();
                for tr in self.anim.tracks.iter().filter(|tr| tr.node == id) {
                    if let Prop::Repeat { param } = &tr.prop {
                        spec.set_param(param, self.number(id, &tr.prop, *t));
                    }
                }
                f(&spec)
            })
            .collect();
        Some(property(&vals, tol, &self.eases, scalar))
    }
}
