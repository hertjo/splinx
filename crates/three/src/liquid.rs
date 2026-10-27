//! A liquid's surface from its particles ([`liquid_surface`]): each particle spreads a smooth bump of "water", their
//! sum is a field, and the surface is where the field crosses a level, extracted as triangles by marching
//! tetrahedra (each grid cube cut into six tetrahedra along its diagonal; in each, the level cuts a triangle or a
//! quad, found by which corners are inside). Every vertex gets the field's gradient as its normal, so the water
//! shades and refracts smoothly.

use std::collections::HashMap;

use crate::mesh::{Face, Island, Mesh, Part};
use crate::{P2, V3, dot, unit};

/// The grid's cell, as a share of the particles' spacing.
const CELL: f64 = 0.55;
/// At most this many grid cells (a larger liquid is extracted coarser).
const MAX_CELLS: f64 = 2.0e6;

/// The surface of the liquid whose particles are at `particles`, `spacing` apart at rest, as a closed mesh.
pub fn liquid_surface(particles: &[V3], spacing: f64) -> Mesh {
    let pts: Vec<V3> = particles.iter().copied().filter(|p| p.iter().all(|v| v.is_finite())).collect();
    if pts.is_empty() || !(spacing.is_finite() && spacing > 0.0) {
        return Mesh::default();
    }
    // each particle's bump: k(s) = (1 − s²)³ out to R = 2.5 spacings, wide enough that a stream's particles merge
    // into one smooth stream; the surface where the sum is 0.66 (a lone particle shows as a drop about one and a
    // half spacings across)
    let r = 2.5 * spacing;
    let level = 0.66;
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in &pts {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] - r);
            hi[k] = hi[k].max(p[k] + r);
        }
    }
    let mut cell = CELL * spacing;
    let count = |c: f64| (0..3).map(|k| ((hi[k] - lo[k]) / c).ceil()).product::<f64>();
    if count(cell) > MAX_CELLS {
        cell *= (count(cell) / MAX_CELLS).cbrt();
    }
    let dims = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / cell).ceil() as usize + 1);
    // particles by grid of cells R wide, to sum the field near a point
    let key = |p: V3| ((p[0] / r).floor() as i64, (p[1] / r).floor() as i64, (p[2] / r).floor() as i64);
    let mut near: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    for (i, p) in pts.iter().enumerate() {
        near.entry(key(*p)).or_default().push(i as u32);
    }
    // the field and its gradient at x
    let field = |x: V3| -> (f64, V3) {
        let c = key(x);
        let (mut f, mut g) = (0.0, [0.0; 3]);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(list) = near.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) else { continue };
                    for &i in list {
                        let d = [x[0] - pts[i as usize][0], x[1] - pts[i as usize][1], x[2] - pts[i as usize][2]];
                        let s2 = dot(d, d) / (r * r);
                        if s2 >= 1.0 {
                            continue;
                        }
                        let a = 1.0 - s2;
                        f += a * a * a;
                        // d/dx (1 − |d|²/R²)³ = −6 (1 − s²)² d / R²
                        let k = -6.0 * a * a / (r * r);
                        g = [g[0] + k * d[0], g[1] + k * d[1], g[2] + k * d[2]];
                    }
                }
            }
        }
        (f - level, g)
    };
    let at = |i: usize, j: usize, k: usize| [lo[0] + i as f64 * cell, lo[1] + j as f64 * cell, lo[2] + k as f64 * cell];
    let values: Vec<f64> = (0..dims[0] * dims[1] * dims[2])
        .map(|n| {
            let (i, j, k) = (n % dims[0], (n / dims[0]) % dims[1], n / (dims[0] * dims[1]));
            field(at(i, j, k)).0
        })
        .collect();
    let v = |i: usize, j: usize, k: usize| values[i + dims[0] * (j + dims[1] * k)];
    // a cube's corners (bit 0: +x, bit 1: +y, bit 2: +z) and its six tetrahedra round the diagonal 0–7
    const TETS: [[usize; 4]; 6] = [[0, 1, 3, 7], [0, 3, 2, 7], [0, 2, 6, 7], [0, 6, 4, 7], [0, 4, 5, 7], [0, 5, 1, 7]];
    let mut faces: Vec<Face> = Vec::new();
    let mut normals: Vec<Vec<Vec<V3>>> = Vec::new();
    let mut emit = |tri: [V3; 3]| {
        let e1 = [tri[1][0] - tri[0][0], tri[1][1] - tri[0][1], tri[1][2] - tri[0][2]];
        let e2 = [tri[2][0] - tri[0][0], tri[2][1] - tri[0][1], tri[2][2] - tri[0][2]];
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let Some(n) = unit(n) else { return };
        // outward is where the field falls: against its gradient
        let ns: Vec<V3> = tri.iter().map(|p| field(*p).1).map(|g| unit([-g[0], -g[1], -g[2]]).unwrap_or(n)).collect();
        let out = [ns[0][0] + ns[1][0] + ns[2][0], ns[0][1] + ns[1][1] + ns[2][1], ns[0][2] + ns[1][2] + ns[2][2]];
        let (tri, n, ns) =
            if dot(n, out) < 0.0 { ([tri[0], tri[2], tri[1]], [-n[0], -n[1], -n[2]], vec![ns[0], ns[2], ns[1]]) } else { (tri, n, ns) };
        let uv: Vec<P2> = tri.iter().map(|p| [p[0], p[1]]).collect();
        faces.push(Face { contours: vec![tri.to_vec()], normal: n, part: Part::Side, uv: vec![uv], island: Island::Surface });
        normals.push(vec![ns]);
    };
    for k in 0..dims[2] - 1 {
        for j in 0..dims[1] - 1 {
            for i in 0..dims[0] - 1 {
                let corner = |c: usize| (i + (c & 1), j + (c >> 1 & 1), k + (c >> 2 & 1));
                let vals: [f64; 8] = std::array::from_fn(|c| {
                    let (a, b, d) = corner(c);
                    v(a, b, d)
                });
                if vals.iter().all(|x| *x > 0.0) || vals.iter().all(|x| *x <= 0.0) {
                    continue;
                }
                let pos: [V3; 8] = std::array::from_fn(|c| {
                    let (a, b, d) = corner(c);
                    at(a, b, d)
                });
                for t in TETS {
                    let inside: Vec<usize> = t.iter().copied().filter(|c| vals[*c] > 0.0).collect();
                    let outside: Vec<usize> = t.iter().copied().filter(|c| vals[*c] <= 0.0).collect();
                    // where the level crosses the edge a–b
                    let cut = |a: usize, b: usize| {
                        let (fa, fb) = (vals[a], vals[b]);
                        let s = (fa / (fa - fb)).clamp(0.0, 1.0);
                        [0, 1, 2].map(|q| pos[a][q] + s * (pos[b][q] - pos[a][q]))
                    };
                    match (inside.len(), outside.len()) {
                        (1, 3) => emit([cut(inside[0], outside[0]), cut(inside[0], outside[1]), cut(inside[0], outside[2])]),
                        (3, 1) => emit([cut(outside[0], inside[0]), cut(outside[0], inside[1]), cut(outside[0], inside[2])]),
                        (2, 2) => {
                            let q = [cut(inside[0], outside[0]), cut(inside[0], outside[1]), cut(inside[1], outside[1]), cut(inside[1], outside[0])];
                            emit([q[0], q[1], q[2]]);
                            emit([q[0], q[2], q[3]]);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    Mesh { faces, closed: true, vertex_normals: normals }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_of_particles_makes_a_closed_round_surface() {
        // particles filling a ball of radius 20
        let mut pts = vec![];
        let s = 4.0;
        for x in -5..=5 {
            for y in -5..=5 {
                for z in -5..=5 {
                    let p = [f64::from(x) * s, f64::from(y) * s, f64::from(z) * s];
                    if dot(p, p) <= 400.0 {
                        pts.push(p);
                    }
                }
            }
        }
        let m = liquid_surface(&pts, s);
        assert!(m.faces.len() > 200, "{}", m.faces.len());
        // the surface sits a little outside the outermost particles, all round
        let radii: Vec<f64> = m.faces.iter().flat_map(|f| f.contours[0].iter().map(|p| dot(*p, *p).sqrt())).collect();
        let (rmin, rmax) = radii.iter().fold((f64::MAX, 0.0f64), |(a, b), r| (a.min(*r), b.max(*r)));
        assert!(rmin > 18.0 && rmax < 30.0, "{rmin:.1}..{rmax:.1}");
        // normals point outward, and the volume (Σ v₀ · (v₁ × v₂) / 6) is that of a ball about that size
        let vol: f64 = m
            .faces
            .iter()
            .map(|f| {
                let t = &f.contours[0];
                let c = [t[1][1] * t[2][2] - t[1][2] * t[2][1], t[1][2] * t[2][0] - t[1][0] * t[2][2], t[1][0] * t[2][1] - t[1][1] * t[2][0]];
                dot(t[0], c)
            })
            .sum::<f64>()
            / 6.0;
        let ball = |r: f64| 4.0 / 3.0 * std::f64::consts::PI * r * r * r;
        assert!(vol > ball(18.0) && vol < ball(28.0), "{vol:.0}");
    }
}
