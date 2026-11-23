//! Editing many keyframes at once (`anim.moveKeys`, `anim.copyKeys`, `anim.pasteKeys`, `anim.timeReverse`,
//! `anim.exponentialScale`): the Timeline's box selection, nudging, copy and paste, and the two keyframe
//! assistants, each one undo step.
//!
//! A set of keys is named by `keys: [{id, prop, t}]`. Copied keys are kept relative to the earliest of them, per
//! object in the order the objects were given, so they paste at any time onto the same or other objects.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{Animation, Ease, Key, Prop, Track};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.moveKeys",
            "Move Keyframes",
            [],
            None,
            "{keys: [{id, prop, t}], by: s (negative: earlier)} move these keyframes together by the same time, as dragging or nudging a selection of keys on the Timeline does (keys they land on are replaced; none may go before 0) (one undo step) → {moved, keys: [{id, prop, t}] where they are now}",
            has_doc,
            move_keys
        ),
        cmd!(
            "anim.copyKeys",
            "Copy Keyframes",
            [],
            None,
            "{keys: [{id, prop, t}]} copy these keyframes (values and eases) for anim.pasteKeys, their times kept relative to the earliest, grouped by object in the order first named → {copied, objects, span: s}",
            has_doc,
            copy_keys
        ),
        cmd!(
            "anim.pasteKeys",
            "Paste Keyframes",
            [],
            None,
            "{ids?: [id] (the selection, else the objects the keys were copied from), t: s (where the earliest copied key goes: on the Timeline, the playhead)} paste the copied keyframes: keys copied from one object go onto every target, from several objects onto the targets in the same order (one undo step) → {pasted, keys: [{id, prop, t}]}",
            has_doc,
            paste_keys
        ),
        cmd!(
            "anim.timeReverse",
            "Time-Reverse Keyframes",
            [],
            None,
            "{keys: [{id, prop, t}]} play these keyframes backwards: on each property the selected keys' times are mirrored within the span from their first to their last, so the values come in the opposite order; each stretch keeps its shape played backwards (Ease in becomes Ease out, a custom curve is mirrored; Back, Elastic, Bounce and Spring keep their name) (one undo step) → {reversed}",
            has_doc,
            time_reverse
        ),
        cmd!(
            "anim.exponentialScale",
            "Exponential Scale",
            [],
            None,
            "{ids?: [id] (the selection), prop?: scale|scaleX|scaleY (every one keyed), from?: s, to?: s (the first and last key of the track)} turn a scale change between two keys into an exponential one, growing by equal ratios in equal times, which looks like a camera zooming at a steady rate (a linear scale seems to slow down as it grows); written as linear keys, as few as stay within 0.25 % of the curve (one undo step) → {tracks, keys}",
            has_doc,
            exponential_scale
        ),
    ]
}

/// A key named by object, property and time.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRef {
    pub id: NodeId,
    pub prop: Prop,
    pub t: f64,
}

const NEAR: f64 = 1e-4;

/// The `keys` parameter: every one must exist.
fn key_refs(s: &Session, c: &str, p: &Value) -> Result<Vec<KeyRef>> {
    let arr = p.get("keys").and_then(Value::as_array).ok_or_else(|| bad(c, "keys: [{id, prop, t}] is required"))?;
    let doc = &s.doc()?.doc;
    let anim = doc.animation.as_deref();
    let mut out = vec![];
    for k in arr {
        let id = k.get("id").and_then(Value::as_u64).map(NodeId).ok_or_else(|| bad(c, "each key needs id"))?;
        let name = k.get("prop").and_then(Value::as_str).ok_or_else(|| bad(c, "each key needs prop"))?;
        let prop = Prop::parse(name).ok_or_else(|| bad(c, format!("prop `{name}` is not a property")))?;
        let t = k.get("t").and_then(Value::as_f64).filter(|t| t.is_finite()).ok_or_else(|| bad(c, "each key needs t (seconds)"))?;
        let found = anim.and_then(|a| a.track(id, &prop)).is_some_and(|tr| tr.keys.iter().any(|kk| (kk.t - t).abs() < NEAR));
        if !found {
            return Err(bad(c, format!("object {} has no {name} key at {t} s", id.0)));
        }
        if !out.iter().any(|r: &KeyRef| r.id == id && r.prop == prop && (r.t - t).abs() < NEAR) {
            out.push(KeyRef { id, prop, t });
        }
    }
    if out.is_empty() {
        return Err(bad(c, "no keys given"));
    }
    Ok(out)
}

