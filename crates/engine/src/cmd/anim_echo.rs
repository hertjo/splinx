//! Echo trails (`anim.echo`): copies of a moving object as it was moments before, trailing behind it.
//!
//! The echo is a live effect on the object ([`ECHO`]); frames, playback, rendered frames and video draw the copies
//! ([`splinx_doc::animation::Animation::add_echoes`]). Its numbers are keyable like any effect's
//! (`effect:motion.echo:/decay`). One undo step.

use serde_json::{Value, json};
use splinx_doc::animation::{ECHO, echo_params};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.echo",
        "Echo",
        [],
        None,
        "{ids?: [id] (the selection), copies?: 0–32 (4), interval?: s between copies (0.06), opacity?: % of the object's opacity, the nearest copy (50), decay?: % of the copy in front, each further one (70), remove?: true} a trail of copies of each object as it was interval, 2·interval, … seconds before, behind it, fading with distance: shown wherever the object moves (playback, anim.renderFrames, anim.export); an Effect › Motion › Echo… effect on the object, its numbers keyable (prop effect:motion.echo:/copies, /interval, /opacity, /decay) (one undo step) → {echoes: [{id, copies, interval, opacity, decay}]}",
        has_doc,
        echo
    )]
}

fn echo(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.echo";
    let ids = super::animation::targets(s, C, p)?;
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let mut given = serde_json::Map::new();
    for (k, lo, hi) in [("copies", 0.0, 32.0), ("interval", 0.001, 10.0), ("opacity", 0.0, 100.0), ("decay", 0.0, 100.0)] {
        if let Some(v) = p.get(k) {
            let x = v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(C, format!("{k}: {lo}–{hi}")))?;
            given.insert(k.into(), json!(x));
        }
    }
    let out = s.edit("Echo", |d, _| {
        let mut out = vec![];
        for id in &ids {
            let Some(n) = d.node_mut(*id) else { continue };
            let fx = &mut n.appearance.effects;
            if remove {
                fx.retain(|e| e.id != ECHO);
                continue;
            }
            let i = match fx.iter().rposition(|e| e.id == ECHO) {
                Some(i) => i,
                None => {
                    fx.push(splinx_render::effects::new_effect(ECHO, &json!({})).ok_or_else(|| bad(C, "the echo effect is missing"))?);
                    fx.len() - 1
                }
            };
            if let Value::Object(m) = &mut fx[i].params {
                m.extend(given.clone());
            }
            fx[i].visible = true;
            let (copies, interval, opacity, decay) = echo_params(&fx[i].params);
            out.push(json!({"id": id.0, "copies": copies, "interval": interval, "opacity": opacity * 100.0, "decay": decay * 100.0}));
        }
        Ok(out)
    })?;
    Ok(json!({"echoes": out}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn copies_trail_behind_and_fade_and_leave_with_remove() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 100})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 40, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 200})).unwrap();
        let r = s.execute("anim.echo", &json!({"ids": [id], "copies": 3, "interval": 0.1})).unwrap();
        assert_eq!(r["echoes"][0]["copies"], 3);
        assert!(s.execute("anim.echo", &json!({"ids": [id], "copies": 99})).is_err());
        let doc = s.doc().unwrap().doc.clone();
        let anim = doc.animation.as_deref().unwrap().clone();
        let mut cache = splinx_doc::posecache::PoseCache::new();
        let f = cache.pose(&anim, &doc, 0.5).doc;
        let layer = &f.layers[0];
        let kids = layer.children().unwrap();
        assert_eq!(kids.len(), 4, "the object and three copies");
        // behind it, farthest first: x 40, 60, 80 then the object at 100; opacity 0.5·0.7², 0.5·0.7, 0.5, 1
        let xs: Vec<f64> = kids.iter().map(|n| n.geometric_bounds().unwrap().x0).collect();
        assert!(xs.iter().zip([40.0, 60.0, 80.0, 100.0]).all(|(a, b)| (a - b).abs() < 1e-6), "{xs:?}");
        let ops: Vec<f32> = kids.iter().map(|n| n.opacity).collect();
        assert!((ops[0] - 0.245).abs() < 1e-4 && (ops[2] - 0.5).abs() < 1e-4 && ops[3] == 1.0, "{ops:?}");
        assert_eq!(cache.pose(&anim, &doc, 0.05).doc.layers[0].children().unwrap().len(), 1, "no copy before 0 s");
        // the same frame again shares its nodes, copies included
        assert!(cache.pose(&anim, &doc, 0.05).unchanged);
        s.execute("anim.echo", &json!({"ids": [id], "remove": true})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        assert!(doc.node(splinx_doc::NodeId(id)).unwrap().appearance.effects.is_empty());
    }
}
