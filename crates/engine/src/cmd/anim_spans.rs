//! In and out points (`anim.span`, `anim.slide`, `anim.sequence`): when objects exist on the timeline.
//!
//! An object with a span is drawn from its in point up to its out point and not at all outside them, so a title
//! can appear at a beat and go at the next without opacity keys. Sliding moves an object's span and every key it
//! has together; sequencing places objects one after another, each starting as the one before ends (less an
//! overlap), keys and all. Each is one undo step.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{Animation, Tied};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.span",
            "Set In and Out Points",
            [],
            None,
            "{ids?: [id] (the selection), in?: s | {at: a marker or narration word, n?: which one (1), offset?: s (0)} (the object's in point; default: its current one, else 0; tied to a marker it moves with it, so re-voicing the narration and making its word markers again moves it), out?: s | {at, n?, offset?} (its out point; default: its current one, else the timeline's end), remove?: true (always there again)} when the objects exist: each is drawn from its in point up to its out point and not at all outside them (its keys stay where they are; the timeline grows to the last out point) (one undo step) → {spans: [{id, in, out}]}",
            has_doc,
            span
        ),
        cmd!(
            "anim.slide",
            "Slide in Time",
            [],
            None,
            "{ids?: [id] (the selection), by: s (negative: earlier)} move the objects in time: their in and out points and every key they have together, as dragging an object's bar on the Timeline does; nothing may go before 0 (one undo step) → {moved, spans: [{id, in, out}]}",
            has_doc,
            slide
        ),
        cmd!(
            "anim.sequence",
            "Sequence Objects",
            [],
            None,
            "{ids?: [id] (the selection, in the order selected), overlap?: s (0; negative leaves a gap), start?: s (the first object's in point as it is)} place the objects one after another: each starts as the one before ends, less the overlap, moving its keys with it; an object's length is its span, else the stretch from its first key to its last, else 1 s, and it gets a span of that length (one undo step) → {spans: [{id, in, out}]}",
            has_doc,
            sequence
        ),
    ]
}

/// Where `node` starts and how long it lasts: its span, else its keys' stretch, else from 0 for 1 s.
pub fn extent(a: &Animation, node: NodeId) -> (f64, f64) {
    if let Some(sp) = a.span(node) {
        return (sp.start, sp.end - sp.start);
    }
    let times = a.tracks.iter().filter(|tr| tr.node == node).flat_map(|tr| tr.keys.iter().map(|k| k.t));
    let (lo, hi) = times.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| (lo.min(t), hi.max(t)));
    if hi - lo > 1e-6 {
        (lo, hi - lo)
    } else if lo.is_finite() {
        (lo, 1.0)
    } else {
        (0.0, 1.0)
    }
}

/// Move `node`'s span and keys by `by` seconds in `a`.
pub fn slide_node(a: &mut Animation, node: NodeId, by: f64) {
    for tr in a.tracks.iter_mut().filter(|tr| tr.node == node) {
        for k in &mut tr.keys {
            k.t = (k.t + by).max(0.0);
        }
    }
    for sp in a.spans.iter_mut().filter(|sp| sp.node == node) {
        sp.start = (sp.start + by).max(0.0);
        sp.end = (sp.end + by).max(sp.start + 1e-3);
    }
}

fn spans_json(a: &Animation, ids: &[NodeId]) -> Value {
    json!(ids.iter().filter_map(|id| a.span(*id)).map(|sp| json!({"id": sp.node.0, "in": sp.start, "out": sp.end})).collect::<Vec<_>>())
}

/// The latest time anything in `a` reaches: the timeline grows to it.
fn grow(a: &mut Animation) {
    let last_key = a.tracks.iter().flat_map(|tr| tr.keys.iter().map(|k| k.t)).fold(0.0, f64::max);
    let last_out = a.spans.iter().map(|sp| sp.end).fold(0.0, f64::max);
    a.duration = a.duration.max(last_key).max(last_out).min(600.0);
}

