//! Frames that share what didn't change: a [`PoseCache`] poses a document's animation frame after frame and gives
//! back the very same `Arc`s for every object (and every group and layer above it) that looks exactly as it did in
//! the frame before.
//!
//! [`crate::animation::Animation::frame`] copies each animated object and the groups above it, so every frame is
//! made of new nodes even while most of the animation holds still. The renderer keys its caches (geometry, stroke
//! outlines, text layout, effect art) by node pointer, so new nodes are drawn from scratch. The cache compares each
//! newly posed node with the one it posed last time, children first: an equal node is swapped back for the old
//! `Arc`, and a group or layer whose children all came back, and whose own fields are equal, comes back too. A frame
//! in which nothing moved is then the previous frame, pointer for pointer: [`Posed::unchanged`] says so, so a
//! renderer can reuse the pixels and an exporter can write the frame again without drawing it.
//!
//! Comparison is by content, so the cache is always right: an edit to the document or the animation simply makes
//! the edited objects compare unequal. There is nothing to invalidate.

use std::sync::Arc;

use crate::animation::Animation;
use crate::{Document, Node};

/// A posed frame, and whether it is the previous one again.
pub struct Posed {
    pub doc: Document,
    /// Every layer is the previous frame's own `Arc`: nothing in the picture changed.
    pub unchanged: bool,
}

/// The last frame posed, to share its nodes with the next.
#[derive(Default)]
pub struct PoseCache {
    prev: Option<Vec<Arc<Node>>>,
    /// Frames posed, and frames that were the previous one again (for measuring).
    pub posed: u64,
    pub repeated: u64,
    /// Frames as the document camera shows them ([`Animation::through_camera`]): rendered frames and exports.
    pub camera: bool,
}

impl PoseCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// A cache whose frames are seen through the document camera, as rendered frames and exports are.
    pub fn through_camera() -> Self {
        Self { camera: true, ..Self::default() }
    }

    /// `anim` at `t` on the rest pose `doc`, sharing every unchanged node with the frame posed before.
    pub fn pose(&mut self, anim: &Animation, doc: &Document, t: f64) -> Posed {
        let mut out = anim.frame(doc, t);
        // particles (before clips, so particles that are clip instances play)
        anim.add_particles(doc, &mut out, t);
        // instances of animated symbols play their clips
        crate::clips::expand(&mut out, doc, t);
        // echo trails: copies of moving objects as they were a moment before
        anim.add_echoes(doc, &mut out, t);
        // track mattes: objects shown through other live objects
        anim.apply_mattes(&mut out);
        // connectors joined to what moved
        crate::connector::follow(&mut out);
        if self.camera {
            anim.through_camera(doc, &mut out, t);
        }
        // detail views are drawn from their sources as this frame has them
        crate::three_link::refresh(&mut out);
        let unchanged = match &self.prev {
            Some(prev) => share_list(&mut out.layers, prev),
            None => false,
        };
        self.prev = Some(out.layers.clone());
        self.posed += 1;
        self.repeated += u64::from(unchanged);
        Posed { doc: out, unchanged }
    }
}

/// Share what can be shared between `new` and `old`, in place → are they now the same `Arc`s throughout?
fn share_list(new: &mut [Arc<Node>], old: &[Arc<Node>]) -> bool {
    if new.len() != old.len() {
        return false;
    }
    let mut all = true;
    for (n, o) in new.iter_mut().zip(old) {
        all &= share(n, o);
    }
    all
}

/// Make `n` the `Arc` of `o` when they are equal → whether it now is.
fn share(n: &mut Arc<Node>, o: &Arc<Node>) -> bool {
    if Arc::ptr_eq(n, o) {
        return true;
    }
    if n.id != o.id {
        return false;
    }
    match (n.children().is_some(), o.children()) {
        (true, Some(old_children)) => {
            let same = {
                let kids = Arc::make_mut(n).children_mut().map(|c| share_list(c, old_children)).unwrap_or(false);
                kids && shallow_eq(n, o)
            };
            if same {
                *n = o.clone();
            }
            same
        }
        (false, None) if **n == **o => {
            *n = o.clone();
            true
        }
        _ => false,
    }
}

/// Are two groups (or layers) equal apart from their children (which the caller compared by pointer)?
fn shallow_eq(a: &Node, b: &Node) -> bool {
    let strip = |n: &Node| {
        let mut c = n.clone();
        if let Some(ch) = c.children_mut() {
            ch.clear();
        }
        c
    };
    strip(a) == strip(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AnimValue, Ease, Prop};
    use crate::{Appearance, NodeId};
    use splinx_color::{Color, Paint};
    use splinx_geom::shapes;

    fn doc() -> (Document, Vec<NodeId>) {
        let mut d = Document::new(300.0, 100.0);
        let layer = d.layers[0].id;
        let mut ids = vec![];
        for k in 0..3 {
            let id = d.alloc_id();
            let look = Appearance::basic(Paint::solid(Color::rgb(0.0, 0.0, 1.0)), Paint::None, 0.0);
            let x = 20.0 + 100.0 * f64::from(k);
            d.insert(Some(layer), usize::MAX, Node::path(id, shapes::rectangle(kurbo::Rect::new(x, 40.0, x + 20.0, 60.0)), look)).unwrap();
            ids.push(id);
        }
        (d, ids)
    }

    #[test]
    fn nodes_that_hold_still_keep_their_arcs_and_a_still_frame_is_the_last_one() {
        let (doc, ids) = doc();
        // the first object moves from 0 to 1 s and then holds; the second holds from the start (one key)
        let mut a = Animation::default();
        a.track_mut(ids[0], &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(ids[0], &Prop::X).set(1.0, AnimValue::Number(50.0), None);
        a.track_mut(ids[1], &Prop::Y).set(0.0, AnimValue::Number(10.0), None);
        let mut c = PoseCache::new();
        let f0 = c.pose(&a, &doc, 0.5);
        assert!(!f0.unchanged, "the first frame");
        let f1 = c.pose(&a, &doc, 0.6);
        assert!(!f1.unchanged, "the first object moved");
        let still = |f: &Posed, g: &Posed, id: NodeId| {
            let find = |p: &Posed| p.doc.layers[0].children().unwrap().iter().find(|n| n.id == id).cloned().unwrap();
            Arc::ptr_eq(&find(f), &find(g))
        };
        assert!(still(&f0, &f1, ids[1]), "the held object is the same Arc");
        assert!(still(&f0, &f1, ids[2]), "an object that isn't animated at all too");
        assert!(!still(&f0, &f1, ids[0]));
        // past the last key nothing moves: the whole frame comes back
        let f2 = c.pose(&a, &doc, 1.5);
        let f3 = c.pose(&a, &doc, 2.5);
        assert!(!f2.unchanged && f3.unchanged);
        assert!(Arc::ptr_eq(&f2.doc.layers[0], &f3.doc.layers[0]));
        assert_eq!((c.posed, c.repeated), (4, 1));
        // the frames are still right: sharing never changes what is drawn
        assert_eq!(f3.doc, a.frame(&doc, 2.5));
        // an edit to the rest pose is seen at once (by content, nothing to invalidate)
        let mut edited = doc.clone();
        edited.node_mut(ids[2]).unwrap().opacity = 0.5;
        let f4 = c.pose(&a, &edited, 2.5);
        assert!(!f4.unchanged);
        assert_eq!(f4.doc, a.frame(&edited, 2.5));
    }
}
