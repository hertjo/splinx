//! Objects on Path widgets: with one Objects on Path group selected, the Selection and Direct
//! Selection tools show a small ring on the point where each object sits, and a diamond (Move
//! All) beside the first object. Dragging a ring slides that object alone along the path
//! (`object.onPath.moveMember`); dragging the diamond slides them all, keeping the distances
//! between them (`object.onPath.slide`). Both preview live and land as one undo step; the arc
//! length shows next to the pointer. The canvas draws the widgets from the same geometry.

use serde_json::json;
use splinx_doc::onpath::{Measured, ObjectsOnPath, attachable, normal};
use splinx_doc::{Document, NodeId, Selection};
use splinx_geom::Point;

use crate::{Action, Overlay, ToolContext};

/// The Move All diamond sits this far (screen px) from the first object's point, on the right of
/// the direction of travel (the side away from a positive offset).
const MOVE_ALL_PX: f64 = 18.0;
/// How near (screen px) the pointer must be to hit a widget.
const HIT_PX: f64 = 6.0;

/// The widgets of a selection that is exactly one Objects on Path group.
#[derive(Clone, Debug)]
pub struct OnPathWidgets {
    pub group: NodeId,
    /// Each object's id and the point it sits on (on the path, before the normal offset).
    pub members: Vec<(NodeId, Point)>,
    /// Where the Move All diamond is drawn.
    pub move_all: Point,
    /// Each object's arc length, in order.
    lengths: Vec<f64>,
}

impl OnPathWidgets {
    /// The widgets at `zoom` (screen px per point), if the selection is one Objects on Path group.
    pub fn of(doc: &Document, selection: &Selection, zoom: f64) -> Option<Self> {
        let [group] = selection.objects[..] else { return None };
        let (rec, m) = record(doc, group)?;
        if rec.members.is_empty() || !doc.is_editable(group) {
            return None;
        }
        let lengths = rec.lengths(m.length(), m.closed());
        let members: Vec<(NodeId, Point)> = rec.members.iter().zip(&lengths).map(|(mem, s)| (mem.id, m.at(*s).0)).collect();
        let first = lengths.iter().copied().fold(f64::INFINITY, f64::min);
        let (p, dir) = m.at(if first.is_finite() { first } else { 0.0 });
        let side = if rec.offset > 0.0 { -1.0 } else { 1.0 };
        let move_all = p - normal(dir) * (side * MOVE_ALL_PX / zoom.max(1e-6));
        Some(Self { group, members, move_all, lengths })
    }

    /// What `p` is over: `Some(Some(i))` the ring of object `i`, `Some(None)` Move All.
    fn hit(&self, p: Point, tol: f64) -> Option<Option<usize>> {
        let ring = (0..self.members.len())
            .filter(|i| self.members[*i].1.distance(p) <= tol)
            .min_by(|a, b| self.members[*a].1.distance(p).total_cmp(&self.members[*b].1.distance(p)));
        if let Some(i) = ring {
            return Some(Some(i));
        }
        (self.move_all.distance(p) <= tol).then_some(None)
    }
}

/// The record and measured path of the Objects on Path group `g`.
fn record(doc: &Document, g: NodeId) -> Option<(ObjectsOnPath, Measured)> {
    let n = doc.node(g)?;
    let rec = n.on_path.as_deref()?.clone();
    let path = n.children()?.iter().find(|c| c.id == rec.path)?;
    let (_, m) = attachable(path)?;
    Some((rec, m))
}

/// Is `p` over an Objects on Path widget the active tool would drag?
pub fn over_widget(cx: &ToolContext, p: Point) -> bool {
    OnPathWidgets::of(cx.doc, cx.selection, cx.zoom).and_then(|w| w.hit(p, cx.tol(HIT_PX))).is_some()
}

/// Dragging an Objects on Path widget.
#[derive(Clone, Copy, Debug)]
pub struct OnPathDrag {
    group: NodeId,
    /// The object whose ring is dragged; `None`: Move All.
    member: Option<(NodeId, f64)>,
    /// Arc length of the press on the path.
    from: f64,
    start: Point,
    began: bool,
    /// Arc length now (the object's, or the first object's for Move All).
    shown: f64,
    at: Point,
    len: f64,
    closed: bool,
}

impl OnPathDrag {
    /// Start a drag when `p` is on a widget of the selection.
    pub fn hit(cx: &ToolContext, p: Point) -> Option<Self> {
        let w = OnPathWidgets::of(cx.doc, cx.selection, cx.zoom)?;
        let which = w.hit(p, cx.tol(HIT_PX))?;
        let (_, m) = record(cx.doc, w.group)?;
        let member = which.map(|i| (w.members[i].0, w.lengths[i]));
        let first = w.lengths.iter().copied().fold(f64::INFINITY, f64::min);
        Some(Self {
            group: w.group,
            member,
            from: m.nearest(p),
            start: p,
            began: false,
            shown: member.map_or(first, |(_, s)| s),
            at: p,
            len: m.length(),
            closed: m.closed(),
        })
    }

    /// The pointer's travel along the path from the press, the shorter way round a closed path.
    fn travel(&self, cx: &ToolContext, p: Point) -> Option<f64> {
        let (_, m) = record(cx.doc, self.group)?;
        let mut d = m.nearest(p) - self.from;
        if self.closed && d.abs() > self.len / 2.0 {
            d -= d.signum() * self.len;
        }
        Some(d)
    }

