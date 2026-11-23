//! Wobbling outlines (`anim.wobble`): a Roughen or Zig Zag live effect whose phase runs with time, so the outline
//! moves smoothly (a hand-drawn shimmer, a travelling wave) instead of jumping to a new random shape each frame.
//!
//! The effect's `phase` is an ordinary keyable number (`effect:distort.roughen:/phase`); this command adds the effect
//! (or takes the object's own) and gives the phase the expression `speed * t`. One undo step.

use serde_json::{Value, json};
use splinx_doc::animation::{Animation, Prop};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.wobble",
        "Wobble…",
        ["Object"],
        None,
        "{ids?: [id] (the selection), kind?: \"roughen\" (a random outline that drifts) | \"zigZag\" (ridges that travel along the path) (roughen), speed?: phases per second (2; negative: the other way), size?: the effect's size, detail?: roughen points per inch, ridges?: zig zag ridges per segment, seed?: int, remove?: true} make each object's outline move smoothly over time: a Distort › Roughen or Zig Zag live effect with its phase driven by the expression speed * t (key effect:distort.roughen:/phase yourself for other timing) (one undo step) → {wobbles: [{id, effect, speed}]}",
        has_doc,
        wobble
    )]
}

const KEYS: [&str; 8] = ["ids", "kind", "speed", "size", "detail", "ridges", "seed", "remove"];

fn wobble(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.wobble";
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !KEYS.contains(&k.as_str()))) {
        return Err(bad(C, format!("unknown parameter {k} ({})", KEYS.join(", "))));
    }
    let ids = super::animation::targets(s, C, p)?;
    let effect = match p.get("kind").and_then(Value::as_str).unwrap_or("roughen") {
        "roughen" => "distort.roughen",
        "zigZag" | "zigzag" => "distort.zigZag",
        k => return Err(bad(C, format!("kind {k:?}: roughen or zigZag"))),
    };
    let speed = match p.get("speed") {
        None => 2.0,
        Some(v) => v.as_f64().filter(|x| x.is_finite() && x.abs() <= 100.0).ok_or_else(|| bad(C, "speed: phases per second, −100…100"))?,
    };
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let mut given = serde_json::Map::new();
    for (k, lo, hi) in [("size", -1e4, 1e4), ("detail", 0.0, 100.0), ("ridges", 0.0, 100.0), ("seed", 0.0, 1e9)] {
        if let Some(v) = p.get(k) {
            let x = v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(C, format!("{k}: {lo}–{hi}")))?;
            given.insert(k.into(), json!(x));
        }
    }
    let prop = Prop::Effect { effect: effect.into(), param: "/phase".into() };
    let expr = format!("{speed} * t");
    let out = s.edit("Wobble", |d, _| {
        let mut out = vec![];
        for id in &ids {
            let Some(n) = d.node_mut(*id) else { continue };
            let fx = &mut n.appearance.effects;
            if remove {
                fx.retain(|e| e.id != effect);
            } else {
                let i = match fx.iter().rposition(|e| e.id == effect) {
                    Some(i) => i,
                    None => {
                        fx.push(
                            splinx_render::effects::new_effect(effect, &json!({}))
                                .ok_or_else(|| bad(C, format!("the {effect} effect is missing")))?,
                        );
                        fx.len() - 1
                    }
                };
                if let Value::Object(m) = &mut fx[i].params {
                    m.extend(given.clone());
                }
                fx[i].visible = true;
            }
            let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            if remove {
                a.tracks.retain(|tr| !(tr.node == *id && tr.prop == prop));
            } else {
                a.track_mut(*id, &prop).expr = Some(expr.clone());
                out.push(json!({"id": id.0, "effect": effect, "speed": speed}));
            }
        }
        Ok(out)
    })?;
    Ok(json!({"wobbles": out}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    /// A wobbling outline moves a little from frame to frame (no jumps) and a lot over a second; remove takes the
    /// effect and its expression off.
    #[test]
    fn a_wobble_moves_the_outline_smoothly_over_time() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 50, "y": 50, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap();
        assert!(s.execute("anim.wobble", &json!({"ids": [id], "kind": "wave"})).is_err());
        assert!(s.execute("anim.wobble", &json!({"ids": [id], "speeed": 2})).is_err(), "unknown parameter");
        let r = s.execute("anim.wobble", &json!({"ids": [id], "speed": 3, "size": 4})).unwrap();
        assert_eq!(r["wobbles"][0]["effect"], "distort.roughen");
        let doc = s.doc().unwrap().doc.clone();
        let anim = doc.animation.as_deref().unwrap().clone();
        let mut cache = splinx_doc::posecache::PoseCache::new();
        let pts = |t: f64, cache: &mut splinx_doc::posecache::PoseCache| {
            let f = cache.pose(&anim, &doc, t).doc;
            let n = f.node(splinx_doc::NodeId(id)).unwrap();
            let splinx_doc::NodeKind::Path { path, .. } = &n.kind else { panic!("a path") };
            let out = splinx_render::effects::apply_geometry(&n.appearance.effects, path, n.geometric_bounds().unwrap());
            out.subpaths.into_iter().flat_map(|sp| sp.anchors.into_iter().map(|a| a.p)).collect::<Vec<_>>()
        };
        let far = |a: &[kurbo::Point], b: &[kurbo::Point]| a.iter().zip(b).map(|(p, q)| p.distance(*q)).fold(0.0, f64::max);
        let (a, b, c) = (pts(0.0, &mut cache), pts(1.0 / 30.0, &mut cache), pts(0.5, &mut cache));
        assert_eq!(a.len(), b.len());
        assert!(far(&a, &b) < 1.5, "one frame: a small step ({})", far(&a, &b));
        assert!(far(&a, &c) > 2.0, "half a second: a new outline ({})", far(&a, &c));
        s.execute("anim.wobble", &json!({"ids": [id], "remove": true})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        assert!(doc.node(splinx_doc::NodeId(id)).unwrap().appearance.effects.is_empty());
        assert!(doc.animation.as_deref().unwrap().tracks.is_empty());
    }
}
