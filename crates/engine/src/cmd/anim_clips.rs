//! Clips (`anim.clip.*`): animated symbols whose instances play on clocks of their own.
//!
//! `anim.clip.make` turns the selected objects and their animation into a clip: a symbol holding the objects, with
//! their tracks moved into the symbol's own animation, and one instance where they were. More instances come from
//! `symbol.place`; `anim.clip.clock` sets an instance's start, speed, loop or time remap.
//!
//! Controls (`anim.clip.control`, `anim.clip.controls`, `anim.clip.set`): a clip exposes named properties of the
//! objects inside it (a text, a colour, a number, whether an object shows); each instance sets its own values and may
//! key them on the Timeline as `control:<name>`.

use serde_json::{Value, json};
use splinx_doc::animation::{AnimValue, Animation, Prop};
use splinx_doc::clips::{Clip, ClipClock, Control, ControlKind};
use splinx_doc::{Document, Node, NodeId, NodeKind, Symbol};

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
            "anim.clip.control",
            "Add Clip Control",
            [],
            None,
            "{ids?: [id] (a selected instance) | symbol?: clip name, name: the control's name, target?: id or name of an object inside the clip, prop?: text|fill|stroke|opacity|x|y|rotation|scale|strokeWidth|effect:<id>:<param>|… or shown (a checkbox: whether it shows), remove?: true} expose a property of an object inside the clip as a named control every instance sets for itself (default: the object's own value); the same name again replaces it (one undo step) → {symbol, controls}",
            has_doc,
            control
        ),
        cmd!(
            query "anim.clip.controls",
            "Clip Controls",
            [],
            None,
            "{id?: an instance (the selected one) | symbol?: clip name} the clip's controls and the objects inside it → {symbol, controls: [{name, kind: number|color|text|checkbox, prop, target, default, value (the instance's)}], parts: [{id, name, kind}]}",
            has_doc,
            controls
        ),
        cmd!(
            "anim.clip.set",
            "Clip Controls…",
            ["Object"],
            None,
            "{ids?: [id] (the selected instances), values: {name: value | null (the clip's default)}} set instances' control values: numbers (opacity in %), colours #rrggbb, text, checkboxes true/false; keys go on the Timeline as prop control:<name> (one undo step) → {set}",
            has_doc,
            set_values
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
        d.clips.push(Clip { symbol: name.clone(), animation: clip_anim, controls: vec![] });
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

/// Refuse parameters other than `keys`.
fn known(c: &str, p: &Value, keys: &[&str]) -> Result<()> {
    match p.as_object().and_then(|o| o.keys().find(|k| !keys.contains(&k.as_str()))) {
        Some(k) => Err(bad(c, format!("unknown parameter {k} ({})", keys.join(", ")))),
        None => Ok(()),
    }
}

/// The clip named by `symbol`, else played by the instance `id` / `ids[0]` / the selected one → its symbol name and
/// the instance, if one was meant.
fn clip_for(s: &Session, c: &str, p: &Value) -> Result<(String, Option<NodeId>)> {
    let st = s.doc()?;
    if let Some(name) = p.get("symbol").and_then(Value::as_str) {
        st.doc.clip(name).ok_or_else(|| bad(c, format!("no clip {name:?} (anim.clip.make makes one)")))?;
        return Ok((name.to_string(), None));
    }
    let id = match p.get("id").and_then(Value::as_u64) {
        Some(id) => NodeId(id),
        None => *ids_of(s, c, p)?.first().ok_or_else(|| bad(c, "select an instance of a clip or pass symbol"))?,
    };
    let n = st.doc.node(id).ok_or_else(|| bad(c, format!("no object {}", id.0)))?;
    match &n.kind {
        NodeKind::SymbolInstance { symbol, .. } if st.doc.clip(symbol).is_some() => Ok((symbol.clone(), Some(id))),
        _ => Err(bad(c, format!("object {} is not an instance of a clip (anim.clip.make makes one)", id.0))),
    }
}

/// The symbol's art in a document of its own (for reading values of the objects in it).
fn art_doc(doc: &Document, symbol: &str) -> Option<Document> {
    let sym = doc.symbols.iter().find(|x| x.name == symbol)?;
    let mut own = Document::new(1.0, 1.0);
    let mut l = (*own.layers[0]).clone();
    l.children_mut()?.push(sym.art.clone());
    own.layers[0] = std::sync::Arc::new(l);
    Some(own)
}

/// A control's value as JSON: numbers (opacity in %), colours #rrggbb, text, checkboxes true/false.
pub fn value_json(c: &Control, v: &AnimValue) -> Value {
    match (c.kind(), v) {
        (ControlKind::Checkbox, AnimValue::Number(x)) => json!(*x >= 0.5),
        (_, AnimValue::Number(x)) if c.prop == Some(Prop::Opacity) => json!(x * 100.0),
        (_, AnimValue::Number(x)) => json!(x),
        (_, AnimValue::Color(col)) => json!(col.to_hex()),
        (_, AnimValue::Text(t)) => json!(t),
        _ => Value::Null,
    }
}

/// A JSON value for control `c` → the stored value.
pub fn parse_value(cmd: &str, c: &Control, v: &Value) -> Result<AnimValue> {
    let wrong = |what: &str| bad(cmd, format!("control {:?} takes {what}", c.name));
    Ok(match c.kind() {
        ControlKind::Checkbox => AnimValue::Number(if v.as_bool().ok_or_else(|| wrong("true or false"))? { 1.0 } else { 0.0 }),
        ControlKind::Text => AnimValue::Text(match v {
            Value::String(t) => t.clone(),
            Value::Number(n) => n.to_string(),
            _ => return Err(wrong("text")),
        }),
        ControlKind::Color => {
            let h = v.as_str().ok_or_else(|| wrong("a colour, #rrggbb"))?;
            AnimValue::Color(splinx_color::Color::from_hex(h).ok_or_else(|| wrong("a colour, #rrggbb"))?)
        }
        ControlKind::Number => {
            let x = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| wrong("a number"))?;
            AnimValue::Number(if c.prop == Some(Prop::Opacity) { (x / 100.0).clamp(0.0, 1.0) } else { x })
        }
    })
}

