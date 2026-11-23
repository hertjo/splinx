//! Motion helpers that write keys: the wiggler (`anim.wiggle`), the smoother (`anim.smooth`) and motion sketch
//! (`anim.sketch`).
//!
//! All three work on one property, or on position (x and y together, so a motion path stays one path), and write
//! keys between two times: the wiggler adds random keys at a set rate on top of the curve, the smoother replaces
//! the keys with the fewest that stay within a tolerance of it, and motion sketch turns a recorded drag (times and
//! points) into keys the same way. The wiggler's keys are auto-Bézier; the smoother's and the sketch's keep the
//! curve's own speed at each key (a cubic Hermite fit), so few keys follow it closely. Speeds are continuous
//! through every key (for position, along the path). Each command is one undo step.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop};

use super::animation::targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.wiggle",
            "Wiggler",
            [],
            None,
            "{ids?: [id] (the selection), prop: name | \"position\" (x and y together), from?: s, to?: s (the first and last key; with one key or none, give both), frequency?: keys per second (5), amount?: how far each key strays, in the property's units (10; opacity in %), seed?: int (0: the same wiggle each time), smooth?: true (auto-Bézier keys; false: linear, a jitter)} random keys on top of the property's curve between from and to: the keys in between are replaced, from and to keep the curve's values, so it wiggles and returns (one undo step) → {keys: added per object}",
            has_doc,
            wiggle
        ),
        cmd!(
            "anim.smooth",
            "Smoother",
            [],
            None,
            "{ids?: [id] (the selection), prop: name | \"position\", from?: s, to?: s (the first and last key), tolerance?: in the property's units (1; position in pt)} replace the keys between from and to with as few smooth keys (each with the curve's speed there) as keep the curve within the tolerance of what it was at every frame: dense or jittery keys (baked, recorded, sketched) become a few smooth ones (one undo step) → {before, after: keys per object}",
            has_doc,
            smooth
        ),
        cmd!(
            "anim.sketch",
            "Motion Sketch",
            [],
            None,
            "{ids?: [id] (one object; the selection), points: [[t, x, y], …] (where its centre was on the page at each time, in time order, at least two), tolerance?: pt (1)} position keys from a recorded drag, as the Timeline's Motion Sketch records one while playing: the fewest smooth keys (each with the drag's speed there) that keep the path within the tolerance of the points; keys of x and y between the first and last time are replaced (one undo step) → {keys, from, to}",
            has_doc,
            sketch
        ),
    ]
}

/// The tracks a request works on: one property, or x and y (`None` prop: position).
fn props_of(prop: Option<&Prop>) -> Vec<Prop> {
    match prop {
        Some(p) => vec![p.clone()],
        None => vec![Prop::X, Prop::Y],
    }
}

fn prop_param(c: &str, p: &Value) -> Result<Option<Prop>> {
    match p.get("prop").and_then(Value::as_str) {
        Some("position") => Ok(None),
        Some(name) => {
            let pr = Prop::parse(name).ok_or_else(|| bad(c, format!("prop `{name}`")))?;
            if pr.is_color() || pr.is_shape() || pr == Prop::Text {
                return Err(bad(c, format!("{name} is not a number")));
            }
            Ok(Some(pr))
        }
        None => Err(bad(c, "prop: a number property or \"position\"")),
    }
}

/// Opacity is stored 0–1 and spoken in percent.
fn unit(prop: &Prop) -> f64 {
    if *prop == Prop::Opacity { 0.01 } else { 1.0 }
}

/// The stretch to work on: from/to as given, else the first and last key of the properties.
fn stretch(c: &str, p: &Value, a: &Animation, id: NodeId, props: &[Prop]) -> Result<(f64, f64)> {
    let times: Vec<f64> = props.iter().filter_map(|pr| a.track(id, pr)).flat_map(|tr| tr.keys.iter().map(|k| k.t)).collect();
    let lo = times.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = times.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let from = p.get("from").and_then(Value::as_f64).or(lo.is_finite().then_some(lo));
    let to = p.get("to").and_then(Value::as_f64).or(hi.is_finite().then_some(hi));
    match (from, to) {
        (Some(f), Some(t)) if f.is_finite() && t.is_finite() && f >= 0.0 && t - f > 1e-3 => Ok((f, t)),
        _ => Err(bad(c, format!("object {}: give from < to (seconds), or keys at two times at least", id.0))),
    }
}

