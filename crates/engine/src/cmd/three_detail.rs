//! Detail views (`threeD.detail`): a frame beside a 3D object that shows a part of it enlarged, drawn from the object
//! itself, so rotating or lighting the object rotates and lights the detail in the same frame
//! ([`splinx_doc::three_link`], the effect [`effects::THREE_D_DETAIL`]). `threeD.detailRegion` moves the part it shows;
//! `threeD.unlink` keeps the detail as it looks now and lets the object go.

use serde_json::{Map, Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::three_link::{self, State};
use splinx_doc::{Appearance, Document, Effect, Node, NodeId};
use splinx_geom::{Point, Rect, shapes};
use splinx_render::effects;

use super::*;

const DETAIL: &str = "threeD.detail";
const REGION: &str = "threeD.detailRegion";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "threeD.detail",
            "Add Detail View",
            ["Object"],
            None,
            "{source?: id of a 3D object (a solid, a model, a scene or a member of one; default: the selected one), at?: [x, y] the point of the page, on the source, it shows (default: near the source's middle), anchor?: bool (true: pinned to the surface there, so it follows the same patch as the source turns; false: a fixed place on the source), zoom?: 1..200 (6), rect?: [x, y, width, height] the frame (default: beside the source), shape?: \"rectangle\"|\"circle\" (rectangle), look?: \"mesh\"|\"shaded\"|\"source\" (mesh: the faces with their edges, lit as the source is; shaded: without edges; source: drawn as the source is, ray traced when it is), edgeColor?, edgeWidth?: pt, outline?, leaders?, halo?, label?, labelSize?, lineColor?, lineWidth? (as the effect's), fill?: #rrggbb | \"none\" (white: behind the picture), stroke?: #rrggbb (#1f2a37: the border), width?: pt (1.5)} a live zoom inset: a frame showing part of a 3D object enlarged, drawn from the object as it is now by the same renderer, camera, lights and material; rotating, relighting or animating the source updates it in the same frame, with no script → {id, source, region: [x, y], anchored}",
            has_doc,
            detail
        ),
        cmd!(
            "threeD.detailRegion",
            "Move Detail Region",
            [],
            None,
            "{id?: the detail view (default: the selected one), at?: [x, y] the point of the page, on the source, to show, anchor?: bool (true pins it to the surface there, false leaves it at that place on the page; default: as it is; without `at`, the change is made where the region is), zoom?: 1..200} move the part of the source a detail view shows, or pin or unpin it; a point off the surface leaves a pinned region where it was → {region: [x, y], anchored, moved}",
            has_doc,
            region
        ),
        cmd!(
            "threeD.link",
            "Link to 3D Object",
            ["Object"],
            None,
            "{ids?: 3D objects (default: the selected ones but the last), to?: the 3D object to follow (default: the last selected), rotation?: bool, lights?: bool, camera?: bool, material?: bool (what is followed; new links: true, true, true, false; a link changed keeps what isn't given)} make 3D objects (solids, models, planes, scenes) follow another's rotation, lights, camera (perspective, depth of field) and material, each switchable: turned, lit or animated, the source and every object linked to it change in the same frame, and setting a followed option on a linked object sets it on its source. A link that would lead back to its own object is refused → {ids, to, rotation, lights, camera, material}",
            has_doc,
            link
        ),
        cmd!(
            "threeD.unlink",
            "Unlink from Source",
            ["Object"],
            None,
            "{ids?: detail views and linked 3D objects (default: the selected ones)} keep each looking as it does now and stop following its source → {ids}",
            has_doc,
            unlink
        ),
        cmd!(
            query "threeD.links",
            "List 3D Links",
            [],
            None,
            "{} → [{id, source, kind: \"detail\"|\"link\", state: \"live\"|\"gone\"|\"cut\" (gone: the source was deleted, cut: unlinked); a detail view: region?: [x, y], hidden?: bool (the pinned point is behind the surface), anchored?, zoom?; a link: rotation, lights, camera, material: bool}] every detail view and linked 3D object of the document",
            has_doc,
            links
        ),
    ]
}

/// The 3D object `id` belongs to: itself, or the scene it is a member of.
fn root_of(d: &Document, id: NodeId) -> Option<NodeId> {
    let solid = |n: &Node| {
        n.appearance
            .effects
            .iter()
            .rev()
            .find(|e| e.visible && effects::is_three_d(&e.id))
            .is_some_and(|e| e.id != effects::THREE_D_SPLATS && e.id != effects::THREE_D_DETAIL)
    };
    // outermost first: a scene draws its members
    d.ancestry(id)?.into_iter().find(|a| d.node(*a).is_some_and(solid))
}

fn selected_source(s: &Session) -> Option<NodeId> {
    let st = s.doc().ok()?;
    match st.selection.objects.to_vec().as_slice() {
        [one] => root_of(&st.doc, *one),
        _ => None,
    }
}

fn point(c: &str, p: &Value, key: &str) -> Result<Option<Point>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite() && v.abs() < 1e7).collect::<Vec<_>>()) {
            Some(a) if a.len() == 2 => Ok(Some(Point::new(a[0], a[1]))),
            _ => Err(bad(c, format!("{key}: [x, y]"))),
        },
    }
}

fn zoom_of(c: &str, p: &Value) -> Result<Option<f64>> {
    match p.get("zoom") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().filter(|z| effects::DETAIL_ZOOM.contains(z)).map(Some).ok_or_else(|| bad(c, "zoom: 1 to 200")),
    }
}