fn refs_json(r: &[KeyRef]) -> Value {
    json!(r.iter().map(|k| json!({"id": k.id.0, "prop": k.prop.name(), "t": k.t})).collect::<Vec<_>>())
}

/// Move `keys` by `by` seconds in `a` (all taken out first, then set, so keys moving past each other keep their
/// values); the timeline grows to the last. → where they are now.
pub fn shift(a: &mut Animation, keys: &[KeyRef], by: f64) -> Vec<KeyRef> {
    let mut taken: Vec<(usize, Key, NodeId, Prop)> = vec![];
    for r in keys {
        if let Some((i, tr)) = a.tracks.iter_mut().enumerate().find(|(_, tr)| tr.node == r.id && tr.prop == r.prop)
            && let Some(j) = tr.keys.iter().position(|k| (k.t - r.t).abs() < NEAR)
        {
            taken.push((i, tr.keys.remove(j), r.id, r.prop.clone()));
        }
    }
    let mut out = vec![];
    let mut last: f64 = 0.0;
    for (i, k, id, prop) in taken {
        let t = (k.t + by).max(0.0);
        a.tracks[i].set(t, k.value, Some(k.ease));
        last = last.max(t);
        out.push(KeyRef { id, prop, t });
    }
    a.duration = a.duration.max(last);
    out
}

fn move_keys(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.moveKeys";
    let keys = key_refs(s, C, p)?;
    let by = p.get("by").and_then(Value::as_f64).filter(|b| b.is_finite()).ok_or_else(|| bad(C, "by: seconds to move them"))?;
    if keys.iter().any(|k| k.t + by < -NEAR) {
        return Err(bad(C, "that would move a key before 0 s"));
    }
    let moved = s.edit("Move Keyframes", |d, _| Ok(d.animation.as_mut().map(|a| shift(a, &keys, by)).unwrap_or_default()))?;
    Ok(json!({"moved": moved.len(), "keys": refs_json(&moved)}))
}

/// Copied keys: per object (in the order first named), its keys relative to the earliest copied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyClip {
    pub objects: Vec<Vec<(Prop, f64, Key)>>,
    /// The objects they came from, in the same order.
    pub sources: Vec<NodeId>,
}

fn copy_keys(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.copyKeys";
    let keys = key_refs(s, C, p)?;
    let doc = s.doc()?.doc.clone();
    let anim = doc.animation.as_deref().ok_or_else(|| bad(C, "no animation"))?;
    let t0 = keys.iter().map(|k| k.t).fold(f64::INFINITY, f64::min);
    let mut order: Vec<NodeId> = vec![];
    let mut clip = KeyClip::default();
    for r in &keys {
        let i = order.iter().position(|n| *n == r.id).unwrap_or_else(|| {
            order.push(r.id);
            clip.objects.push(vec![]);
            order.len() - 1
        });
        if let Some(k) = anim.track(r.id, &r.prop).and_then(|tr| tr.keys.iter().find(|k| (k.t - r.t).abs() < NEAR)) {
            clip.objects[i].push((r.prop.clone(), r.t - t0, k.clone()));
        }
    }
    clip.sources = order;
    let span = keys.iter().map(|k| k.t).fold(f64::NEG_INFINITY, f64::max) - t0;
    let n = keys.len();
    let objects = clip.objects.len();
    s.key_clip = Some(clip);
    Ok(json!({"copied": n, "objects": objects, "span": span}))
}

