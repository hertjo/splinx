//! Objects on Path: objects attached to a path that slide along it.
//!
//! An Objects on Path group is an ordinary group ([`NodeKind::Group`]) whose [`Node::on_path`]
//! holds an [`ObjectsOnPath`] record. One child is the path; the record lists the attached
//! objects in their order along it. The group draws, hits, saves and exports as a group: the
//! record only says where each object goes. [`place`] puts the reference point of every object
//! ([`ObjectsOnPath::pivot`]) on the path, spaced by arc length ([`layout`]) from
//! [`ObjectsOnPath::start`], shifted [`ObjectsOnPath::offset`] along the normal and, with
//! [`ObjectsOnPath::align`], turned to the tangent there. An object with its own position
//! ([`Member::at`]) sits at that arc length instead, so markers can stand at exact distances.
//!
//! The engine calls [`refresh`] after every edit: editing the path moves the objects, an object
//! moved on its own goes back to its place, and objects that leave the group leave the record.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use splinx_geom::{Affine, PathData, Point, Vec2};

use crate::blend::Spine;
use crate::{Document, Node, NodeId, NodeKind};

/// The centre of the nine reference points.
pub const CENTER: u8 = 4;

fn center() -> u8 {
    CENTER
}

fn yes() -> bool {
    true
}

/// What makes a group an Objects on Path group (see the module docs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectsOnPath {
    /// The child of the group that is the path.
    pub path: NodeId,
    /// The attached objects, in their order along the path.
    #[serde(default)]
    pub members: Vec<Member>,
    /// The reference point of each object that sits on the path, 0 to 8, row by row from the
    /// top left of its bounds in its own frame (4: the centre).
    #[serde(default = "center")]
    pub pivot: u8,
    /// Degrees each object is turned counter-clockwise from upright on the path.
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub rotate: f64,
    /// Rotate with path: each object's x axis follows the tangent where it sits. Off, the
    /// objects keep the page's axes (turned by [`Self::rotate`] only).
    #[serde(default = "yes", skip_serializing_if = "crate::skip::is_true")]
    pub align: bool,
    /// The arc length (points) from one object's reference point to the next one's. `None`
    /// (Auto) spreads them evenly ([`layout`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// The arc length (points) from the path's first anchor to the first object.
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub start: f64,
    /// Distance (points) from the path along its normal: to the left of the direction of travel
    /// as seen on the page (negative: to the right), so labels can sit beside a curve.
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub offset: f64,
}

/// An object attached to the path of an Objects on Path group.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: NodeId,
    /// The object's frame, mapped to the document: its art is drawn in this frame.
    pub frame: Affine,
    /// The angle the frame is turned by (radians, the document's axes).
    #[serde(default)]
    pub angle: f64,
    /// Its own arc length along the path (points), set by dragging its widget or by
    /// `object.onPath.place`; `None`: where the spacing puts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
}

impl Member {
    /// An object as it is drawn now: in the page's axes.
    pub fn new(id: NodeId) -> Self {
        Self { id, frame: Affine::IDENTITY, angle: 0.0, at: None }
    }
}

impl ObjectsOnPath {
    /// A record for `members` (in their order along the path) attached to `path`.
    pub fn new(path: NodeId, members: &[NodeId]) -> Self {
        Self {
            path,
            members: members.iter().map(|id| Member::new(*id)).collect(),
            pivot: CENTER,
            rotate: 0.0,
            align: true,
            spacing: None,
            start: 0.0,
            offset: 0.0,
        }
    }

    /// The group was transformed by `a`: the frames go with it, and the distances along the path
    /// scale by the transform's mean scale (a move leaves them alone).
    pub fn transform(&mut self, a: Affine) {
        let [a0, a1, a2, a3, _, _] = a.as_coeffs();
        let moves = a0 == 1.0 && a1 == 0.0 && a2 == 0.0 && a3 == 1.0;
        if !moves {
            let k = a.determinant().abs().sqrt();
            if k.is_finite() && k > 0.0 {
                let scaled = |v: f64| Some(v * k).filter(|s| s.is_finite()).unwrap_or(v);
                self.spacing = self.spacing.map(scaled);
                self.start = scaled(self.start);
                self.offset = scaled(self.offset);
                for m in &mut self.members {
                    m.at = m.at.map(scaled);
                }
            }
            if a.determinant() < 0.0 {
                self.rotate = -self.rotate;
                self.offset = -self.offset;
            }
        }
        for m in &mut self.members {
            m.frame = a * m.frame;
            let (sin, cos) = m.angle.sin_cos();
            let (x, y) = (a0 * cos + a2 * sin, a1 * cos + a3 * sin);
            if x.is_finite() && y.is_finite() && (x != 0.0 || y != 0.0) {
                m.angle = y.atan2(x);
            }
        }
    }

