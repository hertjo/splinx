//! Constructions (`math.construction.*`): dynamic geometry figures. A construction is a DAG of named objects built
//! from free points ([`splinx_math::construct`]); `math.construction.eval` works one out without a document.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use splinx_doc::{Appearance, Effect, Node, NodeId, NodeKind};
use splinx_geom::{BezPath, PathData, Rect};
use splinx_math::construct::{Sort, Val};
use splinx_render::effects;

use super::linear::{Look, appearance};
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "math.construction.create",
            "Construction",
            [],
            None,
            "{x?, y?, width?: 480, height?: 300 (pt, centred on the first artboard), cx?, cy?, span?: 10 (the window: its centre and width in data units, y up), objects?: {name: {kind, of, …, style?}} (as math.construction.eval), theme?: dark|light, background?: true, labels?: true (point names and measure values), lineWidth?: pt (1.6), pointSize?: pt (3.5), labelSize?: pt (15), name?} a dynamic geometry figure: a clip group (the window) with a Construction effect, one member per object drawn from it each frame (points as dots, lines across the window, circles, arcs, polygons, angle marks with a filled wedge, loci, tick and parallel marks) and label members; moving a free point (math.construction.move, or dragging it on the canvas) moves everything built from it. style: {stroke, fill: #rrggbb, width: pt, opacity: 0–1, dash: bool, r: pt, label: bool or text ({name} a measure's value), show: bool}. Free numbers are keyable: effect:math.construction:/objects/A/x, /objects/P/t; reveal a member with effect:math.constructionPart:/draw; one undo step → {id, parts: {name: {shape?, label?, sector?: id}}}",
            has_doc,
            create
        ),
        cmd!(
            "math.construction.add",
            "Add to Construction",
            [],
            None,
            "{id: a construction (math.construction.create), objects: {name: {kind, of, …, style?}}} more objects, each with its members, checked with what is there (unknown names, wrong sorts and cycles are refused); one undo step → {id, parts}",
            has_doc,
            add
        ),
        cmd!(
            "math.construction.move",
            "Move Construction Point",
            [],
            None,
            "{id, name: a free point, a point on an object, a rotation or a translation, x?, y? (data units), t?, angle?, to?: [x, y] page pt (a free point goes there; a point on a circle, arc or line goes to the nearest place on it), at?: s (key the numbers there instead of setting them; the Timeline plays the move), ease?} move a free number of the construction; everything built from it follows; one undo step → {id, name, numbers: {x, y, t, angle (those it has)}, values: {name: value} (every object now)}",
            has_doc,
            move_point
        ),
        cmd!(
            "math.construction.remove",
            "Remove from Construction",
            [],
            None,
            "{id, names: [name]} remove objects, everything built from them, and their members; one undo step → {id, removed: [names]}",
            has_doc,
            remove
        ),
        cmd!(
            query "math.construction.list",
            "List Construction",
            [],
            None,
            "{id?: a construction (the selected one)} its objects → {id, objects: {name: definition}, values: {name: value (as math.construction.eval)}, order, parts: {name: {shape?, label?, sector?: id}}, free: {name: [numbers it has: x, y, t, angle]}, window: {cx, cy, span}}",
            has_doc,
            list
        ),
        cmd!(
            "math.construction.expand",
            "Expand Construction",
            [],
            None,
            "{id?: a construction (the selected one)} the figure as it is drawn now, as plain paths in a group (no longer live); one undo step → {id}",
            has_doc,
            expand
        ),
        cmd!(
            query "math.construction.eval",
            "Evaluate Construction",
            [],
            None,
            "{objects: {name: {kind, of: [names], …}} (kinds: point {x, y}, on {of: [circle|arc|line], t}, midpoint, foot {of: [P, line]}, intersect {of: [a, b], which: 0|1}, centroid, circumcenter, orthocenter, incenter, line, segment, ray, perpendicular|parallel {of: [line, P]}, bisector, angleBisector {of: [A, V, B]}, tangent {of: [circle, P], which}, circle {of: [O, A]} or {of: [O], r}, circumcircle, incircle, arc {of: [O, A, B]}, polygon, reflect {of: [obj, line|point]}, rotate {of: [obj, O], angle}, translate {of: [obj, A, B], t}, angle {of: [A, V, B]}, length, area, calc {expr}, locus {of: [point, driver], param, from, to, n?, trace?}, ticks|parallelMarks {of, n}; at most 4096), set?: {name: {x?, y?, t?, angle?}} (free numbers changed first)} every object worked out, in an order where each comes after its inputs. Two circles meet first left of the line from the first centre to the second, a line and a circle first in the line's direction, so a chosen intersection keeps its branch while points move; parallel lines and circles apart give null → {values: {name: [x, y] (point) | {p, q, extent} (line) | {center, r} (circle) | {center, r, from, to} (arc, degrees) | [[x, y], …] (polygon) | {degrees, a, v, b} (angle) | number (measure) | [[[x, y], …], …] (locus runs) | {p, q, n, parallel} (marks) | null (undefined)}, order: [names]}",
            always,
            eval
        ),
    ]
}

