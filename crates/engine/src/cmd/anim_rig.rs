//! Parenting (`anim.parent`, `anim.null`, `anim.boundsAt`): objects that follow other objects' animation, and null
//! objects to carry a motion about any point.
//!
//! A child follows its parent's animated transform (moving, turning and scaling from the parent's rest pose, and
//! its parent's in turn); its own animation applies first. A null object is a small crosshair guide: shown while
//! editing, never rendered or exported, it exists to be a parent, so rotating it swings its children about its
//! centre.

use serde_json::{Value, json};
use splinx_color::Paint;
use splinx_doc::animation::{Animation, Prop};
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
            "object.place3d",
            "Place in 3D…",
            ["Object"],
            None,
            "{ids?: [id] (the selection), z?: pt off the page (on a stage, every scene made since stages, its height above the floor, where extruded solids stand from 0 up to their depth, so a label beside a block's walls takes a z between; in an older scene (stage: false) towards the viewer of an untilted camera, with solids running from the page into negative z; animate it as prop z), face?: bool (stand upright facing the camera at its projected centre: a label, crisp and unturned), remove?: true} where a flat object sits in a 3D scene (a group with the 3D Scene effect): its depth, and whether it lies in its plane or faces the camera; the scene draws its members back to front, and an upright one exactly among the solids (in front of those it is in front of, behind those that hide it) (one undo step) → {placed}",
            has_doc,
            place3d
        ),
        cmd!(
            "object.anchor",
            "Set Anchor Point…",
            ["Object"],
            None,
            "{ids?: [id] (the selection), at?: \"center\"|\"top\"|\"bottom\"|\"left\"|\"right\"|\"topLeft\"|\"topRight\"|\"bottomLeft\"|\"bottomRight\" (a point of the object's bounds), x?, y?: pt (a point on the page; or dx?, dy?: pt from the centre), remove?: true, t?: s (0; the Timeline passes its playhead), keep?: true} the point an object turns and scales about when animated (rotation, scale, scaleX, scaleY): a bar grows from its baseline, a needle turns about its hub, a door about its hinge; moved while the object is turned or scaled at t, the object stays where it is drawn then, as in other editors: its position (its x and y keys, else its drawing) takes up the difference (keep: false moves it instead); animate the anchor as anchorX and anchorY (points from the centre) (one undo step) → {anchored, anchor: [dx, dy] of the first}",
            has_doc,
            anchor
        ),
        cmd!(
            query "anim.boundsAt",
            "Animated Bounds",
            [],
            None,
            "{id, t: s} → {x, y, width, height, center: [x, y], scene?: id}: the object's bounds as the frame at t draws it (its keys, expressions and parents applied, and a clip instance's clip at its time); a member of a 3D scene (or a group of members, or an object inside a flat member) is measured where the scene's camera draws it on the page at t (its turn, target and zoom then), and scene names the scene",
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

fn anchor(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.anchor";
    let ids = ids_of(s, C, p)?;
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let num = |k: &str| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => {
                Ok(Some(v.as_f64().filter(|x| x.is_finite() && x.abs() <= 1e7).ok_or_else(|| bad(C, format!("{k} must be a number of points")))?))
            }
        }
    };
    let (x, y, dx, dy) = (num("x")?, num("y")?, num("dx")?, num("dy")?);
    let at = p.get("at").and_then(Value::as_str);
    // the side of the bounds a name picks: (−1, 0, 1) across and down
    let side = match at {
        None => None,
        Some(a) => Some(match a {
            "center" | "centre" => (0.0, 0.0),
            "top" => (0.0, -1.0),
            "bottom" => (0.0, 1.0),
            "left" => (-1.0, 0.0),
            "right" => (1.0, 0.0),
            "topLeft" => (-1.0, -1.0),
            "topRight" => (1.0, -1.0),
            "bottomLeft" => (-1.0, 1.0),
            "bottomRight" => (1.0, 1.0),
            other => return Err(bad(C, format!("at {other:?}: center, top, bottom, left, right, topLeft, topRight, bottomLeft or bottomRight"))),
        }),
    };
    if !remove && side.is_none() && x.is_none() && y.is_none() && dx.is_none() && dy.is_none() {
        return Err(bad(C, "give at, x and y, dx and dy, or remove: true"));
    }
    let doc = s.doc()?.doc.clone();
    let mut set: Vec<(NodeId, Option<[f64; 2]>)> = vec![];
    for id in &ids {
        let b = doc.node(*id).and_then(|n| n.geometric_bounds()).ok_or_else(|| bad(C, format!("object {} has no bounds", id.0)))?;
        let c = b.center();
        let old = doc.node(*id).and_then(|n| n.anchor).unwrap_or([0.0, 0.0]);
        let a = if remove {
            None
        } else if let Some((sx, sy)) = side {
            Some([sx * b.width() / 2.0, sy * b.height() / 2.0])
        } else {
            Some([x.map(|x| x - c.x).or(dx).unwrap_or(old[0]), y.map(|y| y - c.y).or(dy).unwrap_or(old[1])])
        };
        set.push((*id, a.filter(|a| a[0] != 0.0 || a[1] != 0.0)));
    }
    let first = set.first().and_then(|(_, a)| *a).unwrap_or([0.0, 0.0]);
    let n = set.len();
    let keep = p.get("keep").and_then(Value::as_bool) != Some(false);
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).unwrap_or(0.0);
    // what keeps each object still at t: the shift between its drawing about the old anchor and about the new one
    // (the same for every point, the turn and scale being the same)
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let mut shifts: Vec<(NodeId, kurbo::Vec2)> = vec![];
    if keep {
        let mut moved = (*doc).clone();
        for (id, a) in &set {
            if let Some(node) = moved.node_mut(*id) {
                node.anchor = *a;
            }
        }
        for (id, _) in &set {
            let c = doc.node(*id).and_then(|n| n.geometric_bounds()).map_or(Point::ZERO, |b| b.center());
            let d = anim.transform_at(&doc, *id, t) * c - anim.transform_at(&moved, *id, t) * c;
            if d.hypot() > 1e-9 {
                shifts.push((*id, d));
            }
        }
    }
    s.edit("Set Anchor Point", |d, _| {
        for (id, a) in &set {
            if let Some(node) = d.node_mut(*id) {
                node.anchor = *a;
            }
        }
        for (id, by) in &shifts {
            // a keyed position takes the shift in its keys; else the drawing moves (the anchor with it)
            let keyed = |prop: &Prop| d.animation.as_deref().and_then(|a| a.track(*id, prop)).is_some();
            let (kx, ky) = (keyed(&Prop::X), keyed(&Prop::Y));
            if let Some(a) = d.animation.as_mut() {
                for tr in a.tracks.iter_mut().filter(|tr| tr.node == *id) {
                    let add = match tr.prop {
                        Prop::X => by.x,
                        Prop::Y => by.y,
                        _ => continue,
                    };
                    for k in &mut tr.keys {
                        if let splinx_doc::animation::AnimValue::Number(v) = &mut k.value {
                            *v += add;
                        }
                    }
                }
            }
            let rest = kurbo::Vec2::new(if kx { 0.0 } else { by.x }, if ky { 0.0 } else { by.y });
            if (rest.x != 0.0 || rest.y != 0.0)
                && let Some(node) = d.node_mut(*id)
            {
                node.transform(splinx_geom::Affine::translate(rest), true);
            }
        }
        Ok(())
    })?;
    Ok(json!({"anchored": n, "anchor": first}))
}

