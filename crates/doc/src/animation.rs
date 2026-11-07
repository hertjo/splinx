//! Keyframe animation: a document's objects moving, turning, scaling, fading and changing colour over time, without a
//! script.
//!
//! An [`Animation`] is a timeline (its length, frame rate, whether it loops) and [`Track`]s: one object's one
//! property ([`Prop`]) with its [`Key`]s, each a time, a value and the [`Ease`] of the stretch that follows it. The
//! document as drawn is the animation's rest pose; [`Animation::frame`] gives the document at a time `t`:
//!
//! - **transform** tracks ([`Prop::X`], [`Prop::Y`], [`Prop::Rotation`], [`Prop::Scale`], [`Prop::ScaleX`],
//!   [`Prop::ScaleY`]) are offsets from the rest pose: the object is moved by (x, y) and turned and scaled about the
//!   centre of its rest bounds, its geometry transformed as Object → Transform would (strokes scale with it);
//! - **value** tracks set what they name: [`Prop::Opacity`] (0–1), [`Prop::Fill`] and [`Prop::Stroke`] (a solid
//!   colour), [`Prop::StrokeWidth`] (pt), or [`Prop::Effect`] (a number in a live effect's parameters, by JSON
//!   pointer: a 3D object's `/rotateY`, its fog's `/fog/smokeTime`).
//!
//! Before its first key a track holds the first value, after its last the last. Between two keys the value moves from
//! one to the next along the first key's ease; colours move in OKLab, so they pass through no muddy greys. Only the
//! animated objects are copied (the rest of the document is shared), so a frame costs about what its objects do.

use kurbo::{Affine, Vec2};
use serde::{Deserialize, Serialize};
use splinx_color::{Color, Paint};

use crate::{Document, NodeId};

/// A document's keyframe animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animation {
    /// Its length in seconds.
    pub duration: f64,
    /// Frames per second (playback and export).
    pub fps: f64,
    /// It plays again from the start when it ends.
    pub looping: bool,
    pub tracks: Vec<Track>,
}

impl Default for Animation {
    fn default() -> Self {
        Self { duration: 5.0, fps: 30.0, looping: false, tracks: vec![] }
    }
}

/// What a track animates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Prop {
    /// Moved right by this many points from the rest pose.
    X,
    /// Moved down by this many points.
    Y,
    /// Turned by this many degrees (counter-clockwise on the page) about its rest centre.
    Rotation,
    /// Scaled by this factor (1: as drawn) about its rest centre.
    Scale,
    ScaleX,
    ScaleY,
    /// Its opacity, 0–1.
    Opacity,
    /// Its fill, a solid colour.
    Fill,
    /// Its stroke's colour.
    Stroke,
    /// Its stroke's width in points.
    StrokeWidth,
    /// A number in a live effect's parameters: the last visible effect with this id, at this JSON pointer.
    Effect {
        effect: String,
        param: String,
    },
}

impl Prop {
    /// Is it one of the transform offsets?
    pub fn is_transform(&self) -> bool {
        matches!(self, Prop::X | Prop::Y | Prop::Rotation | Prop::Scale | Prop::ScaleX | Prop::ScaleY)
    }

    /// Its value when nothing animates it (the rest pose), for the transform offsets.
    pub fn rest(&self) -> f64 {
        match self {
            Prop::Scale | Prop::ScaleX | Prop::ScaleY => 1.0,
            _ => 0.0,
        }
    }

    /// Does it take colours?
    pub fn is_color(&self) -> bool {
        matches!(self, Prop::Fill | Prop::Stroke)
    }

    /// The property a name gives (`x`, `y`, `rotation`, `scale`, `scaleX`, `scaleY`, `opacity`, `fill`, `stroke`,
    /// `strokeWidth`, or `effect:<effect id>:<JSON pointer>`).
    pub fn parse(s: &str) -> Option<Prop> {
        Some(match s {
            "x" => Prop::X,
            "y" => Prop::Y,
            "rotation" | "rotate" => Prop::Rotation,
            "scale" => Prop::Scale,
            "scaleX" => Prop::ScaleX,
            "scaleY" => Prop::ScaleY,
            "opacity" => Prop::Opacity,
            "fill" => Prop::Fill,
            "stroke" => Prop::Stroke,
            "strokeWidth" => Prop::StrokeWidth,
            _ => {
                let rest = s.strip_prefix("effect:")?;
                let (effect, param) = rest.split_once(':')?;
                let param = if param.starts_with('/') { param.to_string() } else { format!("/{}", param.replace('.', "/")) };
                Prop::Effect { effect: effect.to_string(), param }
            }
        })
    }