fn span(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.span";
    let ids = super::animation::targets(s, C, p)?;
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    // each: seconds, or tied to a marker (a spoken word) and where it is now
    let given = |k: &str| p.get(k).filter(|v| !v.is_null()).map(|v| super::anim_markers::time_param(s, C, k, v)).transpose();
    let (tin, tout) = (given("in")?, given("out")?);
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let mut set = vec![];
    for id in &ids {
        let (a, b) = cur.span(*id).map_or((0.0, cur.duration), |sp| (sp.start, sp.end));
        let (a, b) = (tin.as_ref().map_or(a, |x| x.0), tout.as_ref().map_or(b, |x| x.0));
        if !remove && b - a < 1e-3 {
            return Err(bad(C, format!("object {}: in ({a} s) must come before out ({b} s)", id.0)));
        }
        set.push((*id, (a, b)));
    }
    let out = s.edit("Set In and Out Points", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for (id, ab) in &set {
            a.set_span(*id, (!remove).then_some(*ab));
            // a time given lets go of the marker the point was tied to, or ties it to the one given
            for (what, given, t) in [(Tied::In, &tin, ab.0), (Tied::Out, &tout, ab.1)] {
                if remove || given.is_some() {
                    a.ties.retain(|x| !(x.node == *id && x.what == what));
                }
                if let (false, Some((_, Some(cue)))) = (remove, given) {
                    a.tie(*id, what, t, cue.clone());
                }
            }
        }
        grow(a);
        Ok(spans_json(a, &ids))
    })?;
    Ok(json!({"spans": out}))
}

fn slide(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.slide";
    let ids = super::animation::targets(s, C, p)?;
    let by = p.get("by").and_then(Value::as_f64).filter(|b| b.is_finite()).ok_or_else(|| bad(C, "by: seconds to move them"))?;
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let earliest = ids
        .iter()
        .flat_map(|id| {
            let keys = cur.tracks.iter().filter(move |tr| tr.node == *id).flat_map(|tr| tr.keys.iter().map(|k| k.t));
            keys.chain(cur.span(*id).map(|sp| sp.start))
        })
        .fold(f64::INFINITY, f64::min);
    if earliest.is_finite() && earliest + by < -1e-6 {
        return Err(bad(C, "that would move something before 0 s"));
    }
    let out = s.edit("Slide in Time", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for id in &ids {
            slide_node(a, *id, by);
        }
        grow(a);
        Ok(spans_json(a, &ids))
    })?;
    Ok(json!({"moved": ids.len(), "spans": out}))
}

