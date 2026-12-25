//! Connectors (`connector.*`): paths that join two objects and stay joined ([`splinx_doc::connector`]). Every edit
//! draws them again (`Session::edit`), so moving, resizing or nudging an object brings its connectors along.

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::appearance::Arrowhead;
use splinx_doc::connector::{Connector, Label, Route, Side};
use splinx_doc::{Appearance, Node, NodeId, NodeKind};
use splinx_geom::FillRule;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "connector.create",
            "Connect",
            [],
            None,
            "{from: id, to: id (or ids: [from, to], or the two selected objects), route?: \"straight\"|\"elbow\"|\"curved\" (straight), fromSide?/toSide?: \"auto\"|\"top\"|\"right\"|\"bottom\"|\"left\"|\"center\" (auto: the sides facing each other), arrow?: \"end\"|\"start\"|\"both\"|\"none\" (end), color?: #rrggbb (#3b3f4c), width?: pt (1.5), dash?: [on, off], gap?: pt (4: how far short of each object), label?: text (kept on the connector, the line broken round it), labelAt?: 0–1 along it (0.5), labelSize?: pt (12)} a connector from one object to the other: a path that follows them when they move, in an animation's frames too (an end in a 3D scene where its camera draws it then); elbows route round objects in the way → {id, label: text id|null}",
            has_doc,
            create
        ),
        cmd!(
            "connector.set",
            "Connector Options",
            [],
            None,
            "{ids?: [connector id] (the selected connectors), route?, fromSide?, toSide?, gap?, from?: id, to?: id (join another object), label?: text (\"\" removes it), labelAt?: 0–1} change connectors (one undo step) → {changed}",
            has_doc,
            set
        ),
        cmd!(
            "diagram.layout",
            "Auto Layout",
            [],
            None,
            "{ids?: [object id] (two or more selected objects, a selected connector standing for its ends; else every object a connector joins), kind?: \"layered\"|\"tree\"|\"force\" (layered: pipelines, flowcharts, dependency graphs; tree: each node over its children; force: networks), direction?: \"down\"|\"right\"|\"up\"|\"left\" (down), gap?: pt between neighbours (40), layerGap?: pt between layers (60)} lay out the objects by the connectors between them, keeping the top-left corner where it was; the connectors follow (one undo step) → {moved, width, height}",
            has_doc,
            layout
        ),
        cmd!(
            query "connector.list",
            "List Connectors",
            [],
            None,
            "{} → [{id, from, to, route, fromSide, toSide, label, labelAt}] every connector in the document",
            has_doc,
            list
        ),
    ]
}

fn side(c: &str, p: &Value, key: &str) -> Result<Option<Side>> {
    match p.get(key).and_then(Value::as_str) {
        None => Ok(None),
        Some(s) => Side::parse(s).map(Some).ok_or_else(|| bad(c, format!("{key} `{s}`: auto, top, right, bottom, left or center"))),
    }
}

