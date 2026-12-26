//! Links between 3D objects: an object drawn from another one keeps that other object at hand, so everything that
//! draws it (the canvas, every exporter, thumbnails) works from the object alone, and both always show the same state.
//!
//! A Detail View (effect [`DETAIL`]) names its source by id in its parameters (`source`). [`refresh`] hands it the
//! source object itself ([`Linked`], the very `Arc` in the layer tree) after every edit, after every posed animation
//! frame and when a document opens. Nothing polls and nothing is copied: the frame that draws a turned source draws the
//! detail from the same turned object.
//!
//! Any 3D object can also follow another's rotation, lights, material and camera, each on its own ([`Link`], the `link`
//! parameter of its 3D effect). Following is by value: the same [`refresh`] writes the source's settings into the
//! object's own parameters, so everything that reads them (the canvas, exporters, the panel) sees plain numbers, a file
//! holds them, and letting go of the source leaves the object looking as it did.
//!
//! When the source is deleted, the detail keeps the last object it was given ([`State::Gone`]) and takes the source up
//! again if it comes back; Unlink keeps it for good ([`State::Cut`]). Only those two are saved in the file: a live link
//! is worked out again from the id.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Document, Node, NodeId};

/// Effect of a Detail View: the frame (the object's own path) shows a magnified part of another 3D object.
pub const DETAIL: &str = "threeD.detail";

/// How a linked object stands to its source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// The source as it is in the document now.
    #[default]
    Live,
    /// The source as it last was: it is no longer in the document.
    Gone,
    /// The source as it was when the link was cut.
    Cut,
}

/// The object a linked object is drawn from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Linked {
    pub node: Arc<Node>,
    #[serde(default)]
    pub state: State,
}

impl PartialEq for Linked {
    fn eq(&self, o: &Self) -> bool {
        self.state == o.state && (Arc::ptr_eq(&self.node, &o.node) || self.node == o.node)
    }
}

/// Nothing to save: no source, or one the document holds itself.
pub(crate) fn unsaved(l: &Option<Box<Linked>>) -> bool {
    l.as_ref().is_none_or(|l| l.state == State::Live)
}

/// The Detail View effect of `n`.
pub fn detail_of(n: &Node) -> Option<&Value> {
    n.appearance.effects.iter().rev().find(|e| e.id == DETAIL).map(|e| &e.params)
}

/// The object `n` is a detail of, by its parameters.
pub fn source_of(n: &Node) -> Option<NodeId> {
    detail_of(n)?.get("source").and_then(Value::as_u64).map(NodeId)
}

/// What one 3D object takes from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub to: NodeId,
    pub rotation: bool,
    pub lights: bool,
    pub material: bool,
    pub camera: bool,
}

/// The parameters each part of a link stands for.
pub const ROTATION: &[&str] = &["rotateX", "rotateY", "rotateZ", "spin", "spinAxis"];
pub const LIGHTS: &[&str] = &[
    "lightAngle",
    "lightHeight",
    "lights",
    "lightColor",
    "lightIntensity",
    "ambient",
    "highlight",
    "highlightSize",
    "lightSoftness",
    "environment",
    "fileLights",
];
pub const MATERIAL: &[&str] = &["material", "opacity", "roughness", "subsurface", "scatterDistance", "emission", "dispersion", "detail"];
pub const CAMERA: &[&str] = &["perspective", "aperture", "focus", "blades"];

impl Link {
    pub fn of(params: &Value) -> Option<Link> {
        let l = params.get("link")?;
        let on = |k: &str| l.get(k).and_then(Value::as_bool).unwrap_or(false);
        let to = NodeId(l.get("to")?.as_u64()?);
        Some(Link { to, rotation: on("rotation"), lights: on("lights"), material: on("material"), camera: on("camera") })
    }

    pub fn to_value(&self) -> Value {
        serde_json::json!({"to": self.to.0, "rotation": self.rotation, "lights": self.lights, "material": self.material, "camera": self.camera})
    }

