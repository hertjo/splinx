//! Keyframe velocity (`anim.velocity`) and auto-Bézier keys (`anim.autoBezier`): speeds typed per key side.
//!
//! A stretch from key a to key b (values v_a, v_b, times t_a, t_b) eases along `cubic-bezier(x₁, y₁, x₂, y₂)`. Its
//! speed leaving a is (v_b − v_a)/(t_b − t_a) · y₁/x₁ and arriving at b (v_b − v_a)/(t_b − t_a) · (1 − y₂)/(1 − x₂);
//! a side's *influence* is how far its handle reaches into the stretch's time (x₁, or 1 − x₂). Typing a speed and an
//! influence sets the handle; typing the same speed on both sides of a key makes the motion continuous through it.
//! **Auto-Bézier** gives every inner key the speed of the line from the key before to the key after (influence a
//! third), so the curve passes through the keys without stopping or kinking, as a Catmull-Rom spline does.
//!
//! For position (`prop: "position"`, or x or y of an object moving along a motion path) the change of a stretch is
//! its length along the path, and the speed is along the path, in pt/s; the ease is written to the x and y keys
//! alike so they keep moving together. Each command is one undo step.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{Animation, Ease, Prop};
use splinx_doc::motionpath;

use super::anim_graph::{ease_of_handles, handles};
use super::animation::targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.velocity",
            "Keyframe Velocity",
            [],
            None,
            "{ids?: [id] (the selection), prop: name | \"position\" (along the motion path, x and y together), t: s (the key), speedIn?, speedOut?: units per second (pt/s for position, % per second for opacity), influenceIn?, influenceOut?: % of the stretch's time the handle reaches (33.3 when a side is first set), continuous?: true (the side not given takes the other's speed)} the speed at which the value arrives at and leaves the key, as the stretches' Bézier eases; without speeds or influences it only reads (one undo step) → {prop, keys: [{t, in: {speed, influence} | null, out: …}]}",
            has_doc,
            velocity
        ),
        cmd!(
            "anim.autoBezier",
            "Auto Bézier Keys",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name | \"position\" (every number property; x and y of a motion path together), t?: s (every inner key)} the motion passes through the keys without stopping: each inner key gets the speed of the line from the key before to the key after, on both sides, influence 33.3 % (end keys keep theirs) (one undo step) → {changed, note? when only end keys were named}",
            has_doc,
            auto_bezier
        ),
    ]
}

/// A side of a key: its speed (units per second) and influence (share of the stretch's time, 0–1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub speed: f64,
    pub influence: f64,
}

/// One property's keys as velocity sees them: times, the change over each stretch, the eases.
pub struct Curve {
    pub times: Vec<f64>,
    /// Per stretch: how far the value goes (signed), or the length along the motion path.
    pub change: Vec<f64>,
    pub eases: Vec<Ease>,
    /// The tracks the eases are written to (x and y for position).
    pub props: Vec<Prop>,
}

/// Whether `prop` of `node` is read along its motion path: "position", or x or y when x and y move together.
fn along_path(a: &Animation, node: NodeId, prop: Option<&Prop>) -> bool {
    let both = a.track(node, &Prop::X).is_some() && a.track(node, &Prop::Y).is_some();
    match prop {
        None => true,
        Some(Prop::X | Prop::Y) => both && motionpath::keys(a, node).is_some(),
        Some(_) => false,
    }
}

/// `node`'s curve for `prop` (`None`: position along its motion path).
pub fn curve(a: &Animation, node: NodeId, prop: Option<&Prop>) -> Option<Curve> {
    if along_path(a, node, prop) {
        let keys = motionpath::keys(a, node)?;
        let change = keys.windows(2).map(|w| motionpath::length(&motionpath::stretch(&w[0], &w[1]))).collect();
        let props = [Prop::X, Prop::Y].into_iter().filter(|p| a.track(node, p).is_some()).collect();
        return Some(Curve { times: keys.iter().map(|k| k.t).collect(), change, eases: keys.iter().map(|k| k.ease).collect(), props });
    }
    let tr = a.track(node, prop?)?;
    let vals: Option<Vec<f64>> = tr.keys.iter().map(|k| k.value.number()).collect();
    let vals = vals?;
    Some(Curve {
        times: tr.keys.iter().map(|k| k.t).collect(),
        change: vals.windows(2).map(|w| w[1] - w[0]).collect(),
        eases: tr.keys.iter().map(|k| k.ease).collect(),
        props: vec![prop?.clone()],
    })
}

