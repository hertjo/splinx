//! Booleans on solids: [`union`], [`subtract`] and [`intersect`] of closed meshes, by binary space partitioning
//! (Laidlaw, Trumbore and Hughes's constructive solid geometry, in the form of Evan Wallace's csg.js).
//!
//! Each solid's faces are cut by the other's planes; the pieces inside (or outside) the other are kept. Faces
//! keep their part, UV island and texture coordinates (interpolated where they are cut), so materials and
//! mapped art carry over; a convex face stays one polygon, and a cap with holes or a concave outline is
//! triangulated in its plane first. The trees are walked with explicit stacks: a convex solid's tree is a
//! chain as deep as it has faces, which recursion would not survive.

use crate::{Face, Island, Mesh, P2, Part, V3, dot, newell, sub, unit};

/// Points closer to a plane than this (in points) lie on it.
const EPS: f64 = 1e-5;

#[derive(Clone, Debug)]
struct Poly {
    v: Vec<V3>,
    uv: Vec<P2>,
    n: V3,
    w: f64,
    part: Part,
    island: Island,
    /// The input face it was cut from: pieces of one face are merged back into one face at the end.
    src: usize,
}

impl Poly {
    /// A polygon of `v` (convex, in order round its plane) facing like `towards`, or None when degenerate.
    fn new(mut v: Vec<V3>, mut uv: Vec<P2>, towards: V3, part: Part, island: Island, src: usize) -> Option<Self> {
        if v.len() < 3 || v.iter().flatten().any(|c| !c.is_finite()) {
            return None;
        }
        let mut n = unit(newell(&v))?;
        if dot(n, towards) < 0.0 {
            v.reverse();
            uv.reverse();
            n = [-n[0], -n[1], -n[2]];
        }
        let w = dot(n, v[0]);
        Some(Self { v, uv, n, w, part, island, src })
    }

    fn flip(&mut self) {
        self.v.reverse();
        self.uv.reverse();
        self.n = [-self.n[0], -self.n[1], -self.n[2]];
        self.w = -self.w;
    }
}

const COPLANAR: u8 = 0;
const FRONT: u8 = 1;
const BACK: u8 = 2;

/// `p` split by the plane (`n`, `w`): into the coplanar ones facing with it or against it, and the pieces
/// in front of it and behind it.
fn split(n: V3, w: f64, p: Poly, co_front: &mut Vec<Poly>, co_back: &mut Vec<Poly>, front: &mut Vec<Poly>, back: &mut Vec<Poly>) {
    let mut kind = 0u8;
    let types: Vec<u8> =
        p.v.iter()
            .map(|q| {
                let t = dot(n, *q) - w;
                let k = if t < -EPS {
                    BACK
                } else if t > EPS {
                    FRONT
                } else {
                    COPLANAR
                };
                kind |= k;
                k
            })
            .collect();
    match kind {
        COPLANAR => {
            if dot(n, p.n) > 0.0 {
                co_front.push(p)
            } else {
                co_back.push(p)
            }
        }
        FRONT => front.push(p),
        BACK => back.push(p),
        _ => {
            let (mut fv, mut fu, mut bv, mut bu) = (vec![], vec![], vec![], vec![]);
            let m = p.v.len();
            for i in 0..m {
                let j = (i + 1) % m;
                let (ti, tj) = (types[i], types[j]);
                let (vi, vj) = (p.v[i], p.v[j]);
                let (ui, uj) = (p.uv.get(i).copied().unwrap_or([0.0; 2]), p.uv.get(j).copied().unwrap_or([0.0; 2]));
                if ti != BACK {
                    fv.push(vi);
                    fu.push(ui);
                }
                if ti != FRONT {
                    bv.push(vi);
                    bu.push(ui);
                }
                if (ti | tj) == (FRONT | BACK) {
                    let d = sub(vj, vi);
                    let t = (w - dot(n, vi)) / dot(n, d);
                    let q = [vi[0] + d[0] * t, vi[1] + d[1] * t, vi[2] + d[2] * t];
                    let u = [ui[0] + (uj[0] - ui[0]) * t, ui[1] + (uj[1] - ui[1]) * t];
                    fv.push(q);
                    fu.push(u);
                    bv.push(q);
                    bu.push(u);
                }
            }
            let piece = |v: Vec<V3>, uv: Vec<P2>| (v.len() >= 3).then(|| Poly { v, uv, ..p.clone() });
            front.extend(piece(fv, fu));
            back.extend(piece(bv, bu));
        }
    }
}