/// The property values of `id` at `t` as frames draw them (keys, expressions, motion path).
fn values_at(a: &Animation, doc: &splinx_doc::Document, id: NodeId, props: &[Prop], t: f64) -> Vec<f64> {
    props.iter().map(|pr| a.value(doc, id, pr, t).and_then(|v| v.number()).unwrap_or(pr.rest())).collect()
}

/// Replace `id`'s keys of `props` strictly between `from` and `to` (and at them) with `keys` (times and values),
/// eased auto-Bézier through the inner ones (for position, along the path); `smooth` false: linear.
fn write_keys(a: &mut Animation, id: NodeId, props: &[Prop], keys: &[(f64, Vec<f64>)], smooth: bool) {
    let (from, to) = (keys[0].0, keys[keys.len() - 1].0);
    for (d, pr) in props.iter().enumerate() {
        let tr = a.track_mut(id, pr);
        tr.keys.retain(|k| k.t < from - 1e-6 || k.t > to + 1e-6);
        for (t, v) in keys {
            tr.set(*t, AnimValue::Number(v[d]), Some(Ease::Linear));
        }
    }
    if smooth {
        let which = if props.len() == 2 { None } else { Some(&props[0]) };
        if let Some(mut c) = super::anim_velocity::curve(a, id, which) {
            for i in 1..c.times.len().saturating_sub(1) {
                if c.times[i] > from + 1e-6 && c.times[i] < to - 1e-6 {
                    c.auto(i);
                }
            }
            c.write_to(a, id);
        }
    }
}

