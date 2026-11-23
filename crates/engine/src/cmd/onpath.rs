//! Objects on Path (`object.onPath.*`): objects attached to a path that slide along it
//! ([`splinx_doc::onpath`]).
//!
//! `object.onPath.attach` puts the objects and the path in an Objects on Path group, the path at
//! its bottom; the objects go along it in their order on the page, left to right. Every edit puts
//! them back on the path (`Session::edit` calls [`splinx_doc::onpath::refresh`]), so reshaping
//! the path carries them along. `object.onPath.options` sets the spacing, start, normal offset,
//! Rotate with Path, extra rotation and reference point; `object.onPath.place` stands objects at
//! given arc lengths; `object.onPath.moveMember` slides one object (its on-canvas widget) and
//! `object.onPath.slide` all of them (the Move All widget); `object.onPath.detach` takes one off
//! and `object.onPath.release` leaves a plain group.

use serde_json::{Value, json};
use splinx_doc::onpath::{Member, ObjectsOnPath, attachable, is_objects_on_path};
use splinx_doc::{Document, NodeId};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "object.onPath.attach",
            "Attach",
            ["Object", "Objects on Path"],
            None,
            "{path?: id of the path (default: the backmost selected path with length), ids?: the objects to attach (default: the other selected objects), spacing?: pt between neighbours along the path or \"auto\" (auto: spread evenly, the last at the end of an open path), start?: pt along the path to the first object (0), offset?: pt along the normal, + to the left of the direction of travel (0), align?: bool rotate with the path (true), rotate?: extra degrees counter-clockwise (0), pivot?: 0–8 reference point of each object that sits on the path, row by row from the top left (4: centre), positions?: [pt] arc length of each object (overrides the spacing)} put the objects and the path in an Objects on Path group: each object's reference point sits on the path, turned to its tangent; editing the path carries them along → {id, length, closed}",
            has_selection,
            attach
        ),
        cmd!(
            "object.onPath.options",
            "Objects on Path Options",
            [],
            None,
            "{ids?: Objects on Path groups or objects in them (default: the selection), spacing?: pt or \"auto\", start?: pt, offset?: pt, align?: bool, rotate?: degrees, pivot?: 0–8} set how the objects sit along the path (one undo step); with none of them, report the settings → {ids, spacing, start, offset, align, rotate, pivot}",
            has_doc,
            options
        ),
        cmd!(
            "object.onPath.place",
            "Place Objects on Path",
            [],
            None,
            "{id?: an Objects on Path group (default: the selected one), positions: [number|null] one per object in path order (null: back to the spacing), fractions?: bool (positions are 0–1 of the path's length, not pt)} stand the objects at those arc lengths → {id, positions: [pt]}",
            has_doc,
            place
        ),
        cmd!(
            "object.onPath.moveMember",
            "Move Object on Path",
            [],
            None,
            "{member: id of an object of an Objects on Path group, at?: pt along the path, by?: pt to move it (when at is not given), auto?: true to put it back where the spacing puts it} slide one object along its path (its on-canvas widget) → {group, member, at}",
            has_doc,
            move_member
        ),
        cmd!(
            "object.onPath.slide",
            "Move All on Path",
            [],
            None,
            "{ids?: Objects on Path groups (default: the selection), by: pt} slide every object of the groups along the path, keeping the distances between them; on an open path they stop at its ends, on a closed path they go round (the Move All widget) → {ids, start}",
            has_doc,
            slide
        ),
        cmd!(
            "object.onPath.detach",
            "Detach",
            ["Object", "Objects on Path"],
            None,
            "{member?: id of an object of an Objects on Path group (default: the selected objects inside one)} take the object off the path: it leaves the group, just above it, as drawn, and is selected → {group, member}",
            has_doc,
            detach
        ),
        cmd!(
            "object.onPath.release",
            "Release",
            ["Object", "Objects on Path"],
            None,
            "{ids?: Objects on Path groups or objects in them (default: the selection)} make them plain groups of the path and the objects where they are → {ids}",
            has_doc,
            release
        ),
        cmd!(
            query "object.onPath.info",
            "Objects on Path Info",
            [],
            None,
            "{id?: an Objects on Path group or an object in one (default: the selection)} → {id, path, length, closed, spacing, start, offset, align, rotate, pivot, members: [{id, at, own}]} (at: arc length in pt; own: true when the object has its own position)",
            has_doc,
            info
        ),
    ]
}