fn place3d(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "object.place3d";
    let ids = ids_of(s, C, p)?;
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let z = match p.get("z") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|z| z.is_finite() && z.abs() <= 1e6).ok_or_else(|| bad(C, "z must be a number of points"))?),
    };
    let face = match p.get("face") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_bool().ok_or_else(|| bad(C, "face must be true or false"))?),
    };
    if !remove && z.is_none() && face.is_none() {
        return Err(bad(C, "give z, face, or remove: true"));
    }
    let n = ids.len();
    s.edit("Place in 3D", |d, _| {
        for id in &ids {
            if let Some(node) = d.node_mut(*id) {
                node.place3d = if remove {
                    None
                } else {
                    let mut pl = node.place3d.unwrap_or_default();
                    if let Some(z) = z {
                        pl.z = z;
                    }
                    if let Some(f) = face {
                        pl.face = f;
                    }
                    Some(pl)
                };
            }
        }
        Ok(())
    })?;
    Ok(json!({"placed": n}))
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
    // posed as frames are drawn: keys, expressions, parents, and clips playing in their instances
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let posed = splinx_doc::posecache::PoseCache::new().pose(&anim, doc, t).doc;
    // a member of a 3D scene: where the scene's camera draws it then
    let mut scene = posed.parent_of(id);
    while let Some(sid) = scene {
        let Some(n) = posed.node(sid) else { break };
        if let Some(fx) = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == splinx_render::effects::THREE_D_SCENE) {
            let params = splinx_render::effects::merged_params(&fx.id, &fx.params);
            if let Some(b) = splinx_render::effects::scene_member_bounds(n, &params, id) {
                let c = b.center();
                return Ok(json!({"x": b.x0, "y": b.y0, "width": b.width(), "height": b.height(), "center": [c.x, c.y], "scene": sid.0}));
            }
            break;
        }
        scene = posed.parent_of(sid);
    }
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

    /// An object following a path live: it stays on the path when the path is edited or moved, its distance
    /// along can be eased and driven past one lap, and a path that moves with the object is refused.
    #[test]
    fn live_follow_path_stays_bound_to_the_path() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let dot = s.execute("shape.rectangle", &json!({"x": 30, "y": 97, "width": 20, "height": 6})).unwrap()["id"].as_u64().unwrap();
        let path = s.execute("path.create", &json!({"d": "M20 150 L220 150 L220 50"})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("anim.followPath", &json!({"ids": [dot], "path": path, "from": 0, "to": 3, "orient": true})).unwrap();
        assert_eq!(r, json!({"live": true, "keys": 2}));
        let centre = |s: &mut Session, t: f64| {
            let c = s.execute("anim.boundsAt", &json!({"id": dot, "t": t})).unwrap()["center"].clone();
            (c[0].as_f64().unwrap(), c[1].as_f64().unwrap())
        };
        // 300 pt in 3 s, evenly: 100 pt along at 1 s, 200 pt (the corner) at 2 s
        let (x, y) = centre(&mut s, 1.0);
        assert!((x - 120.0).abs() < 1e-6 && (y - 150.0).abs() < 1e-6, "{x} {y}");
        let (x, y) = centre(&mut s, 3.0);
        assert!((x - 220.0).abs() < 1e-6 && (y - 50.0).abs() < 1e-6, "{x} {y}");
        let l = s.execute("anim.list", &json!({"ids": [dot]})).unwrap();
        assert_eq!(l["follows"], json!([{"id": dot, "path": path, "orient": true}]));
        assert!(l["tracks"].as_array().unwrap().iter().all(|t| t["prop"] == "along"), "no x or y keys: {l}");
        // the path moved 30 pt down: the object comes along
        s.execute("select.set", &json!({"ids": [path]})).unwrap();
        s.execute("object.move", &json!({"dx": 0, "dy": 30})).unwrap();
        let (_, y) = centre(&mut s, 1.0);
        assert!((y - 180.0).abs() < 1e-6, "{y}");
        // turning with the path: a bar 20 × 6, turned a quarter going up, is 6 wide
        let b = s.execute("anim.boundsAt", &json!({"id": dot, "t": 2.9})).unwrap();
        assert!((b["width"].as_f64().unwrap() - 6.0).abs() < 1e-6, "{b}");
        // the distance along takes expressions like any number
        s.execute("anim.setExpression", &json!({"ids": [dot], "prop": "along", "expr": "50"})).unwrap();
        let (x, _) = centre(&mut s, 2.5);
        assert!((x - 170.0).abs() < 1e-6, "{x}");
        // a path that moves with the object would be a circle
        s.execute("anim.parent", &json!({"ids": [path], "parent": dot})).unwrap();
        let other = rect(&mut s, 100.0);
        assert!(s.execute("anim.followPath", &json!({"ids": [dot], "path": path})).is_err());
        assert!(s.execute("anim.followPath", &json!({"ids": [other], "path": path})).is_ok());
        assert_eq!(s.execute("anim.followPath", &json!({"ids": [dot, other], "stop": true})).unwrap(), json!({"stopped": 2}));
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert!(l.get("follows").is_none(), "{l}");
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
    fn objects_placed_in_a_3d_scene_take_their_depth_and_labels_stand_upright() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
        let card = s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap();
        let label = s.execute("shape.rectangle", &json!({"x": 140, "y": 140, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(s.execute("object.place3d", &json!({"ids": [label], "z": 60, "face": true})).unwrap()["placed"], 1);
        s.execute("select.set", &json!({"ids": [card, label]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        s.execute(
            "effect.apply",
            &json!({"effect": "threeD.scene", "ids": [g], "params": {"rotateX": -50, "rotateY": 0, "rotateZ": 0, "perspective": 0}}),
        )
        .unwrap();
        // the scene's art: the label is drawn after the card (it is nearer) and stays a square (upright)
        let doc = s.doc().unwrap().doc.clone();
        let node = doc.node(splinx_doc::NodeId(g)).unwrap();
        let art = splinx_render::effects::three_d_art(node).expect("the scene art");
        let leaves: Vec<splinx_geom::Rect> = {
            let mut v = vec![];
            art.walk(&mut |n: &splinx_doc::Node| {
                if n.children().is_none()
                    && let Some(b) = n.geometric_bounds()
                {
                    v.push(b);
                }
            });
            v
        };
        let last = *leaves.last().unwrap();
        assert!((last.width() - 20.0).abs() < 0.5 && (last.height() - 20.0).abs() < 0.5, "upright and unturned: {last:?}");
        // its depth projected: 60 pt off the page under a 50° tilt moves it 60·sin 50° ≈ 46 pt on the page
        assert!(((last.center().y - 150.0).abs() - 60.0 * 50f64.to_radians().sin()).abs() < 0.5, "placed at its depth: {last:?}");
        // z animates like any number
        s.execute("anim.setKey", &json!({"ids": [label], "prop": "z", "t": 1, "value": 0})).unwrap();
        assert_eq!(s.execute("anim.valueAt", &json!({"id": label, "prop": "z", "t": 0})).unwrap(), json!(0.0));
        assert!(s.execute("object.place3d", &json!({"ids": [label]})).is_err());
        s.execute("object.place3d", &json!({"ids": [label], "remove": true})).unwrap();
        assert!(s.doc().unwrap().doc.node(splinx_doc::NodeId(label)).unwrap().place3d.is_none());
    }

    /// A label in a 3D scene is measured where the camera draws it: as the turn animates, its bounds follow the
    /// drawing (they used to stay at its page bounds at every time).
    #[test]
    fn bounds_at_of_a_scene_member_follow_the_camera() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
        let floor = s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 300, "height": 300})).unwrap()["id"].as_u64().unwrap();
        let label = s.execute("shape.rectangle", &json!({"x": 280, "y": 190, "width": 30, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.place3d", &json!({"ids": [label], "z": 40, "face": true})).unwrap();
        s.execute("select.set", &json!({"ids": [floor, label]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene", "ids": [g], "params": {"rotateZ": 0, "shadows": false}})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g], "prop": "effect:threeD.scene:/rotateZ", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g], "prop": "effect:threeD.scene:/rotateZ", "t": 2, "value": 90})).unwrap();
        let at = |s: &mut Session, t: f64| s.execute("anim.boundsAt", &json!({"id": label, "t": t})).unwrap();
        let (a, b) = (at(&mut s, 0.0), at(&mut s, 2.0));
        assert_eq!(a["scene"], json!(g));
        // upright: its own size at every turn
        for r in [&a, &b] {
            assert!((r["width"].as_f64().unwrap() - 30.0).abs() < 1e-6 && (r["height"].as_f64().unwrap() - 20.0).abs() < 1e-6, "{r}");
        }
        // a quarter turn about the floor's centre carries it from the right of the centre to the front or back of it
        let (ca, cb) = (a["center"].clone(), b["center"].clone());
        assert!(ca[0].as_f64().unwrap() > 270.0 && (cb[0].as_f64().unwrap() - 200.0).abs() < 1.0, "{ca} → {cb}");
        // 40 pt above the floor: drawn above the floor point it stands on
        assert!(ca[1].as_f64().unwrap() < 200.0 - 20.0, "{ca}");
        // the drawn art agrees
        let doc = s.doc().unwrap().doc.clone();
        let posed = doc.animation.as_deref().unwrap().frame(&doc, 2.0);
        let art = splinx_render::effects::three_d_art(posed.node(splinx_doc::NodeId(g)).unwrap()).unwrap();
        let mut drawn = None;
        art.walk(&mut |n: &splinx_doc::Node| {
            if n.id == splinx_doc::NodeId(label) {
                drawn = n.geometric_bounds();
            }
        });
        let d = drawn.unwrap();
        assert!((d.center().x - cb[0].as_f64().unwrap()).abs() < 1e-6 && (d.center().y - cb[1].as_f64().unwrap()).abs() < 1e-6, "{d:?} vs {cb}");
        // an object outside any scene keeps its page bounds
        let r = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        let o = s.execute("anim.boundsAt", &json!({"id": r, "t": 1})).unwrap();
        assert_eq!((o["center"].clone(), o.get("scene").is_none()), (json!([5.0, 5.0]), true));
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

    /// A bar anchored at its bottom grows up from its baseline; a needle anchored at its left end turns about it;
    /// a keyed anchor moves the pivot over time; removing it turns about the centre again.
    /// Moving the anchor of an object turned and scaled at t leaves it where it is drawn then: its x and y keys,
    /// or its drawing, take up the difference.
    #[test]
    fn moving_the_anchor_keeps_a_turned_object_still() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
        let bars: Vec<u64> = (0..2)
            .map(|k| {
                let id =
                    s.execute("shape.rectangle", &json!({"x": 50 + 120 * k, "y": 100, "width": 20, "height": 100})).unwrap()["id"].as_u64().unwrap();
                s.execute("anim.setKey", &json!({"ids": [id], "prop": "rotation", "t": 1, "value": 30})).unwrap();
                s.execute("anim.setKey", &json!({"ids": [id], "prop": "scale", "t": 1, "value": 1.5})).unwrap();
                id
            })
            .collect();
        // the second also has position keys
        s.execute("anim.setKey", &json!({"ids": [bars[1]], "prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [bars[1]], "prop": "x", "t": 2, "value": 40})).unwrap();
        for id in &bars {
            let before = s.execute("anim.boundsAt", &json!({"id": id, "t": 1})).unwrap();
            s.execute("object.anchor", &json!({"ids": [id], "at": "bottomLeft", "t": 1})).unwrap();
            let after = s.execute("anim.boundsAt", &json!({"id": id, "t": 1})).unwrap();
            for k in ["x", "y", "width", "height"] {
                assert!((before[k].as_f64().unwrap() - after[k].as_f64().unwrap()).abs() < 1e-6, "{id} {k}: {before} → {after}");
            }
        }
        // keep: false lets it move
        let before = s.execute("anim.boundsAt", &json!({"id": bars[0], "t": 1})).unwrap();
        s.execute("object.anchor", &json!({"ids": [bars[0]], "at": "top", "t": 1, "keep": false})).unwrap();
        let after = s.execute("anim.boundsAt", &json!({"id": bars[0], "t": 1})).unwrap();
        assert!((before["x"].as_f64().unwrap() - after["x"].as_f64().unwrap()).abs() > 1.0);
    }

    #[test]
    fn anchors_are_where_objects_turn_and_scale() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
        let bar = s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 20, "height": 100})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("object.anchor", &json!({"ids": [bar], "at": "bottom"})).unwrap();
        assert_eq!(r["anchor"], json!([0.0, 50.0]));
        s.execute("anim.setKey", &json!({"ids": [bar], "prop": "scaleY", "t": 0, "value": 0.5})).unwrap();
        let b = s.execute("anim.boundsAt", &json!({"id": bar, "t": 0})).unwrap();
        // half as tall, the bottom still at 200
        assert_eq!((b["y"].as_f64(), b["height"].as_f64()), (Some(150.0), Some(50.0)), "{b}");
        let needle = s.execute("shape.rectangle", &json!({"x": 100, "y": 250, "width": 100, "height": 2})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.anchor", &json!({"ids": [needle], "x": 100, "y": 251})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [needle], "prop": "rotation", "t": 0, "value": 90})).unwrap();
        let b = s.execute("anim.boundsAt", &json!({"id": needle, "t": 0})).unwrap();
        // turned a quarter counter-clockwise about its left end: now pointing up from (100, 251)
        let (x, y, h) = (b["x"].as_f64().unwrap(), b["y"].as_f64().unwrap(), b["height"].as_f64().unwrap());
        assert!((x - 99.0).abs() < 1e-6 && (y + h - 251.0).abs() < 1e-6 && (h - 100.0).abs() < 1e-6, "{b}");
        // the anchor keyed: at t = 1 it is back at the centre
        s.execute("anim.setKey", &json!({"ids": [needle], "prop": "anchorX", "t": 1, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [needle], "prop": "anchorY", "t": 1, "value": 0})).unwrap();
        let c = s.execute("anim.boundsAt", &json!({"id": needle, "t": 1})).unwrap()["center"].clone();
        assert_eq!(c, json!([150.0, 251.0]), "turned about its own centre");
        s.execute("object.anchor", &json!({"ids": [bar], "remove": true, "keep": false})).unwrap();
        let b = s.execute("anim.boundsAt", &json!({"id": bar, "t": 0})).unwrap();
        assert_eq!(b["y"].as_f64(), Some(125.0), "about the centre again");
        assert!(s.execute("object.anchor", &json!({"ids": [bar], "at": "middle"})).is_err());
        assert!(s.execute("object.anchor", &json!({"ids": [bar]})).is_err());
        // an undo step
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.node(splinx_doc::NodeId(bar)).unwrap().anchor, Some([0.0, 50.0]));
    }
}
