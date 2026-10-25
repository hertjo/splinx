//! Water: a 2D liquid simulated with Position Based Fluids (Macklin & Müller, 2013) and drawn as
//! shaded vector shapes.
//!
//! - [`Fluid::from_region`] fills closed contours with particles on a jittered grid.
//! - [`Fluid::step`] advances it: gravity, a predicted position, a few iterations of the density
//!   constraint (incompressibility, with an artificial pressure term against clumping), collisions
//!   with a floor and two walls, then velocities from the moved positions, XSPH viscosity and
//!   vorticity confinement (the swirls numerical damping would smear away).
//! - [`water`] contours the particles' smoothed density into nested shapes and shades them like water:
//!   a thin film is clear, thicker water deepens to the tint; normals from the field's gradient give
//!   Fresnel reflections and sharp highlights from the lights.
//!
//! Units are points and seconds, y down. Everything is deterministic (no randomness beyond a fixed
//! hash for the initial jitter).

use crate::{Lighting, P2, V3, dot, unit};

/// At most this many particles (untrusted sizes are capped).
pub const MAX_PARTICLES: usize = 12_000;

/// A body of water.
#[derive(Clone, Debug)]
pub struct Fluid {
    pub pos: Vec<P2>,
    pub vel: Vec<P2>,
    /// Particle spacing at rest (points); the kernel radius is twice this.
    pub spacing: f64,
    /// Bounds the water stays in: left and right walls, the floor.
    pub left: f64,
    pub right: f64,
    pub floor: f64,
    /// A ledge the water can rest on and pour off: from x0 to x1 at height y.
    pub shelf: Option<(f64, f64, f64)>,
    pub gravity: f64,
    pub time: f64,
}

fn hash(i: usize) -> f64 {
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x % 10_000) as f64 / 10_000.0
}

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

impl Fluid {
    /// Water filling `contours` (even-odd: holes stay empty), particles `spacing` apart, between
    /// walls `left`/`right` above `floor`. The spacing grows if the region would need more than
    /// [`MAX_PARTICLES`].
    pub fn from_region(contours: &[Vec<P2>], spacing: f64, left: f64, right: f64, floor: f64) -> Self {
        let pts: Vec<P2> = contours.iter().flatten().copied().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        let mut fluid = Fluid { pos: vec![], vel: vec![], spacing: spacing.max(0.5), left, right, floor, shelf: None, gravity: 900.0, time: 0.0 };
        let Some((x0, x1, y0, y1)) = pts.iter().fold(None, |acc: Option<(f64, f64, f64, f64)>, p| {
            Some(acc.map_or((p[0], p[0], p[1], p[1]), |(a, b, c, d)| (a.min(p[0]), b.max(p[0]), c.min(p[1]), d.max(p[1]))))
        }) else {
            return fluid;
        };
        let filled = |p: P2| contours.iter().filter(|c| inside(p, c)).count() % 2 == 1;
        let mut h = fluid.spacing;
        loop {
            let (nx, ny) = (((x1 - x0) / h).ceil() as usize + 1, ((y1 - y0) / h).ceil() as usize + 1);
            if nx.saturating_mul(ny) <= MAX_PARTICLES * 3 {
                break;
            }
            h *= 1.25;
        }
        let mut k = 0;
        let mut y = y0 + h / 2.0;
        while y < y1 {
            let mut x = x0 + h / 2.0;
            while x < x1 {
                let p = [x + (hash(k) - 0.5) * 0.3 * h, y + (hash(k + 7_777_777) - 0.5) * 0.3 * h];
                if filled(p) && fluid.pos.len() < MAX_PARTICLES {
                    fluid.pos.push(p);
                }
                k += 1;
                x += h;
            }
            y += h;
        }
        fluid.spacing = h;
        fluid.vel = vec![[0.0; 2]; fluid.pos.len()];
        fluid
    }

    fn radius(&self) -> f64 {
        2.0 * self.spacing
    }

