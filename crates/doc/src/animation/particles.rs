//! Vector particles: an emitter effect ([`PARTICLES`]) on an object sends out small vector shapes (dots, copies of the
//! object, or a symbol or clip) that fly, fall, turn, grow and fade. Every particle is a closed-form function of the
//! time: its birth time comes from the emission rate, its random numbers from the seed and its index, and where it
//! is at `t` from where the emitter was at its birth, its speed and the gravity, so any frame is drawn on its own
//! (no state is carried from frame to frame, scrubbing and rendering out of order give the same pictures).
//!
//! The numbers are ordinary keyable effect numbers (`effect:motion.particles:/rate`): the rate is integrated over
//! time, and each particle takes the speed, spread, direction, gravity, life, spin, sizes and opacities in effect at
//! its birth, so a change applies to the particles born after it.

use std::sync::Arc;

use kurbo::{Affine, Point, Rect, Vec2};

use super::{Animation, Evaluator, Prop};
use crate::{Document, Node, NodeId, NodeKind};

/// The particles effect's id.
pub const PARTICLES: &str = "motion.particles";

/// The most particles an emitter draws at once.
pub const MAX_PARTICLES: usize = 5000;
/// The most births followed per emitter (a guard for very high rates over long times).
const MAX_BIRTHS: usize = 200_000;

/// The emitter's defaults (also the effect catalogue's).
pub fn particle_defaults() -> serde_json::Value {
    serde_json::json!({
        "shape": "dot", "symbol": "", "from": "point",
        "rate": 20.0, "speed": 120.0, "speedVar": 20.0, "direction": 90.0, "spread": 30.0, "gravity": 0.0,
        "life": 2.0, "lifeVar": 20.0, "spin": 0.0, "size": 8.0, "sizeEnd": 8.0, "opacity": 100.0, "opacityEnd": 0.0,
        "seed": 0, "emitter": false, "prewarm": 0.0
    })
}

/// The numbers that are evaluated at each particle's birth (keyable).
const NUMBERS: [&str; 12] =
    ["speed", "speedVar", "direction", "spread", "gravity", "life", "lifeVar", "spin", "size", "sizeEnd", "opacity", "opacityEnd"];

/// What each particle is.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// A round dot in the emitter's fill colour, `size` across.
    Dot,
    /// A copy of the emitter itself, its larger side `size`.
    Copy,
    /// An instance of a symbol (a clip plays from the particle's birth), its larger side `size`.
    Symbol(String),
}

/// A number in `0..1` from the seed, the emitter, the particle and a channel (splitmix64).
fn rand(seed: u64, node: u64, k: u64, ch: u64) -> f64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ node.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ k.wrapping_mul(0x94D0_49BB_1331_11EB) ^ ch;
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// One particle as it is at some moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// Its index (births counted from 0).
    pub index: usize,
    /// When it was born, seconds.
    pub born: f64,
    /// Where its centre is, page points.
    pub at: Point,
    /// Its turn, degrees (counter-clockwise).
    pub turn: f64,
    /// Its size, points (a dot's diameter, else the larger side).
    pub size: f64,
    /// Its opacity, 0–1.
    pub opacity: f64,
}