    /// Children given new ids (a copy of the group): the path and the objects by their new ids.
    pub fn rename(&mut self, ids: &HashMap<NodeId, NodeId>) {
        let to = |id: NodeId| ids.get(&id).copied().unwrap_or(id);
        self.path = to(self.path);
        for m in &mut self.members {
            m.id = to(m.id);
        }
    }

    /// The arc lengths of the objects on a path of length `len` (closed or not), in order.
    pub fn lengths(&self, len: f64, closed: bool) -> Vec<f64> {
        let n = self.members.len();
        let (s0, gap) = layout(len, closed, n, self.spacing, self.start);
        self.members
            .iter()
            .enumerate()
            .map(|(i, m)| match m.at.filter(|a| a.is_finite()) {
                Some(a) if closed => wrap(a, len),
                Some(a) => a.clamp(0.0, len),
                None => nth_length(len, closed, s0, gap, i),
            })
            .collect()
    }

    /// Slide every object `d` points along a path of length `len`: the start and each object's
    /// own position move together, so the distances between them stay. On an open path the
    /// slide stops where the first or last object would leave an end.
    pub fn slide(&mut self, d: f64, len: f64, closed: bool) {
        if !d.is_finite() {
            return;
        }
        let d = if closed {
            d
        } else {
            let ls = self.lengths(len, closed);
            let lo = ls.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = ls.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if lo.is_finite() { d.clamp(-lo, len - hi) } else { 0.0 }
        };
        let shift = |s: f64| if closed { wrap(s + d, len) } else { (s + d).clamp(0.0, len) };
        for m in &mut self.members {
            m.at = m.at.map(shift);
        }
        self.start = shift(self.start);
    }
}

/// Is `n` an Objects on Path group?
pub fn is_objects_on_path(n: &Node) -> bool {
    matches!(n.kind, NodeKind::Group { .. }) && n.on_path.is_some()
}

/// A path flattened once ([`Spine`]) with its length and whether its first subpath is closed.
pub struct Measured {
    spine: Spine,
    len: f64,
    closed: bool,
}

impl Measured {
    /// `None` for a path without length.
    pub fn new(path: &PathData) -> Option<Self> {
        let spine = Spine::new(path)?;
        let len = spine.length();
        let closed = path.subpaths.first().is_some_and(|s| s.closed);
        (len.is_finite() && len > 1e-9).then_some(Self { spine, len, closed })
    }
    pub fn length(&self) -> f64 {
        self.len
    }
    pub fn closed(&self) -> bool {
        self.closed
    }
    /// Point and tangent angle (radians) at arc length `s`.
    pub fn at(&self, s: f64) -> (Point, f64) {
        self.spine.at_length(s)
    }
    /// The arc length of the point on the path nearest `p`.
    pub fn nearest(&self, p: Point) -> f64 {
        self.spine.nearest(p).0
    }
}

/// The path of `n` when objects can attach to it: a path (not a guide) with length.
pub fn attachable(n: &Node) -> Option<(&PathData, Measured)> {
    match &n.kind {
        NodeKind::Path { path, guide: false, .. } => Some((path, Measured::new(path)?)),
        _ => None,
    }
}

/// Where the first of `n` objects sits along a path of length `len`, and the arc length from
/// each one to the next, for spacing `spacing` (`None`: Auto) from `start`:
/// - on an open path the first object is no further than the end, on a closed one less than once
///   round;
/// - Auto spreads the objects evenly: on an open path the last one is at the end, on a closed one
///   the gaps go all the way round;
/// - a spacing is kept to what the path has room for, so a shorter path draws the objects closer
///   while the value stays.
pub fn layout(len: f64, closed: bool, n: usize, spacing: Option<f64>, start: f64) -> (f64, f64) {
    let start = match (start.is_finite(), closed) {
        (false, _) => 0.0,
        (true, true) => wrap(start, len),
        (true, false) => start.clamp(0.0, len.max(0.0)),
    };
    let room = if closed {
        len / n.max(1) as f64
    } else if n > 1 {
        (len - start) / (n - 1) as f64
    } else {
        0.0
    };
    let room = if room.is_finite() { room.max(0.0) } else { 0.0 };
    match spacing.filter(|g| g.is_finite() && *g >= 0.0) {
        Some(g) => (start, g.min(room)),
        None => (start, room),
    }
}

