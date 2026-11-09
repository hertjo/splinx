//! Fog: air that scatters light (haze, mist, smoke). Light crossing it fades, and some of it is turned towards the
//! eye on the way, so lights glow, distant things soften and, where light passes through gaps, beams of it stand in
//! the air with shadow between them (light rays, "god rays"): single scattering of the lights through a
//! participating medium.
//!
//! The fog fills a box round the scene, uniform or as smoke ([`Smoke`]): an extinction σₜ (per point of distance), an albedo (the share of
//! the light it stops that it scatters rather than absorbs, per channel: its tint) and a Henyey–Greenstein phase
//! function of asymmetry g (how strongly light keeps going forward: g > 0 makes the beams bright looking towards
//! the light). A path's flight through it is drawn from the exponential free-flight distribution; where it scatters,
//! the lights are gathered through shadow rays and the path goes on in a direction the phase function draws.

use super::{Ray, to_world};
use crate::V3;

const PI: f64 = std::f64::consts::PI;

/// The shape smoke takes in its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmokeShape {
    /// Drifting tendrils filling the box.
    Wisps,
    /// A column rising from the box's floor, widening and thinning as it goes up.
    Plume,
    /// Banks of mist lying low over the floor.
    Layers,
}

/// Smoke: the fog's density varying through its box (σₜ is its densest), as fractal value noise shaped by `shape`.
/// The noise drifts (upwards, with a little sideways wind) as `time` goes on, so stepping the time animates it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoke {
    pub shape: SmokeShape,
    /// The size of its features, a share of the box's largest side (0.02–2).
    pub scale: f64,
    /// Octaves of noise (1–6): more, finer detail.
    pub detail: u32,
    /// How much of the box it fills (0–1).
    pub cover: f64,
    /// Seconds: how far it has drifted.
    pub time: f64,
}

/// A fog in an axis-aligned box: uniform, or smoke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// Extinction per point of distance.
    pub sigma_t: f64,
    /// The scattered share of what it stops, per channel (linear).
    pub albedo: [f64; 3],
    /// Henyey–Greenstein asymmetry (−0.95 … 0.95; 0: every direction alike).
    pub g: f64,
    /// The box it fills.
    pub lo: V3,
    pub hi: V3,
    /// Smoke: the density varies (None: uniform).
    pub smoke: Option<Smoke>,
}

/// A lattice point's noise value in [0, 1) (an integer hash: the GPU's kernel computes the same).
fn lattice(x: i32, y: i32, z: i32) -> f64 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    f64::from(h >> 8) / 16_777_216.0
}

