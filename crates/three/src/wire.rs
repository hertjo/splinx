//! Wireframes: the edges of a solid's faces seen through a camera, as lines on the page, with the parts
//! that other faces hide found exactly (hidden-line removal), so a solid can be drawn as a clean line
//! drawing: a polyhedron with its far edges dashed, a cylinder as its rims and its two outline lines.
//!
//! Every edge is projected as a straight segment. The points where it may change from seen to hidden are
//! where it crosses the outline of another face on the page, and where it passes through that face's plane
//! in space. Between two such points nothing changes, so testing one point of each piece decides the
//! whole piece: hidden when it lies inside a face on the page and that face is nearer to the viewer there.
//! Under perspective a point halfway along the page segment is not halfway along the edge in space; the
//! depth is interpolated perspective-correctly (the reciprocal of the enlargement varies linearly).

use std::collections::HashMap;

use crate::{Mesh, P2, Projector, V3, dot};

/// Which edges a wireframe draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WireEdges {
    /// Every edge of every face.
    #[default]
    All,
    /// The edges a line drawing needs: the outline (where the surface turns away from the viewer),
    /// creases sharper than [`WireOptions::crease`], and the open borders of a surface. A smooth surface
    /// keeps only its outline, so a cylinder is its two rims and two side lines.
    Outline,
}

impl WireEdges {
    pub const ALL: [WireEdges; 2] = [Self::All, Self::Outline];

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "all" => Some(Self::All),
            "outline" | "feature" | "features" => Some(Self::Outline),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Outline => "outline",
        }
    }
}

/// How a wireframe is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireOptions {
    pub edges: WireEdges,
    /// Find the hidden parts of the edges ([`Wire::hidden`]); without it every edge counts as seen.
    pub hidden: bool,
    /// The angle between two faces' normals, in degrees, above which their common edge is a crease
    /// ([`WireEdges::Outline`]).
    pub crease: f64,
}

impl Default for WireOptions {
    fn default() -> Self {
        WireOptions { edges: WireEdges::All, hidden: true, crease: 30.0 }
    }
}

/// A wireframe on the page: polylines, the seen parts of the edges and the hidden ones, edges that meet
/// end to end joined into one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wire {
    pub visible: Vec<Vec<P2>>,
    pub hidden: Vec<Vec<P2>>,
}

impl Wire {
    pub fn is_empty(&self) -> bool {
        self.visible.is_empty() && self.hidden.is_empty()
    }
}

/// At most this many distinct edges per wireframe (untrusted models can be huge); edges past it are left out.
pub const MAX_WIRE_EDGES: usize = 400_000;

/// Points closer than this on the page (points) are one point when lines are joined.
const JOIN: f64 = 1.0 / 1024.0;

/// An edge in space: its ends and the faces it borders (indices into the gathered faces).
struct Edge {
    a: V3,
    b: V3,
    faces: [u32; 2],
    count: u8,
}

/// A face as an occluder: its contours on the page, its plane in view space and its page bounds.
struct Occluder {
    rings: Vec<Vec<P2>>,
    normal: V3,
    offset: f64,
    lo: P2,
    hi: P2,
}

