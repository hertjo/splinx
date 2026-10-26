//! Fog: air that scatters light (haze, mist, smoke). Light crossing it fades, and some of it is turned towards the
//! eye on the way, so lights glow, distant things soften and, where light passes through gaps, beams of it stand in
//! the air with shadow between them (light rays, "god rays"): single scattering of the lights through a
//! participating medium.
//!
//! The fog is uniform inside a box round the scene: an extinction σₜ (per point of distance), an albedo (the share of
//! the light it stops that it scatters rather than absorbs, per channel: its tint) and a Henyey–Greenstein phase
//! function of asymmetry g (how strongly light keeps going forward: g > 0 makes the beams bright looking towards
//! the light). A path's flight through it is drawn from the exponential free-flight distribution; where it scatters,
//! the lights are gathered through shadow rays and the path goes on in a direction the phase function draws.

use super::{Ray, to_world};
use crate::V3;

const PI: f64 = std::f64::consts::PI;

/// A uniform fog in an axis-aligned box.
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
}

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

    /// The share of light that crosses the fog along `ray` from `tmin` to `tmax` (Beer–Lambert): e^{−σₜ ℓ} for the
    /// length ℓ inside the box.
    pub(crate) fn transmittance(&self, ray: &Ray, tmin: f64, tmax: f64) -> f64 {
        self.span(ray, tmin, tmax).map_or(1.0, |(a, b)| (-self.sigma_t * (b - a)).exp())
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

    /// Where along a ray's span (t0, t1) through the fog it first scatters, by `xi`: t0 + an exponential flight
    /// (density σₜ e^{−σₜ s}); None when the flight reaches past t1 (the light crosses unscattered, which happens
    /// with probability e^{−σₜ (t1 − t0)}).
    pub(crate) fn flight(&self, (t0, t1): (f64, f64), xi: f64) -> Option<f64> {
        let s = -(1.0 - xi).max(1e-300).ln() / self.sigma_t.max(1e-300);
        (t0 + s < t1).then_some(t0 + s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fog(g: f64) -> Fog {
        Fog { sigma_t: 0.01, albedo: [0.9; 3], g, lo: [-100.0; 3], hi: [100.0; 3] }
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
        let stopped = (0..n).filter(|i| f.flight((200.0, 400.0), (f64::from(*i) + 0.5) / f64::from(n)).is_some()).count();
        let expect = 1.0 - (-2.0f64).exp();
        assert!((stopped as f64 / f64::from(n) - expect).abs() < 0.005, "{stopped}");
    }
}
