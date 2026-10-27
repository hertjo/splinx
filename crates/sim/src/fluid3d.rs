//! A 3D liquid: position-based fluids (Macklin and Müller, "Position Based Fluids", 2013). Particles carry the
//! water; each step predicts where they go under gravity, then moves them a few times so the density round each
//! comes back to the water's rest density (the water neither squashes nor spreads), keeps them out of the solids
//! they would pass into, and smooths their velocities a little (XSPH viscosity). Stable at large steps and cheap
//! enough for a pour into a glass on the canvas.
//!
//! Units are points and seconds, y down (as the page), z towards the viewer. Time advances in fixed ticks of
//! 1/240 s, so the same time gives the same water whatever was asked before (deterministic).

use std::collections::HashMap;

use crate::V3;

/// Something the water can't pass into: given a particle's move, where it hits a surface first (and the surface's
/// normal there, facing the side the particle came from), if it does.
pub trait Collider {
    fn sweep(&self, from: V3, to: V3) -> Option<(V3, V3)>;
}

/// No solids at all.
pub struct Nothing;

impl Collider for Nothing {
    fn sweep(&self, _: V3, _: V3) -> Option<(V3, V3)> {
        None
    }
}

/// Where new water comes from: a round nozzle at `at` aiming along `dir`, `radius` wide, sending water at `speed`
/// (points per second) from `start` to `stop` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pour {
    pub at: V3,
    pub dir: V3,
    pub radius: f64,
    pub speed: f64,
    pub start: f64,
    pub stop: f64,
}

/// The time step (s).
pub const TICK: f64 = 1.0 / 240.0;
/// How much each particle's velocity leans towards its neighbours' each step (XSPH viscosity).
const VISCOSITY: f64 = 0.12;
/// Density corrections per step.
const ITERATIONS: usize = 8;
/// At most this many particles (a pour stops adding when it is reached).
pub const MAX_PARTICLES: usize = 40_000;

/// A liquid in 3D.
#[derive(Clone, Debug)]
pub struct Liquid {
    pub pos: Vec<V3>,
    vel: Vec<V3>,
    /// The particles' spacing at rest (points); the kernel reaches twice as far.
    pub spacing: f64,
    gravity: V3,
    pour: Pour,
    /// Ticks simulated so far, and the water the pour still owes (fractional particles).
    pub ticks: u64,
    owed: f64,
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| scale(a, 1.0 / l))
}

impl Liquid {
    /// An empty liquid that `pour` fills, its particles `spacing` points apart, falling with `gravity` (points per
    /// second squared, y down: 700 is the page's usual).
    pub fn new(pour: Pour, spacing: f64, gravity: f64) -> Liquid {
        let spacing = if spacing.is_finite() { spacing.clamp(0.5, 50.0) } else { 4.0 };
        Liquid { pos: vec![], vel: vec![], spacing, gravity: [0.0, gravity, 0.0], pour, ticks: 0, owed: 0.0 }
    }

    /// The time simulated so far (s).
    pub fn time(&self) -> f64 {
        self.ticks as f64 * TICK
    }

    /// Simulate on to `time` seconds (nothing when it is already there or past).
    pub fn advance_to(&mut self, time: f64, solids: &dyn Collider) {
        let target = if time.is_finite() { (time.max(0.0) / TICK).round() as u64 } else { 0 };
        while self.ticks < target {
            self.step(solids);
        }
    }

    fn emit(&mut self) {
        let p = self.pour;
        let t = self.time();
        if t < p.start || t >= p.stop || self.pos.len() >= MAX_PARTICLES {
            return;
        }
        let Some(dir) = unit(p.dir) else { return };
        // water through the nozzle's disc at its speed: area × speed per second, one particle per spacing³
        let rate = std::f64::consts::PI * p.radius * p.radius * p.speed / self.spacing.powi(3);
        self.owed += rate * TICK;
        let (u, v) = basis(dir);
        while self.owed >= 1.0 && self.pos.len() < MAX_PARTICLES {
            self.owed -= 1.0;
            // a point of the disc by the golden angle (even, deterministic)
            let k = self.pos.len() as f64;
            let r = p.radius * ((k * 0.618_033_988_75).fract()).sqrt();
            let a = k * 2.399_963_229_7;
            let at = add(p.at, add(scale(u, r * a.cos()), scale(v, r * a.sin())));
            self.pos.push(at);
            self.vel.push(scale(dir, p.speed));
        }
    }