#[derive(Default)]
struct Node {
    plane: Option<(V3, f64)>,
    front: Option<usize>,
    back: Option<usize>,
    polys: Vec<Poly>,
}

/// A BSP tree, its nodes in an arena (the root first).
struct Bsp {
    nodes: Vec<Node>,
}

impl Bsp {
    fn new(polys: Vec<Poly>) -> Self {
        let mut b = Self { nodes: vec![Node::default()] };
        b.build(polys);
        b
    }

    /// Add `polys` to the tree, splitting them down it.
    fn build(&mut self, polys: Vec<Poly>) {
        let mut stack = vec![(0usize, polys)];
        while let Some((at, polys)) = stack.pop() {
            if polys.is_empty() {
                continue;
            }
            let (n, w) = *self.nodes[at].plane.get_or_insert((polys[0].n, polys[0].w));
            let (mut cf, mut cb, mut f, mut b) = (vec![], vec![], vec![], vec![]);
            for p in polys {
                split(n, w, p, &mut cf, &mut cb, &mut f, &mut b);
            }
            self.nodes[at].polys.extend(cf);
            self.nodes[at].polys.extend(cb);
            for (side, list) in [(true, f), (false, b)] {
                if list.is_empty() {
                    continue;
                }
                let child = if side { self.nodes[at].front } else { self.nodes[at].back };
                let child = child.unwrap_or_else(|| {
                    self.nodes.push(Node::default());
                    let k = self.nodes.len() - 1;
                    if side {
                        self.nodes[at].front = Some(k)
                    } else {
                        self.nodes[at].back = Some(k)
                    }
                    k
                });
                stack.push((child, list));
            }
        }
    }

    /// `polys` with the parts inside this tree's solid removed.
    fn clip(&self, polys: Vec<Poly>) -> Vec<Poly> {
        let mut out = vec![];
        let mut stack = vec![(0usize, polys)];
        while let Some((at, polys)) = stack.pop() {
            let node = &self.nodes[at];
            let Some((n, w)) = node.plane else {
                out.extend(polys);
                continue;
            };
            let (mut cf, mut cb, mut f, mut b) = (vec![], vec![], vec![], vec![]);
            for p in polys {
                split(n, w, p, &mut cf, &mut cb, &mut f, &mut b);
            }
            f.extend(cf);
            b.extend(cb);
            match node.front {
                Some(k) => stack.push((k, f)),
                None => out.extend(f),
            }
            // behind a leaf is inside the solid: dropped
            if let Some(k) = node.back {
                stack.push((k, b));
            }
        }
        out
    }

    /// Remove the parts of this tree's polygons inside `other`'s solid.
    fn clip_to(&mut self, other: &Bsp) {
        for node in &mut self.nodes {
            let polys = std::mem::take(&mut node.polys);
            node.polys = other.clip(polys);
        }
    }

    /// Turn the solid inside out.
    fn invert(&mut self) {
        for node in &mut self.nodes {
            for p in &mut node.polys {
                p.flip();
            }
            if let Some((n, w)) = &mut node.plane {
                *n = [-n[0], -n[1], -n[2]];
                *w = -*w;
            }
            std::mem::swap(&mut node.front, &mut node.back);
        }
    }

    fn polygons(&self) -> Vec<Poly> {
        self.nodes.iter().flat_map(|n| n.polys.iter().cloned()).collect()
    }
}