    /// The parameters it takes from its source.
    pub fn keys(&self) -> impl Iterator<Item = &'static str> + use<> {
        [(self.rotation, ROTATION), (self.lights, LIGHTS), (self.material, MATERIAL), (self.camera, CAMERA)]
            .into_iter()
            .filter(|(on, _)| *on)
            .flat_map(|(_, keys)| keys.iter().copied())
    }

    pub fn takes(&self, key: &str) -> bool {
        self.keys().any(|k| k == key)
    }
}

/// The place in `n`'s effects of the 3D effect that draws it (a solid's, a model's or a scene's: not a detail view, a line
/// in space or splats, which have none of these settings).
pub fn solid_effect(n: &Node) -> Option<usize> {
    n.appearance.effects.iter().rposition(|e| e.id.starts_with("threeD.") && !matches!(e.id.as_str(), DETAIL | "threeD.line" | "threeD.splats"))
}

/// The link of `n`, a 3D object that follows another.
pub fn link_of(n: &Node) -> Option<Link> {
    Link::of(&n.appearance.effects.get(solid_effect(n)?)?.params)
}

/// Does `n` follow another 3D object: a detail view, or an object linked to one?
pub fn is_linked(n: &Node) -> bool {
    detail_of(n).is_some() || link_of(n).is_some()
}

/// The object `n` depends on, whichever way.
fn follows(n: &Node) -> Option<NodeId> {
    source_of(n).or_else(|| link_of(n).map(|l| l.to))
}

/// The chain of links from `from` on (without `from`), ending at an object that follows none, or where it would come
/// round.
pub fn chain(doc: &Document, from: NodeId) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = vec![];
    let mut at = from;
    while let Some(next) = doc.node(at).and_then(link_of).map(|l| l.to) {
        if out.contains(&next) {
            break;
        }
        out.push(next);
        at = next;
    }
    out
}

/// Why `id` can't follow `to`: the link would lead back to it.
pub fn refuse_loop(doc: &Document, id: NodeId, to: NodeId) -> Result<(), String> {
    if id == to {
        return Err("an object can't follow itself".into());
    }
    let on = chain(doc, to);
    let Some(k) = on.iter().position(|n| *n == id) else { return Ok(()) };
    let through =
        if k == 0 { String::new() } else { format!(" (through {})", on[..k].iter().map(|n| n.0.to_string()).collect::<Vec<_>>().join(", ")) };
    Err(format!("{} already follows {}{through}: linking {} to {} would make a loop. Unlink one of them first", to.0, id.0, id.0, to.0))
}

/// An effect's parameters with its defaults filled in: the effects live above this crate ([`set_defaults`]).
pub type Defaults = fn(&str, &Value) -> Value;

static DEFAULTS: std::sync::OnceLock<Defaults> = std::sync::OnceLock::new();

/// Set how a source's unset parameters read (the engine does, once; later calls change nothing).
pub fn set_defaults(f: Defaults) {
    let _ = DEFAULTS.set(f);
}

/// Write what `link` takes from `source`'s 3D effect into `params` → whether any changed.
fn take(link: &Link, source: &Node, params: &mut Value) -> bool {
    let Some(e) = solid_effect(source).and_then(|k| source.appearance.effects.get(k)) else { return false };
    let from = DEFAULTS.get().map_or_else(|| e.params.clone(), |f| f(&e.id, &e.params));
    let Some(to) = params.as_object_mut() else { return false };
    let mut changed = false;
    for key in link.keys() {
        let value = from.get(key).filter(|v| !v.is_null());
        // a model's `detail` is a number, how finely it is drawn: a surface pattern alone is material
        if key == "detail" && (value.is_some_and(|v| !v.is_object()) || to.get(key).is_some_and(Value::is_number)) {
            continue;
        }
        if to.get(key).filter(|v| !v.is_null()) == value {
            continue;
        }
        match value {
            Some(v) => to.insert(key.to_string(), v.clone()),
            None => to.remove(key),
        };
        changed = true;
    }
    changed
}

