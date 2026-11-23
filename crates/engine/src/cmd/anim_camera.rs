//! The document camera (`anim.camera.*`): a frame on the page that rendered frames and exports look through.
//!
//! The camera is a guide object the size of the artboard (never rendered), keyed like any object: moved with `x`
//! and `y`, framing less with `scale` (0.5 zooms in twice), turned with `rotation`. Every frame shows what the frame
//! covers, filling the artboard ([`splinx_doc::animation::Animation::through_camera`]). Objects can stand behind
//! or in front of the page (a depth, for parallax) or be attached to the camera (titles, captions). The commands
//! here set it up and key it in the terms people think in: where the frame's centre is, and how far it zooms.

use serde_json::{Value, json};
use splinx_color::Paint;
use splinx_doc::animation::{AnimValue, CameraRig, Ease, Prop, Track};
use splinx_doc::{Appearance, NodeId, NodeKind};
use splinx_geom::{FillRule, Rect};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.camera.add",
            "Add Document Camera",
            [],
            None,
            "{artboard?: index (0)} a document camera: a guide frame the size of the artboard (shown while editing, never rendered) that rendered frames and exports look through; key it with anim.camera.key or like any object (x, y, scale 0.5 = zoom 2, rotation); the existing one when there is one (one undo step) → {id, rest: [x0, y0, x1, y1]}",
            has_doc,
            add
        ),
        cmd!(
            "anim.camera.key",
            "Key Document Camera",
            [],
            None,
            "{t: s, x?, y?: pt (the page point at the frame's centre; default: where it is at t), zoom?: (1: the artboard as it is; 2: twice as close), rotation?: deg, ease?} key the document camera at t (made first when there is none); several keys make a camera move (one undo step) → {t, center: [x, y], zoom, rotation}",
            has_doc,
            key
        ),
        cmd!(
            "anim.camera.fit",
            "Frame Objects with Camera",
            [],
            None,
            "{ids?: [id] (the selection), t: s, margin?: share of the frame left round them (0.08), ease?} key the document camera at t so the objects (as they are then) fill its frame, centred: zoom = min((1 − 2m)·W/w, (1 − 2m)·H/h) for the artboard W × H and their bounds w × h (one undo step) → {t, center, zoom}",
            has_doc,
            fit
        ),
        cmd!(
            "anim.camera.depth",
            "Camera Depth",
            [],
            None,
            "{ids?: [id] (the selection), depth: pt behind the page (positive; negative: in front), or attached: bool} place objects (a group with everything in it) for the document camera: behind the page they move and grow less as the camera moves and zooms (parallax: by 1000 / (1000 + depth) at zoom 1), in front more; attached ones ignore the camera (titles, captions) (one undo step) → {set}",
            has_doc,
            depth
        ),
        cmd!(
            "anim.camera.remove",
            "Remove Document Camera",
            [],
            None,
            "{} remove the document camera and its frame object: frames show the artboard as drawn again (one undo step) → {removed}",
            has_doc,
            remove
        ),
        cmd!(
            query "anim.camera.at",
            "Document Camera At",
            [],
            None,
            "{t: s} the document camera at t → {center: [x, y], zoom, rotation, frame: [[x, y] ×4] (what it shows, corners clockwise from the top left)} or null without a camera",
            has_doc,
            at
        ),
    ]
}

fn rig_of(s: &Session) -> Option<CameraRig> {
    s.doc().ok()?.doc.animation.as_deref()?.camera.clone().filter(|r| s.doc().ok().is_some_and(|st| st.doc.node(r.node).is_some()))
}

/// The camera, made first when there is none.
fn ensure(s: &mut Session, artboard: usize) -> Result<CameraRig> {
    if let Some(r) = rig_of(s) {
        return Ok(r);
    }
    const C: &str = "anim.camera.add";
    let rect = s.doc()?.doc.artboards.get(artboard).map(|a| a.rect).ok_or_else(|| bad(C, format!("no artboard {artboard}")))?;
    // the frame and the rig: one undo step
    let opened = s.begin_transaction("Add Document Camera");
    let made = (|| -> Result<CameraRig> {
        let frame = splinx_geom::shapes::rectangle(rect);
        let kind = NodeKind::Path { path: frame, rule: FillRule::NonZero, live: None, clipping: false, guide: true };
        let r = super::create::add_node(s, "Add Document Camera", kind, Appearance::basic(Paint::None, Paint::None, 0.0), Some("Camera".into()))?;
        let id = r["id"].as_u64().map(NodeId).ok_or_else(|| bad(C, "the camera wasn't made"))?;
        let rig = CameraRig { node: id, rest: [rect.x0, rect.y0, rect.x1, rect.y1], depths: vec![], attached: vec![] };
        let keep = rig.clone();
        s.edit("Add Document Camera", |d, _| {
            d.animation.get_or_insert_with(Default::default).camera = Some(keep);
            Ok(())
        })?;
        Ok(rig)
    })();
    if opened {
        if made.is_ok() { s.end_transaction() } else { s.rollback_transaction() }
    }
    made
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    let r = ensure(s, p.get("artboard").and_then(Value::as_u64).unwrap_or(0) as usize)?;
    Ok(json!({"id": r.node.0, "rest": r.rest}))
}

