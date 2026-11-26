//! Vector particles (`anim.particles`): an emitter effect on an object that sends out dots, copies of the object or
//! instances of a symbol (a clip plays from each particle's birth) while the Timeline plays.
//!
//! The particles are a live effect ([`PARTICLES`]); frames, playback, rendered frames and video draw them
//! ([`splinx_doc::animation::Animation::add_particles`]), each worked out from the time alone. Every number is keyable
//! (`effect:motion.particles:/rate`). One undo step.

use serde_json::{Map, Value, json};
use splinx_doc::animation::{Animation, PARTICLES, particle_defaults};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.particles",
        "Particles…",
        ["Object"],
        None,
        "{ids?: [id] (the selection, each an emitter), shape?: \"dot\" | \"copy\" | \"symbol\", symbol?: name, from?: \"point\" | \"box\", rate?: per s (20), speed?: pt/s (120), speedVar?: % (20), direction?: deg (90 up), spread?: deg (30), gravity?: pt/s² down (0), life?: s (2), lifeVar?: % (20), spin?: deg/s (0), size?, sizeEnd?: pt (8), opacity?, opacityEnd?: % (100, 0), seed?: int, prewarm?: s (0: start as if it had been emitting this long), emitter?: bool (show the object itself), t?: s (count the particles then), remove?: true} vector particles: an Effect › Motion › Particles live effect sends out dots, copies of the object or instances of a symbol (a clip plays from each particle's birth), worked out from the time alone, so any frame draws on its own. Every number is keyable (effect:motion.particles:/rate; the rate is integrated, the rest taken at each birth) (one undo step) → {emitters: [{id, params, alive (particles at t)}]}",
        has_doc,
        particles
    )]
}

const NUMBERS: [(&str, f64, f64); 15] = [
    ("rate", 0.0, 10_000.0),
    ("speed", -1e5, 1e5),
    ("speedVar", 0.0, 100.0),
    ("direction", -1e5, 1e5),
    ("spread", 0.0, 360.0),
    ("gravity", -1e6, 1e6),
    ("life", 0.001, 3600.0),
    ("lifeVar", 0.0, 100.0),
    ("spin", -1e5, 1e5),
    ("size", 0.0, 1e5),
    ("sizeEnd", 0.0, 1e5),
    ("opacity", 0.0, 100.0),
    ("opacityEnd", 0.0, 100.0),
    ("seed", 0.0, 1e9),
    ("prewarm", 0.0, 3600.0),
];

