//! Live puppet pins (`distort.puppet`): pins placed on an outline bend it as rigidly as possible
//! ([`crate::arap`]) while the outline itself stays as drawn. Each pin sits at a point of the
//! object's box (`x`, `y` as fractions of its width and height) and is moved by `dx`, `dy` points;
//! those are ordinary keyable effect numbers (`effect:distort.puppet:/pins/0/dx`), so a pin can be
//! animated like any property.
//!
//! The box is square to the object's own axes ([`Node::bbox_angle`]), and `dx`, `dy` run along
//! them: turning the object (keyed or with Rotate) turns its pins and their moves with it.
//!
//! The mesh over an outline is built once and kept (a small cache keyed by the outline, the box
//! and the mesh settings), so frames that only move pins solve the two banded systems and map the
//! outline through the result.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use splinx_doc::Node;
use splinx_doc::orient::OrientedBox;
use splinx_geom::{Affine, PathData, Point, Rect, Vec2};

use crate::arap::{self, Mesh, MeshOptions};
use crate::util::{map_nonlinear, num};

/// The effect's id.
pub const ID: &str = "distort.puppet";

/// One pin of the effect: where it sits on the box (fractions) and how far it is moved (points).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PuppetPin {
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
}

impl PuppetPin {
    /// Where the pin sits on the outline when nothing moves it, in box `b`.
    pub fn rest_in(&self, b: Rect) -> Point {
        Point::new(b.x0 + self.x * b.width(), b.y0 + self.y * b.height())
    }
    /// Where the pin is now, in box `b`.
    pub fn at_in(&self, b: Rect) -> Point {
        self.rest_in(b) + Vec2::new(self.dx, self.dy)
    }
    /// Where the pin sits on the page when nothing moves it, in the object's own box `f`.
    pub fn rest_on(&self, f: &OrientedBox) -> Point {
        f.to_doc() * self.rest_in(f.rect)
    }
    /// Where the pin is now on the page, in the object's own box `f` (its move turned with the box).
    pub fn at_on(&self, f: &OrientedBox) -> Point {
        f.to_doc() * self.at_in(f.rect)
    }
}

/// A pin's place `q` (page point) in the object's own box `f`: its fractions of the box (0.5 across
/// a box without width or height).
pub fn fractions(f: &OrientedBox, q: Point) -> (f64, f64) {
    let l = f.to_local(q);
    let r = f.rect;
    let along = |v: f64, lo: f64, w: f64| if w.abs() < 1e-9 { 0.5 } else { (v - lo) / w };
    (along(l.x, r.x0, r.width()), along(l.y, r.y0, r.height()))
}

/// A page move `d` along the object's own axes (a pin's `dx`, `dy`).
pub fn offset(f: &OrientedBox, d: Vec2) -> Vec2 {
    f.to_doc().inverse() * d.to_point() - Point::ORIGIN
}

/// The pins in an effect's parameters (missing numbers count 0; non-finite ones are left out).
pub fn pins(p: &Value) -> Vec<PuppetPin> {
    let Some(list) = p.get("pins").and_then(Value::as_array) else { return vec![] };
    list.iter()
        .filter_map(|q| {
            let pin = PuppetPin { x: num(q, "x", f64::NAN), y: num(q, "y", f64::NAN), dx: num(q, "dx", 0.0), dy: num(q, "dy", 0.0) };
            [pin.x, pin.y, pin.dx, pin.dy].iter().all(|v| v.is_finite()).then_some(pin)
        })
        .collect()
}

/// Grid cells across the art's longer side (`resolution`, 6–60) and the mesh's reach beyond the
/// outline (`expand`, points).
fn options(p: &Value) -> MeshOptions {
    MeshOptions { resolution: num(p, "resolution", 20.0).round().clamp(6.0, 60.0) as usize, expand: num(p, "expand", 3.0).clamp(0.0, 1e4) }
}

/// The mesh the effect builds over `path` in box `b` with options `opt` (cached).
pub fn mesh(path: &PathData, b: Rect, opt: MeshOptions) -> Arc<Mesh> {
    static CACHE: Mutex<Vec<(u64, Arc<Mesh>)>> = Mutex::new(Vec::new());
    const KEEP: usize = 16;
    let mut h = DefaultHasher::new();
    for sp in &path.subpaths {
        sp.closed.hash(&mut h);
        for a in &sp.anchors {
            for v in [a.p.x, a.p.y, a.h_in.x, a.h_in.y, a.h_out.x, a.h_out.y] {
                v.to_bits().hash(&mut h);
            }
        }
        0xffu8.hash(&mut h);
    }
    for v in [b.x0, b.y0, b.x1, b.y1, opt.expand] {
        v.to_bits().hash(&mut h);
    }
    opt.resolution.hash(&mut h);
    let key = h.finish();
    if let Ok(mut c) = CACHE.lock()
        && let Some(i) = c.iter().position(|(k, _)| *k == key)
    {
        let hit = c.remove(i);
        let m = hit.1.clone();
        c.push(hit);
        return m;
    }
    let outlines: Vec<_> = path.subpaths.iter().map(|sp| PathData::single(sp.clone()).to_bezpath()).collect();
    let m = Arc::new(Mesh::build(&outlines, b, opt));
    if let Ok(mut c) = CACHE.lock() {
        if c.len() >= KEEP {
            c.remove(0);
        }
        c.push((key, m.clone()));
    }
    m
}