/// Key the camera at `t`: centre `c`, zoom `z`, turn `turn` (one undo step).
fn write_key(s: &mut Session, rig: &CameraRig, t: f64, c: (f64, f64), z: f64, turn: f64, ease: Option<Ease>) -> Result<Value> {
    let mid = ((rig.rest[0] + rig.rest[2]) / 2.0, (rig.rest[1] + rig.rest[3]) / 2.0);
    let node = rig.node;
    s.edit("Key Document Camera", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for (prop, v) in [(Prop::X, c.0 - mid.0), (Prop::Y, c.1 - mid.1), (Prop::Scale, 1.0 / z), (Prop::Rotation, turn)] {
            let j = match a.tracks.iter().position(|tr| tr.node == node && tr.prop == prop) {
                Some(j) => j,
                None => {
                    a.tracks.push(Track { node, prop: prop.clone(), keys: vec![], expr: None, morph: None });
                    a.tracks.len() - 1
                }
            };
            a.tracks[j].set(t, AnimValue::Number(v), ease);
        }
        a.duration = a.duration.max(t).min(600.0);
        Ok(())
    })?;
    Ok(json!({"t": t, "center": [c.0, c.1], "zoom": z, "rotation": turn}))
}

fn ease_param(c: &str, p: &Value) -> Result<Option<Ease>> {
    match p.get("ease").and_then(Value::as_str) {
        None => Ok(None),
        Some(e) => Ease::parse(e).map(Some).ok_or_else(|| bad(c, format!("ease `{e}`"))),
    }
}

fn time_param(c: &str, p: &Value) -> Result<f64> {
    p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(c, "t must be a time in seconds (≥ 0)"))
}

fn key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.camera.key";
    let t = time_param(C, p)?;
    let ease = ease_param(C, p)?;
    let rig = ensure(s, 0)?;
    let doc = s.doc()?.doc.clone();
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    let (c, z, turn) =
        a.camera_at(&doc, t).unwrap_or((splinx_geom::Point::new((rig.rest[0] + rig.rest[2]) / 2.0, (rig.rest[1] + rig.rest[3]) / 2.0), 1.0, 0.0));
    let num = |k: &str| p.get(k).and_then(Value::as_f64);
    let z = num("zoom").unwrap_or(z);
    if !(z.is_finite() && (0.05..=20.0).contains(&z)) {
        return Err(bad(C, "zoom: 0.05 to 20 (1 shows the artboard as it is)"));
    }
    write_key(s, &rig, t, (num("x").unwrap_or(c.x), num("y").unwrap_or(c.y)), z, num("rotation").unwrap_or(turn), ease)
}

fn fit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.camera.fit";
    let t = time_param(C, p)?;
    let ease = ease_param(C, p)?;
    let ids = super::animation::targets(s, C, p)?;
    let margin = p.get("margin").and_then(Value::as_f64).unwrap_or(0.08).clamp(0.0, 0.45);
    let rig = ensure(s, 0)?;
    let doc = s.doc()?.doc.clone();
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    // the objects as they are at t (their keys, not the camera)
    let posed = splinx_doc::posecache::PoseCache::new().pose(&a, &doc, t).doc;
    let b: Rect = posed.bounds_of(&ids, false).ok_or_else(|| bad(C, "the objects have no bounds"))?;
    let (w, h) = (rig.rest[2] - rig.rest[0], rig.rest[3] - rig.rest[1]);
    let z = ((1.0 - 2.0 * margin) * w / b.width().max(1e-6)).min((1.0 - 2.0 * margin) * h / b.height().max(1e-6)).clamp(0.05, 20.0);
    let turn = a.camera_at(&doc, t).map_or(0.0, |c| c.2);
    let c = b.center();
    write_key(s, &rig, t, (c.x, c.y), z, turn, ease)
}

fn depth(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.camera.depth";
    let ids = super::animation::targets(s, C, p)?;
    let attached = p.get("attached").and_then(Value::as_bool);
    let d = p.get("depth").and_then(Value::as_f64);
    if attached.is_none() && d.is_none_or(|d| !d.is_finite()) {
        return Err(bad(C, "depth: points behind the page, or attached: true/false"));
    }
    if d.is_some_and(|d| !(-500.0..=10_000.0).contains(&d)) {
        return Err(bad(C, "depth: -500 to 10000 pt"));
    }
    ensure(s, 0)?;
    let n = ids.len();
    s.edit("Camera Depth", |doc, _| {
        let Some(rig) = doc.animation.as_mut().and_then(|a| a.camera.as_mut()) else { return Ok(()) };
        for id in &ids {
            if let Some(on) = attached {
                rig.attached.retain(|x| x != id);
                if on {
                    rig.attached.push(*id);
                }
            }
            if let Some(d) = d {
                rig.depths.retain(|x| x.0 != *id);
                if d != 0.0 {
                    rig.depths.push((*id, d));
                }
            }
        }
        Ok(())
    })?;
    Ok(json!({"set": n}))
}