impl Animation {
    /// The birth times of the particles of emitter `node` up to `t`: the rate (particles per second) integrated from
    /// the start, a birth wherever the count passes a whole number (the first at the start). The start is 0 s, or
    /// `prewarm` seconds before it: the emitter has then been sending particles out (at its 0 s rate and place) for
    /// that long when the animation begins.
    fn births(&self, ev: &Evaluator, node: NodeId, params: &serde_json::Value, t: f64) -> Vec<f64> {
        let prop = Prop::Effect { effect: PARTICLES.into(), param: "/rate".into() };
        let animated = ev.track(node, &prop).is_some_and(|tr| !tr.keys.is_empty() || tr.expr.is_some());
        let start = -num(params, "prewarm").clamp(0.0, 3600.0);
        let mut out = vec![];
        if !animated {
            let rate = num(params, "rate").clamp(0.0, 10_000.0);
            if rate <= 0.0 || t < start {
                return out;
            }
            let n = (((t - start) * rate).floor() as usize + 1).min(MAX_BIRTHS);
            out.extend((0..n).map(|k| start + k as f64 / rate));
            return out;
        }
        // keyed: the count integrated by the trapezoid rule over steps of 1/240 s, each crossing found linearly
        // (before 0 s the rate is the one at 0 s)
        const DT: f64 = 1.0 / 240.0;
        let rate = |time: f64| ev.number(node, &prop, time.max(0.0)).clamp(0.0, 10_000.0);
        let (mut count, mut prev, mut time) = (0.0_f64, rate(start), start);
        // the next whole count, the birth after the ones made
        let mut k = 1.0;
        out.push(start);
        while time < t && out.len() < MAX_BIRTHS {
            // whole steps from 0 s, so a birth's time doesn't depend on the frame asked for
            let next_t = time + DT;
            let next = rate(next_t);
            let add = 0.5 * (prev + next) * (next_t - time);
            while k <= count + add + 1e-9 && out.len() < MAX_BIRTHS {
                let f = if add > 0.0 { ((k - count) / add).min(1.0) } else { 0.0 };
                let born = time + f * (next_t - time);
                if born > t + 1e-9 {
                    return out;
                }
                out.push(born);
                k += 1.0;
            }
            count += add;
            prev = next;
            time = next_t;
        }
        out
    }

    /// The particles of emitter `node` (an object of `rest` with a visible [`PARTICLES`] effect) alive at `t`,
    /// oldest first.
    pub fn particles(&self, rest: &Document, node: NodeId, t: f64) -> Vec<Particle> {
        let ev = Evaluator::new(self, rest);
        self.particles_with(&ev, rest, node, t)
    }

