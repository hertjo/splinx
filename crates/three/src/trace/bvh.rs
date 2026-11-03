//! A bounding volume hierarchy over triangles: built with the surface area heuristic over binned centroids,
//! traversed with an explicit stack. Closest hit for shading, any hit for shadows.

use super::{Ray, cross};
use crate::{V3, dot, sub};

/// At most this many triangles in a leaf.
const LEAF: usize = 2;
/// Centroid bins per split.
const BINS: usize = 12;
/// Traversal stack depth: the build stops splitting before a branch gets deeper.
const DEPTH: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Aabb {
    lo: V3,
    hi: V3,
}

impl Aabb {
    const EMPTY: Aabb = Aabb { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };

    fn grow(&mut self, p: V3) {
        for ((lo, hi), v) in self.lo.iter_mut().zip(self.hi.iter_mut()).zip(p) {
            *lo = lo.min(v);
            *hi = hi.max(v);
        }
    }

    fn join(&mut self, o: &Aabb) {
        self.grow(o.lo);
        self.grow(o.hi);
    }

    fn area(&self) -> f64 {
        let d = sub(self.hi, self.lo);
        if d[0] < 0.0 { 0.0 } else { 2.0 * (d[0] * d[1] + d[1] * d[2] + d[2] * d[0]) }
    }
}

/// A node: a leaf holds `count` triangles from `first`; an inner node has its left child next and its right
/// child at `first`.
#[derive(Clone, Copy, Debug)]
struct Node {
    bounds: Aabb,
    first: u32,
    count: u32,
}

/// Where a ray meets a triangle: the distance, the triangle (its index in the input) and the barycentric
/// coordinates of the hit (the weights of its second and third corners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hit {
    pub t: f64,
    pub tri: usize,
    pub u: f64,
    pub v: f64,
}

pub(crate) struct Bvh {
    nodes: Vec<Packed>,
    /// The triangles in leaf order as (first corner, first edge, second edge), and each one's index in the input.
    tris: Vec<[V3; 3]>,
    ids: Vec<u32>,
}

/// A node as traversal reads it: 32 bytes, its box in single precision rounded outward (it never misses a hit; the
/// triangles are still tested in double precision).
#[derive(Clone, Copy, Debug)]
struct Packed {
    lo: [f32; 3],
    first: u32,
    hi: [f32; 3],
    count: u32,
}

impl Packed {
    fn of(n: &Node) -> Packed {
        let down = |v: f64| {
            let f = v as f32;
            if f64::from(f) > v { f.next_down() } else { f }
        };
        let up = |v: f64| {
            let f = v as f32;
            if f64::from(f) < v { f.next_up() } else { f }
        };
        Packed { lo: n.bounds.lo.map(down), first: n.first, hi: n.bounds.hi.map(up), count: n.count }
    }

    /// Where a ray from `o` with reciprocal direction `inv` enters the box within (0, `tmax`).
    #[inline]
    fn hit(&self, o: [f32; 3], inv: [f32; 3], tmax: f32) -> Option<f32> {
        let (mut t0, mut t1) = (0.0f32, tmax);
        for k in 0..3 {
            let (a, b) = ((self.lo[k] - o[k]) * inv[k], (self.hi[k] - o[k]) * inv[k]);
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            t0 = if a > t0 { a } else { t0 };
            t1 = if b < t1 { b } else { t1 };
        }
        (t0 <= t1).then_some(t0)
    }
}

