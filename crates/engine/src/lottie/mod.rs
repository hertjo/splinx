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
//!
//! **Equation steps** ([`steps`]) are vectors too: a held step is a layer of outlines, a transition a layer per glyph
//! whose motion (the pose's affine at every frame) is keyed, with path keys where an outline morphs and trim paths
//! where a cancel strike draws on.
//!
//! **Camera, echoes, particles.** The document camera is a null layer per depth (its view keyed frame by frame) that
//! every top layer hangs from, so objects at a depth move with its parallax; attached objects stay as drawn. An
//! echo trail is the object again in a precomposition, one layer per copy, its time remapped to run the copy's delay
//! behind and its opacity the copy's. Particles are sampled at every frame like other motion Lottie can't key, a layer per
//! frame; past [`MAX_PARTICLES`] drawings in all they are left out and the export says so.

pub mod keys;
mod shapes;
mod steps;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::animation::{AnimValue, Animation, CameraRig, ECHO, PARTICLES, Prop, echo_params};
use splinx_doc::posecache::PoseCache;
use splinx_doc::{Document, Node, NodeId, NodeKind, RepeatKind};
use splinx_geom::{Affine, Point, Rect, Vec2};

use keys::{Ease, LINEAR, property};

/// Tolerances of the fit: points, degrees, percent, colour channels (0–1).
const TOL_PT: f64 = 0.01;
const TOL_DEG: f64 = 0.01;
const TOL_PCT: f64 = 0.02;
const TOL_RGB: f64 = 0.002;

/// The most particle drawings (particles × frames) written for all emitters together; past it their particles are
/// left out with a warning (each one is a shape group in the file).
pub const MAX_PARTICLES: usize = 60_000;

/// What an export wrote, for the caller.
#[derive(Debug, Default)]
pub struct Summary {
    pub layers: usize,
    pub keyed: usize,
    pub frame_by_frame: usize,
    pub precomps: usize,
    /// Objects written with echo trails.
    pub echoes: usize,
    /// Emitters whose particles were written.
    pub particles: usize,
    /// Particle drawings written so far (against [`MAX_PARTICLES`]).
    pub particle_drawings: usize,
    /// What was left out or approximated, in words.
    pub warnings: Vec<String>,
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
    /// The document camera (the top composition only).
    camera: Option<CameraRig>,
    /// Its null layers: (depth's bits, index).
    cam_nulls: Vec<(u64, i64)>,
    /// The object each layer was written for, beside [`Comp::layers`].
    layer_nodes: Vec<Option<NodeId>>,
    /// The composition's size (precompositions of echoes are three times as large about it).
    size: Vec2,
}

/// The Lottie JSON of `doc`'s animation over its artboard `rect`, `fps` frames a second from `from` to `to`.
pub fn export(doc: &Document, rect: Rect, fps: f64, from: f64, to: f64, name: &str) -> (Value, Summary) {
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let n = ((to - from) * fps + 1e-6).floor() as usize + 1;
    let times: Vec<f64> = (0..n).map(|k| from + k as f64 / fps).collect();
    let mut assets = vec![];
    let mut summary = Summary::default();
    let layers = comp_layers(doc, &anim, &times, (rect.origin().to_vec2(), rect.size().to_vec2()), &mut assets, &mut summary, 0);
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
    (origin, size): (Vec2, Vec2),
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
        camera: if depth == 0 { anim.camera.clone() } else { None },
        cam_nulls: vec![],
        layer_nodes: vec![],
        size,
    };
    c.make_nulls();
    let mut run = Run::default();
    for l in &doc.layers {
        if l.visible {
            c.walk(l, None, &mut run, depth);
        }
    }
    c.flush(&mut run);
    c.attach_camera();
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
        E::Hold | E::Back(_) | E::Elastic { .. } | E::Bounce | E::ExpoIn | E::ExpoOut | E::ExpoInOut | E::Spring { .. } => return None,
    })
}

/// Static art gathered for one shape layer: the shape items (bottom first) under one moving ancestor, at one camera
/// depth.
#[derive(Default)]
struct Run {
    owner: Option<NodeId>,
    items: Vec<Value>,
    /// The camera depth's bits (`u64::MAX`: no camera or attached).
    depth: u64,
    /// The first object in it.
    node: Option<NodeId>,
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

    /// Add a layer written for object `node`.
    fn push(&mut self, layer: Value, node: Option<NodeId>) {
        self.layers.push(layer);
        self.layer_nodes.push(node);
    }