fn eval(_: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.eval";
    let mut obj = p.get("objects").cloned().ok_or_else(|| bad(C, "objects: {name: {kind, of, …}}"))?;
    if let Some(set) = p.get("set") {
        let set = set.as_object().ok_or_else(|| bad(C, "set: {name: {x?, y?, t?, angle?}}"))?;
        for (name, v) in set {
            let target = obj.get_mut(name).and_then(Value::as_object_mut).ok_or_else(|| bad(C, format!("set: no object {name:?}")))?;
            for (k, x) in v.as_object().ok_or_else(|| bad(C, format!("set.{name}: {{x?, y?, t?, angle?}}")))? {
                if !matches!(k.as_str(), "x" | "y" | "t" | "angle") || !x.as_f64().is_some_and(f64::is_finite) {
                    return Err(bad(C, format!("set.{name}.{k}: x, y, t or angle, a number")));
                }
                target.insert(k.clone(), x.clone());
            }
        }
    }
    let c = effects::construction_of(&json!({"objects": obj})).map_err(|e| bad(C, e))?;
    let vals = c.eval();
    Ok(json!({"values": effects::values_json(&c, &vals), "order": c.ids()}))
}

/// Colours of a figure (as `splinx.math.math_theme`).
struct Palette {
    bg: &'static str,
    ink: &'static str,
    soft: &'static str,
    sky: &'static str,
    violet: &'static str,
    lilac: &'static str,
}

const DARK: Palette = Palette { bg: "#08072A", ink: "#ECE9FF", soft: "#9C9AE8", sky: "#1EAAF3", violet: "#6B67EE", lilac: "#C9C6FF" };
const LIGHT: Palette = Palette { bg: "#FFFFFF", ink: "#1F1E3A", soft: "#8C88F0", sky: "#1EAAF3", violet: "#6B67EE", lilac: "#8C88F0" };

/// The settings a figure's members are made with.
struct Make {
    pal: &'static Palette,
    lw: f64,
    pr: f64,
    ls: f64,
    labels: bool,
}

/// A valid object name: letters, digits, `_` and primes (no `/`, `~`, braces or spaces, so it is a JSON pointer
/// step and a label placeholder as it is).
fn good_name(n: &str) -> bool {
    !n.is_empty() && n.chars().count() <= 64 && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '\'' || c == '′')
}

/// One member: (name, appearance, part params).
type Member = (String, Appearance, Value);

fn hex_of<'a>(st: &'a Value, k: &str) -> Option<&'a str> {
    let h = st.get(k)?.as_str()?;
    splinx_color::Color::from_hex(h)?;
    Some(h)
}

/// The members an object gets, by its sort and style.
fn members_of(name: &str, sort: Sort, val: &Val, style: &Value, m: &Make, row: &mut usize) -> Vec<Member> {
    let mut looks: Vec<(String, Look, Value)> = vec![];
    members_into(name, sort, val, style, m, row, &mut looks);
    looks.into_iter().map(|(n, l, q)| (n, appearance(l), q)).collect()
}