/// Bring every object that follows another up to date, a source before what follows it → whether any changed.
fn follow_links(doc: &mut Document) -> bool {
    let mut links: Vec<(NodeId, Link)> = vec![];
    doc.walk(|n| links.extend(link_of(n).map(|l| (n.id, l))));
    if links.is_empty() {
        return false;
    }
    // sources first; a loop (only a file can hold one) is followed no further than once round
    let mut order: Vec<usize> = Vec::with_capacity(links.len());
    let by_id: HashMap<NodeId, usize> = links.iter().enumerate().map(|(i, (id, _))| (*id, i)).collect();
    let mut done = vec![false; links.len()];
    for i in 0..links.len() {
        let (mut stack, mut at) = (vec![], Some(i));
        while let Some(k) = at.filter(|k| !done[*k]) {
            done[k] = true;
            stack.push(k);
            at = by_id.get(&links[k].1.to).copied();
        }
        order.extend(stack.into_iter().rev());
    }
    let mut changed = false;
    for (id, link) in order.into_iter().filter_map(|i| links.get(i)) {
        let Some(source) = arc_of(doc, link.to).filter(|s| s.id != *id) else { continue };
        let Some((k, mut params)) = doc.node(*id).and_then(|n| solid_effect(n).and_then(|k| Some((k, n.appearance.effects.get(k)?.params.clone()))))
        else {
            continue;
        };
        if take(link, &source, &mut params)
            && let Some(e) = doc.node_mut(*id).and_then(|n| n.appearance.effects.get_mut(k))
        {
            e.params = params;
            changed = true;
        }
    }
    changed
}

/// Which kinds of objects that follow others `doc` holds, found in one walk (most documents hold none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Followers {
    pub on_path: bool,
    pub connectors: bool,
    pub linked: bool,
}

pub fn followers(doc: &Document) -> Followers {
    let mut f = Followers::default();
    doc.walk(|n| {
        f.on_path |= n.on_path.is_some();
        f.connectors |= n.connector.is_some();
        f.linked |= follows(n).is_some();
    });
    f
}

/// Does `doc` hold linked objects?
pub fn any(doc: &Document) -> bool {
    let mut found = false;
    doc.walk(|n| found |= follows(n).is_some());
    found
}

/// Can `detail` be drawn from `source`? Not from itself, from a detail view, or from a group it is in: its picture
/// would hold itself.
pub fn can_link(source: &Node, detail: NodeId) -> Result<(), &'static str> {
    if source.id == detail {
        return Err("an object can't be a detail of itself");
    }
    let (mut holds, mut nested) = (false, false);
    source.walk(&mut |n| {
        holds |= n.id == detail;
        nested |= detail_of(n).is_some();
    });
    if holds {
        return Err("the detail view is inside that object: its picture would hold itself");
    }
    if nested {
        return Err("that object is, or holds, a detail view: link to the 3D object it shows instead");
    }
    Ok(())
}

/// The object `id` as the layer tree holds it.
fn arc_of(doc: &Document, id: NodeId) -> Option<Arc<Node>> {
    fn find(nodes: &[Arc<Node>], id: NodeId) -> Option<Arc<Node>> {
        nodes.iter().find_map(|n| if n.id == id { Some(n.clone()) } else { n.children().and_then(|c| find(c, id)) })
    }
    find(&doc.layers, id)
}

/// Hand every linked object of `doc` its source as it is now: → whether any changed. Objects whose source didn't change
/// are left alone, the same `Arc`s as before.
pub fn refresh(doc: &mut Document) -> bool {
    // (settings first: a detail view then holds its source with what the source itself follows)
    let mut changed = follow_links(doc);
    let mut work: Vec<(NodeId, NodeId)> = vec![];
    doc.walk(|n| work.extend(source_of(n).map(|s| (n.id, s))));
    for (id, source) in work {
        let found = arc_of(doc, source).filter(|s| can_link(s, id).is_ok());
        let now = doc.node(id).and_then(|n| n.linked.as_deref());
        let next = match (found, now) {
            (Some(s), Some(l)) if l.state == State::Live && Arc::ptr_eq(&s, &l.node) => continue,
            (Some(node), _) => Linked { node, state: State::Live },
            (None, Some(l)) if l.state == State::Live => Linked { node: l.node.clone(), state: State::Gone },
            (None, _) => continue,
        };
        if let Some(n) = doc.node_mut(id) {
            n.linked = Some(Box::new(next));
            changed = true;
        }
    }
    changed
}

