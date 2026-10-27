//! Subsurface scattering: light that enters a translucent body (wax, jade, marble, skin, milk, soap), wanders
//! inside scattering many times, and leaves somewhere else, so the body glows softly, its shadows are coloured and
//! thin parts let light through. Traced as a random walk inside the solid's mesh (Chiang, Kutz and Burley,
//! "Practical and Controllable Subsurface Scattering for Production Path Tracing", 2016; as Cycles and RenderMan
//! do): straight steps of random length, a change of direction at the end of each, until the walk meets the
//! surface and leaves.
//!
//! The body is set by the colour it should look (its multiple-scattering albedo A) and how far light goes in it
//! (the scatter distance d): per colour channel, a single-scattering albedo α and an extinction σₜ fitted so that a
//! thick slab of it looks A with light spreading about d (Chiang et al., eq. 3–4). Channels scatter at different
//! distances (red going deeper in skin), so a step's length is drawn for one channel, chosen in proportion to what
//! the walk still carries in each, and weighted for all by one-sample multiple importance sampling over the three.

use super::sampler::Sampler;
use super::scene::{Surface, TraceScene};
use super::{Ray, add, neg, scale, to_world};
use crate::V3;

/// At most this many steps inside before a walk is given up.
const MAX_STEPS: u32 = 256;

/// A walk that left the body: where (normals facing out) and what of the light it carries per channel.
pub(crate) struct Walk {
    pub exit: Surface,
    pub weight: [f64; 3],
}

/// The body's single-scattering albedo α and extinction σₜ per channel, from the colour `color` (linear) it should
/// look and its scatter distance `d` (Chiang et al. 2016).
pub(crate) fn coefficients(color: [f64; 3], d: f64) -> ([f64; 3], [f64; 3]) {
    let alpha = color.map(|a| {
        let a = a.clamp(0.001, 0.999);
        1.0 - (a * (-5.09406 + a * (2.61188 - a * 4.31805))).exp()
    });
    let sigma_t = color.map(|a| {
        let a = a.clamp(0.001, 0.999);
        let s = 1.9 - a + 3.5 * (a - 0.8) * (a - 0.8);
        1.0 / (d * s).max(1e-9)
    });
    (alpha, sigma_t)
}

/// A direction about `n`, cosine-weighted, from (`u`, `v`).
fn cosine(n: V3, u: f64, v: f64) -> V3 {
    let r = u.sqrt();
    let phi = 2.0 * std::f64::consts::PI * v;
    to_world([r * phi.cos(), r * phi.sin(), (1.0 - u).max(0.0).sqrt()], n)
}

/// A direction uniform over the sphere, from (`u`, `v`).
fn sphere(u: f64, v: f64) -> V3 {
    let z = 1.0 - 2.0 * u;
    let r = (1.0 - z * z).max(0.0).sqrt();
    let phi = 2.0 * std::f64::consts::PI * v;
    [r * phi.cos(), r * phi.sin(), z]
}

/// Walk into the body at `entry` (reached from outside: its normals face out), of colour `color` and scatter
/// distance `d`, drawing from `s` from dimension `*dim` on. None when the walk is lost inside (absorbed).
pub(crate) fn walk(scene: &TraceScene, entry: &Surface, color: [f64; 3], d: f64, s: &Sampler, dim: &mut u32, eps: f64) -> Option<Walk> {
    let (alpha, st) = coefficients(color, d);
    // independent numbers for each step (a long chain of choices: see [`Sampler::random`])
    let mut take = || {
        let p = s.random(*dim);
        *dim += 1;
        p
    };
    // in through the surface, spread as light through a rough boundary (cosine about the inward normal)
    let (u, v) = take();
    let mut dir = cosine(neg(entry.ng), u, v);
    let mut x = add(entry.p, scale(entry.ng, -4.0 * eps));
    let mut w = [1.0f64; 3];
    for step in 0..MAX_STEPS {
        // the channel whose distance this step is drawn by, in proportion to what the walk still carries in each
        // (so no channel's weight can run away), and the step's length
        let (pick, r) = take();
        let total = (w[0] + w[1] + w[2]).max(1e-300);
        let chance = w.map(|v| v / total);
        let c = if pick < chance[0] {
            0
        } else if pick < chance[0] + chance[1] {
            1
        } else {
            2
        };
        let t = -(1.0 - r).max(1e-300).ln() / st[c];
        if let Some((th, surf)) = scene.hit(&Ray { o: x, d: dir }, eps, t) {
            // out: the step reaches the surface first; it gets there unscattered in each channel with probability
            // e^{−σₜ t}, and was drawn so with probability their mean over the channels' chances
            let tr = st.map(|k| (-k * th).exp());
            let pdf = (0..3).map(|k| chance[k] * tr[k]).sum::<f64>();
            w = [0, 1, 2].map(|k| w[k] * tr[k] / pdf.max(1e-300));
            let exit = Surface { ng: neg(surf.ng), ns: neg(surf.ns), front: !surf.front, ..surf };
            return Some(Walk { exit, weight: w });
        }
        // a scattering at x + t·dir: σₛ e^{−σₜ t} per channel over the mean density of drawing t
        let tr = st.map(|k| (-k * t).exp());
        let pdf = (0..3).map(|k| chance[k] * st[k] * tr[k]).sum::<f64>();
        w = [0, 1, 2].map(|k| w[k] * alpha[k] * st[k] * tr[k] / pdf.max(1e-300));
        x = add(x, scale(dir, t));
        let (u, v) = take();
        dir = sphere(u, v);
        // Russian roulette once the walk is long: dim walks end, the survivors count for more
        if step >= 8 {
            let keep = w.iter().fold(0.0f64, |m, v| m.max(*v)).min(0.99);
            let (q, _) = take();
            if q >= keep {
                return None;
            }
            w = w.map(|v| v / keep);
        }
    }
    None
}
