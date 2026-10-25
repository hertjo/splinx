//! Surface detail: a pattern too fine to model, as a height field over the solid (brushed metal's streaks, a
//! hammered bowl's dents, wood's rings, stone's grain). It is evaluated in 3D at the surface point itself (solid
//! texturing, Perlin 1985), so it needs no unwrapping, has no seams and stays sharp at any zoom. The ray tracer
//! uses its height h(p) ∈ [0, 1] three ways: it tilts the shading normal by the height's slope (bump mapping,
//! Blinn 1978), so light catches on dents and grooves; it varies the roughness (worn patches glossier); and it
//! varies the colour.

use crate::{V3, dot};

/// Which pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// Fine fractal grain in every direction: stone, sandblasted or cast metal, plaster.
    Noise,
    /// Fine streaks along the x axis (`angle` turns them in the xy plane): brushed steel and aluminium.
    Brushed,
    /// Round dents packed over the surface: hand-hammered copper, beaten silver.
    Hammered,
    /// Growth rings round the vertical (y) axis, wavering: wood.
    Wood,
}

impl Pattern {
    pub fn parse(s: &str) -> Option<Pattern> {
        Some(match s {
            "noise" | "stone" => Pattern::Noise,
            "brushed" => Pattern::Brushed,
            "hammered" => Pattern::Hammered,
            "wood" => Pattern::Wood,
            _ => return None,
        })
    }
}

/// A surface's detail: the pattern, its size (points), and how strongly it bumps the surface, varies its roughness
/// and varies its colour (each 0–1), the pattern turned by `angle` (degrees, about z) and centred on `origin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    pub pattern: Pattern,
    pub scale: f64,
    pub bump: f64,
    pub roughness: f64,
    pub color: f64,
    pub angle: f64,
    pub origin: V3,
}

impl Detail {
    /// The height (0–1) at `p`.
    pub fn height(&self, p: V3) -> f64 {
        let s = self.scale.max(1e-6);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let d = [p[0] - self.origin[0], p[1] - self.origin[1], p[2] - self.origin[2]];
        // in the pattern's frame: turned by the angle, in units of its size
        let q = [(cos * d[0] + sin * d[1]) / s, (-sin * d[0] + cos * d[1]) / s, d[2] / s];
        match self.pattern {
            Pattern::Noise => 0.5 + 0.5 * fbm(q, 5),
            // streaks: the noise stretched 40 times along x, two scales of them
            Pattern::Brushed => {
                let a = fbm([q[0] / 40.0, q[1] * 1.0, q[2] * 1.0], 3);
                let b = fbm([q[0] / 80.0 + 7.1, q[1] * 3.0, q[2] * 3.0], 2);
                (0.5 + 0.35 * a + 0.15 * b).clamp(0.0, 1.0)
            }
            // dents: the nearest of points scattered one per cell, a round bowl round each
            Pattern::Hammered => {
                let f1 = worley(q);
                let r = (f1 / 0.75).min(1.0);
                1.0 - (1.0 - r * r).max(0.0).sqrt() * 0.9 - 0.1 * (0.5 + 0.5 * fbm([q[0] * 4.0, q[1] * 4.0, q[2] * 4.0], 2))
            }
            // rings: the distance from the vertical axis, wavered by noise, its fraction shaped into early and late
            // wood
            Pattern::Wood => {
                let r = (q[0] * q[0] + q[2] * q[2]).sqrt() + 0.35 * fbm([q[0] * 0.6, q[1] * 0.08, q[2] * 0.6], 3);
                let f = (r * 1.0).fract();
                let ring = f.powf(3.0) * 0.8 + 0.2 * f;
                (ring + 0.08 * fbm([q[0] * 6.0, q[1] * 0.5, q[2] * 6.0], 2)).clamp(0.0, 1.0)
            }
        }
    }

    /// The height's gradient at `p` (per point), by central differences a hundredth of the pattern's size apart.
    pub fn gradient(&self, p: V3) -> V3 {
        let e = self.scale.max(1e-6) * 0.01;
        std::array::from_fn(|k| {
            let (mut a, mut b) = (p, p);
            a[k] += e;
            b[k] -= e;
            (self.height(a) - self.height(b)) / (2.0 * e)
        })
    }

    /// The shading normal `n` tilted by the pattern's slope at `p`: n − k (∇h − (∇h · n) n), normalised, with k the
    /// bump strength in pattern sizes (a dent's walls slope about as steeply at full strength).
    pub fn bumped(&self, n: V3, p: V3) -> V3 {
        if self.bump <= 0.0 {
            return n;
        }
        let g = self.gradient(p);
        let along = dot(g, n);
        let k = self.bump.clamp(0.0, 1.0) * self.scale.max(1e-6) * 0.35;
        let t = [g[0] - along * n[0], g[1] - along * n[1], g[2] - along * n[2]];
        let m = [n[0] - k * t[0], n[1] - k * t[1], n[2] - k * t[2]];
        crate::unit(m).unwrap_or(n)
    }
}

