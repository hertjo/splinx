//! Keyframe animation commands (`anim.*`): keys on objects' properties, the timeline's length, frame rate and loop,
//! and the values at a time. The animation itself is [`splinx_doc::animation`]; each change is one undo step.

use serde_json::{Value, json};
use splinx_color::Color;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop};
use splinx_doc::{Document, NodeId};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.setKey",
            "Set Keyframe",
            [],
            None,
            "{ids?: [id] (the selection), prop: \"x\"|\"y\"|\"rotation\"|\"scale\"|\"scaleX\"|\"scaleY\"|\"opacity\"|\"fill\"|\"stroke\"|\"strokeWidth\"|\"effect:<effect id>:<param path>\" (e.g. effect:threeD.extrude:fog.smokeTime), t: s, value?: number (x/y pt from the rest pose, rotation °, scale ×, opacity 0–1, strokeWidth pt, effect param) | \"#rrggbb\" (fill, stroke); without: the value the object has there now, ease?: \"linear\"|\"smooth\"|\"in\"|\"out\"|\"hold\"|\"cubic-bezier(x1,y1,x2,y2)\" (how it moves on to the next key; smooth)} set a keyframe on each object (one undo step) → {keys}",
            has_doc,
            set_key
        ),
        cmd!(
            "anim.removeKey",
            "Remove Keyframe",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every property), t: s} remove the keyframes at that time (within a frame) → {removed}",
            has_doc,
            remove_key
        ),
        cmd!(
            "anim.moveKey",
            "Move Keyframe",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every property), from: s, to: s} move the keyframes at one time to another → {moved}",
            has_doc,
            move_key
        ),
        cmd!(
            "anim.setEase",
            "Set Keyframe Ease",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every property), t: s, ease: \"linear\"|\"smooth\"|\"in\"|\"out\"|\"hold\"|\"cubic-bezier(x1,y1,x2,y2)\"} how the value moves on from the keyframes at t → {changed}",
            has_doc,
            set_ease
        ),
        cmd!(
            "anim.settings",
            "Animation Settings",
            [],
            None,
            "{duration?: s (0.1–600), fps?: 1–120, loop?: bool} the timeline's length, frame rate and looping (one undo step); no params → the settings",
            has_doc,
            settings
        ),
        cmd!(
            "anim.clear",
            "Clear Animation",
            [],
            None,
            "{ids?: [id] (every object), prop?: name (every property)} remove those objects' tracks (all of them: the animation)",
            has_doc,
            clear
        ),
        cmd!(
            query "anim.list",
            "List Animation",
            [],
            None,
            "{ids?: [id] (every animated object)} → {duration, fps, loop, tracks: [{id, prop, keys: [{t, value, ease}]}]}",
            has_doc,
            list
        ),
        cmd!(
            query "anim.valueAt",
            "Animated Value",
            [],
            None,
            "{id, prop, t: s} → the property's value at that time (its rest value when it has no keys)",
            has_doc,
            value_at
        ),
    ]
}

/// The objects a command acts on: `ids`, else the selection.
fn targets(s: &Session, c: &str, p: &Value) -> Result<Vec<NodeId>> {
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        Some(Value::Number(n)) => n.as_u64().map(NodeId).into_iter().collect(),
        _ => st.selection.objects.to_vec(),
    };
    if ids.is_empty() {
        return Err(bad(c, "select objects or pass ids"));
    }
    if let Some(missing) = ids.iter().find(|id| st.doc.node(**id).is_none()) {
        return Err(bad(c, format!("no object {}", missing.0)));
    }
    Ok(ids)
}

fn prop_of(c: &str, p: &Value) -> Result<Option<Prop>> {
    match p.get("prop") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Prop::parse(s).map(Some).ok_or_else(|| {
            bad(c, format!("prop `{s}`: x, y, rotation, scale, scaleX, scaleY, opacity, fill, stroke, strokeWidth or effect:<id>:<param>"))
        }),
        Some(_) => Err(bad(c, "prop must be a name")),
    }
}

fn time(c: &str, p: &Value, key: &str) -> Result<f64> {
    p.get(key).and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(c, format!("{key} must be a time in seconds (≥ 0)")))
}