/// The Objects on Path group around `id` (or `id` itself).
pub fn group_of(d: &Document, id: NodeId) -> Option<NodeId> {
    d.ancestry(id).unwrap_or_default().into_iter().rev().find(|a| d.node(*a).is_some_and(is_objects_on_path))
}

fn groups_of(d: &Document, ids: &[NodeId]) -> Vec<NodeId> {
    let mut out = vec![];
    for id in ids {
        if let Some(g) = group_of(d, *id)
            && !out.contains(&g)
        {
            out.push(g);
        }
    }
    out
}

fn selected_groups(s: &Session) -> Vec<NodeId> {
    s.active().map(|st| groups_of(&st.doc, &st.selection.objects)).unwrap_or_default()
}

fn target_groups(s: &Session, p: &Value, c: &str) -> Result<Vec<NodeId>> {
    match ids_param(p, "ids") {
        Some(ids) if !ids.is_empty() => {
            let g = groups_of(&s.doc()?.doc, &ids);
            if g.is_empty() { Err(bad(c, "`ids` must name Objects on Path groups or objects in them")) } else { Ok(g) }
        }
        _ => {
            let g = selected_groups(s);
            if g.is_empty() { Err(bad(c, "select an Objects on Path group")) } else { Ok(g) }
        }
    }
}

/// The record and path length of group `g`.
fn measured(d: &Document, g: NodeId) -> Option<(ObjectsOnPath, f64, bool)> {
    let n = d.node(g)?;
    let rec = n.on_path.as_deref()?.clone();
    let path = n.children()?.iter().find(|c| c.id == rec.path)?;
    let (_, m) = attachable(path)?;
    Some((rec, m.length(), m.closed()))
}

/// The settings in `p` applied to `rec`; whether any was given.
fn apply_settings(rec: &mut ObjectsOnPath, p: &Value, c: &str) -> Result<bool> {
    let mut any = false;
    match p.get("spacing") {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) if s == "auto" => {
            rec.spacing = None;
            any = true;
        }
        Some(v) => {
            let g = v.as_f64().filter(|g| g.is_finite() && *g >= 0.0).ok_or_else(|| bad(c, "`spacing` must be 0 or more pt, or \"auto\""))?;
            rec.spacing = Some(g);
            any = true;
        }
    }
    for (k, slot) in [("start", &mut rec.start), ("offset", &mut rec.offset), ("rotate", &mut rec.rotate)] {
        if let Some(v) = p.get(k).filter(|v| !v.is_null()) {
            *slot = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(c, format!("`{k}` must be a finite number")))?;
            any = true;
        }
    }
    if let Some(v) = p.get("align").filter(|v| !v.is_null()) {
        rec.align = v.as_bool().ok_or_else(|| bad(c, "`align` must be true or false"))?;
        any = true;
    }
    if let Some(v) = p.get("pivot").filter(|v| !v.is_null()) {
        rec.pivot = v.as_u64().filter(|n| *n <= 8).ok_or_else(|| bad(c, "`pivot` must be a whole number from 0 to 8"))? as u8;
        any = true;
    }
    Ok(any)
}

fn settings_json(rec: &ObjectsOnPath) -> Value {
    json!({
        "spacing": rec.spacing.map_or(json!("auto"), |g| json!(g)),
        "start": rec.start,
        "offset": rec.offset,
        "align": rec.align,
        "rotate": rec.rotate,
        "pivot": rec.pivot,
    })
}

/// `ids` in their order along the path: left to right by the centre of their bounds, top to
/// bottom where they line up.
fn path_order(d: &Document, ids: &[NodeId]) -> Vec<NodeId> {
    let mut keyed: Vec<(NodeId, (f64, f64))> = ids
        .iter()
        .map(|id| (*id, d.node(*id).and_then(|n| n.geometric_bounds()).map_or((f64::MAX, f64::MAX), |b| (b.center().x, b.center().y))))
        .collect();
    keyed.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
    keyed.into_iter().map(|(id, _)| id).collect()
}

