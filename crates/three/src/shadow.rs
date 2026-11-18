//! A solid's shadow on a plane: the wall behind it or the floor below it, cast along a light.
//!
//! Each corner `p` of the solid slides along the direction `l` towards the light until it meets the plane
//! `n · q = level`: `q = p − l (n · p − level) / (n · l)`. A face cast this way is a polygon in the plane;
//! the shadow is the union of the cast faces, so each face's contours are turned to wind the same way and the
//! whole is filled with the non-zero rule. With bounds the plane ends at a square about the foot of the
//! solid's centre, and the cast polygons are cut to it (the square is convex, so cutting keeps the winding).

use crate::{Mesh, V3, dot, sub, unit};

/// Where a shadow falls, in the solid's own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowPlane {
    /// The plane's normal, unit length, pointing from the plane towards the solid.
    pub normal: V3,
    /// The plane: the points `q` with `normal · q = level`.
    pub level: f64,
    /// The middle of the plane's square (on the plane), and half its side; `None`: the plane has no end.
    pub bounds: Option<(V3, f64)>,
}

impl ShadowPlane {
    /// The wall `z = level` facing the viewer, without end.
    pub fn wall(level: f64) -> Self {
        ShadowPlane { normal: [0.0, 0.0, 1.0], level, bounds: None }
    }
}

/// The light must reach the plane at least this steeply (the cosine of its angle to the plane's normal):
/// a grazing light would cast a shadow without end.
const MIN_REACH: f64 = 0.08;

/// The shadow `mesh` casts on `plane` from a light in direction `light` (towards the light, unit, in the
/// solid's space), as closed polygons in the plane, filled with the non-zero rule. Nothing is cast when the
/// light grazes the plane or comes from its far side.
pub fn cast_shadow_on(mesh: &Mesh, light: V3, plane: &ShadowPlane) -> Vec<Vec<V3>> {
    let Some(n) = unit(plane.normal) else { return vec![] };
    let reach = dot(n, light);
    if !reach.is_finite() || reach <= MIN_REACH || !plane.level.is_finite() {
        return vec![];
    }
    // two axes along the plane, and its middle
    let other = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let Some(u) = unit(cross(n, other)) else { return vec![] };
    let w = cross(n, u);
    let foot = plane.bounds.map_or([n[0] * plane.level, n[1] * plane.level, n[2] * plane.level], |b| b.0);
    let flat = |q: V3| {
        let d = sub(q, foot);
        [dot(u, d), dot(w, d)]
    };
    let back = |p: [f64; 2]| [foot[0] + u[0] * p[0] + w[0] * p[1], foot[1] + u[1] * p[0] + w[1] * p[1], foot[2] + u[2] * p[0] + w[2] * p[1]];
    let drop = |p: &V3| {
        let t = (dot(n, *p) - plane.level) / reach;
        [p[0] - t * light[0], p[1] - t * light[1], p[2] - t * light[2]]
    };
    // every face cast whole, so the union is the exact shadow of the solid (caps and walls alike)
    let mut rings: Vec<Vec<[f64; 2]>> = vec![];
    for f in &mesh.faces {
        let cast: Vec<Vec<[f64; 2]>> = f.contours.iter().map(|c| c.iter().map(|p| flat(drop(p))).collect()).collect();
        let turn: f64 = cast.iter().map(|c| area(c)).sum();
        // a face edge-on to the light casts nothing
        let span = cast.iter().flatten().fold(0.0f64, |m, q| m.max(q[0].abs()).max(q[1].abs()));
        if !turn.is_finite() || turn.abs() <= 1e-12 * span * span {
            continue;
        }
        for mut c in cast {
            if turn < 0.0 {
                c.reverse();
            }
            rings.push(c);
        }
    }
    rings
        .into_iter()
        .map(|r| match plane.bounds {
            Some((_, half)) => clip_square(&r, half),
            None => r,
        })
        .filter(|r| r.len() >= 3 && area(r).abs() > 1e-12)
        .map(|r| r.into_iter().map(back).collect())
        .collect()
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Twice the signed area of polygon `c`.
fn area(c: &[[f64; 2]]) -> f64 {
    let n = c.len();
    (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum()
}

/// Polygon `c` cut to the square from −`half` to `half` on both axes, one side at a time.
fn clip_square(c: &[[f64; 2]], half: f64) -> Vec<[f64; 2]> {
    let mut out = c.to_vec();
    for (axis, upper) in [(0, false), (0, true), (1, false), (1, true)] {
        let limit = if upper { half } else { -half };
        let inside = |p: [f64; 2]| if upper { p[axis] <= limit } else { p[axis] >= limit };
        let input = std::mem::take(&mut out);
        let Some(&last) = input.last() else { break };
        let mut prev = last;
        for &cur in &input {
            if inside(prev) != inside(cur) {
                let t = (limit - prev[axis]) / (cur[axis] - prev[axis]);
                out.push([prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])]);
            }
            if inside(cur) {
                out.push(cur);
            }
            prev = cur;
        }
    }
    out
}