/// The polygons of a closed mesh (None for an open surface: it has no inside to combine).
fn polys(m: &Mesh, first: usize) -> Option<Vec<Poly>> {
    if !m.closed {
        return None;
    }
    let mut out = vec![];
    for (k, f) in m.faces.iter().enumerate() {
        let src = first + k;
        let one = f.contours.len() == 1 && f.contours[0].len() >= 3;
        if one && convex(&f.contours[0], f.normal) {
            out.extend(Poly::new(f.contours[0].clone(), f.uv.first().cloned().unwrap_or_default(), f.normal, f.part, f.island, src));
        } else {
            for (v, (_, uv)) in crate::trace::face_triangles(f, None) {
                out.extend(Poly::new(v.to_vec(), uv.to_vec(), f.normal, f.part, f.island, src));
            }
        }
    }
    Some(out)
}

/// Is the planar ring `c` (facing `n`) convex?
fn convex(c: &[V3], n: V3) -> bool {
    let m = c.len();
    (0..m).all(|i| {
        let (a, b, d) = (c[i], c[(i + 1) % m], c[(i + 2) % m]);
        let (e, g) = (sub(b, a), sub(d, b));
        let x = [e[1] * g[2] - e[2] * g[1], e[2] * g[0] - e[0] * g[2], e[0] * g[1] - e[1] * g[0]];
        dot(x, n) >= -1e-9
    })
}

fn mesh(polys: Vec<Poly>) -> Mesh {
    let mut groups: std::collections::BTreeMap<usize, Vec<Poly>> = std::collections::BTreeMap::new();
    for p in polys {
        groups.entry(p.src).or_default().push(p);
    }
    let faces = groups.into_values().flat_map(merge).collect();
    Mesh { faces, closed: true, vertex_normals: vec![], vertex_colors: vec![], concave: true }
}

fn face(p: Poly) -> Face {
    Face { contours: vec![p.v], normal: p.n, part: p.part, uv: vec![p.uv], island: p.island }
}

