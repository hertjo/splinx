//! Motion paths (`anim.motionPath`): the curve an object travels between its position keys.
//!
//! An object whose x and y keys sit at the same times with the same eases moves along one path through its key
//! points ([`splinx_doc::motionpath`]). Each key has a spatial in and out handle; auto keys work theirs out from
//! their neighbours (a smooth curve through every key), corner keys have none (straight lines meet there), and
//! handles set by hand bend the path as dragged on the canvas. One undo step.

use kurbo::Vec2;
use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{Animation, Prop};
use splinx_doc::motionpath::{self, PathKey};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.motionPath",
        "Motion Path Handles",
        [],
        None,
        "{ids?: [id] (the selection), t?: s (the position key at this time; default: every one), mode?: auto (a smooth curve through the neighbouring keys, the default) | corner (no handles: straight lines meet at the key), in?: [dx, dy], out?: [dx, dy] (the key's handles, offsets in pt from its point; give one and the other turns to stay opposite it, keeping its length)} the path an object travels between its position keys (x and y keys at the same times with the same eases; the object is placed along it by length, so a linear ease is a constant speed along the curve); without mode, in or out it only reads (one undo step) → {paths: [{id, keys: [{t, x, y, in: [dx, dy], out: [dx, dy], auto}], length}]}",
        has_doc,
        motion_path
    )]
}

fn vec_of(c: &str, p: &Value, k: &str) -> Result<Option<Vec2>> {
    let Some(v) = p.get(k) else { return Ok(None) };
    let xy = v.as_array().filter(|a| a.len() == 2).and_then(|a| Some(Vec2::new(a[0].as_f64()?, a[1].as_f64()?)));
    match xy {
        Some(v) if v.x.is_finite() && v.y.is_finite() => Ok(Some(v)),
        _ => Err(bad(c, format!("{k} must be [dx, dy] in pt"))),
    }
}

fn path_json(id: NodeId, keys: &[PathKey]) -> Value {
    let length: f64 = keys.windows(2).map(|w| motionpath::length(&motionpath::stretch(&w[0], &w[1]))).sum();
    let r = |v: f64| (v * 1e4).round() / 1e4;
    json!({
        "id": id.0,
        "keys": keys.iter().map(|k| json!({
            "t": k.t, "x": r(k.p.x), "y": r(k.p.y), "in": [r(k.tin.x), r(k.tin.y)], "out": [r(k.tout.x), r(k.tout.y)], "auto": k.auto,
        })).collect::<Vec<_>>(),
        "length": r(length),
    })
}

/// `node`'s motion path in `a`, or why it has none.
fn path_of(c: &str, a: &Animation, node: NodeId) -> Result<Vec<PathKey>> {
    motionpath::keys(a, node).ok_or_else(|| {
        bad(
            c,
            format!("object {} has no motion path: it needs at least two x/y keys, its x and y keys at the same times with the same eases", node.0),
        )
    })
}

fn motion_path(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.motionPath";
    let ids = super::animation::targets(s, C, p)?;
    let at = p.get("t").map(|v| v.as_f64().filter(|t| t.is_finite()).ok_or_else(|| bad(C, "t must be a time in seconds"))).transpose()?;
    let mode = p.get("mode").map(|v| v.as_str().ok_or_else(|| bad(C, "mode: auto or corner"))).transpose()?;
    if let Some(m) = mode
        && !matches!(m, "auto" | "corner")
    {
        return Err(bad(C, format!("mode `{m}`: auto or corner")));
    }
    let (tin, tout) = (vec_of(C, p, "in")?, vec_of(C, p, "out")?);
    if mode.is_some() && (tin.is_some() || tout.is_some()) {
        return Err(bad(C, "give a mode or handles (in/out), not both"));
    }
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    // every target must have a path, and the key at `t` when one is named
    for id in &ids {
        let keys = path_of(C, &cur, *id)?;
        if let Some(t) = at
            && !keys.iter().any(|k| (k.t - t).abs() < 1e-4)
        {
            return Err(bad(C, format!("object {} has no position key at {t} s", id.0)));
        }
    }
    if mode.is_none() && tin.is_none() && tout.is_none() {
        let paths: Vec<Value> = ids.iter().filter_map(|id| Some(path_json(*id, &motionpath::keys(&cur, *id)?))).collect();
        return Ok(json!({"paths": paths}));
    }
    let paths = s.edit("Motion Path Handles", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        let mut out = vec![];
        for id in &ids {
            let Some(keys) = motionpath::keys(a, *id) else { continue };
            let Some(lead) = motionpath::lead(a, *id) else { continue };
            let tr = a.track_mut(*id, &lead);
            for (k, pk) in tr.keys.iter_mut().zip(&keys) {
                if at.is_some_and(|t| (pk.t - t).abs() >= 1e-4) {
                    continue;
                }
                k.path = match mode {
                    Some("auto") => None,
                    Some(_) => Some([0.0; 4]),
                    None => {
                        let opposite = |of: Vec2, keep: Vec2| {
                            let l = of.hypot();
                            if l < 1e-12 { Vec2::ZERO } else { -of * (keep.hypot() / l) }
                        };
                        let (i, o) = match (tin, tout) {
                            (Some(i), Some(o)) => (i, o),
                            (Some(i), None) => (i, opposite(i, pk.tout)),
                            (None, Some(o)) => (opposite(o, pk.tin), o),
                            (None, None) => (pk.tin, pk.tout),
                        };
                        Some([i.x, i.y, o.x, o.y])
                    }
                };
            }
            if let Some(keys) = motionpath::keys(a, *id) {
                out.push(path_json(*id, &keys));
            }
        }
        Ok(out)
    })?;
    Ok(json!({"paths": paths}))
}

