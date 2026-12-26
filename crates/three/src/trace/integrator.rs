//! The path tracer: from the eye into the scene, at each surface light gathered from the lights directly (with
//! a shadow ray each) and the path continued in a direction its material chooses, until it leaves for the sky,
//! is absorbed, or reaches the bounce limit.

use super::bsdf::Bsdf;
use super::film::{Film, Px, Region};
use super::light::TraceLights;
use super::media::{Media, priority};
use super::photons::PhotonMap;
use super::sampler::Sampler;
use super::scene::TraceScene;
use super::subsurface;
use super::view::TraceView;
use super::{Ray, add, mul, neg, scale};
use crate::{Material, V3, dot};

/// How a render runs.
#[derive(Clone, Debug)]
pub struct TraceOptions {
    /// Light bounces after the first surface (0: direct light only).
    pub bounces: u32,
    /// Varies the noise pattern; the same seed gives the same pixels.
    pub seed: u64,
    /// Worker threads (0: one per core but one, at least one).
    pub threads: usize,
    /// A wall that shows only the shadows falling on it (the page behind the solids).
    pub catcher: Option<Catcher>,
    /// Light focused by glass, water and metal ([`PhotonMap::build`]): with it, shadow rays treat see-through
    /// solids as opaque and the photons bring the light that passes through them.
    pub caustics: Option<std::sync::Arc<PhotonMap>>,
    /// Air that scatters light (haze, light rays), over the scene's surfaces.
    pub fog: Option<super::Fog>,
}

impl Default for TraceOptions {
    fn default() -> Self {
        TraceOptions { bounces: 3, seed: 0, threads: 0, catcher: None, caustics: None, fog: None }
    }
}

/// A shadow catcher: an invisible plane through `point` facing `normal` (both in the scene's space) on which
/// the solids' shadows show, `darkness` (0–1) dark where no light reaches it at all.
#[derive(Clone, Copy, Debug)]
pub struct Catcher {
    pub point: crate::V3,
    pub normal: crate::V3,
    pub darkness: f64,
    /// The light (luminance) an environment gives it, unshadowed (see `TraceLights::environment_irradiance`; 0
    /// without one).
    pub environment: f64,
}

