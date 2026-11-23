//! Track mattes (`anim.matte`): an object shown through another live object, by its alpha or its brightness.
//!
//! The matte stays an ordinary object, animated on its own (a wipe shape keyed across, a gradient sliding, a text
//! growing), and is not drawn itself; any number of objects may use the same matte. Frames, exports and the
//! Timeline show the result; the link is saved with the animation.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{Animation, MatteMode};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.matte",
        "Track Matte",
        [],
        None,
        "{ids?: [id] (the selection), matte?: id (the object they are shown through), mode?: \"alpha\"|\"alphaInverted\"|\"luma\"|\"lumaInverted\" (alpha), remove?: true} show the objects through another live object: by alpha its coverage is their opacity, by luma its brightness, inverted the reverse; the matte keeps its own animation and is not drawn (one undo step); with neither matte nor remove, read → {mattes: [{id, matte, mode}]}",
        has_doc,
        matte
    )]
}

const KEYS: [&str; 4] = ["ids", "matte", "mode", "remove"];

fn listing(a: &Animation, ids: &[NodeId]) -> Value {
    json!(
        a.mattes
            .iter()
            .filter(|m| ids.is_empty() || ids.contains(&m.node))
            .map(|m| json!({"id": m.node.0, "matte": m.matte.0, "mode": m.mode.name()}))
            .collect::<Vec<_>>()
    )
}

fn matte(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.matte";
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !KEYS.contains(&k.as_str()))) {
        return Err(bad(C, format!("unknown parameter {k} (ids, matte, mode, remove)")));
    }
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let target = p.get("matte").and_then(Value::as_u64).map(NodeId);
    let mode = match p.get("mode") {
        None => MatteMode::Alpha,
        Some(v) => v.as_str().and_then(MatteMode::parse).ok_or_else(|| bad(C, "mode: alpha, alphaInverted, luma or lumaInverted"))?,
    };
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    if target.is_none() && !remove {
        let ids: Vec<NodeId> = match p.get("ids") {
            Some(_) => super::animation::targets(s, C, p)?,
            None => vec![],
        };
        return Ok(json!({"mattes": listing(&cur, &ids)}));
    }
    let ids = super::animation::targets(s, C, p)?;
    if let Some(m) = target {
        let st = s.doc()?;
        if st.doc.node(m).is_none() {
            return Err(bad(C, format!("no object {}", m.0)));
        }
        for id in &ids {
            let around = st.doc.ancestry(*id).unwrap_or_default();
            let inside = st.doc.ancestry(m).unwrap_or_default();
            if *id == m || around.contains(&m) || inside.contains(id) {
                return Err(bad(C, format!("object {} can't be its own matte (or hold it, or lie in it)", id.0)));
            }
            if cur.mattes.iter().any(|x| x.node == m) {
                return Err(bad(C, format!("object {} is shown through a matte itself; a matte can't have one", m.0)));
            }
        }
    }
    let out = s.edit("Track Matte", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for id in &ids {
            a.set_matte(*id, if remove { None } else { target.map(|m| (m, mode)) });
        }
        Ok(listing(a, &ids))
    })?;
    Ok(json!({"mattes": out}))
}

#[cfg(test)]
mod tests {
    use crate::Session;
    use serde_json::json;

    #[test]
    fn a_matte_is_set_read_hidden_in_frames_and_undone() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let title = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 200, "height": 100})).unwrap()["id"].as_u64().unwrap();
        let wipe = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 50, "height": 100})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [wipe], "prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [wipe], "prop": "x", "t": 1, "value": 150})).unwrap();
        let r = s.execute("anim.matte", &json!({"ids": [title], "matte": wipe, "mode": "alphaInverted"})).unwrap();
        assert_eq!(r["mattes"][0]["mode"], "alphaInverted");
        assert!(s.execute("anim.matte", &json!({"ids": [wipe], "matte": wipe})).is_err(), "not its own matte");
        assert!(s.execute("anim.matte", &json!({"ids": [title], "matte": wipe, "mode": "chroma"})).is_err());
        assert!(s.execute("anim.matte", &json!({"ids": [title], "colour": 1})).is_err(), "unknown params refused");
        // a frame: the wipe is hidden and the title masked by it, as it is at that time
        let doc = s.active().unwrap().doc.clone();
        let a = doc.animation.as_deref().unwrap();
        let f = splinx_doc::posecache::PoseCache::new().pose(a, &doc, 1.0).doc;
        assert!(!f.node(splinx_doc::NodeId(wipe)).unwrap().visible);
        let m = f.node(splinx_doc::NodeId(title)).unwrap().mask.as_ref().expect("matted");
        assert!(m.alpha && m.invert);
        let b = m.art.geometric_bounds().unwrap();
        assert!((b.x0 - 150.0).abs() < 1e-6, "the matte as keyed at 1 s: {b:?}");
        assert_eq!(s.execute("anim.matte", &json!({})).unwrap()["mattes"].as_array().unwrap().len(), 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("anim.matte", &json!({})).unwrap()["mattes"].as_array().unwrap().len(), 0);
    }
}