/// `s` taken round a closed path of length `len`: from 0 up to, not including, `len`.
pub fn wrap(s: f64, len: f64) -> f64 {
    let w = s.rem_euclid(len);
    if w.is_finite() && w < len { w } else { 0.0 }
}

/// The arc length of object `i` from `start`, `gap` apart.
pub fn nth_length(len: f64, closed: bool, start: f64, gap: f64, i: usize) -> f64 {
    let s = start + gap * i as f64;
    if closed { wrap(s, len) } else { s.min(len) }
}

/// The points `n` objects sit on along `path` with their tangent angles (radians), spaced by
/// arc length as [`layout`] gives it.
pub fn stops(path: &PathData, n: usize, spacing: Option<f64>, start: f64) -> Option<Vec<(Point, f64)>> {
    let m = Measured::new(path)?;
    let (s0, gap) = layout(m.len, m.closed, n, spacing, start);
    Some((0..n).map(|i| m.at(nth_length(m.len, m.closed, s0, gap, i))).collect())
}

/// The unit normal to the left of the direction `dir` (radians) as seen on the page, where y
/// points down.
pub fn normal(dir: f64) -> Vec2 {
    Vec2::new(dir.sin(), -dir.cos())
}

/// Where each object of `rec` goes on the measured path: the point (normal offset applied) and
/// the angle its frame turns to (radians, the document's axes).
pub fn targets(rec: &ObjectsOnPath, m: &Measured) -> Vec<(Point, f64)> {
    let tilt = -rec.rotate.to_radians();
    rec.lengths(m.len, m.closed)
        .into_iter()
        .map(|s| {
            let (p, dir) = m.at(s);
            (p + normal(dir) * rec.offset, if rec.align { dir + tilt } else { tilt })
        })
        .collect()
}

/// The frame that puts reference point `pivot` of `n` (drawn in `m`'s frame) at `at`, turned by
/// `angle`; the frame's own scale, shear and reflection stay.
fn placed_frame(n: &Node, m: &Member, pivot: u8, at: Point, angle: f64) -> Option<Affine> {
    let det = m.frame.determinant();
    if !det.is_finite() || det.abs() < 1e-12 || !at.x.is_finite() || !at.y.is_finite() || !angle.is_finite() || !m.angle.is_finite() {
        return None;
    }
    let mut local = n.clone();
    local.transform(m.frame.inverse(), false);
    let q = splinx_geom::reference_point(local.geometric_bounds()?, usize::from(pivot.min(8)));
    let [a0, a1, a2, a3, _, _] = m.frame.as_coeffs();
    let shape = Affine::rotate(-m.angle) * Affine::new([a0, a1, a2, a3, 0.0, 0.0]);
    Some(Affine::translate(at.to_vec2()) * Affine::rotate(angle) * shape * Affine::translate(-q.to_vec2()))
}

/// Is `a` the identity, give or take rounding?
fn negligible(a: Affine) -> bool {
    let [a0, a1, a2, a3, a4, a5] = a.as_coeffs();
    (a0 - 1.0).abs() < 1e-9 && a1.abs() < 1e-9 && a2.abs() < 1e-9 && (a3 - 1.0).abs() < 1e-9 && a4.abs() < 1e-6 && a5.abs() < 1e-6
}

