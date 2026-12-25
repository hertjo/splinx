//! Links between 3D objects: an object drawn from another one keeps that other object at hand, so everything that
//! draws it (the canvas, every exporter, thumbnails) works from the object alone, and both always show the same state.
//!
//! A Detail View (effect [`DETAIL`]) names its source by id in its parameters (`source`). [`refresh`] hands it the
//! source object itself ([`Linked`], the very `Arc` in the layer tree) after every edit, after every posed animation
//! frame and when a document opens. Nothing polls and nothing is copied: the frame that draws a turned source draws the
//! detail from the same turned object.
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
        f.linked |= detail_of(n).is_some();
    });
    f
}

/// Does `doc` hold linked objects?
pub fn any(doc: &Document) -> bool {
    let mut found = false;
    doc.walk(|n| found |= detail_of(n).is_some());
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
    let mut work: Vec<(NodeId, NodeId)> = vec![];
    doc.walk(|n| work.extend(source_of(n).map(|s| (n.id, s))));
    let mut changed = false;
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
        if source_of(b).is_some() {
            linked.push(b.id);
        }
        for (x, y) in a.children().into_iter().flatten().zip(b.children().into_iter().flatten()) {
            pair(x, y, out, linked);
        }
    }
    if !copies.iter().any(|(n, _)| {
        let mut any = false;
        n.walk(&mut |n| any |= source_of(n).is_some());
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
        let Some(source) = source_of(n) else { continue };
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
        for e in n.appearance.effects.iter_mut().filter(|e| e.id == DETAIL) {
            if let Some(o) = e.params.as_object_mut() {
                o.insert("source".into(), to.clone());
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
