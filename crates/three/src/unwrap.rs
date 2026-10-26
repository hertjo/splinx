//! Unwrapping: laying a solid's faces out flat in UV space, by one of several methods ([`Unwrap`]).
//!
//! - **Smart** (what models without texture coordinates get): the surface is split into charts, regions
//!   whose faces look roughly the same way (grown from the largest face while each new face is within
//!   66° of the chart's mean direction). Each chart is flattened by least-squares conformal mapping
//!   (Lévy et al., 2002), which keeps angles, so a checker's squares stay square: every triangle adds the
//!   two equations of the Cauchy–Riemann condition, two far-apart vertices are pinned, and the rest solved
//!   by conjugate gradients on the normal equations. Charts are scaled to their true area, turned to lie
//!   along their length and packed in rows. Faces with holes (an extrusion's caps) are flat already: each
//!   is a chart projected onto its own plane.
//! - **Box**: each face projected onto the side of a box it faces most; connected faces on one side form
//!   a chart. **Spherical**, **Cylindrical**: around the solid's centre (and vertical axis). **Planar**:
//!   straight on, the front and the back.
//!
//! Every chart reads the right way round seen from outside (u right, v down). Units stay points.

use std::collections::HashMap;

use crate::mesh::{Face, Island, Mesh, right_handed};
use crate::{P2, V3, sub, unit};

/// How a solid's faces are laid out in UV space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unwrap {
    /// As the solid was built: an extrusion's caps and wall strip, a revolve's wrap, a model's own
    /// texture coordinates (models without them: [`Unwrap::Smart`]).
    #[default]
    Auto,
    Smart,
    Box,
    Spherical,
    Cylindrical,
    Planar,
}

impl Unwrap {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "automatic" => Self::Auto,
            "smart" | "conformal" | "lscm" => Self::Smart,
            "box" | "cube" => Self::Box,
            "spherical" | "sphere" => Self::Spherical,
            "cylindrical" | "cylinder" => Self::Cylindrical,
            "planar" | "plane" => Self::Planar,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Smart => "smart",
            Self::Box => "box",
            Self::Spherical => "spherical",
            Self::Cylindrical => "cylindrical",
            Self::Planar => "planar",
        }
    }

    pub const ALL: [Self; 6] = [Self::Auto, Self::Smart, Self::Box, Self::Spherical, Self::Cylindrical, Self::Planar];
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn area3(c: &[V3]) -> f64 {
    let n = crate::mesh::newell(c);
    dot(n, n).sqrt() / 2.0
}

/// Two directions spanning the plane at right angles to `n` (u, v), so that u × v = n.
fn basis(n: V3) -> (V3, V3) {
    let up = if n[1].abs() < 0.9 { [0.0, -1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    // v runs down the page as seen from outside: along −up projected onto the plane
    let v = unit(sub([-up[0], -up[1], -up[2]], [n[0] * -dot(up, n), n[1] * -dot(up, n), n[2] * -dot(up, n)])).unwrap_or([0.0, 1.0, 0.0]);
    let u = unit(cross(v, n)).unwrap_or([1.0, 0.0, 0.0]);
    (u, v)
}

impl Mesh {
    /// Lay the faces out again with `method` ([`Unwrap::Auto`] keeps the layout the solid was built with).
    pub fn unwrap(&mut self, method: Unwrap) {
        if self.faces.is_empty() {
            return;
        }
        match method {
            Unwrap::Auto => {}
            Unwrap::Smart => charts_unwrap(self, true),
            Unwrap::Box => charts_unwrap(self, false),
            Unwrap::Spherical | Unwrap::Cylindrical => around(self, method == Unwrap::Spherical),
            Unwrap::Planar => {
                let (lo, hi) = bounds(self);
                let mid = (lo[0] + hi[0]) / 2.0;
                for f in &mut self.faces {
                    let back = f.normal[2] < 0.0;
                    f.island = if back { Island::Back } else { Island::Front };
                    f.uv =
                        f.contours.iter().map(|c| c.iter().map(|p| if back { [2.0 * mid - p[0], p[1]] } else { [p[0], p[1]] }).collect()).collect();
                }
            }
        }
    }
}

fn bounds(m: &Mesh) -> (V3, V3) {
    m.faces.iter().flat_map(|f| f.contours.iter().flatten()).fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(lo, hi), p| {
        ([lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])], [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])])
    })
}