fn sequence(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.sequence";
    let ids = super::animation::targets(s, C, p)?;
    if ids.len() < 2 {
        return Err(bad(C, "select two or more objects"));
    }
    let overlap = p.get("overlap").and_then(Value::as_f64).unwrap_or(0.0);
    // (a timeline is at most 600 s long: a larger gap or overlap would push spans past any finite time)
    if !overlap.is_finite() || overlap.abs() > 600.0 {
        return Err(bad(C, "overlap: seconds, from -600 to 600"));
    }
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let mut at = p.get("start").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).unwrap_or_else(|| extent(&cur, ids[0]).0);
    // where each goes: its in point is the end of the one before, less the overlap
    let mut plan = vec![];
    for id in &ids {
        let (start, len) = extent(&cur, *id);
        plan.push((*id, at - start, at, len));
        at = (at + len - overlap.min(len)).max(0.0);
    }
    let out = s.edit("Sequence Objects", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for (id, by, start, len) in &plan {
            slide_node(a, *id, *by);
            a.set_span(*id, Some((*start, start + len)));
        }
        grow(a);
        Ok(spans_json(a, &ids))
    })?;
    Ok(json!({"spans": out}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn boxes(s: &mut Session, n: usize) -> Vec<u64> {
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        (0..n)
            .map(|k| {
                let id =
                    s.execute("shape.rectangle", &json!({"x": 20 + 50 * k, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
                s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0})).unwrap();
                s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 40})).unwrap();
                id
            })
            .collect()
    }

    fn shown(s: &mut Session, id: u64, t: f64) -> bool {
        let doc = s.doc().unwrap().doc.clone();
        let f = doc.animation.as_deref().unwrap().frame(&doc, t);
        f.node(splinx_doc::NodeId(id)).unwrap().visible
    }

    #[test]
    fn in_and_out_points_tied_to_markers_follow_them() {
        let mut s = Session::new();
        let id = boxes(&mut s, 1)[0];
        s.execute("anim.marker.set", &json!({"name": "drop", "t": 1})).unwrap();
        let r = s.execute("anim.span", &json!({"ids": [id], "in": {"at": "drop", "offset": -0.25}, "out": 3})).unwrap();
        assert_eq!(r["spans"], json!([{"id": id, "in": 0.75, "out": 3.0}]));
        // the marker moves (a re-voiced word): the in point goes with it, the fixed out point stays
        s.execute("anim.marker.set", &json!({"name": "drop", "t": 2})).unwrap();
        assert!(!shown(&mut s, id, 1.5) && shown(&mut s, id, 1.75) && !shown(&mut s, id, 3.0));
        // a fixed time lets go of the marker
        s.execute("anim.span", &json!({"ids": [id], "in": 0.5})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "drop", "t": 1})).unwrap();
        assert!(shown(&mut s, id, 0.5));
        for bad in [json!({"at": "nowhere"}), json!({"at": "drop", "n": 0}), json!({"at": "drop", "when": 1}), json!("soon")] {
            assert!(s.execute("anim.span", &json!({"ids": [id], "in": bad})).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_object_exists_only_between_its_in_and_out_points() {
        let mut s = Session::new();
        let id = boxes(&mut s, 1)[0];
        let r = s.execute("anim.span", &json!({"ids": [id], "in": 0.5, "out": 2})).unwrap();
        assert_eq!(r["spans"], json!([{"id": id, "in": 0.5, "out": 2.0}]));
        assert!(!shown(&mut s, id, 0.25) && shown(&mut s, id, 0.5) && shown(&mut s, id, 1.9) && !shown(&mut s, id, 2.0));
        assert!(s.execute("anim.span", &json!({"ids": [id], "in": 3})).is_err(), "in after out");
        // sliding moves the span and the keys
        s.execute("anim.slide", &json!({"ids": [id], "by": 1})).unwrap();
        assert!(!shown(&mut s, id, 1.25) && shown(&mut s, id, 1.5));
        let x = s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": 2})).unwrap();
        assert_eq!(x, json!(40.0), "the key at 1 s is at 2 s");
        assert!(s.execute("anim.slide", &json!({"ids": [id], "by": -5})).is_err());
        s.execute("anim.span", &json!({"ids": [id], "remove": true})).unwrap();
        assert!(shown(&mut s, id, 0.0));
    }

    #[test]
    fn sequence_places_objects_one_after_another_with_an_overlap() {
        let mut s = Session::new();
        let ids = boxes(&mut s, 3);
        let r = s.execute("anim.sequence", &json!({"ids": ids, "overlap": 0.25})).unwrap();
        let spans: Vec<(f64, f64)> = r["spans"].as_array().unwrap().iter().map(|v| (v["in"].as_f64().unwrap(), v["out"].as_f64().unwrap())).collect();
        assert_eq!(spans, vec![(0.0, 1.0), (0.75, 1.75), (1.5, 2.5)]);
        // the third box's move starts at its in point
        let x = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": ids[2], "prop": "x", "t": t})).unwrap().as_f64().unwrap();
        assert_eq!((x(&mut s, 1.5), x(&mut s, 2.5)), (0.0, 40.0));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(x(&mut s, 1.0), 40.0, "one undo step");
    }
}