/// The effect's options among `p`, checked.
fn options(p: &Value) -> Result<Map<String, Value>> {
    let mut m = Map::new();
    if let Some(v) = p.get("look").filter(|v| !v.is_null()) {
        let ok = v.as_str().is_some_and(|l| matches!(l, "mesh" | "shaded" | "source"));
        m.insert("look".into(), if ok { v.clone() } else { return Err(bad(DETAIL, "look: \"mesh\", \"shaded\" or \"source\"")) });
    }
    for k in ["outline", "leaders", "halo"] {
        if let Some(v) = p.get(k).filter(|v| !v.is_null()) {
            m.insert(k.into(), if v.is_boolean() { v.clone() } else { return Err(bad(DETAIL, format!("{k}: true or false"))) });
        }
    }
    if let Some(v) = p.get("label").filter(|v| !v.is_null()) {
        m.insert("label".into(), if v.is_boolean() || v.is_string() { v.clone() } else { return Err(bad(DETAIL, "label: true, false or text")) });
    }
    for k in ["edgeWidth", "lineWidth", "labelSize"] {
        if let Some(v) = p.get(k).filter(|v| !v.is_null()) {
            let ok = v.as_f64().is_some_and(|w| (0.0..=500.0).contains(&w));
            m.insert(k.into(), if ok { v.clone() } else { return Err(bad(DETAIL, format!("{k}: 0 to 500 pt"))) });
        }
    }
    for k in ["edgeColor", "lineColor"] {
        if let Some(v) = p.get(k).filter(|v| !v.is_null()) {
            let c = color_value(v).ok_or_else(|| bad(DETAIL, format!("{k}: #rrggbb")))?;
            m.insert(k.into(), json!(c.to_hex().to_lowercase()));
        }
    }
    Ok(m)
}

fn detail(s: &mut Session, p: &Value) -> Result<Value> {
    let asked = match p.get("source") {
        None | Some(Value::Null) => selected_source(s).ok_or_else(|| bad(DETAIL, "source: the id of a 3D object, or select one"))?,
        Some(v) => NodeId(v.as_u64().ok_or_else(|| bad(DETAIL, "source: an object's id"))?),
    };
    let d = s.doc()?.doc.clone();
    d.node(asked).ok_or(EngineError::NoNode(asked))?;
    let id = root_of(&d, asked).ok_or_else(|| bad(DETAIL, format!("{} isn't a 3D object (Effect › 3D and Materials)", asked.0)))?;
    let source = d.node(id).ok_or(EngineError::NoNode(id))?;
    let anchor = p.get("anchor").and_then(Value::as_bool).unwrap_or(true);
    let at = match point(DETAIL, p, "at")? {
        Some(at) => at,
        None => effects::surface_near_middle(source).ok_or_else(|| bad(DETAIL, "the object draws no solid to look at"))?,
    };
    let place = effects::region_at(source, at, anchor)
        .ok_or_else(|| bad(DETAIL, format!("nothing of the object is drawn at [{}, {}] (anchor: false shows that place anyway)", at.x, at.y)))?;
    let mut params = options(p)?;
    params.insert("source".into(), json!(id.0));
    params.insert("zoom".into(), json!(zoom_of(DETAIL, p)?.unwrap_or(6.0)));
    if let Value::Object(o) = place {
        params.extend(o);
    }
    let drawn = super::connectors::drawn(source).and_then(|a| a.geometric_bounds()).or_else(|| source.geometric_bounds());
    let frame = match p.get("rect").filter(|v| !v.is_null()) {
        Some(v) => match v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite() && v.abs() < 1e7).collect::<Vec<_>>()) {
            Some(r) if r.len() == 4 && r[2] > 0.0 && r[3] > 0.0 => Rect::new(r[0], r[1], r[0] + r[2], r[1] + r[3]),
            _ => return Err(bad(DETAIL, "rect: [x, y, width, height], both above 0")),
        },
        None => beside(&d, drawn.ok_or_else(|| bad(DETAIL, "the object has no bounds"))?),
    };
    let path = match p.get("shape").and_then(Value::as_str) {
        None | Some("rectangle") => shapes::rectangle(frame),
        Some("circle" | "ellipse") => shapes::ellipse(frame),
        Some(_) => return Err(bad(DETAIL, "shape: \"rectangle\" or \"circle\"")),
    };
    let paint = |key: &str, default: Color| match p.get(key) {
        None | Some(Value::Null) => Ok(Paint::solid(default)),
        Some(Value::String(n)) if n == "none" => Ok(Paint::None),
        Some(v) => color_value(v).map(Paint::solid).ok_or_else(|| bad(DETAIL, format!("{key}: #rrggbb"))),
    };
    let (fill, stroke) = (paint("fill", Color::WHITE)?, paint("stroke", Color::from_hex("#1f2a37").unwrap_or(Color::BLACK))?);
    let width = match p.get("width") {
        None | Some(Value::Null) => 1.5,
        Some(v) => v.as_f64().filter(|w| (0.0..=500.0).contains(w)).ok_or_else(|| bad(DETAIL, "width: 0 to 500 pt"))?,
    };
    let parent = d.layer_containing(id);
    let new = s.edit("Add Detail View", |d, sel| {
        let new = d.alloc_id();
        let mut n = Node::path(new, path, Appearance::basic(fill, stroke, width));
        n.name = Some("Detail view".into());
        n.appearance.effects.push(Effect { id: effects::THREE_D_DETAIL.into(), params: Value::Object(params), visible: true });
        d.insert(parent, usize::MAX, n)?;
        sel.set([new]);
        Ok(new)
    })?;
    let mut out = region_json(&s.doc()?.doc, new);
    out["id"] = json!(new.0);
    out["source"] = json!(id.0);
    Ok(out)
}