fn paste_keys(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.pasteKeys";
    let clip = s.key_clip.clone().ok_or_else(|| bad(C, "nothing copied: anim.copyKeys first"))?;
    // the targets: ids, else the selection, else the objects the keys came from
    let nothing = p.get("ids").is_none() && s.doc()?.selection.objects.is_empty();
    let ids = if nothing { clip.sources.clone() } else { super::animation::targets(s, C, p)? };
    if let Some(gone) = ids.iter().find(|id| s.doc().ok().and_then(|st| st.doc.node(**id)).is_none()) {
        return Err(bad(C, format!("no object {}", gone.0)));
    }
    let at = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(C, "t: where to paste, in seconds"))?;
    let pasted = s.edit("Paste Keyframes", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        let mut out = vec![];
        for (i, id) in ids.iter().enumerate() {
            // one source object: onto every target; several: in order (the last for any extra target)
            let src = if clip.objects.len() == 1 { &clip.objects[0] } else { &clip.objects[i.min(clip.objects.len() - 1)] };
            for (prop, dt, k) in src {
                let t = at + dt;
                let j = match a.tracks.iter().position(|tr| tr.node == *id && tr.prop == *prop) {
                    Some(j) => j,
                    None => {
                        a.tracks.push(Track { node: *id, prop: prop.clone(), keys: vec![], expr: None, morph: None });
                        a.tracks.len() - 1
                    }
                };
                a.tracks[j].set(t, k.value.clone(), Some(k.ease));
                out.push(KeyRef { id: *id, prop: prop.clone(), t });
            }
        }
        let last = out.iter().map(|k| k.t).fold(0.0, f64::max);
        a.duration = a.duration.max(last);
        Ok(out)
    })?;
    Ok(json!({"pasted": pasted.len(), "keys": refs_json(&pasted)}))
}

/// The ease of a stretch played backwards: the curve turned half round about its middle.
pub fn mirrored(e: Ease) -> Ease {
    match e {
        Ease::In => Ease::Out,
        Ease::Out => Ease::In,
        Ease::Bezier([x1, y1, x2, y2]) => Ease::Bezier([1.0 - x2, 1.0 - y2, 1.0 - x1, 1.0 - y1]),
        other => other,
    }
}

/// Reverse the keys at `times` of `tr` in time within their first and last: key i goes to first + last − tᵢ, and
/// the stretch that followed key i (its ease) now follows the key that was i + 1, mirrored. The last key keeps the
/// ease of the stretch after the run.
pub fn reverse_run(tr: &mut Track, times: &[f64]) -> usize {
    let mut idx: Vec<usize> = tr.keys.iter().enumerate().filter(|(_, k)| times.iter().any(|t| (k.t - t).abs() < NEAR)).map(|(i, _)| i).collect();
    idx.sort_unstable();
    if idx.len() < 2 {
        return 0;
    }
    let (first, last) = (tr.keys[idx[0]].t, tr.keys[idx[idx.len() - 1]].t);
    let run: Vec<Key> = idx.iter().map(|&i| tr.keys[i].clone()).collect();
    let n = run.len();
    let mut out: Vec<Key> = Vec::with_capacity(n);
    for j in 0..n {
        let src = &run[n - 1 - j];
        // the stretch after the new key j is the old stretch from n-2-j to n-1-j, backwards
        let ease = if j + 1 < n { mirrored(run[n - 2 - j].ease) } else { run[n - 1].ease };
        // backwards along the motion path too: the in and out handles swap
        let path = src.path.map(|[a, b, c, d]| [c, d, a, b]);
        out.push(Key { t: first + last - src.t, value: src.value.clone(), ease, path, step: src.step.clone() });
    }
    for (slot, &i) in idx.iter().enumerate() {
        tr.keys[i] = out[slot].clone();
    }
    tr.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    n
}

fn time_reverse(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.timeReverse";
    let keys = key_refs(s, C, p)?;
    let n = s.edit("Time-Reverse Keyframes", |d, _| {
        let Some(a) = d.animation.as_mut() else { return Ok(0) };
        let mut n = 0;
        for tr in a.tracks.iter_mut() {
            let times: Vec<f64> = keys.iter().filter(|k| k.id == tr.node && k.prop == tr.prop).map(|k| k.t).collect();
            n += reverse_run(tr, &times);
        }
        Ok(n)
    })?;
    if n == 0 {
        return Err(bad(C, "select at least two keys of one property"));
    }
    Ok(json!({"reversed": n}))
}