    fn particles_with(&self, ev: &Evaluator, rest: &Document, node: NodeId, t: f64) -> Vec<Particle> {
        let Some(n) = rest.node(node) else { return vec![] };
        let Some(e) = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == PARTICLES) else { return vec![] };
        let params = merged(&e.params);
        let Some(b) = n.geometric_bounds() else { return vec![] };
        let seed = params.get("seed").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let from_box = params.get("from").and_then(serde_json::Value::as_str) == Some("box");
        // a number at a birth: keyed (or driven by an expression), else the effect's own
        let at_birth = |name: &str, tb: f64| {
            let prop = Prop::Effect { effect: PARTICLES.into(), param: format!("/{name}") };
            match ev.track(node, &prop) {
                Some(tr) if !tr.keys.is_empty() || tr.expr.is_some() => ev.number(node, &prop, tb),
                _ => num(&params, name),
            }
        };
        // before 0 s (prewarm) the emitter is where it is at 0 s
        let at_birth = |name: &str, tb: f64| at_birth(name, tb.max(0.0));
        let mut out = vec![];
        for (k, &tb) in self.births(ev, node, &params, t).iter().enumerate() {
            let age = t - tb;
            // a particle prewarmed before 0 s counts as born at the start of the span
            if age < 0.0 || self.span(node).is_some_and(|sp| !sp.shows(tb.max(0.0))) {
                continue;
            }
            let r = |ch: u64| rand(seed, node.0, k as u64, ch);
            // its life first: a long-lived emitter has far more particles gone than alive, and they need nothing else
            let (life, life_var) = (at_birth("life", tb), at_birth("lifeVar", tb));
            let life = (life * (1.0 + life_var.clamp(0.0, 100.0) / 100.0 * (2.0 * r(1) - 1.0))).max(1e-3);
            if age >= life {
                continue;
            }
            let [speed, speed_var, direction, spread, gravity, _, _, spin, size, size_end, opacity, opacity_end] =
                NUMBERS.map(|name| if name.starts_with("life") { 0.0 } else { at_birth(name, tb) });
            let u = age / life;
            let speed = speed * (1.0 + speed_var.clamp(0.0, 100.0) / 100.0 * (2.0 * r(2) - 1.0));
            let angle = (direction + spread.clamp(0.0, 360.0) * (r(3) - 0.5)).to_radians();
            // where the emitter was at the birth (a random point of its box, or its centre)
            let local = if from_box { Point::new(b.x0 + r(4) * b.width(), b.y0 + r(5) * b.height()) } else { b.center() };
            let origin = self.world_with(ev, rest, node, tb.max(0.0)) * local;
            // the page's y runs down: a direction of 90° is up
            let v = Vec2::new(angle.cos(), -angle.sin()) * speed;
            let at = origin + v * age + Vec2::new(0.0, 0.5 * gravity * age * age);
            let turn = spin * (2.0 * r(6) - 1.0) * age + if spin != 0.0 { 360.0 * r(7) } else { 0.0 };
            let size = (size + (size_end - size) * u).max(0.0);
            let opacity = ((opacity + (opacity_end - opacity) * u) / 100.0).clamp(0.0, 1.0);
            out.push(Particle { index: k, born: tb, at, turn, size, opacity });
        }
        if out.len() > MAX_PARTICLES {
            out.drain(..out.len() - MAX_PARTICLES);
        }
        out
    }

    /// `out` (this animation's frame at `t` of `rest`) with the particles of every object that has a visible
    /// [`PARTICLES`] effect: a group of them just above the emitter (fresh ids after the document's, the same in
    /// every frame). The emitter itself is hidden unless the effect's `emitter` is on.
    pub fn add_particles(&self, rest: &Document, out: &mut Document, t: f64) {
        let mut emitters = vec![];
        for l in &rest.layers {
            l.walk(&mut |n| {
                if n.appearance.effects.iter().any(|e| e.visible && e.id == PARTICLES) {
                    emitters.push(n.id);
                }
            });
        }
        if emitters.is_empty() {
            return;
        }
        let ev = Evaluator::new(self, rest);
        for node in emitters {
            // a hidden emitter shows no particles (nor does one in a hidden group or layer): none worked out
            let hidden = rest.ancestry(node).is_some_and(|ids| ids.iter().any(|a| rest.node(*a).is_some_and(|n| !n.visible)));
            let Some(shown) = out.node(node).cloned() else { continue };
            let Some(e) = rest.node(node).and_then(|n| n.appearance.effects.iter().rev().find(|e| e.visible && e.id == PARTICLES)) else { continue };
            let params = merged(&e.params);
            let shape = match params.get("shape").and_then(serde_json::Value::as_str) {
                Some("copy") => Shape::Copy,
                Some("symbol") => match params.get("symbol").and_then(serde_json::Value::as_str) {
                    Some(s) if rest.symbols.iter().any(|y| y.name == s) => Shape::Symbol(s.to_string()),
                    _ => Shape::Dot,
                },
                _ => Shape::Dot,
            };
            let parts = if hidden { vec![] } else { self.particles_with(&ev, rest, node, t) };
            let mut template = shown.clone();
            template.appearance.effects.retain(|e| e.id != PARTICLES);
            template.visible = true;
            let art_box = template.geometric_bounds().unwrap_or(Rect::new(-0.5, -0.5, 0.5, 0.5));
            let symbol_box = |name: &str| rest.symbols.iter().find(|y| y.name == name).and_then(|y| y.art.geometric_bounds());
            let mut kids: Vec<Arc<Node>> = Vec::with_capacity(parts.len());
            for p in &parts {
                if p.size <= 0.0 || p.opacity <= 0.0 {
                    continue;
                }
                let mut c = match &shape {
                    Shape::Dot => {
                        let r = p.size / 2.0;
                        let path = splinx_geom::shapes::ellipse(Rect::new(p.at.x - r, p.at.y - r, p.at.x + r, p.at.y + r));
                        let mut d = Node::path(NodeId(0), path, template.appearance.clone());
                        if d.appearance.fill().is_none_or(|f| f.paint.is_none()) {
                            let ink = splinx_color::Paint::solid(splinx_color::Color::rgb(0.09, 0.08, 0.24));
                            d.appearance = crate::Appearance::basic(ink, splinx_color::Paint::None, 0.0);
                        }
                        d
                    }
                    Shape::Copy => {
                        let mut d = template.clone();
                        d.transform(place(art_box, p), true);
                        d
                    }
                    Shape::Symbol(name) => {
                        let sb = symbol_box(name).unwrap_or(Rect::new(-0.5, -0.5, 0.5, 0.5));
                        let mut d = Node::new(NodeId(0), NodeKind::SymbolInstance { symbol: name.clone(), xf: place(sb, p) });
                        d.appearance = Default::default();
                        // a clip plays from the particle's birth
                        d.clip = Some(crate::clips::ClipClock { offset: p.born, ..Default::default() });
                        d
                    }
                };
                c.opacity = (f64::from(c.opacity) * p.opacity) as f32;
                kids.push(Arc::new(c));
            }
            let Some((parent, at, _)) = out.position(node) else { continue };
            if !params.get("emitter").and_then(serde_json::Value::as_bool).unwrap_or(false)
                && let Some(n) = out.node_mut(node)
            {
                n.visible = false;
            }
            if kids.is_empty() {
                continue;
            }
            if hidden {
                continue;
            }
            let mut g = Node::group(NodeId(0), kids);
            g.name = Some("Particles".into());
            let g = out.reid(&g);
            let _ = out.insert(parent, at + 1, g);
        }
    }
}

