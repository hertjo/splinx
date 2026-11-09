//! A liquid's surface from its particles ([`liquid_surface`]): each particle spreads a smooth bump of "water", their
//! sum is a field, and the surface is where the field crosses a level, extracted as triangles by marching
//! tetrahedra (each grid cube cut into six tetrahedra along its diagonal; in each, the level cuts a triangle or a
//! quad, found by which corners are inside). Every vertex gets the field's gradient as its normal, so the water
//! shades and refracts smoothly.
//!
//! The bumps follow the water's shape (Yu and Turk 2013): each particle is drawn towards its neighbours' mean, and its
//! bump is an ellipsoid stretched the way its neighbours spread. A falling stream, thinner than the particles' spacing,
//! then comes out a smooth column rather than a string of beads; a flat surface stays flat; inside the water, where
//! neighbours lie all round, the bump stays round.

use std::collections::HashMap;

use crate::mesh::{Face, Island, Mesh, Part};
use crate::{P2, V3, dot, sub, unit};

/// The grid's cell, as a share of the particles' spacing.
const CELL: f64 = 0.55;
/// At most this many grid cells (a larger liquid is extracted coarser). Fine particles spread wide (a pour pooling
/// over a broad stage) need many: past the cap the cells grow towards the particles' spacing and thin films fall
/// between the grid points.
const MAX_CELLS: f64 = 1.2e7;
/// How far each particle moves towards its neighbours' mean before the surface is found.
const SMOOTHING: f64 = 0.9;
/// A bump's longest axis is at most this many times its shortest.
const STRETCH: f64 = 3.0;
/// Fewer neighbours than this (itself included) and the bump stays round: too few to tell a direction.
const MIN_NEAR: usize = 3;

/// A particle's bump: its centre, the map `u = A (x − c)` under which it is the unit ball, and its half extent along
/// each axis (for the grid cells it reaches).
struct Bump {
    c: V3,
    a: [V3; 3],
    reach: V3,
}

/// The eigenvalues and unit eigenvectors (columns of the returned matrix) of the symmetric 3 × 3 matrix `m`, by
/// Jacobi rotations.
fn eigen(mut m: [V3; 3]) -> (V3, [V3; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..12 {
        let off = m[0][1].abs() + m[0][2].abs() + m[1][2].abs();
        if off < 1e-14 * (m[0][0].abs() + m[1][1].abs() + m[2][2].abs() + 1e-300) {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q].abs() < 1e-300 {
                continue;
            }
            // the rotation in the p–q plane that zeroes m[p][q]
            let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let (c, s) = (1.0 / (t * t + 1.0).sqrt(), t / (t * t + 1.0).sqrt());
            // m ← Jᵀ m J: the columns p and q, then the rows
            for row in &mut m {
                let (mp, mq) = (row[p], row[q]);
                row[p] = c * mp - s * mq;
                row[q] = s * mp + c * mq;
            }
            let (rp, rq) = (m[p], m[q]);
            m[p] = std::array::from_fn(|k| c * rp[k] - s * rq[k]);
            m[q] = std::array::from_fn(|k| s * rp[k] + c * rq[k]);
            for row in &mut v {
                let (vp, vq) = (row[p], row[q]);
                row[p] = c * vp - s * vq;
                row[q] = s * vp + c * vq;
            }
        }
    }
    ([m[0][0], m[1][1], m[2][2]], v)
}