fn control(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clip.control";
    known(C, p, &["ids", "symbol", "name", "target", "prop", "remove"])?;
    let (symbol, _) = clip_for(s, C, p)?;
    let name = p
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or_else(|| bad(C, "name: what the control is called"))?
        .to_string();
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let made = if remove {
        None
    } else {
        let st = s.doc()?;
        let own = art_doc(&st.doc, &symbol).ok_or_else(|| bad(C, format!("symbol {symbol} has no art")))?;
        let art = &own.layers[0].children().and_then(|c| c.first()).cloned().ok_or_else(|| bad(C, "the clip is empty"))?;
        let target = match p.get("target") {
            Some(Value::Number(n)) => {
                n.as_u64().map(NodeId).filter(|id| own.node(*id).is_some()).ok_or_else(|| bad(C, format!("no object {n} inside clip {symbol}")))?
            }
            Some(Value::String(t)) => {
                let mut found = None;
                art.walk(&mut |n: &Node| {
                    if found.is_none() && n.name.as_deref() == Some(t.as_str()) {
                        found = Some(n.id);
                    }
                });
                found.ok_or_else(|| bad(C, format!("no object named {t:?} inside clip {symbol}")))?
            }
            _ => return Err(bad(C, "target: the id or name of an object inside the clip (anim.clip.controls lists them)")),
        };
        let prop = match p.get("prop").and_then(Value::as_str) {
            Some("shown") => None,
            Some(n) => Some(Prop::parse(n).filter(|p| !p.is_shape() && !matches!(p, Prop::Control { .. })).ok_or_else(|| {
                bad(C, format!("prop {n:?}: text, fill, stroke, opacity, x, y, rotation, scale, strokeWidth, effect:<id>:<param>, … or shown"))
            })?),
            None => return Err(bad(C, "prop: the property it sets, or shown")),
        };
        let default = match &prop {
            None => AnimValue::Number(1.0),
            Some(pr) => splinx_doc::animation::rest_value(&own, target, pr)
                .ok_or_else(|| bad(C, format!("object {} inside the clip has no {}", target.0, pr.name())))?,
        };
        Some(Control { name: name.clone(), target, prop, default })
    };
    let list = s.edit(if remove { "Remove Clip Control" } else { "Add Clip Control" }, |d, _| {
        let clip = d.clips.iter_mut().find(|c| c.symbol == symbol).ok_or_else(|| bad(C, "no clip"))?;
        let at = clip.controls.iter().position(|c| c.name == name);
        match (made, at) {
            (Some(c), Some(i)) => clip.controls[i] = c,
            (Some(c), None) => clip.controls.push(c),
            (None, Some(i)) => {
                clip.controls.remove(i);
            }
            (None, None) => return Err(bad(C, format!("clip {symbol} has no control {name:?}"))),
        }
        Ok(clip.controls.iter().map(|c| json!({"name": c.name, "kind": c.kind().name(), "default": value_json(c, &c.default)})).collect::<Vec<_>>())
    })?;
    Ok(json!({"symbol": symbol, "controls": list}))
}