    /// Neighbour lists within the kernel radius (a uniform grid of radius-sized cells).
    fn neighbours(&self, pos: &[P2]) -> Vec<Vec<usize>> {
        use std::collections::HashMap;
        let r = self.radius();
        let cell = |p: P2| ((p[0] / r).floor() as i64, (p[1] / r).floor() as i64);
        let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, p) in pos.iter().enumerate() {
            grid.entry(cell(*p)).or_default().push(i);
        }
        pos.iter()
            .enumerate()
            .map(|(i, p)| {
                let (cx, cy) = cell(*p);
                let mut out = vec![];
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for &j in grid.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                            let d = [pos[j][0] - p[0], pos[j][1] - p[1]];
                            if j != i && d[0] * d[0] + d[1] * d[1] < r * r {
                                out.push(j);
                            }
                        }
                    }
                }
                out
            })
            .collect()
    }

    /// Advance by `dt` seconds (in substeps of at most 1/240 s).
    pub fn step(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let n = (dt * 240.0).ceil().clamp(1.0, 64.0) as usize;
        for _ in 0..n {
            self.substep(dt / n as f64);
        }
        self.time += dt;
    }

    fn substep(&mut self, dt: f64) {
        let h = self.radius();
        let n = self.pos.len();
        if n == 0 {
            return;
        }
        // 2D kernels: poly6 for density, spiky's gradient for the constraint
        let poly6 = 4.0 / (std::f64::consts::PI * h.powi(8));
        let spiky = -30.0 / (std::f64::consts::PI * h.powi(5));
        let w = |r2: f64| if r2 < h * h { poly6 * (h * h - r2).powi(3) } else { 0.0 };
        let grad = |d: P2| {
            let r = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if r <= 1e-9 || r >= h {
                [0.0, 0.0]
            } else {
                let s = spiky * (h - r).powi(2) / r;
                [s * d[0], s * d[1]]
            }
        };
        // rest density: a particle in a full grid of `spacing`
        let rho0 = {
            let s = self.spacing;
            let mut sum = 0.0;
            for i in -3i32..=3 {
                for j in -3i32..=3 {
                    sum += w((f64::from(i) * s).powi(2) + (f64::from(j) * s).powi(2));
                }
            }
            sum
        };
        // the constraint's gradient at rest, to scale the relaxation
        let grad_rest = {
            let s = self.spacing;
            let (mut gi, mut sum) = ([0.0, 0.0], 0.0);
            for i in -3i32..=3 {
                for j in -3i32..=3 {
                    if i == 0 && j == 0 {
                        continue;
                    }
                    let g = grad([f64::from(i) * s, f64::from(j) * s]);
                    let g = [g[0] / rho0, g[1] / rho0];
                    gi = [gi[0] + g[0], gi[1] + g[1]];
                    sum += g[0] * g[0] + g[1] * g[1];
                }
            }
            sum + gi[0] * gi[0] + gi[1] * gi[1]
        };
        let old = self.pos.clone();
        let mut pred: Vec<P2> = (0..n)
            .map(|i| {
                self.vel[i][1] += self.gravity * dt;
                [self.pos[i][0] + self.vel[i][0] * dt, self.pos[i][1] + self.vel[i][1] * dt]
            })
            .collect();
        let nb = self.neighbours(&pred);
        let collide = |p: &mut P2, from: P2, s: &Fluid| {
            let m = s.spacing * 0.5;
            p[0] = p[0].clamp(s.left + m, s.right - m);
            if p[1] > s.floor - m {
                p[1] = s.floor - m;
            }
            // the shelf holds what was above it
            if let Some((x0, x1, y)) = s.shelf
                && (x0..=x1).contains(&p[0])
                && from[1] <= y - m + 1e-6
                && p[1] > y - m
            {
                p[1] = y - m;
            }
        };
        for i in 0..n {
            collide(&mut pred[i], old[i], self);
        }
        let eps = 0.35 * grad_rest;
        let dq = 0.2 * h;
        let wdq = w(dq * dq);
        for _ in 0..3 {
            let lambda: Vec<f64> = (0..n)
                .map(|i| {
                    let mut rho = w(0.0);
                    let mut gi = [0.0, 0.0];
                    let mut sum_g2 = 0.0;
                    for &j in &nb[i] {
                        let d = [pred[i][0] - pred[j][0], pred[i][1] - pred[j][1]];
                        rho += w(d[0] * d[0] + d[1] * d[1]);
                        let g = grad(d);
                        let g = [g[0] / rho0, g[1] / rho0];
                        gi = [gi[0] + g[0], gi[1] + g[1]];
                        sum_g2 += g[0] * g[0] + g[1] * g[1];
                    }
                    sum_g2 += gi[0] * gi[0] + gi[1] * gi[1];
                    // push apart where compressed; pull together a little where thinned (cohesion, the
                    // look of surface tension: drops and rounded edges instead of a monolayer)
                    let c = (rho / rho0 - 1.0).max(-0.05);
                    -c / (sum_g2 + eps)
                })
                .collect();
            let delta: Vec<P2> = (0..n)
                .map(|i| {
                    let mut d = [0.0, 0.0];
                    for &j in &nb[i] {
                        let r = [pred[i][0] - pred[j][0], pred[i][1] - pred[j][1]];
                        // artificial pressure (tensile instability: no clumps at the surface)
                        let s_corr = if wdq > 0.0 { -0.001 * (w(r[0] * r[0] + r[1] * r[1]) / wdq).powi(4) } else { 0.0 };
                        let g = grad(r);
                        let k = (lambda[i] + lambda[j] + s_corr) / rho0;
                        d = [d[0] + k * g[0], d[1] + k * g[1]];
                    }
                    // never more than a third of the spacing per iteration
                    let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
                    let cap = self.spacing / 3.0;
                    if l > cap { [d[0] * cap / l, d[1] * cap / l] } else { d }
                })
                .collect();
            for i in 0..n {
                pred[i] = [pred[i][0] + delta[i][0], pred[i][1] + delta[i][1]];
                collide(&mut pred[i], old[i], self);
            }
        }
        let mut vel: Vec<P2> = (0..n).map(|i| [(pred[i][0] - old[i][0]) / dt, (pred[i][1] - old[i][1]) / dt]).collect();
        // vorticity confinement and XSPH viscosity
        let omega: Vec<f64> = (0..n)
            .map(|i| {
                nb[i].iter().fold(0.0, |acc, &j| {
                    let v = [vel[j][0] - vel[i][0], vel[j][1] - vel[i][1]];
                    let g = grad([pred[i][0] - pred[j][0], pred[i][1] - pred[j][1]]);
                    acc + (v[0] * g[1] - v[1] * g[0])
                })
            })
            .collect();
        let mut out = vel.clone();
        for i in 0..n {
            let (mut eta, mut visc) = ([0.0, 0.0], [0.0, 0.0]);
            for &j in &nb[i] {
                let r = [pred[i][0] - pred[j][0], pred[i][1] - pred[j][1]];
                let g = grad(r);
                eta = [eta[0] + omega[j].abs() * g[0], eta[1] + omega[j].abs() * g[1]];
                let k = w(r[0] * r[0] + r[1] * r[1]) / rho0;
                visc = [visc[0] + k * (vel[j][0] - vel[i][0]), visc[1] + k * (vel[j][1] - vel[i][1])];
            }
            let l = (eta[0] * eta[0] + eta[1] * eta[1]).sqrt();
            let f = if l > 1e-9 { [eta[1] / l * omega[i], -eta[0] / l * omega[i]] } else { [0.0, 0.0] };
            out[i] = [vel[i][0] + 0.06 * visc[0] + 0.0004 * f[0] * dt, vel[i][1] + 0.06 * visc[1] + 0.0004 * f[1] * dt];
        }
        vel = out;
        for v in &mut vel {
            // a speed limit keeps a bad step from exploding
            let s = (v[0] * v[0] + v[1] * v[1]).sqrt();
            let max = 0.6 * self.spacing / dt.max(1e-6);
            if s > max {
                *v = [v[0] * max / s, v[1] * max / s];
            }
        }
        self.pos = pred;
        self.vel = vel;
    }
}