#[allow(clippy::too_many_arguments)]
fn members_into<'a>(name: &str, sort: Sort, val: &Val, style: &'a Value, m: &Make, row: &mut usize, out: &mut Vec<(String, Look<'a>, Value)>) {
    let t = m.pal;
    if style.get("show").and_then(Value::as_bool) == Some(false) {
        return;
    }
    let stroke = hex_of(style, "stroke");
    let fill = hex_of(style, "fill");
    let w = style.get("width").and_then(Value::as_f64).filter(|w| *w > 0.0 && *w < 100.0).unwrap_or(m.lw);
    let op = style.get("opacity").and_then(Value::as_f64).map_or(1.0, |o| o.clamp(0.0, 1.0) as f32);
    let dash = style.get("dash").and_then(Value::as_bool).unwrap_or(false);
    let line = |c: &'a str, w: f64| Look { stroke: Some((stroke.unwrap_or(c), w, op)), dash, ..Default::default() };
    let label_given = style.get("label");
    let want_label = match label_given {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(_)) => true,
        _ => m.labels && matches!(sort, Sort::Point | Sort::Number),
    };
    match sort {
        Sort::Point => {
            let r = style.get("r").and_then(Value::as_f64).filter(|r| *r > 0.0 && *r < 100.0).unwrap_or(m.pr);
            out.push((name.into(), Look { fill: Some((fill.unwrap_or(t.ink), op)), ..Default::default() }, json!({"obj": name, "r": r})));
        }
        Sort::Line => {
            let soft = matches!(val, Val::Line { extent: splinx_math::construct::Extent::Line, .. });
            out.push((name.into(), line(if soft { t.soft } else { t.sky }, if soft { 0.8 * w } else { w }), json!({"obj": name})));
        }
        Sort::Circle | Sort::Arc => out.push((name.into(), line(t.violet, w), json!({"obj": name}))),
        Sort::Polygon => {
            let mut look = line(t.sky, w);
            if let Some(f) = fill {
                look.fill = Some((f, 0.35 * op));
            }
            out.push((name.into(), look, json!({"obj": name})));
        }
        Sort::Angle => {
            let c = stroke.unwrap_or(t.lilac);
            let mut q = json!({"obj": name});
            for k in ["radius", "arcs", "right"] {
                if let Some(v) = style.get(k) {
                    q[k] = v.clone();
                }
            }
            let mut sq = q.clone();
            sq["as"] = json!("sector");
            out.push((format!("{name} sector"), Look { fill: Some((fill.unwrap_or(c), 0.28 * op)), ..Default::default() }, sq));
            out.push((name.into(), Look { stroke: Some((c, 0.85 * w, op)), ..Default::default() }, q));
        }
        Sort::Curve => out.push((name.into(), line(t.lilac, w), json!({"obj": name}))),
        Sort::Mark => out.push((name.into(), line(t.ink, 0.85 * w), json!({"obj": name}))),
        Sort::Number => {}
    }
    if want_label {
        let mut q = json!({"obj": name, "as": "label", "size": m.ls});
        match label_given {
            Some(Value::String(s)) => q["text"] = json!(s),
            _ if sort == Sort::Number => q["text"] = json!(format!("{name} = {{{name}}}")),
            _ => {}
        }
        if sort == Sort::Number {
            q["row"] = json!(*row);
            *row += 1;
        }
        for k in ["offset", "at", "digits", "x", "y"] {
            if let Some(v) = style.get(k) {
                q[k] = v.clone();
            }
        }
        let c = fill.or(stroke).unwrap_or(t.ink);
        out.push((format!("{name} label"), Look { fill: Some((c, op)), ..Default::default() }, q));
    }
}

/// The definitions of `objects` without their styles (what the effect keeps), and the styles.
fn split_styles(c: &str, objects: &Value) -> Result<(Map<String, Value>, Map<String, Value>)> {
    let map = objects.as_object().ok_or_else(|| bad(c, "objects: {name: {kind, of, …}}"))?;
    let (mut defs, mut styles) = (Map::new(), Map::new());
    for (k, v) in map {
        if !good_name(k) {
            return Err(bad(c, format!("{k:?}: names are letters, digits, _ and primes")));
        }
        let mut d = v.as_object().cloned().ok_or_else(|| bad(c, format!("{k}: {{kind, of, …}}")))?;
        if let Some(st) = d.remove("style") {
            styles.insert(k.clone(), st);
        }
        defs.insert(k.clone(), Value::Object(d));
    }
    Ok((defs, styles))
}

/// The construction effect's parameters on `id`.
fn params_of(s: &Session, c: &str, id: NodeId) -> Result<Value> {
    let n = s.doc()?.doc.node(id).ok_or_else(|| bad(c, format!("no object {}", id.0)))?;
    let e = n
        .appearance
        .effects
        .iter()
        .rev()
        .find(|e| e.id == effects::CONSTRUCTION)
        .ok_or_else(|| bad(c, "not a construction (math.construction.create)"))?;
    Ok(effects::merged_params(&e.id, &e.params))
}

/// The construction named by `id`, or the selected one (or the one a selected member is in).
fn target(s: &Session, c: &str, p: &Value) -> Result<NodeId> {
    let st = s.doc()?;
    let has = |id: NodeId| st.doc.node(id).is_some_and(|n| n.appearance.effects.iter().any(|e| e.id == effects::CONSTRUCTION));
    if let Some(id) = id_param(p, "id") {
        return if has(id) { Ok(id) } else { Err(bad(c, format!("{} is not a construction", id.0))) };
    }
    for &id in &st.selection.objects {
        let mut at = Some(id);
        while let Some(i) = at {
            if has(i) {
                return Ok(i);
            }
            at = st.doc.parent_of(i);
        }
    }
    Err(bad(c, "id: a construction (or select one)"))
}

/// The box the effect draws in (the group's members as they rest).
fn bounds_of(s: &Session, id: NodeId) -> Result<Rect> {
    Ok(s.doc()?.doc.node(id).and_then(|n| n.geometric_bounds()).unwrap_or_default())
}

/// A stub path for a new member: a hair at the window's centre (inside the window, so the box stays the window's).
fn stub(r: Rect) -> PathData {
    let mut b = BezPath::new();
    let c = r.center();
    b.move_to(c);
    b.line_to((c.x + 0.01, c.y));
    PathData::from_bezpath(&b)
}

fn part_node(d: &mut splinx_doc::Document, r: Rect, (name, look, part): &Member) -> Node {
    let mut n = Node::path(d.alloc_id(), stub(r), look.clone());
    n.name = Some(name.clone());
    n.appearance.effects.push(Effect { id: effects::CONSTRUCTION_PART.into(), params: part.clone(), visible: true });
    n
}