impl Curve {
    fn rate(&self, k: usize) -> f64 {
        self.change[k] / (self.times[k + 1] - self.times[k]).max(1e-9)
    }

    /// Key `i`'s arriving and leaving sides (`None` where there is no stretch or the stretch isn't a cubic).
    pub fn sides(&self, i: usize) -> (Option<Side>, Option<Side>) {
        let n = self.times.len();
        let arrive = (i > 0 && i < n).then(|| handles(self.eases[i - 1])).flatten().map(|h| {
            let w = (1.0 - h[2]).max(1e-9);
            Side { speed: self.rate(i - 1) * (1.0 - h[3]) / w, influence: w }
        });
        let leave = (i + 1 < n).then(|| handles(self.eases[i])).flatten().map(|h| {
            let w = h[0].max(1e-9);
            Side { speed: self.rate(i) * h[1] / w, influence: w }
        });
        (arrive, leave)
    }

    /// Set key `i`'s sides (each `None` left as it is); a stretch that isn't a cubic starts from linear handles.
    pub fn set(&mut self, i: usize, arrive: Option<Side>, leave: Option<Side>) {
        let base = |e: Ease| handles(e).unwrap_or([1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0]);
        // the handle's height for a speed: the speed over the stretch's mean rate, times its reach (flat when the
        // stretch doesn't change: no speed but zero fits it)
        let lift = |rate: f64, s: Side| if rate.abs() < 1e-12 { 0.0 } else { s.speed / rate * s.influence };
        if let Some(s) = arrive
            && i > 0
            && i < self.times.len()
        {
            let mut h = base(self.eases[i - 1]);
            let w = s.influence.clamp(1e-3, 1.0);
            h[2] = 1.0 - w;
            h[3] = 1.0 - lift(self.rate(i - 1), Side { influence: w, ..s });
            self.eases[i - 1] = ease_of_handles(h);
        }
        if let Some(s) = leave
            && i + 1 < self.times.len()
        {
            let mut h = base(self.eases[i]);
            let w = s.influence.clamp(1e-3, 1.0);
            h[0] = w;
            h[1] = lift(self.rate(i), Side { influence: w, ..s });
            self.eases[i] = ease_of_handles(h);
        }
    }

    /// Auto-Bézier at inner key `i`: the speed from the key before to the key after on both sides, influence ⅓.
    pub fn auto(&mut self, i: usize) -> bool {
        if i == 0 || i + 1 >= self.times.len() {
            return false;
        }
        let speed = (self.change[i - 1] + self.change[i]) / (self.times[i + 1] - self.times[i - 1]).max(1e-9);
        let s = Side { speed, influence: 1.0 / 3.0 };
        self.set(i, Some(s), Some(s));
        true
    }

    /// Write the eases back to the tracks.
    pub fn write_to(&self, a: &mut Animation, node: NodeId) {
        for p in &self.props {
            let tr = a.track_mut(node, p);
            for (k, e) in tr.keys.iter_mut().zip(&self.eases) {
                k.ease = *e;
            }
        }
    }
}

fn prop_param(c: &str, p: &Value, required: bool) -> Result<Option<Option<Prop>>> {
    match p.get("prop").and_then(Value::as_str) {
        Some("position") => Ok(Some(None)),
        Some(name) => Ok(Some(Some(Prop::parse(name).ok_or_else(|| bad(c, format!("prop `{name}`")))?))),
        None if required => Err(bad(c, "prop: a number property or \"position\"")),
        None => Ok(None),
    }
}

fn side_json(s: Option<Side>) -> Value {
    let r = |v: f64| (v * 1e4).round() / 1e4;
    s.map_or(Value::Null, |s| json!({"speed": r(s.speed), "influence": r(s.influence * 100.0)}))
}

/// Opacity is stored 0–1 and spoken in percent.
fn unit(prop: Option<&Prop>) -> f64 {
    if prop == Some(&Prop::Opacity) { 100.0 } else { 1.0 }
}

