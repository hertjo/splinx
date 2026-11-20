//! Parenting (`anim.parent`, `anim.null`, `anim.boundsAt`): objects that follow other objects' animation, and null
//! objects to carry a motion about any point.
//!
//! A child follows its parent's animated transform (moving, turning and scaling from the parent's rest pose, and
//! its parent's in turn); its own animation applies first. A null object is a small crosshair guide: shown while
//! editing, never rendered or exported, it exists to be a parent, so rotating it swings its children about its
//! centre.

use serde_json::{Value, json};
use splinx_color::Paint;
use splinx_doc::animation::Animation;
use splinx_doc::{Appearance, NodeId, NodeKind};
use splinx_geom::{FillRule, PathData, Point, Rect};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.parent",
            "Set Parent",
            [],
            None,
            "{ids?: [id] (the selection), parent: id | null (follow nothing)} each object follows the parent's animation: it moves, turns and scales with it (and with its parent's parent), its own animation first; a parent that would close a circle, or that already contains the object, is refused (one undo step) → {set} | {cleared}",
            has_doc,
            parent
        ),
        cmd!(
            "anim.null",
            "Add Null Object",
            [],
            None,
            "{x?, y?: pt (the selection's centre, else the artboard's), name?: (\"Null 1\", \"Null 2\", …), parentSelection?: false (the selected objects follow it)} a null object: an invisible crosshair to be a parent (it is never rendered or exported; turning it swings its children about its centre) (one undo step) → {id}",
            has_doc,
            null
        ),
        cmd!(
            query "anim.boundsAt",
            "Animated Bounds",
            [],
            None,
            "{id, t: s} → {x, y, width, height, center: [x, y]}: the object's bounds as the frame at t draws it (its keys, expressions and parents applied)",
            has_doc,
            bounds_at
        ),
    ]
}

fn ids_of(s: &Session, c: &str, p: &Value) -> Result<Vec<NodeId>> {
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        Some(Value::Number(n)) => n.as_u64().map(NodeId).into_iter().collect(),
        _ => st.selection.objects.to_vec(),
    };
    if ids.is_empty() {
        return Err(bad(c, "select objects or pass ids"));
    }
    if let Some(m) = ids.iter().find(|id| st.doc.node(**id).is_none()) {
        return Err(bad(c, format!("no object {}", m.0)));
    }
    Ok(ids)
}

/// Is `inner` inside `outer` in the layer tree (so `outer`'s transform already moves it)?
fn inside(doc: &splinx_doc::Document, inner: NodeId, outer: NodeId) -> bool {
    let mut at = doc.parent_of(inner);
    while let Some(p) = at {
        if p == outer {
            return true;
        }
        at = doc.parent_of(p);
    }
    false
}

fn parent(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.parent";
    let ids = ids_of(s, C, p)?;
    let target = match p.get("parent") {
        None => return Err(bad(C, "parent is required (an object id, or null to follow nothing)")),
        Some(Value::Null) => None,
        Some(v) => Some(v.as_u64().map(NodeId).ok_or_else(|| bad(C, "parent must be an object id or null"))?),
    };
    if let Some(par) = target {
        let st = s.doc()?;
        if st.doc.node(par).is_none() {
            return Err(bad(C, format!("no object {}", par.0)));
        }
        let anim = st.doc.animation.as_deref().cloned().unwrap_or_default();
        for id in &ids {
            if anim.parent_cycle(*id, par) {
                return Err(bad(C, format!("object {} can't follow object {}: that would close a circle", id.0, par.0)));
            }
            if inside(&st.doc, *id, par) || inside(&st.doc, par, *id) {
                return Err(bad(C, format!("objects {} and {} are nested in one another: the group already moves its contents", id.0, par.0)));
            }
        }
    }
    let n = ids.len();
    s.edit(if target.is_some() { "Set Parent" } else { "Clear Parent" }, |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for id in &ids {
            a.set_parent(*id, target);
        }
        Ok(())
    })?;
    Ok(if target.is_some() { json!({"set": n}) } else { json!({"cleared": n}) })
}

/// A crosshair of half-size `r` about `c`, as two open strokes.
fn crosshair(c: Point, r: f64) -> PathData {
    let mut b = kurbo::BezPath::new();
    b.move_to((c.x - r, c.y));
    b.line_to((c.x + r, c.y));
    b.move_to((c.x, c.y - r));
    b.line_to((c.x, c.y + r));
    PathData::from_bezpath(&b)
}