/// The wireframe of `meshes` (one scene: they hide one another) seen through `pr`.
pub fn wireframe(meshes: &[&Mesh], pr: &Projector, opts: &WireOptions) -> Wire {
    // the faces in view space, with their outward normals and whether they face the viewer
    let mut faces: Vec<(Vec<Vec<V3>>, V3, bool, bool)> = vec![];
    for m in meshes {
        for f in &m.faces {
            let rings: Vec<Vec<V3>> =
                f.contours.iter().map(|c| c.iter().filter(|p| p.iter().all(|v| v.is_finite())).map(|p| pr.in_view(*p)).collect()).collect();
            let rings: Vec<Vec<V3>> = rings.into_iter().filter(|c| c.len() >= 2).collect();
            let Some(first) = rings.first().and_then(|c| c.first()).copied() else { continue };
            let n = unit_or_zero(pr.turn(f.normal));
            let toward = match pr.eye {
                Some(d) => [-first[0], -first[1], d - first[2]],
                None => [0.0, 0.0, 1.0],
            };
            faces.push((rings, n, dot(n, toward) > 0.0, m.closed));
        }
    }
    if faces.is_empty() {
        return Wire::default();
    }
    // the edges, each once: keyed by their ends rounded to a fine grid in space
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for q in faces.iter().flat_map(|f| f.0.iter().flatten()) {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-9);
    let grid = size * 1e-7;
    let key = |p: &V3| p.map(|v| (v / grid).round() as i64);
    let mut index: HashMap<([i64; 3], [i64; 3]), usize> = HashMap::new();
    let mut edges: Vec<Edge> = vec![];
    for (fi, (rings, ..)) in faces.iter().enumerate() {
        for c in rings {
            let n = c.len();
            for i in 0..n {
                let (a, b) = (c[i], c[(i + 1) % n]);
                let (ka, kb) = (key(&a), key(&b));
                if ka == kb {
                    continue;
                }
                let k = if ka < kb { (ka, kb) } else { (kb, ka) };
                match index.get(&k) {
                    Some(&e) => {
                        let e = &mut edges[e];
                        if e.count < 2 {
                            e.faces[e.count as usize] = fi as u32;
                        }
                        e.count = e.count.saturating_add(1);
                    }
                    None if edges.len() < MAX_WIRE_EDGES => {
                        index.insert(k, edges.len());
                        edges.push(Edge { a, b, faces: [fi as u32, 0], count: 1 });
                    }
                    None => {}
                }
            }
        }
    }
    drop(index);
    // the edges to draw
    let cos = opts.crease.clamp(0.0, 180.0).to_radians().cos();
    let wanted = |e: &Edge| match opts.edges {
        WireEdges::All => true,
        WireEdges::Outline => {
            if e.count != 2 {
                return true;
            }
            let (f, g) = (&faces[e.faces[0] as usize], &faces[e.faces[1] as usize]);
            f.2 != g.2 || dot(f.1, g.1) < cos
        }
    };
    let chosen: Vec<&Edge> = edges.iter().filter(|e| wanted(e)).collect();
    let mut seen_segs: Vec<[P2; 2]> = vec![];
    let mut hidden_segs: Vec<[P2; 2]> = vec![];
    if !opts.hidden {
        seen_segs.extend(chosen.iter().map(|e| [pr.page(e.a), pr.page(e.b)]));
    } else {
        let occluders: Vec<Option<Occluder>> = faces
            .iter()
            .map(|(rings, n, front, closed)| {
                // a closed solid's faces turned away lie behind its others: they hide nothing
                if *closed && !*front {
                    return None;
                }
                let page: Vec<Vec<P2>> = rings.iter().filter(|c| c.len() >= 3).map(|c| c.iter().map(|q| pr.page(*q)).collect()).collect();
                let first = rings.first()?.first()?;
                let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
                for q in page.iter().flatten() {
                    lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                    hi = [hi[0].max(q[0]), hi[1].max(q[1])];
                }
                (lo[0] < hi[0] || lo[1] < hi[1]).then(|| Occluder { rings: page, normal: *n, offset: dot(*n, *first), lo, hi })
            })
            .collect();
        let buckets = Buckets::of(&occluders);
        let eps = size * 1e-6;
        let mut stamp = vec![0u32; occluders.len()];
        let mut round = 0u32;
        let mut cuts: Vec<f64> = vec![];
        let mut near: Vec<usize> = vec![];
        for e in &chosen {
            round = round.wrapping_add(1);
            let (pa, pb) = (pr.page(e.a), pr.page(e.b));
            let (sa, sb) = (pr.scale_at(e.a[2]), pr.scale_at(e.b[2]));
            let (elo, ehi) = ([pa[0].min(pb[0]), pa[1].min(pb[1])], [pa[0].max(pb[0]), pa[1].max(pb[1])]);
            near.clear();
            buckets.visit(elo, ehi, |o| {
                if stamp[o] != round {
                    stamp[o] = round;
                    let mine = (0..e.count.min(2) as usize).any(|k| e.faces[k] as usize == o);
                    if let Some(Some(occ)) = occluders.get(o)
                        && !mine
                        && occ.lo[0] <= ehi[0]
                        && occ.hi[0] >= elo[0]
                        && occ.lo[1] <= ehi[1]
                        && occ.hi[1] >= elo[1]
                    {
                        near.push(o);
                    }
                }
            });
            if near.is_empty() {
                seen_segs.push([pa, pb]);
                continue;
            }
            // where the edge may change from seen to hidden, as fractions along the page segment
            cuts.clear();
            cuts.extend([0.0, 1.0]);
            let d = [pb[0] - pa[0], pb[1] - pa[1]];
            for &o in &near {
                let Some(occ) = &occluders[o] else { continue };
                for ring in &occ.rings {
                    let n = ring.len();
                    for i in 0..n {
                        if let Some(u) = crossing(pa, d, ring[i], ring[(i + 1) % n]) {
                            cuts.push(u);
                        }
                    }
                }
                // through the face's plane, in space, then to the page
                let (fa, fb) = (dot(occ.normal, e.a) - occ.offset, dot(occ.normal, e.b) - occ.offset);
                if (fa < 0.0) != (fb < 0.0) && (fa - fb).abs() > 0.0 {
                    let t = fa / (fa - fb);
                    let u = t * sa / ((1.0 - t) * sb + t * sa);
                    if u.is_finite() {
                        cuts.push(u);
                    }
                }
            }
            cuts.retain(|u| (0.0..=1.0).contains(u));
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            let at = |u: f64| [pa[0] + u * d[0], pa[1] + u * d[1]];
            let mut run: Option<(f64, bool)> = None;
            for w in cuts.windows(2) {
                let (u0, u1) = (w[0], w[1]);
                let um = 0.5 * (u0 + u1);
                // the depth there, perspective-correct
                let t = um * sb / (um * sb + (1.0 - um) * sa);
                let z = e.a[2] + t * (e.b[2] - e.a[2]);
                let p = at(um);
                let hid = near.iter().any(|&o| occluders[o].as_ref().is_some_and(|occ| hides(occ, p, z, eps, pr)));
                match run {
                    Some((start, h)) if h != hid => {
                        (if h { &mut hidden_segs } else { &mut seen_segs }).push([at(start), at(u0)]);
                        run = Some((u0, hid));
                    }
                    None => run = Some((u0, hid)),
                    _ => {}
                }
            }
            if let Some((start, h)) = run {
                (if h { &mut hidden_segs } else { &mut seen_segs }).push([at(start), pb]);
            }
        }
    }
    Wire { visible: chain(&seen_segs), hidden: chain(&hidden_segs) }
}

