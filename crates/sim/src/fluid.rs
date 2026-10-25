//! Water: a 2D liquid simulated with Position Based Fluids (Macklin & Müller, 2013) and drawn as
//! shaded vector shapes.
//!
//! - [`Fluid::from_region`] fills closed contours with particles on a jittered grid.
//! - [`Fluid::step`] advances it: gravity, a predicted position, a few iterations of the density
//!   constraint (incompressibility, with an artificial pressure term against clumping), collisions
//!   with a floor and two walls, then velocities from the moved positions, XSPH viscosity and
//!   vorticity confinement (the swirls numerical damping would smear away).
//! - Each particle carries its dye ([`Fluid::dye`]): how strongly it absorbs red, green and blue. The
//!   flow carries it along and where waters of different colours touch it diffuses between neighbours,
//!   so colours stream, swirl and blend where they meet. Mixing averages absorption, as with real dyed
//!   water (yellow and blue make green), not the colours themselves.
//! - [`water`] contours the particles' smoothed density into nested shapes and shades them like water:
//!   a thin film is clear, thicker water deepens to the local dye's colour; normals from the field's
//!   gradient give Fresnel reflections and sharp highlights from the lights.
//!
//! Units are points and seconds, y down. Everything is deterministic (no randomness beyond a fixed
//! hash for the initial jitter).

use crate::{P2, V3, dot, unit};

/// A light shining on the water's surface: its direction (towards the light) and how strong its
/// highlight is (0–1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceLight {
    pub dir: V3,
    pub highlight: f64,
}

/// At most this many particles (untrusted sizes are capped).
pub const MAX_PARTICLES: usize = 40_000;

/// The colour of water nobody dyed: clear with a faint blue.
pub const CLEAR: [f64; 3] = [0.75, 0.88, 0.96];

/// The dye that makes water `rgb` (0–1 per channel): how much of red, green and blue a unit of it
/// absorbs (optical density, −ln of the light it lets through). Very dark colours are capped.
pub fn dye(rgb: [f64; 3]) -> [f64; 3] {
    rgb.map(|c| -(if c.is_finite() { c } else { 1.0 }).clamp(0.03, 1.0).ln())
}

/// The colour a unit of water with dye `d` shows: the light it lets through.
pub fn dye_colour(d: [f64; 3]) -> [f64; 3] {
    d.map(|v| (-(if v.is_finite() { v } else { 0.0 }).max(0.0)).exp())
}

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
    /// A closed outline the water stays inside (a rounded panel): particles that leave it are put back
    /// just inside its nearest edge, so the water runs along curved walls and corners.
    pub container: Option<Vec<P2>>,
    pub gravity: f64,
    pub time: f64,
    /// Each particle's dye (see [`dye`]); particles past its end are [`CLEAR`].
    pub dye: Vec<[f64; 3]>,
    /// How fast dye spreads where colours touch (per second; 0: colours only move with the water, never
    /// blend).
    pub mixing: f64,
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