/// The transform that puts art of box `b` at particle `p`: centred on it, turned, its larger side `p.size`.
fn place(b: Rect, p: &Particle) -> Affine {
    let side = b.width().max(b.height()).max(1e-6);
    Affine::translate(p.at.to_vec2()) * Affine::rotate(-p.turn.to_radians()) * Affine::scale(p.size / side) * Affine::translate(-b.center().to_vec2())
}

/// `p` over the defaults.
fn merged(p: &serde_json::Value) -> serde_json::Value {
    let mut out = particle_defaults();
    if let (Some(o), Some(m)) = (out.as_object_mut(), p.as_object()) {
        for (k, v) in m {
            o.insert(k.clone(), v.clone());
        }
    }
    out
}

fn num(p: &serde_json::Value, k: &str) -> f64 {
    p.get(k).and_then(serde_json::Value::as_f64).filter(|v| v.is_finite()).unwrap_or_else(|| particle_defaults()[k].as_f64().unwrap_or(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AnimValue, Ease};
    use crate::{Appearance, Effect};
    use splinx_color::{Color, Paint};
    use splinx_geom::shapes;

    /// A document with a 10 pt dot at (100, 100) carrying the particles effect with `params`.
    fn emitter(params: serde_json::Value) -> (Document, NodeId) {
        let mut d = Document::new(200.0, 200.0);
        let id = d.alloc_id();
        let look = Appearance::basic(Paint::solid(Color::rgb(0.0, 0.0, 1.0)), Paint::None, 0.0);
        let mut n = Node::path(id, shapes::ellipse(Rect::new(95.0, 95.0, 105.0, 105.0)), look);
        n.appearance.effects.push(Effect { id: PARTICLES.into(), params, visible: true });
        let layer = d.layers[0].id;
        d.insert(Some(layer), usize::MAX, n).unwrap();
        (d, id)
    }

    /// Births at k / rate; each particle flies straight up at its speed and falls by ½ g τ², and its numbers are a
    /// function of the time alone (the same frame computed twice, or after another, is the same).
    #[test]
    fn particles_are_a_function_of_time() {
        let p = serde_json::json!({"rate": 10, "speed": 100, "speedVar": 0, "spread": 0, "gravity": 200, "life": 1, "lifeVar": 0});
        let (d, id) = emitter(p);
        let a = Animation { duration: 2.0, ..Default::default() };
        let ps = a.particles(&d, id, 0.55);
        assert_eq!(ps.len(), 6, "born at 0, 0.1, … 0.5");
        let first = ps[0];
        let tau: f64 = 0.55;
        assert!((first.at.x - 100.0).abs() < 1e-9);
        assert!((first.at.y - (100.0 - 100.0 * tau + 100.0 * tau * tau)).abs() < 1e-9, "{:?}", first.at);
        // a particle is gone after its life
        assert_eq!(a.particles(&d, id, 1.55).len(), 10, "born at 0.6 … 1.5");
        assert_eq!(a.particles(&d, id, 0.55), ps, "no state between frames");
        // opacity fades from 100 % to 0 over the life (defaults)
        assert!((first.opacity - (1.0 - tau)).abs() < 1e-9);
    }

    /// Prewarm starts the stream earlier: at 0 s the emitter has been sending particles out for that long (born at
    /// −prewarm + k / rate, flown from where it is at 0 s), and the frames after go on from there.
    #[test]
    fn prewarm_starts_the_stream_earlier() {
        let p = serde_json::json!({"rate": 10, "speed": 100, "speedVar": 0, "spread": 0, "life": 1, "lifeVar": 0, "prewarm": 3});
        let (d, id) = emitter(p);
        let a = Animation { duration: 2.0, ..Default::default() };
        let ps = a.particles(&d, id, 0.0);
        assert_eq!(ps.len(), 10, "{:?}", ps.iter().map(|p| p.born).collect::<Vec<_>>());
        assert!((ps[0].born + 0.9).abs() < 1e-9 && ps[9].born.abs() < 1e-9);
        // the oldest has flown 0.9 s up from the emitter's place
        assert!((ps[0].at.y - (100.0 - 90.0)).abs() < 1e-9, "{:?}", ps[0].at);
        // the same stream later as without prewarm once the first second has passed
        let (d0, id0) = emitter(serde_json::json!({"rate": 10, "speed": 100, "speedVar": 0, "spread": 0, "life": 1, "lifeVar": 0}));
        let late = |d: &Document, id| a.particles(d, id, 1.55).iter().map(|p| (p.born, p.at)).collect::<Vec<_>>();
        let (x, y) = (late(&d, id), late(&d0, id0));
        assert_eq!(x.len(), y.len());
        assert!(x.iter().zip(&y).all(|(p, q)| (p.0 - q.0).abs() < 1e-9 && p.1.distance(q.1) < 1e-6), "{x:?} {y:?}");
        // a keyed rate is prewarmed at its 0 s value
        let mut k = Animation { duration: 2.0, ..Default::default() };
        let prop = Prop::Effect { effect: PARTICLES.into(), param: "/rate".into() };
        k.track_mut(id, &prop).set(0.0, AnimValue::Number(10.0), Some(Ease::Linear));
        k.track_mut(id, &prop).set(1.0, AnimValue::Number(0.0), None);
        let n = k.particles(&d, id, 0.0).len();
        assert!((10..=11).contains(&n), "{n} (one may sit on the end of its life)");
    }

    /// A keyed rate is integrated: 0 → 20 a second over one second gives ten particles after the first.
    #[test]
    fn a_keyed_rate_is_integrated() {
        let (d, id) = emitter(serde_json::json!({"life": 5}));
        let mut a = Animation { duration: 2.0, ..Default::default() };
        let prop = Prop::Effect { effect: PARTICLES.into(), param: "/rate".into() };
        a.track_mut(id, &prop).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &prop).set(1.0, AnimValue::Number(20.0), None);
        let ps = a.particles(&d, id, 1.0);
        assert_eq!(ps.len(), 11, "{:?}", ps.iter().map(|p| p.born).collect::<Vec<_>>());
        // births bunch up as the rate grows: the k-th at sqrt(k / 10)
        assert!((ps[5].born - 0.5f64.sqrt()).abs() < 0.01, "{}", ps[5].born);
    }

    /// Posed frames carry a group of dots just above the emitter, which is hidden.
    #[test]
    fn frames_draw_the_particles_above_the_hidden_emitter() {
        let (d, _) = emitter(serde_json::json!({"rate": 10, "life": 1, "size": 6, "sizeEnd": 6}));
        let a = Animation { duration: 2.0, ..Default::default() };
        let mut out = a.frame(&d, 0.35);
        a.add_particles(&d, &mut out, 0.35);
        let layer = &out.layers[0];
        let kids = layer.children().unwrap();
        assert_eq!(kids.len(), 2);
        assert!(!kids[0].visible, "the emitter is hidden");
        let g = kids[1].children().unwrap();
        assert_eq!(g.len(), 4);
        let b = g[0].geometric_bounds().unwrap();
        let tight = splinx_geom::Shape::bounding_box(&g[0].path_data().unwrap().to_bezpath());
        assert!((tight.width() - 6.0).abs() < 1e-3, "{b:?} {tight:?}");
    }
}
