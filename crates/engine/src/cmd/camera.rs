//! `camera.frame`: a 3D scene's camera aimed and zoomed so that some of its members fill the view, keyed at a
//! time (a camera move from one framing to the next) or set at once.
//!
//! A scene (a group with `threeD.scene`) turns about its target (`targetX/Y/Z`), shows it at its view point
//! (`viewX/Y`) and enlarges it by `zoom` (%). The frame is the artboard the scene stands on: framing picks the
//! target in the middle of the chosen members' 3D bounds, shows it at the artboard's centre, and takes the zoom that
//! makes their drawing, at the scene's camera turn then, as large as fits in the artboard, less a margin. Keyed at several times, the camera glides from one framing to the
//! next, each number eased like any other key.

use serde_json::{Value, json};
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop, Tied};
use splinx_doc::{Document, NodeId};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "camera.frame",
            "Frame with Camera",
            ["Object"],
            None,
            "{ids?: the scene's members (or groups of them) to show (the selection), scene?: the scene's id (default: the scene holding the first of ids), t?: s | {at: a marker or narration word, n?: which one (1), offset?: s (0)} (key the camera there, tied to the marker so the key moves with it when the narration is re-voiced; without t the camera is set), margin?: share of the view left free on each side (0.08), ease?: the keys' ease (smooth), area?: [x, y, width, height] (the page area to fill instead of the artboard: a panel, an inset)} aim and zoom a 3D scene's camera (threeD.scene targetX/Y/Z, zoom, viewX/Y) so that ids fill the artboard the scene stands on (or area), centred, at the scene's turn at t; keyed at several times the camera moves from one framing to the next → {scene, target: [x, y, z], zoom: %, view: [x, y], t}",
            has_doc,
            frame
        ),
        cmd!(
            "camera.focus",
            "Focus Camera",
            ["Object"],
            None,
            "{ids?: members to keep sharp (the selection), scene?: the scene's id (default: the scene holding the first of ids), aperture?: pt (how far what lies one scene size off the focus spreads; 0 turns depth of field off; unset: the scene's, else 20), t?: s | {at, n?, offset?} (key the focus there, tied to a marker as camera.frame's t; without t it is set), ease?: (smooth)} depth of field on a 3D scene (vector or ray traced): its focus set to the depth of ids, so they stay sharp and what lies in front of or behind them blurs with distance; keyed at several times the focus pulls from one to the next → {scene, focus, aperture, t}",
            has_doc,
            focus
        ),
    ]
}