/// `path` bent by the pins of `p` in box `b`: the outline mapped through the as-rigid-as-possible
/// deformation of a triangle mesh over it, its segments split finely enough to bend smoothly. No
/// pins, or none moved: the outline as it is. On an object whose axes are turned by `angle`
/// (counter-clockwise degrees) the pins sit on its own box instead, the tight box of the outline
/// turned back square, and the mesh is laid along its axes: the bend turns with the object.
pub fn puppet(path: &PathData, b: Rect, p: &Value, angle: f64) -> PathData {
    let pins = pins(p);
    if pins.iter().all(|q| q.dx == 0.0 && q.dy == 0.0) {
        return path.clone();
    }
    if angle != 0.0 {
        let to_doc = Affine::rotate(-angle.to_radians());
        let local = path.transformed(to_doc.inverse());
        let Some(lb) = tight(&local) else { return path.clone() };
        return bend(&local, lb, p, &pins).transformed(to_doc);
    }
    bend(path, b, p, &pins)
}

fn bend(path: &PathData, b: Rect, p: &Value, pins: &[PuppetPin]) -> PathData {
    if b.width() <= 0.0 && b.height() <= 0.0 {
        return path.clone();
    }
    let m = mesh(path, b, options(p));
    let solver: Vec<arap::Pin> = pins.iter().map(|q| arap::Pin::new(q.rest_in(b), q.at_in(b))).collect();
    let deformed = arap::deform(&m, &solver);
    map_nonlinear(path, m.cell * 0.5, |q| m.map(&deformed, q))
}

fn tight(p: &PathData) -> Option<Rect> {
    use splinx_geom::Shape;
    (!p.is_empty()).then(|| p.to_bezpath().bounding_box())
}

/// The box an object's pins are measured in, page-aligned: its outline's bounds (a compound path's:
/// all its parts'), as the effect sees it when it is the first geometry effect. For an object whose
/// axes are turned, see [`frame_of`].
pub fn box_of(n: &Node) -> Option<Rect> {
    match &n.kind {
        splinx_doc::NodeKind::Path { path, .. } => tight(path),
        splinx_doc::NodeKind::Compound { children, .. } => {
            children.iter().filter_map(|c| c.path_data()).filter_map(tight).reduce(|a, b| a.union(b))
        }
        _ => n.geometric_bounds(),
    }
}

/// The object's own box the pins sit on: the tight box of its outline square to its own axes
/// ([`Node::bbox_angle`]), the page-aligned [`box_of`] when they aren't turned.
pub fn frame_of(n: &Node) -> Option<OrientedBox> {
    if n.bbox_angle == 0.0 {
        return box_of(n).map(OrientedBox::aligned);
    }
    let f = OrientedBox { angle: n.bbox_angle, rect: Rect::ZERO };
    let local = outline_of(n)?.transformed(f.to_doc().inverse());
    Some(OrientedBox { rect: tight(&local)?, ..f })
}

/// The mesh over `n`'s outline in its own box `f` (laid along its axes), with the outline turned
/// square to them.
fn own_mesh(n: &Node, f: &OrientedBox, p: &Value) -> Option<Arc<Mesh>> {
    let path = outline_of(n)?.transformed(f.to_doc().inverse());
    Some(mesh(&path, f.rect, options(p)))
}

/// The pins the mesh over `n`'s outline would place by itself (the centre and the end of each
/// limb), in page points.
pub fn auto_pins(n: &Node, p: &Value) -> Vec<Point> {
    let Some(f) = frame_of(n) else { return vec![] };
    let Some(m) = own_mesh(n, &f, p) else { return vec![] };
    arap::default_pins(&m).into_iter().map(|q| f.to_doc() * q).collect()
}

/// Is `q` (page points) on the mesh over `n`'s outline?
pub fn on_mesh(n: &Node, p: &Value, q: Point) -> bool {
    let Some(f) = frame_of(n) else { return false };
    own_mesh(n, &f, p).is_some_and(|m| m.contains(f.to_local(q)))
}

/// The point of `n`'s outline as drawn (before the pins of `p` bend it) that the bent outline shows
/// at page point `q`; `q` itself when no pin is moved. None: `q` is off the art.
pub fn unbent(n: &Node, p: &Value, q: Point) -> Option<Point> {
    let f = frame_of(n)?;
    let m = own_mesh(n, &f, p)?;
    let l = f.to_local(q);
    let pins = pins(p);
    if pins.iter().all(|pin| pin.dx == 0.0 && pin.dy == 0.0) {
        return m.contains(l).then_some(q);
    }
    let solver: Vec<arap::Pin> = pins.iter().map(|pin| arap::Pin::new(pin.rest_in(f.rect), pin.at_in(f.rect))).collect();
    let deformed = arap::deform(&m, &solver);
    m.unmap(&deformed, l).map(|r| f.to_doc() * r)
}

fn outline_of(n: &Node) -> Option<PathData> {
    match &n.kind {
        splinx_doc::NodeKind::Path { path, .. } => Some(path.clone()),
        splinx_doc::NodeKind::Compound { children, .. } => {
            Some(PathData::new(children.iter().filter_map(|c| c.path_data()).flat_map(|p| p.subpaths.iter().cloned()).collect()))
        }
        _ => None,
    }
}
