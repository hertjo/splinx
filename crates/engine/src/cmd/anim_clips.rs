//! Clips (`anim.clip.*`): animated symbols whose instances play on clocks of their own.
//!
//! `anim.clip.make` turns the selected objects and their animation into a clip: a symbol holding the objects, with
//! their tracks moved into the symbol's own animation, and one instance where they were. More instances come from
//! `symbol.place`; `anim.clip.clock` sets an instance's start, speed, loop or time remap.

use serde_json::{Value, json};
use splinx_doc::animation::Animation;
use splinx_doc::clips::{Clip, ClipClock};
use splinx_doc::{Node, NodeId, NodeKind, Symbol};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.clip.make",
            "Make Clip",
            ["Object"],
            None,
            "{ids?: [id] (the selection), name?: (\"Clip 1\", \"Clip 2\", …)} turn the objects and their keyframes and expressions into a clip (lasting until its last key): a symbol with an animation of its own, placed as one instance where they were; more instances (symbol.place) each play it on their own clock (anim.clip.clock) (one undo step) → {symbol, id: the instance}",
            has_doc,
            make
        ),
        cmd!(
            "anim.clip.clock",
            "Clip Clock…",
            ["Object"],
            None,
            "{ids?: [id] (the selected instances), offset?: s (when the clip starts, 0), rate?: clip seconds per second (1; 2 twice as fast, negative backwards), loop?: bool (none: as the clip loops), remap?: [[t, clip t], …] (piecewise linear, held outside; replaces offset and rate) | null} set when an instance's clip plays (one undo step) → {set}",
            has_doc,
            clock
        ),
        cmd!(
            query "anim.clip.timeAt",
            "Clip Time",
            [],
            None,
            "{id: an instance of an animated symbol, t: s} → {symbol, time}: where its clip is at document time t",
            has_doc,
            time_at
        ),
    ]
}

fn ids_of(s: &Session, c: &str, p: &Value) -> Result<Vec<NodeId>> {
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        _ => st.selection.in_paint_order(&st.doc),
    };
    if ids.is_empty() {
        return Err(bad(c, "select objects or pass ids"));
    }
    if let Some(m) = ids.iter().find(|id| st.doc.node(**id).is_none()) {
        return Err(bad(c, format!("no object {}", m.0)));
    }
    Ok(ids)
}

fn descendants(n: &Node, out: &mut Vec<NodeId>) {
    out.push(n.id);
    for c in n.children().into_iter().flatten() {
        descendants(c, out);
    }
}