/// Copies just made of `originals` (each with its copy's id, in `doc`) point at the copies of their sources, when those
/// were copied with them; the others go on following the original. With `foreign` (pasted from another document) a
/// source that didn't come along is let go: its id would name some other object here.
pub fn join_copies(doc: &mut Document, copies: &[(&Node, NodeId)], foreign: bool) {
    fn pair(a: &Node, b: &Node, out: &mut HashMap<NodeId, NodeId>, linked: &mut Vec<NodeId>) {
        out.insert(a.id, b.id);
        if follows(b).is_some() {
            linked.push(b.id);
        }
        for (x, y) in a.children().into_iter().flatten().zip(b.children().into_iter().flatten()) {
            pair(x, y, out, linked);
        }
    }
    if !copies.iter().any(|(n, _)| {
        let mut any = false;
        n.walk(&mut |n| any |= follows(n).is_some());
        any
    }) {
        return;
    }
    let (mut ids, mut linked) = (HashMap::new(), vec![]);
    for (original, copy) in copies {
        if let Some(c) = doc.node(*copy) {
            pair(original, c, &mut ids, &mut linked);
        }
    }
    for id in linked {
        let Some(n) = doc.node_mut(id) else { continue };
        let Some(source) = follows(n) else { continue };
        let to = match ids.get(&source) {
            Some(copy) => Value::from(copy.0),
            None if foreign => Value::Null,
            None => continue,
        };
        if to.is_null()
            && let Some(l) = &mut n.linked
        {
            l.state = State::Gone;
        }
        let solid = solid_effect(n);
        for (k, e) in n.appearance.effects.iter_mut().enumerate() {
            let Some(o) = e.params.as_object_mut() else { continue };
            if e.id == DETAIL {
                o.insert("source".into(), to.clone());
            } else if Some(k) == solid && o.contains_key("link") {
                match o.get_mut("link").and_then(Value::as_object_mut) {
                    Some(l) if !to.is_null() => l.insert("to".into(), to.clone()),
                    _ => o.remove("link"),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{Appearance, Effect};

    fn doc() -> (Document, NodeId, NodeId) {
        let mut d = Document::new(300.0, 200.0);
        let square = |x: f64| splinx_geom::shapes::rectangle(kurbo::Rect::new(x, 10.0, x + 50.0, 60.0));
        let (a, b) = (d.alloc_id(), d.alloc_id());
        let mut solid = Node::path(a, square(10.0), Appearance::default());
        solid.appearance.effects.push(Effect { id: "threeD.extrude".into(), params: json!({"rotateY": 10}), visible: true });
        let mut detail = Node::path(b, square(100.0), Appearance::default());
        detail.appearance.effects.push(Effect { id: DETAIL.into(), params: json!({"source": a.0}), visible: true });
        let layer = d.layers[0].id;
        d.insert(Some(layer), usize::MAX, solid).unwrap();
        d.insert(Some(layer), usize::MAX, detail).unwrap();
        refresh(&mut d);
        (d, a, b)
    }

    #[test]
    fn a_detail_holds_the_very_object_the_document_draws() {
        let (mut d, a, b) = doc();
        let held = |d: &Document| d.node(b).unwrap().linked.clone().unwrap();
        assert!(Arc::ptr_eq(&held(&d).node, &arc_of(&d, a).unwrap()));
        assert!(!refresh(&mut d), "nothing changed: nothing is made anew");
        d.node_mut(a).unwrap().appearance.effects[0].params["rotateY"] = json!(40);
        assert!(refresh(&mut d));
        assert_eq!(held(&d).node.appearance.effects[0].params["rotateY"], 40);
        assert!(Arc::ptr_eq(&held(&d).node, &arc_of(&d, a).unwrap()));
    }

    #[test]
    fn a_deleted_source_leaves_its_last_look_and_only_then_is_it_saved() {
        let (mut d, a, b) = doc();
        assert!(!serde_json::to_string(&d).unwrap().contains("\"linked\""), "a live link is not written twice");
        let gone = d.remove(a).unwrap();
        refresh(&mut d);
        assert_eq!(d.node(b).unwrap().linked.as_ref().unwrap().state, State::Gone);
        let mut back: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        refresh(&mut back);
        let l = back.node(b).unwrap().linked.clone().unwrap();
        assert_eq!((l.state, l.node.id), (State::Gone, a));
        // the source back again (an undo elsewhere, a paste): live again
        let layer = back.layers[0].id;
        back.insert(Some(layer), 0, (*gone).clone()).unwrap();
        refresh(&mut back);
        assert_eq!(back.node(b).unwrap().linked.as_ref().unwrap().state, State::Live);
    }

    fn solid(d: &mut Document, params: Value) -> NodeId {
        let id = d.alloc_id();
        let mut n = Node::path(id, splinx_geom::shapes::rectangle(kurbo::Rect::new(0.0, 0.0, 9.0, 9.0)), Appearance::default());
        n.appearance.effects.push(Effect { id: "threeD.extrude".into(), params, visible: true });
        let layer = d.layers[0].id;
        d.insert(Some(layer), usize::MAX, n).unwrap();
        id
    }

    #[test]
    fn a_follower_takes_the_parts_it_is_linked_by_through_a_chain() {
        let mut d = Document::new(300.0, 200.0);
        // made in the order that would leave the last one a step behind
        let c = solid(&mut d, json!({"rotateY": 1, "lightAngle": 1, "depth": 7}));
        let b = solid(&mut d, json!({"rotateY": 2, "lightAngle": 2, "opacity": 40}));
        let a = solid(&mut d, json!({"rotateY": 30, "lightAngle": 200, "material": "metal"}));
        let link = |d: &mut Document, id: NodeId, l: Link| d.node_mut(id).unwrap().appearance.effects[0].params["link"] = l.to_value();
        let base = Link { to: a, rotation: true, lights: false, material: true, camera: false };
        link(&mut d, b, base);
        link(&mut d, c, Link { to: b, lights: true, material: false, ..base });
        assert!(followers(&d).linked && refresh(&mut d) && !refresh(&mut d));
        let p = |d: &Document, id: NodeId| d.node(id).unwrap().appearance.effects[0].params.clone();
        let (pb, pc) = (p(&d, b), p(&d, c));
        assert_eq!((&pb["rotateY"], &pb["lightAngle"], &pb["material"]), (&json!(30), &json!(2), &json!("metal")));
        assert!(pb.get("opacity").is_none(), "unset in the source: unset here");
        assert_eq!((&pc["rotateY"], &pc["lightAngle"], &pc["depth"], pc.get("material")), (&json!(30), &json!(2), &json!(7), None));
        // loops: named, and a file that holds one still opens
        assert_eq!(chain(&d, c), [b, a]);
        assert!(refuse_loop(&d, a, c).unwrap_err().contains("through"));
        assert!(refuse_loop(&d, a, b).is_err() && refuse_loop(&d, a, a).is_err() && refuse_loop(&d, c, a).is_ok());
        link(&mut d, a, Link { to: c, ..base });
        refresh(&mut d);
        assert_eq!(chain(&d, a).len(), 3);
        // the source gone: what it gave stays
        let mut e = d.clone();
        e.remove(a).unwrap();
        refresh(&mut e);
        assert_eq!(p(&e, b)["rotateY"], 30);
    }

    #[test]
    fn a_detail_never_shows_itself() {
        let (mut d, _, b) = doc();
        let layer = d.layers[0].id;
        assert!(can_link(d.node(layer).unwrap(), b).is_err(), "inside the group it would show");
        assert!(can_link(d.node(b).unwrap(), NodeId(77)).is_err(), "a detail of a detail");
        assert!(can_link(d.node(b).unwrap(), b).is_err());
        d.node_mut(b).unwrap().appearance.effects[0].params["source"] = json!(b.0);
        refresh(&mut d);
        assert_eq!(d.node(b).unwrap().linked.as_ref().unwrap().state, State::Gone, "a file that says so is not followed");
    }
}
