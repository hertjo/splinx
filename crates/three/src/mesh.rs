//! Solids built from flat art: [`extrude`] and [`revolve`].

use crate::{P2, V3, sub, unit};

/// At most this many faces per solid; finer input is thinned first (untrusted art can be huge).
pub const MAX_FACES: usize = 20_000;

/// Which part of a solid a face belongs to (materials and maps can tell caps from walls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The cap in the art's own plane, facing the viewer before any rotation.
    Front,
    /// The cap at the far end of an extrusion.
    Back,
    /// A side wall of an extrusion, or the swept surface of a revolve.
    Side,
}

/// One flat face: one or more closed contours in a plane (several for a cap with holes, filled
/// even-odd), with the normal pointing out of the solid.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub contours: Vec<Vec<V3>>,
    pub normal: V3,
    pub part: Part,
}

/// A solid: its faces, and whether it is closed (then faces turned away from the viewer are
/// hidden; an open surface shows both of its sides).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub faces: Vec<Face>,
    pub closed: bool,
}

impl Mesh {
    /// The centre of the solid's bounding box (what the camera turns it about).
    pub fn center(&self) -> V3 {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in self.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if lo[0] > hi[0] {
            return [0.0; 3];
        }
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]
    }

    /// The length of the bounding box's diagonal (sets the perspective camera's distance).
    pub fn size(&self) -> f64 {
        let c = self.center();
        let r = self.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|p| crate::dot(sub(*p, c), sub(*p, c))).fold(0.0, f64::max);
        2.0 * r.sqrt()
    }
}

/// Finite points only, without repeats (consecutive and closing), as long as at least 3 remain.
fn clean(contour: &[P2]) -> Option<Vec<P2>> {
    let mut out: Vec<P2> = Vec::with_capacity(contour.len());
    for p in contour.iter().copied().filter(|p| p[0].is_finite() && p[1].is_finite()) {
        if out.last().is_none_or(|q| (q[0] - p[0]).abs() + (q[1] - p[1]).abs() > 1e-9) {
            out.push(p);
        }
    }
    while out.len() > 1 && out.first().zip(out.last()).is_some_and(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() <= 1e-9) {
        out.pop();
    }
    (out.len() >= 3).then_some(out)
}

/// Every `step`-th point, so that the contours have at most `budget` edges between them.
fn thin(contours: Vec<Vec<P2>>, budget: usize) -> Vec<Vec<P2>> {
    let total: usize = contours.iter().map(Vec::len).sum();
    if total <= budget || budget == 0 {
        return contours;
    }
    let step = total.div_ceil(budget);
    contours.into_iter().filter_map(|c| clean(&c.iter().step_by(step).copied().collect::<Vec<_>>())).collect()
}

/// Twice the signed area (shoelace).
fn area2(c: &[P2]) -> f64 {
    let n = c.len();
    (0..n)
        .map(|i| {
            let (a, b) = (c[i], c[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// Even-odd containment of `p` in contour `c`.
fn inside(p: P2, c: &[P2]) -> bool {
    let n = c.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (c[i], c[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            odd = !odd;
        }
    }
    odd
}

/// Extrude closed `contours` (the art's outline, holes included, as polygons) by `depth` (points)
/// away from the viewer: the front cap at z = 0, the back cap at z = −depth, and a wall along each
/// edge. `caps: false` leaves the ends open (a hollow tube). A non-positive or non-finite depth,
/// or no usable contour, gives an empty mesh.
pub fn extrude(contours: &[Vec<P2>], depth: f64, caps: bool) -> Mesh {
    let contours: Vec<Vec<P2>> = contours.iter().filter_map(|c| clean(c)).collect();
    let contours = thin(contours, MAX_FACES.saturating_sub(2));
    if contours.is_empty() || !depth.is_finite() || depth <= 0.0 {
        return Mesh::default();
    }
    let (z0, z1) = (0.0, -depth);
    let mut faces = Vec::new();
    for (i, c) in contours.iter().enumerate() {
        // A contour inside an odd number of others is a hole: the solid is on its other side.
        let nested = contours.iter().enumerate().filter(|(j, o)| *j != i && inside(c[0], o)).count();
        let hole = nested % 2 == 1;
        // Shoelace: positive area ⇒ the filled side is to the left of each edge (−dy, dx).
        let flip = (area2(c) > 0.0) != hole;
        let n = c.len();
        for k in 0..n {
            let (a, b) = (c[k], c[(k + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let out = if flip { [dy, -dx, 0.0] } else { [-dy, dx, 0.0] };
            let Some(normal) = unit(out) else { continue };
            faces.push(Face {
                contours: vec![vec![[a[0], a[1], z0], [b[0], b[1], z0], [b[0], b[1], z1], [a[0], a[1], z1]]],
                normal,
                part: Part::Side,
            });
        }
    }
    if caps {
        let at = |z: f64| contours.iter().map(|c| c.iter().map(|p| [p[0], p[1], z]).collect()).collect();
        faces.push(Face { contours: at(z0), normal: [0.0, 0.0, 1.0], part: Part::Front });
        faces.push(Face { contours: at(z1), normal: [0.0, 0.0, -1.0], part: Part::Back });
    }
    Mesh { faces, closed: caps }
}

/// Sweep `profile` (an open or closed polyline) by `angle` degrees (clamped to 0–360) around the
/// vertical axis x = `axis`, in `segments` steps (3–360). Points left of the axis sweep on the
/// mirrored radius. The surface is open unless the sweep is a full turn of a closed profile.
pub fn revolve(profile: &[P2], closed: bool, axis: f64, angle: f64, segments: usize) -> Mesh {
    let pts: Vec<P2> = profile.iter().copied().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
    if pts.len() < 2 || !axis.is_finite() || !angle.is_finite() || angle <= 0.0 {
        return Mesh::default();
    }
    let angle = angle.min(360.0).to_radians();
    let segments = segments.clamp(3, 360);
    let edges = if closed { pts.len() } else { pts.len() - 1 };
    // keep within the face budget: fewer profile points before fewer steps around
    let step = edges.div_ceil((MAX_FACES / segments).max(1)).max(1);
    let pts: Vec<P2> = pts.iter().step_by(step).copied().collect();
    let edges = if closed { pts.len() } else { pts.len().saturating_sub(1) };
    let at = |p: P2, t: f64| -> V3 {
        let r = p[0] - axis;
        [axis + r * t.cos(), p[1], -r * t.sin()]
    };
    // Each profile edge's normal in the art plane, out of a closed profile (as for extrude); an
    // open profile's surface shows both sides, so either side will do.
    let flip = closed && area2(&pts) > 0.0;
    let mut faces = Vec::with_capacity(edges * segments);
    for s in 0..segments {
        let (t0, t1) = (angle * s as f64 / segments as f64, angle * (s + 1) as f64 / segments as f64);
        let tm = (t0 + t1) / 2.0;
        for k in 0..edges {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let (nx, ny) = if flip { (dy, -dx) } else { (-dy, dx) };
            // the edge's normal turned with the sweep (the radial direction is (cos t, 0, −sin t))
            let Some(normal) = unit([nx * tm.cos(), ny, -nx * tm.sin()]) else { continue };
            let q = [at(a, t0), at(b, t0), at(b, t1), at(a, t1)];
            faces.push(Face { contours: vec![q.to_vec()], normal, part: Part::Side });
        }
    }
    let full = (angle - std::f64::consts::TAU).abs() < 1e-9;
    Mesh { faces, closed: closed && full }
}