fn make(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clip.make";
    let ids = ids_of(s, C, p)?;
    let name = {
        let st = s.doc()?;
        if let Some(l) = ids.iter().find(|id| matches!(st.doc.node(**id).map(|n| &n.kind), Some(NodeKind::Layer { .. }))) {
            return Err(bad(C, format!("object {} is a layer: select the objects in it", l.0)));
        }
        match p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) if st.doc.symbols.iter().any(|x| x.name == n) => return Err(bad(C, format!("there is a symbol called {n} already"))),
            Some(n) => n.to_string(),
            None => (1..).map(|k| format!("Clip {k}")).find(|n| !st.doc.symbols.iter().any(|x| x.name == *n)).unwrap_or_else(|| "Clip".into()),
        }
    };
    let made = s.edit("Make Clip", |d, sel| {
        let first = ids[0];
        let parent = d.parent_of(first);
        let index = d.index_path(first).and_then(|p| p.last().copied()).unwrap_or(usize::MAX);
        // the objects, in paint order, become the symbol's art (where they are on the page)
        let nodes: Vec<std::sync::Arc<Node>> = ids.iter().filter_map(|id| d.node(*id).map(|n| std::sync::Arc::new(n.clone()))).collect();
        let mut inside = vec![];
        for n in &nodes {
            descendants(n, &mut inside);
        }
        let art_id = d.alloc_id();
        // centred on the symbol's origin (moved, never scaled, so keys keep their points); the instance puts it
        // back where it was, and symbol.place centres more instances on a given point
        let mut art = Node::group(art_id, nodes);
        let centre = art.geometric_bounds().map_or(kurbo::Point::ZERO, |b| b.center());
        art.transform(kurbo::Affine::translate(-centre.to_vec2()), false);
        // their tracks move into the clip's own animation, with the document's length and frame rate
        let mut clip_anim = Animation::default();
        if let Some(a) = d.animation.as_mut() {
            clip_anim.duration = a.duration;
            clip_anim.fps = a.fps;
            clip_anim.looping = a.looping;
            let (moved, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut a.tracks).into_iter().partition(|tr| inside.contains(&tr.node));
            a.tracks = kept;
            // the clip lasts until its last key (a clip of expressions alone keeps the document's length)
            let last = moved.iter().flat_map(|tr| tr.keys.iter().map(|k| k.t)).fold(0.0, f64::max);
            if last > 0.0 {
                clip_anim.duration = last;
            }
            clip_anim.tracks = moved;
            a.parents.retain(|pr| !inside.contains(&pr.child) && !inside.contains(&pr.parent));
        }
        for id in &ids {
            d.remove(*id).map_err(|e| bad(C, e.to_string()))?;
        }
        d.symbols.push(Symbol { name: name.clone(), art: std::sync::Arc::new(art) });
        d.clips.push(Clip { symbol: name.clone(), animation: clip_anim });
        let inst_id = d.alloc_id();
        let mut inst = Node::new(inst_id, NodeKind::SymbolInstance { symbol: name.clone(), xf: kurbo::Affine::translate(centre.to_vec2()) });
        inst.name = Some(name.clone());
        let at = index.min(parent.and_then(|p| d.node(p)).and_then(|n| n.children()).map_or(usize::MAX, |c| c.len()));
        d.insert(parent, at, inst).map_err(|e| bad(C, e.to_string()))?;
        sel.objects = vec![inst_id];
        Ok(inst_id)
    })?;
    Ok(json!({"symbol": name, "id": made.0}))
}

fn clock(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clip.clock";
    let ids = ids_of(s, C, p)?;
    {
        let st = s.doc()?;
        for id in &ids {
            match st.doc.node(*id).map(|n| &n.kind) {
                Some(NodeKind::SymbolInstance { symbol, .. }) if st.doc.clip(symbol).is_some() => {}
                _ => return Err(bad(C, format!("object {} is not an instance of a clip (anim.clip.make makes one)", id.0))),
            }
        }
    }
    let num = |k: &str| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(|| bad(C, format!("{k} must be a number"))),
        }
    };
    let (offset, rate) = (num("offset")?, num("rate")?);
    let looping = p.get("loop").and_then(Value::as_bool);
    let remap: Option<Vec<[f64; 2]>> = match p.get("remap") {
        None => None,
        Some(Value::Null) => Some(vec![]),
        Some(Value::Array(a)) => {
            let pts: Option<Vec<[f64; 2]>> = a.iter().map(|q| Some([q.get(0)?.as_f64()?, q.get(1)?.as_f64()?])).collect();
            let mut pts = pts.filter(|v| !v.is_empty()).ok_or_else(|| bad(C, "remap is a list of [time, clip time] pairs"))?;
            pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
            Some(pts)
        }
        Some(_) => return Err(bad(C, "remap is a list of [time, clip time] pairs, or null")),
    };
    let n = ids.len();
    s.edit("Clip Clock", |d, _| {
        for id in &ids {
            if let Some(node) = d.node_mut(*id) {
                let mut c = node.clip.clone().unwrap_or_default();
                if let Some(o) = offset {
                    c.offset = o;
                }
                if let Some(r) = rate {
                    c.rate = r;
                }
                if looping.is_some() {
                    c.looping = looping;
                }
                if let Some(r) = &remap {
                    c.remap = r.clone();
                }
                node.clip = (c != ClipClock::default()).then_some(c);
            }
        }
        Ok(())
    })?;
    Ok(json!({"set": n}))
}