    /// Its name, as [`Prop::parse`] reads it.
    pub fn name(&self) -> String {
        match self {
            Prop::X => "x".into(),
            Prop::Y => "y".into(),
            Prop::Rotation => "rotation".into(),
            Prop::Scale => "scale".into(),
            Prop::ScaleX => "scaleX".into(),
            Prop::ScaleY => "scaleY".into(),
            Prop::Opacity => "opacity".into(),
            Prop::Fill => "fill".into(),
            Prop::Stroke => "stroke".into(),
            Prop::StrokeWidth => "strokeWidth".into(),
            Prop::Effect { effect, param } => format!("effect:{effect}:{param}"),
        }
    }
}

/// A key's value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AnimValue {
    Number(f64),
    Color(Color),
}

impl AnimValue {
    pub fn number(&self) -> Option<f64> {
        match self {
            AnimValue::Number(n) => Some(*n),
            AnimValue::Color(_) => None,
        }
    }

    pub fn color(&self) -> Option<Color> {
        match self {
            AnimValue::Color(c) => Some(*c),
            AnimValue::Number(_) => None,
        }
    }
}

/// How a value moves from one key to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ease {
    /// At a constant speed.
    Linear,
    /// Starting and ending gently (a cubic ease in and out).
    #[default]
    Smooth,
    /// Starting gently, arriving at speed.
    In,
    /// Starting at speed, arriving gently.
    Out,
    /// Holding the first value until the next key, then jumping.
    Hold,
    /// A cubic Bézier from (0, 0) to (1, 1) through (x1, y1) and (x2, y2), as CSS's `cubic-bezier()`.
    Bezier([f64; 4]),
}

impl Ease {
    /// How far along (0–1, may overshoot with a Bézier) the value is a share `x` of the way in time.
    pub fn at(self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Ease::Linear => x,
            Ease::Smooth => x * x * (3.0 - 2.0 * x),
            Ease::In => x * x * x,
            Ease::Out => 1.0 - (1.0 - x).powi(3),
            Ease::Hold => {
                if x < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
            Ease::Bezier([x1, y1, x2, y2]) => bezier(x, x1, y1, x2, y2),
        }
    }

    /// The ease a name gives: `linear`, `smooth`, `in`, `out`, `hold`, or `cubic-bezier(x1, y1, x2, y2)`.
    pub fn parse(s: &str) -> Option<Ease> {
        Some(match s.trim() {
            "linear" => Ease::Linear,
            "smooth" | "easeInOut" | "ease" => Ease::Smooth,
            "in" | "easeIn" => Ease::In,
            "out" | "easeOut" => Ease::Out,
            "hold" | "step" => Ease::Hold,
            b => {
                let inner = b.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
                let v: Vec<f64> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                if v.len() != 4 {
                    return None;
                }
                Ease::Bezier([v[0].clamp(0.0, 1.0), v[1], v[2].clamp(0.0, 1.0), v[3]])
            }
        })
    }
}

/// `cubic-bezier(x1, y1, x2, y2)` at time `x`: the curve's parameter found by Newton's method (bisection when it
/// stalls), its y returned.
fn bezier(x: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let coord = |t: f64, a: f64, b: f64| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let slope = |t: f64, a: f64, b: f64| 3.0 * a * (1.0 - t) * (1.0 - t) + 6.0 * (b - a) * t * (1.0 - t) + 3.0 * (1.0 - b) * t * t;
    let mut t = x;
    for _ in 0..8 {
        let err = coord(t, x1, x2) - x;
        if err.abs() < 1e-7 {
            return coord(t, y1, y2);
        }
        let d = slope(t, x1, x2);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - err / d).clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    t = x;
    for _ in 0..40 {
        if coord(t, x1, x2) < x {
            lo = t;
        } else {
            hi = t;
        }
        t = 0.5 * (lo + hi);
    }
    coord(t, y1, y2)
}