/// Linear keys for s(t) = s₀·(s₁/s₀)^u from (t₀, s₀) to (t₁, s₁), as few as stay within 0.25 % of the curve (a
/// change of sign, or a zero, falls back to linear); at most four a frame. → (t, s) pairs, both ends included.
pub fn exponential_keys(t0: f64, s0: f64, t1: f64, s1: f64, fps: f64) -> Vec<(f64, f64)> {
    let n = (((t1 - t0) * fps.max(1.0) * 4.0).ceil() as usize).clamp(2, 4000);
    if s0.abs() < 1e-9 || s1.abs() < 1e-9 || s0.signum() != s1.signum() {
        return vec![(t0, s0), (t1, s1)];
    }
    // a straight line between two keys a ratio r apart lies above the curve by at most max over x of
    // (1 − x + x·r)/r^x − 1, the same wherever the keys are: so the keys are evenly spaced in time, as many as keep
    // that within 0.25 %
    let chord = |ln_r: f64| (0..=64).map(|k| f64::from(k) / 64.0).map(|x| (1.0 - x + x * ln_r.exp()) / (x * ln_r).exp() - 1.0).fold(0.0, f64::max);
    let (mut lo, mut hi) = (0.0f64, 2.0f64);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if chord(mid) <= 0.0025 { lo = mid } else { hi = mid }
    }
    let total = (s1 / s0).ln().abs();
    let n = ((total / lo.max(1e-6)).ceil() as usize).clamp(1, n);
    (0..=n)
        .map(|i| {
            let u = i as f64 / n as f64;
            (t0 + (t1 - t0) * u, s0 * (s1 / s0).powf(u))
        })
        .collect()
}

/// A scale stretch to make exponential: object, property, its first and last key's times, the keys to write, the
/// last key's ease.
type Stretch = (NodeId, Prop, f64, f64, Vec<(f64, f64)>, Ease);

