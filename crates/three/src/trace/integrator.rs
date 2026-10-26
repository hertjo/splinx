//! The path tracer: from the eye into the scene, at each surface light gathered from the lights directly (with
//! a shadow ray each) and the path continued in a direction its material chooses, until it leaves for the sky,
//! is absorbed, or reaches the bounce limit.

use super::bsdf::Bsdf;
use super::film::{Film, Region};
use super::light::TraceLights;
use super::sampler::Sampler;
use super::scene::TraceScene;
use super::view::TraceView;
use super::{Ray, add, mul, neg, scale};
use crate::dot;

/// How a render runs.
#[derive(Clone, Copy, Debug)]
pub struct TraceOptions {
    /// Light bounces after the first surface (0: direct light only).
    pub bounces: u32,
    /// Varies the noise pattern; the same seed gives the same pixels.
    pub seed: u64,
    /// Worker threads (0: one per core but one, at least one).
    pub threads: usize,
}

impl Default for TraceOptions {
    fn default() -> Self {
        TraceOptions { bounces: 3, seed: 0, threads: 0 }
    }
}

/// Rows rendered as one piece of work.
const BAND: usize = 8;

/// Add `samples` more samples per pixel to `film`.
pub fn render(scene: &TraceScene, view: &TraceView, lights: &TraceLights, options: &TraceOptions, film: &mut Film, samples: u32) {
    let region = film.region;
    let (w, first) = (region.w as usize, film.samples);
    if w == 0 || samples == 0 {
        return;
    }
    let threads = match options.threads {
        0 if cfg!(target_arch = "wasm32") => 1,
        0 => std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)),
        n => n,
    };
    let bands: Vec<(usize, &mut [[f32; 4]])> = film.sum.chunks_mut(BAND * w).enumerate().collect();
    let work = |band: usize, rows: &mut [[f32; 4]]| {
        for (i, px) in rows.iter_mut().enumerate() {
            let (x, y) = ((i % w) as u32, (band * BAND + i / w) as u32);
            for k in 0..samples {
                let s = Sampler::new(x, y, first + k, options.seed);
                let c = radiance(scene, view, lights, options, &region, x, y, &s);
                for (a, b) in px.iter_mut().zip(c) {
                    *a += b as f32;
                }
            }
        }
    };
    if threads <= 1 || bands.len() <= 1 {
        for (band, rows) in bands {
            work(band, rows);
        }
    } else {
        let queue = std::sync::Mutex::new(bands);
        std::thread::scope(|scope| {
            for _ in 0..threads.min(64) {
                scope.spawn(|| {
                    loop {
                        let next = queue.lock().ok().and_then(|mut q| q.pop());
                        let Some((band, rows)) = next else { break };
                        work(band, rows);
                    }
                });
            }
        });
    }
    film.samples += samples;
}

/// One path's light (linear RGB) and coverage for pixel (`x`, `y`).
#[allow(clippy::too_many_arguments)]
fn radiance(
    scene: &TraceScene,
    view: &TraceView,
    lights: &TraceLights,
    options: &TraceOptions,
    region: &Region,
    x: u32,
    y: u32,
    s: &Sampler,
) -> [f64; 4] {
    let (jx, jy) = s.pair(0);
    let mut ray = view.ray(region.x0 + (f64::from(x) + jx) * region.px, region.y0 + (f64::from(y) + jy) * region.px);
    let (lo, hi) = scene.bounds;
    let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-9);
    let eps = extent * 1e-7;
    let far = 1e3 * extent + 1e9 * eps;
    let mut throughput = [1.0f64; 3];
    let mut light = [0.0f64; 3];
    let mut alpha = 0.0;
    let mut dim = 1;
    for depth in 0..=options.bounces {
        let Some((_, surf)) = scene.hit(&ray, eps, far) else {
            if depth > 0 {
                light = add(light, mul(throughput, lights.sky(ray.d)));
            }
            break;
        };
        if depth == 0 {
            alpha = 1.0;
        }
        let (base, material) = scene.solids[surf.solid];
        let bsdf = Bsdf::new(&material, base, lights.gloss);
        let wo = neg(ray.d);
        let origin = add(surf.p, scale(surf.ng, eps * 4.0));
        // the lights, each through a shadow ray to a point of its disc
        for sun in &lights.suns {
            let (u, v) = s.pair(dim);
            dim += 1;
            let wi = TraceLights::toward(sun, u, v);
            if dot(surf.ng, wi) <= 0.0 {
                continue;
            }
            let f = bsdf.eval(surf.ns, wo, wi);
            if f.iter().all(|c| *c <= 0.0) || scene.occluded(&Ray { o: origin, d: wi }, eps, far) {
                continue;
            }
            light = add(light, mul(throughput, mul(f, sun.irradiance)));
        }
        if depth == options.bounces {
            break;
        }
        // on: a direction the material chooses
        let (lobe, _) = s.pair(dim);
        let (u, v) = s.pair(dim + 1);
        dim += 2;
        let Some(next) = bsdf.sample(surf.ns, wo, lobe, u, v) else { break };
        if dot(next.wi, surf.ng) <= 0.0 {
            break;
        }
        throughput = mul(throughput, next.weight);
        // Russian roulette after the first bounces: dim paths end early, the survivors count for more
        if depth >= 2 {
            let p = throughput.iter().fold(0.0f64, |m, v| m.max(*v)).min(0.95);
            let (r, _) = s.pair(dim);
            dim += 1;
            if r >= p {
                break;
            }
            throughput = scale(throughput, 1.0 / p);
        }
        ray = Ray { o: origin, d: next.wi };
    }
    let light = light.map(|c| if c.is_finite() { c.max(0.0) } else { 0.0 });
    [light[0] * alpha, light[1] * alpha, light[2] * alpha, alpha]
}
