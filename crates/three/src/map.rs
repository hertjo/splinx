//! Map Art: flat art drawn onto a solid's faces through their texture (UV) coordinates.
//!
//! The art is given in UV space (points on an island, see [`crate::Island`]). For each visible face
//! of the island it is clipped to the face's UV polygon, mapped onto the face (bilinearly on a strip's
//! quads, whose UVs are rectangles; affinely on planar faces, whose UVs are their plane) and projected
//! like the face. Pieces are drawn just after their face, in its depth slot, so faces in front cover
//! them and faces turned away hide them. Shaded art is lit like the surface under it (smoothly where
//! the surface is smooth); unshaded art keeps its colours (a sticker in full light).

use crate::mesh::{Face, Island, Mesh};
use crate::{P2, V3};

/// One filled shape of the art (even-odd), in UV coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct MapShape {
    pub contours: Vec<Vec<P2>>,
    pub rgb: [f64; 3],
    pub alpha: f64,
}

/// Art placed on an island (`None`: on every face), already in UV coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct MapArt {
    pub island: Option<Island>,
    pub shapes: Vec<MapShape>,
    /// Lit like the surface (true), or its own colours whatever the light (false).
    pub shade: bool,
}

/// How far a piece reaches past its face's edges (UV points), so pieces on neighbouring faces overlap
/// a hair instead of leaving an antialiased seam between them.
const BLEED: f64 = 0.25;

/// At most this many points per mapped piece, and pieces per face (untrusted art can be huge).
const MAX_POINTS: usize = 20_000;

impl Mesh {
    /// The UV bounds of an island (`None`: of every face), or `None` when it has no faces.
    pub fn island_bounds(&self, island: Option<Island>) -> Option<(P2, P2)> {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for t in self.faces.iter().filter(|f| island.is_none_or(|i| f.island == i)).flat_map(|f| f.uv.iter().flatten()) {
            lo = [lo[0].min(t[0]), lo[1].min(t[1])];
            hi = [hi[0].max(t[0]), hi[1].max(t[1])];
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }
}

/// From a face's UV coordinates to its points in space.
enum Mapping {
    /// A quad whose UVs are the rectangle [u0, u1] × [v0, v1]: corners at (u0, v0), (u1, v0), (u1, v1),
    /// (u0, v1) in that order.
    Bilinear { corners: [V3; 4], u: [f64; 2], v: [f64; 2] },
    /// P = origin + ∂P/∂u · (u − uv0[0]) + ∂P/∂v · (v − uv0[1]).
    Affine { origin: V3, uv0: P2, du: V3, dv: V3 },
}

impl Mapping {
    fn of(f: &Face) -> Option<Self> {
        let (c, t) = (f.contours.first()?, f.uv.first()?);
        if f.contours.len() == 1 && c.len() == 4 && t.len() == 4 {
            let (u0, u1, v0, v1) = (t[0][0], t[1][0], t[0][1], t[2][1]);
            let rect = (t[1][1] - v0).abs() < 1e-9 && (t[2][0] - u1).abs() < 1e-9 && (t[3][0] - u0).abs() < 1e-9 && (t[3][1] - v1).abs() < 1e-9;
            if rect && (u1 - u0).abs() > 1e-9 && (v1 - v0).abs() > 1e-9 {
                return Some(Self::Bilinear { corners: [c[0], c[1], c[2], c[3]], u: [u0, u1], v: [v0, v1] });
            }
        }
        // the best-shaped triangle of the outer contour: its first point, the farthest from it, the
        // one making the largest area with them
        let d2 = |a: P2, b: P2| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
        let i1 = (1..t.len()).max_by(|a, b| d2(t[0], t[*a]).total_cmp(&d2(t[0], t[*b])))?;
        let area = |k: usize| ((t[i1][0] - t[0][0]) * (t[k][1] - t[0][1]) - (t[k][0] - t[0][0]) * (t[i1][1] - t[0][1])).abs();
        let i2 = (1..t.len()).max_by(|a, b| area(*a).total_cmp(&area(*b)))?;
        let (d1, d2v) = ([t[i1][0] - t[0][0], t[i1][1] - t[0][1]], [t[i2][0] - t[0][0], t[i2][1] - t[0][1]]);
        let det = d1[0] * d2v[1] - d2v[0] * d1[1];
        if det.abs() < 1e-12 {
            return None;
        }
        let (e1, e2) = (crate::sub(c[i1], c[0]), crate::sub(c[i2], c[0]));
        let du = [0, 1, 2].map(|i| (e1[i] * d2v[1] - e2[i] * d1[1]) / det);
        let dv = [0, 1, 2].map(|i| (-e1[i] * d2v[0] + e2[i] * d1[0]) / det);
        Some(Self::Affine { origin: c[0], uv0: t[0], du, dv })
    }

