//! `threeD.addLine`: a line in space ([`splinx_render::effects::THREE_D_LINE`]) through scene points or members of a 3D
//! scene, at different heights. A point given as a member follows it: each of its numbers is an expression reading
//! the member's move (`prop(id, "x")`, `"y"`, `"z"`), so the line stays joined to points that move.

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::animation::{Animation, Prop};
use splinx_doc::{Appearance, Effect, Node, NodeId};
use splinx_geom::{PathData, Point, SubPath};
use splinx_render::effects;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "threeD.addLine",
        "Add Line in Space",
        [],
        None,
        "{points: [[x, y, z] | a member's id, …] (two or more: scene points, x and y on the page and z off it, or members of the scene, the line going through where each is in space), scene?: the scene's id (default: the scene holding the first member given; none: a line outside any scene), follow?: bool (true: each point given as a member follows it as it moves, by expressions on the line's points), color?: (#000000), width?: pt (1), dash?: [pt, …]} an open path with the effect threeD.line, added on top of the scene's members: projected through its camera point by point and drawn among them by depth, keeping its stroke width on the page (one undo step) → {id, points}",
        has_doc,
        add_line
    )]
}

/// Where a point of the line comes from: a fixed scene point, or a member (its id, where it is now).
enum Source {
    Fixed([f64; 3]),
    Member(NodeId),
}

fn sources(p: &Value) -> Result<Vec<Source>> {
    const C: &str = "threeD.addLine";
    let pts = p.get("points").and_then(Value::as_array).ok_or_else(|| bad(C, "points: [[x, y, z] or a member's id, …]"))?;
    if pts.len() < 2 || pts.len() > effects::THREE_D_LINE_MAX_POINTS {
        return Err(bad(C, format!("points: 2 to {} of them", effects::THREE_D_LINE_MAX_POINTS)));
    }
    pts.iter()
        .map(|q| match q {
            Value::Number(_) => q.as_u64().map(|id| Source::Member(NodeId(id))).ok_or_else(|| bad(C, "a member is given by its id")),
            Value::Array(a) => {
                let v: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite() && v.abs() < 1e7).collect();
                match v[..] {
                    [x, y, z] if a.len() == 3 => Ok(Source::Fixed([x, y, z])),
                    _ => Err(bad(C, "a scene point is [x, y, z], three finite numbers")),
                }
            }
            _ => Err(bad(C, "points: [[x, y, z] or a member's id, …]")),
        })
        .collect()
}

fn add_line(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.addLine";
    let src = sources(p)?;
    let follow = p.get("follow").and_then(Value::as_bool).unwrap_or(true);
    let width = match p.get("width") {
        None | Some(Value::Null) => 1.0,
        Some(v) => v.as_f64().filter(|w| (0.0..=1000.0).contains(w)).ok_or_else(|| bad(C, "width: 0–1000 pt"))?,
    };
    let color = match p.get("color") {
        None | Some(Value::Null) => Color::BLACK,
        Some(v) => color_value(v).ok_or_else(|| bad(C, "unknown color"))?,
    };
    let dash: Option<Vec<f64>> = match p.get("dash") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_array()
                .map(|a| a.iter().filter_map(Value::as_f64).filter(|d| d.is_finite() && (0.0..=1e4).contains(d)).take(16).collect::<Vec<f64>>())
                .filter(|d| !d.is_empty())
                .ok_or_else(|| bad(C, "dash: [pt, …]"))?,
        ),
    };
    let doc = s.doc()?.doc.clone();
    let first_member = src.iter().find_map(|q| match q {
        Source::Member(id) => Some(*id),
        Source::Fixed(_) => None,
    });
    let scene = match p.get("scene") {
        None | Some(Value::Null) => match first_member {
            Some(id) => {
                Some(super::camera::scene_of(&doc, id).ok_or_else(|| bad(C, format!("{} isn't in a 3D scene (a group with threeD.scene)", id.0)))?)
            }
            None => None,
        },
        Some(v) => {
            let id = NodeId(v.as_u64().ok_or_else(|| bad(C, "scene: the scene's id"))?);
            let n = doc.node(id).ok_or(EngineError::NoNode(id))?;
            if !n.appearance.effects.iter().any(|e| e.visible && e.id == effects::THREE_D_SCENE) {
                return Err(bad(C, format!("{} isn't a 3D scene (a group with threeD.scene)", id.0)));
            }
            Some(id)
        }
    };
    // each point now, and for a member its rest place less its depth (what its move is added to)
    let scene_node = scene.and_then(|id| doc.node(id));
    let mut points: Vec<[f64; 3]> = vec![];
    let mut follows: Vec<(usize, NodeId, [f64; 3])> = vec![];
    for (k, q) in src.iter().enumerate() {
        match q {
            Source::Fixed(v) => points.push(*v),
            Source::Member(id) => {
                let at = scene_node
                    .and_then(|n| effects::scene_member_point(n, *id))
                    .ok_or_else(|| bad(C, format!("{} isn't a member of the scene", id.0)))?;
                let z = doc.node(*id).and_then(|n| n.place3d).map_or(0.0, |p| p.z);
                points.push(at);
                follows.push((k, *id, [at[0], at[1], at[2] - z]));
            }
        }
    }
    let parent = match scene {
        Some(id) => Some(id),
        None => s.doc()?.insertion_parent(),
    };
    let flat: Vec<Point> = points.iter().map(|q| Point::new(q[0], q[1])).collect();
    let id = s.edit("Add Line in Space", |d, sel| {
        let id = d.alloc_id();
        let mut n = Node::path(id, PathData::single(SubPath::polyline(&flat, false)), Appearance::basic(Paint::None, Paint::solid(color), width));
        if let (Some(dash), Some(st)) = (&dash, n.appearance.stroke_mut()) {
            st.dash = Some(splinx_doc::Dash { pattern: dash.clone(), ..Default::default() });
        }
        n.appearance.effects.push(Effect { id: effects::THREE_D_LINE.into(), params: json!({"points": points}), visible: true });
        d.insert(parent, usize::MAX, n)?;
        if follow && !follows.is_empty() {
            let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            for (k, member, rest) in &follows {
                for (axis, prop) in ["x", "y", "z"].iter().enumerate() {
                    let src = format!("{} + prop({}, \"{prop}\")", num(rest[axis]), member.0);
                    let track = Prop::Effect { effect: effects::THREE_D_LINE.into(), param: format!("/points/{k}/{axis}") };
                    a.track_mut(id, &track).expr = Some(src);
                }
            }
        }
        sel.set([id]);
        Ok(id)
    })?;
    Ok(json!({"id": id.0, "points": points}))
}