/// The lengths travelled from `node`'s first position key to each of them along its motion path, when it has one.
pub fn travelled(a: &Animation, node: NodeId) -> Option<Vec<f64>> {
    let keys = motionpath::keys(a, node)?;
    let mut acc = vec![0.0];
    for w in keys.windows(2) {
        acc.push(acc[acc.len() - 1] + motionpath::length(&motionpath::stretch(&w[0], &w[1])));
    }
    Some(acc)
}

/// Re-time `node`'s position keys in place for a constant speed along its motion path (handles kept).
pub fn rove_along_path(a: &mut Animation, node: NodeId) -> Option<usize> {
    let acc = travelled(a, node)?;
    let total = *acc.last()?;
    if acc.len() < 3 || total < 1e-9 {
        return None;
    }
    for prop in [Prop::X, Prop::Y] {
        if a.track(node, &prop).is_none() {
            continue;
        }
        let tr = a.track_mut(node, &prop);
        let (t0, t1) = (tr.keys[0].t, tr.keys[tr.keys.len() - 1].t);
        for (k, s) in tr.keys.iter_mut().zip(&acc) {
            k.t = t0 + (t1 - t0) * s / total;
            k.ease = splinx_doc::animation::Ease::Linear;
        }
    }
    Some(acc.len() - 2)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn curved(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        for (t, x, y) in [(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)] {
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": t, "value": x, "ease": "linear"})).unwrap();
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "y", "t": t, "value": y, "ease": "linear"})).unwrap();
        }
        id
    }

    fn y_at(s: &mut Session, id: u64, t: f64) -> f64 {
        s.execute("anim.valueAt", &json!({"id": id, "prop": "y", "t": t})).unwrap().as_f64().unwrap()
    }

    #[test]
    fn keys_curve_by_default_and_corners_or_handles_reshape_the_path() {
        let mut s = Session::new();
        let id = curved(&mut s);
        let r = s.execute("anim.motionPath", &json!({"ids": [id]})).unwrap();
        let keys = &r["paths"][0]["keys"];
        assert_eq!(keys.as_array().unwrap().len(), 3);
        assert_eq!(keys[1]["auto"], true);
        assert_eq!(keys[1]["out"], json!([16.6667, 16.6667]));
        assert!(y_at(&mut s, id, 0.75) < -1.0, "auto rounds the corner outwards");
        s.execute("anim.motionPath", &json!({"ids": [id], "mode": "corner"})).unwrap();
        assert!(y_at(&mut s, id, 0.75).abs() < 1e-9, "corners give the straight lines");
        // one handle dragged: the other turns to stay opposite
        let r = s.execute("anim.motionPath", &json!({"ids": [id], "t": 1, "mode": "auto"})).unwrap();
        assert_eq!(r["paths"][0]["keys"][1]["auto"], true);
        let r = s.execute("anim.motionPath", &json!({"ids": [id], "t": 1, "out": [0, 40]})).unwrap();
        let k = &r["paths"][0]["keys"][1];
        assert_eq!(k["out"], json!([0.0, 40.0]));
        assert_eq!(k["in"], json!([0.0, -23.5702]));
        assert_eq!(k["auto"], false);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("anim.motionPath", &json!({"ids": [id]})).unwrap()["paths"][0]["keys"][1]["auto"], true);
    }

    #[test]
    fn bad_requests_are_refused() {
        let mut s = Session::new();
        let id = curved(&mut s);
        assert!(s.execute("anim.motionPath", &json!({"ids": [id], "t": 0.5, "mode": "corner"})).is_err());
        assert!(s.execute("anim.motionPath", &json!({"ids": [id], "mode": "wavy"})).is_err());
        assert!(s.execute("anim.motionPath", &json!({"ids": [id], "out": [1]})).is_err());
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "y", "t": 0.5, "value": 3})).unwrap();
        assert!(s.execute("anim.motionPath", &json!({"ids": [id]})).is_err(), "x and y keys at different times");
    }

    #[test]
    fn rove_follows_the_curve_and_time_reverse_swaps_the_handles() {
        let mut s = Session::new();
        let id = curved(&mut s);
        s.execute("anim.motionPath", &json!({"ids": [id], "t": 1, "out": [0, 60]})).unwrap();
        s.execute("anim.rove", &json!({"ids": [id]})).unwrap();
        let r = s.execute("anim.motionPath", &json!({"ids": [id]})).unwrap();
        let k = &r["paths"][0]["keys"][1];
        assert_eq!(k["out"], json!([0.0, 60.0]), "handles kept");
        // equal steps along the path in equal times
        let at = |s: &mut Session, t: f64| {
            let x = s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": t})).unwrap().as_f64().unwrap();
            (x, y_at(s, id, t))
        };
        let steps: Vec<f64> = (0..200)
            .map(|i| {
                let (a, b) = (at(&mut s, i as f64 * 0.01), at(&mut s, i as f64 * 0.01 + 0.01));
                ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
            })
            .collect();
        let (lo, hi) = steps.iter().fold((f64::MAX, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(hi / lo < 1.02, "{lo} … {hi}");
        let times: Vec<f64> = r["paths"][0]["keys"].as_array().unwrap().iter().map(|k| k["t"].as_f64().unwrap()).collect();
        let keys: Vec<_> = times.iter().flat_map(|t| ["x", "y"].map(|p| json!({"id": id, "prop": p, "t": t}))).collect();
        s.execute("anim.timeReverse", &json!({"keys": keys})).unwrap();
        let r = s.execute("anim.motionPath", &json!({"ids": [id]})).unwrap();
        assert_eq!(r["paths"][0]["keys"][1]["in"], json!([0.0, 60.0]));
    }
}