fn ease_of(c: &str, p: &Value) -> Result<Option<Ease>> {
    match p.get("ease").and_then(Value::as_str) {
        None => Ok(None),
        Some(e) => Ease::parse(e).map(Some).ok_or_else(|| bad(c, format!("ease `{e}`: linear, smooth, in, out, hold or cubic-bezier(x1,y1,x2,y2)"))),
    }
}

/// A key's value as JSON (numbers, colours as #rrggbb).
fn value_json(v: &AnimValue) -> Value {
    match v {
        AnimValue::Number(n) => json!(n),
        AnimValue::Color(c) => json!(c.to_hex()),
    }
}

fn ease_name(e: Ease) -> String {
    match e {
        Ease::Linear => "linear".into(),
        Ease::Smooth => "smooth".into(),
        Ease::In => "in".into(),
        Ease::Out => "out".into(),
        Ease::Hold => "hold".into(),
        Ease::Bezier([a, b, c, d]) => format!("cubic-bezier({a}, {b}, {c}, {d})"),
    }
}

/// What `id`'s `prop` is at `t` in `doc`: its key-framed value, else what the object has as drawn (transform offsets
/// at rest, its opacity, fill, stroke, stroke width, effect parameter).
pub fn current(doc: &Document, id: NodeId, prop: &Prop, t: f64) -> Option<AnimValue> {
    if let Some(v) = doc.animation.as_ref().and_then(|a| a.track(id, prop)).and_then(|tr| tr.at(t)) {
        return Some(v);
    }
    let n = doc.node(id)?;
    Some(match prop {
        p if p.is_transform() => AnimValue::Number(p.rest()),
        Prop::Opacity => AnimValue::Number(f64::from(n.opacity)),
        Prop::Fill => AnimValue::Color(n.appearance.fill().and_then(|f| f.paint.color()).unwrap_or(Color::rgb(0.0, 0.0, 0.0))),
        Prop::Stroke => AnimValue::Color(n.appearance.stroke().and_then(|s| s.paint.color()).unwrap_or(Color::rgb(0.0, 0.0, 0.0))),
        Prop::StrokeWidth => AnimValue::Number(n.appearance.stroke().map_or(0.0, |s| s.width)),
        Prop::Effect { effect, param } => {
            let e = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == *effect)?;
            AnimValue::Number(e.params.pointer(param).and_then(Value::as_f64).unwrap_or(0.0))
        }
        _ => return None,
    })
}

fn set_key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.setKey";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?.ok_or_else(|| bad(C, "prop is required"))?;
    let t = time(C, p, "t")?;
    let ease = ease_of(C, p)?;
    let given = match p.get("value") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) if !prop.is_color() => n.as_f64().map(AnimValue::Number),
        Some(Value::String(h)) if prop.is_color() => {
            Some(AnimValue::Color(Color::from_hex(h).ok_or_else(|| bad(C, format!("colour `{h}`: #rrggbb")))?))
        }
        Some(_) if prop.is_color() => return Err(bad(C, "a fill or stroke key's value is a colour, #rrggbb")),
        Some(_) => return Err(bad(C, "value must be a number")),
    };
    if let Prop::Effect { effect, .. } = &prop {
        let st = s.doc()?;
        if let Some(id) = ids.iter().find(|id| st.doc.node(**id).is_some_and(|n| !n.appearance.effects.iter().any(|e| e.visible && e.id == *effect)))
        {
            return Err(bad(C, format!("object {} has no `{effect}` effect", id.0)));
        }
    }
    // each object's value: the one given, else its own now
    let values: Vec<(NodeId, AnimValue)> = {
        let st = s.doc()?;
        ids.iter().filter_map(|id| given.clone().or_else(|| current(&st.doc, *id, &prop, t)).map(|v| (*id, v))).collect()
    };
    let n = values.len();
    s.edit("Set Keyframe", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, v) in values {
            a.track_mut(id, &prop).set(t, v, ease);
        }
        // a key past the end lengthens the timeline
        a.duration = a.duration.max(t);
        Ok(())
    })?;
    Ok(json!({"keys": n}))
}