fn time_at(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clip.timeAt";
    let id = p.get("id").and_then(Value::as_u64).map(NodeId).ok_or_else(|| bad(C, "id is required"))?;
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite()).ok_or_else(|| bad(C, "t must be a time in seconds"))?;
    let st = s.doc()?;
    let n = st.doc.node(id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
    let NodeKind::SymbolInstance { symbol, .. } = &n.kind else { return Err(bad(C, format!("object {} is not a symbol instance", id.0))) };
    let clip = st.doc.clip(symbol).ok_or_else(|| bad(C, format!("symbol {symbol} has no animation")))?;
    let a = &clip.animation;
    Ok(json!({"symbol": symbol, "time": n.clip.clone().unwrap_or_default().local(t, a.duration, a.looping)}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn a_clip_is_made_placed_again_and_each_instance_keeps_its_own_time() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 100})).unwrap();
        let dot = s.execute("shape.ellipse", &json!({"x": 20, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [dot], "prop": "scale", "t": 0, "value": 1, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [dot], "prop": "scale", "t": 1, "value": 3})).unwrap();
        s.execute("anim.settings", &json!({"duration": 1})).unwrap();
        let r = s.execute("anim.clip.make", &json!({"ids": [dot], "name": "Pulse"})).unwrap();
        assert_eq!(r["symbol"], "Pulse");
        let first = r["id"].as_u64().unwrap();
        assert!(s.execute("anim.list", &json!({})).unwrap()["tracks"].as_array().unwrap().is_empty(), "the keys moved into the clip");
        let second = s.execute("symbol.place", &json!({"name": "Pulse", "x": 200, "y": 50})).unwrap()["id"].as_u64().unwrap();
        let c = s.execute("anim.boundsAt", &json!({"id": second, "t": 0})).unwrap()["center"].clone();
        assert_eq!(c, json!([200.0, 50.0]), "placed centred on the point");
        let c = s.execute("anim.boundsAt", &json!({"id": first, "t": 0})).unwrap()["center"].clone();
        assert_eq!(c, json!([30.0, 50.0]), "the first instance where the dot was");
        s.execute("anim.clip.clock", &json!({"ids": [second], "offset": 0.5})).unwrap();
        let at = |s: &mut Session, id: u64, t: f64| s.execute("anim.clip.timeAt", &json!({"id": id, "t": t})).unwrap()["time"].as_f64().unwrap();
        assert_eq!((at(&mut s, first, 0.75), at(&mut s, second, 0.75)), (0.75, 0.25));
        // the frame: the first instance's dot has grown to 2.5×, the second's to 1.5×
        let doc = s.doc().unwrap().doc.clone();
        let posed = splinx_doc::posecache::PoseCache::new().pose(doc.animation.as_deref().unwrap_or(&Default::default()), &doc, 0.75).doc;
        let w = |id: u64| posed.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().width();
        assert!((w(first) - 50.0).abs() < 1e-6 && (w(second) - 30.0).abs() < 1e-6, "{} {}", w(first), w(second));
        // remap, loop, errors, undo
        s.execute("anim.clip.clock", &json!({"ids": [second], "remap": [[0, 0], [2, 0.5]]})).unwrap();
        assert_eq!(at(&mut s, second, 1.0), 0.25);
        s.execute("anim.clip.clock", &json!({"ids": [second], "remap": null, "rate": 2, "loop": true})).unwrap();
        assert_eq!(at(&mut s, second, 1.0), 0.0, "(1 - 0.5) × 2 = 1: once round a 1 s loop");
        assert!(s.execute("anim.clip.clock", &json!({"ids": [second], "remap": [[0]]})).is_err());
        assert!(s.execute("anim.clip.make", &json!({"ids": [first], "name": "Pulse"})).is_err(), "name taken");
        let layer = s.doc().unwrap().doc.layers[0].id.0;
        assert!(s.execute("anim.clip.make", &json!({"ids": [layer]})).is_err(), "a layer can't become a clip");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(at(&mut s, second, 1.0), 0.25, "one undo step");
    }
}