/// A random number in −1..1 from a seed, an object, a dimension and a step: the same every time.
fn noise(seed: u64, id: NodeId, d: usize, k: u64) -> f64 {
    let mut x =
        seed ^ id.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (d as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ k.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

fn wiggle(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.wiggle";
    let ids = targets(s, C, p)?;
    let prop = prop_param(C, p)?;
    let props = props_of(prop.as_ref());
    let freq = p.get("frequency").and_then(Value::as_f64).unwrap_or(5.0);
    if !(0.1..=60.0).contains(&freq) {
        return Err(bad(C, "frequency: 0.1–60 keys per second"));
    }
    let amount = p.get("amount").and_then(Value::as_f64).unwrap_or(10.0);
    if !amount.is_finite() || amount < 0.0 {
        return Err(bad(C, "amount: a distance ≥ 0 in the property's units"));
    }
    let seed = p.get("seed").and_then(Value::as_u64).unwrap_or(0);
    let smooth_on = p.get("smooth").and_then(Value::as_bool) != Some(false);
    let doc = s.doc()?.doc.clone();
    let cur = doc.animation.as_deref().cloned().unwrap_or_default();
    let mut plan = vec![];
    for id in &ids {
        let (from, to) = stretch(C, p, &cur, *id, &props)?;
        let n = ((to - from) * freq).ceil() as u64;
        let mut keys = vec![(from, values_at(&cur, &doc, *id, &props, from))];
        for k in 1..n {
            let t = from + k as f64 / freq;
            let mut v = values_at(&cur, &doc, *id, &props, t);
            for (d, x) in v.iter_mut().enumerate() {
                *x += noise(seed, *id, d, k) * amount * unit(&props[d]);
            }
            keys.push((t, v));
        }
        keys.push((to, values_at(&cur, &doc, *id, &props, to)));
        plan.push((*id, keys));
    }
    let out = s.edit("Wiggler", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for (id, keys) in &plan {
            write_keys(a, *id, &props, keys, smooth_on);
        }
        a.duration = a.duration.max(plan.iter().map(|(_, k)| k[k.len() - 1].0).fold(0.0, f64::max));
        Ok(plan.iter().map(|(id, k)| json!({"id": id.0, "added": k.len() - 2})).collect::<Vec<_>>())
    })?;
    Ok(json!({"keys": out}))
}

/// A fitted key: its time, its values, and its velocity there (units per second, per property).
pub type Fit = (f64, Vec<f64>, Vec<f64>);

/// The samples' velocity at sample `j`: the change across the samples within 50 ms either side (at least its
/// neighbours; one-sided at the ends), so a pointer read several times in one frame doesn't give a wild slope.
fn sample_velocity(samples: &[(f64, Vec<f64>)], j: usize) -> Vec<f64> {
    const REACH: f64 = 0.05;
    let t = samples[j].0;
    let mut a = j.saturating_sub(1);
    while a > 0 && samples[a - 1].0 >= t - REACH {
        a -= 1;
    }
    let mut b = (j + 1).min(samples.len() - 1);
    while b + 1 < samples.len() && samples[b + 1].0 <= t + REACH {
        b += 1;
    }
    let dt = (samples[b].0 - samples[a].0).max(1e-9);
    samples[b].1.iter().zip(&samples[a].1).map(|(q, p)| (q - p) / dt).collect()
}

/// Write fitted keys: their values (replacing the keys of `props` between the first and the last), then each
/// key's speed on both sides with influence a third: a cubic Hermite curve through the keys with the samples'
/// own slopes. For position the path's handles point along the velocity too, a third of the time to the
/// neighbouring key long, so the path between keys is the Hermite curve in the plane.
fn write_fit(a: &mut Animation, id: NodeId, props: &[Prop], fit: &[Fit]) {
    let keys: Vec<(f64, Vec<f64>)> = fit.iter().map(|(t, v, _)| (*t, v.clone())).collect();
    write_keys(a, id, props, &keys, false);
    let position = props.len() == 2;
    if position {
        let tr = a.track_mut(id, &props[0]);
        for (i, (t, _, vel)) in fit.iter().enumerate() {
            let Some(k) = tr.keys.iter_mut().find(|k| (k.t - t).abs() < 1e-6) else { continue };
            let back = if i > 0 { (t - fit[i - 1].0) / 3.0 } else { 0.0 };
            let ahead = if i + 1 < fit.len() { (fit[i + 1].0 - t) / 3.0 } else { 0.0 };
            k.path = Some([-vel[0] * back, -vel[1] * back, vel[0] * ahead, vel[1] * ahead]);
        }
    }
    let which = if position { None } else { Some(&props[0]) };
    let Some(mut c) = super::anim_velocity::curve(a, id, which) else { return };
    for (t, _, vel) in fit {
        let Some(i) = c.times.iter().position(|kt| (kt - t).abs() < 1e-6) else { continue };
        let speed = if position { vel.iter().map(|v| v * v).sum::<f64>().sqrt() } else { vel[0] };
        let side = super::anim_velocity::Side { speed, influence: 1.0 / 3.0 };
        c.set(i, Some(side), Some(side));
    }
    c.write_to(a, id);
}

/// The fewest keys (at the samples' times) whose curve, with the samples' slopes at the keys, stays within `tol`
/// of every sample: the ends, then the worst-fitting sample added until all fit.
pub fn reduce(samples: &[(f64, Vec<f64>)], props: &[Prop], tol: f64) -> Vec<Fit> {
    let n = samples.len();
    let fit_of = |i: usize| (samples[i].0, samples[i].1.clone(), sample_velocity(samples, i));
    if n <= 2 {
        return (0..n).map(fit_of).collect();
    }
    let node = NodeId(1);
    let mut chosen = vec![0, n - 1];
    loop {
        let fit: Vec<Fit> = chosen.iter().map(|&i| fit_of(i)).collect();
        let mut a = Animation::default();
        write_fit(&mut a, node, props, &fit);
        let (mut worst, mut at) = (0.0, 0);
        for (i, (t, v)) in samples.iter().enumerate() {
            let e: f64 = props.iter().zip(v).map(|(pr, x)| (a.number_at(node, pr, *t) - x).powi(2)).sum::<f64>().sqrt();
            if e > worst {
                (worst, at) = (e, i);
            }
        }
        if worst <= tol || chosen.contains(&at) {
            return fit;
        }
        chosen.push(at);
        chosen.sort_unstable();
    }
}

fn smooth(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.smooth";
    let ids = targets(s, C, p)?;
    let prop = prop_param(C, p)?;
    let props = props_of(prop.as_ref());
    let tol = p.get("tolerance").and_then(Value::as_f64).unwrap_or(1.0);
    if !(tol.is_finite() && tol > 0.0) {
        return Err(bad(C, "tolerance: > 0, in the property's units"));
    }
    let tol = tol * unit(&props[0]);
    let doc = s.doc()?.doc.clone();
    let cur = doc.animation.as_deref().cloned().unwrap_or_default();
    let fps = cur.fps.max(1.0);
    let mut plan = vec![];
    for id in &ids {
        let (from, to) = stretch(C, p, &cur, *id, &props)?;
        let before = props
            .iter()
            .filter_map(|pr| cur.track(*id, pr))
            .map(|tr| tr.keys.iter().filter(|k| k.t >= from - 1e-6 && k.t <= to + 1e-6).count())
            .max()
            .unwrap_or(0);
        let frames = ((to - from) * fps).round().max(1.0) as usize;
        let samples: Vec<(f64, Vec<f64>)> = (0..=frames)
            .map(|k| {
                let t = from + (to - from) * k as f64 / frames as f64;
                (t, values_at(&cur, &doc, *id, &props, t))
            })
            .collect();
        plan.push((*id, before, reduce(&samples, &props, tol)));
    }
    let out = s.edit("Smoother", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for (id, _, fit) in &plan {
            write_fit(a, *id, &props, fit);
        }
        Ok(plan.iter().map(|(id, b, k)| json!({"id": id.0, "before": b, "after": k.len()})).collect::<Vec<_>>())
    })?;
    Ok(json!({"keys": out}))
}