/// The pieces cut from one face, merged back into one face (its outline and any holes): drawn as vector art, a
/// face in many pieces would show their seams. Where one piece's corner lies on another's edge (a T-junction),
/// the edge is split there; then the edges two pieces share cancel and the rest chain into the outlines. If they
/// don't chain cleanly the pieces are kept as they are.
fn merge(group: Vec<Poly>) -> Vec<Face> {
    // ordered maps: the outlines are walked in the same order on every run (the same document, the same pixels)
    use std::collections::BTreeMap as HashMap;
    if group.len() < 2 {
        return group.into_iter().map(face).collect();
    }
    type K = (i64, i64, i64);
    const Q: f64 = 1e-4;
    let key = |q: V3| -> K { ((q[0] / Q).round() as i64, (q[1] / Q).round() as i64, (q[2] / Q).round() as i64) };
    let mut at: HashMap<K, (V3, P2)> = HashMap::new();
    for p in &group {
        for (i, q) in p.v.iter().enumerate() {
            at.entry(key(*q)).or_insert((*q, p.uv.get(i).copied().unwrap_or([0.0; 2])));
        }
    }
    let points: Vec<(K, V3)> = at.iter().map(|(k, (q, _))| (*k, *q)).collect();
    // every piece's edges, split where another piece's corner lies on them
    let mut count: HashMap<(K, K), i32> = HashMap::new();
    let mut push = |a: K, b: K| {
        if a == b {
            return;
        }
        match count.get_mut(&(b, a)) {
            Some(c) if *c > 0 => *c -= 1,
            _ => *count.entry((a, b)).or_default() += 1,
        }
    };
    for p in &group {
        let m = p.v.len();
        for i in 0..m {
            let (a, b) = (p.v[i], p.v[(i + 1) % m]);
            let d = sub(b, a);
            let len2 = dot(d, d);
            if len2 < 1e-18 {
                continue;
            }
            let (ka, kb) = (key(a), key(b));
            let mut on: Vec<(f64, K)> = points
                .iter()
                .filter(|(k, _)| *k != ka && *k != kb)
                .filter_map(|(k, q)| {
                    let t = dot(sub(*q, a), d) / len2;
                    if t <= 1e-9 || t >= 1.0 - 1e-9 {
                        return None;
                    }
                    let f = [a[0] + d[0] * t - q[0], a[1] + d[1] * t - q[1], a[2] + d[2] * t - q[2]];
                    (dot(f, f) < Q * Q).then_some((t, *k))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut prev = ka;
            for (_, k) in on {
                push(prev, k);
                prev = k;
            }
            push(prev, kb);
        }
    }
    let mut next: HashMap<K, Vec<K>> = HashMap::new();
    let mut left = 0usize;
    for ((a, b), c) in &count {
        for _ in 0..*c {
            next.entry(*a).or_default().push(*b);
            left += 1;
        }
    }
    let fallback = |group: Vec<Poly>| group.into_iter().map(face).collect::<Vec<_>>();
    let mut loops: Vec<Vec<K>> = vec![];
    while left > 0 {
        let Some(start) = next.iter().find(|(_, v)| !v.is_empty()).map(|(k, _)| *k) else { break };
        let mut ring = vec![start];
        let mut cur = start;
        loop {
            let Some(n) = next.get_mut(&cur).and_then(Vec::pop) else { return fallback(group) };
            left -= 1;
            if n == start {
                break;
            }
            ring.push(n);
            cur = n;
            if ring.len() > 4 * at.len() + 8 {
                return fallback(group);
            }
        }
        loops.push(ring);
    }
    let n = group[0].n;
    let (part, island) = (group[0].part, group[0].island);
    let mut contours = vec![];
    let mut uvs = vec![];
    for ring in loops {
        let pts: Vec<(V3, P2)> = ring.iter().filter_map(|k| at.get(k).copied()).collect();
        // straight runs as one edge
        let m = pts.len();
        let kept: Vec<(V3, P2)> = (0..m)
            .filter(|&i| {
                let (a, b, c) = (pts[(i + m - 1) % m].0, pts[i].0, pts[(i + 1) % m].0);
                let (e, g) = (sub(b, a), sub(c, b));
                let x = [e[1] * g[2] - e[2] * g[1], e[2] * g[0] - e[0] * g[2], e[0] * g[1] - e[1] * g[0]];
                dot(x, x).sqrt() > 1e-9 * (dot(e, e).sqrt() * dot(g, g).sqrt()).max(1e-12) || dot(e, g) < 0.0
            })
            .map(|i| pts[i])
            .collect();
        // a sliver left by points that didn't weld: no area, dropped
        if kept.len() < 3 || dot(newell(&kept.iter().map(|p| p.0).collect::<Vec<_>>()), n).abs() < 1e-9 {
            continue;
        }
        contours.push(kept.iter().map(|p| p.0).collect());
        uvs.push(kept.iter().map(|p| p.1).collect());
    }
    if contours.is_empty() {
        return fallback(group);
    }
    // each outline (turning with the face) a face of its own, with the holes (turning against it) inside it: the
    // pieces of a wall left on either side of a cut stay two faces, so each is drawn at its own depth
    let (ax, ay) = crate::trace::basis(n);
    let flat = |c: &Vec<V3>| c.iter().map(|q| [dot(*q, ax), dot(*q, ay)]).collect::<Vec<P2>>();
    let area = |c: &Vec<V3>| dot(newell(c), n);
    let mut faces: Vec<Face> = vec![];
    let mut holes = vec![];
    for (c, u) in contours.into_iter().zip(uvs) {
        if area(&c) > 0.0 {
            faces.push(Face { contours: vec![c], normal: n, part, uv: vec![u], island });
        } else {
            holes.push((c, u));
        }
    }
    for (c, u) in holes {
        let q = flat(&c)[0];
        // into the smallest outline around it
        let host = faces
            .iter_mut()
            .filter(|f| crate::mesh::inside(q, &flat(&f.contours[0])))
            .min_by(|a, b| area(&a.contours[0]).total_cmp(&area(&b.contours[0])));
        match host {
            Some(f) => {
                f.contours.push(c);
                f.uv.push(u);
            }
            None => return fallback(group),
        }
    }
    faces
}

/// What a boolean does with two solids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Both, merged into one solid.
    Union,
    /// The first with the second cut away.
    Subtract,
    /// Only what both fill.
    Intersect,
}

impl Op {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "union" | "unite" | "add" => Some(Self::Union),
            "subtract" | "difference" | "minus" | "minusfront" => Some(Self::Subtract),
            "intersect" | "intersection" => Some(Self::Intersect),
            _ => None,
        }
    }
}

