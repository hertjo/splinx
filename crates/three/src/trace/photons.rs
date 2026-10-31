//! Caustics: light focused by glass, water and metal onto matte surfaces (the bright pattern under a glass of
//! water). Path tracing from the eye can't find them, because the lights are tiny and a path would have to hit one
//! through the glass by chance. So light is traced from the lights instead (a caustic photon map, Jensen 1996):
//!
//! 1. Photons leave each light towards the see-through and metal solids. A light is a distant disc, so photons
//!    start on a plane facing it, spread over the solids' bounds as seen from the light, each carrying an equal
//!    share of the light's power through that area.
//! 2. Each is traced through the solids: Fresnel chooses reflection or refraction at each surface of glass or water
//!    (nested bodies as the eye's rays see them), metal reflects in its colour, bodies tint by absorption.
//! 3. Where a photon that went through or off at least one of them lands on a matte surface, it is kept.
//!
//! At a matte surface the eye's path reaches, the photons within a small radius give the light focused there (a
//! density estimate with a cone filter). Shadow rays then treat glass and water as opaque: the light that passes
//! through them arrives as photons, focus and all. Deterministic: photon `i` uses its own samples.

use std::collections::HashMap;

use super::bsdf::Bsdf;
use super::light::TraceLights;
use super::media::{Media, priority};
use super::sampler::Sampler;
use super::scene::TraceScene;
use super::{Ray, add, basis, mul, neg, scale};
use crate::{MaterialKind, V3, dot, sub};

/// A photon kept on a matte surface: where, how much light (linear RGB, per unit area as a light would give it), and
/// the direction it came from.
#[derive(Clone, Copy, Debug)]
struct Photon {
    p: V3,
    power: [f64; 3],
    from: V3,
}

/// The caustic photons of a scene under its lights, in a hash grid of cells one gather radius wide.
#[derive(Clone)]
pub struct PhotonMap {
    photons: Vec<Photon>,
    cells: HashMap<(i64, i64, i64), (u32, u32)>,
    radius: f64,
}

impl std::fmt::Debug for PhotonMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PhotonMap({} photons, radius {:.3})", self.photons.len(), self.radius)
    }
}

/// Surfaces a photon may cross before it is dropped.
const MAX_BOUNCES: u32 = 16;

impl PhotonMap {
    /// Trace `count` photons from `lights` into `scene` (none when nothing there focuses light).
    pub fn build(scene: &TraceScene, lights: &TraceLights, count: u32, seed: u64) -> Option<PhotonMap> {
        Self::build_in(scene, lights, None, None, count, seed)
    }