/// One key: at time `t` (seconds) the property is `value`; `ease` shapes the way to the next key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub t: f64,
    pub value: AnimValue,
    #[serde(default)]
    pub ease: Ease,
}

/// One object's one property over time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub node: NodeId,
    pub prop: Prop,
    /// In time order.
    pub keys: Vec<Key>,
}

impl Track {
    /// Set a key at `t` (replacing one within a frame of it), keeping the keys in order.
    pub fn set(&mut self, t: f64, value: AnimValue, ease: Option<Ease>) {
        const NEAR: f64 = 1e-4;
        match self.keys.iter_mut().find(|k| (k.t - t).abs() < NEAR) {
            Some(k) => {
                k.value = value;
                if let Some(e) = ease {
                    k.ease = e;
                }
            }
            None => {
                self.keys.push(Key { t, value, ease: ease.unwrap_or_default() });
                self.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
            }
        }
    }

    /// The value at time `t`.
    pub fn at(&self, t: f64) -> Option<AnimValue> {
        let first = self.keys.first()?;
        if t <= first.t {
            return Some(first.value.clone());
        }
        let i = self.keys.iter().rposition(|k| k.t <= t)?;
        let a = &self.keys[i];
        let Some(b) = self.keys.get(i + 1) else { return Some(a.value.clone()) };
        let span = (b.t - a.t).max(1e-9);
        let f = a.ease.at((t - a.t) / span);
        Some(match (&a.value, &b.value) {
            (AnimValue::Number(x), AnimValue::Number(y)) => AnimValue::Number(x + (y - x) * f),
            (AnimValue::Color(x), AnimValue::Color(y)) => AnimValue::Color(mix(x, y, f)),
            // a key of the wrong kind holds
            _ => a.value.clone(),
        })
    }
}

/// `a` to `b` a share `f` of the way, in OKLab (straight lines there look even to the eye).
pub fn mix(a: &Color, b: &Color, f: f64) -> Color {
    let lab = |c: &Color| {
        let [r, g, bb] = c.to_rgb().map(f64::from);
        let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let (r, g, bb) = (lin(r), lin(g), lin(bb));
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * bb).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * bb).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * bb).cbrt();
        [
            0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
            1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
            0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
        ]
    };
    let (p, q) = (lab(a), lab(b));
    let [l, aa, bb] = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * f);
    let l_ = (l + 0.396_337_777_4 * aa + 0.215_803_757_3 * bb).powi(3);
    let m_ = (l - 0.105_561_345_8 * aa - 0.063_854_172_8 * bb).powi(3);
    let s_ = (l - 0.089_484_177_5 * aa - 1.291_485_548 * bb).powi(3);
    let gamma = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    };
    let r = gamma(4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_);
    let g = gamma(-1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_);
    let b2 = gamma(-0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701 * s_);
    Color::rgb(r as f32, g as f32, b2 as f32)
}

impl Animation {
    /// The track for `node`'s `prop`, made if missing.
    pub fn track_mut(&mut self, node: NodeId, prop: &Prop) -> &mut Track {
        let i = match self.tracks.iter().position(|t| t.node == node && t.prop == *prop) {
            Some(i) => i,
            None => {
                self.tracks.push(Track { node, prop: prop.clone(), keys: vec![] });
                self.tracks.len() - 1
            }
        };
        &mut self.tracks[i]
    }

    /// The track for `node`'s `prop`, if it has one.
    pub fn track(&self, node: NodeId, prop: &Prop) -> Option<&Track> {
        self.tracks.iter().find(|t| t.node == node && t.prop == *prop)
    }

    /// The time `t` falls on in the animation (wrapped when it loops, else held at the ends).
    pub fn time(&self, t: f64) -> f64 {
        let d = self.duration.max(1e-6);
        if self.looping { t.rem_euclid(d) } else { t.clamp(0.0, d) }
    }

    /// The objects it animates, each once, in the order their tracks first appear.
    pub fn nodes(&self) -> Vec<NodeId> {
        let mut out: Vec<NodeId> = vec![];
        for t in &self.tracks {
            if !out.contains(&t.node) {
                out.push(t.node);
            }
        }
        out
    }