fn velocity(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.velocity";
    let ids = targets(s, C, p)?;
    let prop = prop_param(C, p, true)?.flatten();
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite()).ok_or_else(|| bad(C, "t: the key's time in seconds"))?;
    let num = |k: &str| -> Result<Option<f64>> {
        p.get(k).map(|v| v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(C, format!("{k} must be a number")))).transpose()
    };
    let (sp_in, sp_out, inf_in, inf_out) = (num("speedIn")?, num("speedOut")?, num("influenceIn")?, num("influenceOut")?);
    for v in [inf_in, inf_out].into_iter().flatten() {
        if !(0.1..=100.0).contains(&v) {
            return Err(bad(C, "influence: 0.1–100 (% of the stretch's time)"));
        }
    }
    let continuous = p.get("continuous").and_then(Value::as_bool) == Some(true);
    let u = unit(prop.as_ref());
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let mut found = vec![];
    for id in &ids {
        let c = curve(&cur, *id, prop.as_ref()).ok_or_else(|| bad(C, format!("object {} has no keys of that property", id.0)))?;
        let i = c.times.iter().position(|kt| (kt - t).abs() < 1e-4).ok_or_else(|| bad(C, format!("object {} has no key at {t} s", id.0)))?;
        found.push((*id, i));
    }
    let report = |a: &Animation| -> Vec<Value> {
        found
            .iter()
            .filter_map(|(id, i)| {
                let c = curve(a, *id, prop.as_ref())?;
                let (ai, lo) = c.sides(*i);
                let scale = |s: Option<Side>| s.map(|s| Side { speed: s.speed * u, ..s });
                Some(json!({"id": id.0, "t": c.times[*i], "in": side_json(scale(ai)), "out": side_json(scale(lo))}))
            })
            .collect()
    };
    let name = prop.as_ref().map_or("position".to_string(), Prop::name);
    if [sp_in, sp_out, inf_in, inf_out].iter().all(Option::is_none) {
        return Ok(json!({"prop": name, "keys": report(&cur)}));
    }
    let keys = s.edit("Keyframe Velocity", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for (id, i) in &found {
            let Some(mut c) = curve(a, *id, prop.as_ref()) else { continue };
            let (ai, lo) = c.sides(*i);
            let pick = |given: Option<f64>, other: Option<f64>, now: Option<Side>| -> Option<f64> {
                given.map(|v| v / u).or(if continuous { other.map(|v| v / u) } else { None }).or(now.map(|s| s.speed))
            };
            let arrive = (sp_in.is_some() || inf_in.is_some() || (continuous && sp_out.is_some())).then(|| Side {
                speed: pick(sp_in, sp_out, ai).unwrap_or(0.0),
                influence: inf_in.map_or(ai.map_or(1.0 / 3.0, |s| s.influence), |v| v / 100.0),
            });
            let leave = (sp_out.is_some() || inf_out.is_some() || (continuous && sp_in.is_some())).then(|| Side {
                speed: pick(sp_out, sp_in, lo).unwrap_or(0.0),
                influence: inf_out.map_or(lo.map_or(1.0 / 3.0, |s| s.influence), |v| v / 100.0),
            });
            c.set(*i, arrive, leave);
            c.write_to(a, *id);
        }
        Ok(report(a))
    })?;
    Ok(json!({"prop": name, "keys": keys}))
}