fn route(c: &str, p: &Value) -> Result<Option<Route>> {
    match p.get("route").and_then(Value::as_str) {
        None => Ok(None),
        Some(s) => Route::parse(s).map(Some).ok_or_else(|| bad(c, format!("route `{s}`: straight, elbow or curved"))),
    }
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "connector.create";
    let id_of = |k: &str| p.get(k).and_then(Value::as_u64).map(NodeId);
    let (from, to) = match (id_of("from"), id_of("to")) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
                Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
                None => s.doc()?.selection.objects.to_vec(),
            };
            match ids.as_slice() {
                [a, b] => (*a, *b),
                _ => return Err(bad(C, "pass from and to (or select the two objects to join)")),
            }
        }
    };
    if from == to {
        return Err(bad(C, "a connector joins two different objects"));
    }
    let st = s.doc()?;
    for id in [from, to] {
        if st.doc.node(id).and_then(|n| n.geometric_bounds()).is_none() {
            return Err(bad(C, format!("no object {} with bounds to connect", id.0)));
        }
    }
    let mut c = Connector::new(from, to);
    c.route = route(C, p)?.unwrap_or_default();
    c.from.side = side(C, p, "fromSide")?.unwrap_or_default();
    c.to.side = side(C, p, "toSide")?.unwrap_or_default();
    if let Some(g) = p.get("gap").and_then(Value::as_f64) {
        c.gap = g.clamp(0.0, 200.0);
    }
    let path = c.path_drawn(&st.doc, Some(&drawn)).ok_or_else(|| bad(C, "the objects have no bounds"))?;
    let color = match p.get("color").and_then(Value::as_str) {
        Some(h) => Color::from_hex(h).ok_or_else(|| bad(C, format!("color `{h}`: #rrggbb")))?,
        None => Color::from_hex("#3b3f4c").unwrap_or(Color::rgb(0.2, 0.2, 0.25)),
    };
    let width = p.get("width").and_then(Value::as_f64).unwrap_or(1.5).clamp(0.1, 50.0);
    let mut look = Appearance::basic(Paint::None, Paint::solid(color), width);
    let (start, end) = match p.get("arrow").and_then(Value::as_str).unwrap_or("end") {
        "end" => (None, Some(Arrowhead::Triangle)),
        "start" => (Some(Arrowhead::Triangle), None),
        "both" => (Some(Arrowhead::Triangle), Some(Arrowhead::Triangle)),
        "none" => (None, None),
        a => return Err(bad(C, format!("arrow `{a}`: end, start, both or none"))),
    };
    if let Some(stroke) = look.stroke_mut() {
        stroke.start_arrow = start;
        stroke.end_arrow = end;
        stroke.cap = splinx_doc::appearance::LineCap::Round;
        stroke.join = splinx_doc::appearance::LineJoin::Round;
        if let Some(d) = p.get("dash").and_then(Value::as_array) {
            let pattern: Vec<f64> = d.iter().filter_map(Value::as_f64).collect();
            if !pattern.is_empty() {
                stroke.dash = Some(splinx_doc::appearance::Dash { pattern, offset: 0.0, ..Default::default() });
            }
        }
    }
    let parent = st.insertion_parent();
    let label = p.get("label").and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(|t| label_node(s, t, color, p));
    let at = label_at(C, p)?.unwrap_or(0.5);
    let (id, label_id) = s.edit("Connect", |d, sel| {
        let id = d.alloc_id();
        let mut n = Node::new(id, NodeKind::Path { path, rule: FillRule::NonZero, live: None, clipping: false, guide: false });
        n.appearance = look;
        n.name = Some("Connector".into());
        let mut c = c;
        let mut label_id = None;
        if let Some(mut t) = label {
            t.id = d.alloc_id();
            c.label = Some(Label { node: t.id, at });
            label_id = Some(t.id);
            d.insert(parent, usize::MAX, n)?;
            d.insert(parent, usize::MAX, t)?;
        } else {
            d.insert(parent, usize::MAX, n)?;
        }
        if let Some(n) = d.node_mut(id) {
            n.connector = Some(Box::new(c));
        }
        sel.set([id]);
        Ok((id, label_id))
    })?;
    Ok(json!({"id": id.0, "label": label_id.map(|l| l.0)}))
}

/// `labelAt`: where along the connector its label sits (0 to 1).
fn label_at(c: &str, p: &Value) -> Result<Option<f64>> {
    match p.get("labelAt") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().filter(|a| (0.0..=1.0).contains(a)).map(Some).ok_or_else(|| bad(c, "labelAt: a number from 0 (start) to 1 (end)")),
    }
}