fn combine(a: &Mesh, b: &Mesh, op: Op) -> Option<Mesh> {
    let (mut a, mut b) = (Bsp::new(polys(a, 0)?), Bsp::new(polys(b, a.faces.len())?));
    match op {
        Op::Union => {
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            a.build(b.polygons());
        }
        Op::Subtract => {
            a.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            a.build(b.polygons());
            a.invert();
        }
        Op::Intersect => {
            a.invert();
            b.clip_to(&a);
            b.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            a.build(b.polygons());
            a.invert();
        }
    }
    Some(mesh(a.polygons()))
}

/// `a` and `b` merged into one solid (None if either is an open surface).
pub fn union(a: &Mesh, b: &Mesh) -> Option<Mesh> {
    combine(a, b, Op::Union)
}

/// `a` with `b` cut away (None if either is an open surface).
pub fn subtract(a: &Mesh, b: &Mesh) -> Option<Mesh> {
    combine(a, b, Op::Subtract)
}

/// What `a` and `b` both fill (None if either is an open surface).
pub fn intersect(a: &Mesh, b: &Mesh) -> Option<Mesh> {
    combine(a, b, Op::Intersect)
}

/// `op` applied through `solids` in order: the first is the base, each next one is united with it, cut from it
/// or intersected with it. Open surfaces are left out; None when no closed solid is left.
pub fn boolean(solids: &[&Mesh], op: Op) -> Option<Mesh> {
    let mut closed = solids.iter().filter(|m| m.closed && !m.faces.is_empty());
    let mut acc = (*closed.next()?).clone();
    for m in closed {
        if let Some(r) = combine(&acc, m, op) {
            acc = r;
        }
    }
    Some(acc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extrude;

    fn square(x: f64, y: f64, s: f64) -> Vec<P2> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    /// A box: the square (x, y, s) extruded `s` deep, moved along z by `z`.
    fn cube(x: f64, y: f64, z: f64, s: f64) -> Mesh {
        let mut m = extrude(&[square(x, y, s)], s, true);
        m.translate([0.0, 0.0, z]);
        m
    }

    /// Volume by the signed-tetrahedra sum with each triangle oriented outward.
    fn vol(m: &Mesh) -> f64 {
        let mut v = 0.0;
        for f in &m.faces {
            for (t, _) in crate::trace::face_triangles(f, None) {
                let (a, mut b, mut c) = (t[0], t[1], t[2]);
                if dot(newell(&[a, b, c]), f.normal) < 0.0 {
                    std::mem::swap(&mut b, &mut c);
                }
                let cr = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
                v += dot(a, cr) / 6.0;
            }
        }
        v.abs()
    }

    #[test]
    fn a_boolean_gives_the_same_faces_every_run() {
        // each hash map seeds itself afresh, so repeating the boolean in one process would show an order that
        // depended on one; the merged faces must come out identical every time
        let fingerprint = || {
            let a = cube(0.0, 0.0, 0.0, 10.0);
            let b = cube(4.0, 4.0, 4.0, 10.0);
            let m = subtract(&a, &b).unwrap();
            format!(
                "{:?}",
                m.faces
                    .iter()
                    .map(|f| f.contours.iter().flatten().map(|p| p.map(|x| (x * 1e6).round() as i64)).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            )
        };
        let first = fingerprint();
        for _ in 0..8 {
            assert_eq!(fingerprint(), first);
        }
    }

    /// A ball revolved from an open half circle (a polyline from the axis out and back to it, as `sx.revolve` sends
    /// points) is a closed solid with outward faces, so booleans take it like any other.
    #[test]
    fn a_ball_revolved_from_an_open_half_circle_takes_part_in_booleans() {
        let r = 10.0;
        let half: Vec<P2> = (0..=32).map(|k| std::f64::consts::PI * f64::from(k) / 32.0).map(|a| [r * a.sin(), r - r * a.cos()]).collect();
        let ball = crate::revolve(&half, false, 0.0, 360.0, 48);
        assert!(ball.closed, "shut by the axis at both poles");
        let v = vol(&ball);
        let sphere = 4.0 / 3.0 * std::f64::consts::PI * r.powi(3);
        assert!((v / sphere - 1.0).abs() < 0.02, "{v} vs {sphere}");
        // the faces point outward: away from the centre (0, r, 0)
        assert!(ball.faces.iter().all(|f| {
            let c = f.contours[0].iter().fold([0.0; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]).map(|x| x / f.contours[0].len() as f64);
            dot(f.normal, [c[0], c[1] - r, c[2]]) > 0.0
        }));
        // a 40 pt cube over the half of the ball with y < r (x and z centred on the axis): about half of it
        let mut upper = cube(-20.0, r - 40.0, 0.0, 40.0);
        let zs: Vec<f64> = upper.faces.iter().flat_map(|f| f.contours.iter().flatten().map(|p| p[2])).collect();
        let (lo, hi) = zs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| (a.min(*z), b.max(*z)));
        upper.translate([0.0, 0.0, -(lo + hi) / 2.0]);
        let i = boolean(&[&ball, &upper], Op::Intersect).unwrap();
        assert!((vol(&i) / v - 0.5).abs() < 0.05, "{} of {v}", vol(&i));
        let s = boolean(&[&ball, &upper], Op::Subtract).unwrap();
        assert!((vol(&s) + vol(&i) - v).abs() / v < 0.02);
    }

    #[test]
    fn a_cube_keeps_its_volume() {
        let c = cube(0.0, 0.0, 0.0, 10.0);
        assert!((vol(&c) - 1000.0).abs() < 1e-6, "{}", vol(&c));
    }

    #[test]
    fn booleans_of_two_overlapping_cubes_have_the_right_volumes() {
        // two 10-point cubes overlapping by a 5 × 5 × 5 corner
        let a = cube(0.0, 0.0, 0.0, 10.0);
        let b = cube(5.0, 5.0, -5.0, 10.0);
        let u = union(&a, &b).unwrap();
        let s = subtract(&a, &b).unwrap();
        let i = intersect(&a, &b).unwrap();
        assert!((vol(&u) - 1875.0).abs() < 1e-6, "union {}", vol(&u));
        assert!((vol(&s) - 875.0).abs() < 1e-6, "subtract {}", vol(&s));
        assert!((vol(&i) - 125.0).abs() < 1e-6, "intersect {}", vol(&i));
        assert!(u.closed && s.closed && i.closed);
    }

    #[test]
    fn a_hole_drilled_through_a_block_removes_the_drill() {
        // a 30 × 30 × 10 block, a 10 × 10 bar through it
        let mut block = extrude(&[vec![[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]]], 10.0, true);
        block.translate([0.0, 0.0, 0.0]);
        let mut bar = extrude(&[square(10.0, 10.0, 10.0)], 30.0, true);
        bar.translate([0.0, 0.0, 10.0]);
        let r = subtract(&block, &bar).unwrap();
        assert!((vol(&r) - (9000.0 - 1000.0)).abs() < 1e-6, "{}", vol(&r));
        // the faces carry their parts: the hole's walls are the bar's sides, turned inward
        assert!(r.faces.iter().any(|f| f.part == Part::Side));
        assert!(r.faces.iter().all(|f| f.uv.len() == f.contours.len() && f.uv[0].len() == f.contours[0].len()));
    }

    #[test]
    fn the_pieces_of_a_cut_face_are_merged_back_into_one_face_with_a_hole() {
        // a bar drilled through a block: the block's front is one face with a square hole, not a fan of pieces
        let block = extrude(&[vec![[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]]], 10.0, true);
        let mut bar = extrude(&[square(10.0, 10.0, 10.0)], 30.0, true);
        bar.translate([0.0, 0.0, 10.0]);
        let r = subtract(&block, &bar).unwrap();
        let fronts: Vec<&Face> = r.faces.iter().filter(|f| f.part == Part::Front && f.normal[2] > 0.5).collect();
        assert_eq!(fronts.len(), 1, "{}", fronts.len());
        assert_eq!(fronts[0].contours.len(), 2);
        assert!(fronts[0].contours.iter().all(|c| c.len() == 4), "{:?}", fronts[0].contours.iter().map(Vec::len).collect::<Vec<_>>());
        // 4 walls + 4 hole walls + front + back
        assert_eq!(r.faces.len(), 10);
        assert!((vol(&r) - 8000.0).abs() < 1e-6);
    }

    #[test]
    fn a_union_paints_what_sticks_out_over_the_face_it_sticks_out_of() {
        // a small box poking out of a big one's front: its walls in front are painted after the big front face
        // extrusions run from z = 0 back: the big box fills z −30…0, the small one −5…5
        let a = cube(0.0, 0.0, 0.0, 30.0);
        let b = cube(10.0, 10.0, 5.0, 10.0);
        let u = union(&a, &b).unwrap();
        assert!(u.concave);
        let drawn = crate::draw(&u, &crate::Camera::default(), &crate::Lighting::default(), [0.4, 0.5, 0.9]);
        let front = drawn.iter().position(|f| f.part == Part::Front && f.contours.len() == 2).expect("the big front, with a hole");
        assert!(drawn[front + 1..].iter().any(|f| f.part == Part::Side), "the poking walls come after the front");
        // and the small box's front after the big one's
        let small = drawn.iter().position(|f| f.part == Part::Front && f.contours.len() == 1).expect("the small front");
        assert!(small > front);
    }

    #[test]
    fn disjoint_solids_unite_whole_and_intersect_to_nothing() {
        let a = cube(0.0, 0.0, 0.0, 10.0);
        let b = cube(50.0, 0.0, 0.0, 10.0);
        assert!((vol(&union(&a, &b).unwrap()) - 2000.0).abs() < 1e-6);
        assert!(intersect(&a, &b).unwrap().faces.is_empty());
        assert!((vol(&subtract(&a, &b).unwrap()) - 1000.0).abs() < 1e-6);
    }

    #[test]
    fn open_surfaces_are_left_out() {
        let flat = crate::flat(&[square(0.0, 0.0, 10.0)]);
        let c = cube(0.0, 0.0, 0.0, 10.0);
        assert!(union(&c, &flat).is_none());
        let r = boolean(&[&flat, &c], Op::Union).unwrap();
        assert!((vol(&r) - 1000.0).abs() < 1e-6);
        assert!(boolean(&[&flat], Op::Union).is_none());
    }

    #[test]
    fn a_fine_revolved_solid_does_not_overflow_the_stack() {
        // a sphere of many faces: its tree is a long chain
        let profile: Vec<P2> = (0..=48)
            .map(|k| {
                let a = std::f64::consts::PI * k as f64 / 48.0 - std::f64::consts::FRAC_PI_2;
                [40.0 * a.cos(), 40.0 * a.sin()]
            })
            .collect();
        let sphere = crate::revolve(&profile, true, 0.0, 360.0, 96);
        assert!(sphere.closed);
        let c = cube(-10.0, -10.0, -10.0, 60.0);
        let t = std::time::Instant::now();
        let r =
            std::thread::Builder::new().stack_size(256 * 1024).spawn(move || subtract(&sphere, &c).map(|m| m.faces.len())).unwrap().join().unwrap();
        assert!(r.is_some_and(|n| n > 0));
        assert!(t.elapsed().as_secs_f64() < 20.0);
    }
}