fn remove(s: &mut Session, _: &Value) -> Result<Value> {
    let Some(rig) = rig_of(s) else { return Ok(json!({"removed": false})) };
    s.edit("Remove Document Camera", |d, _| {
        if let Some(a) = d.animation.as_mut() {
            a.camera = None;
            a.tracks.retain(|tr| tr.node != rig.node);
        }
        let _ = d.remove(rig.node);
        Ok(())
    })?;
    Ok(json!({"removed": true}))
}

fn at(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.camera.at";
    let t = time_param(C, p)?;
    let doc = s.doc()?.doc.clone();
    let Some(a) = doc.animation.as_deref() else { return Ok(Value::Null) };
    let (Some(rig), Some((c, z, turn))) = (a.camera.as_ref(), a.camera_at(&doc, t)) else { return Ok(Value::Null) };
    let inv = rig.view(c, z, turn, 0.0).map(|v| v.inverse());
    let corners = [(rig.rest[0], rig.rest[1]), (rig.rest[2], rig.rest[1]), (rig.rest[2], rig.rest[3]), (rig.rest[0], rig.rest[3])];
    let frame: Vec<[f64; 2]> = corners.iter().filter_map(|(x, y)| inv.map(|m| m * splinx_geom::Point::new(*x, *y))).map(|q| [q.x, q.y]).collect();
    Ok(json!({"center": [c.x, c.y], "zoom": z, "rotation": turn, "frame": frame}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn centre(s: &Session, id: u64, t: f64, camera: bool) -> (f64, f64) {
        let doc = s.doc().unwrap().doc.clone();
        let a = doc.animation.as_deref().cloned().unwrap_or_default();
        let mut cache = if camera { splinx_doc::posecache::PoseCache::through_camera() } else { splinx_doc::posecache::PoseCache::new() };
        let f = cache.pose(&a, &doc, t).doc;
        let c = f.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center();
        (c.x, c.y)
    }

    #[test]
    fn frames_show_the_page_through_the_camera_with_parallax_and_attached_titles() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let near = s.execute("shape.rectangle", &json!({"x": 290, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let far = s.execute("shape.rectangle", &json!({"x": 290, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let title = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.camera.key", &json!({"t": 0})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 1, "x": 300, "y": 100, "zoom": 2})).unwrap();
        s.execute("anim.camera.depth", &json!({"ids": [far], "depth": 1000})).unwrap();
        s.execute("anim.camera.depth", &json!({"ids": [title], "attached": true})).unwrap();
        // at rest the frame is the artboard: nothing moves
        assert_eq!(centre(&s, near, 0.0, true), (300.0, 100.0));
        // at 1 s the camera is centred on (300, 100) and twice as close: that point is the artboard's middle
        let (x, y) = centre(&s, near, 1.0, true);
        assert!((x - 200.0).abs() < 1e-6 && (y - 100.0).abs() < 1e-6, "{x} {y}");
        // 1000 pt behind: d = 500 + 1000, it moves (and grows) less
        let (fx, _) = centre(&s, far, 1.0, true);
        assert!(fx > 200.0 + 1.0 && fx < 300.0, "parallax: {fx}");
        assert_eq!(centre(&s, title, 1.0, true), (20.0, 20.0), "attached: as drawn");
        assert_eq!(centre(&s, near, 1.0, false), (300.0, 100.0), "the canvas shows the page");
        let at = s.execute("anim.camera.at", &json!({"t": 1})).unwrap();
        assert_eq!(at["zoom"], json!(2.0));
        assert_eq!(at["frame"][0], json!([200.0, 50.0]), "a frame half the artboard's size");
    }

    /// A part of a group with its own depth moves by it; the rest of the group by the page's view.
    #[test]
    fn a_part_of_a_group_keeps_its_own_depth() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 290, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.rectangle", &json!({"x": 290, "y": 90, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.group", &json!({"ids": [a, b]})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 0})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 1, "x": 300, "y": 100})).unwrap();
        s.execute("anim.camera.depth", &json!({"ids": [b], "depth": 1000})).unwrap();
        assert_eq!(centre(&s, a, 1.0, true), (200.0, 100.0), "on the page: the full pan");
        assert_eq!(centre(&s, b, 1.0, true), (250.0, 100.0), "1000 pt back: half the pan");
    }

    #[test]
    fn fit_frames_objects_and_remove_takes_the_camera_away() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 300, "y": 100, "width": 50, "height": 50})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("anim.camera.fit", &json!({"ids": [a], "t": 2, "margin": 0.0})).unwrap();
        assert_eq!(r["zoom"], json!(4.0), "50 pt high in a 200 pt frame");
        assert_eq!(r["center"], json!([325.0, 125.0]));
        s.execute("anim.camera.remove", &json!({})).unwrap();
        assert!(s.execute("anim.camera.at", &json!({"t": 2})).unwrap().is_null());
    }
}