/// A number written into an expression: short, and never in exponent form.
fn num(v: f64) -> String {
    let r = (v * 1e4).round() / 1e4;
    if r == r.trunc() { format!("{r:.0}") } else { format!("{r}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene holding two dots at different heights, the second moving right over 2 s.
    fn scene() -> (Session, u64, u64, u64) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id = |r: Value| r["id"].as_u64().unwrap();
        let a = id(s.execute("shape.ellipse", &json!({"x": 90, "y": 90, "width": 20, "height": 20})).unwrap());
        let b = id(s.execute("shape.ellipse", &json!({"x": 290, "y": 190, "width": 20, "height": 20})).unwrap());
        s.execute("object.place3d", &json!({"ids": [a], "z": 40, "face": true})).unwrap();
        s.execute("object.place3d", &json!({"ids": [b], "z": -20, "face": true})).unwrap();
        s.execute("select.set", &json!({"ids": [a, b]})).unwrap();
        let g = id(s.execute("object.group", &json!({})).unwrap());
        s.execute("effect.apply", &json!({"effect": "threeD.scene", "ids": [g], "params": {"rotateX": 50, "rotateZ": 20}})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [b], "prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [b], "prop": "x", "t": 2, "value": 60})).unwrap();
        (s, g, a, b)
    }

    #[test]
    fn a_line_joins_members_at_different_heights_and_follows_them() {
        let (mut s, g, a, b) = scene();
        let r = s.execute("threeD.addLine", &json!({"points": [a, b], "width": 2, "color": "#3b5bdb"})).unwrap();
        assert_eq!(r["points"], json!([[100.0, 100.0, 40.0], [300.0, 200.0, -20.0]]));
        let line = NodeId(r["id"].as_u64().unwrap());
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.parent_of(line), Some(NodeId(g)), "a member of the scene");
        // at 2 s the second point has moved 60 pt with its member
        let anim = d.animation.as_deref().unwrap();
        let posed = anim.frame(&d, 2.0);
        let fx = posed.node(line).unwrap().appearance.effects.iter().find(|e| e.id == effects::THREE_D_LINE).unwrap().clone();
        assert_eq!(fx.params["points"][1], json!([360.0, 200.0, -20.0]));
        assert_eq!(fx.params["points"][0], json!([100.0, 100.0, 40.0]));
        // drawn by the scene: projected, its stroke as wide on the page as set
        let art = effects::three_d_art(posed.node(NodeId(g)).unwrap()).unwrap();
        let mut found = None;
        art.walk(&mut |n: &Node| {
            if n.id == line {
                found = Some(n.clone());
            }
        });
        let drawn = found.expect("the line is drawn");
        assert!(drawn.appearance.effects.is_empty());
        assert_eq!(drawn.appearance.stroke().unwrap().width, 2.0);
    }

    #[test]
    fn fixed_points_and_bad_input() {
        let (mut s, g, a, _) = scene();
        let r = s.execute("threeD.addLine", &json!({"points": [[10, 10, 0], a], "follow": false})).unwrap();
        let line = NodeId(r["id"].as_u64().unwrap());
        let d = s.doc().unwrap().doc.clone();
        assert!(d.animation.as_deref().unwrap().tracks.iter().all(|t| t.node != line), "not following");
        let r = s.execute("threeD.addLine", &json!({"points": [[10, 10, 0], [20, 20, 30]], "scene": g})).unwrap();
        assert_eq!(s.doc().unwrap().doc.parent_of(NodeId(r["id"].as_u64().unwrap())), Some(NodeId(g)));
        for bad in
            [json!({"points": [[1, 2, 3]]}), json!({"points": [[1, 2], [3, 4, 5]]}), json!({"points": [[1, 2, 3], 999]}), json!({"points": "x"})]
        {
            assert!(s.execute("threeD.addLine", &bad).is_err(), "{bad}");
        }
        // outside a scene: the flat polyline through x and y
        let r = s.execute("threeD.addLine", &json!({"points": [[10, 10, 0], [50, 30, 99]]})).unwrap();
        let n = s.doc().unwrap().doc.node(NodeId(r["id"].as_u64().unwrap())).unwrap().clone();
        assert_eq!(n.geometric_bounds().map(|b| (b.width(), b.height())), Some((40.0, 20.0)));
    }
}