fn exponential_scale(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.exponentialScale";
    let ids = super::animation::targets(s, C, p)?;
    let only = match p.get("prop").and_then(Value::as_str) {
        None => None,
        Some(n @ ("scale" | "scaleX" | "scaleY")) => Prop::parse(n),
        Some(n) => return Err(bad(C, format!("prop `{n}`: scale, scaleX or scaleY"))),
    };
    let num = |k: &str| p.get(k).and_then(Value::as_f64);
    let (from, to) = (num("from"), num("to"));
    let doc = s.doc()?.doc.clone();
    let anim = doc.animation.as_deref().ok_or_else(|| bad(C, "no animation"))?;
    let fps = anim.fps;
    // per track: the two keys and the keys to write between them
    let mut work: Vec<Stretch> = vec![];
    for tr in anim.tracks.iter().filter(|tr| ids.contains(&tr.node)) {
        if !matches!(tr.prop, Prop::Scale | Prop::ScaleX | Prop::ScaleY) || only.as_ref().is_some_and(|o| *o != tr.prop) {
            continue;
        }
        let at = |t: f64| tr.keys.iter().find(|k| (k.t - t).abs() < NEAR);
        let a = match from {
            Some(t) => at(t),
            None => tr.keys.first(),
        };
        let b = match to {
            Some(t) => at(t),
            None => tr.keys.last(),
        };
        let (Some(a), Some(b)) = (a, b) else { continue };
        let (Some(sa), Some(sb)) = (a.value.number(), b.value.number()) else { continue };
        if b.t - a.t < 1e-3 {
            continue;
        }
        work.push((tr.node, tr.prop.clone(), a.t, b.t, exponential_keys(a.t, sa, b.t, sb, fps), b.ease));
    }
    if work.is_empty() {
        return Err(bad(C, "the objects need two scale keys (or from and to at their keys)"));
    }
    let tracks = work.len();
    let keys = s.edit("Exponential Scale", |d, _| {
        let Some(a) = d.animation.as_mut() else { return Ok(0) };
        let mut n = 0;
        for (id, prop, t0, t1, pts, end_ease) in &work {
            let Some(tr) = a.tracks.iter_mut().find(|tr| tr.node == *id && tr.prop == *prop) else { continue };
            tr.keys.retain(|k| k.t < t0 - NEAR || k.t > t1 + NEAR);
            for (i, (t, v)) in pts.iter().enumerate() {
                let ease = if i + 1 == pts.len() { *end_ease } else { Ease::Linear };
                tr.set(*t, splinx_doc::animation::AnimValue::Number(*v), Some(ease));
                n += 1;
            }
        }
        Ok(n)
    })?;
    Ok(json!({"tracks": tracks, "keys": keys}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn two_boxes(s: &mut Session) -> (u64, u64) {
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.rectangle", &json!({"x": 20, "y": 120, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        for (t, v) in [(0.0, 0.0), (1.0, 100.0), (2.0, 50.0)] {
            s.execute("anim.setKey", &json!({"ids": [a], "prop": "x", "t": t, "value": v, "ease": "in"})).unwrap();
        }
        (a, b)
    }

    #[test]
    fn keys_move_together_and_paste_onto_other_objects() {
        let mut s = Session::new();
        let (a, b) = two_boxes(&mut s);
        let r = s.execute("anim.moveKeys", &json!({"keys": [{"id": a, "prop": "x", "t": 1}, {"id": a, "prop": "x", "t": 2}], "by": 0.5})).unwrap();
        assert_eq!(r["moved"], json!(2));
        let v = |s: &mut Session, id: u64, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": t})).unwrap().as_f64().unwrap();
        assert_eq!(v(&mut s, a, 1.5), 100.0);
        assert_eq!(v(&mut s, a, 2.5), 50.0);
        assert!(s.execute("anim.moveKeys", &json!({"keys": [{"id": a, "prop": "x", "t": 0}], "by": -1})).is_err(), "before 0");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(v(&mut s, a, 1.0), 100.0, "one undo step");
        let r = s.execute("anim.copyKeys", &json!({"keys": [{"id": a, "prop": "x", "t": 1}, {"id": a, "prop": "x", "t": 2}]})).unwrap();
        assert_eq!((r["copied"].as_u64(), r["span"].as_f64()), (Some(2), Some(1.0)));
        s.execute("anim.pasteKeys", &json!({"ids": [b], "t": 3})).unwrap();
        assert_eq!((v(&mut s, b, 3.0), v(&mut s, b, 4.0)), (100.0, 50.0), "relative times, at the playhead");
        assert!(s.execute("anim.copyKeys", &json!({"keys": [{"id": a, "prop": "x", "t": 7}]})).is_err());
    }

    #[test]
    fn time_reverse_plays_keys_backwards_with_mirrored_eases() {
        let mut s = Session::new();
        let (a, _) = two_boxes(&mut s);
        s.execute("anim.setEase", &json!({"ids": [a], "prop": "x", "t": 0, "ease": "cubic-bezier(0.1, 0.2, 0.3, 0.9)"})).unwrap();
        let before: Vec<f64> =
            (0..=20).map(|i| s.execute("anim.valueAt", &json!({"id": a, "prop": "x", "t": i as f64 * 0.1})).unwrap().as_f64().unwrap()).collect();
        let keys = json!([{"id": a, "prop": "x", "t": 0}, {"id": a, "prop": "x", "t": 1}, {"id": a, "prop": "x", "t": 2}]);
        s.execute("anim.timeReverse", &json!({"keys": keys})).unwrap();
        for i in 0..=20 {
            let after = s.execute("anim.valueAt", &json!({"id": a, "prop": "x", "t": i as f64 * 0.1})).unwrap().as_f64().unwrap();
            assert!((after - before[20 - i]).abs() < 1e-6, "at {}: {after} vs {}", i as f64 * 0.1, before[20 - i]);
        }
    }

    #[test]
    fn exponential_scale_grows_by_equal_ratios() {
        let mut s = Session::new();
        let (a, _) = two_boxes(&mut s);
        s.execute("anim.setKey", &json!({"ids": [a], "prop": "scale", "t": 0, "value": 1, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [a], "prop": "scale", "t": 2, "value": 16})).unwrap();
        let r = s.execute("anim.exponentialScale", &json!({"ids": [a]})).unwrap();
        assert_eq!(r["tracks"], json!(1));
        let v = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": a, "prop": "scale", "t": t})).unwrap().as_f64().unwrap();
        for i in 0..=80 {
            let t = i as f64 / 40.0;
            let (got, want) = (v(&mut s, t), 16f64.powf(t / 2.0));
            assert!((got / want - 1.0).abs() < 0.003, "{t}: {got} vs {want}");
        }
        assert!(r["keys"].as_u64().unwrap() < 40, "few keys: {r}");
    }
}