fn controls(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clip.controls";
    known(C, p, &["id", "ids", "symbol"])?;
    let (symbol, inst) = clip_for(s, C, p)?;
    let st = s.doc()?;
    let clip = st.doc.clip(&symbol).ok_or_else(|| bad(C, "no clip"))?;
    let inst = inst.and_then(|id| st.doc.node(id));
    let list: Vec<Value> = clip
        .controls
        .iter()
        .map(|c| {
            let mut v = json!({"name": c.name, "kind": c.kind().name(), "prop": c.prop.as_ref().map_or("shown".to_string(), Prop::name),
                "target": c.target.0, "default": value_json(c, &c.default)});
            if let Some(n) = inst {
                let own = splinx_doc::clips::instance_value(&st.doc, n, &c.name).unwrap_or_else(|| c.default.clone());
                v["value"] = value_json(c, &own);
            }
            v
        })
        .collect();
    let mut parts = vec![];
    if let Some(sym) = st.doc.symbols.iter().find(|x| x.name == symbol) {
        sym.art.walk(&mut |n: &Node| {
            if n.id != sym.art.id {
                let kind = match &n.kind {
                    NodeKind::Text(_) => "text",
                    NodeKind::Group { .. } => "group",
                    NodeKind::SymbolInstance { .. } => "instance",
                    _ => "shape",
                };
                parts.push(json!({"id": n.id.0, "name": n.name, "kind": kind}));
            }
        });
    }
    Ok(json!({"symbol": symbol, "controls": list, "parts": parts}))
}