fn focus(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "camera.focus";
    const ALLOWED: [&str; 5] = ["ids", "scene", "aperture", "t", "ease"];
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !ALLOWED.contains(&k.as_str()))) {
        return Err(bad(C, format!("unknown parameter {k} ({})", ALLOWED.join(", "))));
    }
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        None => s.doc()?.selection.objects.to_vec(),
    };
    if ids.is_empty() {
        return Err(bad(C, "ids: the members to keep sharp (or select them)"));
    }
    let (t, cue) = match p.get("t") {
        None | Some(Value::Null) => (None, None),
        Some(v) => {
            let (t, cue) = super::anim_markers::time_param(s, C, "t", v)?;
            (Some(t), cue)
        }
    };
    let ease = match p.get("ease").and_then(Value::as_str) {
        None => Ease::Smooth,
        Some(e) => Ease::parse(e).ok_or_else(|| bad(C, format!("ease {e:?}: linear, smooth, in, out, hold or cubic-bezier(…)")))?,
    };
    let aperture = match p.get("aperture") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|a| (0.0..=1000.0).contains(a)).ok_or_else(|| bad(C, "aperture: 0–1000 pt"))?),
    };
    let rest = s.doc()?.doc.clone();
    let scene = match p.get("scene").and_then(Value::as_u64) {
        Some(id) => NodeId(id),
        None => scene_of(&rest, ids[0]).ok_or_else(|| bad(C, "the first of ids isn't in a 3D scene (a group with threeD.scene): pass scene"))?,
    };
    let rest_node = rest.node(scene).ok_or_else(|| bad(C, "no such scene"))?;
    let rest_params = scene_params(rest_node).ok_or_else(|| bad(C, format!("object {} has no threeD.scene effect", scene.0)))?;
    // the depth as the scene stands at t (its turn and members may be animated)
    let posed = match (t, rest.animation.as_deref()) {
        (Some(t), Some(a)) => a.frame(&rest, a.time(t)),
        _ => (*rest).clone(),
    };
    let node = posed.node(scene).ok_or_else(|| bad(C, "no such scene"))?;
    let params = scene_params(node).unwrap_or_else(|| rest_params.clone());
    let depth = splinx_render::effects::member_depth(node, &params, &ids).ok_or_else(|| bad(C, "none of ids is a member of the scene"))?;
    let aperture = aperture.unwrap_or_else(|| rest_params.get("aperture").and_then(Value::as_f64).filter(|a| *a > 0.0).unwrap_or(20.0));
    s.edit("Focus Camera", |d, _| {
        let n = d.node_mut(scene).ok_or_else(|| bad(C, "no such scene"))?;
        let fx = n
            .appearance
            .effects
            .iter_mut()
            .rev()
            .find(|e| e.visible && e.id == splinx_render::effects::THREE_D_SCENE)
            .ok_or_else(|| bad(C, "no scene effect"))?;
        if !fx.params.is_object() {
            fx.params = json!({});
        }
        let o = fx.params.as_object_mut().ok_or_else(|| bad(C, "the scene's parameters aren't an object"))?;
        o.insert("aperture".into(), json!(aperture));
        if t.is_none() || !o.contains_key("focus") {
            o.insert("focus".into(), json!(depth));
        }
        if let Some(t) = t {
            let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            let prop = Prop::Effect { effect: splinx_render::effects::THREE_D_SCENE.to_string(), param: "/focus".into() };
            a.track_mut(scene, &prop).set(t, AnimValue::Number(depth), Some(ease));
            a.duration = a.duration.max(t);
            keep_tie(a, scene, prop, t, &cue);
        }
        Ok(())
    })?;
    Ok(json!({"scene": scene.0, "focus": depth, "aperture": aperture, "t": t}))
}

/// The key of `prop` just set at `t`: tied to `cue`'s marker, or let go of the marker it was tied to.
fn keep_tie(a: &mut Animation, scene: NodeId, prop: Prop, t: f64, cue: &Option<splinx_doc::mix::Cue>) {
    let what = Tied::Key(prop);
    match cue {
        Some(c) => a.tie(scene, what, t, c.clone()),
        None => a.ties.retain(|x| !(x.node == scene && x.what == what && (x.t - t).abs() < 1e-4)),
    }
}

/// The scene holding `id` (it, or the nearest group above it with a scene effect).
pub(super) fn scene_of(doc: &Document, id: NodeId) -> Option<NodeId> {
    let mut at = Some(id);
    while let Some(i) = at {
        let n = doc.node(i)?;
        if n.appearance.effects.iter().any(|e| e.visible && e.id == splinx_render::effects::THREE_D_SCENE) {
            return Some(i);
        }
        at = doc.parent_of(i);
    }
    None
}

fn scene_params(n: &splinx_doc::Node) -> Option<Value> {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == splinx_render::effects::THREE_D_SCENE)?;
    Some(splinx_render::effects::merged_params(&fx.id, &fx.params))
}

const KEYS: [&str; 4] = ["targetX", "targetY", "targetZ", "zoom"];