/// Members by object: {name: {shape, label, sector}}.
pub(crate) fn parts_of(doc: &splinx_doc::Document, id: NodeId) -> Map<String, Value> {
    parts(doc, id)
}

/// Members by object: {name: {shape, label, sector}}.
fn parts(doc: &splinx_doc::Document, id: NodeId) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(n) = doc.node(id) else { return out };
    for ch in n.children().map(|c| c.as_slice()).unwrap_or(&[]) {
        let Some(q) = effects::part_of(ch) else { continue };
        let Some(obj) = q.get("obj").and_then(Value::as_str).filter(|o| !o.is_empty()) else { continue };
        let role = match q.get("as").and_then(Value::as_str) {
            Some("label") => "label",
            Some("sector") => "sector",
            _ => "shape",
        };
        let e = out.entry(obj.to_string()).or_insert_with(|| json!({}));
        e[role] = json!(ch.id.0);
    }
    out
}

fn make_of(p: &Value, c: &str) -> Result<Make> {
    let pal = match p.get("theme").map(|v| v.as_str()) {
        None | Some(Some("dark")) => &DARK,
        Some(Some("light")) => &LIGHT,
        _ => return Err(bad(c, "theme: dark or light")),
    };
    let (lw, pr, ls) = (f64_or(p, "lineWidth", 1.6), f64_or(p, "pointSize", 3.5), f64_or(p, "labelSize", 15.0));
    if !(lw > 0.0 && lw <= 50.0 && pr > 0.0 && pr <= 50.0 && (1.0..=300.0).contains(&ls)) {
        return Err(bad(c, "lineWidth, pointSize: pt above 0 (at most 50); labelSize: 1–300 pt"));
    }
    Ok(Make { pal, lw, pr, ls, labels: bool_or(p, "labels", true) })
}

/// The members of the objects in `defs` (in evaluation order), checked against the whole construction `all`.
fn new_members(
    c: &str,
    all: &Map<String, Value>,
    defs: &Map<String, Value>,
    styles: &Map<String, Value>,
    m: &Make,
    row0: usize,
) -> Result<Vec<Member>> {
    let cons = effects::construction_of(&json!({"objects": all})).map_err(|e| bad(c, e))?;
    let vals = cons.eval();
    let mut row = row0;
    let mut out = vec![];
    for (i, name) in cons.ids().iter().enumerate() {
        if !defs.contains_key(name) {
            continue;
        }
        let sort = cons.sort(i).unwrap_or(Sort::Point);
        out.extend(members_of(name, sort, &vals[i], styles.get(name).unwrap_or(&Value::Null), m, &mut row));
    }
    // points on top: lines and circles first, then marks, then points, then labels
    let rank = |(n, _, q): &Member| -> u8 {
        if q.get("as").and_then(Value::as_str) == Some("label") {
            3
        } else if n.ends_with(" sector") {
            0
        } else if cons.index(q["obj"].as_str().unwrap_or("")).and_then(|i| cons.sort(i)) == Some(Sort::Point) {
            2
        } else {
            1
        }
    };
    out.sort_by_key(rank);
    Ok(out)
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.create";
    let m = make_of(p, C)?;
    let (defs, styles) = split_styles(C, p.get("objects").unwrap_or(&json!({})))?;
    let members = new_members(C, &defs, &defs, &styles, &m, 0)?;
    let centre = s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
    let (w, h) = (f64_or(p, "width", 480.0), f64_or(p, "height", 300.0));
    if !(w >= 1.0 && h >= 1.0 && w < 1e6 && h < 1e6 && w / h <= 1e3 && h / w <= 1e3) {
        return Err(bad(C, "width, height: sizes in pt, 1–1000000, neither more than 1000 times the other"));
    }
    let (x, y) = (f64_or(p, "x", centre.x - w / 2.0), f64_or(p, "y", centre.y - h / 2.0));
    if !(x.is_finite() && y.is_finite() && x.abs() < 1e7 && y.abs() < 1e7) {
        return Err(bad(C, "x, y: finite positions in pt"));
    }
    let mut given = Map::new();
    for (k, d) in [("cx", 0.0), ("cy", 0.0), ("span", 10.0)] {
        let v = f64_or(p, k, d);
        if !v.is_finite() || (k == "span" && !(v > 0.0 && v < 1e9)) {
            return Err(bad(C, "cx, cy: numbers; span: above 0"));
        }
        given.insert(k.into(), json!(v));
    }
    given.insert("objects".into(), Value::Object(defs));
    let fx = effects::new_effect(effects::CONSTRUCTION, &Value::Object(given)).ok_or_else(|| bad(C, "no Construction effect"))?;
    let rect = Rect::new(x, y, x + w, y + h);
    let background = bool_or(p, "background", true);
    let name = p.get("name").and_then(Value::as_str).unwrap_or("Construction").to_string();
    let parent = s.doc()?.insertion_parent();
    let gid = s.edit("Construction", |d, sel| {
        let mut children: Vec<Arc<Node>> = vec![];
        let mut frame = Node::path(d.alloc_id(), PathData::from_bezpath(&splinx_geom::Shape::to_path(&rect, 0.1)), Appearance::default());
        if let NodeKind::Path { clipping, .. } = &mut frame.kind {
            *clipping = true;
        }
        frame.name = Some("Window".into());
        children.push(Arc::new(frame));
        if background {
            let mut bg = Node::path(
                d.alloc_id(),
                PathData::from_bezpath(&splinx_geom::Shape::to_path(&rect, 0.1)),
                appearance(Look { fill: Some((m.pal.bg, 1.0)), ..Default::default() }),
            );
            bg.name = Some("Background".into());
            children.push(Arc::new(bg));
        }
        for mem in &members {
            children.push(Arc::new(part_node(d, rect, mem)));
        }
        let gid = d.alloc_id();
        let mut g = Node::new(gid, NodeKind::Group { children, clip: true });
        g.name = Some(name.clone());
        g.appearance.effects.push(fx.clone());
        d.insert(parent, usize::MAX, g)?;
        sel.set([gid]);
        Ok(gid)
    })?;
    Ok(json!({"id": gid.0, "parts": parts(&s.doc()?.doc, gid)}))
}