    pub fn drag(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        let mut out = vec![];
        if !self.began {
            if p.distance(self.start) < cx.tol(3.0) {
                return out;
            }
            self.began = true;
            out.push(Action::Begin(if self.member.is_some() { "Move Object on Path" } else { "Move All on Path" }.into()));
        }
        self.at = p;
        let Some(d) = self.travel(cx, p) else { return out };
        match self.member {
            Some((id, s0)) => {
                let s = s0 + d;
                let s = if self.closed { splinx_doc::onpath::wrap(s, self.len) } else { s.clamp(0.0, self.len) };
                self.shown = s;
                out.push(Action::Preview("object.onPath.moveMember".into(), json!({ "member": id.0, "at": s })));
            }
            None => {
                out.push(Action::Preview("object.onPath.slide".into(), json!({ "ids": [self.group.0], "by": d })));
                if let Some((mut rec, m)) = record(cx.doc, self.group) {
                    rec.slide(d, m.length(), m.closed());
                    self.shown = rec.lengths(m.length(), m.closed()).into_iter().fold(f64::INFINITY, f64::min);
                }
            }
        }
        out
    }

    pub fn finish(self) -> Vec<Action> {
        if self.began { vec![Action::Commit] } else { vec![] }
    }

    /// The arc length next to the pointer.
    pub fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        if !self.began || !self.shown.is_finite() {
            return vec![];
        }
        vec![Overlay::Measure { p: self.at, text: format!("Along: {}", cx.len(self.shown)) }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use crate::{PointerEvent, PointerKind};
    use splinx_doc::onpath::ObjectsOnPath;
    use splinx_doc::{Appearance, Node};
    use splinx_geom::{Rect, shapes};
    use std::sync::Arc;

    /// A group of a 300 pt line from (100, 200) and two squares on it at 0 and 150 pt.
    fn doc() -> (Document, NodeId, [NodeId; 2]) {
        let mut d = Document::new(500.0, 400.0);
        let l = d.layers[0].id;
        let (pid, a, b, g) = (d.alloc_id(), d.alloc_id(), d.alloc_id(), d.alloc_id());
        let line = Node::path(pid, shapes::line(Point::new(100.0, 200.0), Point::new(400.0, 200.0)), Appearance::default_art());
        let sq = |id, x: f64| Node::path(id, shapes::rectangle(Rect::new(x - 5.0, 195.0, x + 5.0, 205.0)), Appearance::default_art());
        let mut rec = ObjectsOnPath::new(pid, &[a, b]);
        rec.spacing = Some(150.0);
        let mut grp = Node::group(g, vec![Arc::new(line), Arc::new(sq(a, 100.0)), Arc::new(sq(b, 250.0))]);
        grp.on_path = Some(Box::new(rec));
        splinx_doc::onpath::place(&mut grp);
        d.insert(Some(l), 0, grp).unwrap();
        (d, g, [a, b])
    }

    fn selected(id: NodeId) -> Selection {
        let mut s = Selection::default();
        s.add(id);
        s
    }

    #[test]
    fn rings_sit_on_each_object_and_dragging_one_slides_it_alone() {
        let (d, g, [_, b]) = doc();
        let s = selected(g);
        let p = paint();
        let cx = cx(&d, &s, &p);
        let w = OnPathWidgets::of(&d, &s, 1.0).unwrap();
        assert_eq!(w.members.iter().map(|m| m.1).collect::<Vec<_>>(), [Point::new(100.0, 200.0), Point::new(250.0, 200.0)]);
        assert!(over_widget(&cx, Point::new(250.0, 202.0)));
        let mut t = crate::create("selection");
        assert!(t.pointer(&cx, &PointerEvent::new(PointerKind::Down, 250.0, 200.0)).is_empty());
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 300.0, 230.0));
        assert_eq!(a[0], Action::Begin("Move Object on Path".into()));
        assert_eq!(a[1], Action::Preview("object.onPath.moveMember".into(), json!({"member": b.0, "at": 200.0})));
        assert!(t.overlays(&cx).iter().any(|o| matches!(o, Overlay::Measure { text, .. } if text == "Along: 200.00 pt")));
        // Past the end it stops at the end.
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 900.0, 200.0));
        assert_eq!(a[0], Action::Preview("object.onPath.moveMember".into(), json!({"member": b.0, "at": 300.0})));
        assert_eq!(t.pointer(&cx, &PointerEvent::new(PointerKind::Up, 900.0, 200.0)), vec![Action::Commit]);
    }

    #[test]
    fn the_move_all_diamond_slides_every_object() {
        let (d, g, _) = doc();
        let s = selected(g);
        let p = paint();
        let cx = cx(&d, &s, &p);
        let w = OnPathWidgets::of(&d, &s, 1.0).unwrap();
        // On the right of the direction of travel: below a line heading right.
        assert!(w.move_all.distance(Point::new(100.0, 218.0)) < 1e-9, "{:?}", w.move_all);
        let mut t = crate::create("selection");
        t.pointer(&cx, &PointerEvent::new(PointerKind::Down, 100.0, 218.0));
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 140.0, 218.0));
        assert_eq!(a[0], Action::Begin("Move All on Path".into()));
        assert_eq!(a[1], Action::Preview("object.onPath.slide".into(), json!({"ids": [g.0], "by": 40.0})));
        // Nothing selected, or a plain group: no widgets.
        assert!(OnPathWidgets::of(&d, &Selection::default(), 1.0).is_none());
    }
}