    fn at(&self, t: P2) -> V3 {
        match self {
            Self::Bilinear { corners: c, u, v } => {
                let (s, r) = ((t[0] - u[0]) / (u[1] - u[0]), (t[1] - v[0]) / (v[1] - v[0]));
                [0, 1, 2].map(|i| (1.0 - s) * (1.0 - r) * c[0][i] + s * (1.0 - r) * c[1][i] + s * r * c[2][i] + (1.0 - s) * r * c[3][i])
            }
            Self::Affine { origin, uv0, du, dv } => {
                let (a, b) = (t[0] - uv0[0], t[1] - uv0[1]);
                [0, 1, 2].map(|i| origin[i] + du[i] * a + dv[i] * b)
            }
        }
    }

    /// Straight lines in UV bend on a bilinear quad that isn't a parallelogram: split them finer.
    fn step(&self) -> Option<f64> {
        match self {
            Self::Bilinear { u, v, .. } => Some(((u[1] - u[0]).abs().min((v[1] - v[0]).abs()) / 4.0).max(0.5)),
            Self::Affine { .. } => None,
        }
    }
}

/// Twice the signed area (shoelace).
fn area2(c: &[P2]) -> f64 {
    (0..c.len()).map(|i| c[i][0] * c[(i + 1) % c.len()][1] - c[(i + 1) % c.len()][0] * c[i][1]).sum()
}

/// Is the closed polygon convex (no turn the other way; collinear points allowed)?
fn convex(c: &[P2]) -> bool {
    let n = c.len();
    if n < 3 {
        return false;
    }
    let mut sign = 0.0;
    for k in 0..n {
        let (a, b, d) = (c[k], c[(k + 1) % n], c[(k + 2) % n]);
        let z = (b[0] - a[0]) * (d[1] - b[1]) - (b[1] - a[1]) * (d[0] - b[0]);
        if z.abs() > 1e-12 {
            if sign != 0.0 && z.signum() != sign {
                return false;
            }
            sign = z.signum();
        }
    }
    sign != 0.0
}

/// The convex polygon `c` grown by `d` on every side (its edges moved out, meeting at new corners).
fn grow(c: &[P2], d: f64) -> Vec<P2> {
    let n = c.len();
    let ccw = area2(c) > 0.0;
    let lines: Vec<Option<(P2, P2)>> = (0..n)
        .map(|k| {
            let (a, b) = (c[k], c[(k + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dy * dy).sqrt();
            // outward: right of the edge for an anticlockwise polygon (y up), left otherwise
            (l > 1e-12).then(|| {
                let o = if ccw { [dy / l, -dx / l] } else { [-dy / l, dx / l] };
                ([a[0] + o[0] * d, a[1] + o[1] * d], [dx, dy])
            })
        })
        .collect();
    (0..n)
        .map(|k| {
            let (prev, next) = (lines[(k + n - 1) % n], lines[k]);
            match (prev, next) {
                (Some((p, r)), Some((q, s))) => {
                    let den = r[0] * s[1] - r[1] * s[0];
                    if den.abs() < 1e-12 {
                        return q;
                    }
                    let t = ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / den;
                    [p[0] + r[0] * t, p[1] + r[1] * t]
                }
                (_, Some((q, _))) => q,
                (Some((p, r)), None) => [p[0] + r[0], p[1] + r[1]],
                (None, None) => c[k],
            }
        })
        .collect()
}

/// The part of the closed polygon `poly` inside the convex polygon `clip` (Sutherland–Hodgman; each
/// contour of an even-odd shape clips on its own, so holes stay holes).
fn clip_convex(poly: &[P2], clip: &[P2]) -> Vec<P2> {
    let ccw = area2(clip) > 0.0;
    let mut out = poly.to_vec();
    let m = clip.len();
    for k in 0..m {
        if out.is_empty() {
            break;
        }
        let (a, b) = (clip[k], clip[(k + 1) % m]);
        let side = |p: P2| {
            let z = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            if ccw { z } else { -z }
        };
        let input = std::mem::take(&mut out);
        let n = input.len();
        for i in 0..n {
            let (p, q) = (input[(i + n - 1) % n], input[i]);
            let (sp, sq) = (side(p), side(q));
            let cross = || {
                let t = sp / (sp - sq);
                [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
            };
            match (sp >= 0.0, sq >= 0.0) {
                (true, true) => out.push(q),
                (true, false) => out.push(cross()),
                (false, true) => {
                    out.push(cross());
                    out.push(q);
                }
                (false, false) => {}
            }
        }
    }
    out
}

/// `c` with points added so no step is longer than `step`.
fn subdivide(c: &[P2], step: f64) -> Vec<P2> {
    let n = c.len();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let (a, b) = (c[k], c[(k + 1) % n]);
        let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let parts = ((l / step).ceil() as usize).clamp(1, 64);
        for j in 0..parts {
            let t = j as f64 / parts as f64;
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}

/// A piece of art on one face, before projection: its contours in space, the UV of each point (for the
/// surface normal there), its colour and opacity, and whether it needs the face's outline as a clip
/// (a face that isn't convex in UV: its outline clips the art when drawn).
pub(crate) struct Piece {
    pub contours: Vec<Vec<V3>>,
    pub uv: Vec<Vec<P2>>,
    pub rgb: [f64; 3],
    pub alpha: f64,
    pub shade: bool,
    pub clipped: bool,
    /// the surface normal at each point (object space) when the face is smooth-shaded
    pub normals: Option<Vec<Vec<V3>>>,
    /// it covers the whole face (art spanning past it all round): the face itself needn't be drawn
    pub covers: bool,
}

/// Map art laid onto a mesh: the pieces of every face, worked out once and drawn from any view
/// (turning the solid only projects and shades them).
pub struct MapPieces {
    pub(crate) faces: Vec<Vec<Piece>>,
}

impl MapPieces {
    /// How many pieces in all.
    pub fn len(&self) -> usize {
        self.faces.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Lays `maps` onto `mesh`, ready to draw from any camera (see [`crate::draw_mapped_with`]).
pub fn map_pieces(mesh: &Mesh, maps: &[MapArt]) -> MapPieces {
    if maps.is_empty() {
        return MapPieces { faces: vec![] };
    }
    let prepared = prepare(maps);
    let faces = mesh
        .faces
        .iter()
        .enumerate()
        .map(|(fi, f)| {
            let mut pieces = pieces(f, &prepared);
            if let Some(vn) = mesh.vertex_normals.get(fi) {
                for piece in pieces.iter_mut().filter(|p| p.shade) {
                    piece.normals = Some(piece.uv.iter().map(|ring| ring.iter().map(|t| normal_at(f, Some(vn), *t)).collect()).collect());
                }
            }
            pieces
        })
        .collect();
    MapPieces { faces }
}

/// Map art made ready for many faces: each contour's UV bounds, worked out once.
pub(crate) struct Prepared<'a> {
    maps: &'a [MapArt],
    /// per map, per shape, per contour: (min, max)
    boxes: Vec<Vec<Vec<(P2, P2)>>>,
}

pub(crate) fn prepare(maps: &[MapArt]) -> Prepared<'_> {
    let bounds = |c: &Vec<P2>| {
        c.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
        })
    };
    Prepared { maps, boxes: maps.iter().map(|m| m.shapes.iter().map(|s| s.contours.iter().map(bounds).collect()).collect()).collect() }
}

/// The pieces of the prepared map art on face `f`: per colour, one piece holding every bit of art of
/// that colour on the face (a checker's squares, a logo's parts), so a face carries a piece or two
/// whatever the art.
pub(crate) fn pieces(f: &Face, prepared: &Prepared) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let Some(t) = f.uv.first() else { return out };
    let (lo, hi) =
        f.uv.iter().flatten().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
        });
    let Some(mapping) = Mapping::of(f) else { return out };
    // How far a piece reaches past the face, in UV terms: BLEED points on the surface, through the face's
    // own scale from UV to space, and never more than a tenth of the face's own size in UV. A face whose
    // UVs have collapsed (a sliver at a projection's pole or seam) carries no art: any art on it would be
    // stretched across the canvas.
    let surface = f.contours.first().map_or(0.0, |c| {
        let n = crate::mesh::newell(c);
        crate::dot(n, n).sqrt() / 2.0
    });
    let flat = area2(t).abs() / 2.0;
    if surface <= 0.0 || flat <= 1e-6 * surface {
        return out;
    }
    let perimeter: f64 =
        (0..t.len()).map(|k| ((t[(k + 1) % t.len()][0] - t[k][0]).powi(2) + (t[(k + 1) % t.len()][1] - t[k][1]).powi(2)).sqrt()).sum();
    let bleed = (BLEED * (flat / surface).sqrt()).min(0.1 * 2.0 * flat / perimeter.max(1e-12));
    let clip = (f.uv.len() == 1 && convex(t)).then(|| grow(t, bleed));
    let misses = |(clo, chi): &(P2, P2)| chi[0] < lo[0] - bleed || clo[0] > hi[0] + bleed || chi[1] < lo[1] - bleed || clo[1] > hi[1] + bleed;
    let mut points = 0;
    for (map, boxes) in prepared.maps.iter().zip(&prepared.boxes).filter(|(m, _)| m.island.is_none_or(|i| i == f.island)) {
        for (shape, boxes) in map.shapes.iter().zip(boxes) {
            // only the contours that reach the face (one that doesn't can't change what is filled on it)
            let mut covers = false;
            let uv: Vec<Vec<P2>> = shape
                .contours
                .iter()
                .zip(boxes)
                .filter(|(_, b)| !misses(b))
                .map(|(c, _)| match &clip {
                    Some(k) => {
                        let cut = clip_convex(c, k);
                        // clipped to all of the face: this contour spans it
                        covers |= shape.contours.len() == 1 && area2(&cut).abs() >= area2(k).abs() * (1.0 - 1e-9);
                        cut
                    }
                    None => c.clone(),
                })
                .filter(|c| c.len() >= 3 && area2(c).abs() > 1e-12)
                .map(|c| match mapping.step() {
                    Some(s) => subdivide(&c, s),
                    None => c,
                })
                .collect();
            let n: usize = uv.iter().map(Vec::len).sum();
            if uv.is_empty() || points + n > MAX_POINTS {
                continue;
            }
            points += n;
            let contours: Vec<Vec<V3>> = uv.iter().map(|c| c.iter().map(|q| mapping.at(*q)).collect()).collect();
            let alpha = shape.alpha.clamp(0.0, 1.0);
            // the same colour as a piece already on this face: one piece (the shapes are drawn in order, so
            // only the latest piece may take it, or a later colour would be covered)
            match out.last_mut() {
                Some(last) if last.rgb == shape.rgb && last.alpha == alpha && last.shade == map.shade => {
                    last.contours.extend(contours);
                    last.uv.extend(uv);
                    last.covers |= covers;
                }
                _ => out.push(Piece { contours, uv, rgb: shape.rgb, alpha, shade: map.shade, clipped: clip.is_none(), normals: None, covers }),
            }
        }
    }
    out
}

/// The surface normal at `t` on face `f` (object space): its vertex normals (smooth shading) blended
/// by how near their UVs are, else the face's own.
pub(crate) fn normal_at(f: &Face, vertex_normals: Option<&Vec<Vec<V3>>>, t: P2) -> V3 {
    let Some(vn) = vertex_normals else { return f.normal };
    let mut sum = [0.0; 3];
    for (ring, normals) in f.uv.iter().zip(vn) {
        for (q, n) in ring.iter().zip(normals) {
            let d2 = (q[0] - t[0]).powi(2) + (q[1] - t[1]).powi(2);
            let w = 1.0 / (d2 + 1e-6);
            sum = [sum[0] + w * n[0], sum[1] + w * n[1], sum[2] + w * n[2]];
        }
    }
    crate::unit(sum).unwrap_or(f.normal)
}