/// A frame beside `b`: to its right, else to its left when the artboard ends there, else over its top right corner.
fn beside(d: &Document, b: Rect) -> Rect {
    let side = (0.42 * b.width().max(b.height())).clamp(48.0, 400.0);
    let gap = 0.12 * side + 12.0;
    let board = d.artboards.iter().map(|a| a.rect).find(|a| a.contains(b.center()));
    let y = b.y0 + 0.1 * (b.height() - side).max(0.0);
    let x = match board {
        Some(a) if b.x1 + gap + side > a.x1 && b.x0 - gap - side >= a.x0 => b.x0 - gap - side,
        Some(a) if b.x1 + gap + side > a.x1 => (a.x1 - side - 12.0).max(a.x0),
        _ => b.x1 + gap,
    };
    Rect::new(x, y, x + side, y + side)
}

fn region_json(d: &Document, id: NodeId) -> Value {
    match d.node(id).and_then(effects::detail_region) {
        Some(r) => json!({"region": [r.center.x, r.center.y], "anchored": r.anchored, "hidden": r.hidden, "zoom": r.zoom}),
        None => json!({}),
    }
}

/// The detail views meant: `ids`, else the selected ones.
fn details(s: &Session, c: &str, p: &Value) -> Result<Vec<NodeId>> {
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        None => match p.get("id").and_then(Value::as_u64) {
            Some(id) => vec![NodeId(id)],
            None => st.selection.objects.to_vec(),
        },
    };
    let ids: Vec<NodeId> = ids.into_iter().filter(|id| st.doc.node(*id).is_some_and(|n| three_link::detail_of(n).is_some())).collect();
    if ids.is_empty() { Err(bad(c, "select a detail view (Object › Add Detail View makes one)")) } else { Ok(ids) }
}

fn set_params(d: &mut Document, id: NodeId, new: &Map<String, Value>) {
    let Some(n) = d.node_mut(id) else { return };
    for e in n.appearance.effects.iter_mut().filter(|e| e.id == effects::THREE_D_DETAIL) {
        match e.params.as_object_mut() {
            Some(o) => o.extend(new.clone()),
            None => e.params = Value::Object(new.clone()),
        }
    }
}

fn region(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = details(s, REGION, p)?;
    let [id] = ids.as_slice() else { return Err(bad(REGION, "one detail view at a time")) };
    let id = *id;
    let (at, zoom) = (point(REGION, p, "at")?, zoom_of(REGION, p)?);
    let node = s.doc()?.doc.node(id).ok_or(EngineError::NoNode(id))?;
    let linked = node.linked.as_ref().ok_or_else(|| bad(REGION, "the detail view has no source"))?;
    let now = effects::detail_region(node);
    let anchored = now.as_ref().is_some_and(|r| r.anchored);
    let pin = p.get("anchor").and_then(Value::as_bool).unwrap_or(anchored);
    let mut new = Map::new();
    let mut moved = false;
    if let Some(q) = at.or_else(|| now.as_ref().filter(|_| pin != anchored).map(|r| r.center)) {
        match effects::region_at(&linked.node, q, pin) {
            Some(Value::Object(o)) => {
                new.extend(o);
                moved = true;
            }
            // off the surface: a drag past the edge leaves the region where it last was
            _ if anchored => {}
            _ => return Err(bad(REGION, format!("nothing of the source is drawn at [{}, {}] to pin the region to", q.x, q.y))),
        }
    }
    if let Some(z) = zoom {
        new.insert("zoom".into(), json!(z));
    }
    if !new.is_empty() {
        s.edit("Move Detail Region", |d, _| {
            set_params(d, id, &new);
            Ok(())
        })?;
    }
    let mut out = region_json(&s.doc()?.doc, id);
    out["moved"] = json!(moved);
    Ok(out)
}

/// `new`, set on 3D object `id` (its effect at `index`): the options `id` takes from another object, set on the object they
/// come from instead (through a chain of links), whose followers then all take them.
pub(crate) fn set_at_source(d: &mut Document, id: NodeId, index: usize, new: &Map<String, Value>) {
    if d.node(id).and_then(three_link::solid_effect) != Some(index) || d.node(id).and_then(three_link::link_of).is_none() {
        return;
    }
    for (key, value) in new {
        let mut at = id;
        // (as many steps as there are links: a file may hold a loop)
        for next in three_link::chain(d, id) {
            if !d.node(at).and_then(three_link::link_of).is_some_and(|l| l.takes(key)) || d.node(next).is_none() {
                break;
            }
            at = next;
        }
        if at != id
            && let Some(n) = d.node_mut(at)
            && let Some(k) = three_link::solid_effect(n)
            && let Some(e) = n.appearance.effects.get_mut(k)
        {
            if !e.params.is_object() {
                e.params = effects::merged_params(&e.id, &Value::Null);
            }
            if let Some(o) = e.params.as_object_mut() {
                o.insert(key.clone(), value.clone());
            }
        }
    }
}

const LINK: &str = "threeD.link";

