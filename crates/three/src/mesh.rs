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

/// Which piece of a solid's UV layout a face is mapped in (art is placed on one island, or on all).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Island {
    /// The front: an extrusion's front cap, an inflated cushion's front, flat art.
    Front,
    /// The back: an extrusion's back cap, a cushion's back; mapped so art reads the right way round
    /// from behind.
    Back,
    /// The sides: an extrusion's walls and bevels unrolled into one strip, a revolve's swept surface.
    Sides,
    /// One packed layout of the whole surface: an imported model, or any solid unwrapped by charts or by
    /// a projection round it ([`crate::Unwrap`]).
    Surface,
}

impl Island {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "front" => Some(Self::Front),
            "back" => Some(Self::Back),
            "sides" | "side" | "walls" => Some(Self::Sides),
            "surface" => Some(Self::Surface),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Back => "back",
            Self::Sides => "sides",
            Self::Surface => "surface",
        }
    }
}

/// One flat face: one or more closed contours in a plane (several for a cap with holes, filled
/// even-odd), with the normal pointing out of the solid, and its texture coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub contours: Vec<Vec<V3>>,
    pub normal: V3,
    pub part: Part,
    /// Texture (UV) coordinates of each vertex, the same shape as `contours`, in points: art placed at
    /// (u, v) on the island lands there, at its own size where the surface isn't stretched. Mapped
    /// the right way round: seen from outside, u runs to the right and v down, as in the art plane.
    pub uv: Vec<Vec<P2>>,
    pub island: Island,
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
    /// A colour per vertex of each face (sRGB 0–1, same shape as its contours), for a model whose file has
    /// them; empty otherwise. They replace the solid's colour, blended across each face.
    pub vertex_colors: Vec<Vec<Vec<[f64; 3]>>>,
    /// Not convex, its caps not always in front of its walls (a boolean's result): drawn as vector art, its faces
    /// are put in order by which lies behind which ([`crate::draw`]) instead of caps over walls.
    pub concave: bool,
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

    /// Every point p moved to `m` p + `t` (a turn and a scale, then a move); normals follow as (m⁻¹)ᵀ n, so they
    /// stay at right angles to the faces and pointing out. A singular or non-finite `m` changes nothing.
    pub fn transform(&mut self, m: [[f64; 3]; 3], t: V3) {
        let Some(inv) = crate::gltf::space::inverse3(&m) else { return };
        if !m.iter().flatten().chain(&t).all(|v| v.is_finite()) {
            return;
        }
        let apply = |p: V3| [0, 1, 2].map(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + t[r]);
        // (m⁻¹)ᵀ n: row r is column r of m⁻¹
        let normal = |n: V3| {
            let v = [0, 1, 2].map(|r| inv[0][r] * n[0] + inv[1][r] * n[1] + inv[2][r] * n[2]);
            crate::unit(v).unwrap_or(n)
        };
        for f in &mut self.faces {
            for p in f.contours.iter_mut().flatten() {
                *p = apply(*p);
            }
            f.normal = normal(f.normal);
        }
        for n in self.vertex_normals.iter_mut().flatten().flatten() {
            *n = normal(*n);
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
    /// sharp). Caps keep their flat normal. A mesh made with exact normals keeps them.
    pub fn smooth(&mut self, crease: f64) {
        use std::collections::HashMap;
        // made with its own exact normals (an inflated cushion): kept
        if !self.vertex_normals.is_empty() && self.vertex_normals.len() == self.faces.len() {
            return;
        }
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
pub(crate) fn inside(p: P2, c: &[P2]) -> bool {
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
    // where the next contour's strip starts along u
    let mut strip = 0.0;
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
        // The walls and bevels unroll into one strip: u is the distance along the outline (the contours
        // side by side), v the distance from the front cap's edge down the profile. Seen from outside, u
        // must run to the right with v down (towards the back): (∂P/∂u × ∂P/∂v) · n > 0, where ∂P/∂v
        // points to −z, so the edge direction e must satisfy (−e_y, e_x) · n > 0.
        let mut along = vec![0.0; n + 1];
        for k in 0..n {
            let (a, b) = (c[k], c[(k + 1) % n]);
            along[k + 1] = along[k] + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        }
        let length = along[n];
        let forward = {
            let (a, b) = (c[0], c[1 % n]);
            let e = [b[0] - a[0], b[1] - a[1]];
            -e[1] * normals[0][0] + e[0] * normals[0][1] > 0.0
        };
        let u_at = |k: usize| strip + if forward { along[k] } else { length - along[k] };
        let quads = |faces: &mut Vec<Face>, (r0, v0): (&[V3], f64), (r1, v1): (&[V3], f64), cap_dir: f64| {
            for k in 0..n {
                let q = vec![r0[k], r0[(k + 1) % n], r1[(k + 1) % n], r1[k]];
                let want = [normals[k][0], normals[k][1], cap_dir];
                let Some(mut nv) = unit(newell(&q)) else { continue };
                if nv[0] * want[0] + nv[1] * want[1] + nv[2] * want[2] < 0.0 {
                    nv = [-nv[0], -nv[1], -nv[2]];
                }
                // the closing edge ends at the strip's far end, not back at its start
                let (ua, ub) = (u_at(k), u_at(k + 1));
                let uv = vec![vec![[ua, v0], [ub, v0], [ub, v1], [ua, v1]]];
                let part = if cap_dir == 0.0 { Part::Side } else { Part::Bevel };
                faces.push(Face { contours: vec![q], normal: nv, part, uv, island: Island::Sides });
            }
        };
        // distances down the profile: across the front bevel (cap edge to wall), the wall, the back bevel
        let profile: Vec<[f64; 2]> = bevel.map_or(vec![], |b| b.profile.iter().map(|q| [bw * q[0], bh * q[1]]).collect());
        let mut front_v = vec![0.0; profile.len()];
        for j in (0..profile.len().saturating_sub(1)).rev() {
            let (a, b) = (profile[j], profile[j + 1]);
            front_v[j] = front_v[j + 1] + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        }
        let wall_top = front_v.first().copied().unwrap_or(0.0);
        let wall_bottom = wall_top + (depth - 2.0 * bh);
        // the walls between the bevels
        quads(&mut faces, (&ring(0.0, -bh), wall_top), (&ring(0.0, -depth + bh), wall_bottom), 0.0);
        match bevel {
            Some(b) => {
                let front: Vec<Vec<V3>> = b.profile.iter().map(|q| ring(bw * q[0], -bh + bh * q[1])).collect();
                let back: Vec<Vec<V3>> = b.profile.iter().map(|q| ring(bw * q[0], -depth + bh - bh * q[1])).collect();
                for j in 0..front.len().saturating_sub(1) {
                    quads(&mut faces, (&front[j], front_v[j]), (&front[j + 1], front_v[j + 1]), 1.0);
                }
                for j in 0..back.len().saturating_sub(1) {
                    let (vj, vk) = (wall_bottom + wall_top - front_v[j], wall_bottom + wall_top - front_v[j + 1]);
                    quads(&mut faces, (&back[j], vj), (&back[j + 1], vk), -1.0);
                }
                front_cap.extend(front.last().cloned());
                back_cap.extend(back.last().cloned());
            }
            None => {
                front_cap.push(ring(0.0, 0.0));
                back_cap.push(ring(0.0, -depth));
            }
        }
        strip += length;
    }
    if caps {
        let (front_uv, back_uv) = (planar_uv(&front_cap, false, art_mid(&contours)), planar_uv(&back_cap, true, art_mid(&contours)));
        faces.push(Face { contours: front_cap, normal: [0.0, 0.0, 1.0], part: Part::Front, uv: front_uv, island: Island::Front });
        faces.push(Face { contours: back_cap, normal: [0.0, 0.0, -1.0], part: Part::Back, uv: back_uv, island: Island::Back });
    }
    Mesh { faces, closed: caps, vertex_normals: vec![], vertex_colors: vec![], concave: false }
}

/// The middle of the art's width (a back face is mirrored about it).
fn art_mid(contours: &[Vec<P2>]) -> f64 {
    let (lo, hi) = contours.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    if lo <= hi { (lo + hi) / 2.0 } else { 0.0 }
}

/// Planar texture coordinates: a point's own x and y (the art plane), or for a face seen from behind
/// x mirrored about `mid`, so art reads the right way round from there.
fn planar_uv(contours: &[Vec<V3>], back: bool, mid: f64) -> Vec<Vec<P2>> {
    contours.iter().map(|c| c.iter().map(|p| if back { [2.0 * mid - p[0], p[1]] } else { [p[0], p[1]] }).collect()).collect()
}

/// The (unnormalized) normal of a planar or nearly planar polygon (Newell's method).
pub fn newell(q: &[V3]) -> V3 {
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
    let mut kept: Vec<P2> = pts.iter().step_by(step).copied().collect();
    // an open profile keeps its last point, where it may meet the axis again
    if !closed && !(pts.len() - 1).is_multiple_of(step) {
        kept.extend(pts.last().copied());
    }
    let mut pts = kept;
    // a closed profile drawn against the axis (half a silhouette) has an edge on the axis, which sweeps
    // no surface: start right after it, so the profile (and v) runs from one pole to the other
    let on_axis = |p: P2| (p[0] - axis).abs() < 1e-6;
    if closed && let Some(k) = (0..pts.len()).find(|&k| on_axis(pts[k]) && on_axis(pts[(k + 1) % pts.len()])) {
        let n = pts.len();
        pts.rotate_left((k + 1) % n);
    }
    let edges = if closed { pts.len() } else { pts.len().saturating_sub(1) };
    // an open profile from the axis out and back to it (half a silhouette drawn as a polyline: a ball, a vase)
    // closes on the axis, so a full turn of it bounds a body just as a closed one does
    let shut = closed || (pts.len() > 2 && pts.first().is_some_and(|p| on_axis(*p)) && pts.last().is_some_and(|p| on_axis(*p)));
    let at = |p: P2, t: f64| -> V3 {
        let r = p[0] - axis;
        [axis + r * t.cos(), p[1], -r * t.sin()]
    };
    // Each profile edge's normal in the art plane, out of a closed profile (as for extrude; one shut by the axis
    // counts, its area closed along the axis); an open profile's surface shows both sides, so either side will do.
    let flip = shut && area2(&pts) > 0.0;
    // Cylindrical texture coordinates: u the distance around at the widest radius (art there keeps its
    // size; nearer the axis it narrows with the surface), v the distance down the profile.
    let widest = pts.iter().map(|p| (p[0] - axis).abs()).fold(0.0, f64::max).max(1e-9);
    let mut down = vec![0.0; pts.len() + 1];
    for k in 0..pts.len() {
        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
        down[k + 1] = down[k] + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    }
    let mut faces = Vec::with_capacity(edges * segments);
    for s in 0..segments {
        let (t0, t1) = (angle * s as f64 / segments as f64, angle * (s + 1) as f64 / segments as f64);
        let tm = (t0 + t1) / 2.0;
        for k in 0..edges {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            if on_axis(a) && on_axis(b) {
                continue;
            }
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let (nx, ny) = if flip { (dy, -dx) } else { (-dy, dx) };
            // the edge's normal turned with the sweep (the radial direction is (cos t, 0, −sin t))
            let Some(normal) = unit([nx * tm.cos(), ny, -nx * tm.sin()]) else { continue };
            let q = [at(a, t0), at(b, t0), at(b, t1), at(a, t1)];
            let uv = vec![vec![[t0 * widest, down[k]], [t0 * widest, down[k + 1]], [t1 * widest, down[k + 1]], [t1 * widest, down[k]]]];
            faces.push(Face { contours: vec![q.to_vec()], normal, part: Part::Side, uv, island: Island::Sides });
        }
    }
    // seen from outside, u must run to the right: mirror it where it runs the other way
    if let Some(f) = faces.first()
        && !right_handed(f)
    {
        let span = angle * widest;
        for f in &mut faces {
            f.uv.iter_mut().flatten().for_each(|t| t[0] = span - t[0]);
        }
    }
    let full = (angle - std::f64::consts::TAU).abs() < 1e-9;
    Mesh { faces, closed: shut && full, vertex_normals: vec![], vertex_colors: vec![], concave: false }
}

/// Does the face's texture run the right way round seen from outside (u right, v down, as in the art
/// plane): (∂P/∂u × ∂P/∂v) · n > 0, from its first three vertices? Degenerate faces count as yes.
pub(crate) fn right_handed(f: &Face) -> bool {
    let (Some(p), Some(t)) = (f.contours.first(), f.uv.first()) else { return true };
    if p.len() < 3 || t.len() < 3 {
        return true;
    }
    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let (d1, d2) = ([t[1][0] - t[0][0], t[1][1] - t[0][1]], [t[2][0] - t[0][0], t[2][1] - t[0][1]]);
    let det = d1[0] * d2[1] - d2[0] * d1[1];
    if det.abs() < 1e-12 {
        return true;
    }
    // [∂P/∂u ∂P/∂v] = [e1 e2] · [d1 d2]⁻¹
    let du = [0, 1, 2].map(|i| (e1[i] * d2[1] - e2[i] * d1[1]) / det);
    let dv = [0, 1, 2].map(|i| (-e1[i] * d2[0] + e2[i] * d1[0]) / det);
    let cross = [du[1] * dv[2] - du[2] * dv[1], du[2] * dv[0] - du[0] * dv[2], du[0] * dv[1] - du[1] * dv[0]];
    crate::dot(cross, f.normal) >= 0.0
}

/// Flat art turned in space (3D Rotate): the outline as one face without depth, shown from both
/// sides.
pub fn flat(contours: &[Vec<P2>]) -> Mesh {
    let contours: Vec<Vec<V3>> = contours.iter().filter_map(|c| clean(c)).map(|c| c.iter().map(|p| [p[0], p[1], 0.0]).collect()).collect();
    if contours.is_empty() {
        return Mesh::default();
    }
    let uv = planar_uv(&contours, false, 0.0);
    Mesh {
        faces: vec![Face { contours, normal: [0.0, 0.0, 1.0], part: Part::Front, uv, island: Island::Front }],
        closed: false,
        vertex_normals: vec![],
        vertex_colors: vec![],
        concave: false,
    }
}

/// Rounds of neighbour averaging that soften the crease along an inflated shape's middle.
const SMOOTHING_ROUNDS: usize = 6;

/// The rings of points just inside an inflated outline, in cells from it.
const RIM_RINGS: [f64; 2] = [0.25, 0.7];

/// Inflate the art (closed contours, holes included) into a cushion: each side rises by up to
/// `depth`, rounded like a quarter circle from the outline to where the art is widest. The art is
/// meshed as triangles (a constrained Delaunay triangulation of the outline, kept exact, and a grid of
/// about `resolution` points across inside it, 8–96), shaded smoothly through vertex normals; its rim
/// turns edge-on at the outline, like a balloon's.
/// `both_sides: false` keeps the back flat.
pub fn inflate(contours: &[Vec<P2>], depth: f64, both_sides: bool, resolution: usize) -> Mesh {
    use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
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
    let edges: Vec<(P2, P2)> = contours.iter().flat_map(|c| (0..c.len()).map(move |k| (c[k], c[(k + 1) % c.len()]))).collect();
    // the nearest point of the outline: its distance, and the direction from it into the art
    let nearest = |p: P2| -> (f64, P2) {
        let mut best = (f64::INFINITY, [0.0, 0.0]);
        for &(a, b) in &edges {
            let ab = [b[0] - a[0], b[1] - a[1]];
            let l2 = ab[0] * ab[0] + ab[1] * ab[1];
            let t = if l2 > 0.0 { (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let q = [a[0] + t * ab[0], a[1] + t * ab[1]];
            let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            if d < best.0 {
                best = (d, [(p[0] - q[0]) / d.max(1e-300), (p[1] - q[1]) / d.max(1e-300)]);
            }
        }
        best
    };
    let filled = |p: P2| contours.iter().filter(|c| inside(p, c)).count() % 2 == 1;
    // the outline, in steps of at most a cell, each point with the direction into the art there
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    // per vertex (by handle index): its distance in from the outline (None: on it) and the direction into the art
    let mut info: Vec<(Option<f64>, P2)> = Vec::new();
    let put = |cdt: &mut ConstrainedDelaunayTriangulation<Point2<f64>>, info: &mut Vec<(Option<f64>, P2)>, p: P2, at: (Option<f64>, P2)| {
        let h = cdt.insert(Point2::new(p[0], p[1])).ok()?;
        if h.index() >= info.len() {
            info.resize(h.index() + 1, (None, [0.0, 0.0]));
        }
        // a point already there keeps what it was (an outline point stays on the outline)
        if info[h.index()].0.is_some() || info[h.index()].1 == [0.0, 0.0] {
            info[h.index()] = at;
        }
        Some(h)
    };
    let inward = |a: P2, b: P2| -> P2 {
        let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt().max(1e-300);
        let perp = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
        let m = [(a[0] + b[0]) / 2.0 + perp[0] * cell * 1e-3, (a[1] + b[1]) / 2.0 + perp[1] * cell * 1e-3];
        if filled(m) { perp } else { [-perp[0], -perp[1]] }
    };
    for c in &contours {
        let n = c.len();
        let ins: Vec<P2> = (0..n).map(|k| inward(c[k], c[(k + 1) % n])).collect();
        let mut ring = Vec::new();
        for k in 0..n {
            let (a, b) = (c[k], c[(k + 1) % n]);
            // at a corner, the two sides' directions blended
            let g = ins[k];
            let gc = unit([ins[(k + n - 1) % n][0] + g[0], ins[(k + n - 1) % n][1] + g[1], 0.0]).map_or(g, |v| [v[0], v[1]]);
            ring.extend(put(&mut cdt, &mut info, a, (None, gc)));
            let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let steps = (len / cell).ceil().min(10_000.0) as usize;
            for s in 1..steps {
                let t = s as f64 / steps as f64;
                ring.extend(put(&mut cdt, &mut info, [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])], (None, g)));
            }
        }
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if a != b {
                // crossing outlines (art that overlaps itself) are split where they cross
                cdt.add_constraint_and_split(a, b, |p| p);
            }
        }
    }
    // Just inside the outline, rings of points at set distances: the rim rises steeply, so it needs
    // points at even distances all round, or its silhouette wobbles. Where the art is too narrow for a
    // ring (a sharp corner, a thin stroke) the ring leaves its points out.
    let rim: Vec<(P2, P2)> = cdt
        .vertices()
        .filter_map(|v| {
            let k = v.fix().index();
            let (d, g) = *info.get(k)?;
            d.is_none().then_some(([v.position().x, v.position().y], g))
        })
        .collect();
    let mut fixed: Vec<bool> = Vec::new();
    for &depth_in in &RIM_RINGS {
        let delta = depth_in * cell;
        for &(p, g) in &rim {
            let q = [p[0] + g[0] * delta, p[1] + g[1] * delta];
            if filled(q) {
                let (d, gq) = nearest(q);
                if d >= 0.8 * delta
                    && let Some(h) = put(&mut cdt, &mut info, q, (Some(d), gq))
                {
                    fixed.resize(fixed.len().max(h.index() + 1), false);
                    fixed[h.index()] = true;
                }
            }
        }
    }
    // inside: a grid of points, clear of the rings
    let clear = RIM_RINGS[RIM_RINGS.len() - 1] + 0.6;
    for j in 0..ny {
        for i in 0..nx {
            let p = [lo[0] + i as f64 * cell, lo[1] + j as f64 * cell];
            if filled(p) {
                let (d, g) = nearest(p);
                if d > clear * cell {
                    put(&mut cdt, &mut info, p, (Some(d), g));
                }
            }
        }
    }
    fixed.resize(cdt.num_vertices(), false);
    // points the splitting of crossed outlines added lie on the outline
    info.resize(cdt.num_vertices(), (None, [0.0, 0.0]));
    for v in cdt.vertices() {
        let k = v.fix().index();
        if info[k].0.is_none() && info[k].1 == [0.0, 0.0] {
            info[k].1 = nearest([v.position().x, v.position().y]).1;
        }
    }
    // The distance to the outline has a crease along the art's middle (where the nearest side changes): a
    // few rounds of averaging with the neighbours round it off, the outline and the rim's rings kept.
    let mut dist: Vec<f64> = info.iter().map(|(d, _)| d.unwrap_or(0.0)).collect();
    let around: Vec<Vec<usize>> = cdt.vertices().map(|v| v.out_edges().map(|e| e.to().fix().index()).collect()).collect();
    for _ in 0..SMOOTHING_ROUNDS {
        let next: Vec<f64> = (0..dist.len())
            .map(|k| match info[k].0 {
                None => 0.0,
                Some(_) if around[k].is_empty() || fixed[k] => dist[k],
                Some(_) => 0.5 * dist[k] + 0.5 * around[k].iter().map(|&n| dist[n]).sum::<f64>() / around[k].len() as f64,
            })
            .collect();
        dist = next;
    }
    // how far the outline lets the art rise: its widest point
    let reach = dist.iter().copied().fold(0.0, f64::max).max(cell);
    // a quarter circle: vertical at the outline, flat where the art is widest
    let height = |d: f64| depth * (1.0 - (1.0 - d / reach).clamp(0.0, 1.0).powi(2)).max(0.0).sqrt();
    let top = |k: usize, p: P2| -> V3 { [p[0], p[1], height(dist[k])] };
    let mid = art_mid(&contours);
    // the front's triangles (anticlockwise seen from the front), vertex indices and corners
    let mut tris: Vec<([usize; 3], [V3; 3])> = Vec::new();
    for f in cdt.inner_faces() {
        if 2 * tris.len() + 2 > MAX_FACES {
            break;
        }
        let vs = f.vertices();
        let ids = vs.map(|v| v.fix().index());
        let pts = vs.map(|v| [v.position().x, v.position().y]);
        let centroid = [(pts[0][0] + pts[1][0] + pts[2][0]) / 3.0, (pts[0][1] + pts[1][1] + pts[2][1]) / 3.0];
        if area2(&pts).abs() <= 1e-12 * cell * cell || !filled(centroid) {
            continue;
        }
        let corners = [top(ids[0], pts[0]), top(ids[1], pts[1]), top(ids[2], pts[2])];
        if newell(&corners)[2] < 0.0 {
            tris.push(([ids[0], ids[2], ids[1]], [corners[0], corners[2], corners[1]]));
        } else {
            tris.push((ids, corners));
        }
    }
    // Vertex normals: inside, the area-weighted normals of the triangles around (the smoothed surface's);
    // on the outline, straight out from the art, so the rim shades round and meets the back edge-on.
    let mut sums = vec![[0.0; 3]; dist.len()];
    for (ids, corners) in &tris {
        let n = newell(corners);
        for &k in ids {
            sums[k] = [sums[k][0] + n[0], sums[k][1] + n[1], sums[k][2] + n[2]];
        }
    }
    let normal_at = |k: usize| -> V3 {
        match info[k].0 {
            None => [-info[k].1[0], -info[k].1[1], 0.0],
            Some(_) => unit(sums[k]).unwrap_or([0.0, 0.0, 1.0]),
        }
    };
    let mut faces = Vec::with_capacity(2 * tris.len() + 1);
    let mut vertex_normals = Vec::with_capacity(2 * tris.len() + 1);
    for (ids, corners) in &tris {
        let n = unit(newell(corners)).unwrap_or([0.0, 0.0, 1.0]);
        let normals: Vec<V3> = ids.iter().map(|&k| normal_at(k)).collect();
        let front = corners.to_vec();
        if both_sides {
            let back: Vec<V3> = front.iter().rev().map(|p| [p[0], p[1], -p[2]]).collect();
            let uv = planar_uv(std::slice::from_ref(&back), true, mid);
            vertex_normals.push(vec![normals.iter().rev().map(|n| [n[0], n[1], -n[2]]).collect()]);
            faces.push(Face { contours: vec![back], normal: [n[0], n[1], -n[2]], part: Part::Side, uv, island: Island::Back });
        }
        let uv = planar_uv(std::slice::from_ref(&front), false, mid);
        vertex_normals.push(vec![normals]);
        faces.push(Face { contours: vec![front], normal: n, part: Part::Side, uv, island: Island::Front });
    }
    if !both_sides {
        let back: Vec<Vec<V3>> = contours.iter().map(|c| c.iter().map(|p| [p[0], p[1], 0.0]).collect()).collect();
        let uv = planar_uv(&back, true, mid);
        vertex_normals.push(back.iter().map(|r| vec![[0.0, 0.0, -1.0]; r.len()]).collect());
        faces.push(Face { contours: back, normal: [0.0, 0.0, -1.0], part: Part::Side, uv, island: Island::Back });
    }
    Mesh { faces, closed: true, vertex_normals, vertex_colors: vec![], concave: false }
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