    fn step(&mut self, solids: &dyn Collider) {
        self.emit();
        self.ticks += 1;
        let n = self.pos.len();
        if n == 0 {
            return;
        }
        let dt = TICK;
        let h = 2.0 * self.spacing;
        // predict
        let mut pred: Vec<V3> = (0..n)
            .map(|i| {
                self.vel[i] = add(self.vel[i], scale(self.gravity, dt));
                let to = add(self.pos[i], scale(self.vel[i], dt));
                collide(solids, self.pos[i], to, self.spacing)
            })
            .collect();
        // neighbours (by a hash grid of cells h wide), once per step
        let nb = neighbours(&pred, h);
        // the kernels: poly6 for density, the spiky gradient for corrections
        let poly6 = 315.0 / (64.0 * std::f64::consts::PI * h.powi(9));
        let spiky = -45.0 / (std::f64::consts::PI * h.powi(6));
        let w = |r2: f64| if r2 < h * h { poly6 * (h * h - r2).powi(3) } else { 0.0 };
        let rest = rest_density(self.spacing, h, &w);
        let eps = 1e-4 * rest * rest / (h * h);
        // the artificial pressure that keeps particles from clumping (s_corr): k (W(r)/W(0.2h))⁴
        let w_ref = w((0.2 * h).powi(2));
        for _ in 0..ITERATIONS {
            let lambda: Vec<f64> = (0..n)
                .map(|i| {
                    let mut rho = w(0.0);
                    let mut grad_i = [0.0; 3];
                    let mut sum2 = 0.0;
                    for &j in &nb[i] {
                        let d = sub(pred[i], pred[j as usize]);
                        let r2 = dot(d, d);
                        if r2 >= h * h {
                            continue;
                        }
                        rho += w(r2);
                        let r = r2.sqrt().max(1e-9);
                        let g = scale(d, spiky * (h - r).powi(2) / r / rest);
                        grad_i = add(grad_i, g);
                        sum2 += dot(g, g);
                    }
                    sum2 += dot(grad_i, grad_i);
                    let c = rho / rest - 1.0;
                    // only push apart (no tension pulling a splash together into blobs)
                    if c <= 0.0 { 0.0 } else { -c / (sum2 + eps) }
                })
                .collect();
            let moves: Vec<V3> = (0..n)
                .map(|i| {
                    let mut dp = [0.0; 3];
                    for &j in &nb[i] {
                        let j = j as usize;
                        let d = sub(pred[i], pred[j]);
                        let r2 = dot(d, d);
                        if r2 >= h * h {
                            continue;
                        }
                        let r = r2.sqrt().max(1e-9);
                        let corr = -0.01 * (w(r2) / w_ref).powi(4);
                        dp = add(dp, scale(d, (lambda[i] + lambda[j] + corr) * spiky * (h - r).powi(2) / r));
                    }
                    scale(dp, 1.0 / rest)
                })
                .collect();
            // each pass moves a particle at most a twentieth of the spacing: a crowded spot spreads over a few steps
            // instead of flinging particles (a correction becomes a velocity) into a splash
            let cap = 0.05 * self.spacing;
            for i in 0..n {
                let m = moves[i];
                let len = dot(m, m).sqrt();
                let m = if len > cap { scale(m, cap / len) } else { m };
                let to = add(pred[i], m);
                pred[i] = collide(solids, pred[i], to, self.spacing);
            }
        }
        // the whole step's move, from where each particle was (outside every solid), checked once more: the
        // corrections above can't have carried it through a thin wall between their own checks
        for (p, from) in pred.iter_mut().zip(&self.pos) {
            *p = collide(solids, *from, *p, self.spacing);
        }
        // velocities from the moves, smoothed a little towards the neighbours' (XSPH)
        let vel: Vec<V3> = (0..n).map(|i| scale(sub(pred[i], self.pos[i]), 1.0 / dt)).collect();
        for i in 0..n {
            let mut dv = [0.0; 3];
            for &j in &nb[i] {
                let j = j as usize;
                let d = sub(pred[i], pred[j]);
                dv = add(dv, scale(sub(vel[j], vel[i]), w(dot(d, d)) / rest));
            }
            self.vel[i] = add(vel[i], scale(dv, VISCOSITY));
        }
        self.pos = pred;
    }
}

/// A move from `from` to `to` that stops at a solid's surface instead of passing into it: the particle stays a
/// hair (a tenth of the spacing) off the surface, sliding along it.
fn collide(solids: &dyn Collider, from: V3, to: V3, spacing: f64) -> V3 {
    let Some((hit, n)) = solids.sweep(from, to) else { return to };
    let off = add(hit, scale(n, 0.1 * spacing));
    // the rest of the move, along the surface
    let rest = sub(to, hit);
    let along = sub(rest, scale(n, dot(rest, n).min(0.0)));
    let slid = add(off, along);
    if solids.sweep(off, slid).is_some() { off } else { slid }
}