/// Run `f` on each matching track; drop tracks left empty, and the animation when it has none.
fn on_tracks(d: &mut Document, ids: &[NodeId], prop: Option<&Prop>, mut f: impl FnMut(&mut splinx_doc::animation::Track) -> usize) -> usize {
    let Some(a) = d.animation.as_mut() else { return 0 };
    let mut n = 0;
    for tr in a.tracks.iter_mut().filter(|tr| ids.contains(&tr.node) && prop.is_none_or(|p| tr.prop == *p)) {
        n += f(tr);
    }
    a.tracks.retain(|tr| !tr.keys.is_empty());
    if a.tracks.is_empty() && *a.as_ref() == (Animation { tracks: vec![], ..Animation::default() }) {
        d.animation = None;
    }
    n
}

const NEAR: f64 = 1e-4;

fn remove_key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.removeKey";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    let t = time(C, p, "t")?;
    let n = s.edit("Remove Keyframe", |d, _| {
        Ok(on_tracks(d, &ids, prop.as_ref(), |tr| {
            let before = tr.keys.len();
            tr.keys.retain(|k| (k.t - t).abs() >= NEAR);
            before - tr.keys.len()
        }))
    })?;
    Ok(json!({"removed": n}))
}

fn move_key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.moveKey";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    let (from, to) = (time(C, p, "from")?, time(C, p, "to")?);
    let n = s.edit("Move Keyframe", |d, _| {
        let n = on_tracks(d, &ids, prop.as_ref(), |tr| {
            let Some(i) = tr.keys.iter().position(|k| (k.t - from).abs() < NEAR) else { return 0 };
            let k = tr.keys.remove(i);
            tr.set(to, k.value, Some(k.ease));
            1
        });
        if let Some(a) = d.animation.as_mut() {
            a.duration = a.duration.max(to);
        }
        Ok(n)
    })?;
    Ok(json!({"moved": n}))
}

fn set_ease(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.setEase";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    let t = time(C, p, "t")?;
    let ease = ease_of(C, p)?.ok_or_else(|| bad(C, "ease is required"))?;
    let n = s.edit("Set Keyframe Ease", |d, _| {
        Ok(on_tracks(d, &ids, prop.as_ref(), |tr| tr.keys.iter_mut().filter(|k| (k.t - t).abs() < NEAR).map(|k| k.ease = ease).count()))
    })?;
    Ok(json!({"changed": n}))
}

fn settings_json(a: &Animation) -> Value {
    json!({"duration": a.duration, "fps": a.fps, "loop": a.looping})
}

fn settings(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.settings";
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let mut new = cur.clone();
    if let Some(v) = p.get("duration") {
        new.duration = v.as_f64().filter(|d| (0.1..=600.0).contains(d)).ok_or_else(|| bad(C, "duration: 0.1–600 s"))?;
    }
    if let Some(v) = p.get("fps") {
        new.fps = v.as_f64().filter(|f| (1.0..=120.0).contains(f)).ok_or_else(|| bad(C, "fps: 1–120"))?;
    }
    if let Some(v) = p.get("loop") {
        new.looping = v.as_bool().ok_or_else(|| bad(C, "loop must be true or false"))?;
    }
    if new != cur {
        let keep = new.clone();
        s.edit("Animation Settings", |d, _| {
            d.animation = Some(Box::new(keep));
            Ok(())
        })?;
    }
    Ok(settings_json(&new))
}

fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clear";
    let prop = prop_of(C, p)?;
    let ids: Option<Vec<NodeId>> = p.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(NodeId).collect());
    if s.doc()?.doc.animation.is_none() {
        return Ok(json!({"removed": 0}));
    }
    let n = s.edit("Clear Animation", |d, _| {
        let Some(a) = d.animation.as_mut() else { return Ok(0) };
        let before = a.tracks.len();
        a.tracks.retain(|tr| !(ids.as_ref().is_none_or(|ids| ids.contains(&tr.node)) && prop.as_ref().is_none_or(|p| tr.prop == *p)));
        let n = before - a.tracks.len();
        if a.tracks.is_empty() && ids.is_none() && prop.is_none() {
            d.animation = None;
        }
        Ok(n)
    })?;
    Ok(json!({"removed": n}))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let Some(a) = st.doc.animation.as_deref() else {
        return Ok(json!({"duration": Animation::default().duration, "fps": Animation::default().fps, "loop": false, "tracks": []}));
    };
    let only: Option<Vec<u64>> = p.get("ids").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_u64).collect());
    let tracks: Vec<Value> = a
        .tracks
        .iter()
        .filter(|tr| only.as_ref().is_none_or(|o| o.contains(&tr.node.0)))
        .map(|tr| {
            json!({
                "id": tr.node.0,
                "prop": tr.prop.name(),
                "keys": tr.keys.iter().map(|k| json!({"t": k.t, "value": value_json(&k.value), "ease": ease_name(k.ease)})).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut out = settings_json(a);
    out["tracks"] = json!(tracks);
    Ok(out)
}

fn value_at(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.valueAt";
    let id = p.get("id").and_then(Value::as_u64).map(NodeId).ok_or_else(|| bad(C, "id is required"))?;
    let prop = prop_of(C, p)?.ok_or_else(|| bad(C, "prop is required"))?;
    let t = time(C, p, "t")?;
    let st = s.doc()?;
    current(&st.doc, id, &prop, t).map(|v| value_json(&v)).ok_or_else(|| bad(C, format!("object {} has no {}", id.0, prop.name())))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn square(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap()
    }

    #[test]
    fn keys_set_list_and_undo_as_one_step() {
        let mut s = Session::new();
        let id = square(&mut s);
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 2, "value": 120, "ease": "linear"})).unwrap();
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert_eq!(l["tracks"][0]["id"], id);
        assert_eq!(l["tracks"][0]["keys"][0]["value"], 0.0, "the current value: at rest");
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": 1})).unwrap(), json!(60.0));
        s.execute("edit.undo", &json!({})).unwrap();
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert_eq!(l["tracks"][0]["keys"].as_array().unwrap().len(), 1, "the second key undone");
    }

    #[test]
    fn colours_effects_and_bad_input_are_checked() {
        let mut s = Session::new();
        let id = square(&mut s);
        assert!(s.execute("anim.setKey", &json!({"prop": "fill", "t": 1, "value": 3})).is_err());
        assert!(s.execute("anim.setKey", &json!({"prop": "wobble", "t": 1})).is_err());
        assert!(s.execute("anim.setKey", &json!({"prop": "effect:threeD.extrude:rotateY", "t": 1, "value": 30})).is_err(), "no such effect");
        s.execute("anim.setKey", &json!({"prop": "fill", "t": 1, "value": "#3366ff"})).unwrap();
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "fill", "t": 3})).unwrap(), json!("#3366ff"));
        s.execute("effect.apply", &json!({"effect": "threeD.extrude"})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "effect:threeD.extrude:rotateY", "t": 4, "value": 90})).unwrap();
        // the timeline grew to hold it
        assert_eq!(s.execute("anim.settings", &json!({})).unwrap()["duration"], 5.0);
        s.execute("anim.setKey", &json!({"prop": "opacity", "t": 8, "value": 0})).unwrap();
        assert_eq!(s.execute("anim.settings", &json!({})).unwrap()["duration"], 8.0);
    }

    #[test]
    fn keys_move_ease_and_go() {
        let mut s = Session::new();
        let id = square(&mut s);
        for (t, v) in [(0, 0), (1, 90)] {
            s.execute("anim.setKey", &json!({"prop": "rotation", "t": t, "value": v})).unwrap();
        }
        assert_eq!(s.execute("anim.moveKey", &json!({"from": 1, "to": 3})).unwrap()["moved"], 1);
        s.execute("anim.setEase", &json!({"t": 0, "ease": "linear"})).unwrap();
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "rotation", "t": 1.5})).unwrap(), json!(45.0));
        assert_eq!(s.execute("anim.removeKey", &json!({"t": 3})).unwrap()["removed"], 1);
        s.execute("anim.clear", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.animation.is_none());
        let l = s.execute("anim.settings", &json!({"duration": 12, "fps": 60, "loop": true})).unwrap();
        assert_eq!(l, json!({"duration": 12.0, "fps": 60.0, "loop": true}));
        assert!(s.execute("anim.settings", &json!({"fps": 500})).is_err());
    }
}