/// One shape of the drawn water: contours (filled even-odd), colour and opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterShape {
    pub contours: Vec<Vec<P2>>,
    pub rgb: [f64; 3],
    pub alpha: f64,
}

/// The water drawn as shapes, back to front: its body as nested levels of the smoothed density
/// (thin water clear, thick water deeper in `tint`), then highlights where the surface's normal
/// catches a light, and a bright rim along the edge (Fresnel).
pub fn water(fluid: &Fluid, tint: [f64; 3], lighting: &Lighting) -> Vec<WaterShape> {
    let n = fluid.pos.len();
    if n == 0 {
        return vec![];
    }
    let cell = fluid.spacing * 0.6;
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &fluid.pos {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    let pad = 3.0 * fluid.spacing;
    let (x0, y0) = (x0 - pad, y0 - pad);
    let (nx, ny) = ((((x1 + pad - x0) / cell).ceil() as usize + 1).min(900), (((y1 + pad - y0) / cell).ceil() as usize + 1).min(900));
    // a smooth density field: each particle a soft disc
    let mut f = vec![0.0f64; nx * ny];
    let r = 2.6 * fluid.spacing;
    let rc = (r / cell).ceil() as i64;
    for p in &fluid.pos {
        let (ci, cj) = (((p[0] - x0) / cell).round() as i64, ((p[1] - y0) / cell).round() as i64);
        for dj in -rc..=rc {
            for di in -rc..=rc {
                let (i, j) = (ci + di, cj + dj);
                if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 {
                    continue;
                }
                let (gx, gy) = (x0 + i as f64 * cell, y0 + j as f64 * cell);
                let q = ((gx - p[0]).powi(2) + (gy - p[1]).powi(2)) / (r * r);
                if q < 1.0 {
                    f[j as usize * nx + i as usize] += (1.0 - q).powi(3);
                }
            }
        }
    }
    // in units of water at rest: a particle in a full grid of `spacing`
    let rest = {
        let mut s = 0.0;
        for i in -4i32..=4 {
            for j in -4i32..=4 {
                let q = ((f64::from(i) * fluid.spacing).powi(2) + (f64::from(j) * fluid.spacing).powi(2)) / (r * r);
                if q < 1.0 {
                    s += (1.0 - q).powi(3);
                }
            }
        }
        s.max(1e-9)
    };
    for v in &mut f {
        *v /= rest;
    }
    let at = |i: usize, j: usize| f[j.min(ny - 1) * nx + i.min(nx - 1)];
    let mut shapes = vec![];
    let lighten = |t: f64| [0usize, 1, 2].map(|k| tint[k] + (1.0 - tint[k]) * t);
    // the body: nested levels of thickness, thin water clear and pale, thick water deeper
    for (iso, alpha, light) in [(0.42, 0.24, 0.55), (0.66, 0.22, 0.28), (0.86, 0.2, 0.1)] {
        let contours = marching_squares(&f, nx, ny, iso, x0, y0, cell);
        if !contours.is_empty() {
            shapes.push(WaterShape { contours, rgb: lighten(light), alpha });
        }
    }
    // the rim: where the surface turns away from the eye it reflects most (Fresnel), a bright band
    // between the outer edge and a little inside it
    let (outer, inner) = (marching_squares(&f, nx, ny, 0.42, x0, y0, cell), marching_squares(&f, nx, ny, 0.6, x0, y0, cell));
    if !outer.is_empty() {
        shapes.push(WaterShape { contours: outer.into_iter().chain(inner).collect(), rgb: lighten(0.85), alpha: 0.32 });
    }
    // highlights: where the surface's normal (from the field's slope, read as a height) mirrors a
    // light into the eye
    let view: V3 = [0.0, 0.0, 1.0];
    for l in &lighting.lights {
        let Some(dir) = unit(l.dir) else { continue };
        let half = unit([dir[0] + view[0], dir[1] + view[1], dir[2] + view[2]]).unwrap_or(view);
        let mut spec = vec![0.0f64; nx * ny];
        for j in 1..ny.saturating_sub(1) {
            for i in 1..nx.saturating_sub(1) {
                if at(i, j) < 0.4 {
                    continue;
                }
                let gx = (at(i + 1, j) - at(i - 1, j)) / 2.0;
                let gy = (at(i, j + 1) - at(i, j - 1)) / 2.0;
                let Some(nrm) = unit([-gx * 5.0, -gy * 5.0, 1.0]) else { continue };
                spec[j * nx + i] = dot(nrm, half).max(0.0).powf(40.0) * l.highlight.clamp(0.0, 1.0).max(0.6);
            }
        }
        for (iso, alpha) in [(0.25, 0.35), (0.6, 0.85)] {
            let c = marching_squares(&spec, nx, ny, iso, x0, y0, cell);
            if !c.is_empty() {
                shapes.push(WaterShape { contours: c, rgb: [1.0, 1.0, 1.0], alpha });
            }
        }
    }
    shapes
}

/// Closed contours of `field` at `iso` (marching squares, joined into loops; the grid's border
/// counts as below the level so every loop closes).
/// A grid edge: (i, j, 0) runs from (i, j) to (i + 1, j), (i, j, 1) from (i, j) to (i, j + 1).
type Edge = (i64, i64, u8);

fn marching_squares(field: &[f64], nx: usize, ny: usize, iso: f64, x0: f64, y0: f64, cell: f64) -> Vec<Vec<P2>> {
    use std::collections::HashMap;
    let v = |i: i64, j: i64| -> f64 { if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 { 0.0 } else { field[j as usize * nx + i as usize] } };
    // edges keyed by their grid edge: horizontal (i, j, 0) between (i,j)-(i+1,j), vertical (i, j, 1)
    let point = |e: Edge| -> P2 {
        let (i, j, d) = e;
        let (a, b) = if d == 0 { (v(i, j), v(i + 1, j)) } else { (v(i, j), v(i, j + 1)) };
        let t = if (b - a).abs() > 1e-12 { ((iso - a) / (b - a)).clamp(0.0, 1.0) } else { 0.5 };
        if d == 0 { [x0 + (i as f64 + t) * cell, y0 + j as f64 * cell] } else { [x0 + i as f64 * cell, y0 + (j as f64 + t) * cell] }
    };
    let mut next: HashMap<Edge, Edge> = HashMap::new();
    for j in -1..ny as i64 {
        for i in -1..nx as i64 {
            let c = [v(i, j) >= iso, v(i + 1, j) >= iso, v(i + 1, j + 1) >= iso, v(i, j + 1) >= iso];
            let idx = usize::from(c[0]) | usize::from(c[1]) << 1 | usize::from(c[2]) << 2 | usize::from(c[3]) << 3;
            let (top, right, bottom, left) = ((i, j, 0u8), (i + 1, j, 1u8), (i, j + 1, 0u8), (i, j, 1u8));
            // segments oriented with the inside on the left
            let segs: &[(Edge, Edge)] = match idx {
                1 => &[(left, top)],
                2 => &[(top, right)],
                3 => &[(left, right)],
                4 => &[(right, bottom)],
                5 => &[(left, top), (right, bottom)],
                6 => &[(top, bottom)],
                7 => &[(left, bottom)],
                8 => &[(bottom, left)],
                9 => &[(bottom, top)],
                10 => &[(top, right), (bottom, left)],
                11 => &[(bottom, right)],
                12 => &[(right, left)],
                13 => &[(right, top)],
                14 => &[(top, left)],
                _ => &[],
            };
            for &(a, b) in segs {
                next.insert(a, b);
            }
        }
    }
    let mut loops = vec![];
    while let Some((&start, _)) = next.iter().next() {
        let mut ring = vec![];
        let mut e = start;
        while let Some(n) = next.remove(&e) {
            ring.push(point(e));
            e = n;
            if ring.len() > 200_000 {
                break;
            }
        }
        if ring.len() >= 3 {
            loops.push(ring);
        }
    }
    loops
}
