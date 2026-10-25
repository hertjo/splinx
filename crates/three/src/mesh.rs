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
    /// A facet of a bevel between a cap and the walls.
    Bevel,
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
    /// After [`Mesh::smooth`]: a normal per vertex of each face (same shape as its contours),
    /// shared with the neighbouring faces that meet it at a shallow angle.
    pub vertex_normals: Vec<Vec<Vec<V3>>>,
}

impl Mesh {
    /// Move every vertex by `f(p)` (a jiggle, a bend): the normals stay as they were, so keep the
    /// moves small.
    pub fn warp(&mut self, f: impl Fn(V3) -> V3) {
        for p in self.faces.iter_mut().flat_map(|f| f.contours.iter_mut().flatten()) {
            let d = f(*p);
            if d.iter().all(|v| v.is_finite()) {
                *p = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            }
        }
    }

    /// Move the solid by `d` (e.g. towards the viewer, to stand on another solid's face).
    pub fn translate(&mut self, d: V3) {
        if !d.iter().all(|v| v.is_finite()) {
            return;
        }
        for p in self.faces.iter_mut().flat_map(|f| f.contours.iter_mut().flatten()) {
            *p = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        }
    }

    /// Smooth shading: each vertex of a face gets the average normal of the faces around that
    /// point whose normals lie within `crease` degrees of the face's own (sharper edges stay
    /// sharp). Caps keep their flat normal.
    pub fn smooth(&mut self, crease: f64) {
        use std::collections::HashMap;
        let key = |p: &V3| ((p[0] * 1e3).round() as i64, (p[1] * 1e3).round() as i64, (p[2] * 1e3).round() as i64);
        let mut around: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
        for (i, f) in self.faces.iter().enumerate() {
            if matches!(f.part, Part::Front | Part::Back) {
                continue;
            }
            for p in f.contours.iter().flatten() {
                let v = around.entry(key(p)).or_default();
                if v.last() != Some(&i) {
                    v.push(i);
                }
            }
        }
        let cos = crease.clamp(0.0, 180.0).to_radians().cos();
        self.vertex_normals = self
            .faces
            .iter()
            .map(|f| {
                f.contours
                    .iter()
                    .map(|ring| {
                        ring.iter()
                            .map(|p| {
                                if matches!(f.part, Part::Front | Part::Back) {
                                    return f.normal;
                                }
                                let mut sum = [0.0; 3];
                                for &j in around.get(&key(p)).into_iter().flatten() {
                                    let n = self.faces[j].normal;
                                    if crate::dot(n, f.normal) >= cos {
                                        sum = [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]];
                                    }
                                }
                                unit(sum).unwrap_or(f.normal)
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
    }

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

/// The edge of an extrusion's caps: a profile from the wall (0, 0) to the cap (1, 1) in
/// fractions of `width` (inset into the art) and `height` (along the depth), applied at both ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Bevel {
    pub profile: Vec<P2>,
    pub width: f64,
    pub height: f64,
}

impl Bevel {
    /// A straight 45° chamfer (for equal width and height).
    pub fn classic(width: f64, height: f64) -> Self {
        Bevel { profile: vec![[0.0, 0.0], [1.0, 1.0]], width, height }
    }
    /// A rounded edge (a quarter ellipse bulging outwards) in `steps` facets.
    pub fn round(width: f64, height: f64, steps: usize) -> Self {
        let n = steps.clamp(2, 32);
        let profile = (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64 * std::f64::consts::FRAC_PI_2;
                [1.0 - t.cos(), t.sin()]
            })
            .collect();
        Bevel { profile, width, height }
    }
    /// A hollowed edge (a quarter ellipse curving inwards) in `steps` facets.
    pub fn cove(width: f64, height: f64, steps: usize) -> Self {
        let n = steps.clamp(2, 32);
        let profile = (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64 * std::f64::consts::FRAC_PI_2;
                [t.sin(), 1.0 - t.cos()]
            })
            .collect();
        Bevel { profile, width, height }
    }
    /// Two terraces.
    pub fn steps(width: f64, height: f64) -> Self {
        Bevel { profile: vec![[0.0, 0.0], [0.0, 0.5], [0.5, 0.5], [0.5, 1.0], [1.0, 1.0]], width, height }
    }
}

/// Extrude closed `contours` (the art's outline, holes included, as polygons) by `depth` (points)
/// away from the viewer: the front cap at z = 0, the back cap at z = −depth, and a wall along each
/// edge. `caps: false` leaves the ends open (a hollow tube). A non-positive or non-finite depth,
/// or no usable contour, gives an empty mesh.
pub fn extrude(contours: &[Vec<P2>], depth: f64, caps: bool) -> Mesh {
    extrude_bevelled(contours, depth, caps, None)
}

/// [`extrude`] with a `bevel` on both caps' edges: each cap is inset by the bevel's width and the
/// profile's facets join it to the walls. The bevel's height is at most half the depth; its width
/// is clamped so that insets stay finite (very wide bevels on thin art fold over, as in other
/// apps). Without caps there is nothing to bevel.
pub fn extrude_bevelled(contours: &[Vec<P2>], depth: f64, caps: bool, bevel: Option<&Bevel>) -> Mesh {
    let contours: Vec<Vec<P2>> = contours.iter().filter_map(|c| clean(c)).collect();
    let budget = MAX_FACES.saturating_sub(2) / bevel.map_or(1, |b| 2 * b.profile.len().max(1) + 1);
    let contours = thin(contours, budget);
    if contours.is_empty() || !depth.is_finite() || depth <= 0.0 {
        return Mesh::default();
    }
    let bevel = bevel.filter(|b| caps && b.profile.len() >= 2 && b.width.is_finite() && b.height.is_finite() && b.width > 0.0 && b.height > 0.0);
    let (bw, bh) = bevel.map_or((0.0, 0.0), |b| (b.width, b.height.min(depth / 2.0)));
    let mut faces = Vec::new();
    // per contour: its outward edge normals and its rings (profile points from wall to cap)
    let mut front_cap: Vec<Vec<V3>> = Vec::new();
    let mut back_cap: Vec<Vec<V3>> = Vec::new();
    for (i, c) in contours.iter().enumerate() {
        // A contour inside an odd number of others is a hole: the solid is on its other side.
        let nested = contours.iter().enumerate().filter(|(j, o)| *j != i && inside(c[0], o)).count();
        let hole = nested % 2 == 1;
        // Shoelace: positive area ⇒ the filled side is to the left of each edge (−dy, dx).
        let flip = (area2(c) > 0.0) != hole;
        let n = c.len();
        let normals: Vec<[f64; 2]> = (0..n)
            .map(|k| {
                let (a, b) = (c[k], c[(k + 1) % n]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let o = if flip { [dy, -dx, 0.0] } else { [-dy, dx, 0.0] };
                unit(o).map_or([0.0, 0.0], |u| [u[0], u[1]])
            })
            .collect();
        // the miter direction at each vertex: moving `d` along it moves both edges `d` inwards
        let miter: Vec<[f64; 2]> = (0..n)
            .map(|k| {
                let (p, q) = (normals[(k + n - 1) % n], normals[k]);
                let s = 1.0 + p[0] * q[0] + p[1] * q[1];
                let m = if s > 1e-6 { [(p[0] + q[0]) / s, (p[1] + q[1]) / s] } else { q };
                let l = (m[0] * m[0] + m[1] * m[1]).sqrt();
                if l > 4.0 { [m[0] * 4.0 / l, m[1] * 4.0 / l] } else { m }
            })
            .collect();
        let ring = |inset: f64, z: f64| -> Vec<V3> { (0..n).map(|k| [c[k][0] - inset * miter[k][0], c[k][1] - inset * miter[k][1], z]).collect() };
        let quads = |faces: &mut Vec<Face>, r0: &[V3], r1: &[V3], cap_dir: f64| {
            for k in 0..n {
                let q = vec![r0[k], r0[(k + 1) % n], r1[(k + 1) % n], r1[k]];
                let want = [normals[k][0], normals[k][1], cap_dir];
                let Some(mut nv) = unit(newell(&q)) else { continue };
                if nv[0] * want[0] + nv[1] * want[1] + nv[2] * want[2] < 0.0 {
                    nv = [-nv[0], -nv[1], -nv[2]];
                }
                faces.push(Face { contours: vec![q], normal: nv, part: if cap_dir == 0.0 { Part::Side } else { Part::Bevel } });
            }
        };
        // the walls between the bevels
        quads(&mut faces, &ring(0.0, -bh), &ring(0.0, -depth + bh), 0.0);
        match bevel {
            Some(b) => {
                let front: Vec<Vec<V3>> = b.profile.iter().map(|q| ring(bw * q[0], -bh + bh * q[1])).collect();
                let back: Vec<Vec<V3>> = b.profile.iter().map(|q| ring(bw * q[0], -depth + bh - bh * q[1])).collect();
                for w in front.windows(2) {
                    quads(&mut faces, &w[0], &w[1], 1.0);
                }
                for w in back.windows(2) {
                    quads(&mut faces, &w[0], &w[1], -1.0);
                }
                front_cap.extend(front.last().cloned());
                back_cap.extend(back.last().cloned());
            }
            None => {
                front_cap.push(ring(0.0, 0.0));
                back_cap.push(ring(0.0, -depth));
            }
        }
    }
    if caps {
        faces.push(Face { contours: front_cap, normal: [0.0, 0.0, 1.0], part: Part::Front });
        faces.push(Face { contours: back_cap, normal: [0.0, 0.0, -1.0], part: Part::Back });
    }
    Mesh { faces, closed: caps, vertex_normals: vec![] }
}

/// The (unnormalized) normal of a planar or nearly planar polygon (Newell's method).
pub(crate) fn newell(q: &[V3]) -> V3 {
    let mut n = [0.0; 3];
    for (k, a) in q.iter().enumerate() {
        let b = q[(k + 1) % q.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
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
    Mesh { faces, closed: closed && full, vertex_normals: vec![] }
}

/// Flat art turned in space (3D Rotate): the outline as one face without depth, shown from both
/// sides.
pub fn flat(contours: &[Vec<P2>]) -> Mesh {
    let contours: Vec<Vec<V3>> = contours.iter().filter_map(|c| clean(c)).map(|c| c.iter().map(|p| [p[0], p[1], 0.0]).collect()).collect();
    if contours.is_empty() {
        return Mesh::default();
    }
    Mesh { faces: vec![Face { contours, normal: [0.0, 0.0, 1.0], part: Part::Front }], closed: false, vertex_normals: vec![] }
}

/// Distance from `p` to the segment `a`–`b`.
fn seg_dist(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    (x * x + y * y).sqrt()
}

/// The part of the closed polygon `poly` inside the axis-aligned box (Sutherland–Hodgman: the
/// box is convex, so each contour clips on its own and holes stay holes under even-odd fill).
fn clip_box(poly: &[P2], lo: P2, hi: P2) -> Vec<P2> {
    let mut out: Vec<P2> = poly.to_vec();
    for (axis, bound, keep_below) in [(0, lo[0], false), (0, hi[0], true), (1, lo[1], false), (1, hi[1], true)] {
        let input = std::mem::take(&mut out);
        let n = input.len();
        let ins = |p: &P2| if keep_below { p[axis] <= bound } else { p[axis] >= bound };
        for k in 0..n {
            let (a, b) = (input[(k + n - 1) % n], input[k]);
            let cross = |a: P2, b: P2| {
                let t = (bound - a[axis]) / (b[axis] - a[axis]);
                [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
            };
            match (ins(&a), ins(&b)) {
                (true, true) => out.push(b),
                (true, false) => out.push(cross(a, b)),
                (false, true) => {
                    out.push(cross(a, b));
                    out.push(b);
                }
                (false, false) => {}
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

/// Inflate the art (closed contours, holes included) into a cushion: each side rises by up to
/// `depth`, rounded like a quarter circle from the outline to where the art is widest, in a grid
/// of about `resolution` cells across (8–96). `both_sides: false` keeps the back flat.
pub fn inflate(contours: &[Vec<P2>], depth: f64, both_sides: bool, resolution: usize) -> Mesh {
    let contours: Vec<Vec<P2>> = contours.iter().filter_map(|c| clean(c)).collect();
    let contours = thin(contours, 800);
    if contours.is_empty() || !depth.is_finite() || depth <= 0.0 {
        return Mesh::default();
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in contours.iter().flatten() {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    let res = resolution.clamp(8, 96) as f64;
    let cell = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / res).max(1e-6);
    let (nx, ny) = (((hi[0] - lo[0]) / cell).ceil() as usize + 1, ((hi[1] - lo[1]) / cell).ceil() as usize + 1);
    let dist = |p: P2| -> f64 {
        let edges = contours.iter().flat_map(|c| (0..c.len()).map(move |k| (c[k], c[(k + 1) % c.len()])));
        edges.map(|(a, b)| seg_dist(p, a, b)).fold(f64::INFINITY, f64::min)
    };
    let filled = |p: P2| contours.iter().filter(|c| inside(p, c)).count() % 2 == 1;
    // how far the outline lets the art rise: its widest point
    let mut reach: f64 = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let p = [lo[0] + i as f64 * cell, lo[1] + j as f64 * cell];
            if filled(p) {
                reach = reach.max(dist(p));
            }
        }
    }
    let reach = reach.max(cell);
    let height = |p: P2| {
        let u = (1.0 - (dist(p) / reach).min(1.0)).max(0.0);
        depth * (1.0 - u * u).max(0.0).sqrt()
    };
    let mut faces = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            if faces.len() + 2 > MAX_FACES {
                break;
            }
            let (a, b) = ([lo[0] + i as f64 * cell, lo[1] + j as f64 * cell], [lo[0] + (i + 1) as f64 * cell, lo[1] + (j + 1) as f64 * cell]);
            let pieces: Vec<Vec<P2>> = contours.iter().map(|c| clip_box(c, a, b)).filter(|c| c.len() >= 3).collect();
            // a cell no outline crosses is all filled or all empty (inside a hole, or outside)
            let whole = pieces.iter().all(|c| (area2(c).abs() / 2.0 - cell * cell).abs() <= 1e-9 * cell * cell);
            if pieces.is_empty() || whole && !filled([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]) {
                continue;
            }
            let pieces = if whole { vec![vec![a, [b[0], a[1]], b, [a[0], b[1]]]] } else { pieces };
            let front: Vec<Vec<V3>> = pieces.iter().map(|c| c.iter().map(|p| [p[0], p[1], height(*p)]).collect()).collect();
            let Some(first) = front.first() else { continue };
            let n = newell(first);
            let n = unit(if n[2] < 0.0 { [-n[0], -n[1], -n[2]] } else { n }).unwrap_or([0.0, 0.0, 1.0]);
            if both_sides {
                let back: Vec<Vec<V3>> = front.iter().map(|c| c.iter().map(|p| [p[0], p[1], -p[2]]).collect()).collect();
                faces.push(Face { contours: back, normal: [n[0], n[1], -n[2]], part: Part::Side });
            }
            faces.push(Face { contours: front, normal: n, part: Part::Side });
        }
    }
    if !both_sides {
        let back: Vec<Vec<V3>> = contours.iter().map(|c| c.iter().map(|p| [p[0], p[1], 0.0]).collect()).collect();
        faces.push(Face { contours: back, normal: [0.0, 0.0, -1.0], part: Part::Side });
    }
    Mesh { faces, closed: true, vertex_normals: vec![] }
}

/// The shadow `mesh` casts onto the plane z = `plane` (in the solid's own space) from a light in
/// direction `light` (towards the light, unit, object space), as closed polygons in that plane:
/// outer outlines anticlockwise and holes clockwise, so that filling them all with the non-zero rule
/// gives the union of the shadows of several slices (holes stay open where every slice has one).
/// An extrusion casts the shadow of its outline at a few depths; other solids the shadows of all
/// their faces. Nothing is cast when the light grazes or comes from behind the plane.
pub fn cast_shadow(mesh: &Mesh, light: V3, plane: f64) -> Vec<Vec<V3>> {
    if !light[2].is_finite() || light[2] <= 0.08 || !plane.is_finite() {
        return vec![];
    }
    let drop = |p: &V3| {
        let t = (p[2] - plane) / light[2];
        [p[0] - t * light[0], p[1] - t * light[1], plane]
    };
    let signed = |c: &[V3]| {
        let n = c.len();
        (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum::<f64>()
    };
    let orient = |c: Vec<V3>, outer: bool| -> Vec<V3> {
        // y points down: anticlockwise on screen is a negative shoelace sum here
        let ccw = signed(&c) < 0.0;
        if ccw == outer { c } else { c.into_iter().rev().collect() }
    };
    let caps: Vec<&Face> = mesh.faces.iter().filter(|f| matches!(f.part, Part::Front | Part::Back)).collect();
    let mut out = vec![];
    if caps.len() >= 2 {
        let (front, back) = (caps[0], caps[caps.len() - 1]);
        let z_of = |f: &Face| f.contours.iter().flatten().map(|p| p[2]).sum::<f64>() / f.contours.iter().map(Vec::len).sum::<usize>().max(1) as f64;
        let (zf, zb) = (z_of(front), z_of(back));
        for k in 0..=4 {
            let z = zf + (zb - zf) * f64::from(k) / 4.0;
            let rings: Vec<Vec<P2>> = front.contours.iter().map(|c| c.iter().map(|p| [p[0], p[1]]).collect()).collect();
            for (i, c) in rings.iter().enumerate() {
                let Some(first) = c.first() else { continue };
                let nested = rings.iter().enumerate().filter(|(j, o)| *j != i && inside(*first, o)).count();
                let ring: Vec<V3> = c.iter().map(|q| drop(&[q[0], q[1], z])).collect();
                if ring.len() >= 3 {
                    out.push(orient(ring, nested % 2 == 0));
                }
            }
        }
    } else {
        for f in &mesh.faces {
            for c in &f.contours {
                let ring: Vec<V3> = c.iter().map(drop).collect();
                if ring.len() >= 3 && signed(&ring).abs() > 1e-9 {
                    out.push(orient(ring, true));
                }
            }
        }
    }
    out
}