fn unit_or_zero(v: V3) -> V3 {
    crate::unit(v).unwrap_or([0.0; 3])
}

/// Where the segment from `p` along `d` crosses the segment `a`–`b`, as a fraction along `d` (strictly
/// between the ends of `a`–`b`, so a line through a corner is cut once by each side meeting there).
fn crossing(p: P2, d: P2, a: P2, b: P2) -> Option<f64> {
    let e = [b[0] - a[0], b[1] - a[1]];
    let den = d[0] * e[1] - d[1] * e[0];
    if den.abs() < 1e-12 {
        return None;
    }
    let w = [a[0] - p[0], a[1] - p[1]];
    let u = (w[0] * e[1] - w[1] * e[0]) / den;
    let s = (w[0] * d[1] - w[1] * d[0]) / den;
    ((0.0..=1.0).contains(&s) && u > 0.0 && u < 1.0).then_some(u)
}

/// Does `occ` hide the point at page position `p` and view depth `z`: is `p` inside it (even-odd) and the
/// face nearer the viewer there?
fn hides(occ: &Occluder, p: P2, z: f64, eps: f64, pr: &Projector) -> bool {
    if p[0] < occ.lo[0] || p[0] > occ.hi[0] || p[1] < occ.lo[1] || p[1] > occ.hi[1] {
        return false;
    }
    let inside = occ.rings.iter().filter(|r| crate::mesh::inside(p, r)).count() % 2 == 1;
    if !inside {
        return false;
    }
    // the face's depth along the eye's ray through p: n · q = offset with q on that ray
    let c = pr.center;
    let (x, y) = (p[0] - c[0], p[1] - c[1]);
    let n = occ.normal;
    let depth = match pr.eye {
        Some(d) => {
            let a = (n[0] * x + n[1] * y) / d;
            let den = n[2] - a;
            if den.abs() < 1e-12 {
                return false;
            }
            (occ.offset - a * d) / den
        }
        None => {
            if n[2].abs() < 1e-12 {
                return false;
            }
            (occ.offset - n[0] * x - n[1] * y) / n[2]
        }
    };
    depth.is_finite() && depth > z + eps
}