fn frame(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "camera.frame";
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        None => s.doc()?.selection.objects.to_vec(),
    };
    if ids.is_empty() {
        return Err(bad(C, "ids: the members to show (or select them)"));
    }
    let margin = p.get("margin").and_then(Value::as_f64).unwrap_or(0.08);
    if !(0.0..0.45).contains(&margin) {
        return Err(bad(C, "margin: 0 to 0.45 of the view on each side"));
    }
    let (t, cue) = match p.get("t") {
        None | Some(Value::Null) => (None, None),
        Some(v) => {
            let (t, cue) = super::anim_markers::time_param(s, C, "t", v)?;
            (Some(t), cue)
        }
    };
    let ease = match p.get("ease").and_then(Value::as_str) {
        None => Ease::Smooth,
        Some(e) => Ease::parse(e).ok_or_else(|| bad(C, format!("ease {e:?}: linear, smooth, in, out, hold or cubic-bezier(…)")))?,
    };
    let rest = s.doc()?.doc.clone();
    let scene = match p.get("scene").and_then(Value::as_u64) {
        Some(id) => NodeId(id),
        None => scene_of(&rest, ids[0]).ok_or_else(|| bad(C, "the first of ids isn't in a 3D scene (a group with threeD.scene): pass scene"))?,
    };
    let rest_node = rest.node(scene).ok_or_else(|| bad(C, "no such scene"))?;
    let rest_params = scene_params(rest_node).ok_or_else(|| bad(C, format!("object {} has no threeD.scene effect", scene.0)))?;
    // the scene as it is at t (its turn and members may be animated)
    let posed = match (t, rest.animation.as_deref()) {
        (Some(t), Some(a)) => a.frame(&rest, a.time(t)),
        _ => (*rest).clone(),
    };
    let node = posed.node(scene).ok_or_else(|| bad(C, "no such scene"))?;
    let params = scene_params(node).unwrap_or_else(|| rest_params.clone());
    // the frame is the artboard the scene stands on (where its drawing's centre is), else the first
    let drawn = splinx_render::effects::three_d_art(node).and_then(|a| a.geometric_bounds());
    let boards = &posed.artboards;
    let board = match p.get("area").and_then(Value::as_array) {
        Some(a) => {
            let v: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
            match v[..] {
                [x, y, w, h] if w > 0.0 && h > 0.0 => Some([x, y, x + w, y + h]),
                _ => return Err(bad(C, "area: [x, y, width, height] in points")),
            }
        }
        None => drawn
            .and_then(|b| boards.iter().find(|ab| ab.rect.contains(b.center())))
            .or_else(|| boards.first())
            .map(|ab| [ab.rect.x0, ab.rect.y0, ab.rect.x1, ab.rect.y1]),
    };
    let lens = splinx_render::effects::scene_fit(node, &params, &ids, margin, board).ok_or_else(|| bad(C, "none of ids is a member of the scene"))?;
    // the numbers the scene draws with now, so writing them changes nothing until the new ones take over
    let now = splinx_render::effects::scene_lens(rest_node, &rest_params).ok_or_else(|| bad(C, "the scene is empty"))?;
    let values = [lens.target[0], lens.target[1], lens.target[2], lens.zoom * 100.0];
    s.edit("Frame with Camera", |d, _| {
        let n = d.node_mut(scene).ok_or_else(|| bad(C, "no such scene"))?;
        let fx = n
            .appearance
            .effects
            .iter_mut()
            .rev()
            .find(|e| e.visible && e.id == splinx_render::effects::THREE_D_SCENE)
            .ok_or_else(|| bad(C, "no scene effect"))?;
        if !fx.params.is_object() {
            fx.params = json!({});
        }
        let o = fx.params.as_object_mut().ok_or_else(|| bad(C, "the scene's parameters aren't an object"))?;
        let rest_values = [now.target[0], now.target[1], now.target[2], now.zoom * 100.0];
        // the view point: the frame's centre, where every framing shows its target
        o.insert("viewX".into(), json!(lens.view[0]));
        o.insert("viewY".into(), json!(lens.view[1]));
        for (k, v) in KEYS.iter().zip(if t.is_some() { rest_values } else { values }) {
            if t.is_none() || !o.contains_key(*k) {
                o.insert((*k).into(), json!(v));
            }
        }
        if let Some(t) = t {
            let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            for (k, v) in KEYS.iter().zip(values) {
                let prop = Prop::Effect { effect: splinx_render::effects::THREE_D_SCENE.to_string(), param: format!("/{k}") };
                a.track_mut(scene, &prop).set(t, AnimValue::Number(v), Some(ease));
                keep_tie(a, scene, prop, t, &cue);
            }
            a.duration = a.duration.max(t);
        }
        Ok(())
    })?;
    Ok(json!({"scene": scene.0, "target": lens.target, "zoom": values[3], "view": lens.view, "t": t}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::NodeId;

    use crate::Session;

    /// A face-on scene of a tall card (20…60 × 20…220) and a small square (200…240 × 100…140): the members
    /// span 220 × 200 pt about (130, 120).
    fn scene() -> (Session, u64, u64) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
        let tall = s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 40, "height": 200})).unwrap()["id"].as_u64().unwrap();
        let square = s.execute("shape.rectangle", &json!({"x": 200, "y": 100, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [tall, square]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene", "ids": [g], "params": {"rotateX": 0, "rotateY": 0, "rotateZ": 0}})).unwrap();
        (s, g, square)
    }

    /// The drawn leaves of the scene at `t`.
    fn leaves(s: &Session, g: u64, t: f64) -> Vec<splinx_geom::Rect> {
        let rest = s.doc().unwrap().doc.clone();
        let doc = rest.animation.as_deref().map_or_else(|| (*rest).clone(), |a| a.frame(&rest, t));
        let art = splinx_render::effects::three_d_art(doc.node(NodeId(g)).unwrap()).unwrap();
        let mut v = vec![];
        art.walk(&mut |n: &splinx_doc::Node| {
            if n.children().is_none()
                && let Some(b) = n.geometric_bounds()
            {
                v.push(b);
            }
        });
        v
    }

    /// The union of the drawn leaves.
    fn drawn(v: &[splinx_geom::Rect]) -> splinx_geom::Rect {
        v.iter().copied().reduce(|a, b| a.union(b)).unwrap()
    }

    #[test]
    fn camera_keys_tied_to_a_word_move_with_it() {
        use splinx_doc::animation::Prop;
        let (mut s, g, square) = scene();
        s.execute("anim.marker.set", &json!({"name": "look", "t": 2})).unwrap();
        s.execute("camera.frame", &json!({"ids": [g], "t": 0, "margin": 0})).unwrap();
        let r = s.execute("camera.frame", &json!({"ids": [square], "t": {"at": "look", "offset": 0.5}, "margin": 0})).unwrap();
        assert_eq!(r["t"], json!(2.5));
        let zoom_key_times = |s: &Session| {
            let a = s.doc().unwrap().doc.animation.as_deref().cloned().unwrap();
            let prop = Prop::Effect { effect: splinx_render::effects::THREE_D_SCENE.into(), param: "/zoom".into() };
            a.track(NodeId(g), &prop).unwrap().keys.iter().map(|k| k.t).collect::<Vec<_>>()
        };
        assert_eq!(zoom_key_times(&s), vec![0.0, 2.5]);
        s.execute("anim.marker.set", &json!({"name": "look", "t": 4})).unwrap();
        assert_eq!(zoom_key_times(&s), vec![0.0, 4.5], "the framing moves with its word; the fixed one stays");
        s.execute("camera.focus", &json!({"ids": [square], "t": {"at": "look"}})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "look", "t": 3})).unwrap();
        let a = s.doc().unwrap().doc.animation.as_deref().cloned().unwrap();
        let focus = Prop::Effect { effect: splinx_render::effects::THREE_D_SCENE.into(), param: "/focus".into() };
        assert_eq!(a.track(NodeId(g), &focus).unwrap().keys.iter().map(|k| k.t).collect::<Vec<_>>(), vec![3.0]);
        assert_eq!(zoom_key_times(&s), vec![0.0, 3.5]);
    }

    #[test]
    fn framing_one_member_fills_the_artboard_with_it() {
        let (mut s, g, square) = scene();
        let r = s.execute("camera.frame", &json!({"ids": [square], "margin": 0})).unwrap();
        assert_eq!(r["scene"], json!(g));
        assert_eq!(r["target"], json!([220.0, 120.0, 0.0]));
        assert_eq!(r["view"], json!([150.0, 150.0]));
        // the 300 × 300 artboard over the 40 pt square: 7.5×
        assert!((r["zoom"].as_f64().unwrap() - 750.0).abs() < 1e-6, "{r}");
        let after = leaves(&s, g, 0.0);
        let big = after.iter().find(|b| (b.width() - 300.0).abs() < 1.0 && (b.height() - 300.0).abs() < 1.0).expect("the square drawn 300 pt across");
        assert!((big.center().x - 150.0).abs() < 1e-6 && (big.center().y - 150.0).abs() < 1e-6, "at the artboard's centre: {big:?}");
        // the whole scene: 220 × 200 pt, 300 / 220 across, centred on the artboard
        let r = s.execute("camera.frame", &json!({"ids": [g], "margin": 0})).unwrap();
        assert!((r["zoom"].as_f64().unwrap() - 100.0 * 300.0 / 220.0).abs() < 1e-6, "{r}");
        let all = drawn(&leaves(&s, g, 0.0));
        assert!((all.width() - 300.0).abs() < 1e-6 && (all.center().x - 150.0).abs() < 1e-6 && (all.center().y - 150.0).abs() < 1e-6, "{all:?}");
    }

    #[test]
    fn keyed_framings_move_the_camera_from_one_to_the_next() {
        let (mut s, g, square) = scene();
        s.execute("camera.frame", &json!({"ids": [g], "t": 0, "margin": 0})).unwrap();
        s.execute("camera.frame", &json!({"ids": [square], "t": 2, "margin": 0})).unwrap();
        let list = s.execute("anim.list", &json!({"ids": [g]})).unwrap();
        let tracks = list["tracks"].as_array().unwrap();
        for k in ["targetX", "targetY", "targetZ", "zoom"] {
            assert!(tracks.iter().any(|t| t["prop"].as_str().is_some_and(|p| p.ends_with(k))), "{k} keyed: {list}");
        }
        // the square's drawn width (the leaf as tall as it is wide)
        let width =
            |s: &Session, t: f64| leaves(s, g, t).iter().filter(|b| (b.width() - b.height()).abs() < 1e-6).map(|b| b.width()).fold(0.0f64, f64::max);
        let (w0, w1, w2) = (width(&s, 0.0), width(&s, 1.0), width(&s, 2.0));
        assert!((w0 - 40.0 * 300.0 / 220.0).abs() < 1e-6 && (w2 - 300.0).abs() < 1.0 && w0 < w1 && w1 < w2, "{w0} {w1} {w2}");
        // a panel instead of the artboard: the square fills 100 × 50 pt at its centre
        let r = s.execute("camera.frame", &json!({"ids": [square], "margin": 0, "area": [0, 0, 100, 50]})).unwrap();
        assert_eq!((r["view"].clone(), r["zoom"].as_f64()), (json!([50.0, 25.0]), Some(125.0)));
        assert!(s.execute("camera.frame", &json!({"ids": [square], "area": [0, 0, 0, 10]})).is_err());
        assert!(s.execute("camera.frame", &json!({"ids": [999]})).is_err());
        assert!(s.execute("camera.frame", &json!({"ids": [square], "margin": 0.6})).is_err());
    }

    /// camera.focus puts the focus at a member's depth: that member renders sharp, a member 100 pt nearer blurs; keyed at
    /// two times the focus pulls from one to the other.
    #[test]
    fn focus_follows_a_member_and_pulls_between_keys() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let far = s.execute("shape.rectangle", &json!({"x": 40, "y": 60, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
        let near = s.execute("shape.rectangle", &json!({"x": 180, "y": 60, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.place3d", &json!({"ids": [far], "z": -50, "face": true})).unwrap();
        s.execute("object.place3d", &json!({"ids": [near], "z": 50, "face": true})).unwrap();
        s.execute("object.group", &json!({"ids": [far, near]})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene", "params": {"rotateX": 0, "rotateY": 0, "rotateZ": 0}})).unwrap();
        assert!(s.execute("camera.focus", &json!({"ids": [near], "blur": 3})).is_err(), "unknown parameter");
        let r = s.execute("camera.focus", &json!({"ids": [near], "aperture": 40})).unwrap();
        assert!((r["focus"].as_f64().unwrap() - 50.0).abs() < 1e-6, "{r}");
        s.execute("camera.focus", &json!({"ids": [far], "t": 0})).unwrap();
        s.execute("camera.focus", &json!({"ids": [near], "t": 1})).unwrap();
        let scene = r["scene"].as_u64().unwrap();
        let v = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": scene, "prop": "effect:threeD.scene:focus", "t": t})).unwrap();
        let (a, b) = (v(&mut s, 0.0), v(&mut s, 1.0));
        assert!(a.to_string().contains("-50") && b.to_string().contains("50"), "{a} {b}");
    }
}