/// What the eye's ray met first, for the denoiser: the surface's colour (linear), its normal and its distance.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Guide {
    pub albedo: [f64; 3],
    pub normal: crate::V3,
    pub depth: f64,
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
        0 => crate::worker_threads(),
        n => n,
    };
    let bands: Vec<(usize, &mut [Px])> = film.sum.chunks_mut(BAND * w).enumerate().collect();
    let work = |band: usize, rows: &mut [Px]| {
        for (i, px) in rows.iter_mut().enumerate() {
            let (x, y) = ((i % w) as u32, (band * BAND + i / w) as u32);
            for k in 0..samples {
                let s = Sampler::new(x, y, first + k, options.seed);
                let (c, guide) = radiance(scene, view, lights, options, &region, x, y, &s);
                for (a, b) in px.light.iter_mut().zip(c) {
                    *a += b as f32;
                }
                if let Some(g) = guide {
                    for k in 0..3 {
                        px.albedo[k] += g.albedo[k] as f32;
                        px.normal[k] += g.normal[k] as f32;
                    }
                    px.depth += g.depth as f32;
                    px.hits += 1.0;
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

/// The colours (sRGB, straight, with coverage: as [`Film::rgba8_straight`] shows them) at points of the art plane, each a
/// small square of the given side, from `samples` camera paths a point. Every point uses the same random numbers, so
/// neighbouring points err the same way and their colours vary as smoothly as the light does.
pub fn probe(
    scene: &TraceScene,
    view: &TraceView,
    lights: &TraceLights,
    options: &TraceOptions,
    at: &[(crate::P2, f64)],
    samples: u32,
) -> Vec<[f64; 4]> {
    let threads = if options.threads == 0 { crate::worker_threads() } else { options.threads };
    let mut out = vec![[0.0; 4]; at.len()];
    if samples == 0 {
        return out;
    }
    let one = |(p, side): (crate::P2, f64)| -> [f64; 4] {
        let region = Region { x0: p[0] - side / 2.0, y0: p[1] - side / 2.0, px: side, w: 1, h: 1 };
        let mut sum = [0.0f64; 4];
        for k in 0..samples {
            let (c, _) = radiance(scene, view, lights, options, &region, 0, 0, &Sampler::new(0, 0, k, options.seed));
            if c.iter().all(|v| v.is_finite()) {
                (0..4).for_each(|i| sum[i] += c[i] / f64::from(samples));
            }
        }
        super::film::shown(sum.map(|v| v as f32)).map(f64::from)
    };
    // (few points a piece: some paths, into glass or between mirrors, take much longer than others)
    let size = at.len().div_ceil(threads.max(1) * 8).max(1);
    if threads <= 1 || at.len() <= 1 {
        out.iter_mut().zip(at).for_each(|(o, a)| *o = one(*a));
        return out;
    }
    {
        let queue = std::sync::Mutex::new(out.chunks_mut(size).zip(at.chunks(size)));
        std::thread::scope(|scope| {
            for _ in 0..threads.min(64) {
                scope.spawn(|| {
                    loop {
                        let next = queue.lock().ok().and_then(|mut q| q.next());
                        let Some((out, at)) = next else { break };
                        out.iter_mut().zip(at).for_each(|(o, a)| *o = one(*a));
                    }
                });
            }
        });
    }
    out
}

/// One path's light (linear RGB) and coverage for pixel (`x`, `y`). Coverage is what of the background the
/// pixel hides: a path that only ever passed straight through see-through solids and left the scene shows the
/// page behind (less coverage), tinted paths elsewhere show what they met.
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
) -> ([f64; 4], Option<Guide>) {
    let (jx, jy) = s.pair(0);
    // through the lens at a point of its own: spread evenly over the pixel's samples (smooth blur), independent of
    // where in the pixel the ray starts (so the two don't move together)
    let lens = s.halton(LENS_DIM);
    let ray = view.ray_through_lens(region.x0 + (f64::from(x) + jx) * region.px, region.y0 + (f64::from(y) + jy) * region.px, lens);
    let (lo, hi) = scene.bounds;
    let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-9);
    let eps = extent * 1e-7;
    let far = 1e3 * extent + 1e9 * eps;
    let start = Path {
        ray,
        throughput: [1.0; 3],
        light: [0.0; 3],
        alpha: 0.0,
        straight: true,
        media: Media::default(),
        dim: 1,
        passes: 0,
        depth: 0,
        guide: None,
        rough: false,
        last_pdf: 0.0,
        specular: true,
        channel: None,
        after_fog: false,
    };
    let (px, guide, _) = follow(scene, lights, options, s, (eps, far), start);
    (px, guide)
}

/// Where a path is and what it has gathered, as it goes from surface to surface.
#[derive(Clone, Copy)]
struct Path {
    ray: Ray,
    throughput: [f64; 3],
    light: [f64; 3],
    alpha: f64,
    /// still on a straight path through see-through solids from the eye (the page shows where it leaves)
    straight: bool,
    /// the see-through bodies the path is inside (the one filling where it is absorbs)
    media: Media,
    dim: u32,
    /// see-through surfaces don't count against the bounce limit, up to a point (a glass's two walls, front and back)
    passes: u32,
    depth: u32,
    guide: Option<Guide>,
    /// the path has scattered off a matte or glossy surface (not only through glass and off mirrors)
    rough: bool,
    /// how the path's last direction was chosen: the density the surface chose it with, or by a mirror or glass
    /// (`specular`: nothing else could have found what it meets); a glowing surface it meets weighs its light by them
    last_pdf: f64,
    specular: bool,
    /// the one colour the path carries since it passed through dispersive glass (None: all three)
    channel: Option<usize>,
    /// its last turn was a scattering in fog (whose light from glowing surfaces the fog's own estimate counts)
    after_fog: bool,
}

/// Follow `path` to its end: its light (linear, premultiplied) and coverage, the denoiser's guide, and, for a path of
/// one colour (dispersion split it) that left straight through see-through solids, how much of its colour came
/// through (the colours' paths are put back together from it: see where they split).
fn follow(
    scene: &TraceScene,
    lights: &TraceLights,
    options: &TraceOptions,
    s: &Sampler,
    (eps, far): (f64, f64),
    path: Path,
) -> ([f64; 4], Option<Guide>, Option<f64>) {
    let Path {
        mut ray,
        mut throughput,
        mut light,
        mut alpha,
        mut straight,
        mut media,
        mut dim,
        mut passes,
        mut depth,
        mut guide,
        mut rough,
        mut last_pdf,
        mut specular,
        channel,
        mut after_fog,
    } = path;
    let mut transmitted = None;
    while depth <= options.bounces {
        // the path as this step finds it (dispersive glass replays the step once per colour)
        let start = Path { ray, throughput, light, alpha, straight, media, dim, passes, depth, guide, rough, last_pdf, specular, channel, after_fog };
        let hit = scene.hit(&ray, eps, far);
        // the eye's ray meets the shadow catcher before any solid: the shadow there, and nothing else
        if depth == 0
            && passes == 0
            && let Some(c) = options.catcher
            && let Some(at) = catcher_hit(&c, &ray, hit.as_ref().map_or(far, |h| h.0))
        {
            let shade = shadow_on(scene, lights, &c, at, (eps, far), options.caustics.as_deref(), s, dim);
            let depth = dot(crate::sub(at, ray.o), ray.d);
            return ([0.0, 0.0, 0.0, (c.darkness * shade).clamp(0.0, 1.0)], Some(Guide { albedo: [1.0; 3], normal: c.normal, depth }), None);
        }
        // fog: on the way to the surface, or out of the scene (in the air, not inside a body), the light may
        // scatter in it first. The flight is drawn from the fog's free-flight distribution; past the surface (or
        // the fog's box), it got there unscattered.
        if let Some(fog) = options.fog
            && media.top().is_none()
            && let Some(span) = fog.span(&ray, eps, hit.as_ref().map_or(far, |h| h.0))
        {
            // the glowing surfaces' light scattered in the fog along this segment, from a point drawn by angle as
            // seen from a point of them (equiangular sampling: densest where the ray passes the light)
            if !scene.emitters.is_empty() {
                let (a, b) = s.random(dim);
                let (c, xi) = s.random(dim + 1);
                dim += 2;
                if let Some(q) = scene.emitters.sample(&scene.solids, a, b, c) {
                    let (t, pdf_t) = super::Fog::equiangular(&ray, span, q.p, xi);
                    let x = ray.at(t);
                    let to = crate::sub(q.p, x);
                    let dist2 = dot(to, to);
                    let dist = dist2.sqrt();
                    let wi = scale(to, 1.0 / dist.max(1e-300));
                    let cos_l = dot(q.n, wi).abs();
                    if dist > 0.0 && cos_l > 1e-6 && pdf_t > 0.0 {
                        let shadow = Ray { o: x, d: wi };
                        let reach = dist * (1.0 - 1e-6) - 4.0 * eps;
                        let pass = if options.caustics.is_some() {
                            if scene.bvh.occluded(&shadow, eps, reach) { [0.0; 3] } else { [1.0; 3] }
                        } else {
                            scene.transmittance(&shadow, eps, reach)
                        };
                        // fog from the segment's start to the point, and from the point to the light
                        let fade = fog.transmittance(&ray, span.0, t) * fog.transmittance(&shadow, 0.0, reach);
                        let k = fog.sigma_at(x) * fog.phase(dot(wi, ray.d)) * fade * cos_l / (dist2 * q.pdf_area * pdf_t);
                        let e = [0, 1, 2].map(|c| throughput[c] * fog.albedo[c] * q.radiance[c] * pass[c] * k);
                        light = add(light, clamp_bounced(e, rough));
                    }
                }
            }
            let (xi, _) = s.random(dim);
            dim += 1;
            if let Some(tf) = fog.flight(&ray, span, xi) {
                let x = ray.at(tf);
                if depth == 0 && passes == 0 {
                    alpha = 1.0;
                }
                straight = false;
                throughput = mul(throughput, fog.albedo);
                // the lights, scattered towards the path by the phase function (the angle between the way the
                // light goes and the way the path came)
                let d = ray.d;
                let phase = |wi: V3| [fog.phase(dot(wi, d)); 3];
                let density = |wi: V3| fog.phase(dot(wi, d));
                // (glowing surfaces: the equiangular estimate above counts their light scattered in the fog)
                light = add(
                    light,
                    direct(scene, lights, options, (x, None, false), (&phase, Some(&density)), (throughput, rough, 1.0), s, &mut dim, (eps, far)),
                );
                if depth == options.bounces {
                    break;
                }
                let (u, v) = s.random(dim);
                dim += 1;
                let wi = fog.sample_phase(d, u, v);
                last_pdf = fog.phase(dot(wi, d));
                specular = false;
                rough = true;
                after_fog = true;
                ray = Ray { o: x, d: wi };
                depth += 1;
                continue;
            }
        }
        let Some((t, mut surf)) = hit else {
            if straight && let Some(c) = channel {
                // one colour of a split path: what of it came through, for the colours to be put back together; its
                // coverage comes from all three there
                transmitted = Some(throughput[c].clamp(0.0, 1.0));
                alpha = 0.0;
            } else if straight {
                // The page behind shows through, tinted by the glass: over a white page the pixel should show
                // `throughput` itself. Premultiplied, that is coverage 1 − min(throughput) and light
                // throughput − min(throughput) (exact over white, close over light pages).
                let least = throughput.iter().fold(1.0f64, |m, v| m.min(*v)).clamp(0.0, 1.0);
                alpha = 1.0 - least;
                light = [0, 1, 2].map(|k| light[k].max(0.0) + (throughput[k] - least).max(0.0));
            } else {
                // the surroundings; an environment's light weighed against the shadow rays sent to it, unless only a
                // mirror or glass could have led here
                let w = if specular || lights.environment.is_none() {
                    1.0
                } else {
                    let pe = lights.environment_pdf(ray.d);
                    last_pdf * last_pdf / (last_pdf * last_pdf + pe * pe).max(1e-300)
                };
                light = add(light, clamp_bounced(scale(mul(throughput, lights.sky(ray.d)), w), rough));
            }
            if depth == 0 && passes == 0 {
                alpha = 0.0;
            }
            break;
        };
        if let Some(m) = media.top() {
            let absorb = scene.solids[m].absorb;
            throughput = [0, 1, 2].map(|k| throughput[k] * (-absorb[k] * t).exp());
        }
        if depth == 0 && passes == 0 {
            alpha = 1.0;
        }
        let look = &scene.solids[surf.solid];
        let (mut base, mut material) = (look.surface_at(surf.rgb, surf.island, surf.uv), look.material);
        // fine surface detail: the shading normal tilted by the pattern's slope (kept facing out), the colour
        // deeper in its low parts, the roughness varied (high parts worn glossier)
        if let Some(d) = material.detail {
            let h = d.height(surf.p);
            let ns = d.bumped(surf.ns, surf.p);
            if dot(ns, surf.ng) > 0.05 {
                surf.ns = ns;
            }
            let c = d.color.clamp(0.0, 1.0);
            base = base.map(|b| b * (1.0 - c * (1.0 - h)));
            if d.roughness > 0.0 {
                let r = material.rough().unwrap_or(0.35);
                material.roughness = Some((r + d.roughness.clamp(0.0, 1.0) * (0.5 - h)).clamp(0.0, 1.0));
            }
        }
        // a metallic-roughness map: the roughness here, and metal or not, drawn by the metalness here (the BSDF of
        // glTF's model is the mix of the two by metalness; choosing one by it gives the same light on average)
        if let Some(m) = look.surface.as_ref()
            && matches!(material.kind, crate::MaterialKind::Metal | crate::MaterialKind::Plastic)
            && let Some((metal, r)) = m.metal_rough_at(surf.uv, material.rough().unwrap_or(0.5))
        {
            material.roughness = Some(r);
            material.kind = if metal >= 1.0 {
                crate::MaterialKind::Metal
            } else if metal <= 0.0 {
                crate::MaterialKind::Plastic
            } else {
                let (pick, _) = s.pair(dim);
                dim += 1;
                if pick < metal { crate::MaterialKind::Metal } else { crate::MaterialKind::Plastic }
            };
        }
        if depth == 0 && passes == 0 {
            guide = Some(Guide { albedo: base, normal: surf.ns, depth: t });
        }
        // an occlusion map: the share of the light from all round (the surroundings, light bounced off other surfaces)
        // that reaches this point
        let occlusion = look.surface.as_ref().map_or(1.0, |m| m.occlusion_at(surf.uv));
        let mut bsdf = Bsdf::new(&material, base, lights.gloss);
        let mut wo = neg(ray.d);
        // a glowing surface: its light, all of it when only a mirror or glass could have led here, else weighed
        // against the shadow rays sent to it (the power heuristic between the two ways of finding it)
        let le = look.emit_at(surf.uv);
        if le.iter().any(|c| *c > 0.0) && !after_fog {
            let w = if specular {
                1.0
            } else {
                let pl = scene.emitters.pdf_area(&scene.solids, surf.solid) * t * t / dot(surf.ng, wo).abs().max(1e-9);
                last_pdf * last_pdf / (last_pdf * last_pdf + pl * pl).max(1e-300)
            };
            light = add(light, clamp_bounced(scale(mul(throughput, le), w), rough));
        }
        if let Some(ior) = material.ior(channel) {
            let prio = priority(&material);
            passes += 1;
            if passes > 24 {
                break;
            }
            // inside a body that outranks this one: no surface here, only a note that the path went in or out
            if !media.is_interface(surf.solid, prio, surf.front) {
                if surf.front {
                    media.enter(surf.solid, prio);
                } else {
                    media.leave(surf.solid);
                }
                ray = Ray { o: add(surf.p, scale(neg(surf.ng), eps * 4.0)), d: ray.d };
                continue;
            }
            // a real surface. Dispersive glass on either side bends each colour its own way: the path goes on as one
            // colour, chosen here at random (three times as much of it, as the others drop out)
            let beyond = media.beyond(surf.solid, prio, surf.front);
            let here = if surf.front { media.top() } else { Some(surf.solid) };
            if channel.is_none()
                && [here, beyond].iter().flatten().any(|m| scene.solids[*m].material.dispersive())
                && splits(scene, surf.ns, wo, (here, beyond))
            {
                // the colours part here: the step replayed for each of the three, each its own path on from here
                // (red bending least, blue most), their light added. No colour is chosen at random, so a pixel's
                // colours always add up and no grain of colour is left to average away.
                let (mut sum, mut cover, mut first) = ([0.0; 3], 0.0f64, None);
                let mut through = [None; 3];
                for (k, slot) in through.iter_mut().enumerate() {
                    let sub = Path {
                        channel: Some(k),
                        throughput: [0, 1, 2].map(|i| if i == k { start.throughput[i] } else { 0.0 }),
                        light: if k == 0 { start.light } else { [0.0; 3] },
                        dim: start.dim + 4093 * (k as u32 + 1),
                        ..start
                    };
                    let (px, g, t) = follow(scene, lights, options, s, (eps, far), sub);
                    sum = add(sum, [px[0], px[1], px[2]]);
                    cover = cover.max(px[3]);
                    *slot = t;
                    if k == 0 {
                        first = g;
                    }
                }
                // the colours that came straight through show the page, tinted, as one path would: coverage from
                // the least of the three (a colour that met something lets nothing of the page through), light from
                // what each lets through beyond that (premultiplied, as below)
                if through.iter().any(Option::is_some) {
                    let least = through.iter().map(|t| t.unwrap_or(0.0)).fold(1.0f64, f64::min).clamp(0.0, 1.0);
                    cover = cover.max(1.0 - least);
                    for (k, t) in through.iter().enumerate() {
                        if let Some(t) = t {
                            sum[k] += (t - least).max(0.0);
                        }
                    }
                }
                return ([sum[0], sum[1], sum[2], cover], first.or(start.guide), None);
            }
            // the indices on its two sides
            let n_here = if surf.front { here.map_or(1.0, |m| ior_of(scene, m, channel)) } else { ior };
            let n_there = beyond.map_or(1.0, |m| ior_of(scene, m, channel));
            let (choice, _) = s.pair(dim);
            dim += 1;
            specular = true;
            let next = if bsdf.frost > 0.0 {
                // frosted: off a rough interface, the light scattered (a strongly frosted body no longer shows the
                // page behind sharp, but the light round it)
                let (u, v) = s.pair(dim);
                dim += 1;
                let Some(next) = Bsdf::sample_rough_interface(surf.ns, wo, n_here / n_there, bsdf.frost, choice, u, v) else { break };
                throughput = mul(throughput, next.weight);
                if bsdf.frost > 0.01 {
                    straight = false;
                    rough = true;
                }
                next
            } else {
                let Some(next) = Bsdf::sample_interface(surf.ns, wo, n_here / n_there, choice) else { break };
                next
            };
            let through = dot(next.wi, surf.ng) < 0.0;
            if through {
                if surf.front {
                    media.enter(surf.solid, prio);
                } else {
                    media.leave(surf.solid);
                }
            } else {
                straight = false;
                depth += 1;
            }
            let side = if through { neg(surf.ng) } else { surf.ng };
            ray = Ray { o: add(surf.p, scale(side, eps * 4.0)), d: next.wi };
            continue;
        }
        straight = false;
        // a translucent body (wax, jade, skin): this share of the light goes in, scatters inside and leaves
        // elsewhere; the path follows it to where it leaves and goes on from there as from a matte white surface
        // (its colour came from the walk)
        let translucent = material.translucent();
        if translucent > 0.0 {
            let (pick, _) = s.pair(dim);
            dim += 1;
            if pick < translucent {
                // the coat's glint where the light goes in (plastic)
                let coat = |wi: V3| bsdf.eval_coat(surf.ns, wo, wi);
                let at = (add(surf.p, scale(surf.ng, eps * 4.0)), Some(surf.ng), true);
                light = add(light, direct(scene, lights, options, at, (&coat, None), (throughput, rough, 1.0), s, &mut dim, (eps, far)));
                let Some(walk) = subsurface::walk(scene, &surf, base, material.scatter.max(1e-3), s, &mut dim, eps) else { break };
                throughput = mul(throughput, walk.weight);
                surf = walk.exit;
                base = [1.0; 3];
                bsdf = Bsdf::new(&Material::of(crate::MaterialKind::Matte), base, lights.gloss);
                wo = surf.ns;
                rough = true;
            }
        }
        // the lights, each through a shadow ray to a point of its disc
        let whole = |wi: V3| bsdf.eval(surf.ns, wo, wi);
        let density = |wi: V3| bsdf.pdf(surf.ns, wo, wi);
        let at = (add(surf.p, scale(surf.ng, eps * 4.0)), Some(surf.ng), true);
        light = add(light, direct(scene, lights, options, at, (&whole, Some(&density)), (throughput, rough, occlusion), s, &mut dim, (eps, far)));
        let origin = add(surf.p, scale(surf.ng, eps * 4.0));
        // caustics: the focused light photons brought here, as the surface's diffuse part sees it
        if let Some(map) = &options.caustics
            && !matches!(material.kind, crate::MaterialKind::Metal)
        {
            let e = map.irradiance(surf.p, surf.ng);
            let diffuse = base.map(|b| b / std::f64::consts::PI);
            light = add(light, mul(throughput, mul(diffuse, e)));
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
        throughput = scale(mul(throughput, next.weight), occlusion);
        rough = true;
        last_pdf = bsdf.pdf(surf.ns, wo, next.wi);
        specular = false;
        after_fog = false;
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
        depth += 1;
    }
    let light = light.map(|c| if c.is_finite() { c.max(0.0) } else { 0.0 });
    // premultiplied: the light already is what the covered part adds
    ([light[0], light[1], light[2], alpha], guide, transmitted)
}

/// A surface's scattering towards the path as [`direct`] reads it: its BSDF × cosine for a direction, and the density
/// it chooses a direction with (when glowing surfaces should be weighed against it).
type Scatter<'a> = (&'a dyn Fn(V3) -> [f64; 3], Option<&'a dyn Fn(V3) -> f64>);

/// The sampler's dimension the lens point is drawn from.
const LENS_DIM: u32 = 0x4c45_4e53;

/// Red and blue leaving a dispersive surface less than this far apart (radians, about a quarter of a degree) aren't
/// told apart: the path stays white rather than splitting into one colour (which costs samples to average out).
const SPLIT_ANGLE: f64 = 0.0045;

/// Would red and blue refract visibly apart at this surface (normal `n`, light from `wo`, the bodies `here` and
/// `beyond` on its two sides)? Where light enters near head-on they don't: most of a glass's surface, kept white, and
/// only where dispersion shows (steep ways out, the fire, rainbow caustics) does the path split.
fn splits(scene: &TraceScene, n: V3, wo: V3, (here, beyond): (Option<usize>, Option<usize>)) -> bool {
    let ior = |m: Option<usize>, c: usize| m.map_or(1.0, |m| ior_of(scene, m, Some(c)));
    let way = |c: usize| Bsdf::refracted(n, wo, ior(here, c) / ior(beyond, c));
    match (way(0), way(2)) {
        (Some(r), Some(b)) => dot(r, b).clamp(-1.0, 1.0).acos() > SPLIT_ANGLE,
        // one colour reflected totally, the other through: they part
        (None, Some(_)) | (Some(_), None) => true,
        (None, None) => false,
    }
}

/// The light the suns bring to `surf` towards `wo`, by `eval` (BSDF × cosine), each through a shadow ray to a point of
/// its disc, the path's (`throughput`, `rough`) applied, the environment's dimmed by the surface's `occlusion`; with
/// the surface's sampling density `pdf`, also the light of a point of the glowing surfaces, weighed against the
/// surface finding it itself (power heuristic).
#[allow(clippy::too_many_arguments)]
fn direct(
    scene: &TraceScene,
    lights: &TraceLights,
    options: &TraceOptions,
    (origin, ng, glowing): (V3, Option<V3>, bool),
    (eval, pdf): Scatter<'_>,
    (throughput, rough, occlusion): ([f64; 3], bool, f64),
    s: &Sampler,
    dim: &mut u32,
    (eps, far): (f64, f64),
) -> [f64; 3] {
    let mut light = [0.0; 3];
    // facing the way the light comes from (a fog particle, with no surface, takes light from all round)
    let facing = |wi: V3| ng.is_none_or(|n| dot(n, wi) > 0.0);
    for sun in &lights.suns {
        let (u, v) = s.pair(*dim);
        *dim += 1;
        let wi = TraceLights::toward(sun, u, v);
        if !facing(wi) {
            continue;
        }
        let f = eval(wi);
        if f.iter().all(|c| *c <= 0.0) {
            continue;
        }
        let shadow = Ray { o: origin, d: wi };
        let pass = if options.caustics.is_some() {
            if scene.bvh.occluded(&shadow, eps, far) { [0.0; 3] } else { [1.0; 3] }
        } else {
            scene.transmittance(&shadow, eps, far)
        };
        let pass = scale(pass, fogged(options, &shadow, far));
        light = add(light, clamp_bounced(mul(throughput, mul(mul(f, sun.irradiance), pass)), rough));
    }
    // the environment: a direction drawn in proportion to its light, weighed against the surface finding it itself
    if let Some(pdf) = pdf
        && lights.environment.is_some()
    {
        let (a, b) = s.pair(*dim);
        *dim += 1;
        if let Some((wi, radiance, pe)) = lights.sample_environment(a, b)
            && pe > 0.0
            && facing(wi)
        {
            let f = eval(wi);
            if f.iter().any(|c| *c > 0.0) {
                let shadow = Ray { o: origin, d: wi };
                let pass = if options.caustics.is_some() {
                    if scene.bvh.occluded(&shadow, eps, far) { [0.0; 3] } else { [1.0; 3] }
                } else {
                    scene.transmittance(&shadow, eps, far)
                };
                let pass = scale(pass, fogged(options, &shadow, far));
                let pb = pdf(wi);
                let w = pe * pe / (pe * pe + pb * pb).max(1e-300);
                let e = mul(mul(f, radiance), pass).map(|c| c * w * occlusion / pe);
                light = add(light, clamp_bounced(mul(throughput, e), rough));
            }
        }
    }
    if let Some(pdf) = pdf
        && glowing
        && !scene.emitters.is_empty()
    {
        let (pick, _) = s.pair(*dim);
        let (u, v) = s.pair(*dim + 1);
        *dim += 2;
        if let Some(q) = scene.emitters.sample(&scene.solids, pick, u, v) {
            let to = crate::sub(q.p, origin);
            let dist2 = dot(to, to);
            let dist = dist2.sqrt();
            let wi = scale(to, 1.0 / dist.max(1e-300));
            let cos_l = dot(q.n, wi).abs();
            if dist > 0.0 && cos_l > 1e-6 && facing(wi) {
                let f = eval(wi);
                if f.iter().any(|c| *c > 0.0) {
                    let shadow = Ray { o: origin, d: wi };
                    let reach = dist * (1.0 - 1e-6) - 4.0 * eps;
                    let pass = if options.caustics.is_some() {
                        if scene.bvh.occluded(&shadow, eps, reach) { [0.0; 3] } else { [1.0; 3] }
                    } else {
                        scene.transmittance(&shadow, eps, reach)
                    };
                    let pass = scale(pass, fogged(options, &shadow, reach));
                    // the point's density per solid angle, and the share of the light this way of finding it takes
                    let pl = q.pdf_area * dist2 / cos_l;
                    let pb = pdf(wi);
                    let w = pl * pl / (pl * pl + pb * pb).max(1e-300);
                    let e = mul(mul(f, q.radiance), pass).map(|c| c * w / pl.max(1e-300));
                    light = add(light, clamp_bounced(mul(throughput, e), rough));
                }
            }
        }
    }
    light
}

/// The share of light the fog lets through along `ray` up to `tmax` (1 without fog).
fn fogged(options: &TraceOptions, ray: &Ray, tmax: f64) -> f64 {
    options.fog.map_or(1.0, |f| f.transmittance(ray, 0.0, tmax))
}

/// Where `ray` meets the catcher's plane from its front, if nearer than `before`.
fn catcher_hit(c: &Catcher, ray: &Ray, before: f64) -> Option<crate::V3> {
    let facing = dot(ray.d, c.normal);
    if facing >= -1e-9 {
        return None;
    }
    let t = dot(crate::sub(c.point, ray.o), c.normal) / facing;
    (t > 0.0 && t < before).then(|| ray.at(t))
}

/// How much of the lights' light a point of the catcher misses (0: fully lit, 1: in full shadow), each light
/// weighted by how much it lights the wall, through one shadow ray to a point of its disc (soft edges).
/// With `caustics`, glass and water block the light like any solid and the photons they focus onto the page give it
/// back: a glass's shadow with its bright caustic inside.
#[allow(clippy::too_many_arguments)]
fn shadow_on(
    scene: &TraceScene,
    lights: &TraceLights,
    c: &Catcher,
    p: crate::V3,
    (eps, far): (f64, f64),
    caustics: Option<&PhotonMap>,
    s: &Sampler,
    mut dim: u32,
) -> f64 {
    let o = add(p, scale(c.normal, eps * 4.0));
    let lum = |e: [f64; 3]| 0.2126 * e[0] + 0.7152 * e[1] + 0.0722 * e[2];
    let total: f64 =
        lights.suns.iter().filter(|l| dot(l.dir, c.normal) > 0.0).map(|l| lum(l.irradiance) * dot(l.dir, c.normal)).sum::<f64>() + c.environment;
    if total <= 0.0 {
        return 0.0;
    }
    // what of the light passes the solids: with caustics, glass blocks it too (its focused light comes as photons)
    let through = |r: &Ray| {
        if caustics.is_some() { if scene.bvh.occluded(r, eps, far) { [0.0; 3] } else { [1.0; 3] } } else { scene.transmittance(r, eps, far) }
    };
    let mut missed = 0.0;
    for sun in &lights.suns {
        let (u, v) = s.pair(dim);
        dim += 1;
        let wi = TraceLights::toward(sun, u, v);
        let facing = dot(wi, c.normal);
        if facing <= 0.0 {
            continue;
        }
        let pass = through(&Ray { o, d: wi });
        missed += lum(sun.irradiance) * facing * (1.0 - lum(pass).clamp(0.0, 1.0));
    }
    // the environment's light: a direction drawn in proportion to it, what the solids keep of it from there
    if c.environment > 0.0 {
        let (a, b) = s.random(dim);
        if let Some((wi, radiance, pe)) = lights.sample_environment(a, b)
            && pe > 0.0
        {
            let facing = dot(wi, c.normal);
            if facing > 0.0 {
                let pass = through(&Ray { o, d: wi });
                missed += lum(radiance) * facing * (1.0 - lum(pass).clamp(0.0, 1.0)) / pe;
            }
        }
    }
    // the light glass and metal focus onto the page here
    if let Some(map) = caustics {
        missed -= lum(map.irradiance(p, c.normal));
    }
    (missed / total).clamp(0.0, 1.0)
}

/// The refractive index of see-through solid `m`.
fn ior_of(scene: &TraceScene, m: usize, channel: Option<usize>) -> f64 {
    scene.solids[m].material.ior(channel).unwrap_or(1.0)
}

/// Light a single path brings after scattering off a matte or glossy surface at most this bright (linear, per channel's largest).
/// A rare path that finds a softbox or the sun's disc through a bounce would otherwise paint a lone bright pixel (a
/// "firefly") that thousands of samples take to average away; clamping it trades a trace of the brightest indirect
/// light for a clean image, as production renderers do. Paths that only went through glass and off mirrors aren't
/// clamped: their highlights stay as bright as they are.
const BOUNCED_MAX: f64 = 1.5;

fn clamp_bounced(c: [f64; 3], rough: bool) -> [f64; 3] {
    let m = c.iter().fold(0.0f64, |m, v| m.max(*v));
    if !rough || m <= BOUNCED_MAX || !m.is_finite() {
        return c;
    }
    let k = BOUNCED_MAX / m;
    c.map(|v| v * k)
}