impl Bvh {
    pub fn build(tris: &[[V3; 3]]) -> Bvh {
        let centre = |t: &[V3; 3]| [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
        let mut items: Vec<(u32, V3, Aabb)> = tris
            .iter()
            .enumerate()
            .filter(|(_, t)| t.iter().flatten().all(|v| v.is_finite()))
            .map(|(i, t)| {
                let mut b = Aabb::EMPTY;
                t.iter().for_each(|p| b.grow(*p));
                (i as u32, centre(t), b)
            })
            .collect();
        let mut nodes = Vec::with_capacity(2 * items.len() / LEAF + 1);
        if !items.is_empty() {
            let n = items.len();
            split(&mut nodes, &mut items, 0, n, 0);
        }
        let pre = |t: &[V3; 3]| [t[0], sub(t[1], t[0]), sub(t[2], t[0])];
        Bvh {
            nodes: nodes.iter().map(Packed::of).collect(),
            tris: items.iter().map(|(i, _, _)| pre(&tris[*i as usize])).collect(),
            ids: items.iter().map(|(i, _, _)| *i).collect(),
        }
    }

    /// The nodes (box low corner, first, box high corner, count: a leaf's count > 0) and the triangles in leaf order
    /// (first corner, two edges, the input index), as single-precision numbers for the GPU.
    pub(crate) fn flat(&self) -> (Vec<[u32; 8]>, Vec<[f32; 12]>) {
        let nodes = self
            .nodes
            .iter()
            .map(|n| {
                [n.lo[0].to_bits(), n.lo[1].to_bits(), n.lo[2].to_bits(), n.first, n.hi[0].to_bits(), n.hi[1].to_bits(), n.hi[2].to_bits(), n.count]
            })
            .collect();
        let tris = self
            .tris
            .iter()
            .zip(&self.ids)
            .map(|(t, id)| {
                let f = |v: V3| v.map(|c| c as f32);
                let (a, b, c) = (f(t[0]), f(t[1]), f(t[2]));
                [a[0], a[1], a[2], f32::from_bits(*id), b[0], b[1], b[2], 0.0, c[0], c[1], c[2], 0.0]
            })
            .collect();
        (nodes, tris)
    }

    /// The nearest triangle `ray` meets within (`tmin`, `tmax`).
    pub fn closest(&self, ray: &Ray, tmin: f64, tmax: f64) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut far = tmax;
        self.walk(ray, tmax, |i, tri| {
            if let Some((t, u, v)) = intersect(ray, tri, tmin, far) {
                far = t;
                best = Some(Hit { t, tri: i, u, v });
            }
            far
        });
        best
    }

    /// Does `ray` meet anything within (`tmin`, `tmax`)? (A shadow ray: any hit will do.)
    pub fn occluded(&self, ray: &Ray, tmin: f64, tmax: f64) -> bool {
        let mut hit = false;
        self.walk(ray, tmax, |_, tri| {
            if !hit && intersect(ray, tri, tmin, tmax).is_some() {
                hit = true;
            }
            if hit { -1.0 } else { tmax }
        });
        hit
    }

    /// Visit the triangles in the leaves `ray` reaches, nearest box first; `visit` returns the distance still
    /// worth searching (below zero: stop). Each child's entry distance goes on the stack with it, so a box beyond
    /// the nearest hit found since is skipped when it comes up, without being tested again.
    fn walk(&self, ray: &Ray, tmax: f64, mut visit: impl FnMut(usize, &[V3; 3]) -> f64) {
        let Some(root) = self.nodes.first() else { return };
        let o = ray.o.map(|v| v as f32);
        // a direction along an axis gets a huge finite reciprocal, not infinity: a ray lying exactly on a box's face
        // would otherwise make 0 × ∞ = NaN there and miss the box
        let inv = ray.d.map(|v| if v.abs() < 1e-30 { 1e30f32.copysign(v as f32) } else { (1.0 / v) as f32 });
        // a little slack: the box test runs in single precision
        let slack = |t: f64| (t as f32) * (1.0 + 4.0 * f32::EPSILON) + 1e-6;
        let mut far = tmax;
        let Some(t_root) = root.hit(o, inv, slack(far)) else { return };
        let mut stack = [(0u32, 0.0f32); DEPTH];
        stack[0] = (0, t_root);
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let (at, t_in) = stack[top];
            if t_in > slack(far) {
                continue;
            }
            let node = self.nodes[at as usize];
            if node.count > 0 {
                for k in node.first..node.first + node.count {
                    far = visit(self.ids[k as usize] as usize, &self.tris[k as usize]);
                    if far < 0.0 {
                        return;
                    }
                }
                continue;
            }
            let (l, r) = (at + 1, node.first);
            let limit = slack(far);
            let (dl, dr) = (self.nodes[l as usize].hit(o, inv, limit), self.nodes[r as usize].hit(o, inv, limit));
            // the nearer child is searched first (pushed last)
            match (dl, dr) {
                (Some(a), Some(b)) if top + 2 <= DEPTH => {
                    let (near, farther) = if a <= b { ((l, a), (r, b)) } else { ((r, b), (l, a)) };
                    stack[top] = farther;
                    stack[top + 1] = near;
                    top += 2;
                }
                (Some(a), _) if top < DEPTH => {
                    stack[top] = (l, a);
                    top += 1;
                }
                (_, Some(b)) if top < DEPTH => {
                    stack[top] = (r, b);
                    top += 1;
                }
                _ => {}
            }
        }
    }
}