    /// [`Self::build`] through `fog`, if any (photons dimmed by the air they cross). The lights' suns and the
    /// environment share the photons in proportion to their light: an environment's photons leave in directions drawn
    /// in proportion to its light (as its shadow rays are), each carrying L · A / (p n) for the area A it is spread
    /// over, so a sunset's sun focuses through glass like a light's.
    ///
    /// With `page` (a plane through a point, facing along a normal: the shadow catcher), a focused photon that
    /// reaches the page before any surface lands on it: the light glass and metal focus onto the page.
    pub fn build_in(
        scene: &TraceScene,
        lights: &TraceLights,
        fog: Option<super::Fog>,
        page: Option<(V3, V3)>,
        count: u32,
        seed: u64,
    ) -> Option<PhotonMap> {
        // the solids that focus light, and their bounds
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (look, b) in scene.solids.iter().zip(&scene.solid_bounds) {
            let m = look.material;
            if !(m.transparent() || m.kind == MaterialKind::Metal) || b.0[0] > b.1[0] {
                continue;
            }
            for k in 0..3 {
                lo[k] = lo[k].min(b.0[k]);
                hi[k] = hi[k].max(b.1[k]);
            }
        }
        let env_power = lights.environment.as_ref().map_or(0.0, |e| e.power() / std::f64::consts::PI);
        if lo[0] > hi[0] || (lights.suns.is_empty() && env_power <= 0.0) || count == 0 {
            return None;
        }
        let lum = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let total_power = lights.suns.iter().map(|l| lum(l.irradiance)).sum::<f64>() + env_power;
        let share_of = |p: f64| ((f64::from(count) * p / total_power.max(1e-300)).round() as u32).max(1);
        let (slo, shi) = scene.bounds;
        let extent = (0..3).map(|k| shi[k] - slo[k]).fold(0.0, f64::max).max(1e-9);
        let threads =
            if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) };
        let mut photons = Vec::new();
        let mut area_total = 0.0;
        let corners: Vec<V3> = (0..8).map(|c| [0, 1, 2].map(|k| if c >> k & 1 == 1 { hi[k] } else { lo[k] })).collect();
        // the focusing solids' bounds seen from direction `dir`: a rectangle on the plane facing it, its axes, extent
        // and where photons start (beyond the solids)
        let facing = |dir: V3| {
            let (u, v) = basis(dir);
            let (mut a0, mut a1, mut b0, mut b1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for c in &corners {
                a0 = a0.min(dot(*c, u));
                a1 = a1.max(dot(*c, u));
                b0 = b0.min(dot(*c, v));
                b1 = b1.max(dot(*c, v));
            }
            let start = corners.iter().map(|c| dot(*c, dir)).fold(f64::NEG_INFINITY, f64::max) + 0.1 * extent;
            (u, v, [a0, a1, b0, b1], start)
        };
        for (li, sun) in lights.suns.iter().enumerate() {
            let (u, v, [a0, a1, b0, b1], start) = facing(sun.dir);
            let area = (a1 - a0) * (b1 - b0);
            area_total += area;
            let n = share_of(lum(sun.irradiance));
            let share = scale(sun.irradiance, area / f64::from(n.max(1)));
            let chunk = n.div_ceil(threads as u32).max(1);
            let found: Vec<Vec<Photon>> = std::thread::scope(|sc| {
                let jobs: Vec<_> = (0..threads as u32)
                    .map(|t| {
                        sc.spawn(move || {
                            let mut out = Vec::new();
                            for i in (t * chunk)..((t + 1) * chunk).min(n) {
                                let s = Sampler::new(i, li as u32, 0, seed ^ 0x5eed_c0de);
                                let (x, y) = s.pair(0);
                                let (du, dv) = s.pair(1);
                                let o = add(add(scale(u, a0 + x * (a1 - a0)), scale(v, b0 + y * (b1 - b0))), scale(sun.dir, start));
                                let d = neg(TraceLights::toward(sun, du, dv));
                                trace(scene, Ray { o, d }, share, extent, (fog, page), &s, &mut out);
                            }
                            out
                        })
                    })
                    .collect();
                jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
            });
            photons.extend(found.into_iter().flatten());
        }
        // the environment's photons: each from a direction drawn in proportion to its light
        if env_power > 0.0 {
            let n = share_of(env_power);
            let chunk = n.div_ceil(threads as u32).max(1);
            let facing = &facing;
            let found: Vec<(Vec<Photon>, f64)> = std::thread::scope(|sc| {
                let jobs: Vec<_> = (0..threads as u32)
                    .map(|t| {
                        sc.spawn(move || {
                            let (mut out, mut areas) = (Vec::new(), 0.0);
                            for i in (t * chunk)..((t + 1) * chunk).min(n) {
                                let s = Sampler::new(i, 0xe11, 0, seed ^ 0x5eed_c0de);
                                let (a, b) = s.pair(0);
                                let Some((wi, radiance, pe)) = lights.sample_environment(a, b) else { continue };
                                if pe <= 0.0 {
                                    continue;
                                }
                                let (u, v, [a0, a1, b0, b1], start) = facing(wi);
                                let area = (a1 - a0) * (b1 - b0);
                                areas += area;
                                let (x, y) = s.pair(1);
                                let o = add(add(scale(u, a0 + x * (a1 - a0)), scale(v, b0 + y * (b1 - b0))), scale(wi, start));
                                let power = scale(radiance, area / (pe * f64::from(n)));
                                trace(scene, Ray { o, d: neg(wi) }, power, extent, (fog, page), &s, &mut out);
                            }
                            (out, areas)
                        })
                    })
                    .collect();
                jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
            });
            let mean_area: f64 = found.iter().map(|f| f.1).sum::<f64>() / f64::from(n);
            area_total += mean_area;
            photons.extend(found.into_iter().flat_map(|f| f.0));
        }
        if photons.is_empty() {
            return None;
        }
        // the gather radius: what about 40 photons would cover if they were spread evenly over the lit area
        let radius = (40.0 * area_total / (std::f64::consts::PI * f64::from(count))).sqrt().clamp(1e-4 * extent, 0.03 * extent);
        let cell = |p: V3| (p.map(|v| (v / radius).floor() as i64), ());
        photons.sort_by_key(|ph| {
            let (c, ()) = cell(ph.p);
            (c[0], c[1], c[2])
        });
        let mut cells: HashMap<(i64, i64, i64), (u32, u32)> = HashMap::new();
        for (i, ph) in photons.iter().enumerate() {
            let (c, ()) = cell(ph.p);
            let e = cells.entry((c[0], c[1], c[2])).or_insert((i as u32, i as u32));
            e.1 = i as u32 + 1;
        }
        Some(PhotonMap { photons, cells, radius })
    }

    /// How many photons were kept.
    pub fn len(&self) -> usize {
        self.photons.len()
    }

    pub fn is_empty(&self) -> bool {
        self.photons.is_empty()
    }

    /// The light the caustic photons bring to point `p` of a surface with normal `n` (linear RGB irradiance), a cone
    /// filter over the gather radius (photons nearer count more: sharper focus, Jensen's k = 1 cone).
    pub(crate) fn irradiance(&self, p: V3, n: V3) -> [f64; 3] {
        let r = self.radius;
        let c = p.map(|v| (v / r).floor() as i64);
        let mut sum = [0.0; 3];
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(&(a, b)) = self.cells.get(&(c[0] + dx, c[1] + dy, c[2] + dz)) else { continue };
                    for ph in &self.photons[a as usize..b as usize] {
                        let d = sub(ph.p, p);
                        let d2 = dot(d, d);
                        // on this surface (not one just behind it) and lit from its side
                        if d2 >= r * r || dot(d, n).abs() > 0.25 * r || dot(ph.from, n) <= 0.0 {
                            continue;
                        }
                        let w = 1.0 - d2.sqrt() / r;
                        for (acc, p) in sum.iter_mut().zip(ph.power) {
                            *acc += p * w;
                        }
                    }
                }
            }
        }
        // the cone filter's normalisation: ∫ (1 − d/r) over the disc = π r² / 3
        let norm = 3.0 / (std::f64::consts::PI * r * r);
        sum.map(|v| v * norm)
    }
}