    /// Drop tracks of objects the document no longer has, and empty tracks.
    pub fn prune(&mut self, doc: &Document) {
        self.tracks.retain(|t| !t.keys.is_empty() && doc.node(t.node).is_some());
    }

    /// A number property of `node` at `t` (its rest value without keys).
    pub fn number_at(&self, node: NodeId, prop: &Prop, t: f64) -> f64 {
        self.track(node, prop).and_then(|tr| tr.at(t)).and_then(|v| v.number()).unwrap_or(prop.rest())
    }

    /// The transform `node` (as it is in `rest`) has at `t`: moved, then turned and scaled about the centre of its
    /// rest bounds; the identity when its transform isn't animated.
    pub fn transform_at(&self, rest: &Document, node: NodeId, t: f64) -> Affine {
        let num = |p: Prop| self.number_at(node, &p, t);
        let (dx, dy, rot, s, sx, sy) = (num(Prop::X), num(Prop::Y), num(Prop::Rotation), num(Prop::Scale), num(Prop::ScaleX), num(Prop::ScaleY));
        if dx == 0.0 && dy == 0.0 && rot == 0.0 && s == 1.0 && sx == 1.0 && sy == 1.0 {
            return Affine::IDENTITY;
        }
        let Some(c) = rest.node(node).and_then(|n| n.geometric_bounds()).map(|b| b.center().to_vec2()) else { return Affine::IDENTITY };
        // y points down: a positive angle turns counter-clockwise on the page
        Affine::translate(Vec2::new(dx, dy)) * Affine::translate(c) * Affine::rotate(-rot.to_radians()) * Affine::scale_non_uniform(s * sx, s * sy) * Affine::translate(-c)
    }

    /// `doc` (the rest pose) at time `t` (seconds).
    pub fn frame(&self, doc: &Document, t: f64) -> Document {
        let mut out = doc.clone();
        out.animation = None;
        for node in self.nodes() {
            let num = |p: Prop| self.number_at(node, &p, t);
            let has = |p: Prop| self.track(node, &p).is_some_and(|tr| !tr.keys.is_empty());
            let a = self.transform_at(doc, node, t);
            let Some(n) = out.node_mut(node) else { continue };
            if a != Affine::IDENTITY {
                n.transform(a, true);
            }
            if has(Prop::Opacity) {
                n.opacity = num(Prop::Opacity).clamp(0.0, 1.0) as f32;
            }
            for (prop, fill) in [(Prop::Fill, true), (Prop::Stroke, false)] {
                if let Some(c) = self.track(node, &prop).and_then(|tr| tr.at(t)).and_then(|v| v.color()) {
                    if fill {
                        if let Some(f) = n.appearance.fill_mut() {
                            f.paint = Paint::solid(c);
                        }
                    } else if let Some(st) = n.appearance.stroke_mut() {
                        st.paint = Paint::solid(c);
                    }
                }
            }
            if has(Prop::StrokeWidth)
                && let Some(st) = n.appearance.stroke_mut()
            {
                st.width = num(Prop::StrokeWidth).max(0.0);
            }
            for tr in self.tracks.iter().filter(|tr| tr.node == node) {
                let Prop::Effect { effect, param } = &tr.prop else { continue };
                let Some(v) = tr.at(t).and_then(|v| v.number()) else { continue };
                if let Some(e) = n.appearance.effects.iter_mut().rev().find(|e| e.visible && e.id == *effect) {
                    set_pointer(&mut e.params, param, v);
                }
            }
        }
        out
    }
}