fn objects_of(params: &Value) -> Map<String, Value> {
    params.get("objects").and_then(Value::as_object).cloned().unwrap_or_default()
}

/// Replace the effect's objects on `id` (inside an edit).
fn set_objects(d: &mut splinx_doc::Document, id: NodeId, objects: Map<String, Value>) {
    if let Some(n) = d.node_mut(id)
        && let Some(e) = n.appearance.effects.iter_mut().rev().find(|e| e.id == effects::CONSTRUCTION)
    {
        if !e.params.is_object() {
            e.params = json!({});
        }
        e.params["objects"] = Value::Object(objects);
    }
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.add";
    let id = target(s, C, p)?;
    let params = params_of(s, C, id)?;
    let (defs, styles) = split_styles(C, p.get("objects").ok_or_else(|| bad(C, "objects: {name: {kind, of, …}}"))?)?;
    let mut all = objects_of(&params);
    for k in defs.keys() {
        if all.contains_key(k) {
            return Err(bad(C, format!("{k}: the construction already has an object of this name")));
        }
    }
    all.extend(defs.clone());
    let m = make_of(p, C)?;
    let rows = parts(&s.doc()?.doc, id).len();
    let members = new_members(C, &all, &defs, &styles, &m, rows)?;
    let r = bounds_of(s, id)?;
    s.edit("Add to Construction", |d, _| {
        set_objects(d, id, all.clone());
        let nodes: Vec<Arc<Node>> = members.iter().map(|mem| Arc::new(part_node(d, r, mem))).collect();
        let g = d.node_mut(id).ok_or(EngineError::NoNode(id))?;
        if let Some(ch) = g.children_mut() {
            // labels go on top; shapes go below the first label member
            let first_label = ch.iter().position(|c| effects::part_of(c).and_then(|q| q.get("as")).and_then(Value::as_str) == Some("label"));
            let (labels, shapes): (Vec<_>, Vec<_>) =
                nodes.into_iter().partition(|n| effects::part_of(n).and_then(|q| q.get("as")).and_then(Value::as_str) == Some("label"));
            let at = first_label.unwrap_or(ch.len());
            for (k, n) in shapes.into_iter().enumerate() {
                ch.insert(at + k, n);
            }
            ch.extend(labels);
        }
        Ok(())
    })?;
    Ok(json!({"id": id.0, "parts": parts(&s.doc()?.doc, id)}))
}

/// The numbers a free object has.
fn free_numbers(def: &Value) -> &'static [&'static str] {
    match def.get("kind").and_then(Value::as_str) {
        Some("point") => &["x", "y"],
        Some("on") | Some("translate") => &["t"],
        Some("rotate") => &["angle"],
        _ => &[],
    }
}