    /// The camera depth `id` is seen at: its own or its nearest ancestor's (0: the page). None without a camera or
    /// for objects attached to it.
    fn cam_depth(&self, id: NodeId) -> Option<f64> {
        let rig = self.camera.as_ref()?;
        let chain = self.doc.ancestry(id).unwrap_or_else(|| vec![id]);
        if chain.iter().any(|a| rig.attached.contains(a)) {
            return None;
        }
        Some(chain.iter().rev().find_map(|a| rig.depths.iter().find(|d| d.0 == *a).map(|d| d.1)).unwrap_or(0.0))
    }

    /// The null layer of the camera's view at `depth`, keyed at every frame (made once).
    fn cam_null(&mut self, depth: f64) -> Option<i64> {
        let rig = self.camera.clone()?;
        if let Some((_, i)) = self.cam_nulls.iter().find(|(d, _)| *d == depth.to_bits()) {
            return Some(*i);
        }
        let to_stage = Affine::translate(-self.origin);
        let from_stage = Affine::translate(self.origin);
        let (mut pos, mut rot, mut scl) = (vec![], vec![], vec![]);
        for t in &self.times {
            let view = self.anim.camera_at(self.doc, *t).and_then(|(c, z, turn)| rig.view(c, z, turn, depth));
            match view {
                Some(a) => {
                    let (p, r, s) = decompose(to_stage * a * from_stage, Point::ZERO);
                    pos.push(p.to_vec());
                    rot.push(r);
                    scl.push(s.to_vec());
                }
                // the camera has reached or passed it: not shown
                None => {
                    pos.push(vec![0.0, 0.0]);
                    rot.push(rot.last().copied().unwrap_or(0.0));
                    scl.push(vec![0.0, 0.0]);
                }
            }
        }
        unwrap(&mut rot);
        let rot: Vec<Vec<f64>> = rot.into_iter().map(|r| vec![r]).collect();
        let ind = self.ind();
        let name = if depth == 0.0 { "Camera".to_string() } else { format!("Camera at depth {depth}") };
        let layer = json!({
            "ddd": 0, "ind": ind, "ty": 3, "nm": name, "sr": 1,
            "ks": {
                "o": {"a": 0, "k": 100},
                "a": {"a": 0, "k": [0, 0]},
                "p": property(&pos, TOL_PT, &self.eases, false),
                "r": property(&rot, TOL_DEG, &self.eases, true),
                "s": property(&scl, TOL_PCT, &self.eases, false),
            },
            "ao": 0, "ip": 0, "op": self.last_frame() + 1.0, "st": 0, "bm": 0,
        });
        self.push(layer, None);
        self.cam_nulls.push((depth.to_bits(), ind));
        Some(ind)
    }

    /// Hang every top layer (one without a parent) from the camera's null for its object's depth.
    fn attach_camera(&mut self) {
        if self.camera.is_none() {
            return;
        }
        // a layer seen at another depth than the object it is parented to (an object with its own depth inside a
        // moving group): parented instead to a copy of that object's chain of nulls hung from its own depth's view
        let index: HashMap<i64, usize> = self.layers.iter().enumerate().filter_map(|(i, l)| Some((l.get("ind")?.as_i64()?, i))).collect();
        let depth_of = |c: &Self, i: usize| c.layer_nodes[i].map(|n| c.cam_depth(n).map(f64::to_bits));
        let mut copies: HashMap<(i64, Option<u64>), i64> = HashMap::new();
        for i in 0..self.layers.len() {
            let Some(parent) = self.layers[i].get("parent").and_then(Value::as_i64) else { continue };
            let (Some(own), Some(&pi)) = (depth_of(self, i), index.get(&parent)) else { continue };
            if depth_of(self, pi).is_some_and(|d| d != own) {
                let copy = self.chain_at(parent, own, &index, &mut copies);
                self.layers[i]["parent"] = json!(copy);
            }
        }
        let tops: Vec<(usize, NodeId)> =
            (0..self.layers.len()).filter(|i| self.layers[*i].get("parent").is_none()).filter_map(|i| self.layer_nodes[i].map(|n| (i, n))).collect();
        for (i, node) in tops {
            if let Some(d) = self.cam_depth(node)
                && let Some(p) = self.cam_null(d)
            {
                self.layers[i]["parent"] = json!(p);
            }
        }
    }