/// The moves [`place`] would make in `g`: each object's index among the children, the transform
/// to apply to it and its new frame and angle. `None` when the record itself must change (an
/// object or the path left the group).
fn plan(g: &Node) -> Option<Vec<(usize, Affine, Affine, f64)>> {
    let rec = g.on_path.as_deref()?;
    let NodeKind::Group { children, .. } = &g.kind else { return None };
    let index: HashMap<NodeId, usize> = children.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    let path = index.get(&rec.path).and_then(|i| children.get(*i)).filter(|c| matches!(c.kind, NodeKind::Path { .. }))?;
    if rec.members.iter().any(|m| m.id == rec.path || !index.contains_key(&m.id)) {
        return None;
    }
    let Some((_, measured)) = attachable(path) else { return Some(vec![]) };
    let mut out = vec![];
    for (mem, (p, angle)) in rec.members.iter().zip(targets(rec, &measured)) {
        let Some(&i) = index.get(&mem.id) else { continue };
        let Some(next) = children.get(i).and_then(|c| placed_frame(c, mem, rec.pivot, p, angle)) else { continue };
        let delta = next * mem.frame.inverse();
        if !negligible(delta) || (mem.angle - angle).abs() > 1e-9 {
            out.push((i, delta, next, angle));
        }
    }
    Some(out)
}

/// Put the objects of the Objects on Path group `g` on its path. The record first lets go of
/// objects no longer in the group; a group whose path is gone becomes a plain group. Returns
/// whether `g` changed.
pub fn place(g: &mut Node) -> bool {
    if g.on_path.is_none() {
        return false;
    }
    let mut tidied = false;
    let moves = match plan(g) {
        Some(m) => m,
        None => {
            // Tidy the record, then plan again.
            let NodeKind::Group { children, .. } = &g.kind else { return false };
            let ids: Vec<NodeId> = children.iter().map(|c| c.id).collect();
            let has_path = children.iter().any(|c| Some(c.id) == g.on_path.as_ref().map(|r| r.path) && matches!(c.kind, NodeKind::Path { .. }));
            if !has_path {
                g.on_path = None;
                return true;
            }
            if let Some(rec) = g.on_path.as_mut() {
                let path = rec.path;
                rec.members.retain(|m| m.id != path && ids.contains(&m.id));
            }
            tidied = true;
            plan(g).unwrap_or_default()
        }
    };
    if moves.is_empty() {
        return tidied;
    }
    let ids: Vec<NodeId> = match &g.kind {
        NodeKind::Group { children, .. } => moves.iter().filter_map(|(i, ..)| children.get(*i).map(|c| c.id)).collect(),
        _ => return false,
    };
    if let NodeKind::Group { children, .. } = &mut g.kind {
        for (i, delta, ..) in &moves {
            if !negligible(*delta)
                && let Some(c) = children.get_mut(*i)
            {
                Arc::make_mut(c).transform(*delta, false);
            }
        }
    }
    if let Some(rec) = g.on_path.as_mut() {
        for (id, (_, _, frame, angle)) in ids.iter().zip(&moves) {
            if let Some(m) = rec.members.iter_mut().find(|m| m.id == *id) {
                m.frame = *frame;
                m.angle = *angle;
            }
        }
    }
    true
}

/// Does `doc` hold any Objects on Path group?
pub fn any(doc: &Document) -> bool {
    let mut found = false;
    doc.walk(|n| found |= n.on_path.is_some());
    found
}