/// Follow one photon of `power` from `ray` (through `fog`, dimmed by it); keep it where it lands on a matte surface,
/// or on the `page`, after a focusing one.
#[allow(clippy::type_complexity)]
fn trace(
    scene: &TraceScene,
    mut ray: Ray,
    mut power: [f64; 3],
    extent: f64,
    (fog, page): (Option<super::Fog>, Option<(V3, V3)>),
    s: &Sampler,
    out: &mut Vec<Photon>,
) {
    let eps = extent * 1e-7;
    let far = 4.0 * extent + 1.0;
    let mut media = Media::default();
    let mut focused = false;
    let mut channel: Option<usize> = None;
    for bounce in 0..MAX_BOUNCES {
        let hit = scene.hit(&ray, eps, far);
        // the page: a focused photon in the air reaching its plane from the front before any surface lands there
        if focused
            && media.top().is_none()
            && let Some((pp, pn)) = page
        {
            let facing = dot(ray.d, pn);
            if facing < -1e-9 {
                let tp = dot(sub(pp, ray.o), pn) / facing;
                if tp > eps && hit.as_ref().is_none_or(|h| tp < h.0) {
                    if let Some(f) = fog {
                        power = power.map(|c| c * f.transmittance(&ray, eps, tp));
                    }
                    out.push(Photon { p: ray.at(tp), power, from: neg(ray.d) });
                    return;
                }
            }
        }
        let Some((t, surf)) = hit else { return };
        if let Some(f) = fog {
            power = power.map(|c| c * f.transmittance(&ray, eps, t));
        }
        if let Some(m) = media.top() {
            let a = scene.solids[m].absorb;
            power = [0, 1, 2].map(|k| power[k] * (-a[k] * t).exp());
        }
        let look = &scene.solids[surf.solid];
        let material = look.material;
        let base = look.color_at(surf.island, surf.uv);
        let wo = neg(ray.d);
        if material.transparent() {
            let bsdf = Bsdf::new(&material, base, (0.0, 0.5));
            let Some(ior) = material.ior(channel) else { return };
            let prio = priority(&material);
            if !media.is_interface(surf.solid, prio, surf.front) {
                if surf.front {
                    media.enter(surf.solid, prio);
                } else {
                    media.leave(surf.solid);
                }
                ray = Ray { o: add(surf.p, scale(neg(surf.ng), eps * 4.0)), d: ray.d };
                continue;
            }
            // dispersive glass on either side: the photon becomes one colour (as a path from the eye does)
            let beyond = media.beyond(surf.solid, prio, surf.front);
            let here = if surf.front { media.top() } else { Some(surf.solid) };
            let ior = if channel.is_none() && [here, beyond].iter().flatten().any(|m| scene.solids[*m].material.dispersive()) {
                let (c, _) = s.pair(2 + 3 * MAX_BOUNCES);
                let k = ((c * 3.0) as usize).min(2);
                channel = Some(k);
                power = [0, 1, 2].map(|i| if i == k { 3.0 * power[i] } else { 0.0 });
                material.ior(channel).unwrap_or(ior)
            } else {
                ior
            };
            let ior_of = |m: usize| scene.solids[m].material.ior(channel).unwrap_or(1.0);
            let n_here = if surf.front { here.map_or(1.0, ior_of) } else { ior };
            let n_there = beyond.map_or(1.0, ior_of);
            let (choice, _) = s.pair(2 + bounce);
            let next = if bsdf.frost > 0.0 {
                // frosted: the photon leaves off a rough microfacet (the caustic blurs)
                let (u, v) = s.pair(2 + MAX_BOUNCES + bounce);
                let Some(next) = Bsdf::sample_rough_interface(surf.ns, wo, n_here / n_there, bsdf.frost, choice, u, v) else { return };
                power = power.map(|c| c * next.weight[0]);
                next
            } else {
                let Some(next) = Bsdf::sample_interface(surf.ns, wo, n_here / n_there, choice) else { return };
                next
            };
            let through = dot(next.wi, surf.ng) < 0.0;
            if through {
                if surf.front {
                    media.enter(surf.solid, prio);
                } else {
                    media.leave(surf.solid);
                }
            }
            focused = true;
            let side = if through { neg(surf.ng) } else { surf.ng };
            ray = Ray { o: add(surf.p, scale(side, eps * 4.0)), d: next.wi };
            continue;
        }
        if material.kind == MaterialKind::Metal {
            let d = if material.rough().is_some() {
                // a rough metal: off a microfacet its roughness chooses, in its colour
                let (u, v) = s.pair(2 + MAX_BOUNCES + bounce);
                let Some(next) = Bsdf::new(&material, base, (0.0, 0.5)).sample(surf.ns, wo, 0.0, u, v) else { return };
                power = mul(power, next.weight);
                next.wi
            } else {
                // a mirror in its colour (its blur is left to the gather radius)
                power = mul(power, base);
                add(ray.d, scale(surf.ns, -2.0 * dot(ray.d, surf.ns)))
            };
            if dot(d, surf.ng) <= 0.0 {
                return;
            }
            focused = true;
            ray = Ray { o: add(surf.p, scale(surf.ng, eps * 4.0)), d };
            continue;
        }
        // a matte or plastic surface: the photon stays here if light was focused on its way
        if focused && dot(wo, surf.ng) > 0.0 {
            out.push(Photon { p: surf.p, power, from: wo });
        }
        return;
    }
}