/// Build the node for `items[start..end]` and its subtree; returns its index.
fn split(nodes: &mut Vec<Node>, items: &mut [(u32, V3, Aabb)], start: usize, end: usize, depth: usize) -> u32 {
    let mut bounds = Aabb::EMPTY;
    let mut cb = Aabb::EMPTY;
    for it in &items[start..end] {
        bounds.join(&it.2);
        cb.grow(it.1);
    }
    let me = nodes.len() as u32;
    nodes.push(Node { bounds, first: start as u32, count: (end - start) as u32 });
    let n = end - start;
    if n <= LEAF || depth + 2 >= DEPTH {
        return me;
    }
    // the best split over binned centroids on each axis, by the surface area heuristic
    let mut best: Option<(f64, usize, f64)> = None;
    for axis in 0..3 {
        let (lo, hi) = (cb.lo[axis], cb.hi[axis]);
        if hi - lo <= 1e-12 * (1.0 + lo.abs()) {
            continue;
        }
        let bin_of = |c: f64| (((c - lo) / (hi - lo)) * BINS as f64).min(BINS as f64 - 1.0).max(0.0) as usize;
        let mut boxes = [Aabb::EMPTY; BINS];
        let mut counts = [0usize; BINS];
        for it in &items[start..end] {
            let b = bin_of(it.1[axis]);
            boxes[b].join(&it.2);
            counts[b] += 1;
        }
        for cut in 1..BINS {
            let (mut lb, mut rb) = (Aabb::EMPTY, Aabb::EMPTY);
            let (mut ln, mut rn) = (0, 0);
            for b in 0..cut {
                lb.join(&boxes[b]);
                ln += counts[b];
            }
            for b in cut..BINS {
                rb.join(&boxes[b]);
                rn += counts[b];
            }
            if ln == 0 || rn == 0 {
                continue;
            }
            let cost = lb.area() * ln as f64 + rb.area() * rn as f64;
            if best.is_none_or(|(c, _, _)| cost < c) {
                best = Some((cost, axis, lo + (hi - lo) * cut as f64 / BINS as f64));
            }
        }
    }
    // a split that doesn't beat keeping the leaf, or none at all (every centroid in one place): a leaf, if small
    // enough; else halves
    let leaf_cost = bounds.area() * n as f64;
    let mid = match best {
        Some((cost, axis, at)) if cost < leaf_cost || n > 4 * LEAF => {
            let mut i = start;
            for j in start..end {
                if items[j].1[axis] < at {
                    items.swap(i, j);
                    i += 1;
                }
            }
            if i == start || i == end { start + n / 2 } else { i }
        }
        None if n > 4 * LEAF => start + n / 2,
        _ => return me,
    };
    split(nodes, items, start, mid, depth + 1);
    let right = split(nodes, items, mid, end, depth + 1);
    nodes[me as usize] = Node { bounds, first: right, count: 0 };
    me
}

/// Möller–Trumbore: where `ray` meets the triangle `t` = (first corner, first edge, second edge) within
/// (`tmin`, `tmax`), as (distance, u, v).
#[inline]
fn intersect(ray: &Ray, t: &[V3; 3], tmin: f64, tmax: f64) -> Option<(f64, f64, f64)> {
    let (e1, e2) = (t[1], t[2]);
    let p = cross(ray.d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-14 * (dot(e1, e1) * dot(e2, e2)).sqrt().max(1e-300) {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(ray.o, t[0]);
    let u = dot(s, p) * inv;
    // a hair of tolerance on the edges: neighbouring triangles overlap by it, so a ray through a shared edge or a
    // fan's apex can't slip between them through rounding
    const EDGE: f64 = 1e-7;
    if !(-EDGE..=1.0 + EDGE).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(ray.d, q) * inv;
    if v < -EDGE || u + v > 1.0 + EDGE {
        return None;
    }
    let d = dot(e2, q) * inv;
    (d > tmin && d < tmax).then_some((d, u, v))
}

#[cfg(test)]
pub(crate) fn brute_force(tris: &[[V3; 3]], ray: &Ray, tmin: f64, tmax: f64) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for (i, t) in tris.iter().enumerate() {
        if let Some((d, u, v)) = intersect(ray, &[t[0], sub(t[1], t[0]), sub(t[2], t[0])], tmin, best.map_or(tmax, |b| b.t)) {
            best = Some(Hit { t: d, tri: i, u, v });
        }
    }
    best
}