/// Spherical or cylindrical: u around the vertical axis at the widest radius from the front (towards the
/// viewer) to the right; v the angle down from the top (spherical, at that radius) or the height.
fn around(m: &mut Mesh, sphere: bool) {
    let (lo, hi) = bounds(m);
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let pts = || m.faces.iter().flat_map(|f| f.contours.iter().flatten());
    let radius = if sphere {
        pts().map(|p| dot(sub(*p, c), sub(*p, c)).sqrt()).fold(0.0, f64::max)
    } else {
        pts().map(|p| (p[0] - c[0]).hypot(p[2] - c[2])).fold(0.0, f64::max)
    }
    .max(1e-9);
    let ring = std::f64::consts::TAU * radius;
    for f in &mut m.faces {
        f.island = Island::Surface;
        let mut uv: Vec<Vec<P2>> = f
            .contours
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|p| {
                        let d = sub(*p, c);
                        let u = d[0].atan2(d[2]) * radius;
                        let v = if sphere {
                            let r = dot(d, d).sqrt().max(1e-12);
                            (d[1] / r).clamp(-1.0, 1.0).acos().mul_add(-1.0, std::f64::consts::PI) * radius
                        } else {
                            p[1]
                        };
                        [u, v]
                    })
                    .collect()
            })
            .collect();
        // a face across the seam (behind the solid) keeps its corners together
        let us: Vec<f64> = uv.iter().flatten().map(|t| t[0]).collect();
        let (a, b) = (us.iter().copied().fold(f64::INFINITY, f64::min), us.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        if b - a > ring / 2.0 {
            uv.iter_mut().flatten().filter(|t| t[0] < 0.0).for_each(|t| t[0] += ring);
        }
        f.uv = uv;
    }
    // u must run to the right seen from outside: mirror the whole wrap if most faces say otherwise
    let wrong = m.faces.iter().filter(|f| !right_handed(f)).count();
    if wrong * 2 > m.faces.len() {
        for f in &mut m.faces {
            f.uv.iter_mut().flatten().for_each(|t| t[0] = -t[0]);
        }
    }
}