/// A label's text object (its id set when inserted): `labelSize` (12) in the connector's colour, centred.
fn label_node(s: &Session, text: &str, color: Color, p: &Value) -> Node {
    let mut style = super::create::new_type_style(s, &json!({"size": p.get("labelSize").and_then(Value::as_f64).unwrap_or(12.0)}));
    style.fill = Paint::solid(color);
    let mut t = splinx_doc::TextObject::point(splinx_geom::Point::ZERO, text, style);
    let lay = splinx_text::layout(splinx_text::FontDb::global(), &t);
    t.cached_bounds = Some(lay.bounds);
    let mut n = Node::new(NodeId(0), NodeKind::Text(Box::new(t)));
    n.name = Some("Connector label".into());
    n
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "connector.set";
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        None => st.selection.objects.iter().copied().filter(|id| st.doc.node(*id).is_some_and(|n| n.connector.is_some())).collect(),
    };
    if ids.is_empty() {
        return Err(bad(C, "select connectors or pass ids"));
    }
    if let Some(id) = ids.iter().find(|id| st.doc.node(**id).is_none_or(|n| n.connector.is_none())) {
        return Err(bad(C, format!("object {} isn't a connector", id.0)));
    }
    let (r, fs, ts) = (route(C, p)?, side(C, p, "fromSide")?, side(C, p, "toSide")?);
    let (from, to) = (p.get("from").and_then(Value::as_u64).map(NodeId), p.get("to").and_then(Value::as_u64).map(NodeId));
    for id in [from, to].into_iter().flatten() {
        if st.doc.node(id).is_none() {
            return Err(bad(C, format!("no object {}", id.0)));
        }
    }
    let gap = p.get("gap").and_then(Value::as_f64);
    let at = label_at(C, p)?;
    let text = p.get("label").and_then(Value::as_str).map(str::to_string);
    // the colour new labels take: each connector's stroke
    let mut colors = vec![];
    for id in &ids {
        let n = st.doc.node(*id);
        let color = match n.map(|n| n.appearance.stroke_paint()) {
            Some(Paint::Solid { color, .. }) => color,
            _ => Color::BLACK,
        };
        let has = n.and_then(|n| n.connector.as_ref()).and_then(|c| c.label).is_some_and(|l| st.doc.node(l.node).is_some());
        colors.push((color, has));
    }
    let fresh: Vec<Option<Node>> = match &text {
        Some(t) if !t.trim().is_empty() => colors.iter().map(|(c, has)| (!has).then(|| label_node(s, t, *c, p))).collect(),
        _ => ids.iter().map(|_| None).collect(),
    };
    let parent = st.insertion_parent();
    let n = ids.len();
    s.edit("Connector Options", |d, _| {
        for (id, fresh) in ids.iter().zip(fresh) {
            // the label: new text, changed text, or (empty) removed
            if let Some(t) = &text {
                let old = d.node(*id).and_then(|n| n.connector.as_ref()).and_then(|c| c.label).filter(|l| d.node(l.node).is_some());
                match (old, t.trim().is_empty()) {
                    (Some(l), true) => {
                        d.remove(l.node)?;
                        if let Some(c) = d.node_mut(*id).and_then(|n| n.connector.as_mut()) {
                            c.label = None;
                        }
                    }
                    (Some(l), false) => {
                        if let Some(NodeKind::Text(tx)) = d.node_mut(l.node).map(|n| &mut n.kind) {
                            tx.runs = vec![splinx_doc::TextRun::new(t.clone(), tx.first_style())];
                            tx.cached_bounds = Some(splinx_text::layout(splinx_text::FontDb::global(), tx).bounds);
                        }
                    }
                    (None, false) => {
                        if let Some(mut node) = fresh {
                            node.id = d.alloc_id();
                            let lid = node.id;
                            d.insert(parent, usize::MAX, node)?;
                            if let Some(c) = d.node_mut(*id).and_then(|n| n.connector.as_mut()) {
                                c.label = Some(Label { node: lid, at: 0.5 });
                            }
                        }
                    }
                    (None, true) => {}
                }
            }
            if let Some(c) = d.node_mut(*id).and_then(|n| n.connector.as_mut()) {
                if let (Some(a), Some(l)) = (at, c.label.as_mut()) {
                    l.at = a;
                }
                if let Some(r) = r {
                    c.route = r;
                }
                if let Some(v) = fs {
                    c.from.side = v;
                }
                if let Some(v) = ts {
                    c.to.side = v;
                }
                if let Some(v) = from {
                    c.from.node = v;
                }
                if let Some(v) = to {
                    c.to.node = v;
                }
                if let Some(g) = gap {
                    c.gap = g.clamp(0.0, 200.0);
                }
            }
        }
        Ok(())
    })?;
    Ok(json!({"changed": n}))
}