    /// A copy of the null layer `ind` and the nulls above it, the topmost hung from the camera's view at `depth`
    /// (none: attached to the camera, so no view): → the copy's index (each made once).
    fn chain_at(&mut self, ind: i64, depth: Option<u64>, index: &HashMap<i64, usize>, copies: &mut HashMap<(i64, Option<u64>), i64>) -> i64 {
        if let Some(c) = copies.get(&(ind, depth)) {
            return *c;
        }
        let mut layer = self.layers[index[&ind]].clone();
        let above = layer.get("parent").and_then(Value::as_i64);
        let me = self.ind();
        layer["ind"] = json!(me);
        if let Some(nm) = layer.get("nm").and_then(Value::as_str) {
            layer["nm"] = json!(format!("{nm} (depth)"));
        }
        let parent = match above {
            Some(a) => Some(self.chain_at(a, depth, index, copies)),
            None => depth.and_then(|d| self.cam_null(f64::from_bits(d))),
        };
        match parent {
            Some(pa) => layer["parent"] = json!(pa),
            None => {
                if let Some(o) = layer.as_object_mut() {
                    o.remove("parent");
                }
            }
        }
        copies.insert((ind, depth), me);
        self.push(layer, None);
        me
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
            self.push(layer, Some(id));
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
        let vals: Vec<Vec<f64>> =
            self.times
                .iter()
                .map(|t| {
                    let o: f64 = chain
                        .iter()
                        .map(|id| {
                            if self.anim.span(*id).is_some_and(|sp| !sp.shows(*t)) {
                                0.0
                            } else {
                                self.number(*id, &Prop::Opacity, *t).clamp(0.0, 1.0)
                            }
                        })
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
            Prop::Effect { effect, .. } => effect != "path.trim" && effect != ECHO,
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
        self.push(layer, run.node.take());
    }

    /// Art of `node` (owned by `owner`) joins the current run, or starts another.
    fn start(&mut self, run: &mut Run, owner: Option<NodeId>, node: NodeId) {
        let depth = self.cam_depth(node).map_or(u64::MAX, f64::to_bits);
        if run.owner != owner || run.depth != depth {
            self.flush(run);
            run.owner = owner;
            run.depth = depth;
        }
        if run.items.is_empty() {
            run.node = Some(node);
        }
    }

    /// Walk `n` in paint order, `owner` the nearest moving object it belongs to.
    fn walk(&mut self, n: &Arc<Node>, owner: Option<NodeId>, run: &mut Run, depth: usize) {
        if !n.visible || self.camera.as_ref().is_some_and(|r| r.node == n.id) {
            // (the camera's frame is what the view fills: not drawn)
            return;
        }
        let owner = if self.animated.contains(&n.id) { Some(n.id) } else { owner };
        let ctx = shapes::Ctx { origin: self.origin, doc: self.doc };
        // an echo trail: copies under the object
        if let Some(e) = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == ECHO)
            && self.animated.contains(&n.id)
            && depth < 8
        {
            self.flush(run);
            self.echoes(n, &e.params, depth);
        }
        // an emitter: its particles above it, the emitter itself hidden unless shown
        if n.appearance.effects.iter().any(|e| e.visible && e.id == PARTICLES) {
            self.flush(run);
            let shown = n
                .appearance
                .effects
                .iter()
                .rev()
                .find(|e| e.visible && e.id == PARTICLES)
                .and_then(|e| e.params.get("emitter"))
                .and_then(Value::as_bool)
                == Some(true);
            if shown {
                let mut bare = (**n).clone();
                bare.appearance.effects.retain(|e| e.id != PARTICLES);
                self.walk(&Arc::new(bare), owner, run, depth);
                self.flush(run);
            }
            self.particles(n);
            return;
        }
        // equation steps: glyph layers with keyed motion
        if self.has_steps(n) {
            self.flush(run);
            if self.equation_steps(n, owner) {
                return;
            }
            self.frame_by_frame(n);
            return;
        }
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
                let mut inner = Run { owner, ..Run::default() };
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
                    self.push(layer, Some(n.id));
                }
            }
            NodeKind::SymbolInstance { symbol, xf } if self.doc.clip(symbol).is_some() && depth < 8 => {
                self.flush(run);
                self.precomp(n, symbol, *xf, owner, depth);
            }
            NodeKind::Repeat(spec) if native_repeat(&spec.kind) => {
                self.start(run, owner, n.id);
                let keyed: Option<&dyn Keyed> = if self.animated.contains(&n.id) { Some(&*self) } else { None };
                let items = shapes::repeat(&ctx, n, spec, keyed);
                run.items.extend(items);
            }
            _ => {
                self.start(run, owner, n.id);
                let keyed: Option<&dyn Keyed> = if self.animated.contains(&n.id) { Some(&*self) } else { None };
                let items = shapes::art(&ctx, n, keyed);
                run.items.extend(items);
            }
        }
    }

    /// `n` written frame by frame: its posed art at each frame, one layer per run of identical frames.
    fn frame_by_frame(&mut self, n: &Node) {
        self.ensure_poses();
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
            only_frames(&mut layer, a, b);
            self.push(layer, Some(n.id));
        }
        self.summary.frame_by_frame += 1;
    }

    /// The frame-by-frame poses (made once).
    fn ensure_poses(&mut self) {
        if self.poses.is_none() {
            let mut cache = PoseCache::new();
            self.poses = Some(self.times.iter().map(|t| cache.pose(&self.anim, self.doc, *t).doc).collect());
        }
    }

    /// The particles of emitter `n`, sampled at every frame: one layer per run of identical frames, shown only for
    /// those. Left out, with a warning, when all emitters together would pass [`MAX_PARTICLES`] drawings.
    fn particles(&mut self, n: &Node) {
        self.ensure_poses();
        let poses = self.poses.take().unwrap_or_default();
        let group = |pose: &Document| -> Option<Arc<Node>> {
            let (parent, at, _) = pose.position(n.id)?;
            pose.children(parent)?.get(at + 1).filter(|g| g.name.as_deref() == Some("Particles")).cloned()
        };
        let drawings: usize = poses.iter().filter_map(group).map(|g| g.children().map_or(0, |c| c.len())).sum();
        if self.summary.particle_drawings + drawings > MAX_PARTICLES {
            self.summary.warnings.push(format!(
                "the particles of {} were left out: {drawings} particle drawings over {} frames (at most {MAX_PARTICLES} in all); lower the rate, life or frame rate, or render video instead",
                name_of(n),
                self.times.len()
            ));
            self.poses = Some(poses);
            return;
        }
        self.summary.particle_drawings += drawings;
        let ctx = shapes::Ctx { origin: self.origin, doc: self.doc };
        let mut runs: Vec<(usize, usize, Vec<Value>)> = vec![];
        for (f, pose) in poses.iter().enumerate() {
            let items = group(pose).map(|g| shapes::art(&ctx, &g, None)).unwrap_or_default();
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
            let mut layer = shape_layer(ind, &format!("{} particles {a}", name_of(n)), items, json!({"a": 0, "k": 100}), self.last_frame());
            only_frames(&mut layer, a, b);
            self.push(layer, Some(n.id));
        }
        self.summary.particles += 1;
    }

    /// The echo trail of `n` (effect numbers `params`): the object alone in a precomposition, once per copy below
    /// it, its time remapped to run its copy's delay behind (so it shows the object as it was then), at its copy's
    /// opacity. Copies are left out before 0 s, as in frames.
    fn echoes(&mut self, n: &Node, params: &Value, depth: usize) {
        // keyed settings: the numbers at each frame (the copies the most of them; a copy past the count at 0 %)
        let keyed: Vec<(String, NodeId)> = self
            .anim
            .tracks
            .iter()
            .filter(|tr| tr.node == n.id && (!tr.keys.is_empty() || tr.expr.is_some()))
            .filter_map(|tr| match &tr.prop {
                Prop::Effect { effect, param } if effect == ECHO => Some((param.clone(), tr.node)),
                _ => None,
            })
            .collect();
        let at: Vec<(u32, f64, f64, f64)> = self
            .times
            .iter()
            .map(|t| {
                let mut p = params.clone();
                for (param, id) in &keyed {
                    let v = self.number(*id, &Prop::Effect { effect: ECHO.into(), param: param.clone() }, *t);
                    match p.pointer_mut(param) {
                        Some(slot) => *slot = json!(v),
                        None => {
                            if let (Some(o), Some(k)) = (p.as_object_mut(), param.strip_prefix('/')) {
                                o.insert(k.to_string(), json!(v));
                            }
                        }
                    }
                }
                echo_params(&p)
            })
            .collect();
        let rest = echo_params(params);
        let copies = if keyed.is_empty() { rest.0 } else { at.iter().map(|a| a.0).max().unwrap_or(0) };
        if copies == 0 || (keyed.is_empty() && rest.2 <= 0.0) {
            return;
        }
        let mut own = self.doc.clone();
        for l in &mut own.layers {
            keep_only(l, n.id);
        }
        let (w, h) = (self.size.x.max(1.0), self.size.y.max(1.0));
        let id = format!("echo_{}", self.assets.len() + 1);
        let mut assets = std::mem::take(&mut self.assets);
        let mut summary = std::mem::take(&mut self.summary);
        let layers = comp_layers(
            &own,
            &self.anim,
            &self.times,
            (self.origin - Vec2::new(w, h), Vec2::new(3.0 * w, 3.0 * h)),
            &mut assets,
            &mut summary,
            depth + 1,
        );
        self.assets = assets;
        self.summary = summary;
        let fps = self.fps();
        self.assets.push(json!({"id": id, "nm": format!("{} echo", name_of(n)), "fr": fps, "layers": layers}));
        // the farthest first: Lottie's list is reversed at the end, the nearest copy drawn just under the object
        for k in (1..=copies).rev() {
            // its time runs the delay behind (a time remap: players round a layer's start offset to whole frames)
            let (o, tm, ip) = if keyed.is_empty() {
                let (_, interval, first, decay) = rest;
                let delay = f64::from(k) * interval;
                let tm: Vec<Vec<f64>> = self.times.iter().map(|t| vec![(t - self.times[0] - delay).max(0.0)]).collect();
                (json!({"a": 0, "k": first * decay.powi(k as i32 - 1) * 100.0}), tm, (delay * fps - 1e-6).ceil().max(0.0))
            } else {
                // each frame its own delay and opacity; 0 % before the copy's time begins and past the count
                let mut tm = Vec::with_capacity(at.len());
                let mut o = Vec::with_capacity(at.len());
                for (t, (n_at, interval, first, decay)) in self.times.iter().zip(&at) {
                    let since = t - self.times[0] - f64::from(k) * interval;
                    tm.push(vec![since.max(0.0)]);
                    o.push(vec![if k <= *n_at && since >= -1e-9 { first * decay.powi(k as i32 - 1) * 100.0 } else { 0.0 }]);
                }
                (property(&o, TOL_PCT, &[LINEAR], true), tm, 0.0)
            };
            if ip > self.last_frame() {
                continue;
            }
            let ind = self.ind();
            let layer = json!({
                "ddd": 0, "ind": ind, "ty": 0, "nm": format!("{} echo {k}", name_of(n)), "refId": id, "sr": 1,
                "ks": {
                    "o": o,
                    "a": {"a": 0, "k": [0, 0]},
                    "p": {"a": 0, "k": [-w, -h]},
                    "r": {"a": 0, "k": 0},
                    "s": {"a": 0, "k": [100, 100]},
                },
                "ao": 0, "w": (3.0 * w).ceil() as i64, "h": (3.0 * h).ceil() as i64, "ip": ip, "op": self.last_frame() + 1.0, "st": 0, "bm": 0,
                "tm": property(&tm, 1e-4, &self.eases, true),
            });
            self.push(layer, Some(n.id));
        }
        self.summary.echoes += 1;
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
        let layers =
            comp_layers(&own, a, &local_times, (Vec2::new(-half, -half), Vec2::new(2.0 * half, 2.0 * half)), &mut assets, &mut summary, depth + 1);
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
        self.push(layer, Some(n.id));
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

/// `n` (a layer of a copy of the document) with only object `id` and what holds it shown, and `id`'s echo effect
/// taken off (the art of one echo copy).
fn keep_only(n: &mut Arc<Node>, id: NodeId) -> bool {
    if n.id == id {
        Arc::make_mut(n).appearance.effects.retain(|e| e.id != ECHO);
        return true;
    }
    let mut holds = false;
    n.walk(&mut |d| holds |= d.id == id);
    if !holds {
        if n.visible {
            Arc::make_mut(n).visible = false;
        }
        return false;
    }
    if let Some(children) = Arc::make_mut(n).children_mut() {
        for c in children.iter_mut() {
            keep_only(c, id);
        }
    }
    true
}

/// Show `layer` (written for frames `a` to `b` alone) only on those frames: in at `a`, out at `b + 1`, and its
/// opacity held at 0 from `b + 1`. Players differ on whether a layer still shows at its out point (lottie-web: no;
/// rlottie: yes), and the hold key keeps a layer per frame from being drawn with the next one there.
fn only_frames(layer: &mut Value, a: usize, b: usize) {
    layer["ip"] = json!(a);
    layer["op"] = json!(b + 1);
    layer["ks"]["o"] = json!({"a": 1, "k": [{"t": a, "s": [100], "h": 1}, {"t": b + 1, "s": [0], "h": 1}]});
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