/// The density of water at rest as the kernel `w` measures it: particles on a cubic lattice `spacing` apart.
fn rest_density(spacing: f64, h: f64, w: &dyn Fn(f64) -> f64) -> f64 {
    let k = (h / spacing).ceil() as i64;
    let mut rho = 0.0;
    for x in -k..=k {
        for y in -k..=k {
            for z in -k..=k {
                let d = [x as f64 * spacing, y as f64 * spacing, z as f64 * spacing];
                rho += w(dot(d, d));
            }
        }
    }
    rho
}

/// Each particle's neighbours within `h` (by a hash grid of cells `h` wide).
fn neighbours(pos: &[V3], h: f64) -> Vec<Vec<u32>> {
    let cell = |p: V3| ((p[0] / h).floor() as i64, (p[1] / h).floor() as i64, (p[2] / h).floor() as i64);
    let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    for (i, p) in pos.iter().enumerate() {
        grid.entry(cell(*p)).or_default().push(i as u32);
    }
    pos.iter()
        .enumerate()
        .map(|(i, p)| {
            let c = cell(*p);
            let mut out = Vec::new();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(v) = grid.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) {
                            out.extend(
                                v.iter().copied().filter(|&j| j as usize != i && dot(sub(pos[j as usize], *p), sub(pos[j as usize], *p)) < h * h),
                            );
                        }
                    }
                }
            }
            out
        })
        .collect()
}

/// An orthonormal pair perpendicular to unit `n`.
fn basis(n: V3) -> (V3, V3) {
    let s = if n[2] >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (s + n[2]);
    let b = n[0] * n[1] * a;
    ([1.0 + s * n[0] * n[0] * a, s * b, -s * n[0]], [b, s + n[1] * n[1] * a, -n[1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of floor and walls (y down: the floor at y = 100), open at the top.
    struct Tank;

    impl Collider for Tank {
        fn sweep(&self, from: V3, to: V3) -> Option<(V3, V3)> {
            // planes: floor y = 100 (normal up, −y), walls x = ±40, z = ±40
            let planes: [(usize, f64, f64); 5] = [(1, 100.0, -1.0), (0, -40.0, 1.0), (0, 40.0, -1.0), (2, -40.0, 1.0), (2, 40.0, -1.0)];
            let mut best: Option<(f64, V3, V3)> = None;
            for (k, at, side) in planes {
                let (a, b) = (from[k] - at, to[k] - at);
                // crossing from the inside (side × a > 0) to the outside
                if a * side >= 0.0 && b * side < 0.0 {
                    let t = a / (a - b);
                    if best.is_none_or(|(bt, _, _)| t < bt) {
                        let mut n = [0.0; 3];
                        n[k] = side;
                        best = Some((t, add(from, scale(sub(to, from), t)), n));
                    }
                }
            }
            best.map(|(_, p, n)| (p, n))
        }
    }

    #[test]
    fn poured_water_settles_in_the_tank_and_stays_in_it() {
        let pour = Pour { at: [0.0, 0.0, 0.0], dir: [0.0, 1.0, 0.0], radius: 8.0, speed: 120.0, start: 0.0, stop: 0.6 };
        let mut l = Liquid::new(pour, 4.0, 700.0);
        l.advance_to(2.0, &Tank);
        // π r² × speed ÷ spacing³ per second: π · 64 · 120 / 64 ≈ 377, for 0.6 s
        assert!(l.pos.len() > 200, "{} particles", l.pos.len());
        // every particle inside the tank, the water resting on its floor and spread out over it
        assert!(l.pos.iter().all(|p| p[1] <= 100.0 + 1e-6 && p[0].abs() <= 40.0 + 1e-6 && p[2].abs() <= 40.0 + 1e-6));
        let mean_y = l.pos.iter().map(|p| p[1]).sum::<f64>() / l.pos.len() as f64;
        assert!(mean_y > 80.0, "the water is down in the tank: mean y {mean_y:.1}");
        let spread = l.pos.iter().map(|p| p[0].abs().max(p[2].abs())).fold(0.0, f64::max);
        assert!(spread > 20.0, "it spread over the floor: {spread:.1}");
        // the same time gives the same water
        let mut again = Liquid::new(pour, 4.0, 700.0);
        again.advance_to(2.0, &Tank);
        assert_eq!(again.pos, l.pos);
    }
}
