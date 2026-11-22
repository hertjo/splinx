//! Live puppet pins (`distort.puppet`): pins placed on an outline bend it as rigidly as possible
//! ([`crate::arap`]) while the outline itself stays as drawn. Each pin sits at a point of the
//! object's box (`x`, `y` as fractions of its width and height) and is moved by `dx`, `dy` points;
//! those are ordinary keyable effect numbers (`effect:distort.puppet:/pins/0/dx`), so a pin can be
//! animated like any property.
//!
//! The mesh over an outline is built once and kept (a small cache keyed by the outline, the box
//! and the mesh settings), so frames that only move pins solve the two banded systems and map the
//! outline through the result.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use splinx_geom::{PathData, Point, Rect, Vec2};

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
/// pins, or none moved: the outline as it is.
pub fn puppet(path: &PathData, b: Rect, p: &Value) -> PathData {
    let pins = pins(p);
    if pins.iter().all(|q| q.dx == 0.0 && q.dy == 0.0) || b.width() <= 0.0 && b.height() <= 0.0 {
        return path.clone();
    }
    let m = mesh(path, b, options(p));
    let solver: Vec<arap::Pin> = pins.iter().map(|q| arap::Pin::new(q.rest_in(b), q.at_in(b))).collect();
    let deformed = arap::deform(&m, &solver);
    map_nonlinear(path, m.cell * 0.5, |q| m.map(&deformed, q))
}

/// The box an object's pins are measured in: its outline's bounds (a compound path's: all its
/// parts'), as the effect sees it when it is the first geometry effect.
pub fn box_of(n: &splinx_doc::Node) -> Option<Rect> {
    use splinx_geom::Shape;
    let tight = |p: &PathData| (!p.is_empty()).then(|| p.to_bezpath().bounding_box());
    match &n.kind {
        splinx_doc::NodeKind::Path { path, .. } => tight(path),
        splinx_doc::NodeKind::Compound { children, .. } => {
            children.iter().filter_map(|c| c.path_data()).filter_map(tight).reduce(|a, b| a.union(b))
        }
        _ => n.geometric_bounds(),
    }
}

/// The pins the mesh over `n`'s outline would place by itself (the centre and the end of each
/// limb), in page points.
pub fn auto_pins(n: &splinx_doc::Node, p: &Value) -> Vec<Point> {
    let (Some(b), Some(path)) = (box_of(n), outline_of(n)) else { return vec![] };
    arap::default_pins(&mesh(&path, b, options(p)))
}

/// Is `q` (page points) on the mesh over `n`'s outline?
pub fn on_mesh(n: &splinx_doc::Node, p: &Value, q: Point) -> bool {
    match (box_of(n), outline_of(n)) {
        (Some(b), Some(path)) => mesh(&path, b, options(p)).contains(q),
        _ => false,
    }
}

fn outline_of(n: &splinx_doc::Node) -> Option<PathData> {
    match &n.kind {
        splinx_doc::NodeKind::Path { path, .. } => Some(path.clone()),
        splinx_doc::NodeKind::Compound { children, .. } => {
            Some(PathData::new(children.iter().filter_map(|c| c.path_data()).flat_map(|p| p.subpaths.iter().cloned()).collect()))
        }
        _ => None,
    }
}