fn auto_bezier(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.autoBezier";
    let ids = targets(s, C, p)?;
    let only = prop_param(C, p, false)?;
    let at = p.get("t").and_then(Value::as_f64);
    let n = s.edit("Auto Bézier Keys", |d, _| {
        let Some(a) = d.animation.as_deref_mut() else { return Ok(0) };
        let mut changed = 0;
        for id in &ids {
            // which curves: the one named, or every number property (x and y once, along the path when they move together)
            let mut curves: Vec<Option<Prop>> = match &only {
                Some(p) => vec![p.clone()],
                None => {
                    let path = along_path(a, *id, None) && motionpath::keys(a, *id).is_some();
                    let mut v: Vec<Option<Prop>> = if path { vec![None] } else { vec![] };
                    for tr in a.tracks.iter().filter(|tr| tr.node == *id && tr.keys.iter().all(|k| k.value.number().is_some())) {
                        if !(path && matches!(tr.prop, Prop::X | Prop::Y)) {
                            v.push(Some(tr.prop.clone()));
                        }
                    }
                    v
                }
            };
            curves.dedup();
            for pr in curves {
                let Some(mut c) = curve(a, *id, pr.as_ref()) else { continue };
                for i in 1..c.times.len().saturating_sub(1) {
                    if at.is_some_and(|t| (c.times[i] - t).abs() > 1e-4) {
                        continue;
                    }
                    if c.auto(i) {
                        changed += 1;
                    }
                }
                c.write_to(a, *id);
            }
        }
        Ok(changed)
    })?;
    if n == 0 && at.is_some() {
        return Ok(json!({"changed": 0, "note": "no inner key there: the first and last keys keep their one side"}));
    }
    Ok(json!({"changed": n}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn ramp(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        for (t, v) in [(0.0, 0.0), (1.0, 100.0), (3.0, 140.0)] {
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "rotation", "t": t, "value": v, "ease": "smooth"})).unwrap();
        }
        id
    }

    fn v(s: &mut Session, id: u64, prop: &str, t: f64) -> f64 {
        s.execute("anim.valueAt", &json!({"id": id, "prop": prop, "t": t})).unwrap().as_f64().unwrap()
    }

    #[test]
    fn typed_speeds_set_the_handles_and_read_back() {
        let mut s = Session::new();
        let id = ramp(&mut s);
        let r = s.execute("anim.velocity", &json!({"ids": [id], "prop": "rotation", "t": 1})).unwrap();
        assert_eq!(r["keys"][0]["in"], json!({"speed": 0.0, "influence": 33.3333}), "smooth arrives flat: {r}");
        let r = s
            .execute("anim.velocity", &json!({"ids": [id], "prop": "rotation", "t": 1, "speedOut": 60, "influenceOut": 50, "continuous": true}))
            .unwrap();
        assert_eq!(r["keys"][0]["out"], json!({"speed": 60.0, "influence": 50.0}), "{r}");
        assert_eq!(r["keys"][0]["in"]["speed"], 60.0, "continuous: the same speed arriving");
        // the measured speed either side of the key
        let d = 1e-4;
        let before = (v(&mut s, id, "rotation", 1.0) - v(&mut s, id, "rotation", 1.0 - d)) / d;
        let after = (v(&mut s, id, "rotation", 1.0 + d) - v(&mut s, id, "rotation", 1.0)) / d;
        assert!((before - 60.0).abs() < 0.1 && (after - 60.0).abs() < 0.1, "{before} {after}");
        assert!(s.execute("anim.velocity", &json!({"ids": [id], "prop": "rotation", "t": 2})).is_err(), "no key there");
        assert!(s.execute("anim.velocity", &json!({"ids": [id], "prop": "rotation", "t": 1, "influenceIn": 0})).is_err());
    }

    #[test]
    fn auto_bezier_keys_move_through_without_stopping() {
        let mut s = Session::new();
        let id = ramp(&mut s);
        assert_eq!(s.execute("anim.autoBezier", &json!({"ids": [id]})).unwrap()["changed"], 1);
        let r = s.execute("anim.velocity", &json!({"ids": [id], "prop": "rotation", "t": 1})).unwrap();
        // (140 − 0) / (3 − 0) on both sides
        assert_eq!(r["keys"][0]["in"]["speed"], 46.6667);
        assert_eq!(r["keys"][0]["out"]["speed"], 46.6667);
        assert_eq!(s.execute("anim.autoBezier", &json!({"ids": [id], "t": 0})).unwrap()["changed"], 0, "an end key");
    }

    #[test]
    fn position_speed_is_along_the_path_and_keeps_x_and_y_together() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        for (t, x, y) in [(0.0, 0.0, 0.0), (1.0, 30.0, 40.0), (2.0, 90.0, 120.0)] {
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": t, "value": x, "ease": "linear"})).unwrap();
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "y", "t": t, "value": y, "ease": "linear"})).unwrap();
        }
        let r = s.execute("anim.velocity", &json!({"ids": [id], "prop": "position", "t": 0})).unwrap();
        assert_eq!(r["keys"][0]["out"]["speed"], 50.0, "a straight 50 pt in a second: {r}");
        s.execute("anim.velocity", &json!({"ids": [id], "prop": "position", "t": 1, "speedIn": 0, "speedOut": 0})).unwrap();
        // still one path: x and y eased alike
        assert!(s.execute("anim.motionPath", &json!({"ids": [id]})).is_ok());
        let d = 1e-3;
        let p = |s: &mut Session, t: f64| (v(s, id, "x", t), v(s, id, "y", t));
        let (a, b) = (p(&mut s, 1.0 - d), p(&mut s, 1.0));
        assert!(((b.0 - a.0).hypot(b.1 - a.1) / d) < 0.5, "it stops at the key");
    }
}