/// A well-mixed hash of a lattice point, to [0, 1).
fn hash(x: i64, y: i64, z: i64, salt: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ (z as u64).wrapping_mul(0x1656_67b1_9e37_79f9)
        ^ salt;
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Gradient noise (Perlin 2002) at `p`, about −1 to 1: a random gradient at each lattice point, blended with the
/// quintic fade 6t⁵ − 15t⁴ + 10t³.
fn noise(p: V3) -> f64 {
    let c = p.map(f64::floor);
    let f = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let u = f.map(fade);
    let grad = |i: i64, j: i64, k: i64, d: V3| {
        // one of 12 edge directions of a cube
        let g = (hash(i, j, k, 17) * 12.0) as usize % 12;
        const G: [V3; 12] = [
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [1.0, -1.0, 0.0],
            [-1.0, -1.0, 0.0],
            [1.0, 0.0, 1.0],
            [-1.0, 0.0, 1.0],
            [1.0, 0.0, -1.0],
            [-1.0, 0.0, -1.0],
            [0.0, 1.0, 1.0],
            [0.0, -1.0, 1.0],
            [0.0, 1.0, -1.0],
            [0.0, -1.0, -1.0],
        ];
        dot(G[g], d)
    };
    let (i, j, k) = (c[0] as i64, c[1] as i64, c[2] as i64);
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let mut v = [[0.0; 2]; 4];
    for (n, (dj, dk)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
        let d0 = [f[0], f[1] - dj as f64, f[2] - dk as f64];
        let d1 = [f[0] - 1.0, f[1] - dj as f64, f[2] - dk as f64];
        v[n] = [grad(i, j + dj, k + dk, d0), grad(i + 1, j + dj, k + dk, d1)];
    }
    let x = v.map(|e| lerp(e[0], e[1], u[0]));
    let y0 = lerp(x[0], x[1], u[1]);
    let y1 = lerp(x[2], x[3], u[1]);
    lerp(y0, y1, u[2])
}

/// Fractal noise: `octaves` of [`noise`], each twice as fine and half as strong, about −1 to 1.
fn fbm(p: V3, octaves: u32) -> f64 {
    let (mut sum, mut amp, mut norm, mut q) = (0.0, 1.0, 0.0, p);
    for o in 0..octaves {
        sum += amp * noise([q[0] + 13.7 * f64::from(o), q[1], q[2]]);
        norm += amp;
        amp *= 0.5;
        q = q.map(|v| v * 2.0);
    }
    (sum / norm * 1.6).clamp(-1.0, 1.0)
}

/// Cellular noise (Worley 1996): the distance from `p` to the nearest of points scattered one per lattice cell.
fn worley(p: V3) -> f64 {
    let c = p.map(f64::floor);
    let mut best = f64::INFINITY;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let (i, j, k) = (c[0] as i64 + dx, c[1] as i64 + dy, c[2] as i64 + dz);
                let f = [i as f64 + hash(i, j, k, 1), j as f64 + hash(i, j, k, 2), k as f64 + hash(i, j, k, 3)];
                let d = [p[0] - f[0], p[1] - f[1], p[2] - f[2]];
                best = best.min(dot(d, d));
            }
        }
    }
    best.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(pattern: Pattern) -> Detail {
        Detail { pattern, scale: 10.0, bump: 1.0, roughness: 0.0, color: 0.0, angle: 0.0, origin: [0.0; 3] }
    }

    #[test]
    fn every_pattern_stays_in_range_varies_and_is_the_same_each_time() {
        for p in [Pattern::Noise, Pattern::Brushed, Pattern::Hammered, Pattern::Wood] {
            let d = detail(p);
            let hs: Vec<f64> = (0..2000).map(f64::from).map(|i| d.height([i * 0.731, i * 0.377, i * 0.519])).collect();
            assert!(hs.iter().all(|h| (0.0..=1.0).contains(h)), "{p:?}");
            let (lo, hi) = hs.iter().fold((1.0f64, 0.0f64), |(a, b), h| (a.min(*h), b.max(*h)));
            assert!(hi - lo > 0.3, "{p:?} varies: {lo:.2}..{hi:.2}");
            assert_eq!(d.height([3.3, 4.4, 5.5]), detail(p).height([3.3, 4.4, 5.5]));
        }
    }

    #[test]
    fn brushed_streaks_run_along_x_and_bumps_tilt_the_normal() {
        let d = detail(Pattern::Brushed);
        // along the streaks the height barely changes; across them it does
        let along: f64 = (0..400).map(|i| (d.height([f64::from(i) * 0.5, 3.0, 2.0]) - d.height([f64::from(i) * 0.5 + 0.5, 3.0, 2.0])).abs()).sum();
        let across: f64 = (0..400).map(|i| (d.height([5.0, f64::from(i) * 0.5, 2.0]) - d.height([5.0, f64::from(i) * 0.5 + 0.5, 2.0])).abs()).sum();
        assert!(across > 5.0 * along, "across {across:.2}, along {along:.2}");
        // a bump tilts the normal, stays unit and on its side; no bump leaves it
        let n = [0.0, 0.0, 1.0];
        let h = detail(Pattern::Hammered);
        let tilted: Vec<V3> = (0..50).map(|i| h.bumped(n, [f64::from(i) * 1.3, 2.0, 0.0])).collect();
        assert!(tilted.iter().all(|m| (dot(*m, *m) - 1.0).abs() < 1e-9 && m[2] > 0.0));
        assert!(tilted.iter().any(|m| m[2] < 0.995), "dents tilt it");
        assert_eq!(Detail { bump: 0.0, ..h }.bumped(n, [1.0, 2.0, 0.0]), n);
    }
}