/// The faces' corners as shared vertices (by position): per face, per contour, the vertex numbers.
fn shared_vertices(m: &Mesh) -> (Vec<V3>, Vec<Vec<Vec<usize>>>) {
    let (lo, hi) = bounds(m);
    let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]).max(1e-9);
    let q = 1e6 / size;
    let key = |p: &V3| ((p[0] * q).round() as i64, (p[1] * q).round() as i64, (p[2] * q).round() as i64);
    let mut ids: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut verts = vec![];
    let idx = m
        .faces
        .iter()
        .map(|f| {
            f.contours
                .iter()
                .map(|c| {
                    c.iter()
                        .map(|p| {
                            *ids.entry(key(p)).or_insert_with(|| {
                                verts.push(*p);
                                verts.len() - 1
                            })
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    (verts, idx)
}

/// Charts: grown by facing direction (smart) or by the box side faced most (box), then flattened (LSCM,
/// or the projection) and packed.
fn charts_unwrap(m: &mut Mesh, smart: bool) {
    let (verts, idx) = shared_vertices(m);
    let n = m.faces.len();
    // faces sharing an edge
    let mut by_edge: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (fi, f) in idx.iter().enumerate() {
        for c in f {
            for k in 0..c.len() {
                let (a, b) = (c[k], c[(k + 1) % c.len()]);
                if a != b {
                    by_edge.entry((a.min(b), a.max(b))).or_default().push(fi);
                }
            }
        }
    }
    let neighbours = |fi: usize| -> Vec<usize> {
        let mut out = vec![];
        for c in &idx[fi] {
            for k in 0..c.len() {
                let (a, b) = (c[k], c[(k + 1) % c.len()]);
                for &g in by_edge.get(&(a.min(b), a.max(b))).into_iter().flatten() {
                    if g != fi {
                        out.push(g);
                    }
                }
            }
        }
        out
    };
    let areas: Vec<f64> = m.faces.iter().map(|f| f.contours.first().map_or(0.0, |c| area3(c))).collect();
    // a face with holes, or a polygon of many sides, is flat already: a chart of its own
    let alone = |f: &Face| f.contours.len() > 1 || f.contours.first().is_some_and(|c| c.len() > 4);
    let side = |nv: V3| -> usize {
        let (ax, ay, az) = (nv[0].abs(), nv[1].abs(), nv[2].abs());
        if az >= ax && az >= ay {
            if nv[2] >= 0.0 { 0 } else { 1 }
        } else if ax >= ay {
            if nv[0] >= 0.0 { 2 } else { 3 }
        } else if nv[1] >= 0.0 {
            4
        } else {
            5
        }
    };
    let mut chart_of = vec![usize::MAX; n];
    let mut charts: Vec<Vec<usize>> = vec![];
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| areas[*b].total_cmp(&areas[*a]));
    let cos = 66f64.to_radians().cos();
    for &seed in &order {
        if chart_of[seed] != usize::MAX {
            continue;
        }
        let id = charts.len();
        chart_of[seed] = id;
        let mut members = vec![seed];
        if !alone(&m.faces[seed]) {
            let mut mean = m.faces[seed].normal.map(|v| v * areas[seed]);
            let seed_side = side(m.faces[seed].normal);
            let mut queue = std::collections::VecDeque::from([seed]);
            while let Some(f) = queue.pop_front() {
                for g in neighbours(f) {
                    if chart_of[g] != usize::MAX || alone(&m.faces[g]) {
                        continue;
                    }
                    let fits =
                        if smart { unit(mean).is_some_and(|d| dot(d, m.faces[g].normal) >= cos) } else { side(m.faces[g].normal) == seed_side };
                    if fits {
                        chart_of[g] = id;
                        members.push(g);
                        mean = [0, 1, 2].map(|k| mean[k] + m.faces[g].normal[k] * areas[g]);
                        queue.push_back(g);
                    }
                }
            }
        }
        charts.push(members);
    }
    // flatten each chart: per face, per contour, the UV of each corner
    let mut flat: Vec<(Vec<usize>, HashMap<usize, P2>)> = vec![];
    for members in &charts {
        let mean = members.iter().fold([0.0; 3], |a, f| [0, 1, 2].map(|k| a[k] + m.faces[*f].normal[k] * areas[*f]));
        let normal = unit(mean).unwrap_or(m.faces[members[0]].normal);
        let (bu, bv) = if smart || members.len() == 1 && alone(&m.faces[members[0]]) {
            basis(normal)
        } else {
            // box: the side's own axes, seen from outside
            basis(match side(m.faces[members[0]].normal) {
                0 => [0.0, 0.0, 1.0],
                1 => [0.0, 0.0, -1.0],
                2 => [1.0, 0.0, 0.0],
                3 => [-1.0, 0.0, 0.0],
                4 => [0.0, 1.0, 0.0],
                _ => [0.0, -1.0, 0.0],
            })
        };
        let mut uv: HashMap<usize, P2> = HashMap::new();
        for f in members {
            for c in &idx[*f] {
                for &v in c {
                    uv.entry(v).or_insert_with(|| [dot(verts[v], bu), dot(verts[v], bv)]);
                }
            }
        }
        if smart && members.len() > 1 {
            conformal(&verts, members.iter().flat_map(|f| triangles_of(&idx[*f])).collect(), &mut uv);
        }
        flat.push((members.clone(), uv));
    }
    // each chart at its true size, mirrored if it reads backwards, turned to lie along its length
    // (faces, UV per vertex, bounds)
    type Chart = (Vec<usize>, HashMap<usize, P2>, [f64; 2], [f64; 2]);
    let mut placed: Vec<Chart> = vec![];
    for (members, mut uv) in flat {
        let tris: Vec<[usize; 3]> = members.iter().flat_map(|f| triangles_of(&idx[*f])).collect();
        let a3: f64 = members.iter().map(|f| areas[*f]).sum();
        let a2: f64 = tris
            .iter()
            .map(|t| {
                let (p, q, r) = (uv[&t[0]], uv[&t[1]], uv[&t[2]]);
                ((q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1])) / 2.0
            })
            .sum();
        if a2.abs() > 1e-18 && a3 > 0.0 {
            let s = (a3 / a2.abs()).sqrt();
            uv.values_mut().for_each(|t| *t = [t[0] * s, t[1] * s]);
        }
        // reads backwards seen from outside: mirror it
        let mut probe = m.faces[members[0]].clone();
        probe.uv = idx[members[0]].iter().map(|c| c.iter().map(|v| uv[v]).collect()).collect();
        if !right_handed(&probe) {
            uv.values_mut().for_each(|t| t[0] = -t[0]);
        }
        // along its length: its principal axis horizontal (a turn, never a mirror)
        let k = uv.len().max(1) as f64;
        let c = uv.values().fold([0.0; 2], |a, t| [a[0] + t[0] / k, a[1] + t[1] / k]);
        let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
        for t in uv.values() {
            let (x, y) = (t[0] - c[0], t[1] - c[1]);
            sxx += x * x;
            sxy += x * y;
            syy += y * y;
        }
        let angle = 0.5 * (2.0 * sxy).atan2(sxx - syy);
        let (sin, cos) = (-angle).sin_cos();
        uv.values_mut().for_each(|t| {
            let (x, y) = (t[0] - c[0], t[1] - c[1]);
            *t = [x * cos - y * sin, x * sin + y * cos];
        });
        let (lo, hi) = uv.values().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), t| {
            ([lo[0].min(t[0]), lo[1].min(t[1])], [hi[0].max(t[0]), hi[1].max(t[1])])
        });
        placed.push((members, uv, lo, hi));
    }
    // pack in rows, tallest first, about as wide as tall overall
    placed.sort_by(|a, b| (b.3[1] - b.2[1]).total_cmp(&(a.3[1] - a.2[1])));
    let total: f64 = placed.iter().map(|p| (p.3[0] - p.2[0]) * (p.3[1] - p.2[1])).sum();
    let gap = 0.02 * total.sqrt().max(1e-9);
    let width = (total.sqrt() * 1.15).max(placed.iter().map(|p| p.3[0] - p.2[0]).fold(0.0, f64::max));
    let (mut x, mut y, mut row) = (0.0, 0.0, 0.0f64);
    for (members, uv, lo, hi) in placed {
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        if x > 0.0 && x + w > width {
            x = 0.0;
            y += row + gap;
            row = 0.0;
        }
        for f in members {
            m.faces[f].island = Island::Surface;
            m.faces[f].uv = idx[f].iter().map(|c| c.iter().map(|v| [uv[v][0] - lo[0] + x, uv[v][1] - lo[1] + y]).collect()).collect();
        }
        x += w + gap;
        row = row.max(h);
    }
}

/// A face's triangles (its first contour fanned; faces with holes have no part in a conformal solve).
fn triangles_of(face: &[Vec<usize>]) -> Vec<[usize; 3]> {
    match face {
        [c] if c.len() >= 3 => (1..c.len() - 1).map(|k| [c[0], c[k], c[k + 1]]).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect(),
        _ => vec![],
    }
}

/// Least-squares conformal map of the triangles `tris` (vertex numbers into `verts`), starting from `uv`
/// (a projection, which also gives the two pinned vertices their places), written back into `uv`.
fn conformal(verts: &[V3], tris: Vec<[usize; 3]>, uv: &mut HashMap<usize, P2>) {
    let mut ids: Vec<usize> = uv.keys().copied().collect();
    ids.sort_unstable();
    if ids.len() < 3 || tris.is_empty() {
        return;
    }
    let local: HashMap<usize, usize> = ids.iter().enumerate().map(|(k, v)| (*v, k)).collect();
    // pins: a vertex far from the first, and the vertex farthest from that
    let d2 = |a: usize, b: usize| dot(sub(verts[a], verts[b]), sub(verts[a], verts[b]));
    let p0 = *ids.iter().max_by(|a, b| d2(**a, ids[0]).total_cmp(&d2(**b, ids[0]))).unwrap_or(&ids[0]);
    let p1 = *ids.iter().max_by(|a, b| d2(**a, p0).total_cmp(&d2(**b, p0))).unwrap_or(&ids[0]);
    if p0 == p1 {
        return;
    }
    let pinned = |v: usize| v == p0 || v == p1;
    // unknowns: (u, v) of every free vertex
    let free: Vec<usize> = ids.iter().copied().filter(|v| !pinned(*v)).collect();
    let col: HashMap<usize, usize> = free.iter().enumerate().map(|(k, v)| (*v, k)).collect();
    let _ = &local;
    // rows: per triangle, Σ_j W_j U_j = 0 (complex), W_j from the triangle in its own plane, / √(2·area)
    let mut rows: Vec<Vec<(usize, f64)>> = vec![];
    let mut rhs: Vec<f64> = vec![];
    for t in &tris {
        let (a, b, c) = (verts[t[0]], verts[t[1]], verts[t[2]]);
        let e1 = sub(b, a);
        let nrm = cross(e1, sub(c, a));
        let area2 = dot(nrm, nrm).sqrt();
        if area2 < 1e-18 {
            continue;
        }
        let x = unit(e1).unwrap_or([1.0, 0.0, 0.0]);
        let y = unit(cross(nrm, e1)).unwrap_or([0.0, 1.0, 0.0]);
        let p = [[0.0, 0.0], [dot(e1, x), dot(e1, y)], [dot(sub(c, a), x), dot(sub(c, a), y)]];
        let w = 1.0 / area2.sqrt();
        // W_j = (x_{j+2} − x_{j+1}) + i (y_{j+2} − y_{j+1})
        let ws: Vec<(f64, f64)> =
            (0..3).map(|j| ((p[(j + 2) % 3][0] - p[(j + 1) % 3][0]) * w, (p[(j + 2) % 3][1] - p[(j + 1) % 3][1]) * w)).collect();
        // real part: Σ a u − b v; imaginary: Σ b u + a v
        let (mut re, mut im) = (vec![], vec![]);
        let (mut re_b, mut im_b) = (0.0, 0.0);
        for (j, &(wa, wb)) in ws.iter().enumerate() {
            let vtx = t[j];
            if pinned(vtx) {
                let q = uv[&vtx];
                re_b -= wa * q[0] - wb * q[1];
                im_b -= wb * q[0] + wa * q[1];
            } else {
                let k = col[&vtx];
                re.push((2 * k, wa));
                re.push((2 * k + 1, -wb));
                im.push((2 * k, wb));
                im.push((2 * k + 1, wa));
            }
        }
        rows.push(re);
        rhs.push(re_b);
        rows.push(im);
        rhs.push(im_b);
    }
    let unknowns = 2 * free.len();
    let mut x: Vec<f64> = free.iter().flat_map(|v| uv[v]).collect();
    let mul = |x: &[f64]| -> Vec<f64> { rows.iter().map(|r| r.iter().map(|(c, w)| w * x[*c]).sum()).collect() };
    let mul_t = |y: &[f64]| -> Vec<f64> {
        let mut out = vec![0.0; unknowns];
        for (r, yv) in rows.iter().zip(y) {
            for (c, w) in r {
                out[*c] += w * yv;
            }
        }
        out
    };
    // CGLS
    let ax = mul(&x);
    let mut r: Vec<f64> = rhs.iter().zip(&ax).map(|(b, a)| b - a).collect();
    let mut s = mul_t(&r);
    let mut p = s.clone();
    let mut gamma: f64 = s.iter().map(|v| v * v).sum();
    let start = gamma;
    let iterations = (20.0 * (unknowns as f64).sqrt()) as usize + 100;
    for _ in 0..iterations.min(4000) {
        if gamma <= 1e-20 * start.max(1e-300) || gamma == 0.0 {
            break;
        }
        let q = mul(&p);
        let qq: f64 = q.iter().map(|v| v * v).sum();
        if qq <= 0.0 || !qq.is_finite() {
            break;
        }
        let alpha = gamma / qq;
        x.iter_mut().zip(&p).for_each(|(xv, pv)| *xv += alpha * pv);
        r.iter_mut().zip(&q).for_each(|(rv, qv)| *rv -= alpha * qv);
        s = mul_t(&r);
        let next: f64 = s.iter().map(|v| v * v).sum();
        let beta = next / gamma;
        p.iter_mut().zip(&s).for_each(|(pv, sv)| *pv = sv + beta * *pv);
        gamma = next;
    }
    if x.iter().all(|v| v.is_finite()) {
        for (k, v) in free.iter().enumerate() {
            uv.insert(*v, [x[2 * k], x[2 * k + 1]]);
        }
    }
}