impl Animation {
    /// Auto-key: `node` was edited at time `t` in the document posed there (`before` → `after`, both posed): set the
    /// keys that reproduce the edit: a move (of its oriented box's centre), a turn (of its bounding box's angle), a
    /// scale along its own axes, and new opacity, fill, stroke, stroke width and live-effect numbers. → how many keys.
    pub fn record(&mut self, before: &Document, after: &Document, node: NodeId, t: f64) -> usize {
        let (Some(b), Some(a)) = (before.node(node), after.node(node)) else { return 0 };
        let (Some(ob), Some(oa)) = (before.oriented_bounds(&[node], false), after.oriented_bounds(&[node], false)) else { return 0 };
        let mut n = 0;
        let mut set = |me: &mut Animation, p: Prop, v: AnimValue| {
            me.track_mut(node, &p).set(t, v, None);
            n += 1;
        };
        let (cb, ca) = (ob.to_doc() * ob.rect.center(), oa.to_doc() * oa.rect.center());
        let d = ca - cb;
        if d.x.abs() > 1e-6 {
            let x = self.number_at(node, &Prop::X, t) + d.x;
            set(self, Prop::X, AnimValue::Number(x));
        }
        if d.y.abs() > 1e-6 {
            let y = self.number_at(node, &Prop::Y, t) + d.y;
            set(self, Prop::Y, AnimValue::Number(y));
        }
        let turn = splinx_geom::normalize_deg(a.bbox_angle - b.bbox_angle);
        if turn.abs() > 1e-4 {
            let r = self.number_at(node, &Prop::Rotation, t) + turn;
            set(self, Prop::Rotation, AnimValue::Number(r));
        }
        let ratio = |new: f64, old: f64| if old.abs() > 1e-9 { new / old } else { 1.0 };
        let (rx, ry) = (ratio(oa.rect.width(), ob.rect.width()), ratio(oa.rect.height(), ob.rect.height()));
        if (rx - 1.0).abs() > 1e-4 || (ry - 1.0).abs() > 1e-4 {
            if (rx - ry).abs() < 1e-3 {
                let s = self.number_at(node, &Prop::Scale, t) * rx;
                set(self, Prop::Scale, AnimValue::Number(s));
            } else {
                let (sx, sy) = (self.number_at(node, &Prop::ScaleX, t) * rx, self.number_at(node, &Prop::ScaleY, t) * ry);
                set(self, Prop::ScaleX, AnimValue::Number(sx));
                set(self, Prop::ScaleY, AnimValue::Number(sy));
            }
        }
        if (a.opacity - b.opacity).abs() > 1e-4 {
            set(self, Prop::Opacity, AnimValue::Number(f64::from(a.opacity)));
        }
        let fill = |n: &crate::Node| n.appearance.fill().and_then(|f| f.paint.color());
        if let Some(c) = fill(a).filter(|c| Some(*c) != fill(b)) {
            set(self, Prop::Fill, AnimValue::Color(c));
        }
        let stroke = |n: &crate::Node| n.appearance.stroke().and_then(|s| s.paint.color());
        if let Some(c) = stroke(a).filter(|c| Some(*c) != stroke(b)) {
            set(self, Prop::Stroke, AnimValue::Color(c));
        }
        // a stroke that only scaled with the object isn't a new width
        if let (Some(wa), Some(wb)) = (a.appearance.stroke().map(|s| s.width), b.appearance.stroke().map(|s| s.width)) {
            let scaled = wb * (rx * ry).abs().sqrt();
            if (wa - scaled).abs() > 1e-4 && (wa - wb).abs() > 1e-4 {
                set(self, Prop::StrokeWidth, AnimValue::Number(wa));
            }
        }
        for ea in a.appearance.effects.iter().filter(|e| e.visible) {
            let Some(eb) = b.appearance.effects.iter().find(|e| e.visible && e.id == ea.id) else { continue };
            for (path, v) in numbers(&ea.params) {
                if eb.params.pointer(&path).and_then(serde_json::Value::as_f64) != Some(v) {
                    set(self, Prop::Effect { effect: ea.id.clone(), param: path }, AnimValue::Number(v));
                }
            }
        }
        n
    }
}

/// The numbers in `v` (top level and one level down) by JSON pointer.
fn numbers(v: &serde_json::Value) -> Vec<(String, f64)> {
    let mut out = vec![];
    if let Some(o) = v.as_object() {
        for (k, x) in o {
            if let Some(n) = x.as_f64() {
                out.push((format!("/{k}"), n));
            } else if let Some(inner) = x.as_object() {
                for (k2, x2) in inner {
                    if let Some(n) = x2.as_f64() {
                        out.push((format!("/{k}/{k2}"), n));
                    }
                }
            }
        }
    }
    out
}