/// Smooth value noise at `q` (lattice spacing 1), in [0, 1].
fn value_noise(q: V3) -> f64 {
    let f = q.map(f64::floor);
    let (i, j, k) = (f[0] as i32, f[1] as i32, f[2] as i32);
    let w = [0, 1, 2].map(|a| {
        let t = q[a] - f[a];
        t * t * (3.0 - 2.0 * t)
    });
    let mut out = 0.0;
    for c in 0..8 {
        let (dx, dy, dz) = (c & 1, (c >> 1) & 1, (c >> 2) & 1);
        let wt = (if dx == 1 { w[0] } else { 1.0 - w[0] }) * (if dy == 1 { w[1] } else { 1.0 - w[1] }) * (if dz == 1 { w[2] } else { 1.0 - w[2] });
        out += wt * lattice(i + dx, j + dy, k + dz);
    }
    out
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A hash of `o` in [0, 1): the offset of a ray's march along it (so steps don't line up from ray to ray, which
/// would show as banding).
fn jitter(o: V3) -> f64 {
    let x = (o[0] * 12.9898 + o[1] * 78.233 + o[2] * 37.719).sin() * 43_758.545_3;
    x - x.floor()
}

/// Steps a march takes across the box's largest side.
const STEPS: f64 = 128.0;
/// Most steps one march takes.
const MAX_STEPS: usize = 512;

impl Fog {
    /// The part of `ray` inside the fog's box, between `tmin` and `tmax`, as (t0, t1), if any.
    pub(crate) fn span(&self, ray: &Ray, tmin: f64, tmax: f64) -> Option<(f64, f64)> {
        let (mut t0, mut t1) = (tmin, tmax);
        for k in 0..3 {
            let inv = 1.0 / ray.d[k];
            let (mut a, mut b) = ((self.lo[k] - ray.o[k]) * inv, (self.hi[k] - ray.o[k]) * inv);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            if a.is_nan() || b.is_nan() {
                // along the slab's plane: inside it or not at all
                if ray.o[k] < self.lo[k] || ray.o[k] > self.hi[k] {
                    return None;
                }
                continue;
            }
            t0 = t0.max(a);
            t1 = t1.min(b);
        }
        (t1 > t0).then_some((t0, t1))
    }

    /// The smoke's density at `p` (0–1; 1 everywhere in a uniform fog).
    pub(crate) fn density(&self, p: V3) -> f64 {
        let Some(sm) = self.smoke else { return 1.0 };
        let size = [0, 1, 2].map(|k| (self.hi[k] - self.lo[k]).max(1e-9));
        let side = size[0].max(size[1]).max(size[2]);
        let u = [0, 1, 2].map(|k| (p[k] - self.lo[k]) / size[k]);
        // noise space: features `scale` of the box's side, drifting up (−y) and with the wind as time goes on
        let f = 1.0 / (sm.scale.clamp(0.02, 2.0) * side);
        let q = [0, 1, 2].map(|k| (p[k] - self.lo[k]) * f + [0.2, 0.45, 0.15][k] * sm.time);
        let (mut n, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
        for _ in 0..sm.detail.clamp(1, 6) {
            n += amp * value_noise([q[0] * freq, q[1] * freq, q[2] * freq]);
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        let n = n / norm;
        let cover = sm.cover.clamp(0.0, 1.0);
        let c = 1.0 - cover;
        // height above the box's floor (y points down), 0–1
        let h = 1.0 - u[1];
        let d = match sm.shape {
            SmokeShape::Wisps => smoothstep(c * 0.8 + 0.05, c * 0.8 + 0.35, n),
            SmokeShape::Plume => {
                let r = (0.05 + 0.3 * h) * (0.5 + cover);
                // its edge torn by the noise, more as it rises, and inside it billows (thick and thin)
                let dist = ((u[0] - 0.5).powi(2) + (u[2] - 0.5).powi(2)).sqrt() + (n - 0.5) * 0.6 * (0.3 + h);
                smoothstep(r, r * 0.3, dist) * smoothstep(0.0, 0.06, h) * (1.0 - smoothstep(0.7, 1.0, h)) * smoothstep(0.3, 0.7, n)
            }
            SmokeShape::Layers => smoothstep(c * 0.6, c * 0.6 + 0.3, n) * (1.0 - smoothstep(0.05, 0.15 + 0.45 * cover, h)),
        };
        // thinning out towards the box's sides and top (not its floor), so it has no hard edges
        let edge = smoothstep(0.0, 0.15, u[0].min(1.0 - u[0])) * smoothstep(0.0, 0.15, u[2].min(1.0 - u[2])) * smoothstep(0.0, 0.15, u[1]);
        (d * edge).clamp(0.0, 1.0)
    }

    /// The extinction at `p` (per point of distance).
    pub(crate) fn sigma_at(&self, p: V3) -> f64 {
        self.sigma_t * self.density(p)
    }

    /// The march across `span` of `ray`: step length, steps, and where the first sample sits (jittered).
    fn march(&self, ray: &Ray, (a, b): (f64, f64)) -> (f64, usize, f64) {
        let side = (0..3).map(|k| self.hi[k] - self.lo[k]).fold(0.0, f64::max).max(1e-9);
        let n = (((b - a) / (side / STEPS)).ceil().max(1.0) as usize).min(MAX_STEPS);
        let dt = (b - a) / n as f64;
        (dt, n, a + jitter(ray.o) * dt)
    }

    /// The share of light that crosses the fog along `ray` from `tmin` to `tmax` (Beer–Lambert): e^{−σₜ ℓ} for the
    /// length ℓ inside the box; through smoke e^{−∫σ}, marched.
    pub(crate) fn transmittance(&self, ray: &Ray, tmin: f64, tmax: f64) -> f64 {
        let Some(span) = self.span(ray, tmin, tmax) else { return 1.0 };
        if self.smoke.is_none() {
            return (-self.sigma_t * (span.1 - span.0)).exp();
        }
        let (dt, n, t0) = self.march(ray, span);
        let tau: f64 = (0..n).map(|i| self.density(ray.at(t0 + i as f64 * dt))).sum::<f64>() * dt * self.sigma_t;
        (-tau).exp()
    }

    /// The Henyey–Greenstein phase function for light turning by angle θ (cos θ = `cos`, between the direction it
    /// travels and the one it leaves in): (1 − g²) / (4π (1 + g² − 2g cos θ)^{3/2}). It integrates to 1 over the
    /// sphere.
    pub(crate) fn phase(&self, cos: f64) -> f64 {
        let g = self.g.clamp(-0.95, 0.95);
        let d = 1.0 + g * g - 2.0 * g * cos;
        (1.0 - g * g) / (4.0 * PI * d * d.sqrt().max(1e-12))
    }

    /// A direction to scatter into from light travelling along `d`, drawn by (`u`, `v`) in proportion to the phase
    /// function (its density is then [`Self::phase`] of the angle).
    pub(crate) fn sample_phase(&self, d: V3, u: f64, v: f64) -> V3 {
        let g = self.g.clamp(-0.95, 0.95);
        let cos = if g.abs() < 1e-3 {
            1.0 - 2.0 * u
        } else {
            let s = (1.0 - g * g) / (1.0 - g + 2.0 * g * u);
            ((1.0 + g * g - s * s) / (2.0 * g)).clamp(-1.0, 1.0)
        };
        let sin = (1.0 - cos * cos).max(0.0).sqrt();
        let phi = 2.0 * PI * v;
        to_world([sin * phi.cos(), sin * phi.sin(), cos], d)
    }

    /// A point along `ray`'s span (t0, t1) drawn by angle as seen from `light` (equiangular sampling, Kulla and
    /// Fajardo 2012): uniform in the angle the span subtends there, so densest where the ray passes the light,
    /// where its scattered light peaks. → (t, its density per unit length).
    pub(crate) fn equiangular(ray: &Ray, (t0, t1): (f64, f64), light: V3, xi: f64) -> (f64, f64) {
        let to = [light[0] - ray.o[0], light[1] - ray.o[1], light[2] - ray.o[2]];
        let delta = to[0] * ray.d[0] + to[1] * ray.d[1] + to[2] * ray.d[2];
        let near = [to[0] - delta * ray.d[0], to[1] - delta * ray.d[1], to[2] - delta * ray.d[2]];
        let d = (near[0] * near[0] + near[1] * near[1] + near[2] * near[2]).sqrt().max(1e-9);
        let (a, b) = (((t0 - delta) / d).atan(), ((t1 - delta) / d).atan());
        let theta = a + xi * (b - a);
        let t = delta + d * theta.tan();
        let pdf = d / ((b - a).max(1e-12) * (d * d + (t - delta) * (t - delta)));
        (t.clamp(t0, t1), pdf)
    }

    /// Where along `ray`'s span (t0, t1) through the fog it first scatters, by `xi`: where the optical depth ∫σ
    /// reaches −ln(1 − ξ) (uniform: t0 + an exponential flight, density σₜ e^{−σₜ s}; smoke: marched); None when it
    /// gets past t1 first (the light crosses unscattered, with probability e^{−∫σ}).
    pub(crate) fn flight(&self, ray: &Ray, (t0, t1): (f64, f64), xi: f64) -> Option<f64> {
        let depth = -(1.0 - xi).max(1e-300).ln() / self.sigma_t.max(1e-300);
        if self.smoke.is_none() {
            return (t0 + depth < t1).then_some(t0 + depth);
        }
        // the march: each step's density × length, until the depth (in units of σₜ) is reached within one
        let (dt, n, first) = self.march(ray, (t0, t1));
        let mut acc = 0.0;
        for i in 0..n {
            let rho = self.density(ray.at(first + i as f64 * dt));
            let start = t0 + i as f64 * dt;
            if acc + rho * dt >= depth {
                return Some((start + (depth - acc) / rho.max(1e-12)).min(t1));
            }
            acc += rho * dt;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fog(g: f64) -> Fog {
        Fog { sigma_t: 0.01, albedo: [0.9; 3], g, lo: [-100.0; 3], hi: [100.0; 3], smoke: None }
    }

    #[test]
    fn the_phase_function_integrates_to_one_and_its_samples_follow_it() {
        for g in [0.0, 0.5, -0.3, 0.85] {
            let f = fog(g);
            // ∫ p dω = 2π ∫ p(cos) d(cos)
            let n = 20000;
            let total: f64 =
                (0..n).map(|i| -1.0 + 2.0 * (f64::from(i) + 0.5) / f64::from(n)).map(|c| f.phase(c) * 2.0 * PI * 2.0 / f64::from(n)).sum();
            assert!((total - 1.0).abs() < 1e-3, "g {g}: ∫ = {total}");
            // the mean cosine of drawn directions is g
            let d = [0.0, 0.0, 1.0];
            let m = 4000;
            let mean: f64 = (0..m).map(|i| f.sample_phase(d, (f64::from(i) + 0.5) / f64::from(m), (f64::from(i) * 0.618_034) % 1.0)[2]).sum::<f64>()
                / f64::from(m);
            assert!((mean - g).abs() < 0.02, "g {g}: mean cos {mean:.3}");
        }
    }

    #[test]
    fn equiangular_points_crowd_near_the_light_and_their_density_matches_their_spacing() {
        // a ray along x passing 5 below a light at x = 10; the span from t = 50 to 400 (the light abreast at t = 210)
        let ray = Ray { o: [-200.0, 0.0, 0.0], d: [1.0, 0.0, 0.0] };
        let (light, span) = ([10.0, 5.0, 0.0], (50.0, 400.0));
        let n = 20000u32;
        let draws: Vec<(f64, f64)> = (0..n).map(|i| Fog::equiangular(&ray, span, light, (f64::from(i) + 0.5) / f64::from(n))).collect();
        // draws evenly spaced in ξ are 1/(n · pdf) apart in t: the density is what the sampler says
        for w in draws.windows(2).step_by(997) {
            let gap = w[1].0 - w[0].0;
            let expect = 1.0 / (f64::from(n) * w[0].1);
            assert!((gap - expect).abs() < 0.02 * expect, "gap {gap:.5} vs {expect:.5}");
        }
        // most draws within 20 of the point abreast of the light (6 % of the span)
        let near = draws.iter().filter(|(t, _)| (t - 210.0).abs() < 20.0).count();
        assert!(near > n as usize / 2, "{near} near the light");
    }

    #[test]
    fn light_fades_by_the_fog_it_crosses_and_flights_stop_inside_it() {
        let f = fog(0.0);
        let ray = Ray { o: [-300.0, 0.0, 0.0], d: [1.0, 0.0, 0.0] };
        // 200 points of fog: e^{−2}
        assert_eq!(f.span(&ray, 0.0, 1e9), Some((200.0, 400.0)));
        assert!((f.transmittance(&ray, 0.0, 1e9) - (-2.0f64).exp()).abs() < 1e-12);
        // outside the box: nothing
        assert_eq!(f.transmittance(&Ray { o: [-300.0, 500.0, 0.0], d: [1.0, 0.0, 0.0] }, 0.0, 1e9), 1.0);
        // the share of flights that stop inside is 1 − e^{−2}
        let n = 10000;
        let stopped = (0..n).filter(|i| f.flight(&ray, (200.0, 400.0), (f64::from(*i) + 0.5) / f64::from(n)).is_some()).count();
        let expect = 1.0 - (-2.0f64).exp();
        assert!((stopped as f64 / f64::from(n) - expect).abs() < 0.005, "{stopped}");
    }

    fn smoke(shape: SmokeShape, time: f64) -> Fog {
        Fog {
            sigma_t: 0.02,
            albedo: [0.9; 3],
            g: 0.0,
            lo: [-100.0; 3],
            hi: [100.0; 3],
            smoke: Some(Smoke { shape, scale: 0.3, detail: 4, cover: 0.5, time }),
        }
    }

    #[test]
    fn smoke_is_a_density_between_nothing_and_full_that_drifts() {
        let f = smoke(SmokeShape::Wisps, 0.0);
        let g = smoke(SmokeShape::Wisps, 3.0);
        let pts: Vec<V3> = (0..2000)
            .map(|i| {
                let k = f64::from(i);
                [((k * 0.618_034) % 1.0) * 200.0 - 100.0, ((k * 0.754_878) % 1.0) * 200.0 - 100.0, ((k * 0.569_840) % 1.0) * 200.0 - 100.0]
            })
            .collect();
        let (a, b): (Vec<f64>, Vec<f64>) = pts.iter().map(|p| (f.density(*p), g.density(*p))).unzip();
        assert!(a.iter().chain(&b).all(|d| (0.0..=1.0).contains(d)));
        // wisps: some of the box full, some empty
        assert!(a.iter().any(|d| *d > 0.9) && a.iter().any(|d| *d < 0.05));
        // drifted: the field moved
        let moved = a.iter().zip(&b).filter(|(x, y)| (*x - *y).abs() > 0.2).count();
        assert!(moved > 200, "{moved} of 2000 points changed");
    }

    #[test]
    fn marched_smoke_lets_through_what_its_optical_depth_says_and_flights_stop_as_often_as_it_stops_light() {
        let f = smoke(SmokeShape::Wisps, 1.0);
        let ray = Ray { o: [-300.0, 7.0, -3.0], d: [1.0, 0.0, 0.0] };
        // the optical depth by a fine sum
        let n = 20_000;
        let tau: f64 =
            (0..n).map(|i| f.density(ray.at(200.0 + 200.0 * (f64::from(i) + 0.5) / f64::from(n)))).sum::<f64>() * 200.0 / f64::from(n) * f.sigma_t;
        let t = f.transmittance(&ray, 0.0, 1e9);
        assert!((t - (-tau).exp()).abs() < 0.02, "marched {t}, exact {}", (-tau).exp());
        assert!(tau > 0.2, "the ray crosses smoke ({tau})");
        // flights: the share that stops inside is 1 − T, and they stop where the smoke is
        let m = 4000;
        let stops: Vec<f64> = (0..m).filter_map(|i| f.flight(&ray, (200.0, 400.0), (f64::from(i) + 0.5) / f64::from(m))).collect();
        let share = stops.len() as f64 / f64::from(m);
        assert!((share - (1.0 - t)).abs() < 0.02, "{share} stopped, expected {}", 1.0 - t);
        let mean_density = stops.iter().map(|&s| f.density(ray.at(s))).sum::<f64>() / stops.len() as f64;
        let along = (0..1000).map(|i| f.density(ray.at(200.0 + 0.2 * f64::from(i)))).sum::<f64>() / 1000.0;
        assert!(mean_density > along, "flights stop in denser smoke ({mean_density}) than the average along ({along})");
    }

    #[test]
    fn a_plume_rises_in_a_column() {
        let f = smoke(SmokeShape::Plume, 0.0);
        // near the floor (y = 100, y points down), on the axis and off to the side; and near the top
        let mean = |x: f64, y: f64| (0..40).map(|k| f.density([x, y, -20.0 + f64::from(k)])).sum::<f64>() / 40.0;
        assert!(mean(0.0, 70.0) > 3.0 * mean(70.0, 70.0), "the column is denser than beside it");
        assert!(mean(0.0, 70.0) > mean(0.0, -98.0), "and thins out at the top");
    }
}