/// Put the objects of every Objects on Path group in `doc` back on their paths → whether any moved.
pub fn refresh(doc: &mut Document) -> bool {
    let mut groups = vec![];
    doc.walk(|n| {
        // Only groups with work to do are written to, so unchanged layers stay shared.
        if n.on_path.is_some() && plan(n).is_none_or(|m| !m.is_empty()) {
            groups.push(n.id);
        }
    });
    let mut changed = false;
    for id in groups {
        if let Some(g) = doc.node_mut(id) {
            changed |= place(g);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_geom::{Rect, shapes};

    fn rect(id: u64, r: Rect) -> Node {
        Node::path(NodeId(id), shapes::rectangle(r), Default::default())
    }

    fn xs_on_line(len: f64, n: usize, spacing: Option<f64>, start: f64) -> Vec<f64> {
        let open = shapes::line(Point::new(0.0, 0.0), Point::new(len, 0.0));
        stops(&open, n, spacing, start).unwrap().iter().map(|(p, _)| (p.x * 1000.0).round() / 1000.0).collect()
    }

    #[test]
    fn stops_are_spaced_by_arc_length() {
        assert_eq!(xs_on_line(300.0, 4, None, 0.0), [0.0, 100.0, 200.0, 300.0]);
        assert_eq!(xs_on_line(300.0, 4, Some(60.0), 60.0), [60.0, 120.0, 180.0, 240.0]);
        assert_eq!(xs_on_line(90.0, 4, Some(60.0), 0.0), [0.0, 30.0, 60.0, 90.0], "kept to the room the path has");
        assert_eq!(xs_on_line(300.0, 4, Some(f64::NAN), f64::INFINITY), [0.0, 100.0, 200.0, 300.0]);
        let closed = shapes::rectangle(Rect::new(0.0, 0.0, 100.0, 100.0));
        let mut pts: Vec<(i64, i64)> =
            stops(&closed, 4, None, 0.0).unwrap().iter().map(|(p, _)| (p.x.round() as i64, p.y.round() as i64)).collect();
        pts.sort();
        assert_eq!(pts, [(0, 0), (0, 100), (100, 0), (100, 100)]);
        assert!(stops(&shapes::line(Point::ZERO, Point::ZERO), 2, None, 0.0).is_none());
    }

    #[test]
    fn own_positions_and_slides_keep_the_distances() {
        let mut rec = ObjectsOnPath::new(NodeId(1), &[NodeId(2), NodeId(3)]);
        rec.members[1].at = Some(250.0);
        assert_eq!(rec.lengths(300.0, false), [0.0, 250.0]);
        rec.slide(100.0, 300.0, false);
        assert_eq!(rec.lengths(300.0, false), [50.0, 300.0], "stops where the last one reaches the end");
        rec.slide(-500.0, 300.0, false);
        assert_eq!(rec.lengths(300.0, false), [0.0, 250.0]);
        rec.slide(380.0, 400.0, true);
        assert_eq!(rec.lengths(400.0, true), [380.0, 230.0], "a closed path wraps at its first anchor");
    }

    #[test]
    fn placing_turns_the_objects_to_the_tangent_and_offsets_them() {
        // A vertical line downwards: the tangent is +90° in the document's axes.
        let line = Node::path(NodeId(1), shapes::line(Point::new(100.0, 0.0), Point::new(100.0, 200.0)), Default::default());
        let a = rect(2, Rect::new(0.0, 0.0, 20.0, 10.0));
        let b = rect(3, Rect::new(40.0, 0.0, 60.0, 10.0));
        let mut rec = ObjectsOnPath::new(NodeId(1), &[NodeId(2), NodeId(3)]);
        rec.offset = 5.0;
        let mut g = Node::group(NodeId(9), vec![Arc::new(line), Arc::new(a), Arc::new(b)]);
        g.on_path = Some(Box::new(rec));
        assert!(place(&mut g));
        let kids = g.children().unwrap();
        let ba = kids[1].geometric_bounds().unwrap();
        // 20 × 10 turned to a downward path is 10 wide and 20 high, centred 5 pt to the left of
        // the direction of travel (+x on the page when heading down).
        assert!((ba.width() - 10.0).abs() < 1e-6 && (ba.height() - 20.0).abs() < 1e-6, "{ba:?}");
        assert!((ba.center().x - 105.0).abs() < 1e-6 && ba.center().y.abs() < 1e-6, "{ba:?}");
        let bb = kids[2].geometric_bounds().unwrap();
        assert!((bb.center().y - 200.0).abs() < 1e-6, "{bb:?}");
        assert!(!place(&mut g), "placed objects stay put");
        // Rotate with path off keeps the page's axes.
        g.on_path.as_mut().unwrap().align = false;
        assert!(place(&mut g));
        let ba = g.children().unwrap()[1].geometric_bounds().unwrap();
        assert!((ba.width() - 20.0).abs() < 1e-6, "{ba:?}");
    }

    #[test]
    fn a_group_without_its_path_lets_go_and_the_record_round_trips() {
        let a = rect(2, Rect::new(0.0, 0.0, 10.0, 10.0));
        let rec = ObjectsOnPath::new(NodeId(1), &[NodeId(2)]);
        let v = serde_json::to_value(&rec).unwrap();
        assert!(v.get("spacing").is_none() && v.get("align").is_none(), "defaults are not written: {v}");
        assert_eq!(serde_json::from_value::<ObjectsOnPath>(v).unwrap(), rec);
        let mut g = Node::group(NodeId(9), vec![Arc::new(a)]);
        g.on_path = Some(Box::new(rec));
        assert!(place(&mut g));
        assert!(g.on_path.is_none());
    }
}