/// Set the number at JSON pointer `ptr` in `v`, making objects on the way.
fn set_pointer(v: &mut serde_json::Value, ptr: &str, x: f64) {
    let mut cur = v;
    let parts: Vec<&str> = ptr.trim_start_matches('/').split('/').filter(|p| !p.is_empty()).collect();
    for (i, p) in parts.iter().enumerate() {
        if !cur.is_object() {
            *cur = serde_json::json!({});
        }
        let Some(o) = cur.as_object_mut() else { return };
        if i + 1 == parts.len() {
            o.insert((*p).to_string(), serde_json::json!(x));
            return;
        }
        cur = o.entry((*p).to_string()).or_insert_with(|| serde_json::json!({}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Node};
    use splinx_geom::shapes;

    fn doc_with_square() -> (Document, NodeId) {
        let mut d = Document::new(200.0, 200.0);
        let layer = d.layers[0].id;
        let id = d.alloc_id();
        let look = Appearance::basic(Paint::solid(Color::rgb(1.0, 0.0, 0.0)), Paint::solid(Color::rgb(0.0, 0.0, 0.0)), 1.0);
        let square = Node::path(id, shapes::rectangle(kurbo::Rect::new(40.0, 40.0, 80.0, 80.0)), look);
        d.insert(Some(layer), usize::MAX, square).unwrap();
        (d, id)
    }

    #[test]
    fn eases_start_and_end_where_they_should() {
        for e in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Bezier([0.25, 0.1, 0.25, 1.0])] {
            assert!(e.at(0.0).abs() < 1e-6 && (e.at(1.0) - 1.0).abs() < 1e-6, "{e:?}");
        }
        assert_eq!(Ease::Hold.at(0.99), 0.0);
        assert!((Ease::Smooth.at(0.5) - 0.5).abs() < 1e-9);
        assert!(Ease::In.at(0.5) < 0.2 && Ease::Out.at(0.5) > 0.8);
        // CSS's `ease` is fast early: at a quarter of the time it is ~41 % of the way
        let e = Ease::parse("cubic-bezier(0.25, 0.1, 0.25, 1)").unwrap();
        assert!((e.at(0.25) - 0.4094).abs() < 2e-3, "{}", e.at(0.25));
    }

    #[test]
    fn a_track_holds_before_and_after_and_moves_between() {
        let mut tr = Track { node: NodeId(1), prop: Prop::X, keys: vec![] };
        tr.set(2.0, AnimValue::Number(100.0), Some(Ease::Linear));
        tr.set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        assert_eq!(tr.keys[0].t, 0.0, "kept in time order");
        assert_eq!(tr.at(-1.0), Some(AnimValue::Number(0.0)));
        assert_eq!(tr.at(1.0), Some(AnimValue::Number(50.0)));
        assert_eq!(tr.at(5.0), Some(AnimValue::Number(100.0)));
        // a key at the same time replaces the old one
        tr.set(2.0, AnimValue::Number(80.0), None);
        assert_eq!(tr.keys.len(), 2);
        assert_eq!(tr.at(2.0), Some(AnimValue::Number(80.0)));
    }

    #[test]
    fn a_frame_moves_turns_and_fades_the_object_and_leaves_the_rest_pose() {
        let (doc, id) = doc_with_square();
        let mut a = Animation { duration: 2.0, ..Default::default() };
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::X).set(2.0, AnimValue::Number(100.0), None);
        a.track_mut(id, &Prop::Rotation).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::Rotation).set(2.0, AnimValue::Number(90.0), None);
        a.track_mut(id, &Prop::Opacity).set(2.0, AnimValue::Number(0.25), None);
        let f = a.frame(&doc, 1.0);
        let b = f.node(id).unwrap().geometric_bounds().unwrap();
        // moved 50 pt right; at 45 degrees the 40 pt square's box is 40·√2 wide, still centred on its moved centre
        assert!((b.center().x - 110.0).abs() < 1e-6 && (b.center().y - 60.0).abs() < 1e-6, "{b:?}");
        assert!((b.width() - 40.0 * 2f64.sqrt()).abs() < 1e-6, "{b:?}");
        assert_eq!(f.node(id).unwrap().opacity, 0.25);
        // the document itself is untouched
        assert_eq!(doc.node(id).unwrap().geometric_bounds().unwrap().center().x, 60.0);
    }

    #[test]
    fn colours_pass_through_oklab_and_effect_params_animate() {
        let (mut doc, id) = doc_with_square();
        let n = doc.node_mut(id).unwrap();
        n.appearance.effects.push(crate::Effect {
            id: "threeD.extrude".into(),
            visible: true,
            params: serde_json::json!({"rotateY": 0, "fog": {"smoke": "plume"}}),
        });
        let mut a = Animation::default();
        let (red, blue) = (Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.0, 0.0, 1.0));
        a.track_mut(id, &Prop::Fill).set(0.0, AnimValue::Color(red), Some(Ease::Linear));
        a.track_mut(id, &Prop::Fill).set(1.0, AnimValue::Color(blue), None);
        let smoke = Prop::parse("effect:threeD.extrude:fog.smokeTime").unwrap();
        assert_eq!(smoke, Prop::Effect { effect: "threeD.extrude".into(), param: "/fog/smokeTime".into() });
        a.track_mut(id, &smoke).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &smoke).set(4.0, AnimValue::Number(8.0), None);
        let f = a.frame(&doc, 0.5);
        let n = f.node(id).unwrap();
        let mid = n.appearance.fill().unwrap().paint.color().unwrap().to_rgb();
        // OKLab's middle of red and blue is a clear purple, brighter than RGB's dark (0.5, 0, 0.5)
        assert!(mid[0] > 0.5 && mid[2] > 0.6 && mid[1] > 0.2 && mid[1] < 0.4, "{mid:?}");
        assert_eq!(n.appearance.effects[0].params["fog"]["smokeTime"], serde_json::json!(1.0));
        assert_eq!(n.appearance.effects[0].params["fog"]["smoke"], "plume");
    }

    #[test]
    fn an_edit_at_a_time_becomes_the_keys_that_reproduce_it() {
        let (doc, id) = doc_with_square();
        let mut a = Animation::default();
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(20.0), None);
        // posed at t = 1 (moved 20 right); the user then moves it 30 more, turns it 45° and scales it 2×
        let before = a.frame(&doc, 1.0);
        let mut after = before.clone();
        let c = after.node(id).unwrap().geometric_bounds().unwrap().center().to_vec2();
        let edit = Affine::translate(Vec2::new(30.0, -10.0)) * Affine::translate(c) * Affine::rotate(-45f64.to_radians()) * Affine::scale(2.0) * Affine::translate(-c);
        after.node_mut(id).unwrap().transform(edit, true);
        after.node_mut(id).unwrap().opacity = 0.5;
        let n = a.record(&before, &after, id, 1.0);
        assert_eq!(n, 5, "x, y, rotation, scale, opacity");
        assert!((a.number_at(id, &Prop::X, 1.0) - 50.0).abs() < 1e-6);
        assert!((a.number_at(id, &Prop::Y, 1.0) + 10.0).abs() < 1e-6);
        assert!((a.number_at(id, &Prop::Rotation, 1.0) - 45.0).abs() < 1e-6);
        assert!((a.number_at(id, &Prop::Scale, 1.0) - 2.0).abs() < 1e-6);
        assert_eq!(a.track(id, &Prop::StrokeWidth), None, "the stroke only scaled with it");
        // the frame at t = 1 is now where the user left it
        let f = a.frame(&doc, 1.0);
        let (got, want) = (f.node(id).unwrap().geometric_bounds().unwrap(), after.node(id).unwrap().geometric_bounds().unwrap());
        assert!((got.center() - want.center()).hypot() < 1e-6 && (got.width() - want.width()).abs() < 1e-6, "{got:?} vs {want:?}");
    }

    #[test]
    fn it_saves_and_loads_and_names_round_trip() {
        let (_, id) = doc_with_square();
        let mut a = Animation { looping: true, ..Default::default() };
        a.track_mut(id, &Prop::Scale).set(1.0, AnimValue::Number(2.0), Some(Ease::Bezier([0.4, 0.0, 0.2, 1.0])));
        a.track_mut(id, &Prop::Stroke).set(0.0, AnimValue::Color(Color::rgb(0.0, 0.5, 1.0)), None);
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        for p in ["x", "rotation", "scaleY", "strokeWidth", "effect:threeD.revolve:/rotateY"] {
            assert_eq!(Prop::parse(p).unwrap().name(), p);
        }
        assert!((a.time(7.5) - 2.5).abs() < 1e-9, "loops");
        assert_eq!(Animation::default().time(9.0), 5.0, "holds at the end");
    }
}