fn sketch(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.sketch";
    let ids = targets(s, C, p)?;
    let [id] = ids.as_slice() else { return Err(bad(C, "one object at a time")) };
    let pts: Vec<[f64; 3]> = p
        .get("points")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|q| q.as_array().filter(|q| q.len() == 3).and_then(|q| Some([q[0].as_f64()?, q[1].as_f64()?, q[2].as_f64()?])))
                .collect()
        })
        .unwrap_or_default();
    if pts.len() < 2 || pts.iter().any(|q| q.iter().any(|v| !v.is_finite()) || q[0] < 0.0) || pts.windows(2).any(|w| w[1][0] < w[0][0]) {
        return Err(bad(C, "points: at least two [t, x, y] in time order, t ≥ 0"));
    }
    if pts[pts.len() - 1][0] - pts[0][0] < 1e-3 {
        return Err(bad(C, "the points must span some time"));
    }
    let tol = p.get("tolerance").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0).unwrap_or(1.0);
    let doc = s.doc()?.doc.clone();
    let c = doc.node(*id).and_then(|n| n.geometric_bounds()).map(|b| b.center()).ok_or_else(|| bad(C, format!("object {} has no bounds", id.0)))?;
    // the same moment twice (two samples in one frame): the later one
    let mut samples: Vec<(f64, Vec<f64>)> = vec![];
    for q in &pts {
        let v = vec![q[1] - c.x, q[2] - c.y];
        match samples.last_mut() {
            Some(last) if (q[0] - last.0).abs() < 1e-6 => last.1 = v,
            _ => samples.push((q[0], v)),
        }
    }
    let props = [Prop::X, Prop::Y];
    let fit = reduce(&samples, &props, tol);
    let (from, to) = (fit[0].0, fit[fit.len() - 1].0);
    let n = fit.len();
    s.edit("Motion Sketch", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        write_fit(a, *id, &props, &fit);
        a.duration = a.duration.max(to);
        Ok(())
    })?;
    Ok(json!({"keys": n, "from": from, "to": to}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn moving(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 2, "value": 200})).unwrap();
        id
    }

    fn v(s: &mut Session, id: u64, prop: &str, t: f64) -> f64 {
        s.execute("anim.valueAt", &json!({"id": id, "prop": prop, "t": t})).unwrap().as_f64().unwrap()
    }

    #[test]
    fn the_wiggler_adds_seeded_keys_and_returns_to_the_curve() {
        let mut s = Session::new();
        let id = moving(&mut s);
        let r = s.execute("anim.wiggle", &json!({"ids": [id], "prop": "position", "frequency": 4, "amount": 12, "seed": 3})).unwrap();
        assert_eq!(r["keys"][0]["added"], 7, "every quarter second inside 0–2 s");
        assert!((v(&mut s, id, "x", 2.0) - 200.0).abs() < 1e-9, "ends on the curve");
        let off: Vec<f64> = (1..8).map(|k| v(&mut s, id, "y", k as f64 * 0.25)).collect();
        assert!(off.iter().all(|y| y.abs() <= 12.0 + 1e-9) && off.iter().any(|y| y.abs() > 3.0), "{off:?}");
        // the same seed, the same wiggle; x and y still one path
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("anim.wiggle", &json!({"ids": [id], "prop": "position", "frequency": 4, "amount": 12, "seed": 3})).unwrap();
        let again: Vec<f64> = (1..8).map(|k| v(&mut s, id, "y", k as f64 * 0.25)).collect();
        assert_eq!(off, again);
        assert!(s.execute("anim.motionPath", &json!({"ids": [id]})).is_ok());
        assert!(s.execute("anim.wiggle", &json!({"ids": [id], "prop": "fill"})).is_err());
    }

    #[test]
    fn the_smoother_keeps_few_keys_within_the_tolerance() {
        let mut s = Session::new();
        let id = moving(&mut s);
        // a dense, slightly noisy ease: 41 keys
        for k in 0..=40 {
            let t = k as f64 * 0.05;
            let u = t / 2.0;
            let x = 200.0 * u * u * (3.0 - 2.0 * u) + if k % 2 == 0 { 0.2 } else { -0.2 };
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": t, "value": x, "ease": "linear"})).unwrap();
        }
        let r = s.execute("anim.smooth", &json!({"ids": [id], "prop": "x", "tolerance": 1.5})).unwrap();
        let (before, after) = (r["keys"][0]["before"].as_u64().unwrap(), r["keys"][0]["after"].as_u64().unwrap());
        assert_eq!(before, 41);
        assert!(after <= 8, "{after}");
        for k in 0..=20 {
            let t = k as f64 * 0.1;
            let u = t / 2.0;
            assert!((v(&mut s, id, "x", t) - 200.0 * u * u * (3.0 - 2.0 * u)).abs() < 1.8, "{t}");
        }
    }

    #[test]
    fn a_sketch_becomes_a_few_position_keys_along_the_drag() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        // a quarter circle about (150, 100) drawn in one second at 30 samples a second; the box's centre is (10, 100)
        let pts: Vec<serde_json::Value> = (0..=30)
            .map(|k| {
                let a = std::f64::consts::FRAC_PI_2 * k as f64 / 30.0;
                json!([0.5 + k as f64 / 30.0, 150.0 - 100.0 * a.cos(), 100.0 - 100.0 * a.sin()])
            })
            .collect();
        let r = s.execute("anim.sketch", &json!({"ids": [id], "points": pts, "tolerance": 1})).unwrap();
        assert!(r["keys"].as_u64().unwrap() <= 6, "{r}");
        assert_eq!((r["from"].as_f64(), r["to"].as_f64()), (Some(0.5), Some(1.5)));
        // halfway along the arc at 1 s
        let (x, y) = (v(&mut s, id, "x", 1.0) + 10.0, v(&mut s, id, "y", 1.0) + 100.0);
        let want = (150.0 - 100.0 * std::f64::consts::FRAC_PI_4.cos(), 100.0 - 100.0 * std::f64::consts::FRAC_PI_4.sin());
        assert!((x - want.0).hypot(y - want.1) < 2.0, "{x} {y}");
        assert!(s.execute("anim.sketch", &json!({"ids": [id], "points": [[0, 1, 1]]})).is_err());
    }
}