fn particles(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.particles";
    let known = |k: &str| matches!(k, "ids" | "shape" | "symbol" | "from" | "emitter" | "t" | "remove") || NUMBERS.iter().any(|n| n.0 == k);
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !known(k))) {
        let all: Vec<&str> = ["ids", "shape", "symbol", "from", "emitter", "t", "remove"].into_iter().chain(NUMBERS.iter().map(|n| n.0)).collect();
        return Err(bad(C, format!("unknown parameter {k} ({})", all.join(", "))));
    }
    let ids = super::animation::targets(s, C, p)?;
    let mut given = Map::new();
    for (k, lo, hi) in NUMBERS {
        if let Some(v) = p.get(k) {
            let x = v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(C, format!("{k}: a number {lo}–{hi}")))?;
            given.insert(k.into(), if k == "seed" { json!(x.round() as u64) } else { json!(x) });
        }
    }
    if let Some(v) = p.get("shape") {
        match v.as_str() {
            Some(sh @ ("dot" | "copy" | "symbol")) => given.insert("shape".into(), json!(sh)),
            _ => return Err(bad(C, "shape: dot, copy or symbol")),
        };
    }
    if let Some(v) = p.get("from") {
        match v.as_str() {
            Some(f @ ("point" | "box")) => given.insert("from".into(), json!(f)),
            _ => return Err(bad(C, "from: point or box")),
        };
    }
    if let Some(v) = p.get("emitter") {
        given.insert("emitter".into(), json!(v.as_bool().ok_or_else(|| bad(C, "emitter: true or false"))?));
    }
    if let Some(v) = p.get("symbol") {
        let name = v.as_str().ok_or_else(|| bad(C, "symbol: a symbol's name"))?;
        let st = s.doc()?;
        if !st.doc.symbols.iter().any(|y| y.name == name) {
            return Err(bad(C, format!("no symbol {name:?} (Window › Color and Paint › Symbols)")));
        }
        given.insert("symbol".into(), json!(name));
        given.entry("shape").or_insert(json!("symbol"));
    }
    if given.get("shape").and_then(Value::as_str) == Some("symbol") && !given.contains_key("symbol") {
        let st = s.doc()?;
        let has = ids.iter().all(|id| {
            st.doc
                .node(*id)
                .and_then(|n| n.appearance.effects.iter().find(|e| e.id == PARTICLES))
                .and_then(|e| e.params.get("symbol"))
                .and_then(Value::as_str)
                .is_some_and(|n| !n.is_empty())
        });
        if !has {
            return Err(bad(C, "shape symbol needs symbol: the symbol's name"));
        }
    }
    let t = match p.get("t") {
        None => None,
        Some(v) => Some(v.as_f64().filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(C, "t: a time in seconds (≥ 0)"))?),
    };
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let changes = remove || !given.is_empty() || {
        let st = s.doc()?;
        ids.iter().any(|id| st.doc.node(*id).is_some_and(|n| !n.appearance.effects.iter().any(|e| e.visible && e.id == PARTICLES)))
    };
    if changes {
        s.edit("Particles", |d, _| {
            for id in &ids {
                let Some(n) = d.node_mut(*id) else { continue };
                let fx = &mut n.appearance.effects;
                if remove {
                    fx.retain(|e| e.id != PARTICLES);
                    continue;
                }
                let i = match fx.iter().rposition(|e| e.id == PARTICLES) {
                    Some(i) => i,
                    None => {
                        fx.push(splinx_render::effects::new_effect(PARTICLES, &json!({})).ok_or_else(|| bad(C, "the particles effect is missing"))?);
                        fx.len() - 1
                    }
                };
                if let Value::Object(m) = &mut fx[i].params {
                    m.extend(given.clone());
                }
                fx[i].visible = true;
            }
            if remove {
                if let Some(a) = d.animation.as_deref_mut() {
                    a.tracks.retain(|tr| {
                        !(ids.contains(&tr.node) && matches!(&tr.prop, splinx_doc::animation::Prop::Effect { effect, .. } if effect == PARTICLES))
                    });
                }
            } else {
                // frames are drawn from the document's animation: an emitter needs one
                d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            }
            Ok(())
        })?;
    }
    let st = s.doc()?;
    let mut out = vec![];
    for id in &ids {
        let Some(e) = st.doc.node(*id).and_then(|n| n.appearance.effects.iter().rev().find(|e| e.visible && e.id == PARTICLES)) else { continue };
        let mut params = particle_defaults();
        if let (Some(o), Some(m)) = (params.as_object_mut(), e.params.as_object()) {
            o.extend(m.clone());
        }
        let alive = st.doc.animation.as_deref().map_or(0, |a| a.particles(&st.doc, *id, t.unwrap_or(0.0)).len());
        out.push(json!({"id": id.0, "params": params, "alive": alive}));
    }
    Ok(json!({"emitters": out}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    /// An emitter sends out particles that frames draw (the same frame twice gives the same picture), keyed numbers
    /// work, unknown parameters are refused, and remove takes the effect and its keys off.
    #[test]
    fn an_emitter_sends_out_particles_frame_by_frame() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 145, "y": 245, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        assert!(s.execute("anim.particles", &json!({"ids": [id], "rat": 3})).is_err(), "unknown parameter");
        assert!(s.execute("anim.particles", &json!({"ids": [id], "shape": "star"})).is_err());
        assert!(s.execute("anim.particles", &json!({"ids": [id], "symbol": "Nope"})).is_err());
        let r = s.execute("anim.particles", &json!({"ids": [id], "rate": 10, "life": 1, "lifeVar": 0, "gravity": 100, "t": 0.55})).unwrap();
        assert_eq!(r["emitters"][0]["alive"], 6, "{r}");
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "effect:motion.particles:/rate", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "effect:motion.particles:/rate", "t": 1, "value": 20})).unwrap();
        let r = s.execute("anim.particles", &json!({"ids": [id], "t": 1})).unwrap();
        assert_eq!(r["emitters"][0]["alive"], 10, "eleven born, the first (at 0 s) just gone: {r}");
        let doc = s.doc().unwrap().doc.clone();
        let anim = doc.animation.as_deref().unwrap().clone();
        let mut cache = splinx_doc::posecache::PoseCache::new();
        let a = cache.pose(&anim, &doc, 0.8).doc;
        let _ = cache.pose(&anim, &doc, 0.3);
        let b = splinx_doc::posecache::PoseCache::new().pose(&anim, &doc, 0.8).doc;
        let count = |d: &splinx_doc::Document| d.layers[0].children().unwrap().iter().filter_map(|n| n.children()).map(|c| c.len()).sum::<usize>();
        assert!(count(&a) > 3);
        assert_eq!(count(&a), count(&b));
        let pts = |d: &splinx_doc::Document| -> Vec<(i64, i64)> {
            d.layers[0]
                .children()
                .unwrap()
                .iter()
                .filter_map(|n| n.children())
                .flatten()
                .filter_map(|c| c.geometric_bounds())
                .map(|r| ((r.center().x * 1e6) as i64, (r.center().y * 1e6) as i64))
                .collect()
        };
        assert_eq!(pts(&a), pts(&b), "a frame after another is the frame alone");
        s.execute("anim.particles", &json!({"ids": [id], "remove": true})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        assert!(doc.node(splinx_doc::NodeId(id)).unwrap().appearance.effects.is_empty());
        assert!(doc.animation.as_deref().unwrap().tracks.is_empty());
    }
}
