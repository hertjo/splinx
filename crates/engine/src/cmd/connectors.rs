//! Connectors (`connector.*`): paths that join two objects and stay joined ([`splinx_doc::connector`]). Every edit
//! draws them again (`Session::edit`), so moving, resizing or nudging an object brings its connectors along.

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::appearance::Arrowhead;
use splinx_doc::connector::{Connector, Route, Side};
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
            "{from: id, to: id (or ids: [from, to], or the two selected objects), route?: \"straight\"|\"elbow\"|\"curved\" (straight), fromSide?/toSide?: \"auto\"|\"top\"|\"right\"|\"bottom\"|\"left\"|\"center\" (auto: the sides facing each other), arrow?: \"end\"|\"start\"|\"both\"|\"none\" (end), color?: #rrggbb (#3b3f4c), width?: pt (1.5), dash?: [on, off], gap?: pt (4: how far short of each object)} a connector from one object to the other: a path that follows them when they move → {id}",
            has_doc,
            create
        ),
        cmd!(
            "connector.set",
            "Connector Options",
            [],
            None,
            "{ids?: [connector id] (the selected connectors), route?, fromSide?, toSide?, gap?, from?: id, to?: id (join another object)} change connectors (one undo step) → {changed}",
            has_doc,
            set
        ),
        cmd!(
            query "connector.list",
            "List Connectors",
            [],
            None,
            "{} → [{id, from, to, route, fromSide, toSide}] every connector in the document",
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
    let path = c.path(&st.doc).ok_or_else(|| bad(C, "the objects have no bounds"))?;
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
    let id = s.edit("Connect", |d, sel| {
        let id = d.alloc_id();
        let mut n = Node::new(id, NodeKind::Path { path, rule: FillRule::NonZero, live: None, clipping: false, guide: false });
        n.appearance = look;
        n.name = Some("Connector".into());
        n.connector = Some(Box::new(c));
        d.insert(parent, usize::MAX, n)?;
        sel.set([id]);
        Ok(id)
    })?;
    Ok(json!({"id": id.0}))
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
    let n = ids.len();
    s.edit("Connector Options", |d, _| {
        for id in &ids {
            if let Some(c) = d.node_mut(*id).and_then(|n| n.connector.as_mut()) {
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

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let mut out = vec![];
    st.doc.walk(|n| {
        if let Some(c) = &n.connector {
            out.push(json!({
                "id": n.id.0, "from": c.from.node.0, "to": c.to.node.0,
                "route": format!("{:?}", c.route).to_lowercase(),
                "fromSide": format!("{:?}", c.from.side).to_lowercase(), "toSide": format!("{:?}", c.to.side).to_lowercase(),
            }));
        }
    });
    Ok(json!(out))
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