/// The occluders sorted into a grid of cells on the page by their bounds, so an edge looks only at the
/// faces near it.
struct Buckets {
    lo: P2,
    cell: P2,
    n: usize,
    cells: Vec<Vec<u32>>,
}

impl Buckets {
    fn of(occ: &[Option<Occluder>]) -> Self {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for o in occ.iter().flatten() {
            lo = [lo[0].min(o.lo[0]), lo[1].min(o.lo[1])];
            hi = [hi[0].max(o.hi[0]), hi[1].max(o.hi[1])];
        }
        let count = occ.iter().flatten().count();
        let n = ((count as f64).sqrt().ceil() as usize).clamp(1, 128);
        if lo[0] > hi[0] {
            return Buckets { lo: [0.0; 2], cell: [1.0; 2], n: 1, cells: vec![vec![]] };
        }
        let cell = [((hi[0] - lo[0]) / n as f64).max(1e-9), ((hi[1] - lo[1]) / n as f64).max(1e-9)];
        let mut b = Buckets { lo, cell, n, cells: vec![vec![]; n * n] };
        for (i, o) in occ.iter().enumerate() {
            if let Some(o) = o {
                let (i0, j0, i1, j1) = b.range(o.lo, o.hi);
                for j in j0..=j1 {
                    for k in i0..=i1 {
                        b.cells[j * n + k].push(i as u32);
                    }
                }
            }
        }
        b
    }

    fn range(&self, lo: P2, hi: P2) -> (usize, usize, usize, usize) {
        let at = |v: f64, k: usize| (((v - self.lo[k]) / self.cell[k]).floor().max(0.0) as usize).min(self.n - 1);
        (at(lo[0], 0), at(lo[1], 1), at(hi[0], 0), at(hi[1], 1))
    }

    fn visit(&self, lo: P2, hi: P2, mut f: impl FnMut(usize)) {
        let (i0, j0, i1, j1) = self.range(lo, hi);
        for j in j0..=j1 {
            for k in i0..=i1 {
                for &o in &self.cells[j * self.n + k] {
                    f(o as usize);
                }
            }
        }
    }
}

/// `segments` joined end to end into polylines: each line starts at a segment not used yet and takes in
/// the unused segments meeting its ends until none is left (a loop comes back to its first point). Points
/// where a line goes straight on are dropped.
fn chain(segments: &[[P2; 2]]) -> Vec<Vec<P2>> {
    let snap = |p: P2| ((p[0] / JOIN).round() as i64, (p[1] / JOIN).round() as i64);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        if snap(s[0]) == snap(s[1]) {
            continue;
        }
        at.entry(snap(s[0])).or_default().push(i);
        at.entry(snap(s[1])).or_default().push(i);
    }
    let mut used: Vec<bool> = segments.iter().map(|s| snap(s[0]) == snap(s[1])).collect();
    let mut take = |used: &mut Vec<bool>, p: P2| -> Option<P2> {
        let list = at.get_mut(&snap(p))?;
        while let Some(&i) = list.last() {
            if used[i] {
                list.pop();
                continue;
            }
            used[i] = true;
            let s = segments[i];
            return Some(if snap(s[0]) == snap(p) { s[1] } else { s[0] });
        }
        None
    };
    let mut out = vec![];
    for i in 0..segments.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut line = std::collections::VecDeque::from(segments[i].to_vec());
        while let Some(next) = line.back().copied().and_then(|p| take(&mut used, p)) {
            line.push_back(next);
        }
        while let Some(prev) = line.front().copied().and_then(|p| take(&mut used, p)) {
            line.push_front(prev);
        }
        out.push(straightened(line.into_iter().collect()));
    }
    out
}

/// `line` without the points where it goes straight on.
fn straightened(line: Vec<P2>) -> Vec<P2> {
    if line.len() < 3 {
        return line;
    }
    let mut out: Vec<P2> = vec![line[0]];
    for i in 1..line.len() - 1 {
        let (a, b, c) = (*out.last().unwrap_or(&line[0]), line[i], line[i + 1]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let cross = u[0] * v[1] - u[1] * v[0];
        let (lu, lv) = ((u[0] * u[0] + u[1] * u[1]).sqrt(), (v[0] * v[0] + v[1] * v[1]).sqrt());
        if cross.abs() > 1e-9 * lu * lv || u[0] * v[0] + u[1] * v[1] < 0.0 {
            out.push(b);
        }
    }
    out.push(line[line.len() - 1]);
    out
}