fn link(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let selected = st.selection.objects.to_vec();
    let to = match p.get("to") {
        None | Some(Value::Null) => *selected
            .last()
            .filter(|_| selected.len() > 1 || p.get("ids").is_some())
            .ok_or_else(|| bad(LINK, "to: the 3D object to follow (or select the objects to link and, last, the one to follow)"))?,
        Some(v) => NodeId(v.as_u64().ok_or_else(|| bad(LINK, "to: an object's id"))?),
    };
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        None => selected.into_iter().filter(|id| *id != to).collect(),
    };
    if ids.is_empty() {
        return Err(bad(LINK, "ids: the 3D objects to link, or select them"));
    }
    let d = st.doc.clone();
    let effect = |id: NodeId| -> Result<splinx_doc::Effect> {
        let n = d.node(id).ok_or(EngineError::NoNode(id))?;
        let e = three_link::solid_effect(n).and_then(|k| n.appearance.effects.get(k)).cloned();
        e.ok_or_else(|| bad(LINK, format!("{} isn't a 3D solid, model, plane or scene (Effect › 3D and Materials)", id.0)))
    };
    let source = effect(to)?;
    let choice = |key: &str| match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_bool().map(Some).ok_or_else(|| bad(LINK, format!("{key}: true or false"))),
    };
    let (rotation, lights, camera, material) = (choice("rotation")?, choice("lights")?, choice("camera")?, choice("material")?);
    let mut made = vec![];
    for id in &ids {
        let e = effect(*id)?;
        three_link::refuse_loop(&d, *id, to).map_err(|m| bad(LINK, m))?;
        let old = d.node(*id).and_then(three_link::link_of);
        let l = three_link::Link {
            to,
            rotation: rotation.unwrap_or(old.is_none_or(|l| l.rotation)),
            lights: lights.unwrap_or(old.is_none_or(|l| l.lights)),
            camera: camera.unwrap_or(old.is_none_or(|l| l.camera)),
            material: material.unwrap_or(old.is_some_and(|l| l.material)),
        };
        if !(l.rotation || l.lights || l.camera || l.material) {
            return Err(bad(LINK, "a link follows at least one of rotation, lights, camera and material (threeD.unlink lets go of the source)"));
        }
        if l.material && (e.id == effects::THREE_D_SCENE || source.id == effects::THREE_D_SCENE) {
            return Err(bad(LINK, "a scene has no material of its own: its members do. Link one of them, or leave material out"));
        }
        if l.rotation && effects::is_stage(&e.params) != effects::is_stage(&source.params) {
            return Err(bad(
                LINK,
                "a stage scene turns on its floor and other 3D objects about their centre: the same angles would not look the same. Link the lights or the camera",
            ));
        }
        made.push((*id, l));
    }
    s.edit("Link to 3D Object", |d, _| {
        for (id, l) in &made {
            if let Some(n) = d.node_mut(*id)
                && let Some(k) = three_link::solid_effect(n)
                && let Some(e) = n.appearance.effects.get_mut(k)
            {
                if !e.params.is_object() {
                    e.params = effects::merged_params(&e.id, &Value::Null);
                }
                e.params["link"] = l.to_value();
            }
        }
        Ok(())
    })?;
    let mut out = made.first().map_or(Value::Null, |(_, l)| l.to_value());
    out["ids"] = json!(ids.iter().map(|i| i.0).collect::<Vec<_>>());
    Ok(out)
}

fn unlink(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.unlink";
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        None => st.selection.objects.to_vec(),
    };
    let ids: Vec<NodeId> = ids.into_iter().filter(|id| st.doc.node(*id).is_some_and(three_link::is_linked)).collect();
    if ids.is_empty() {
        return Err(bad(C, "select a detail view or a linked 3D object"));
    }
    s.edit("Unlink from Source", |d, _| {
        for id in &ids {
            // its settings are its own numbers already: letting go changes nothing it shows
            if let Some(n) = d.node_mut(*id)
                && let Some(k) = three_link::solid_effect(n)
                && let Some(o) = n.appearance.effects.get_mut(k).and_then(|e| e.params.as_object_mut())
            {
                o.remove("link");
            }
            set_params(d, *id, &Map::from_iter([("source".to_string(), Value::Null)]));
            if let Some(l) = d.node_mut(*id).and_then(|n| n.linked.as_mut())
                && l.state == State::Live
            {
                l.state = State::Cut;
            }
        }
        Ok(())
    })?;
    Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