fn set_values(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clip.set";
    known(C, p, &["ids", "values"])?;
    let ids = ids_of(s, C, p)?;
    let given = p.get("values").and_then(Value::as_object).filter(|o| !o.is_empty()).ok_or_else(|| bad(C, "values: {control name: value}"))?;
    let mut plan: Vec<(NodeId, String, Option<AnimValue>)> = vec![];
    {
        let st = s.doc()?;
        for id in &ids {
            let n = st.doc.node(*id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
            let clip = st.doc.clip_of(n).ok_or_else(|| bad(C, format!("object {} is not an instance of a clip", id.0)))?;
            for (k, v) in given {
                let c = clip.control(k).ok_or_else(|| {
                    let names: Vec<&str> = clip.controls.iter().map(|c| c.name.as_str()).collect();
                    bad(
                        C,
                        format!(
                            "clip {} has no control {k:?} ({})",
                            clip.symbol,
                            if names.is_empty() { "none yet: anim.clip.control adds one".into() } else { names.join(", ") }
                        ),
                    )
                })?;
                plan.push((*id, k.clone(), if v.is_null() { None } else { Some(parse_value(C, c, v)?) }));
            }
        }
    }
    let n = ids.len();
    s.edit("Set Clip Controls", |d, _| {
        for (id, name, v) in plan {
            if let Some(node) = d.node_mut(id) {
                let mut c = node.clip.clone().unwrap_or_default();
                match v {
                    Some(v) => {
                        c.values.insert(name, v);
                    }
                    None => {
                        c.values.remove(&name);
                    }
                }
                node.clip = (c != ClipClock::default()).then_some(c);
            }
        }
        Ok(())
    })?;
    Ok(json!({"set": n}))
}

/// The value of a key on an instance's control (`anim.setKey {prop: "control:<name>"}`): checked against the
/// control's kind, or the instance's value at `t` when none is given.
pub fn control_key_value(s: &Session, c: &str, id: NodeId, name: &str, v: Option<&Value>, t: f64) -> Result<AnimValue> {
    let st = s.doc()?;
    let n = st.doc.node(id).ok_or_else(|| bad(c, format!("no object {}", id.0)))?;
    let clip = st.doc.clip_of(n).ok_or_else(|| bad(c, format!("object {} is not an instance of a clip: only clip instances have controls", id.0)))?;
    let ctl = clip.control(name).ok_or_else(|| bad(c, format!("clip {} has no control {name:?}", clip.symbol)))?;
    match v {
        Some(v) if !v.is_null() => parse_value(c, ctl, v),
        _ => Ok(super::animation::current(&st.doc, id, &Prop::Control { name: name.to_string() }, t).unwrap_or_else(|| ctl.default.clone())),
    }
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
    use serde_json::{Value, json};
    use splinx_doc::{Node, NodeId, NodeKind};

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

    /// A lower third made a clip with a text, a colour and a checkbox control; two instances set their own values,
    /// one keys its colour, and frames show each instance with its own.
    #[test]
    fn clip_controls_are_set_and_keyed_per_instance() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let bar = s
            .execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 160, "height": 40, "appearance": {"fill": "#3B5BDB", "stroke": null}}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        s.execute("object.setProps", &json!({"name": "Bar"})).unwrap();
        let label = s.execute("text.create", &json!({"x": 30, "y": 46, "text": "Name", "size": 18})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.setProps", &json!({"name": "Label"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [bar], "prop": "scaleX", "t": 0, "value": 0.1})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [bar], "prop": "scaleX", "t": 0.5, "value": 1})).unwrap();
        let first = s.execute("anim.clip.make", &json!({"ids": [bar, label], "name": "Lower Third"})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.clip.control", &json!({"symbol": "Lower Third", "name": "Title", "target": "Label", "prop": "text"})).unwrap();
        s.execute("anim.clip.control", &json!({"symbol": "Lower Third", "name": "Colour", "target": "Bar", "prop": "fill"})).unwrap();
        let r = s.execute("anim.clip.control", &json!({"ids": [first], "name": "Show bar", "target": bar, "prop": "shown"})).unwrap();
        assert_eq!(r["controls"].as_array().unwrap().len(), 3, "{r}");
        assert!(s.execute("anim.clip.control", &json!({"symbol": "Lower Third", "name": "X", "target": "Nope", "prop": "x"})).is_err());
        assert!(
            s.execute("anim.clip.control", &json!({"symbol": "Lower Third", "name": "X", "target": "Bar", "prop": "x", "colour": 1})).is_err(),
            "unknown parameter"
        );
        let second = s.execute("symbol.place", &json!({"name": "Lower Third", "x": 200, "y": 140})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.clip.set", &json!({"ids": [second], "values": {"Title": "Ada Lovelace", "Colour": "#E8590C", "Show bar": true}})).unwrap();
        assert!(s.execute("anim.clip.set", &json!({"ids": [second], "values": {"Colour": 3}})).is_err(), "a colour is #rrggbb");
        assert!(s.execute("anim.clip.set", &json!({"ids": [second], "values": {"Size": 3}})).is_err(), "no such control");
        let c = s.execute("anim.clip.controls", &json!({"id": second})).unwrap();
        let get = |c: &Value, n: &str| c["controls"].as_array().unwrap().iter().find(|x| x["name"] == n).unwrap().clone();
        assert_eq!(get(&c, "Title")["value"], "Ada Lovelace");
        assert_eq!(get(&c, "Title")["default"], "Name");
        assert_eq!(get(&c, "Colour")["kind"], "color");
        assert_eq!(c["parts"].as_array().unwrap().len(), 2, "{c}");
        let c = s.execute("anim.clip.controls", &json!({"id": first})).unwrap();
        assert_eq!(get(&c, "Colour")["value"], "#3b5bdb", "the first keeps the defaults");
        // keys on the second's colour: orange to green over a second
        s.execute("anim.setKey", &json!({"ids": [second], "prop": "control:Colour", "t": 0, "value": "#E8590C", "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [second], "prop": "control:Colour", "t": 1, "value": "#2B8A3E"})).unwrap();
        assert!(s.execute("anim.setKey", &json!({"ids": [second], "prop": "control:Colour", "t": 1, "value": "nope"})).is_err());
        assert!(s.execute("anim.setKey", &json!({"ids": [first], "prop": "control:Size", "t": 1, "value": 2})).is_err());
        let doc = s.doc().unwrap().doc.clone();
        let a = doc.animation.as_deref().cloned().unwrap();
        let posed = splinx_doc::posecache::PoseCache::new().pose(&a, &doc, 1.0).doc;
        let fill_text = |id: u64| {
            let n = posed.node(NodeId(id)).unwrap();
            let mut fill = None;
            let mut text = None;
            n.walk(&mut |c: &Node| match &c.kind {
                NodeKind::Text(t) => text = Some(t.plain_text()),
                NodeKind::Path { .. } => fill = c.appearance.fill().and_then(|f| f.paint.color()).map(|c| c.to_hex()),
                _ => {}
            });
            (fill, text)
        };
        assert_eq!(fill_text(first), (Some("#3b5bdb".into()), Some("Name".into())));
        assert_eq!(fill_text(second), (Some("#2b8a3e".into()), Some("Ada Lovelace".into())), "keyed to green by 1 s");
        // the checkbox off hides the bar
        s.execute("anim.clip.set", &json!({"ids": [first], "values": {"Show bar": false}})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let posed = splinx_doc::posecache::PoseCache::new().pose(&a, &doc, 1.0).doc;
        let mut shown = vec![];
        posed.node(NodeId(first)).unwrap().walk(&mut |c: &Node| {
            if matches!(c.kind, NodeKind::Path { .. }) {
                shown.push(c.visible);
            }
        });
        assert_eq!(shown, [false]);
        // reset to the default, remove a control, undo
        s.execute("anim.clip.set", &json!({"ids": [second], "values": {"Title": null}})).unwrap();
        assert_eq!(get(&s.execute("anim.clip.controls", &json!({"id": second})).unwrap(), "Title")["value"], "Name");
        s.execute("anim.clip.control", &json!({"symbol": "Lower Third", "name": "Show bar", "remove": true})).unwrap();
        assert_eq!(s.execute("anim.clip.controls", &json!({"symbol": "Lower Third"})).unwrap()["controls"].as_array().unwrap().len(), 2);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(
            s.execute("anim.clip.controls", &json!({"symbol": "Lower Third"})).unwrap()["controls"].as_array().unwrap().len(),
            3,
            "one undo step"
        );
    }

    /// A clip instance measures by its art (its selection box is the art's, not a placeholder), and still exports
    /// draw it with its own control values.
    #[test]
    fn a_clip_instance_has_its_arts_bounds_and_exports_with_its_values() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 500, "height": 300})).unwrap();
        let bar = s
            .execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 40, "appearance": {"fill": "#3B5BDB", "stroke": null}}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        s.execute("object.setProps", &json!({"name": "Bar"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [bar], "prop": "opacity", "t": 0, "value": 100})).unwrap();
        let first = s.execute("anim.clip.make", &json!({"ids": [bar], "name": "Badge"})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.clip.control", &json!({"symbol": "Badge", "name": "Colour", "target": "Bar", "prop": "fill"})).unwrap();
        let second = s.execute("symbol.place", &json!({"name": "Badge", "x": 300, "y": 200})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.clip.set", &json!({"ids": [second], "values": {"Colour": "#E8590C"}})).unwrap();
        let b = s.transform_bounds(&[NodeId(first)]).unwrap();
        assert!((b.width() - 100.0).abs() < 1e-6 && (b.height() - 40.0).abs() < 1e-6, "{b:?}");
        assert!((b.x0 - 50.0).abs() < 1e-6 && (b.y0 - 50.0).abs() < 1e-6, "where it was drawn: {b:?}");
        let b = s.transform_bounds(&[NodeId(second)]).unwrap();
        assert!((b.center().x - 300.0).abs() < 1e-6 && (b.width() - 100.0).abs() < 1e-6, "{b:?}");
        let svg = s.execute("document.serialize", &json!({"format": "svg"})).unwrap();
        let text = svg["text"].as_str().or_else(|| svg["data"].as_str()).unwrap_or_default().to_lowercase();
        assert!(text.contains("e8590c"), "the second instance's own colour in the SVG");
        assert!(text.contains("3b5bdb"), "the first keeps the default");
        // the document itself keeps its instances
        let doc = s.doc().unwrap().doc.clone();
        assert!(matches!(doc.node(NodeId(second)).unwrap().kind, NodeKind::SymbolInstance { .. }));
    }
}