fn move_point(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.move";
    let id = target(s, C, p)?;
    let params = params_of(s, C, id)?;
    let name = p.get("name").and_then(Value::as_str).ok_or_else(|| bad(C, "name: the object to move"))?.to_string();
    let objects = objects_of(&params);
    let def = objects.get(&name).ok_or_else(|| bad(C, format!("no object {name:?}")))?;
    let keys = free_numbers(def);
    if keys.is_empty() {
        return Err(bad(
            C,
            format!("{name} is built from other objects: move what it is built from (free points, points on objects, rotations, translations)"),
        ));
    }
    let mut set: Vec<(&str, f64)> = vec![];
    if let Some(to) = p.get("to") {
        let a = to.as_array().filter(|a| a.len() == 2).ok_or_else(|| bad(C, "to: [x, y] on the page"))?;
        let (px, py) = (a[0].as_f64().unwrap_or(f64::NAN), a[1].as_f64().unwrap_or(f64::NAN));
        if !(px.is_finite() && py.is_finite()) {
            return Err(bad(C, "to: [x, y] on the page"));
        }
        let fig = effects::Figure::new(&params, bounds_of(s, id)?).ok_or_else(|| bad(C, "the construction can't be worked out"))?;
        let q = fig.data(splinx_geom::Point::new(px, py));
        match def.get("kind").and_then(Value::as_str) {
            Some("point") => set.extend([("x", q[0]), ("y", q[1])]),
            Some("on") => {
                let on = def.get("of").and_then(|o| o.as_array().and_then(|a| a.first()).or(Some(o))).and_then(Value::as_str).unwrap_or("");
                let t = match fig.value(on) {
                    Some(Val::Circle { c, .. }) => (q[1] - c[1]).atan2(q[0] - c[0]),
                    Some(Val::Arc { c, a0, a1, .. }) => {
                        let a = (q[1] - c[1]).atan2(q[0] - c[0]);
                        let span = (a1 - a0).max(1e-12);
                        let u = (a - a0).rem_euclid(std::f64::consts::TAU);
                        // past the end: the nearer end
                        if u <= span {
                            u / span
                        } else if u - span < std::f64::consts::TAU - u {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    Some(Val::Line { p: a, q: b, extent }) => {
                        let d = [b[0] - a[0], b[1] - a[1]];
                        let t = ((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-300);
                        match extent {
                            splinx_math::construct::Extent::Segment => t.clamp(0.0, 1.0),
                            splinx_math::construct::Extent::Ray => t.max(0.0),
                            splinx_math::construct::Extent::Line => t,
                        }
                    }
                    _ => return Err(bad(C, format!("{name}: what it lies on is undefined now"))),
                };
                set.push(("t", t));
            }
            _ => return Err(bad(C, format!("{name}: to moves points; give {}", keys.join(", ")))),
        }
    }
    for k in keys {
        if let Some(v) = p.get(*k) {
            let v = v.as_f64().filter(|v| v.is_finite() && v.abs() < 1e12).ok_or_else(|| bad(C, format!("{k}: a number")))?;
            set.retain(|(kk, _)| kk != k);
            set.push((k, v));
        }
    }
    if set.is_empty() {
        return Err(bad(C, format!("give {} or to", keys.join(", "))));
    }
    match p.get("at") {
        Some(t) => {
            let t = t.as_f64().filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(C, "at: a time in seconds"))?;
            super::math::one_step(s, "Move Construction Point", |s| {
                for (k, v) in &set {
                    let mut q = json!({"ids": [id.0], "prop": format!("effect:{}:/objects/{name}/{k}", effects::CONSTRUCTION), "t": t, "value": v});
                    if let Some(e) = p.get("ease") {
                        q["ease"] = e.clone();
                    }
                    s.execute("anim.setKey", &q)?;
                }
                Ok(())
            })?;
        }
        None => {
            let mut objects = objects.clone();
            if let Some(o) = objects.get_mut(&name).and_then(Value::as_object_mut) {
                for (k, v) in &set {
                    o.insert((*k).to_string(), json!(v));
                }
            }
            s.edit("Move Construction Point", |d, _| {
                set_objects(d, id, objects.clone());
                Ok(())
            })?;
        }
    }
    let params = params_of(s, C, id)?;
    let c = effects::construction_of(&params).map_err(|e| bad(C, e))?;
    let numbers: Map<String, Value> = set.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect();
    Ok(json!({"id": id.0, "name": name, "numbers": numbers, "values": effects::values_json(&c, &c.eval())}))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.remove";
    let id = target(s, C, p)?;
    let params = params_of(s, C, id)?;
    let names: Vec<String> = p
        .get("names")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(C, "names: [object names]"))?
        .iter()
        .map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(C, "names: [object names]")))
        .collect::<Result<_>>()?;
    let mut objects = objects_of(&params);
    for n in &names {
        if !objects.contains_key(n) {
            return Err(bad(C, format!("no object {n:?}")));
        }
    }
    // everything built from them, transitively
    let mut gone: std::collections::BTreeSet<String> = names.into_iter().collect();
    loop {
        let more: Vec<String> = objects
            .iter()
            .filter(|(k, v)| !gone.contains(*k) && effects::def_of(k, v).is_ok_and(|d| d.kind.inputs().iter().any(|i| gone.contains(i))))
            .map(|(k, _)| k.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }
    objects.retain(|k, _| !gone.contains(k));
    s.edit("Remove from Construction", |d, _| {
        set_objects(d, id, objects.clone());
        if let Some(ch) = d.node_mut(id).and_then(|g| g.children_mut()) {
            ch.retain(|c| !effects::part_of(c).and_then(|q| q.get("obj")).and_then(Value::as_str).is_some_and(|o| gone.contains(o)));
        }
        Ok(())
    })?;
    Ok(json!({"id": id.0, "removed": gone.into_iter().collect::<Vec<_>>()}))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.list";
    let id = target(s, C, p)?;
    let params = params_of(s, C, id)?;
    let objects = objects_of(&params);
    let c = effects::construction_of(&params).map_err(|e| bad(C, e))?;
    let free: Map<String, Value> =
        objects.iter().filter(|(_, v)| !free_numbers(v).is_empty()).map(|(k, v)| (k.clone(), json!(free_numbers(v)))).collect();
    Ok(json!({
        "id": id.0,
        "objects": objects,
        "values": effects::values_json(&c, &c.eval()),
        "order": c.ids(),
        "parts": parts(&s.doc()?.doc, id),
        "free": free,
        "window": {"cx": params["cx"], "cy": params["cy"], "span": params["span"]},
    }))
}