fn layout(s: &mut Session, p: &Value) -> Result<Value> {
    use splinx_doc::autolayout::{Direction, Kind, Options};
    const C: &str = "diagram.layout";
    let st = s.doc()?;
    let doc = &st.doc;
    // the connectors, and the labels (they follow their connectors)
    let mut joins: Vec<(NodeId, NodeId)> = vec![];
    let mut labels = vec![];
    doc.walk(|n| {
        if let Some(c) = &n.connector {
            joins.push((c.from.node, c.to.node));
            labels.extend(c.label.map(|l| l.node));
        }
    });
    // the objects: those passed or selected (a connector standing for its two ends), else every joined one
    let placeable = |ids: Vec<NodeId>| -> Vec<NodeId> {
        let mut out: Vec<NodeId> = vec![];
        for id in ids {
            let ends = match doc.node(id).and_then(|n| n.connector.as_ref()) {
                Some(c) => vec![c.from.node, c.to.node],
                None => vec![id],
            };
            for e in ends {
                if !out.contains(&e) && !labels.contains(&e) && doc.node(e).is_some_and(|n| n.connector.is_none() && n.geometric_bounds().is_some()) {
                    out.push(e);
                }
            }
        }
        out
    };
    let every = || placeable(joins.iter().flat_map(|&(a, b)| [a, b]).collect());
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => placeable(a.iter().filter_map(Value::as_u64).map(NodeId).collect()),
        None => {
            // a selection of two or more objects (not just connectors, as one is after drawing it)
            let objects: Vec<NodeId> =
                st.selection.objects.iter().copied().filter(|id| doc.node(*id).is_some_and(|n| n.connector.is_none())).collect();
            if objects.len() >= 2 { placeable(st.selection.objects.to_vec()) } else { every() }
        }
    };
    if ids.len() < 2 {
        return Err(bad(C, "lay out at least two objects (select them, or join them with connectors)"));
    }
    let bounds: Vec<splinx_geom::Rect> = ids.iter().filter_map(|id| doc.node(*id)?.geometric_bounds()).collect();
    let index = |id: NodeId| ids.iter().position(|x| *x == id);
    let edges: Vec<(usize, usize)> = joins.iter().filter_map(|&(a, b)| Some((index(a)?, index(b)?))).collect();
    let mut o = Options::default();
    if let Some(k) = p.get("kind").and_then(Value::as_str) {
        o.kind = Kind::parse(k).ok_or_else(|| bad(C, format!("kind `{k}`: layered, tree or force")))?;
    }
    if let Some(d) = p.get("direction").and_then(Value::as_str) {
        o.direction = Direction::parse(d).ok_or_else(|| bad(C, format!("direction `{d}`: down, right, up or left")))?;
    }
    if let Some(g) = p.get("gap").and_then(Value::as_f64) {
        o.gap = g.clamp(0.0, 2000.0);
    }
    if let Some(g) = p.get("layerGap").and_then(Value::as_f64) {
        o.layer_gap = g.clamp(0.0, 2000.0);
    }
    let sizes: Vec<(f64, f64)> = bounds.iter().map(|b| (b.width(), b.height())).collect();
    let now: Vec<splinx_geom::Point> = bounds.iter().map(|b| b.center()).collect();
    let centres = splinx_doc::autolayout::layout(&sizes, &edges, Some(&now), &o);
    // where the objects' bounds start now: the layout starts there too
    let corner = bounds.iter().skip(1).fold(bounds[0], |a, b| a.union(*b)).origin();
    let (mut w, mut h) = (0.0f64, 0.0f64);
    for (c, s) in centres.iter().zip(&sizes) {
        w = w.max(c.x + s.0 / 2.0);
        h = h.max(c.y + s.1 / 2.0);
    }
    let moves: Vec<(NodeId, splinx_geom::Vec2)> =
        ids.iter().zip(&centres).zip(&now).map(|((id, c), b)| (*id, corner.to_vec2() + c.to_vec2() - b.to_vec2())).collect();
    let moved = moves.iter().filter(|m| m.1.hypot() > 1e-6).count();
    s.edit("Auto Layout", |d, _| {
        for (id, v) in &moves {
            if v.hypot() > 1e-6
                && let Some(n) = d.node_mut(*id)
            {
                n.transform(splinx_geom::Affine::translate(*v), true);
            }
        }
        Ok(())
    })?;
    Ok(json!({"moved": moved, "width": w, "height": h}))
}

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let mut out = vec![];
    st.doc.walk(|n| {
        if let Some(c) = &n.connector {
            out.push(json!({
                "id": n.id.0, "from": c.from.node.0, "to": c.to.node.0,
                "route": format!("{:?}", c.route).to_lowercase(),
                "fromSide": format!("{:?}", c.from.side).to_lowercase(), "toSide": format!("{:?}", c.to.side).to_lowercase(),
                "label": c.label.map(|l| l.node.0), "labelAt": c.label.map(|l| l.at),
            }));
        }
    });
    Ok(json!(out))
}