fn null(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.null";
    let (centre, name, selected) = {
        let st = s.doc()?;
        let sel: Vec<NodeId> = st.selection.objects.to_vec();
        let around = st.doc.bounds_of(&sel, false).or_else(|| st.doc.artboards.first().map(|a| a.rect)).unwrap_or(Rect::new(0.0, 0.0, 100.0, 100.0));
        let c = around.center();
        let x = p.get("x").and_then(Value::as_f64).unwrap_or(c.x);
        let y = p.get("y").and_then(Value::as_f64).unwrap_or(c.y);
        if !(x.is_finite() && y.is_finite()) {
            return Err(bad(C, "x and y must be numbers"));
        }
        let mut names: Vec<&str> = vec![];
        st.doc.walk(|n| {
            if let Some(name) = n.name.as_deref() {
                names.push(name);
            }
        });
        let taken = |n: &str| names.contains(&n);
        let name = match p.get("name").and_then(Value::as_str) {
            Some(n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => (1..).map(|k| format!("Null {k}")).find(|n| !taken(n)).unwrap_or_else(|| "Null".into()),
        };
        (Point::new(x, y), name, sel)
    };
    let kind = NodeKind::Path { path: crosshair(centre, 6.0), rule: FillRule::NonZero, live: None, clipping: false, guide: true };
    let look = Appearance::basic(Paint::None, Paint::None, 0.0);
    let r = super::create::add_node(s, "Add Null Object", kind, look, Some(name))?;
    let id = r["id"].as_u64().map(NodeId).ok_or_else(|| bad(C, "the null wasn't made"))?;
    if p.get("parentSelection").and_then(Value::as_bool) == Some(true) && !selected.is_empty() {
        s.edit("Set Parent", |d, _| {
            let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            for c in &selected {
                a.set_parent(*c, Some(id));
            }
            Ok(())
        })?;
    }
    Ok(json!({"id": id.0}))
}

fn bounds_at(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.boundsAt";
    let id = p.get("id").and_then(Value::as_u64).map(NodeId).ok_or_else(|| bad(C, "id is required"))?;
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(C, "t must be a time in seconds (≥ 0)"))?;
    let st = s.doc()?;
    let doc = &st.doc;
    if doc.node(id).is_none() {
        return Err(bad(C, format!("no object {}", id.0)));
    }
    let posed = match doc.animation.as_deref() {
        Some(a) => std::borrow::Cow::Owned(a.frame(doc, t)),
        None => std::borrow::Cow::Borrowed(&**doc),
    };
    let b = posed.node(id).and_then(|n| n.geometric_bounds()).ok_or_else(|| bad(C, format!("object {} has no bounds", id.0)))?;
    let c = b.center();
    Ok(json!({"x": b.x0, "y": b.y0, "width": b.width(), "height": b.height(), "center": [c.x, c.y]}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn rect(s: &mut Session, x: f64) -> u64 {
        s.execute("shape.rectangle", &json!({"x": x - 5.0, "y": 95, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap()
    }

    #[test]
    fn a_null_swings_its_children_and_circles_are_refused() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        let planet = rect(&mut s, 160.0);
        let moon = rect(&mut s, 180.0);
        s.execute("select.none", &json!({})).unwrap();
        let pivot = s.execute("anim.null", &json!({"x": 100, "y": 100})).unwrap()["id"].as_u64().unwrap();
        let list = s.execute("document.inspect", &json!({})).unwrap().to_string();
        assert!(list.contains("Null 1"), "named");
        s.execute("anim.setExpression", &json!({"ids": [pivot], "prop": "rotation", "expr": "90 * t"})).unwrap();
        assert_eq!(s.execute("anim.parent", &json!({"ids": [planet], "parent": pivot})).unwrap(), json!({"set": 1}));
        s.execute("anim.parent", &json!({"ids": [moon], "parent": planet})).unwrap();
        let centre = |s: &mut Session, id: u64, t: f64| {
            let c = s.execute("anim.boundsAt", &json!({"id": id, "t": t})).unwrap()["center"].clone();
            (c[0].as_f64().unwrap(), c[1].as_f64().unwrap())
        };
        // a quarter turn about (100, 100): (160, 100) → (100, 40), (180, 100) → (100, 20)
        let (x, y) = centre(&mut s, planet, 1.0);
        assert!((x - 100.0).abs() < 1e-6 && (y - 40.0).abs() < 1e-6, "{x} {y}");
        let (x, y) = centre(&mut s, moon, 1.0);
        assert!((x - 100.0).abs() < 1e-6 && (y - 20.0).abs() < 1e-6, "{x} {y}");
        let e = s.execute("anim.parent", &json!({"ids": [pivot], "parent": moon})).unwrap_err().to_string();
        assert!(e.contains("circle"), "{e}");
        assert!(s.execute("anim.parent", &json!({"ids": [planet]})).is_err(), "parent is required");
        assert_eq!(s.execute("anim.parent", &json!({"ids": [moon], "parent": null})).unwrap(), json!({"cleared": 1}));
        assert_eq!(centre(&mut s, moon, 1.0), (180.0, 100.0));
        s.execute("edit.undo", &json!({})).unwrap();
        let (x, _) = centre(&mut s, moon, 1.0);
        assert!((x - 100.0).abs() < 1e-6, "one undo step brings the parent back");
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert_eq!(l["parents"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_null_for_the_selection_and_nested_objects_refused() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        let a = rect(&mut s, 50.0);
        let b = rect(&mut s, 150.0);
        s.execute("select.set", &json!({"ids": [a, b]})).unwrap();
        let n = s.execute("anim.null", &json!({"parentSelection": true})).unwrap()["id"].as_u64().unwrap();
        // made at the selection's centre, both following it
        let c = s.execute("anim.boundsAt", &json!({"id": n, "t": 0})).unwrap()["center"].clone();
        assert_eq!(c, json!([100.0, 100.0]));
        assert_eq!(s.execute("anim.list", &json!({})).unwrap()["parents"].as_array().unwrap().len(), 2);
        s.execute("select.set", &json!({"ids": [a, b]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        let e = s.execute("anim.parent", &json!({"ids": [a], "parent": g})).unwrap_err().to_string();
        assert!(e.contains("nested"), "{e}");
    }
}