/// Each particle's bump. Its neighbours within `h` = 5 spacings, weighted 1 − (r/h)³, give a mean and a spread (their
/// covariance). The centre moves `SMOOTHING` of the way to the mean of the nearer ones (within 2 spacings); the bump
/// is the ball of radius `r` stretched along the spread's axes by their standard deviations, the longest at most
/// `STRETCH` times the shortest, scaled to the ball's volume so the water keeps its size.
fn bumps(pts: &[V3], spacing: f64, r: f64) -> Vec<Bump> {
    let h = 5.0 * spacing;
    let near_h = 2.0 * spacing;
    let key = |p: V3| ((p[0] / h).floor() as i64, (p[1] / h).floor() as i64, (p[2] / h).floor() as i64);
    let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    for (i, p) in pts.iter().enumerate() {
        grid.entry(key(*p)).or_default().push(i as u32);
    }
    let one = |p: V3| -> Bump {
        let c = key(p);
        let (mut n, mut wsum, mut mean, mut nsum, mut nmean) = (0usize, 0.0, [0.0; 3], 0.0, [0.0; 3]);
        let mut cov = [[0.0; 3]; 3];
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(list) = grid.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) else { continue };
                    for &j in list {
                        let q = pts[j as usize];
                        let d = sub(q, p);
                        let dist = dot(d, d).sqrt();
                        if dist >= h {
                            continue;
                        }
                        n += 1;
                        let w = 1.0 - (dist / h).powi(3);
                        wsum += w;
                        for a in 0..3 {
                            mean[a] += w * d[a];
                            for b in 0..3 {
                                cov[a][b] += w * d[a] * d[b];
                            }
                        }
                        if dist < near_h {
                            let w = 1.0 - (dist / near_h).powi(3);
                            nsum += w;
                            nmean = [0, 1, 2].map(|a| nmean[a] + w * d[a]);
                        }
                    }
                }
            }
        }
        let centre = [0, 1, 2].map(|a| p[a] + SMOOTHING * nmean[a] / nsum);
        let round = || Bump { c: centre, a: [[1.0 / r, 0.0, 0.0], [0.0, 1.0 / r, 0.0], [0.0, 0.0, 1.0 / r]], reach: [r; 3] };
        if n < MIN_NEAR {
            return round();
        }
        // the covariance about the mean: E[d dᵀ] − m mᵀ
        let m = mean.map(|v| v / wsum);
        let cov: [V3; 3] = std::array::from_fn(|a| std::array::from_fn(|b| cov[a][b] / wsum - m[a] * m[b]));
        let (vals, vecs) = eigen(cov);
        let sd = vals.map(|v| v.max(0.0).sqrt());
        let top = sd.iter().copied().fold(0.0, f64::max);
        if top <= 1e-9 * spacing {
            return round();
        }
        let len = sd.map(|s| s.max(top / STRETCH));
        let k = (len[0] * len[1] * len[2]).cbrt();
        let len = len.map(|l| r * l / k);
        // u = diag(1/len) Vᵀ (x − c); the bump's half extent along axis i is |row i of V diag(len)|
        let a: [V3; 3] = std::array::from_fn(|i| std::array::from_fn(|j| vecs[j][i] / len[i]));
        let reach: V3 = std::array::from_fn(|i| (0..3).map(|j| (vecs[i][j] * len[j]).powi(2)).sum::<f64>().sqrt());
        Bump { c: centre, a, reach }
    };
    let threads = if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) };
    let chunk = pts.len().div_ceil(threads).max(1);
    std::thread::scope(|sc| {
        let jobs: Vec<_> = pts.chunks(chunk).map(|part| sc.spawn(move || part.iter().map(|&p| one(p)).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    })
}

/// The surface of the liquid whose particles are at `particles`, `spacing` apart at rest, as a closed mesh.
pub fn liquid_surface(particles: &[V3], spacing: f64) -> Mesh {
    let pts: Vec<V3> = particles.iter().copied().filter(|p| p.iter().all(|v| v.is_finite())).collect();
    if pts.is_empty() || !(spacing.is_finite() && spacing > 0.0) {
        return Mesh::default();
    }
    // each particle's bump: k(u) = (1 − |u|²)³ over its ellipsoid, a ball of R = 2.5 spacings before it is stretched,
    // wide enough that a stream's particles merge; the surface where the sum is 0.66 (a lone particle shows as a drop
    // about one and a half spacings across)
    let r = 2.5 * spacing;
    let level = 0.66;
    let bumps = bumps(&pts, spacing, r);
    let mut faces: Vec<Face> = Vec::new();
    let mut normals: Vec<Vec<Vec<V3>>> = Vec::new();
    for clump in clumps(&bumps) {
        extract(&clump, spacing, level, &mut faces, &mut normals);
    }
    Mesh { faces, closed: true, vertex_normals: normals, vertex_colors: vec![], concave: false }
}

/// The bumps in groups whose fields can't meet: each its own grid. Water spilt off a stage falls on far below the
/// rest; one grid round it all would be so large that the cell cap coarsens it, and a thin film on the stage would
/// fall between the grid points (and, as the drops fall and the grid shifts, come and go from frame to frame). The
/// bumps go into cubes twice their largest reach; bumps in cubes that don't touch lie further apart than their reaches
/// together, so the cubes that touch, chained, make the groups.
fn clumps(bumps: &[Bump]) -> Vec<Vec<&Bump>> {
    let reach = bumps.iter().flat_map(|b| b.reach).fold(0.0f64, f64::max);
    if bumps.is_empty() || !(reach.is_finite() && reach > 0.0) {
        return vec![bumps.iter().collect()];
    }
    let side = 2.0 * reach;
    let key = |b: &Bump| b.c.map(|v| (v / side).floor() as i64);
    let mut cubes: HashMap<[i64; 3], usize> = HashMap::new();
    for b in bumps {
        let n = cubes.len();
        cubes.entry(key(b)).or_insert(n);
    }
    // union–find over the occupied cubes, each joined to the occupied ones round it
    let mut root: Vec<usize> = (0..cubes.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for (c, &i) in &cubes {
        for d in 0..27i64 {
            let o = [d % 3 - 1, d / 3 % 3 - 1, d / 9 - 1];
            if let Some(&j) = cubes.get(&[c[0] + o[0], c[1] + o[1], c[2] + o[2]]) {
                let (a, b) = (find(&mut root, i), find(&mut root, j));
                root[a.max(b)] = a.min(b);
            }
        }
    }
    let mut group: HashMap<usize, usize> = HashMap::new();
    let mut out: Vec<Vec<&Bump>> = Vec::new();
    for b in bumps {
        let r = find(&mut root, cubes[&key(b)]);
        let g = *group.entry(r).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[g].push(b);
    }
    out
}

/// One clump's surface: its field on a grid round it, the level's crossings as triangles (added to `faces`, the
/// field's gradients at their corners to `normals`).
fn extract(bumps: &[&Bump], spacing: f64, level: f64, faces: &mut Vec<Face>, normals: &mut Vec<Vec<Vec<V3>>>) {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for b in bumps {
        for k in 0..3 {
            lo[k] = lo[k].min(b.c[k] - b.reach[k]);
            hi[k] = hi[k].max(b.c[k] + b.reach[k]);
        }
    }
    let mut cell = CELL * spacing;
    let count = |c: f64| (0..3).map(|k| ((hi[k] - lo[k]) / c).ceil()).product::<f64>();
    if count(cell) > MAX_CELLS {
        cell *= (count(cell) / MAX_CELLS).cbrt();
    }
    let dims = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / cell).ceil() as usize + 1);
    let at = |i: usize, j: usize, k: usize| [lo[0] + i as f64 * cell, lo[1] + j as f64 * cell, lo[2] + k as f64 * cell];
    // the field on the grid, each bump added to the grid points it reaches; the threads take slabs of z
    let slab = dims[0] * dims[1];
    // a small clump (a stray drop) in one thread: spawning more would cost more than the work
    let threads = if cfg!(target_arch = "wasm32") || bumps.len() < 256 {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1))
    };
    let per = dims[2].div_ceil(threads).max(1);
    let mut values = vec![-level; slab * dims[2]];
    std::thread::scope(|sc| {
        for (t, part) in values.chunks_mut(per * slab).enumerate() {
            sc.spawn(move || {
                let (k0, k1) = (t * per, t * per + part.len() / slab);
                for b in bumps {
                    let range = |q: usize, n: usize| {
                        let a = ((b.c[q] - b.reach[q] - lo[q]) / cell).ceil().max(0.0) as usize;
                        let z = (((b.c[q] + b.reach[q] - lo[q]) / cell).floor().max(-1.0) + 1.0) as usize;
                        (a, z.min(n))
                    };
                    let (z0, z1) = range(2, dims[2]);
                    let (z0, z1) = (z0.max(k0), z1.min(k1));
                    if z0 >= z1 {
                        continue;
                    }
                    let ((x0, x1), (y0, y1)) = (range(0, dims[0]), range(1, dims[1]));
                    for k in z0..z1 {
                        for j in y0..y1 {
                            for i in x0..x1 {
                                let d = sub(at(i, j, k), b.c);
                                let u = [dot(b.a[0], d), dot(b.a[1], d), dot(b.a[2], d)];
                                let s2 = dot(u, u);
                                if s2 < 1.0 {
                                    let w = 1.0 - s2;
                                    part[i + dims[0] * j + slab * (k - k0)] += w * w * w;
                                }
                            }
                        }
                    }
                }
            });
        }
    });
    let v = |i: usize, j: usize, k: usize| values[i + dims[0] * (j + dims[1] * k)];
    // the field's gradient at a grid point, by central differences (one-sided at the grid's faces)
    let grad = |i: usize, j: usize, k: usize| -> V3 {
        let d = |q: usize, n: usize| (q.saturating_sub(1), (q + 1).min(n - 1));
        let ((xa, xb), (ya, yb), (za, zb)) = (d(i, dims[0]), d(j, dims[1]), d(k, dims[2]));
        [
            (v(xb, j, k) - v(xa, j, k)) / ((xb - xa).max(1) as f64 * cell),
            (v(i, yb, k) - v(i, ya, k)) / ((yb - ya).max(1) as f64 * cell),
            (v(i, j, zb) - v(i, j, za)) / ((zb - za).max(1) as f64 * cell),
        ]
    };
    // a cube's corners (bit 0: +x, bit 1: +y, bit 2: +z) and its six tetrahedra round the diagonal 0–7
    const TETS: [[usize; 4]; 6] = [[0, 1, 3, 7], [0, 3, 2, 7], [0, 2, 6, 7], [0, 6, 4, 7], [0, 4, 5, 7], [0, 5, 1, 7]];
    // a triangle and the field's gradients at its corners
    let mut emit = |tri: [V3; 3], gs: [V3; 3]| {
        let e1 = sub(tri[1], tri[0]);
        let e2 = sub(tri[2], tri[0]);
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let Some(n) = unit(n) else { return };
        // outward is where the field falls: against its gradient
        let ns: Vec<V3> = gs.iter().map(|g| unit([-g[0], -g[1], -g[2]]).unwrap_or(n)).collect();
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
                let gs: [V3; 8] = std::array::from_fn(|c| {
                    let (a, b, d) = corner(c);
                    grad(a, b, d)
                });
                for t in TETS {
                    let inside: Vec<usize> = t.iter().copied().filter(|c| vals[*c] > 0.0).collect();
                    let outside: Vec<usize> = t.iter().copied().filter(|c| vals[*c] <= 0.0).collect();
                    // where the level crosses the edge a–b, and the gradient there
                    let cut = |a: usize, b: usize| {
                        let (fa, fb) = (vals[a], vals[b]);
                        let s = (fa / (fa - fb)).clamp(0.0, 1.0);
                        ([0, 1, 2].map(|q| pos[a][q] + s * (pos[b][q] - pos[a][q])), [0, 1, 2].map(|q| gs[a][q] + s * (gs[b][q] - gs[a][q])))
                    };
                    let mut tri = |c: [(V3, V3); 3]| emit([c[0].0, c[1].0, c[2].0], [c[0].1, c[1].1, c[2].1]);
                    match (inside.len(), outside.len()) {
                        (1, 3) => tri([cut(inside[0], outside[0]), cut(inside[0], outside[1]), cut(inside[0], outside[2])]),
                        (3, 1) => tri([cut(outside[0], inside[0]), cut(outside[0], inside[1]), cut(outside[0], inside[2])]),
                        (2, 2) => {
                            let q = [cut(inside[0], outside[0]), cut(inside[0], outside[1]), cut(inside[1], outside[1]), cut(inside[1], outside[0])];
                            tri([q[0], q[1], q[2]]);
                            tri([q[0], q[2], q[3]]);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Particles filling the closed `mesh`, `spacing` apart on a grid: water standing where a solid was, ready to
/// flow (a solid melting into water). Each grid column along z is cut by the mesh's faces, and the points between
/// each entry and exit are inside (the columns set a little off the grid's lines, so they don't run along edges).
pub fn fill_volume(mesh: &Mesh, spacing: f64) -> Vec<V3> {
    if !(spacing.is_finite() && spacing > 0.0) || mesh.faces.is_empty() {
        return vec![];
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for q in mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    if !(lo.iter().chain(&hi).all(|v| v.is_finite())) {
        return vec![];
    }
    let n = [0, 1].map(|k| ((hi[k] - lo[k]) / spacing).floor() as usize + 1);
    if (n[0] * n[1]) as f64 * ((hi[2] - lo[2]) / spacing + 1.0) > 4.0e6 {
        return vec![];
    }
    // columns at (x, y), a fraction of a spacing in from the grid's corner
    let col = |i: usize, j: usize| [lo[0] + (i as f64 + 0.5013) * spacing, lo[1] + (j as f64 + 0.4987) * spacing];
    // each face listed under the columns its outline spans
    let mut under: HashMap<(usize, usize), Vec<u32>> = HashMap::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        if f.normal[2].abs() < 1e-9 {
            continue;
        }
        let (mut a, mut b) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for q in f.contours.iter().flatten() {
            a = [a[0].min(q[0]), a[1].min(q[1])];
            b = [b[0].max(q[0]), b[1].max(q[1])];
        }
        let range = |k: usize| {
            let first = ((a[k] - lo[k]) / spacing - 0.5).ceil().max(0.0) as usize;
            let last = (((b[k] - lo[k]) / spacing - 0.5).floor().max(-1.0) + 1.0) as usize;
            first..last.min(n[k])
        };
        for i in range(0) {
            for j in range(1) {
                under.entry((i, j)).or_default().push(fi as u32);
            }
        }
    }
    let mut out = vec![];
    for ((i, j), faces) in &under {
        let [x, y] = col(*i, *j);
        // where the column crosses each face: inside its outline (even-odd over its contours), on its plane
        let mut zs: Vec<f64> = faces
            .iter()
            .filter_map(|&fi| {
                let f = &mesh.faces[fi as usize];
                let mut inside = false;
                for c in &f.contours {
                    for k in 0..c.len() {
                        let (p, q) = (c[k], c[(k + 1) % c.len()]);
                        if (p[1] > y) != (q[1] > y) && x < p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]) {
                            inside = !inside;
                        }
                    }
                }
                let v = f.contours.first()?.first()?;
                inside.then(|| v[2] - (f.normal[0] * (x - v[0]) + f.normal[1] * (y - v[1])) / f.normal[2])
            })
            .collect();
        zs.sort_by(f64::total_cmp);
        for pair in zs.as_chunks::<2>().0 {
            let first = ((pair[0] - lo[2]) / spacing - 0.5).ceil().max(0.0) as i64;
            let mut k = first;
            loop {
                let z = lo[2] + (k as f64 + 0.5) * spacing;
                if z >= pair[1] {
                    break;
                }
                out.push([x, y, z]);
                k += 1;
            }
        }
    }
    // the same order whatever the map's: the water is the same each time
    out.sort_by(|a, b| a[2].total_cmp(&b[2]).then(a[1].total_cmp(&b[1])).then(a[0].total_cmp(&b[0])));
    out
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

    #[test]
    fn a_thin_film_keeps_its_fine_grid_while_spilt_drops_fall_far_away() {
        // a film one particle deep over a 100 × 100 stage, and two drops that went over the edge, far below: one grid
        // round all of it would pass the cell cap and grow its cells past the film, which then falls between the
        // grid points. Each clump has its own grid, so the film comes out exactly as it does alone.
        let s = 2.5;
        let film: Vec<V3> = (0..=40).flat_map(|i| (0..=40).map(move |k| [f64::from(i) * s, 0.0, f64::from(k) * s])).collect();
        let alone = liquid_surface(&film, s);
        let mut spilt = film.clone();
        spilt.extend([[50.0, 30_000.0, 50.0], [20.0, 90_000.0, 70.0]]);
        let m = liquid_surface(&spilt, s);
        let on_stage = |m: &Mesh| m.faces.iter().filter(|f| f.contours[0].iter().all(|p| p[1].abs() < 10.0)).count();
        assert!(on_stage(&alone) > 1000, "{}", on_stage(&alone));
        assert_eq!(on_stage(&m), on_stage(&alone));
        // and each drop is there, round, where it fell
        for y in [30_000.0, 90_000.0] {
            let drop: Vec<&Face> = m.faces.iter().filter(|f| f.contours[0].iter().all(|p| (p[1] - y).abs() < 10.0)).collect();
            assert!(drop.len() > 8, "drop at {y}: {} faces", drop.len());
        }
    }

    #[test]
    fn a_stream_thinner_than_the_spacing_comes_out_a_smooth_column() {
        // a falling stream stretched thin: particles 3.6 spacings apart down the z axis, each a little off it (round
        // bumps would leave a string of beads)
        let s = 4.0;
        let mut seed = 7u64;
        let mut rand = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / f64::from(1u32 << 31) - 0.5
        };
        let pts: Vec<V3> = (0..40).map(|k| [0.3 * s * rand(), 0.3 * s * rand(), 3.6 * s * f64::from(k)]).collect();
        let m = liquid_surface(&pts, s);
        // the column's radius round the axis, slice by slice away from its ends: no beads (wide at each particle,
        // pinched between them)
        let mut slices = vec![(0.0f64, 0.0f64); 60];
        for p in m.faces.iter().flat_map(|f| f.contours[0].clone()) {
            let z = p[2] / (1.4 * s);
            if z > 4.0 && z < 60.0 {
                let e = &mut slices[z as usize];
                *e = (e.0 + p[0].hypot(p[1]), e.1 + 1.0);
            }
        }
        let radii: Vec<f64> = slices.iter().filter(|e| e.1 > 0.0).map(|e| e.0 / e.1).collect();
        let (rmin, rmax) = radii.iter().fold((f64::MAX, 0.0f64), |(a, b), r| (a.min(*r), b.max(*r)));
        assert!(radii.len() > 40 && rmin > 0.25 * s && rmax < 1.6 * rmin, "{} slices, radius {rmin:.2}..{rmax:.2}", radii.len());
    }

    #[test]
    fn a_closed_solid_is_filled_with_particles_inside_it_only() {
        // a 40 × 30 × 20 box and a ring (a square with a square hole), 2 apart: 20 × 15 × 10 particles in the box
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let solid = crate::mesh::extrude(&[rect(0.0, 0.0, 40.0, 30.0)], 20.0, true);
        let pts = fill_volume(&solid, 2.0);
        assert_eq!(pts.len(), 20 * 15 * 10, "{}", pts.len());
        let ring = crate::mesh::extrude(&[rect(0.0, 0.0, 40.0, 40.0), rect(10.0, 10.0, 30.0, 30.0)], 10.0, true);
        let pts = fill_volume(&ring, 2.0);
        // nothing in the hole, and about the ring's volume (1200 × 10 / 8 = 1500)
        assert!(pts.iter().all(|p| !(p[0] > 10.0 && p[0] < 30.0 && p[1] > 10.0 && p[1] < 30.0)));
        assert!((1300..=1700).contains(&pts.len()), "{}", pts.len());
    }
}