fn positions_param(p: &Value, c: &str) -> Result<Option<Vec<Option<f64>>>> {
    let Some(v) = p.get("positions").filter(|v| !v.is_null()) else { return Ok(None) };
    let a = v.as_array().ok_or_else(|| bad(c, "`positions` must be a list of numbers"))?;
    a.iter()
        .map(|x| match x {
            Value::Null => Ok(None),
            x => x.as_f64().filter(|f| f.is_finite()).map(Some).ok_or_else(|| bad(c, "`positions` must be numbers or null")),
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

fn attach(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.attach";
    let st = s.doc()?;
    let d = &st.doc;
    let selected = super::edit::roots_of(d, st.selection.in_paint_order(d));
    let path = match id_param(p, "path") {
        Some(id) => id,
        None => selected
            .iter()
            .copied()
            .find(|id| d.node(*id).is_some_and(|n| attachable(n).is_some()))
            .ok_or_else(|| bad(C, "select a path with length to attach to (or pass `path`)"))?,
    };
    let path_node = d.node(path).ok_or(EngineError::NoNode(path))?;
    if attachable(path_node).is_none() {
        return Err(bad(C, format!("object {} is not a path with length", path.0)));
    }
    let ids: Vec<NodeId> = match ids_param(p, "ids") {
        Some(ids) => super::edit::roots_of(d, ids).into_iter().filter(|id| *id != path).collect(),
        None => selected.iter().copied().filter(|id| *id != path).collect(),
    };
    if ids.is_empty() {
        return Err(bad(C, "nothing to attach: select objects besides the path"));
    }
    for id in &ids {
        let n = d.node(*id).ok_or(EngineError::NoNode(*id))?;
        if n.geometric_bounds().is_none() {
            return Err(bad(C, format!("object {} has no bounds to attach", id.0)));
        }
        if d.ancestry(path).unwrap_or_default().contains(id) {
            return Err(bad(C, "the path is inside one of the objects"));
        }
    }
    let ordered = path_order(d, &ids);
    let mut rec = ObjectsOnPath::new(path, &ordered);
    apply_settings(&mut rec, p, C)?;
    if let Some(pos) = positions_param(p, C)? {
        for (m, a) in rec.members.iter_mut().zip(pos) {
            m.at = a;
        }
    }
    let (_, m) = attachable(path_node).ok_or_else(|| bad(C, "the path has no length"))?;
    let (length, closed) = (m.length(), m.closed());
    // The path goes at the bottom of the group, the objects above it in their paint order.
    let mut members_paint: Vec<NodeId> = selected.iter().copied().filter(|id| ids.contains(id)).collect();
    let rest: Vec<NodeId> = ids.iter().copied().filter(|id| !members_paint.contains(id)).collect();
    members_paint.extend(rest);
    let gid = s.edit("Attach to Path", |d, sel| {
        let mut all = vec![path];
        all.extend(members_paint.iter().copied());
        let gid = super::object::group_nodes(d, &all)?;
        if let Some(g) = d.node_mut(gid) {
            g.name = Some("Objects on Path".into());
            g.on_path = Some(Box::new(rec));
            splinx_doc::onpath::place(g);
        }
        sel.set([gid]);
        Ok(gid)
    })?;
    Ok(json!({ "id": gid.0, "length": length, "closed": closed }))
}

fn options(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.options";
    let groups = target_groups(s, p, C)?;
    let d = &s.doc()?.doc;
    let mut recs = vec![];
    let mut any = false;
    for g in &groups {
        let mut rec = d.node(*g).and_then(|n| n.on_path.as_deref().cloned()).ok_or(EngineError::NoNode(*g))?;
        any |= apply_settings(&mut rec, p, C)?;
        recs.push((*g, rec));
    }
    let report = recs.first().map(|(_, r)| settings_json(r)).unwrap_or(json!({}));
    if any {
        s.edit("Objects on Path Options", |d, _| {
            for (g, rec) in recs {
                if let Some(n) = d.node_mut(g) {
                    n.on_path = Some(Box::new(rec));
                }
            }
            Ok(())
        })?;
    }
    let mut out = report;
    out["ids"] = json!(groups.iter().map(|g| g.0).collect::<Vec<_>>());
    Ok(out)
}

fn one_group(s: &Session, p: &Value, key: &str, c: &str) -> Result<NodeId> {
    let d = &s.doc()?.doc;
    match id_param(p, key) {
        Some(id) => group_of(d, id).ok_or_else(|| bad(c, format!("object {} is not in an Objects on Path group", id.0))),
        None => match selected_groups(s)[..] {
            [g] => Ok(g),
            [] => Err(bad(c, "select an Objects on Path group")),
            _ => Err(bad(c, "select one Objects on Path group")),
        },
    }
}

fn place(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.place";
    let g = one_group(s, p, "id", C)?;
    let pos = positions_param(p, C)?.ok_or_else(|| bad(C, "missing `positions`"))?;
    let (mut rec, len, closed) = measured(&s.doc()?.doc, g).ok_or_else(|| bad(C, "the group's path has no length"))?;
    let k = if bool_or(p, "fractions", false) { len } else { 1.0 };
    for (m, a) in rec.members.iter_mut().zip(pos) {
        m.at = a.map(|a| a * k);
    }
    let lengths = rec.lengths(len, closed);
    s.edit("Place Objects on Path", |d, _| {
        if let Some(n) = d.node_mut(g) {
            n.on_path = Some(Box::new(rec));
        }
        Ok(())
    })?;
    Ok(json!({ "id": g.0, "positions": lengths }))
}

fn move_member(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.moveMember";
    let member = id_param(p, "member").ok_or_else(|| bad(C, "missing `member`"))?;
    let d = &s.doc()?.doc;
    let g = group_of(d, member).ok_or_else(|| bad(C, format!("object {} is not in an Objects on Path group", member.0)))?;
    let (mut rec, len, closed) = measured(d, g).ok_or_else(|| bad(C, "the group's path has no length"))?;
    let i = rec.members.iter().position(|m| m.id == member).ok_or_else(|| bad(C, format!("object {} is not attached to the path", member.0)))?;
    let now = rec.lengths(len, closed)[i];
    let to = if bool_or(p, "auto", false) {
        None
    } else if let Some(a) = p.get("at").and_then(Value::as_f64) {
        Some(a)
    } else if let Some(b) = p.get("by").and_then(Value::as_f64) {
        Some(now + b)
    } else {
        return Err(bad(C, "pass `at`, `by` or `auto`"));
    };
    if to.is_some_and(|t| !t.is_finite()) {
        return Err(bad(C, "the position must be finite"));
    }
    rec.members[i].at = to.map(|t| if closed { splinx_doc::onpath::wrap(t, len) } else { t.clamp(0.0, len) });
    let at = rec.lengths(len, closed)[i];
    s.edit("Move Object on Path", |d, _| {
        if let Some(n) = d.node_mut(g) {
            n.on_path = Some(Box::new(rec));
        }
        Ok(())
    })?;
    Ok(json!({ "group": g.0, "member": member.0, "at": at }))
}

fn slide(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.slide";
    let by = f64_req(p, "by", C)?;
    let groups = target_groups(s, p, C)?;
    let d = &s.doc()?.doc;
    let mut recs = vec![];
    for g in &groups {
        let (mut rec, len, closed) = measured(d, *g).ok_or_else(|| bad(C, "the group's path has no length"))?;
        rec.slide(by, len, closed);
        recs.push((*g, rec));
    }
    let start = recs.first().map_or(0.0, |(_, r)| r.start);
    s.edit("Move All on Path", |d, _| {
        for (g, rec) in recs {
            if let Some(n) = d.node_mut(g) {
                n.on_path = Some(Box::new(rec));
            }
        }
        Ok(())
    })?;
    Ok(json!({ "ids": groups.iter().map(|g| g.0).collect::<Vec<_>>(), "start": start }))
}

fn detach(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.detach";
    let st = s.doc()?;
    let d = &st.doc;
    let member = match id_param(p, "member") {
        Some(m) => m,
        None => st
            .selection
            .objects
            .iter()
            .copied()
            .find(|id| group_of(d, *id).is_some_and(|g| g != *id && d.parent_of(*id) == Some(g)))
            .ok_or_else(|| bad(C, "select an object inside an Objects on Path group (or pass `member`)"))?,
    };
    let g = group_of(d, member).filter(|g| *g != member).ok_or_else(|| bad(C, format!("object {} is not in an Objects on Path group", member.0)))?;
    let rec = d.node(g).and_then(|n| n.on_path.as_deref()).ok_or(EngineError::NoNode(g))?;
    if rec.path == member {
        return Err(bad(C, "the path stays: release the group instead"));
    }
    if d.parent_of(member) != Some(g) || !rec.members.iter().any(|m| m.id == member) {
        return Err(bad(C, format!("object {} is not attached to the path", member.0)));
    }
    s.edit("Detach from Path", |d, sel| {
        if let Some(n) = d.node_mut(g)
            && let Some(r) = n.on_path.as_mut()
        {
            r.members.retain(|m| m.id != member);
        }
        let (par, idx, _) = d.position(g).ok_or(EngineError::NoNode(g))?;
        d.move_node(member, par, idx + 1)?;
        sel.set([member]);
        Ok(())
    })?;
    Ok(json!({ "group": g.0, "member": member.0 }))
}

fn release(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.release";
    let groups = target_groups(s, p, C)?;
    s.edit("Release Objects on Path", |d, sel| {
        for g in &groups {
            if let Some(n) = d.node_mut(*g) {
                n.on_path = None;
                if n.name.as_deref() == Some("Objects on Path") {
                    n.name = None;
                }
            }
        }
        sel.set(groups.iter().copied());
        Ok(())
    })?;
    Ok(json!({ "ids": groups.iter().map(|g| g.0).collect::<Vec<_>>() }))
}

fn info(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.onPath.info";
    let g = one_group(s, p, "id", C)?;
    let d = &s.doc()?.doc;
    let (rec, len, closed) = measured(d, g).ok_or_else(|| bad(C, "the group's path has no length"))?;
    let lengths = rec.lengths(len, closed);
    let members: Vec<Value> =
        rec.members.iter().zip(&lengths).map(|(m, a): (&Member, &f64)| json!({"id": m.id.0, "at": a, "own": m.at.is_some()})).collect();
    let mut out = settings_json(&rec);
    out["id"] = json!(g.0);
    out["path"] = json!(rec.path.0);
    out["length"] = json!(len);
    out["closed"] = json!(closed);
    out["members"] = json!(members);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    fn ids(v: &Value) -> NodeId {
        NodeId(v["id"].as_u64().unwrap())
    }

    /// A 300 pt line from (100, 200) to the right and three 10 × 10 squares above it.
    fn setup() -> (Session, NodeId, Vec<NodeId>) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 600, "height": 400})).unwrap();
        let line = ids(&s
            .execute(
                "path.create",
                &json!({"anchors": [{"x": 100, "y": 200}, {"x": 400, "y": 200}], "appearance": {"fill": null, "stroke": "#000000", "width": 1}}),
            )
            .unwrap());
        let mut sq = vec![];
        for x in [0.0, 30.0, 60.0] {
            sq.push(ids(&s.execute("shape.rectangle", &json!({"x": x, "y": 0, "width": 10, "height": 10})).unwrap()));
        }
        (s, line, sq)
    }

    fn centre(s: &Session, id: NodeId) -> (f64, f64) {
        let b = s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap();
        ((b.center().x * 1000.0).round() / 1000.0, (b.center().y * 1000.0).round() / 1000.0)
    }

    #[test]
    fn attach_spreads_the_objects_by_arc_length_and_the_path_carries_them() {
        let (mut s, line, sq) = setup();
        let mut all = vec![line.0];
        all.extend(sq.iter().map(|i| i.0));
        s.execute("select.set", &json!({"ids": all})).unwrap();
        let g = ids(&s.execute("object.onPath.attach", &json!({})).unwrap());
        assert_eq!(sq.iter().map(|i| centre(&s, *i)).collect::<Vec<_>>(), [(100.0, 200.0), (250.0, 200.0), (400.0, 200.0)]);
        // One undo step takes it all back.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(centre(&s, sq[0]), (5.0, 5.0));
        s.execute("edit.redo", &json!({})).unwrap();
        // Spacing, start and a normal offset.
        s.execute("object.onPath.options", &json!({"ids": [g.0], "spacing": 50, "start": 20, "offset": 10})).unwrap();
        assert_eq!(sq.iter().map(|i| centre(&s, *i)).collect::<Vec<_>>(), [(120.0, 190.0), (170.0, 190.0), (220.0, 190.0)]);
        // Moving the path's end point leaves the spacing; moving the whole group moves all.
        s.execute("object.transform", &json!({"ids": [g.0], "matrix": [1, 0, 0, 1, 0, 50]})).unwrap();
        assert_eq!(centre(&s, sq[1]), (170.0, 240.0));
        let info = s.execute("object.onPath.info", &json!({"id": g.0})).unwrap();
        assert_eq!(info["members"].as_array().unwrap().len(), 3);
        assert_eq!(info["length"], 300.0);
    }

    #[test]
    fn one_object_slides_on_its_own_and_move_all_keeps_the_distances() {
        let (mut s, line, sq) = setup();
        let g = ids(&s
            .execute("object.onPath.attach", &json!({"path": line.0, "ids": sq.iter().map(|i| i.0).collect::<Vec<_>>(), "spacing": 40}))
            .unwrap());
        let r = s.execute("object.onPath.moveMember", &json!({"member": sq[2].0, "at": 250})).unwrap();
        assert_eq!(r["at"], 250.0);
        assert_eq!(centre(&s, sq[2]), (350.0, 200.0));
        s.execute("object.onPath.slide", &json!({"ids": [g.0], "by": 100})).unwrap();
        assert_eq!(sq.iter().map(|i| centre(&s, *i)).collect::<Vec<_>>(), [(150.0, 200.0), (190.0, 200.0), (400.0, 200.0)], "stops at the end");
        s.execute("object.onPath.place", &json!({"id": g.0, "positions": [0, 0.5, 1], "fractions": true})).unwrap();
        assert_eq!(sq.iter().map(|i| centre(&s, *i)).collect::<Vec<_>>(), [(100.0, 200.0), (250.0, 200.0), (400.0, 200.0)]);
    }

    #[test]
    fn detach_takes_one_off_and_release_leaves_a_plain_group() {
        let (mut s, line, sq) = setup();
        let g = ids(&s.execute("object.onPath.attach", &json!({"path": line.0, "ids": sq.iter().map(|i| i.0).collect::<Vec<_>>()})).unwrap());
        s.execute("object.onPath.detach", &json!({"member": sq[1].0})).unwrap();
        let d = &s.doc().unwrap().doc;
        assert_ne!(d.parent_of(sq[1]), Some(g));
        assert_eq!(d.node(g).unwrap().on_path.as_ref().unwrap().members.len(), 2);
        // The rest spread again; the detached one stays where it was.
        assert_eq!(centre(&s, sq[2]), (400.0, 200.0));
        assert_eq!(centre(&s, sq[1]), (250.0, 200.0));
        assert!(s.execute("object.onPath.detach", &json!({"member": line.0})).is_err(), "the path stays");
        s.execute("object.onPath.release", &json!({"ids": [g.0]})).unwrap();
        assert!(s.doc().unwrap().doc.node(g).unwrap().on_path.is_none());
        // Without a path the command explains what it needs.
        s.execute("select.set", &json!({"ids": [sq[0].0]})).unwrap();
        assert!(s.execute("object.onPath.attach", &json!({})).is_err());
    }

    #[test]
    fn a_copy_keeps_its_own_objects_on_its_own_path() {
        let (mut s, line, sq) = setup();
        let g = ids(&s.execute("object.onPath.attach", &json!({"path": line.0, "ids": sq.iter().map(|i| i.0).collect::<Vec<_>>()})).unwrap());
        s.execute("select.set", &json!({"ids": [g.0]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        let pasted = s.execute("edit.paste", &json!({})).unwrap();
        let _ = pasted;
        let st = s.doc().unwrap();
        let copy = st.selection.objects[0];
        assert_ne!(copy, g);
        let n = st.doc.node(copy).unwrap();
        let rec = n.on_path.as_ref().expect("the copy is an Objects on Path group");
        let kids: Vec<NodeId> = n.children().unwrap().iter().map(|c| c.id).collect();
        assert!(kids.contains(&rec.path) && rec.members.iter().all(|m| kids.contains(&m.id)));
    }
}