/// The art an object is drawn as when that isn't its geometry: a 3D effect's solid (connectors join it there).
pub fn drawn(n: &splinx_doc::Node) -> Option<splinx_doc::Node> {
    // (a detail view is joined at its frame, not at the region it outlines on its source)
    if splinx_render::effects::is_detail(n) {
        return None;
    }
    if splinx_render::effects::has_three_d(n) { splinx_render::effects::three_d_art(n) } else { None }
}

/// How an animation's frames measure a connector's end ([`splinx_doc::connector::set_frame_ends`]): a member of a 3D
/// scene where the scene's camera draws it then (its drawn bounds), a 3D solid by its faces ([`drawn`]).
pub fn frame_end(doc: &splinx_doc::Document, n: &splinx_doc::Node) -> Option<splinx_doc::Node> {
    let mut at = doc.parent_of(n.id);
    while let Some(id) = at {
        let scene = doc.node(id)?;
        if let Some(fx) = scene.appearance.effects.iter().rev().find(|e| e.visible && e.id == splinx_render::effects::THREE_D_SCENE) {
            let params = splinx_render::effects::merged_params(&fx.id, &fx.params);
            let r = splinx_render::effects::scene_member_bounds(scene, &params, n.id)?;
            return Some(splinx_doc::Node::path(n.id, splinx_geom::shapes::rectangle(r), splinx_doc::Appearance::default()));
        }
        at = doc.parent_of(id);
    }
    drawn(n)
}