fn expand(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.expand";
    let id = target(s, C, p)?;
    let n = s.doc()?.doc.node(id).cloned().ok_or_else(|| bad(C, "no construction"))?;
    let mut art = effects::evaluate_container(&n).ok_or_else(|| bad(C, "the construction can't be drawn"))?;
    fn strip(n: &mut Node) {
        n.appearance.effects.retain(|e| e.id != effects::CONSTRUCTION_PART);
        if let Some(ch) = n.children_mut() {
            for c in ch.iter_mut() {
                strip(Arc::make_mut(c));
            }
        }
    }
    strip(&mut art);
    art.id = id;
    s.edit("Expand Construction", |d, sel| {
        let slot = d.node_mut(id).ok_or(EngineError::NoNode(id))?;
        *slot = art.clone();
        sel.set([id]);
        Ok(())
    })?;
    Ok(json!({"id": id.0}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_doc::NodeId;

    #[test]
    fn eval_works_out_a_construction() {
        let mut s = Session::new();
        let objects = json!({
            "A": {"kind": "point", "x": -2, "y": 0},
            "B": {"kind": "point", "x": 2, "y": 0},
            "c1": {"kind": "circle", "of": ["A"], "r": 4},
            "c2": {"kind": "circle", "of": ["B"], "r": 4},
            "X": {"kind": "intersect", "of": ["c1", "c2"], "which": 0},
            "tri": {"kind": "polygon", "of": ["A", "B", "X"]},
            "ab": {"kind": "length", "of": ["A", "B"]},
            "ax": {"kind": "length", "of": ["A", "X"]},
        });
        let r = s.execute("math.construction.eval", &json!({"objects": objects})).unwrap();
        // Euclid I.1: the apex of the equilateral triangle on AB, above it
        let x = r["values"]["X"].as_array().unwrap();
        assert!(x[0].as_f64().unwrap().abs() < 1e-12 && (x[1].as_f64().unwrap() - 12f64.sqrt()).abs() < 1e-12);
        assert!((r["values"]["ax"].as_f64().unwrap() - 4.0).abs() < 1e-12);
        assert_eq!(r["order"].as_array().unwrap().len(), 8);
        // move B away: the circles part and X is undefined
        let r = s.execute("math.construction.eval", &json!({"objects": objects, "set": {"B": {"x": 30}}})).unwrap();
        assert!(r["values"]["X"].is_null());
        assert!(s.execute("math.construction.eval", &json!({"objects": objects, "set": {"Q": {"x": 1}}})).is_err());
        let e = s.execute("math.construction.eval", &json!({"objects": {"A": {"kind": "foot", "of": ["A", "A"]}}})).unwrap_err().to_string();
        assert!(e.contains("cycle"), "{e}");
    }

    fn thales() -> Value {
        json!({
            "O": {"kind": "point", "x": 0, "y": 0},
            "B": {"kind": "point", "x": 2, "y": 0},
            "c": {"kind": "circle", "of": ["O", "B"]},
            "A": {"kind": "reflect", "of": ["B", "O"]},
            "P": {"kind": "on", "of": ["c"], "t": 2.0},
            "ab": {"kind": "segment", "of": ["A", "B"]},
            "pa": {"kind": "segment", "of": ["P", "A"]},
            "pb": {"kind": "segment", "of": ["P", "B"], "style": {"stroke": "#FF0000"}},
            "right": {"kind": "angle", "of": ["A", "P", "B"]},
            "apb": {"kind": "calc", "expr": "right"},
        })
    }

    /// The frames of a 64 × 40 document as PPM bodies.
    fn frames(s: &mut Session, tag: &str) -> Vec<Vec<u8>> {
        let dir = std::env::temp_dir().join(format!("splinx-construction-{tag}-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1})).unwrap();
        let n = r["frames"].as_u64().or_else(|| r["count"].as_u64()).unwrap_or(0) as usize;
        let mut out = vec![];
        for k in 0..n.max(1) {
            let f = std::fs::read(dir.join(format!("f-{:05}.ppm", k + 1))).unwrap();
            out.push(f[f.len() - 64 * 40 * 3..].to_vec());
        }
        let _ = std::fs::remove_dir_all(&dir);
        out
    }

    #[test]
    fn a_construction_is_made_moved_and_keyed() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 40})).unwrap();
        let r = s.execute("math.construction.create", &json!({"x": 0, "y": 0, "width": 64, "height": 40, "span": 6.4, "objects": thales()})).unwrap();
        let g = r["id"].as_u64().unwrap();
        let parts = &r["parts"];
        assert!(parts["P"]["shape"].is_u64() && parts["P"]["label"].is_u64(), "{r}");
        assert!(parts["right"]["sector"].is_u64() && parts["apb"]["label"].is_u64() && parts["apb"].get("shape").is_none(), "{r}");
        // the style's colour reached the member
        let pb = NodeId(parts["pb"]["shape"].as_u64().unwrap());
        let n = s.doc().unwrap().doc.node(pb).cloned().unwrap();
        assert_eq!(n.appearance.stroke().unwrap().paint, splinx_color::Paint::solid(splinx_color::Color::from_hex("#FF0000").unwrap()));
        // the effect keeps the definitions without styles
        let l = s.execute("math.construction.list", &json!({"id": g})).unwrap();
        assert!(l["objects"]["pb"].get("style").is_none());
        assert_eq!(l["free"]["P"], json!(["t"]));
        assert_eq!(l["free"]["B"], json!(["x", "y"]));
        assert!((l["values"]["apb"].as_f64().unwrap() - 90.0).abs() < 1e-9);
        // drag P to a page point: it goes to the nearest place on the circle (the page's top middle: t = π/2)
        let r = s.execute("math.construction.move", &json!({"id": g, "name": "P", "to": [32, 0]})).unwrap();
        assert!((r["numbers"]["t"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{r}");
        assert!((r["values"]["apb"].as_f64().unwrap() - 90.0).abs() < 1e-9);
        // a free point goes where it is put; A (its reflection) follows
        let r = s.execute("math.construction.move", &json!({"id": g, "name": "B", "x": 1.5, "y": 0.5})).unwrap();
        assert_eq!(r["values"]["A"], json!([-1.5, -0.5]));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("math.construction.list", &json!({"id": g})).unwrap()["values"]["A"], json!([-2.0, -0.0]));
        assert!(s.execute("math.construction.move", &json!({"id": g, "name": "A", "x": 1})).unwrap_err().to_string().contains("built from"));
        // keyed: P runs round the circle; the frames differ
        s.execute("anim.settings", &json!({"duration": 1, "fps": 2, "loop": false})).unwrap();
        s.execute("math.construction.move", &json!({"id": g, "name": "P", "t": 0.6, "at": 0, "ease": "linear"})).unwrap();
        s.execute("math.construction.move", &json!({"id": g, "name": "P", "t": 2.6, "at": 1})).unwrap();
        let f = frames(&mut s, "keyed");
        assert!(f.len() >= 2);
        assert_ne!(f[0], *f.last().unwrap());
        // the dark background is there
        assert!(f[0].chunks(3).filter(|c| c == &[8, 7, 42]).count() > 200);
    }

    #[test]
    fn objects_are_added_and_removed_with_what_is_built_from_them() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        let g = s.execute("math.construction.create", &json!({"objects": thales(), "background": false})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("math.construction.add", &json!({"id": g, "objects": {"M": {"kind": "midpoint", "of": ["P", "B"]}, "L": {"kind": "locus", "of": ["M", "P"], "from": 0, "to": 6}}})).unwrap();
        assert!(r["parts"]["M"]["shape"].is_u64() && r["parts"]["L"]["shape"].is_u64());
        let e = s.execute("math.construction.add", &json!({"id": g, "objects": {"M": {"kind": "point"}}})).unwrap_err().to_string();
        assert!(e.contains("already"), "{e}");
        let e = s.execute("math.construction.add", &json!({"id": g, "objects": {"F": {"kind": "foot", "of": ["P", "c"]}}})).unwrap_err().to_string();
        assert!(e.contains("foot can't be built from a circle"), "{e}");
        assert!(s.execute("math.construction.add", &json!({"id": g, "objects": {"a/b": {"kind": "point"}}})).is_err());
        let r = s.execute("math.construction.remove", &json!({"id": g, "names": ["P"]})).unwrap();
        let gone: Vec<&str> = r["removed"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        for n in ["P", "pa", "pb", "right", "apb", "M", "L"] {
            assert!(gone.contains(&n), "{n} {gone:?}");
        }
        let l = s.execute("math.construction.list", &json!({"id": g})).unwrap();
        assert!(l["parts"].get("M").is_none() && l["objects"].get("L").is_none());
        // expand: plain paths, no longer live
        s.execute("math.construction.expand", &json!({"id": g})).unwrap();
        let n = s.doc().unwrap().doc.node(NodeId(g)).cloned().unwrap();
        assert!(n.appearance.effects.iter().all(|e| e.id != effects::CONSTRUCTION));
        assert!(s.execute("math.construction.list", &json!({"id": g})).is_err());
    }
}