fn links(s: &mut Session, _p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let mut out = vec![];
    d.walk(|n| {
        if let Some(l) = three_link::link_of(n) {
            let mut o = l.to_value();
            if let Some(m) = o.as_object_mut() {
                m.remove("to");
            }
            o["id"] = json!(n.id.0);
            o["source"] = json!(l.to.0);
            o["kind"] = json!("link");
            o["state"] = json!(if d.node(l.to).is_some() { "live" } else { "gone" });
            out.push(o);
        }
        if three_link::detail_of(n).is_some() {
            let mut o = region_json(d, n.id);
            o["kind"] = json!("detail");
            o["id"] = json!(n.id.0);
            o["source"] = json!(three_link::source_of(n).map(|s| s.0));
            o["state"] = json!(match n.linked.as_ref().map(|l| l.state) {
                Some(State::Live) => "live",
                Some(State::Cut) => "cut",
                Some(State::Gone) | None => "gone",
            });
            out.push(o);
        }
    });
    Ok(json!(out))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// A round cushion facing the viewer, and a detail view of it at a point right of its middle.
    fn doc(params: Value) -> (Session, NodeId, NodeId) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 700, "height": 400})).unwrap();
        let id =
            s.execute("shape.ellipse", &json!({"x": 60, "y": 100, "width": 200, "height": 200, "fill": "#3b5bdb"})).unwrap()["id"].as_u64().unwrap();
        s.execute(
            "effect.apply",
            &json!({"effect": "threeD.inflate", "params": {"depth": 80, "rotateX": 0, "rotateY": 0, "rotateZ": 0, "resolution": 24}}),
        )
        .unwrap();
        let mut p = json!({"source": id, "at": [190, 180], "rect": [400, 60, 160, 160], "zoom": 5});
        p.as_object_mut().unwrap().extend(params.as_object().unwrap().clone());
        let d = s.execute("threeD.detail", &p).unwrap();
        (s, NodeId(id), NodeId(d["id"].as_u64().unwrap()))
    }

    fn node(s: &Session, id: NodeId) -> Node {
        s.doc().unwrap().doc.node(id).unwrap().clone()
    }

    fn set(s: &mut Session, id: NodeId, params: Value) {
        s.execute("effect.setParams", &json!({"ids": [id.0], "index": 0, "params": params})).unwrap();
    }

    /// The faces a detail draws in its frame.
    fn faces(n: &Node) -> Vec<Arc<Node>> {
        let art = effects::three_d_art(n).unwrap();
        let frame = art.children().unwrap().iter().find(|c| c.name.as_deref() == Some("Detail")).unwrap().clone();
        frame.children().unwrap()[1..].to_vec()
    }

    fn pixels(s: &Session, r: Rect) -> Vec<u8> {
        splinx_render::Renderer::new().render_region(&s.doc().unwrap().doc, r, 1.0, true).pixels
    }

    const FRAME: Rect = Rect::new(400.0, 60.0, 560.0, 220.0);

    #[test]
    fn a_light_alone_changes_the_detail_in_the_same_edit() {
        let (mut s, solid, detail) = doc(json!({}));
        let before = pixels(&s, FRAME);
        let drawn = effects::three_d_art(&node(&s, detail)).unwrap();
        set(&mut s, solid, json!({"lightAngle": 20, "lightHeight": 20}));
        let st = s.doc().unwrap();
        let n = st.doc.node(detail).unwrap();
        // the detail holds the very state the document has now, not one from before
        assert_eq!(n.linked.as_ref().unwrap().node.appearance.effects[0].params["lightAngle"], 20);
        assert_ne!(effects::three_d_art(n).unwrap(), drawn);
        assert_ne!(pixels(&s, FRAME), before);
        // one undo step brings both back
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(pixels(&s, FRAME), before);
    }

    #[test]
    fn a_pinned_region_stays_on_its_surface_point_as_the_source_turns() {
        let (mut s, solid, detail) = doc(json!({}));
        let start = effects::detail_region(&node(&s, detail)).unwrap();
        assert!(start.anchored && !start.hidden);
        assert!((start.center - Point::new(190.0, 180.0)).hypot() < 1e-6, "{:?}", start.center);
        // turned about the vertical axis by θ, a point at (x, z) from the middle is drawn at x cos θ + z sin θ, its
        // height unchanged. z is what a quarter turn shows.
        let middle = Point::new(160.0, 200.0);
        let at = |s: &mut Session, deg: f64| {
            set(s, solid, json!({"rotateY": deg}));
            effects::detail_region(&node(s, detail)).unwrap()
        };
        let z = at(&mut s, 90.0).center.x - middle.x;
        assert!(z.abs() > 10.0, "the point is off the middle plane: {z}");
        for deg in [15.0, 40.0, -30.0] {
            let r = at(&mut s, deg);
            let (sin, cos) = f64::to_radians(deg).sin_cos();
            let want = Point::new(middle.x + 30.0 * cos + z * sin, 180.0);
            assert!((r.center - want).hypot() < 1e-6, "{deg}: {:?}, not {want:?}", r.center);
        }
        // turned to the far side, it is out of sight (its outline is then dashed)
        assert!(at(&mut s, 180.0).hidden);
        // a fixed region stays where it was put
        let (mut s, solid, detail) = doc(json!({"anchor": false}));
        set(&mut s, solid, json!({"rotateY": 40}));
        assert!((effects::detail_region(&node(&s, detail)).unwrap().center - Point::new(190.0, 180.0)).hypot() < 1e-6);
    }

    /// The faces in the frame are the source's own, enlarged about the region: same corners, same colours.
    #[test]
    fn the_detail_is_the_sources_own_picture_enlarged() {
        let (s, solid, detail) = doc(json!({"look": "shaded"}));
        let source = effects::three_d_art(&node(&s, solid)).unwrap();
        let r = effects::detail_region(&node(&s, detail)).unwrap();
        let back = splinx_geom::Affine::translate(r.center.to_vec2())
            * splinx_geom::Affine::scale(1.0 / r.zoom)
            * splinx_geom::Affine::translate(-FRAME.center().to_vec2());
        let shown = faces(&node(&s, detail));
        assert!(shown.len() > 4 && shown.len() * 4 < source.children().unwrap().len(), "only what the region holds: {}", shown.len());
        for f in &shown {
            let mut g = (**f).clone();
            g.transform(back, false);
            let ring = |n: &Node| n.path_data().unwrap().subpaths[0].anchors.iter().map(|a| a.p).collect::<Vec<_>>();
            let mine = ring(&g);
            let same = source.children().unwrap().iter().find(|n| {
                let theirs = ring(n);
                theirs.len() == mine.len() && theirs.iter().zip(&mine).all(|(a, b)| (*a - *b).hypot() < 1e-6)
            });
            let same = same.expect("a face of the source");
            let corners = |n: &Node| match &n.appearance.fill().unwrap().paint {
                Paint::Gradient(g) => g.freeform.as_ref().unwrap().points.iter().map(|p| p.color).collect::<Vec<_>>(),
                p => vec![p.color().unwrap()],
            };
            assert_eq!(corners(same), corners(&g));
        }
    }

    #[test]
    fn a_ray_traced_source_lights_the_mesh_with_its_own_tracer() {
        let (mut s, solid, detail) = doc(json!({}));
        let vector = faces(&node(&s, detail));
        set(&mut s, solid, json!({"render": "raytraced", "quality": "draft", "material": "metal", "roughness": 10, "lights": "studio"}));
        let traced = faces(&node(&s, detail));
        assert_eq!(traced.len(), vector.len(), "still faces");
        assert_eq!(traced, faces(&node(&s, detail)), "the same colours every time: nothing to flicker");
        // the mean colour of the faces agrees with the traced picture of that part of the source
        let mean = |px: &[u8]| -> [f64; 3] {
            let n = (px.len() / 4) as f64;
            px.as_chunks::<4>().0.iter().fold([0.0; 3], |a, p| [0, 1, 2].map(|k| a[k] + f64::from(p[k]) / n))
        };
        set(&mut s, detail, json!({"look": "shaded", "outline": false, "leaders": false, "label": false}));
        let faces_shown = mean(&pixels(&s, FRAME.inflate(-4.0, -4.0)));
        set(&mut s, detail, json!({"look": "source"}));
        let picture = mean(&pixels(&s, FRAME.inflate(-4.0, -4.0)));
        for k in 0..3 {
            assert!((faces_shown[k] - picture[k]).abs() < 8.0, "{faces_shown:?} against {picture:?}");
        }
    }

    #[test]
    fn exports_hold_vector_faces_and_one_picture_when_traced() {
        let (mut s, solid, detail) = doc(json!({}));
        let baked = effects::bake_document(&s.doc().unwrap().doc).unwrap();
        let kinds = |d: &Document| {
            let (mut paths, mut images) = (0, 0);
            d.node(detail).unwrap().walk(&mut |n| match n.kind {
                splinx_doc::NodeKind::Path { .. } => paths += 1,
                splinx_doc::NodeKind::Image(_) => images += 1,
                _ => {}
            });
            (paths, images)
        };
        let (paths, images) = kinds(&baked);
        assert!(paths > 6 && images == 0, "{paths} paths, {images} images");
        // the same pixels as the canvas draws
        let draw = |d: &Document| splinx_render::Renderer::new().render_region(d, FRAME, 1.0, true).pixels;
        let off = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| f64::from(x.abs_diff(*y))).sum::<f64>() / a.len() as f64;
        let canvas = draw(&s.doc().unwrap().doc);
        assert!(off(&canvas, &draw(&baked)) < 0.5, "{}", off(&canvas, &draw(&baked)));
        set(&mut s, solid, json!({"render": "raytraced", "quality": "draft"}));
        set(&mut s, detail, json!({"look": "source"}));
        let baked = effects::bake_document(&s.doc().unwrap().doc).unwrap();
        assert_eq!(kinds(&baked).1, 1, "the traced picture, once");
        let (canvas, export) = (draw(&s.doc().unwrap().doc), draw(&baked));
        assert!(off(&canvas, &export) < 3.0, "{}", off(&canvas, &export));
    }

    #[test]
    fn deleting_unlinking_and_reopening_keep_the_look() {
        let (mut s, solid, detail) = doc(json!({"leaders": false, "outline": false}));
        let look = pixels(&s, FRAME);
        let state = |s: &mut Session| s.execute("threeD.links", &json!({})).unwrap()[0]["state"].as_str().unwrap().to_string();
        s.execute("edit.clear", &json!({"ids": [solid.0]})).unwrap();
        assert_eq!((state(&mut s).as_str(), pixels(&s, FRAME) == look), ("gone", true));
        // saved without its source and opened again
        let bytes = splinx_format::save_file(&s.doc().unwrap().doc);
        let mut again = Session::new();
        again.add_document(splinx_format::load(&bytes).unwrap(), None);
        assert_eq!((state(&mut again).as_str(), pixels(&again, FRAME) == look), ("gone", true));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(state(&mut s), "live");
        // unlinked: the source turns, the detail doesn't
        s.execute("threeD.unlink", &json!({"ids": [detail.0]})).unwrap();
        set(&mut s, solid, json!({"rotateY": 50}));
        assert_eq!((state(&mut s).as_str(), pixels(&s, FRAME) == look), ("cut", true));
        assert!(s.execute("threeD.unlink", &json!({"ids": [solid.0]})).is_err(), "not a detail view");
    }

    #[test]
    fn copies_look_at_their_own_copy_of_the_source() {
        let (mut s, solid, detail) = doc(json!({}));
        let source = |s: &Session, id: u64| three_link::source_of(&node(s, NodeId(id))).unwrap();
        // both copied: a pair of their own
        s.execute("select.set", &json!({"ids": [solid.0, detail.0]})).unwrap();
        let ids: Vec<u64> = s.execute("edit.duplicate", &json!({})).unwrap()["ids"].as_array().unwrap().iter().filter_map(Value::as_u64).collect();
        assert_eq!(source(&s, ids[1]), NodeId(ids[0]));
        // the detail alone: another view of the same source
        s.execute("select.set", &json!({"ids": [detail.0]})).unwrap();
        let one = s.execute("edit.duplicate", &json!({})).unwrap()["ids"][0].as_u64().unwrap();
        assert_eq!(source(&s, one), solid);
        // into another document without its source: it keeps its look and follows nothing there
        s.execute("select.set", &json!({"ids": [detail.0]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        s.execute("file.new", &json!({"width": 700, "height": 400})).unwrap();
        for _ in 0..solid.0 + 2 {
            s.execute("shape.rectangle", &json!({"x": 1, "y": 1, "width": 5, "height": 5})).unwrap();
        }
        let pasted = s.execute("edit.paste", &json!({})).unwrap()["ids"][0].as_u64().unwrap();
        let n = node(&s, NodeId(pasted));
        assert_eq!((three_link::source_of(&n), n.linked.as_ref().unwrap().state), (None, State::Gone));
        assert!(!faces(&n).is_empty());
    }

    #[test]
    fn what_cannot_be_shown_is_refused() {
        let (mut s, solid, detail) = doc(json!({}));
        let flat = s.execute("shape.rectangle", &json!({"x": 1, "y": 1, "width": 5, "height": 5})).unwrap()["id"].as_u64().unwrap();
        let mut refused = |p: Value| s.execute("threeD.detail", &p).unwrap_err().to_string();
        assert!(refused(json!({"source": flat})).contains("isn't a 3D object"));
        assert!(refused(json!({"source": detail.0})).contains("isn't a 3D object"), "a detail of a detail");
        assert!(refused(json!({"source": solid.0, "at": [5, 5]})).contains("nothing of the object"));
        assert!(refused(json!({"source": solid.0, "zoom": 0.5})).contains("zoom"));
        assert!(refused(json!({"source": solid.0, "look": "x"})).contains("look"));
        // pointed off the surface while dragging: the region stays
        let r = s.execute("threeD.detailRegion", &json!({"id": detail.0, "at": [5, 5]})).unwrap();
        assert_eq!((r["moved"].as_bool(), r["region"][0].as_f64().map(f64::round)), (Some(false), Some(190.0)));
        let r = s.execute("threeD.detailRegion", &json!({"id": detail.0, "at": [150, 210], "zoom": 9})).unwrap();
        assert!((r["region"][0].as_f64().unwrap() - 150.0).abs() < 1e-6 && r["zoom"] == 9.0, "{r}");
    }

    #[test]
    fn a_member_of_a_scene_is_followed_through_the_scenes_camera() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 700, "height": 400})).unwrap();
        let mut ids = vec![];
        for x in [60, 200] {
            ids.push(s.execute("shape.rectangle", &json!({"x": x, "y": 100, "width": 90, "height": 90})).unwrap()["id"].as_u64().unwrap());
            s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 40}})).unwrap();
        }
        s.execute("select.set", &json!({"ids": ids})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene", "params": {"rotateX": 0, "rotateY": 0, "rotateZ": 0}})).unwrap();
        let d = s.execute("threeD.detail", &json!({"source": ids[1], "at": [245, 145]})).unwrap();
        assert_eq!(d["source"], g, "the scene draws its members");
        let id = NodeId(d["id"].as_u64().unwrap());
        assert!(!faces(&node(&s, id)).is_empty());
        set(&mut s, NodeId(g), json!({"rotateY": -30}));
        let r = effects::detail_region(&node(&s, id)).unwrap();
        assert!(r.anchored && (r.center.x - 245.0).abs() > 5.0, "{r:?}");
    }

    #[test]
    fn frames_of_an_animation_hold_the_source_of_that_frame() {
        use splinx_doc::animation::{AnimValue, Animation, Ease, Prop};
        let (s, solid, detail) = doc(json!({}));
        let d = &s.doc().unwrap().doc;
        let mut a = Animation::default();
        let turn = Prop::Effect { effect: effects::THREE_D_INFLATE.into(), param: "/rotateY".into() };
        a.track_mut(solid, &turn).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(solid, &turn).set(1.0, AnimValue::Number(40.0), None);
        let mut poses = splinx_doc::posecache::PoseCache::new();
        for t in [0.0, 0.25, 0.5] {
            let f = poses.pose(&a, d, t).doc;
            let held = f.node(detail).unwrap().linked.clone().unwrap().node.appearance.effects[0].params["rotateY"].as_f64().unwrap();
            assert!((held - 40.0 * t).abs() < 1e-9, "{held} at {t}");
        }
        assert!(poses.pose(&a, d, 0.5).unchanged, "a frame that holds still is not drawn again");
    }

    /// Three blocks, each with its own turn and colours.
    fn blocks() -> (Session, [NodeId; 3]) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 700, "height": 400})).unwrap();
        let ids = [0, 1, 2].map(|k| {
            let id = s.execute("shape.rectangle", &json!({"x": 40 + 200 * k, "y": 100, "width": 90, "height": 90})).unwrap()["id"].as_u64().unwrap();
            s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 20 + 10 * k, "rotateY": 10 * k}})).unwrap();
            NodeId(id)
        });
        (s, ids)
    }

    fn value(s: &Session, id: NodeId, key: &str) -> Value {
        node(s, id).appearance.effects[0].params[key].clone()
    }

    #[test]
    fn linked_objects_follow_what_they_are_linked_by_in_one_undo_step() {
        let (mut s, [a, b, c]) = blocks();
        let r = s.execute("threeD.link", &json!({"ids": [b.0], "to": a.0})).unwrap();
        assert_eq!((&r["rotation"], &r["lights"], &r["camera"], &r["material"]), (&json!(true), &json!(true), &json!(true), &json!(false)));
        s.execute("threeD.link", &json!({"ids": [c.0], "to": b.0, "lights": false, "material": true})).unwrap();
        assert_eq!(value(&s, b, "rotateY"), 0, "as the source stands now");
        set(&mut s, a, json!({"rotateY": 35, "lightAngle": 250, "perspective": 40, "material": "metal"}));
        assert_eq!((value(&s, b, "rotateY"), value(&s, b, "lightAngle"), value(&s, b, "perspective")), (json!(35), json!(250), json!(40)));
        assert_eq!((value(&s, b, "depth"), value(&s, b, "material")), (json!(30), json!("plastic")), "its own shape and material");
        // through the chain, by what the last link takes
        assert_eq!((value(&s, c, "rotateY"), value(&s, c, "lightAngle")), (json!(35), json!(130.0)));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!((value(&s, a, "rotateY"), value(&s, b, "rotateY"), value(&s, c, "rotateY")), (json!(0), json!(0), json!(0)));
        // its own handle turns the source, so all of them; what it doesn't follow stays its own
        set(&mut s, c, json!({"rotateY": 12, "lightAngle": 77}));
        assert_eq!((value(&s, a, "rotateY"), value(&s, b, "rotateY"), value(&s, c, "rotateY")), (json!(12), json!(12), json!(12)));
        assert_eq!((value(&s, c, "lightAngle"), value(&s, a, "lightAngle") == json!(77)), (json!(77), false));
        // the picture is the source's settings, drawn
        let art = |s: &Session, id| effects::three_d_art(&node(s, id)).unwrap();
        let mut alone = node(&s, b);
        alone.appearance.effects[0].params.as_object_mut().unwrap().remove("link");
        assert_eq!(art(&s, b), effects::three_d_art(&alone).unwrap());
    }

    #[test]
    fn loops_are_refused_and_unlinking_keeps_the_look() {
        let (mut s, [a, b, c]) = blocks();
        s.execute("threeD.link", &json!({"ids": [b.0], "to": a.0})).unwrap();
        s.execute("threeD.link", &json!({"ids": [c.0], "to": b.0})).unwrap();
        let e = s.execute("threeD.link", &json!({"ids": [a.0], "to": c.0})).unwrap_err().to_string();
        assert!(e.contains("loop") && e.contains(&format!("through {}", b.0)), "{e}");
        assert!(s.execute("threeD.link", &json!({"ids": [a.0], "to": a.0})).unwrap_err().to_string().contains("itself"));
        let none = json!({"ids": [b.0], "to": a.0, "rotation": false, "lights": false, "camera": false});
        assert!(s.execute("threeD.link", &none).unwrap_err().to_string().contains("at least one"));
        set(&mut s, a, json!({"rotateY": 33}));
        s.execute("threeD.unlink", &json!({"ids": [b.0]})).unwrap();
        set(&mut s, a, json!({"rotateY": 70}));
        assert_eq!((value(&s, b, "rotateY"), value(&s, c, "rotateY")), (json!(33), json!(33)));
        let list = s.execute("threeD.links", &json!({})).unwrap();
        assert_eq!((list.as_array().unwrap().len(), &list[0]["kind"], &list[0]["source"]), (1, &json!("link"), &json!(b.0)));
        // the source deleted: the last settings stay, saved and reopened too; undone, it follows again
        s.execute("edit.clear", &json!({"ids": [b.0]})).unwrap();
        assert_eq!(s.execute("threeD.links", &json!({})).unwrap()[0]["state"], "gone");
        let mut again = Session::new();
        again.add_document(splinx_format::load(&splinx_format::save_file(&s.doc().unwrap().doc)).unwrap(), None);
        assert_eq!(value(&again, c, "rotateY"), 33);
        s.execute("edit.undo", &json!({})).unwrap();
        set(&mut s, b, json!({"rotateY": 5}));
        assert_eq!(value(&s, c, "rotateY"), 5);
    }

    #[test]
    fn copied_links_join_the_copies_and_a_detail_shows_a_linked_source() {
        let (mut s, [a, b, _]) = blocks();
        s.execute("threeD.link", &json!({"ids": [b.0], "to": a.0})).unwrap();
        s.execute("select.set", &json!({"ids": [a.0, b.0]})).unwrap();
        let ids: Vec<u64> = s.execute("edit.duplicate", &json!({})).unwrap()["ids"].as_array().unwrap().iter().filter_map(Value::as_u64).collect();
        assert_eq!(three_link::link_of(&node(&s, NodeId(ids[1]))).unwrap().to, NodeId(ids[0]));
        // a detail of the follower, in the edit that turns what it follows
        let d = NodeId(s.execute("threeD.detail", &json!({"source": b.0})).unwrap()["id"].as_u64().unwrap());
        set(&mut s, a, json!({"rotateY": 28}));
        assert_eq!(node(&s, d).linked.unwrap().node.appearance.effects[0].params["rotateY"], 28);
        // pasted where its source isn't: its settings, no link
        s.execute("select.set", &json!({"ids": [b.0]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        s.execute("file.new", &json!({"width": 700, "height": 400})).unwrap();
        let p = NodeId(s.execute("edit.paste", &json!({})).unwrap()["ids"][0].as_u64().unwrap());
        assert_eq!((three_link::link_of(&node(&s, p)), value(&s, p, "rotateY")), (None, json!(28)));
    }
}