/// Put `p` back inside the closed outline `c`, `margin` in from its nearest edge, if it has left it or
/// come closer than `margin` to an edge.
fn contain(p: &mut P2, c: &[P2], margin: f64) {
    let n = c.len();
    let (mut best, mut q, mut normal) = (f64::INFINITY, *p, [0.0, 0.0]);
    for i in 0..n {
        let (a, b) = (c[i], c[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        if l2 <= 0.0 {
            continue;
        }
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
        let r = [a[0] + t * dx, a[1] + t * dy];
        let d = (p[0] - r[0]).powi(2) + (p[1] - r[1]).powi(2);
        if d < best {
            let l = l2.sqrt();
            (best, q, normal) = (d, r, [-dy / l, dx / l]);
        }
    }
    let outside = !inside(*p, c);
    if !outside && best >= margin * margin {
        return;
    }
    // the edge's normal pointing into the outline
    let mid = [q[0] + normal[0] * 1e-3, q[1] + normal[1] * 1e-3];
    let into = if inside(mid, c) { normal } else { [-normal[0], -normal[1]] };
    *p = [q[0] + into[0] * margin, q[1] + into[1] * margin];
}

impl Fluid {
    /// Water filling `contours` (even-odd: holes stay empty), particles `spacing` apart, between
    /// walls `left`/`right` above `floor`. The spacing grows if the region would need more than
    /// [`MAX_PARTICLES`].
    pub fn from_region(contours: &[Vec<P2>], spacing: f64, left: f64, right: f64, floor: f64) -> Self {
        let pts: Vec<P2> = contours.iter().flatten().copied().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        let mut fluid = Fluid {
            pos: vec![],
            vel: vec![],
            spacing: spacing.max(0.5),
            left,
            right,
            floor,
            shelf: None,
            container: None,
            gravity: 900.0,
            time: 0.0,
            dye: vec![],
            mixing: 1.0,
        };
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
        fluid.tint(CLEAR);
        fluid
    }

    /// All the water dyed `rgb`.
    pub fn tint(&mut self, rgb: [f64; 3]) {
        self.dye = vec![dye(rgb); self.pos.len()];
    }

    fn dye_at(&self, i: usize) -> [f64; 3] {
        self.dye.get(i).copied().unwrap_or_else(|| dye(CLEAR))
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
        // substeps of at most 1/240 s however long the step (fewer would under-resolve the fall and the
        // pressure); a minute at most per call
        let dt = dt.min(60.0);
        let n = (dt * 240.0).ceil().max(1.0) as usize;
        for _ in 0..n {
            self.substep(dt / n as f64);
        }
        self.time += dt;
    }

    /// Advance to `time` seconds on a fixed clock of 1/240 s substeps (the time rounded down to one):
    /// the water at a moment is the same however it got there, a frame at a time or in one jump. At
    /// most a minute per call.
    pub fn advance_to(&mut self, time: f64) {
        if !time.is_finite() {
            return;
        }
        let mut tick = (self.time * 240.0).round() as i64;
        let target = ((time.min(self.time + 60.0) * 240.0) + 1e-6).floor() as i64;
        while tick < target {
            self.substep(1.0 / 240.0);
            tick += 1;
        }
        // (a division, so whole seconds come out exact: 720 / 240 is 3, 720 × (1/240) is not)
        self.time = self.time.max(tick as f64 / 240.0);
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
            if let Some(c) = s.container.as_deref()
                && c.len() >= 3
            {
                contain(p, c, m);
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
        // dye: each particle's relaxes towards its neighbours' (diffusion, so colours blend only where they
        // touch; the flow's stirring spreads them further). Exchanged pairwise and symmetrically, so no dye
        // is made or lost.
        // (water of one colour has nothing to blend)
        let one_colour = self.dye.len() == n && self.dye.iter().all(|d| *d == self.dye[0]);
        if self.mixing > 0.0 && self.mixing.is_finite() && !one_colour {
            let old_dye: Vec<[f64; 3]> = (0..n).map(|i| self.dye_at(i)).collect();
            let rate = (self.mixing * dt).min(0.5);
            self.dye = (0..n)
                .map(|i| {
                    let mut d = old_dye[i];
                    for &j in &nb[i] {
                        let r = [pred[i][0] - pred[j][0], pred[i][1] - pred[j][1]];
                        let k = rate * w(r[0] * r[0] + r[1] * r[1]) / rho0;
                        for c in 0..3 {
                            d[c] += k * (old_dye[j][c] - old_dye[i][c]);
                        }
                    }
                    d
                })
                .collect();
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

/// The water drawn as shapes, back to front. The particles' smoothed density is read as the
/// water's thickness and as a height field for its surface normal; each point of the surface gets
/// a colour from light passing through (Beer–Lambert: thin water nearly clear, thick water deep in
/// the colour of the dye there), the surroundings it reflects (Fresnel: more at grazing angles) and
/// the lights' sharp highlights. The surface is split into regions of like colour (one for water of
/// one colour) and each region's shading drawn as stacked tonal bands (each band one flat colour, so
/// the result stays plain vector shapes), then foam: white droplets where the water moves fast or
/// breaks into spray.
pub fn water(fluid: &Fluid, lights: &[SurfaceLight]) -> Vec<WaterShape> {
    let n = fluid.pos.len();
    if n == 0 {
        return vec![];
    }
    let cell = fluid.spacing * 0.7;
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &fluid.pos {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    let pad = 3.0 * fluid.spacing;
    let (x0, y0) = (x0 - pad, y0 - pad);
    let (nx, ny) = ((((x1 + pad - x0) / cell).ceil() as usize + 1).min(1600), (((y1 + pad - y0) / cell).ceil() as usize + 1).min(1600));
    let mut f = vec![0.0f64; nx * ny];
    // the dye at each cell: the particles' dye, weighted like the density (water of one colour: that dye
    // everywhere, nothing to blend)
    let one = fluid
        .dye
        .first()
        .copied()
        .filter(|d0| fluid.dye.len() == n && fluid.dye.iter().all(|d| d == d0))
        .or_else(|| fluid.dye.is_empty().then(|| dye(CLEAR)));
    let mut dyes = if one.is_some() { vec![] } else { vec![[0.0f64; 3]; nx * ny] };
    let r = 2.4 * fluid.spacing;
    let rc = (r / cell).ceil() as i64;
    for (k, p) in fluid.pos.iter().enumerate() {
        let d = fluid.dye_at(k);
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
                    let (cell, wt) = (j as usize * nx + i as usize, (1.0 - q).powi(3));
                    f[cell] += wt;
                    if let Some(sum) = dyes.get_mut(cell) {
                        for c in 0..3 {
                            sum[c] += wt * d[c];
                        }
                    }
                }
            }
        }
    }
    // in units of water at rest
    let rest = {
        let mut s = 0.0;
        for i in -5i32..=5 {
            for j in -5i32..=5 {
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
    // the dye at a cell (its weighted sum over the weights, which are now in units of water at rest)
    let cell_dye = |k: usize| match one {
        Some(d) => d,
        None if f[k] > 1e-12 => dyes[k].map(|v| v / (f[k] * rest)),
        None => dye(CLEAR),
    };
    // a smooth surface: the field blurred (three box passes ≈ a Gaussian) for the normals, as fluid
    // renderers smooth their depth; the edge itself stays where the raw field puts it
    let mut smooth = f.clone();
    let rad = ((fluid.spacing * 2.2) / cell).round().max(1.0) as usize;
    for _ in 0..3 {
        let src = smooth.clone();
        for j in 0..ny {
            let row = &src[j * nx..(j + 1) * nx];
            let mut acc: f64 = row.iter().take(rad + 1).sum();
            for i in 0..nx {
                let lo = i.saturating_sub(rad);
                let hi = (i + rad).min(nx - 1);
                smooth[j * nx + i] = acc / (hi - lo + 1) as f64;
                if i + rad + 1 < nx {
                    acc += row[i + rad + 1];
                }
                if i >= rad {
                    acc -= row[i - rad];
                }
            }
        }
        let src = smooth.clone();
        for i in 0..nx {
            let mut acc = 0.0;
            for j in 0..(rad + 1).min(ny) {
                acc += src[j * nx + i];
            }
            for j in 0..ny {
                let lo = j.saturating_sub(rad);
                let hi = (j + rad).min(ny - 1);
                smooth[j * nx + i] = acc / (hi - lo + 1) as f64;
                if j + rad + 1 < ny {
                    acc += src[(j + rad + 1) * nx + i];
                }
                if j >= rad {
                    acc -= src[(j - rad) * nx + i];
                }
            }
        }
    }
    let at = |i: usize, j: usize| f[j.min(ny - 1) * nx + i.min(nx - 1)];
    let sm = |i: usize, j: usize| smooth[j.min(ny - 1) * nx + i.min(nx - 1)];
    const EDGE: f64 = 0.42;
    // the shading at each cell inside the water: brightness 0..1 and opacity
    let view: V3 = [0.0, 0.0, 1.0];
    let lights: Vec<(V3, V3, f64)> = lights
        .iter()
        .filter_map(|l| {
            let d = unit(l.dir)?;
            Some((d, unit([d[0] + view[0], d[1] + view[1], d[2] + view[2]]).unwrap_or(view), l.highlight.clamp(0.0, 1.0).max(0.7)))
        })
        .collect();
    let mut lum = vec![-1.0f64; nx * ny];
    let mut col = vec![[0.0f64; 4]; nx * ny];
    for j in 1..ny.saturating_sub(1) {
        for i in 1..nx.saturating_sub(1) {
            let t = at(i, j);
            if t < EDGE {
                continue;
            }
            // the surface as a height field: thicker water stands higher, its edges slope away
            let gx = (sm(i + 1, j) - sm(i - 1, j)) / (2.0 * cell);
            let gy = (sm(i, j + 1) - sm(i, j - 1)) / (2.0 * cell);
            let k = 9.0 * fluid.spacing;
            let nrm = unit([-gx * k, -gy * k, 1.0]).unwrap_or(view);
            let ndv = dot(nrm, view).clamp(0.0, 1.0);
            let fres = 0.02 + 0.98 * (1.0 - ndv).powi(5);
            // reflected surroundings: slopes facing up mirror a bright sky, the others the darker room
            let sky = (0.35 - 1.6 * nrm[1] + 0.4 * nrm[0].abs()).clamp(0.12, 1.0);
            let mut spec = 0.0;
            for (_, h, s) in &lights {
                spec += s * dot(nrm, *h).max(0.0).powf(140.0) + 0.25 * s * dot(nrm, *h).max(0.0).powf(18.0);
            }
            // light through the water (Beer–Lambert, per channel): the deeper the water and the stronger its
            // dye, the less of each colour comes through; clear water stays nearly clear, dyed water shows
            // its colour, deeper where it pools
            let depth = 1.6 * (sm(i, j) - EDGE).max(0.0) + 0.25;
            let d = cell_dye(j * nx + i);
            let body = [0usize, 1, 2].map(|c| 0.9 * (-(d[c] * depth)).exp());
            // how much of the light the water took out
            let absorb = (1.0 - (body[0] + body[1] + body[2]) / 2.7).clamp(0.0, 1.0);
            let c = [0usize, 1, 2].map(|c| (body[c] * (1.0 - fres) + sky * fres + spec).clamp(0.0, 1.0));
            // clear water: little of the body shows, the reflections and highlights carry it
            let alpha = (0.07 + 0.55 * absorb + 0.85 * fres * sky + 1.2 * spec).clamp(0.0, 0.95);
            lum[j * nx + i] = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
            col[j * nx + i] = [c[0], c[1], c[2], alpha];
        }
    }
    let mut shapes = vec![];
    // regions of like colour (water of one colour is one region), each banded on its own so colours
    // don't average across the surface
    let region: Vec<Option<usize>> = if one.is_some() {
        lum.iter().map(|v| (*v >= 0.0).then_some(0)).collect()
    } else {
        // the colour of a unit of water at each cell
        regions(&lum, &(0..nx * ny).map(|k| dye_colour(cell_dye(k))).collect::<Vec<_>>())
    };
    let count = region.iter().filter_map(|r| *r).max().map_or(0, |m| m + 1);
    let bands = if count <= 1 { 14 } else { (14 / count).max(6) };
    let wet = soften(&lum.iter().map(|v| if *v >= 0.0 { 1.0 } else { 0.0 }).collect::<Vec<_>>(), nx, ny);
    for g in 0..count {
        // the region's base: inside the water's outline, where this colour has most of the water nearby (its
        // share; the regions' shares add up to one, so they tile the water without gaps or overlaps)
        let base: Vec<f64> = if count == 1 {
            wet.clone()
        } else {
            let share = soften(&region.iter().map(|r| if *r == Some(g) { 1.0 } else { 0.0 }).collect::<Vec<_>>(), nx, ny);
            wet.iter().zip(&share).map(|(w, s)| if *w > 1e-9 { w.min(s / w) } else { 0.0 }).collect()
        };
        let mine = |k: usize| region[k] == Some(g);
        let (lo, hi) = (0..lum.len()).filter(|k| mine(*k)).fold((f64::MAX, f64::MIN), |(a, b), k| (a.min(lum[k]), b.max(lum[k])));
        if lo > hi {
            continue;
        }
        // stacked tonal bands: band k covers every cell of the region at least as bright as its level, in
        // the mean colour of the cells in [level, next level)
        for k in 0..bands {
            let level = lo + (hi - lo) * k as f64 / bands as f64;
            let next = lo + (hi - lo) * (k + 1) as f64 / bands as f64;
            let (mut sum, mut cnt) = ([0.0; 4], 0.0);
            for q in (0..lum.len()).filter(|q| mine(*q)) {
                let v = lum[q];
                if v >= level && (v < next || k == bands - 1) {
                    for c in 0..4 {
                        sum[c] += col[q][c];
                    }
                    cnt += 1.0;
                }
            }
            if cnt == 0.0 {
                continue;
            }
            let contours = if k == 0 {
                marching_squares(&base, nx, ny, 0.5, x0, y0, cell)
            } else {
                let field: Vec<f64> = (0..lum.len()).map(|q| if mine(q) && lum[q] >= level { 1.0 } else { 0.0 }).collect();
                marching_squares(&field, nx, ny, 0.5, x0, y0, cell)
            };
            if contours.is_empty() {
                continue;
            }
            // each band paints over the ones below: its own opacity, relative to what is beneath
            let a = (sum[3] / cnt).clamp(0.0, 1.0);
            shapes.push(WaterShape {
                contours,
                rgb: [sum[0] / cnt, sum[1] / cnt, sum[2] / cnt],
                alpha: if k == 0 { a } else { (a * 0.55).min(0.85) },
            });
        }
    }
    // foam and spray: fast or lonely particles as small white droplets
    let mut drops = vec![];
    for (i, p) in fluid.pos.iter().enumerate() {
        let v = fluid.vel.get(i).copied().unwrap_or([0.0, 0.0]);
        let speed = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let (ci, cj) = (((p[0] - x0) / cell).round() as usize, ((p[1] - y0) / cell).round() as usize);
        let thin = at(ci, cj) < 0.7;
        if (thin && speed > 120.0) || speed > 520.0 {
            let rr = fluid.spacing * if thin { 0.55 } else { 0.4 };
            drops.push(
                (0..8)
                    .map(|k| {
                        let t = k as f64 / 8.0 * std::f64::consts::TAU;
                        [p[0] + rr * t.cos(), p[1] + rr * t.sin()]
                    })
                    .collect::<Vec<P2>>(),
            );
        }
    }
    if !drops.is_empty() {
        shapes.push(WaterShape { contours: drops, rgb: [0.97, 0.99, 1.0], alpha: 0.7 });
    }
    shapes
}

/// `field` (`nx` × `ny`) blurred with a 3 × 3 binomial filter, so an on/off field contours into smooth
/// curves instead of cell steps. Linear: fields that add up to one still do, so neighbouring regions
/// keep meeting on one line.
fn soften(field: &[f64], nx: usize, ny: usize) -> Vec<f64> {
    let mut across = vec![0.0; field.len()];
    for (src, dst) in field.chunks_exact(nx).zip(across.chunks_exact_mut(nx)) {
        for i in 0..nx {
            let left = if i > 0 { src[i - 1] } else { 0.0 };
            let right = if i + 1 < nx { src[i + 1] } else { 0.0 };
            dst[i] = 0.25 * left + 0.5 * src[i] + 0.25 * right;
        }
    }
    let mut out = vec![0.0; field.len()];
    for j in 0..ny {
        let row = j * nx;
        for i in 0..nx {
            let up = if j > 0 { across[row - nx + i] } else { 0.0 };
            let down = if j + 1 < ny { across[row + nx + i] } else { 0.0 };
            out[row + i] = 0.25 * up + 0.5 * across[row + i] + 0.25 * down;
        }
    }
    out
}

/// The water's cells (those with `lum` ≥ 0) grouped by colour: at most eight groups of like `tints`
/// (farthest-point seeds, then a few rounds of k-means), `None` for cells without water. Water of one
/// colour, or of colours closer than a just visible step, is one group.
fn regions(lum: &[f64], tints: &[[f64; 3]]) -> Vec<Option<usize>> {
    const MAX: usize = 8;
    const STEP: f64 = 0.06;
    let wet: Vec<usize> = (0..lum.len()).filter(|k| lum[*k] >= 0.0).collect();
    let mut out = vec![None; lum.len()];
    if wet.is_empty() {
        return out;
    }
    let dist = |a: [f64; 3], b: [f64; 3]| (0..3).map(|c| (a[c] - b[c]).powi(2)).sum::<f64>().sqrt();
    // a sample is enough to place the seeds
    let stride = (wet.len() / 4000).max(1);
    let sample: Vec<[f64; 3]> = wet.iter().step_by(stride).map(|k| tints[*k]).collect();
    let mean = sample.iter().fold([0.0; 3], |m, t| [m[0] + t[0], m[1] + t[1], m[2] + t[2]]).map(|v| v / sample.len() as f64);
    let mut centres = vec![mean];
    while centres.len() < MAX {
        let far = sample
            .iter()
            .map(|t| (centres.iter().map(|c| dist(*t, *c)).fold(f64::MAX, f64::min), *t))
            .fold((0.0, mean), |a, b| if b.0 > a.0 { b } else { a });
        if far.0 < STEP {
            break;
        }
        centres.push(far.1);
    }
    let nearest = |t: [f64; 3], cs: &[[f64; 3]]| (0..cs.len()).min_by(|a, b| dist(t, cs[*a]).total_cmp(&dist(t, cs[*b]))).unwrap_or(0);
    for _ in 0..4 {
        let mut acc = vec![([0.0; 3], 0.0); centres.len()];
        for t in &sample {
            let g = nearest(*t, &centres);
            let (sum, count) = &mut acc[g];
            *sum = [sum[0] + t[0], sum[1] + t[1], sum[2] + t[2]];
            *count += 1.0;
        }
        for (g, (s, n)) in acc.iter().enumerate() {
            if *n > 0.0 {
                centres[g] = s.map(|v| v / n);
            }
        }
    }
    // numbered in order of use, without gaps
    let mut used = vec![None; centres.len()];
    let mut next = 0;
    for k in wet {
        let g = nearest(tints[k], &centres);
        let id = *used[g].get_or_insert_with(|| {
            next += 1;
            next - 1
        });
        out[k] = Some(id);
    }
    out
}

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
        // the traced outline has a point on every cell edge it crosses: straight runs need far fewer (less to
        // keep and to draw, the same shape to within a fifth of a cell)
        let ring = simplify_ring(&ring, 0.2 * cell);
        if ring.len() >= 3 {
            loops.push(ring);
        }
    }
    loops
}

/// The closed polyline `ring` with the points that lie within `tol` of the line through their neighbours
/// left out (Douglas–Peucker, split at the two points farthest apart).
fn simplify_ring(ring: &[P2], tol: f64) -> Vec<P2> {
    let n = ring.len();
    if n < 8 {
        return ring.to_vec();
    }
    // the point farthest from the first: the ring splits into two open runs between them
    let d2 = |a: P2, b: P2| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let far = (1..n).max_by(|i, j| d2(ring[0], ring[*i]).total_cmp(&d2(ring[0], ring[*j]))).unwrap_or(n / 2);
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let mut stack = vec![(0, far), (far, n)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (p, q) = (ring[a], ring[b % n]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len = (dx * dx + dy * dy).sqrt();
        let (mut worst, mut at) = (0.0, a);
        for (i, r) in ring.iter().enumerate().take(b).skip(a + 1) {
            let d = if len > 1e-12 { ((r[0] - p[0]) * dy - (r[1] - p[1]) * dx).abs() / len } else { d2(*r, p).sqrt() };
            if d > worst {
                (worst, at) = (d, i);
            }
        }
        if worst > tol {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    ring.iter().zip(&keep).filter(|(_, k)| **k).map(|(r, _)| *r).collect()
}