/// Draw every connector again, joined at its ends' drawn art ([`drawn`]): → whether any changed.
pub fn refresh(doc: &mut splinx_doc::Document) -> bool {
    splinx_doc::connector::refresh_drawn(doc, Some(&drawn))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn boxes(s: &mut Session) -> (u64, u64) {
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 80, "height": 40})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.rectangle", &json!({"x": 260, "y": 200, "width": 80, "height": 40})).unwrap()["id"].as_u64().unwrap();
        (a, b)
    }

    fn ends(s: &Session, id: u64) -> (splinx_geom::Point, splinx_geom::Point) {
        let st = s.doc().unwrap();
        let splinx_doc::NodeKind::Path { path, .. } = &st.doc.node(splinx_doc::NodeId(id)).unwrap().kind else { panic!() };
        let a = &path.subpaths[0].anchors;
        (a[0].p, a[a.len() - 1].p)
    }

    #[test]
    fn a_connector_follows_the_objects_it_joins() {
        let mut s = Session::new();
        let (a, b) = boxes(&mut s);
        let c = s.execute("connector.create", &json!({"from": a, "to": b, "route": "elbow"})).unwrap()["id"].as_u64().unwrap();
        let (p0, p1) = ends(&s, c);
        // further apart down than across (for their sizes): from a's bottom to b's top, 4 pt off
        assert_eq!((p0, p1), (splinx_geom::Point::new(60.0, 64.0), splinx_geom::Point::new(300.0, 196.0)));
        // move b up beside it: the connector comes along, now from a's right side to b's left
        s.execute("select.set", &json!({"ids": [b]})).unwrap();
        s.execute("object.move", &json!({"dx": 0, "dy": -100})).unwrap();
        let (q0, q1) = ends(&s, c);
        assert_eq!((q0.x, q1.x, q1.y), (104.0, 256.0, 120.0), "{q0:?} {q1:?}");
        // and undo puts both back
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(ends(&s, c).1, splinx_geom::Point::new(300.0, 196.0));
        let l = s.execute("connector.list", &json!({})).unwrap();
        assert_eq!(l[0]["route"], "elbow");
    }

    /// A connector to a solid drawn by a 3D effect ends at the solid, not at the flat shape it was made from, and
    /// follows when the solid turns.
    #[test]
    fn a_connector_joins_a_3d_solid_where_it_is_drawn() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 40, "y": 70, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude", "ids": [a], "params": {"depth": 60, "rotateX": 25, "rotateY": 40}})).unwrap();
        let b = s.execute("shape.ellipse", &json!({"x": 300, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let c = s.execute("connector.create", &json!({"from": a, "to": b})).unwrap()["id"].as_u64().unwrap();
        let drawn = |s: &Session| super::drawn(s.doc().unwrap().doc.node(splinx_doc::NodeId(a)).unwrap()).unwrap();
        let check = |s: &Session| {
            let (p0, p1) = ends(s, c);
            let inside = drawn(s).contains_fn();
            // outside the solid, and the gap (4 pt) on along the line it is inside: the line stops at the solid
            let d = (p1 - p0) / (p1 - p0).hypot();
            assert!(!inside(p0), "{p0:?}");
            assert!(inside(p0 - d * 4.5), "{p0:?} isn't at the solid's edge");
            p0
        };
        let first = check(&s);
        assert!(first.x > 104.5, "the solid reaches past the flat square (right side 100): {first:?}");
        s.execute("select.set", &json!({"ids": [a]})).unwrap();
        s.execute("effect.setParams", &json!({"index": 0, "item": null, "params": {"rotateY": -40}})).unwrap();
        assert!((check(&s) - first).hypot() > 1.0, "the end follows the turned solid");
    }

    /// In one transaction (a batch), a connector made and then an object it joins moved: it follows at once, and a
    /// connector made without selecting it is placed when the transaction ends.
    #[test]
    fn a_connector_follows_within_a_transaction() {
        let mut s = Session::new();
        let (a, b) = boxes(&mut s);
        assert!(s.begin_transaction("Batch"));
        let c = s.execute("connector.create", &json!({"from": a, "to": b, "route": "elbow"})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [b]})).unwrap();
        s.execute("object.move", &json!({"dx": 0, "dy": -100})).unwrap();
        let (q0, q1) = ends(&s, c);
        assert_eq!((q0.x, q1.x, q1.y), (104.0, 256.0, 120.0), "{q0:?} {q1:?}");
        s.end_transaction();
        let (r0, r1) = ends(&s, c);
        assert_eq!((r0, r1), (q0, q1));
    }

    #[test]
    fn an_elbow_connector_goes_round_an_object_in_its_way_and_straightens_when_it_moves() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 600, "height": 400})).unwrap();
        let rect = |s: &mut Session, x: f64, y: f64, w: f64, h: f64| {
            s.execute("shape.rectangle", &json!({"x": x, "y": y, "width": w, "height": h})).unwrap()["id"].as_u64().unwrap()
        };
        let a = rect(&mut s, 20.0, 180.0, 80.0, 40.0);
        let b = rect(&mut s, 500.0, 180.0, 80.0, 40.0);
        let wall = rect(&mut s, 280.0, 120.0, 40.0, 160.0);
        let c = s.execute("connector.create", &json!({"from": a, "to": b, "route": "elbow"})).unwrap()["id"].as_u64().unwrap();
        let ys = |s: &Session| {
            let st = s.doc().unwrap();
            let splinx_doc::NodeKind::Path { path, .. } = &st.doc.node(splinx_doc::NodeId(c)).unwrap().kind else { panic!() };
            path.subpaths[0].anchors.iter().map(|a| a.p.y).collect::<Vec<_>>()
        };
        let around = ys(&s);
        assert!(around.iter().any(|y| *y < 120.0 || *y > 280.0), "over or under the wall: {around:?}");
        // move the wall out of the way: straight across again
        s.execute("select.set", &json!({"ids": [wall]})).unwrap();
        s.execute("object.move", &json!({"dx": 0, "dy": 200})).unwrap();
        assert!(ys(&s).iter().all(|y| *y == 200.0), "{:?}", ys(&s));
    }

    #[test]
    fn a_label_rides_along_its_connector_and_the_line_breaks_round_it() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 600, "height": 400})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 20, "y": 180, "width": 80, "height": 40})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.rectangle", &json!({"x": 500, "y": 180, "width": 80, "height": 40})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("connector.create", &json!({"from": a, "to": b, "label": "calls"})).unwrap();
        let (c, l) = (r["id"].as_u64().unwrap(), r["label"].as_u64().unwrap());
        let centre = |s: &Session, id: u64| s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center();
        let pieces = |s: &Session| {
            let st = s.doc().unwrap();
            let splinx_doc::NodeKind::Path { path, .. } = &st.doc.node(splinx_doc::NodeId(c)).unwrap().kind else { panic!() };
            path.subpaths.len()
        };
        // half way along (104 → 496): at x 300, on the line
        let m = centre(&s, l);
        assert!((m.x - 300.0).abs() < 0.5 && (m.y - 200.0).abs() < 0.5, "{m:?}");
        assert_eq!(pieces(&s), 2, "broken round the label");
        // move b down: the label comes along
        s.execute("select.set", &json!({"ids": [b]})).unwrap();
        s.execute("object.move", &json!({"dx": 0, "dy": 100})).unwrap();
        let m2 = centre(&s, l);
        assert!((m2.y - 250.0).abs() < 0.5, "{m2:?}");
        // a quarter of the way, new words, then none
        s.execute("connector.set", &json!({"ids": [c], "labelAt": 0.25, "label": "returns"})).unwrap();
        assert!(centre(&s, l).x < 250.0);
        let l2 = s.execute("connector.list", &json!({})).unwrap();
        assert_eq!(l2[0]["labelAt"], 0.25);
        s.execute("connector.set", &json!({"ids": [c], "label": ""})).unwrap();
        assert!(s.doc().unwrap().doc.node(splinx_doc::NodeId(l)).is_none());
        assert_eq!(pieces(&s), 1);
        assert!(s.execute("connector.set", &json!({"ids": [c], "labelAt": 2})).is_err());
    }

    #[test]
    fn auto_layout_puts_a_pipeline_in_layers_and_its_connectors_follow() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
        // scattered: a → b, a → c, b → d, c → d
        let mut ids = vec![];
        for (x, y) in [(400.0, 400.0), (30.0, 30.0), (600.0, 100.0), (200.0, 500.0)] {
            ids.push(s.execute("shape.rectangle", &json!({"x": x, "y": y, "width": 100, "height": 40})).unwrap()["id"].as_u64().unwrap());
        }
        let mut cs = vec![];
        for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
            cs.push(s.execute("connector.create", &json!({"from": ids[a], "to": ids[b]})).unwrap()["id"].as_u64().unwrap());
        }
        s.execute("select.set", &json!({"ids": []})).unwrap();
        let r = s.execute("diagram.layout", &json!({})).unwrap();
        assert_eq!(r["moved"], 4);
        let centre = |s: &Session, id: u64| s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center();
        let (a, b, c, d) = (centre(&s, ids[0]), centre(&s, ids[1]), centre(&s, ids[2]), centre(&s, ids[3]));
        assert!(a.y < b.y && b.y == c.y && c.y < d.y, "{a:?} {b:?} {c:?} {d:?}");
        // the top-left corner of them all stays where it was (30, 30)
        assert_eq!((b.x.min(c.x) - 50.0, a.y - 20.0), (30.0, 30.0));
        // each connector now runs from bottom to top
        let st = s.doc().unwrap();
        let splinx_doc::NodeKind::Path { path, .. } = &st.doc.node(splinx_doc::NodeId(cs[0])).unwrap().kind else { panic!() };
        let p = &path.subpaths[0].anchors;
        assert!((p[0].p.y - (a.y + 24.0)).abs() < 1e-6, "{:?}", p[0].p);
        // one undo step
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(centre(&s, ids[0]), splinx_geom::Point::new(450.0, 420.0));
        assert!(s.execute("diagram.layout", &json!({"kind": "spiral"})).is_err());
        assert_eq!(s.execute("diagram.layout", &json!({"kind": "force"})).unwrap()["moved"], 4);
    }

    #[test]
    fn the_connector_tool_joins_the_object_pressed_on_to_the_one_let_go_on() {
        use splinx_tools::{PointerEvent, PointerKind};
        let mut s = Session::new();
        let (a, b) = boxes(&mut s);
        let v = crate::ViewInfo::default();
        s.select_tool("connector", v).unwrap();
        s.set_tool_option("route", &json!("elbow"));
        s.pointer(&PointerEvent::new(PointerKind::Down, 60.0, 40.0), v).unwrap();
        s.pointer(&PointerEvent::new(PointerKind::Drag, 200.0, 150.0), v).unwrap();
        s.pointer(&PointerEvent::new(PointerKind::Up, 300.0, 220.0), v).unwrap();
        let l = s.execute("connector.list", &json!({})).unwrap();
        assert_eq!((l[0]["from"].as_u64(), l[0]["to"].as_u64()), (Some(a), Some(b)), "{l}");
        // letting go on empty canvas makes nothing
        s.pointer(&PointerEvent::new(PointerKind::Down, 60.0, 40.0), v).unwrap();
        s.pointer(&PointerEvent::new(PointerKind::Up, 390.0, 290.0), v).unwrap();
        assert_eq!(s.execute("connector.list", &json!({})).unwrap().as_array().unwrap().len(), 1);
    }

    /// In an animation's frames a connector follows its ends: one keyed to move, and one inside a 3D scene whose
    /// camera turns, joined where the camera draws it.
    #[test]
    fn a_connector_follows_moving_ends_and_scene_members_in_frames() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
        let card = s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 60, "height": 30})).unwrap()["id"].as_u64().unwrap();
        let floor = s.execute("shape.rectangle", &json!({"x": 50, "y": 100, "width": 300, "height": 280})).unwrap()["id"].as_u64().unwrap();
        let dot = s.execute("shape.rectangle", &json!({"x": 296, "y": 236, "width": 8, "height": 8})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [floor, dot]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene", "ids": [g], "params": {"rotateZ": 0, "shadows": false}})).unwrap();
        for (t, v) in [(0, 0), (2, 90)] {
            s.execute("anim.setKey", &json!({"ids": [g], "prop": "effect:threeD.scene:/rotateZ", "t": t, "value": v})).unwrap();
        }
        s.execute("anim.setKey", &json!({"ids": [card], "prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [card], "prop": "x", "t": 2, "value": 100})).unwrap();
        let c = s
            .execute("connector.create", &json!({"from": card, "to": dot, "toSide": "center", "fromSide": "bottom", "gap": 0, "arrow": "none"}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        let ends = |s: &mut Session, t: f64| {
            let doc = s.doc().unwrap().doc.clone();
            let f = splinx_doc::posecache::PoseCache::new().pose(doc.animation.as_deref().unwrap(), &doc, t).doc;
            let splinx_doc::NodeKind::Path { path, .. } = &f.node(splinx_doc::NodeId(c)).unwrap().kind else { panic!() };
            let sp = &path.subpaths[0];
            (sp.anchors.first().unwrap().p, sp.anchors.last().unwrap().p)
        };
        for t in [0.0, 1.0, 2.0] {
            let (a, b) = ends(&mut s, t);
            let at = s.execute("anim.boundsAt", &json!({"id": dot, "t": t})).unwrap()["center"].clone();
            let (x, y) = (at[0].as_f64().unwrap(), at[1].as_f64().unwrap());
            assert!((b.x - x).abs() < 0.5 && (b.y - y).abs() < 0.5, "t {t}: ends at {b:?}, the dot is drawn at ({x}, {y})");
            // the card's bottom, moved by its keys
            assert!((a.x - (50.0 + 50.0 * t)).abs() < 0.5 && (a.y - 50.0).abs() < 0.5, "t {t}: starts at {a:?}");
        }
        let (_, b0) = ends(&mut s, 0.0);
        let (_, b2) = ends(&mut s, 2.0);
        assert!((b0.x - b2.x).abs() > 50.0, "the turn carries the end: {b0:?} → {b2:?}");
    }

    #[test]
    fn connectors_check_their_input_and_change() {
        let mut s = Session::new();
        let (a, b) = boxes(&mut s);
        assert!(s.execute("connector.create", &json!({"from": a, "to": a})).is_err());
        assert!(s.execute("connector.create", &json!({"from": a, "to": b, "route": "wiggly"})).is_err());
        s.execute("select.set", &json!({"ids": [a, b]})).unwrap();
        let c = s.execute("connector.create", &json!({"arrow": "both", "dash": [4, 3]})).unwrap()["id"].as_u64().unwrap();
        s.execute("connector.set", &json!({"ids": [c], "fromSide": "bottom", "toSide": "top", "route": "curved"})).unwrap();
        let (p0, p1) = ends(&s, c);
        assert_eq!((p0.y, p1.y), (64.0, 196.0), "bottom of a to top of b");
        assert!(s.execute("connector.set", &json!({"ids": [a]})).is_err(), "not a connector");
    }
}
