//! A 3D effect drawn ray traced (`render: "raytraced"`): the solid, or a scene's solids and flat art, as a scene for
//! the ray tracer, with the camera, lights and materials the vector drawing uses, so switching modes changes the
//! realism, not the picture. Its `shadow` wall becomes a shadow catcher: the page shows the solids' shadows. The
//! renderer draws it at the screen's resolution and refines it over the frames ([`RayJob`]).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use splinx_doc::Node;
use splinx_geom::Rect;
use splinx_three::trace::{Catcher, PhotonMap, TraceLights, TraceOptions, TraceScene, TraceSolid, TraceView};
use splinx_three::{Material, MaterialKind};

use super::{Member, SCENE, base_color, build, is_three_d, map_arts, num, outline, pivot_of, scene_frame, scene_members, view};

/// Scenes kept for the latest few solids (a turn only moves the camera: the scene stays).
const KEEP: usize = 4;

/// What the renderer needs to draw a ray-traced solid.
#[derive(Clone)]
pub struct RayJob {
    pub scene: Arc<TraceScene>,
    pub view: TraceView,
    pub lights: TraceLights,
    /// How to trace it, without the light glass, water and metal focus ([`Self::with_caustics`] adds it).
    pub options: TraceOptions,
    /// The photons that light needs, not traced yet: half a million of them take many frames' time, so a view that is
    /// being turned or lit is drawn without.
    pub focused: Option<Focused>,
    /// Where the solid shows on the page (its projection's bounds).
    pub bounds: Rect,
    /// Changes whenever the picture would: the scene, the camera or the lights.
    pub signature: u64,
    /// Samples per pixel to refine to.
    pub samples: u32,
    /// Smooth the noise while the samples are few.
    pub denoise: bool,
}

/// The photons of a job's focused light: how many, where the page catches them, and the view they are kept for.
#[derive(Clone, Copy)]
pub struct Focused {
    count: u32,
    page: Option<([f64; 3], [f64; 3])>,
    key: u64,
}

impl RayJob {
    /// [`Self::options`] with the focused light, its photons traced now unless they are kept from before.
    pub fn with_caustics(&self) -> TraceOptions {
        let caustics =
            self.focused.and_then(|f| photons_for(f.key, || PhotonMap::build_in(&self.scene, &self.lights, self.options.fog, f.page, f.count, 0)));
        TraceOptions { caustics, ..self.options.clone() }
    }
}

/// Is `n` a 3D solid, plane or scene drawn ray traced?
pub fn is_raytraced(n: &Node) -> bool {
    n.appearance
        .effects
        .iter()
        .rev()
        .find(|e| e.visible && is_three_d(&e.id))
        .is_some_and(|e| e.params.get("render").and_then(Value::as_str) == Some("raytraced"))
}

/// The settings of the lights: none of them reaches a render lit by its environment alone ([`lights_replaced`]).
const LIGHT_KEYS: [&str; 9] =
    ["lightAngle", "lightHeight", "lightIntensity", "ambient", "highlight", "highlightSize", "lights", "lightColor", "fileLights"];

/// Whether a ray-traced solid or scene with the (merged) settings `p` is lit by its environment alone: an environment
/// (a preset or an HDR file) replaces the lights unless `keepLights`, so the light's direction, strength, highlight,
/// colour and the ambient light change nothing. The 3D panel shows those controls inactive, the canvas hides the
/// light's bulb, and changing them doesn't trace the scene again.
pub fn lights_replaced(p: &Value) -> bool {
    p.get("render").and_then(Value::as_str) == Some("raytraced")
        && p.get("environment").filter(|e| e.is_object()).is_some_and(|e| {
            (e.get("file").and_then(Value::as_str).is_some() || e.get("preset").and_then(Value::as_str).is_some())
                && e.get("keepLights").and_then(Value::as_bool) != Some(true)
        })
}

/// [`ray_job`], worked out once for each state of an object: a frame asks for its source's from every detail view.
pub fn ray_job_of(n: &Arc<Node>) -> Option<Arc<RayJob>> {
    type Kept = Vec<(std::sync::Weak<Node>, Option<Arc<RayJob>>)>;
    static KEPT: Mutex<Kept> = Mutex::new(Vec::new());
    if !is_raytraced(n) {
        return None;
    }
    // a light probe read from a file may change under the same object
    let from_file = n.appearance.effects.iter().any(|e| e.params.pointer("/environment/file").is_some());
    // (a weak hold keeps the address taken, so it can't come to mean another object)
    let same = |w: &std::sync::Weak<Node>| std::ptr::eq(w.as_ptr(), Arc::as_ptr(n));
    if !from_file && let Some(hit) = KEPT.lock().ok().and_then(|k| k.iter().find(|(w, _)| same(w)).map(|(_, j)| j.clone())) {
        return hit;
    }
    let job = ray_job(n).map(Arc::new);
    if !from_file && let Ok(mut k) = KEPT.lock() {
        k.retain(|(w, _)| w.strong_count() > 0 && !same(w));
        k.insert(0, (Arc::downgrade(n), job.clone()));
        k.truncate(8);
    }
    job
}

/// The ray tracer's job for `n`, if it is a ray-traced solid or scene. Its water is one liquid simulated in 3D: every
/// solid melting into water (standing where the solid was when time starts) and every `pour`, meeting and mixing,
/// poured into the other solids and traced with them.
pub fn ray_job(n: &Node) -> Option<RayJob> {
    if !is_raytraced(n) {
        return None;
    }
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    if fx.id == super::SPLATS || fx.id == super::DETAIL {
        return None;
    }
    let p = crate::merged_params(&fx.id, &fx.params);
    // the solids (with their colours and materials), what they turn about, and the wall shadows may fall on
    let mut bodies: Vec<(Arc<splinx_three::Mesh>, [f64; 3], f64)> = vec![];
    let (mut solids, (mut center, mut size)) = if fx.id == SCENE {
        let members = scene_members(n, true);
        let frame = scene_frame(&members)?;
        let frame = (frame.0, super::eye_size(&p, frame.1));
        // faded-out members (opacity 0, or in a group at 0) frame the camera but aren't traced
        let faded = super::faded_out(n);
        let members: Vec<&Member> = members
            .iter()
            .filter(|m| match m {
                Member::Solid(c, _) => !faded.contains(&c.id),
                Member::Flat(c) | Member::Line(c) => !faded.contains(&c.id),
            })
            .collect();
        bodies = members
            .iter()
            .filter_map(|m| match *m {
                Member::Solid(_, b) if b.water => Some((b.mesh.clone(), b.base, b.time)),
                _ => None,
            })
            .collect();
        let solids: Vec<(TraceSolid, Option<Value>)> = members
            .iter()
            .filter_map(|m| match *m {
                Member::Solid(_, b) if !b.water => Some((
                    TraceSolid {
                        mesh: b.mesh.clone(),
                        color: b.base,
                        material: b.material,
                        maps: vec![],
                        image: super::imported::surface_image(&b.p),
                        surface: super::imported::surface_maps(&b.p),
                    },
                    b.p.get("maps").cloned(),
                )),
                // (a line in space has no surface: vector scenes draw it)
                Member::Solid(..) | Member::Line(_) => None,
                // flat art in the scene: a thin matte sheet of its colour (it catches and casts shadows)
                Member::Flat(c) => {
                    let rings: Vec<Vec<splinx_three::P2>> = outline(c)
                        .iter()
                        .flat_map(|(path, _)| crate::stylize::flatten(path))
                        .map(|r| r.iter().map(|q| [q.x, q.y]).collect())
                        .collect();
                    let mesh = Arc::new(splinx_three::flat(&rings));
                    (!mesh.faces.is_empty()).then(|| {
                        (
                            TraceSolid {
                                mesh,
                                color: base_color(c),
                                material: Material::of(MaterialKind::Matte),
                                maps: vec![],
                                image: None,
                                surface: None,
                            },
                            None,
                        )
                    })
                }
            })
            .collect();
        (solids, frame)
    } else {
        let b = build(n, fx, true);
        let frame = pivot_of(&b.p)
            .filter(|(c, s)| c.iter().all(|v| v.is_finite()) && s.is_finite() && *s > 0.0)
            .unwrap_or_else(|| super::extent::of(&b.mesh).pivot());
        if b.water {
            bodies.push((b.mesh, b.base, b.time));
            (vec![], frame)
        } else {
            let (image, surface) = (super::imported::surface_image(&b.p), super::imported::surface_maps(&b.p));
            (vec![(TraceSolid { mesh: b.mesh, color: b.base, material: b.material, maps: vec![], image, surface }, b.p.get("maps").cloned())], frame)
        }
    };
    bodies.retain(|(m, _, _)| !m.faces.is_empty());
    if solids.iter().all(|(s, _)| s.mesh.faces.is_empty()) && bodies.is_empty() {
        return None;
    }
    let pours = pours_of(&p);
    // a scene's camera lens (target, view point, zoom; as the vector drawing's, `camera.frame`): the scene is turned
    // about its target and enlarged about it, the target shown at the view point. Moving and scaling the solids by
    // q ↦ v + zoom (q − t) (the view point at the target's depth) and the eye's distance with them gives the same
    // picture: page = v + zoom · d / (d − z) · q is unchanged when q, z and d are all scaled by the zoom.
    if fx.id == SCENE && pours.is_empty() {
        let lens = super::Lens::of(&p, center);
        let (t, v, k) = (lens.target, lens.view, lens.zoom);
        if (k - 1.0).abs() > 1e-12
            || (v[0] - t[0]).abs() > 1e-9
            || (v[1] - t[1]).abs() > 1e-9
            || t.iter().zip(&center).any(|(a, b)| (a - b).abs() > 1e-9)
        {
            let m = [[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]];
            let shift = [v[0] - k * t[0], v[1] - k * t[1], t[2] - k * t[2]];
            for (sol, _) in &mut solids {
                Arc::make_mut(&mut sol.mesh).transform(m, shift);
            }
            for (mesh, _, _) in &mut bodies {
                Arc::make_mut(mesh).transform(m, shift);
            }
            center = [v[0], v[1], t[2]];
            size *= k;
        }
    }
    let (camera, lighting) = view(&p);
    let pr = camera.projector(center, size);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    let mut back = f64::INFINITY;
    // the scene's bounds in 3D (the fog fills a box round them)
    let (mut b0, mut b1) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for m in solids.iter().map(|(s, _)| &s.mesh).chain(bodies.iter().map(|(m, _, _)| m)) {
        let (lo, hi) = super::extent::of(m).bounds;
        for k in 0..3 {
            b0[k] = b0[k].min(lo[k]);
            b1[k] = b1[k].max(hi[k]);
        }
    }
    let fog = fog_of(&p, (b0, b1), props_box(solids.iter().map(|(s, _)| &s.mesh).chain(bodies.iter().map(|(m, _, _)| m)), (b0, b1)));
    for m in solids.iter().map(|(s, _)| &s.mesh).chain(bodies.iter().map(|(m, _, _)| m)) {
        back = back.min(super::extent::of(m).bounds.0[2]);
        // (the box round what a stretch of faces draws, on several threads for a large model)
        let boxes = splinx_three::in_stretches(m.faces.len(), 4000, &|stretch| {
            let pts = m.faces.get(stretch).unwrap_or_default().iter().flat_map(|f| f.contours.iter().flatten()).map(|q| pr.project(*q).0);
            pts.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), s| {
                ([lo[0].min(s[0]), lo[1].min(s[1])], [hi[0].max(s[0]), hi[1].max(s[1])])
            })
        });
        for (a, b) in boxes {
            lo = [lo[0].min(a[0]), lo[1].min(a[1])];
            hi = [hi[0].max(b[0]), hi[1].max(b[1])];
        }
    }
    let mut grow = |q: [f64; 3]| {
        let (s, _) = pr.project(q);
        lo = [lo[0].min(s[0]), lo[1].min(s[1])];
        hi = [hi[0].max(s[0]), hi[1].max(s[1])];
    };
    // a pour's stream starts at its nozzle, maybe above everything
    for (pour, spacing, _) in &pours {
        let r = pour.radius + 2.0 * spacing;
        for (dx, dy) in [(-r, -r), (r, r)] {
            grow([pour.at[0] + dx, pour.at[1] + dy, pour.at[2]]);
        }
    }
    // smoke rises above the solids: the whole of its box is drawn
    if let Some(f) = fog.as_ref().filter(|f| f.smoke.is_some()) {
        for corner in 0..8 {
            grow([0, 1, 2].map(|k| if corner >> k & 1 == 1 { f.hi[k] } else { f.lo[k] }));
        }
    }
    // the wall behind (as the vector drawing's soft shadow): the page, shadowDistance behind the solids; or the
    // floor below them (shadowPosition "below"), shadowDistance under their lowest point
    let gap = num(&p, "shadowDistance", 30.0).max(0.0);
    let below = p.get("shadowPosition").and_then(Value::as_str) == Some("below");
    let catcher = p.get("shadow").and_then(Value::as_bool).unwrap_or(false).then(|| Catcher {
        point: if below { [center[0], b1[1] + gap, center[2]] } else { [center[0], center[1], back - gap] },
        normal: if below { [0.0, -1.0, 0.0] } else { [0.0, 0.0, 1.0] },
        darkness: (num(&p, "shadowDarkness", 45.0) / 100.0).clamp(0.0, 1.0),
        environment: 0.0,
    });
    if let Some(c) = &catcher {
        // where the shadows fall: the scene's corners cast along each light onto the wall
        let (mut blo, mut bhi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for q in solids.iter().flat_map(|(s, _)| s.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten())) {
            for k in 0..3 {
                blo[k] = blo[k].min(q[k]);
                bhi[k] = bhi[k].max(q[k]);
            }
        }
        // an environment's sun casts shadows as a light does
        let env = environment_of(&p).map(|(e, _)| e.brightest());
        for dir in lighting.lights.iter().map(|l| l.dir).chain(env) {
            let d = camera.to_object(dir);
            let n = c.normal;
            let reach = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
            if reach.is_nan() || reach <= 0.08 {
                continue;
            }
            let level = n[0] * c.point[0] + n[1] * c.point[1] + n[2] * c.point[2];
            for corner in 0..8 {
                let q = [0, 1, 2].map(|k| if corner >> k & 1 == 1 { bhi[k] } else { blo[k] });
                let t = (n[0] * q[0] + n[1] * q[1] + n[2] * q[2] - level) / reach;
                let (s, _) = pr.project([q[0] - t * d[0], q[1] - t * d[1], q[2] - t * d[2]]);
                lo = [lo[0].min(s[0]), lo[1].min(s[1])];
                hi = [hi[0].max(s[0]), hi[1].max(s[1])];
            }
        }
        // and its whole sky shades the page softly round the solids, fading out about half their size away
        if env.is_some() && lo[0] <= hi[0] {
            let m = 0.5 * (hi[0] - lo[0]).max(hi[1] - lo[1]);
            lo = [lo[0] - m, lo[1] - m];
            hi = [hi[0] + m, hi[1] + m];
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    // the scene: by its meshes, colours and materials (the camera doesn't change it)
    let mut h = DefaultHasher::new();
    for (s, maps) in &solids {
        super::extent::of(&s.mesh).print.hash(&mut h);
        s.mesh.vertex_normals.len().hash(&mut h);
        s.color.map(f64::to_bits).hash(&mut h);
        format!("{:?}", s.material).hash(&mut h);
        // the maps follow from their parameters and the mesh
        maps.as_ref().map(Value::to_string).hash(&mut h);
        // and its texture (its texels, by their buffer: a texture registered again is a new one)
        s.image.as_ref().map(|i| (Arc::as_ptr(&i.texels) as usize, i.width, i.height, i.wrap.map(|w| w.name()))).hash(&mut h);
        // and its material maps (normal, occlusion, metallic-roughness, emissive: their texels and factors)
        if let Some(m) = &s.surface {
            let img = |i: &Option<splinx_three::trace::SurfaceImage>| {
                i.as_ref().map(|i| (Arc::as_ptr(&i.texels) as usize, i.width, i.height, i.transform.map(|t| t.map(f64::to_bits))))
            };
            (img(&m.normal), img(&m.occlusion), img(&m.metal_rough), img(&m.emissive)).hash(&mut h);
            [m.normal_scale, m.occlusion_strength, m.metallic, m.roughness, m.roughness_mean].map(f64::to_bits).hash(&mut h);
            m.emissive_mean.map(f64::to_bits).hash(&mut h);
        }
    }
    let scene_key = h.finish();
    let focusing =
        !bodies.is_empty() || !pours.is_empty() || solids.iter().any(|(s, _)| s.material.transparent() || s.material.kind == MaterialKind::Metal);
    // the maps laid out (their textures are painted once, when a scene is made)
    let with_maps = |solids: Vec<(TraceSolid, Option<Value>)>| -> Vec<TraceSolid> {
        solids
            .into_iter()
            .map(|(mut s, maps)| {
                if let Some(maps) = maps {
                    s.maps = map_arts(&serde_json::json!({ "maps": maps }), &s.mesh);
                }
                s
            })
            .collect()
    };
    // the water: the melting solids and the pours as one liquid simulated in 3D into the other solids, its surface
    // traced as water with them
    let scene = if bodies.is_empty() && pours.is_empty() {
        scene_for(scene_key, || TraceScene::new(&with_maps(solids)))
    } else {
        let solids_too = solids.clone();
        let obstacles = scene_for(scene_key, || TraceScene::new(&with_maps(solids_too)));
        // the bodies' and pours' times: the effect's own, else the melting solids' latest
        let time = p.get("time").and_then(Value::as_f64).unwrap_or_else(|| bodies.iter().map(|b| b.2).fold(0.0, f64::max));
        let spacing = pours.first().map_or(num(&p, "spacing", 3.5).clamp(1.0, 50.0), |(_, s, _)| *s);
        let water = Water::of(&bodies, &pours, spacing, num(&p, "gravity", 700.0));
        let (pos, source) = liquid_at(scene_key, &water, time, &obstacles);
        let color = water.color(&source);
        let mut h = DefaultHasher::new();
        (scene_key, pos.len(), pos.iter().map(|q| q.map(f64::to_bits)).collect::<Vec<_>>(), color.map(f64::to_bits)).hash(&mut h);
        scene_for(h.finish(), || {
            let mut all = with_maps(solids);
            let mesh = splinx_three::liquid_surface(&pos, water.spacing);
            if !mesh.faces.is_empty() {
                all.push(TraceSolid {
                    mesh: Arc::new(mesh),
                    color,
                    material: Material::of(MaterialKind::Water),
                    maps: vec![],
                    image: None,
                    surface: None,
                });
            }
            TraceScene::new(&all)
        })
    };
    let mut view = TraceView::new(&camera, center, size);
    // depth of field: a lens of this radius, focused this far in front of the centre
    view.aperture = num(&p, "aperture", 0.0).clamp(0.0, 10_000.0);
    view.focus = num(&p, "focus", 0.0);
    view.blades = num(&p, "blades", 0.0).clamp(0.0, 16.0) as u32;
    let mut lights = TraceLights::new(&lighting, &view);
    lights.softboxes = p.get("lights").and_then(Value::as_str) == Some("studio");
    // a whole surrounding's light (it replaces the lights unless keepLights)
    if let Some((env, keep)) = environment_of(&p) {
        lights.environment = Some(env);
        if !keep {
            lights.clear_lights();
        }
    }
    // the page catches the environment's shadows too: its light on the page, unshadowed, once
    let catcher = catcher.map(|c| Catcher { environment: lights.environment_irradiance(c.normal), ..c });
    let quality = p.get("quality").and_then(Value::as_str).unwrap_or("good");
    let (samples, bounces) = match quality {
        "draft" => (16, 2),
        "best" => (512, 6),
        _ => (96, 4),
    };
    // an exact number of samples per pixel, when given (1–4096)
    let samples = p.get("samples").and_then(Value::as_u64).map_or(samples, |n| n.clamp(1, 4096) as u32);
    let mut h = DefaultHasher::new();
    // what the render depends on: not the lights' settings when the environment replaces them (moving the light
    // would trace the same picture again)
    let mut shown = p.clone();
    if lights_replaced(&p)
        && let Some(o) = shown.as_object_mut()
    {
        for k in LIGHT_KEYS {
            o.remove(k);
        }
    }
    (scene_key, fx.id.as_str(), shown.to_string(), samples, bounces).hash(&mut h);
    let signature = h.finish();
    // caustics: light focused by glass, water and metal, from photons traced from the lights (kept per view: the
    // lights turn with the camera)
    // the page catches the light glass and metal focus onto it
    let page = catcher.map(|c| (c.point, c.normal));
    let focused = (focusing && p.get("caustics").and_then(Value::as_bool).unwrap_or(true)).then(|| {
        let count = match quality {
            "draft" => 100_000,
            "best" => 2_000_000,
            _ => 500_000,
        };
        Focused { count, page, key: signature }
    });
    // a pad of a few points so soft edges aren't cut
    let pad = 0.02 * (hi[0] - lo[0]).max(hi[1] - lo[1]) + 1.0;
    Some(RayJob {
        scene,
        view,
        lights,
        options: TraceOptions { bounces, catcher, fog, ..Default::default() },
        focused,
        bounds: Rect::new(lo[0] - pad, lo[1] - pad, hi[0] + pad, hi[1] + pad),
        signature,
        samples,
        denoise: p.get("denoise").and_then(Value::as_bool).unwrap_or(true),
    })
}

/// At most this many pixels in an exported render (a larger one renders at a lower resolution).
const MAX_EXPORT_PIXELS: f64 = 16.0e6;

/// A ray-traced solid or scene rendered to the end for export, at `ppi` (pixels per inch): the image (PNG, straight
/// alpha) and where it goes on the page (its pixels mapped by `xf`).
pub fn ray_image(n: &Node, ppi: f64) -> Option<(splinx_doc::ImageBlob, u32, u32, splinx_geom::Affine)> {
    render_job(&ray_job(n)?, ppi, 1200.0)
}

/// `job` rendered to the end at `ppi` pixels per inch (at most `most`), as [`ray_image`] gives it.
pub(super) fn render_job(job: &RayJob, ppi: f64, most: f64) -> Option<(splinx_doc::ImageBlob, u32, u32, splinx_geom::Affine)> {
    let b = job.bounds;
    let mut px = 72.0 / ppi.clamp(36.0, most.max(36.0));
    let count = (b.width() / px).ceil() * (b.height() / px).ceil();
    if count > MAX_EXPORT_PIXELS {
        px *= (count / MAX_EXPORT_PIXELS).sqrt();
    }
    let (w, h) = ((b.width() / px).ceil().max(1.0) as u32, (b.height() / px).ceil().max(1.0) as u32);
    let region = splinx_three::trace::Region { x0: b.x0, y0: b.y0, px, w, h };
    let mut film = splinx_three::trace::Film::new(region);
    splinx_three::trace::render(&job.scene, &job.view, &job.lights, &job.with_caustics(), &mut film, job.samples);
    let blob = splinx_doc::ImageBlob::from_rgba(w, h, film.rgba8_straight())?;
    Some((blob, w, h, splinx_geom::Affine::translate((b.x0, b.y0)) * splinx_geom::Affine::scale(px)))
}

/// The environment an effect's `environment` option asks for: {preset: "studio"|"sunset"|"day"|"overcast"|"night"}
/// or {file: a Radiance .hdr path}, with rotate (°), strength (%, 100) and keepLights (false); kept for the latest
/// few. → it, and whether the scene's own lights stay on.
fn environment_of(p: &Value) -> Option<(Arc<splinx_three::trace::Environment>, bool)> {
    use splinx_three::trace::Environment;
    let e = p.get("environment").filter(|v| v.is_object())?;
    let preset = e.get("preset").and_then(Value::as_str);
    let file = e.get("file").and_then(Value::as_str);
    let source = match (preset, file) {
        (_, Some(f)) => {
            let stamp = std::fs::metadata(f).and_then(|m| m.modified()).ok().map(|t| format!("{t:?}")).unwrap_or_default();
            format!("file:{f}:{stamp}")
        }
        (Some(name), None) => format!("preset:{name}"),
        (None, None) => return None,
    };
    let rotate = num(e, "rotate", 0.0).to_radians();
    let strength = (num(e, "strength", 100.0) / 100.0).clamp(0.0, 100.0);
    let keep = e.get("keepLights").and_then(Value::as_bool).unwrap_or(false);
    let key = format!("{source}:{:x}:{:x}", rotate.to_bits(), strength.to_bits());
    static KEPT: Mutex<Vec<(String, Arc<Environment>)>> = Mutex::new(Vec::new());
    if let Some(hit) = KEPT.lock().ok().and_then(|k| k.iter().find(|(k, _)| *k == key).map(|(_, e)| e.clone())) {
        return Some((hit, keep));
    }
    let base = match (preset, file) {
        (_, Some(f)) => Environment::from_hdr(&std::fs::read(f).ok()?)?,
        (Some(name), None) => Environment::preset(name)?,
        (None, None) => return None,
    };
    let env = Arc::new(base.turned(rotate, strength));
    if let Ok(mut k) = KEPT.lock() {
        k.retain(|(k, _)| *k != key);
        k.insert(0, (key, env.clone()));
        k.truncate(3);
    }
    Some((env, keep))
}

/// The photon map kept for view `key`, else made (and kept) by `make`.
fn photons_for(key: u64, make: impl FnOnce() -> Option<PhotonMap>) -> Option<Arc<PhotonMap>> {
    static KEPT: Mutex<Vec<(u64, Option<Arc<PhotonMap>>)>> = Mutex::new(Vec::new());
    if let Some(hit) = KEPT.lock().ok().and_then(|k| k.iter().find(|(k, _)| *k == key).map(|(_, m)| m.clone())) {
        return hit;
    }
    let map = make().map(Arc::new);
    if let Ok(mut k) = KEPT.lock() {
        k.retain(|(k, _)| *k != key);
        k.insert(0, (key, map.clone()));
        k.truncate(KEEP);
    }
    map
}

/// A pour's settings from the scene's `pour` option: {at: [x, y, z], dir: [x, y, z] (default straight down),
/// radius (8), speed (120 pt/s), start (0 s), stop (1.5 s), spacing (3.5 pt between particles), color}.
fn pour_of(v: &Value) -> Option<(splinx_sim::Pour, f64, [f64; 3])> {
    let triple = |k: &str| -> Option<[f64; 3]> {
        let a = v.get(k)?.as_array()?;
        Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2).and_then(Value::as_f64).unwrap_or(0.0)])
    };
    let at = triple("at")?;
    let dir = triple("dir").unwrap_or([0.0, 1.0, 0.0]);
    let pour = splinx_sim::Pour {
        at,
        dir,
        radius: num(v, "radius", 8.0).clamp(0.5, 200.0),
        speed: num(v, "speed", 120.0).clamp(0.0, 5000.0),
        start: num(v, "start", 0.0),
        stop: num(v, "stop", 1.5),
    };
    let color = v.get("color").and_then(Value::as_str).and_then(super::hex_rgb).unwrap_or([0.75, 0.88, 0.95]);
    Some((pour, num(v, "spacing", 3.5).clamp(1.0, 50.0), color))
}

/// The fog an effect's `fog` option asks for: {density: % (of the light lost across the scene's size, 30), color:
/// #rrggbb (the tint of the light it scatters, near white), forward: 0..95 (% how strongly light scatters onward
/// rather than back: beams bright looking towards the light; 30), smoke: "none"|"wisps"|"plume"|"layers" (none: a
/// uniform haze; else the density varies, densest where `density` says), smokeScale: % of the scene's size (30: its
/// features), smokeDetail: 1–6 (4: octaves of noise), smokeCover: % (50: how much of the space it fills), smokeTime: s
/// (0: how far it has drifted; animate it), inside: bool (false; true: held inside the props' box, smoke in a glass
/// tank)}, filling the scene's bounds (so the page round the scene stays clear; a
/// floor and a backdrop give the air its extent).
/// The bounds of the scene's props: what stands on a floor or a table, not the floor or table itself (a solid spanning
/// most of the scene across); None when there are none.
fn props_box<'a>(meshes: impl Iterator<Item = &'a Arc<splinx_three::Mesh>>, (lo, hi): ([f64; 3], [f64; 3])) -> Option<([f64; 3], [f64; 3])> {
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    let (mut p0, mut p1) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for m in meshes {
        let (mut m0, mut m1) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for q in m.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
            for k in 0..3 {
                m0[k] = m0[k].min(q[k]);
                m1[k] = m1[k].max(q[k]);
            }
        }
        // a floor or table: across most of the scene's width or depth
        if m1[0] - m0[0] > 0.6 * size[0] && size[0] > 0.0 || m1[2] - m0[2] > 0.6 * size[2] && size[2] > 0.0 {
            continue;
        }
        for k in 0..3 {
            p0[k] = p0[k].min(m0[k]);
            p1[k] = p1[k].max(m1[k]);
        }
    }
    (p0[0] <= p1[0]).then_some((p0, p1))
}

/// The box smoke fills round the props: room each side for it to spread, and (y points down) rising well above them,
/// 2.5 times their height or 3 times their width for low ones; so its swirls and plume are the size of the things in it.
fn around((p0, p1): ([f64; 3], [f64; 3])) -> ([f64; 3], [f64; 3]) {
    let h = (p1[1] - p0[1]).max(1e-6);
    let side = (p1[0] - p0[0]).max(p1[2] - p0[2]).max(h);
    let pad = 0.5 * side;
    let rise = (2.5 * h).max(3.0 * side);
    ([p0[0] - pad, p1[1] - rise, p0[2] - pad], [p1[0] + pad, p1[1], p1[2] + pad])
}

/// The props' own box, a little inside their walls: smoke or fog held in a glass tank or case.
fn inside((p0, p1): ([f64; 3], [f64; 3])) -> ([f64; 3], [f64; 3]) {
    let side = (0..3).map(|k| p1[k] - p0[k]).fold(0.0, f64::max);
    let m = 0.015 * side;
    ([p0[0] + m, p0[1] + m, p0[2] + m], [p1[0] - m, p1[1] - m, p1[2] - m])
}

fn fog_of(p: &Value, (lo, hi): ([f64; 3], [f64; 3]), props: Option<([f64; 3], [f64; 3])>) -> Option<splinx_three::trace::Fog> {
    let f = p.get("fog").filter(|v| v.is_object())?;
    let smoke = smoke_of(f);
    // `inside`: held in the props (a glass tank); else smoke rises round the props, and an even haze fills the scene
    let (lo, hi) = match props {
        Some(b) if f.get("inside").and_then(Value::as_bool) == Some(true) => inside(b),
        Some(b) if smoke.is_some() => around(b),
        _ => (lo, hi),
    };
    if lo[0].is_nan() || lo[0] > hi[0] {
        return None;
    }
    let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-6);
    let density = (num(f, "density", 30.0) / 100.0).clamp(0.0, 0.99);
    if density <= 0.0 {
        return None;
    }
    let albedo = f.get("color").and_then(Value::as_str).and_then(super::hex_rgb).unwrap_or([0.92, 0.93, 0.95]);
    let lin = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    Some(splinx_three::trace::Fog {
        sigma_t: -(1.0 - density).ln() / size,
        albedo: albedo.map(lin),
        g: (num(f, "forward", 30.0) / 100.0).clamp(-0.95, 0.95),
        lo,
        hi,
        smoke,
    })
}

/// The smoke a `fog` option asks for (None: a uniform haze).
fn smoke_of(f: &Value) -> Option<splinx_three::trace::Smoke> {
    use splinx_three::trace::{Smoke, SmokeShape};
    let shape = match f.get("smoke").and_then(Value::as_str) {
        Some("wisps") => SmokeShape::Wisps,
        Some("plume") => SmokeShape::Plume,
        Some("layers") => SmokeShape::Layers,
        _ => return None,
    };
    Some(Smoke {
        shape,
        scale: (num(f, "smokeScale", 30.0) / 100.0).clamp(0.02, 2.0),
        detail: num(f, "smokeDetail", 4.0).round().clamp(1.0, 6.0) as u32,
        cover: (num(f, "smokeCover", 50.0) / 100.0).clamp(0.0, 1.0),
        time: num(f, "smokeTime", 0.0),
    })
}

/// The scene's pours: its `pour` option, one pour or a list of them.
fn pours_of(p: &Value) -> Vec<(splinx_sim::Pour, f64, [f64; 3])> {
    match p.get("pour") {
        Some(Value::Array(list)) => list.iter().filter_map(pour_of).take(16).collect(),
        Some(v) => pour_of(v).into_iter().collect(),
        None => vec![],
    }
}

/// At most this many particles start as melting solids' water (a larger body is filled more coarsely).
const MAX_BODY_PARTICLES: usize = 30_000;

/// The water of a scene, before it is simulated: the pours, and each melting solid filled with particles, with the
/// colour each source gives its water.
struct Water {
    pours: Vec<splinx_sim::Pour>,
    bodies: Vec<Vec<[f64; 3]>>,
    colors: Vec<[f64; 3]>,
    spacing: f64,
    gravity: f64,
}

impl Water {
    fn of(bodies: &[(Arc<splinx_three::Mesh>, [f64; 3], f64)], pours: &[(splinx_sim::Pour, f64, [f64; 3])], spacing: f64, gravity: f64) -> Water {
        let fill = |s: f64| bodies.iter().map(|(m, _, _)| splinx_three::fill_volume(m, s)).collect::<Vec<_>>();
        let mut spacing = spacing;
        let mut filled = fill(spacing);
        let count: usize = filled.iter().map(Vec::len).sum();
        if count > MAX_BODY_PARTICLES {
            spacing *= (count as f64 / MAX_BODY_PARTICLES as f64).cbrt();
            filled = fill(spacing);
        }
        let colors = pours.iter().map(|(_, _, c)| *c).chain(bodies.iter().map(|(_, c, _)| *c)).collect();
        Water { pours: pours.iter().map(|(p, _, _)| *p).collect(), bodies: filled, colors, spacing, gravity }
    }

    /// The water's colour: its sources' colours, mixed by how much water each gave.
    fn color(&self, source: &[u16]) -> [f64; 3] {
        let mut sum = [0.0; 3];
        for s in source {
            if let Some(c) = self.colors.get(usize::from(*s)) {
                sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
            }
        }
        if source.is_empty() {
            return self.colors.first().copied().unwrap_or([0.75, 0.88, 0.95]);
        }
        sum.map(|v| v / source.len() as f64)
    }

    fn key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        (format!("{:?}", self.pours), self.spacing.to_bits(), self.gravity.to_bits()).hash(&mut h);
        for b in &self.bodies {
            b.len().hash(&mut h);
            b.iter().map(|q| q.map(f64::to_bits)).collect::<Vec<_>>().hash(&mut h);
        }
        h.finish()
    }
}

/// The scene's solids as obstacles the water can't pass into.
struct Obstacles<'a>(&'a TraceScene);

impl splinx_sim::Collider for Obstacles<'_> {
    fn sweep(&self, from: [f64; 3], to: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
        self.0.sweep(from, to)
    }
}

/// Snapshots kept per pour: one every this many simulated seconds, so going back in time doesn't start over.
const SNAPSHOT: f64 = 0.25;

/// The water's particles at `time` (and where each came from), simulated into `obstacles` (kept with snapshots for
/// the latest few).
fn liquid_at(scene_key: u64, water: &Water, time: f64, obstacles: &TraceScene) -> (Vec<[f64; 3]>, Vec<u16>) {
    type Run = (u64, Vec<splinx_sim::Liquid>);
    static RUNS: Mutex<Vec<Run>> = Mutex::new(Vec::new());
    let mut h = DefaultHasher::new();
    (scene_key, water.key()).hash(&mut h);
    let key = h.finish();
    let time = if time.is_finite() { time.clamp(0.0, 60.0) } else { 0.0 };
    // the latest snapshot at or before `time`, else a fresh liquid
    let mut liquid = RUNS
        .lock()
        .ok()
        .and_then(|runs| runs.iter().find(|(k, _)| *k == key).and_then(|(_, snaps)| snaps.iter().rev().find(|l| l.time() <= time + 1e-9).cloned()))
        .unwrap_or_else(|| splinx_sim::Liquid::of(water.pours.clone(), &water.bodies, water.spacing, water.gravity));
    let mut kept = vec![];
    while liquid.time() + SNAPSHOT <= time + 1e-9 {
        let next = ((liquid.time() / SNAPSHOT).floor() + 1.0) * SNAPSHOT;
        liquid.advance_to(next, &Obstacles(obstacles));
        kept.push(liquid.clone());
    }
    liquid.advance_to(time, &Obstacles(obstacles));
    if let Ok(mut runs) = RUNS.lock() {
        let pos = runs.iter().position(|(k, _)| *k == key);
        let mut snaps = pos.map(|i| runs.remove(i).1).unwrap_or_default();
        for l in kept {
            if !snaps.iter().any(|s| s.ticks == l.ticks) {
                snaps.push(l);
            }
        }
        snaps.sort_by_key(|s| s.ticks);
        runs.insert(0, (key, snaps));
        runs.truncate(2);
    }
    (liquid.pos, liquid.source)
}

/// The scene kept for `key`, else made (and kept) by `make`.
fn scene_for(key: u64, make: impl FnOnce() -> TraceScene) -> Arc<TraceScene> {
    static KEPT: Mutex<Vec<(u64, Arc<TraceScene>)>> = Mutex::new(Vec::new());
    if let Some(hit) = KEPT.lock().ok().and_then(|k| k.iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone())) {
        return hit;
    }
    let scene = Arc::new(make());
    if let Ok(mut k) = KEPT.lock() {
        k.retain(|(k, _)| *k != key);
        k.insert(0, (key, scene.clone()));
        k.truncate(KEEP);
    }
    scene
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::color::{Color, Paint};
    use splinx_doc::{Appearance, Effect, Node, NodeId, NodeKind};
    use splinx_geom::{PathData, Point, SubPath};

    use super::*;

    const ROTATE_ID: &str = super::super::ROTATE;

    fn square(id: u64, x: f64, fill: Color) -> Node {
        let path = PathData::single(SubPath::polyline(
            &[Point::new(x, 0.0), Point::new(x + 40.0, 0.0), Point::new(x + 40.0, 40.0), Point::new(x, 40.0)],
            true,
        ));
        Node::path(NodeId(id), path, Appearance::basic(Paint::solid(fill), Paint::None, 0.0))
    }

    #[test]
    fn an_environment_without_kept_lights_makes_the_lights_inert() {
        let traced = |env: Value| json!({"depth": 20, "render": "raytraced", "quality": "draft", "environment": env});
        assert!(lights_replaced(&traced(json!({"preset": "studio"}))));
        assert!(lights_replaced(&traced(json!({"file": "/tmp/x.hdr"}))));
        assert!(!lights_replaced(&traced(json!({"preset": "studio", "keepLights": true}))), "kept lights count");
        assert!(!lights_replaced(&traced(Value::Null)), "no environment: the lights");
        assert!(!lights_replaced(&json!({"depth": 20, "environment": {"preset": "studio"}})), "vector: no environment at all");
        // moving the light under the environment traces the same picture: the same signature; without it, a new one
        let job = |params: Value| {
            let mut solid = square(1, 0.0, Color::rgb(0.8, 0.2, 0.2));
            solid.appearance.effects.push(Effect { id: super::super::EXTRUDE.into(), params, visible: true });
            ray_job(&solid).expect("ray traced").signature
        };
        let lit = traced(json!({"preset": "studio"}));
        let mut moved = lit.clone();
        moved["lightAngle"] = json!(10);
        moved["lightIntensity"] = json!(180);
        assert_eq!(job(lit.clone()), job(moved), "the environment alone lights it");
        let mut kept = lit.clone();
        kept["environment"]["keepLights"] = json!(true);
        let mut kept_moved = kept.clone();
        kept_moved["lightAngle"] = json!(10);
        assert_ne!(job(kept), job(kept_moved), "kept lights do move the picture");
    }

    #[test]
    fn a_plane_traces_as_a_flat_surface_with_its_material() {
        let mut plane = square(1, 0.0, Color::rgb(0.9, 0.6, 0.2));
        plane.appearance.effects.push(Effect { id: ROTATE_ID.into(), params: json!({"rotateX": -30, "rotateY": 20}), visible: true });
        assert!(ray_job(&plane).is_none(), "vector by default: the art itself, turned");
        plane.appearance.effects[0].params = json!({"rotateX": -30, "rotateY": 20, "render": "raytraced", "material": "metal", "quality": "draft"});
        let job = ray_job(&plane).expect("a traced plane");
        assert_eq!(job.scene.solids(), 1);
        // in a traced scene a plane is a solid with its material, not matte flat art
        let mut solid = square(2, 60.0, Color::rgb(0.2, 0.4, 0.9));
        solid.appearance.effects.push(Effect { id: super::super::EXTRUDE.into(), params: json!({"depth": 20}), visible: true });
        let mut member = square(3, 120.0, Color::rgb(0.9, 0.6, 0.2));
        member.appearance.effects.push(Effect { id: ROTATE_ID.into(), params: json!({"material": "metal"}), visible: true });
        let mut group = Node::group(NodeId(4), vec![Arc::new(solid), Arc::new(member)]);
        group.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"render": "raytraced"}), visible: true });
        let traced = scene_members(&group, true);
        assert!(traced.iter().all(|m| matches!(m, Member::Solid(..))), "both are solids when traced");
        let Member::Solid(_, b) = &traced[1] else { panic!("the plane is a solid when traced") };
        assert_eq!(b.material.kind, splinx_three::MaterialKind::Metal);
        assert!(matches!(scene_members(&group, false)[1], Member::Flat(_)), "a vector scene draws the plane as art");
        // and it exports, as one flat face
        let solids = super::super::export_solids(&plane).expect("exported");
        assert_eq!(solids.len(), 1);
        assert_eq!(solids[0].mesh.faces.len(), 1);
    }

    #[test]
    fn a_raytraced_solid_and_a_raytraced_scene_make_jobs() {
        let mut solid = square(1, 0.0, Color::rgb(0.8, 0.2, 0.2));
        solid.appearance.effects.push(Effect { id: super::super::EXTRUDE.into(), params: json!({"depth": 20}), visible: true });
        assert!(ray_job(&solid).is_none(), "vector by default");
        solid.appearance.effects[0].params = json!({"depth": 20, "render": "raytraced", "quality": "draft"});
        let job = ray_job(&solid).expect("ray traced");
        assert_eq!((job.samples, job.options.bounces), (16, 2));
        assert!(job.options.catcher.is_none() && !job.scene.is_empty());
        // a scene: two solids and a flat square, traced together; its shadow wall catches their shadows
        let mut a = square(2, 0.0, Color::rgb(0.2, 0.4, 0.9));
        a.appearance.effects.push(Effect { id: super::super::EXTRUDE.into(), params: json!({"depth": 20}), visible: true });
        let mut b = square(3, 60.0, Color::rgb(0.9, 0.7, 0.2));
        b.appearance.effects.push(Effect { id: super::super::INFLATE.into(), params: json!({"depth": 10}), visible: true });
        let flat = square(4, 120.0, Color::rgb(0.5, 0.5, 0.5));
        let mut group = Node::group(NodeId(5), vec![Arc::new(a), Arc::new(b), Arc::new(flat)]);
        group.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"render": "raytraced", "shadow": true}), visible: true });
        let job = ray_job(&group).expect("a ray-traced scene");
        assert_eq!(job.scene.solids(), 3, "two solids and the flat art");
        let catcher = job.options.catcher.expect("the wall");
        assert!(catcher.normal == [0.0, 0.0, 1.0] && catcher.point[2] < -20.0, "{catcher:?}");
        // faded out (opacity 0, or in a group at 0): not traced, and the camera stays where it was
        let faded = |hide: &dyn Fn(&mut Node)| {
            let mut g = group.clone();
            if let NodeKind::Group { children, .. } = &mut g.kind {
                hide(Arc::make_mut(&mut children[0]));
            }
            ray_job(&g).expect("a ray-traced scene")
        };
        let hidden = faded(&|a| a.opacity = 0.0);
        assert_eq!(hidden.scene.solids(), 2, "the solid at opacity 0 is left out");
        let wrapped = faded(&|a| {
            let mut inner = a.clone();
            inner.id = NodeId(9);
            *a = Node::group(NodeId(8), vec![Arc::new(inner)]);
            a.opacity = 0.0;
        });
        assert_eq!(wrapped.scene.solids(), 2, "a solid in a group at opacity 0 is left out");
        assert_eq!(faded(&|a| a.opacity = 0.5).scene.solids(), 3, "a fading one is still traced");
        // the same scene turned: the same traced scene (kept), a different picture
        let mut turned = group.clone();
        turned.appearance.effects[0].params["rotateY"] = json!(40);
        let other = ray_job(&turned).unwrap();
        assert!(Arc::ptr_eq(&job.scene, &other.scene) && job.signature != other.signature);
    }
}

#[cfg(test)]
mod pour_tests {
    use super::*;

    /// A glass cup: a closed profile of its wall (out from the axis x = 0, y down, its floor at y = 100) turned round.
    fn cup() -> TraceScene {
        let wall: Vec<[f64; 2]> = vec![[0.0, 100.0], [40.0, 100.0], [42.0, 96.0], [42.0, 0.0], [38.0, 0.0], [38.0, 92.0], [0.0, 92.0]];
        let mesh = splinx_three::revolve(&wall, true, 0.0, 360.0, 64);
        TraceScene::new(&[TraceSolid {
            mesh: mesh.into(),
            color: [1.0; 3],
            material: Material::of(MaterialKind::Glass),
            maps: vec![],
            image: None,
            surface: None,
        }])
    }

    #[test]
    fn water_poured_into_a_cup_stays_in_it() {
        let scene = cup();
        let (lo, hi) = scene_bounds(&scene);
        let cz = (lo[2] + hi[2]) / 2.0;
        let pour = splinx_sim::Pour { at: [0.0, -40.0, cz], dir: [0.0, 1.0, 0.0], radius: 10.0, speed: 150.0, start: 0.0, stop: 1.0 };
        let mut l = splinx_sim::Liquid::new(pour, 4.0, 700.0);
        l.advance_to(2.0, &Obstacles(&scene));
        let outside = l.pos.iter().filter(|p| (p[0].powi(2) + (p[2] - cz).powi(2)).sqrt() > 38.5 || p[1] > 92.5).count();
        assert_eq!(outside, 0, "{outside} of {} outside the cup", l.pos.len());
        // settled on the cup's floor (y = 92 inside), not still falling
        let top = l.pos.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!(top > 70.0, "the water rests low in the cup: its top at y = {top:.1}");
    }

    /// The cup's bounds (its wall is 42 across the axis; its depth is where the revolve put it).
    fn scene_bounds(s: &TraceScene) -> ([f64; 3], [f64; 3]) {
        // the far and near sides of the cup along z, found by rays through its middle
        let front = s.sweep([0.0, 50.0, 1e4], [0.0, 50.0, -1e4]).map_or(42.0, |h| h.0[2]);
        let back = s.sweep([0.0, 50.0, -1e4], [0.0, 50.0, 1e4]).map_or(-42.0, |h| h.0[2]);
        ([-42.0, 0.0, back], [42.0, 100.0, front])
    }

    /// A scene drawn ray traced: a floor and two cubes melting into water (red and blue) above it.
    fn melting_scene(time: f64) -> Node {
        use splinx_doc::color::{Color, Paint};
        use splinx_doc::{Appearance, Effect, NodeId};
        use splinx_geom::{PathData, Point, SubPath};
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
            PathData::single(SubPath::polyline(&[Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1), Point::new(x0, y1)], true))
        };
        let solid = |id: u64, path: PathData, c: Color, params: Value| {
            let mut n = Node::path(NodeId(id), path, Appearance::basic(Paint::solid(c), Paint::None, 0.0));
            n.appearance.effects.push(Effect { id: super::super::EXTRUDE.into(), params, visible: true });
            Arc::new(n)
        };
        let melt = serde_json::json!({"material": "water", "melt": true, "depth": 40, "time": time});
        let floor = solid(2, rect(0.0, 200.0, 300.0, 212.0), Color::rgb(0.8, 0.8, 0.8), serde_json::json!({"material": "stone", "depth": 40}));
        let red = solid(3, rect(40.0, 120.0, 90.0, 170.0), Color::rgb(1.0, 0.1, 0.1), melt.clone());
        let blue = solid(4, rect(210.0, 120.0, 260.0, 170.0), Color::rgb(0.1, 0.1, 1.0), melt);
        let mut g = Node::group(NodeId(1), vec![floor, red, blue]);
        g.appearance.effects.push(Effect {
            id: SCENE.into(),
            params: serde_json::json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0, "render": "raytraced"}),
            visible: true,
        });
        g
    }

    #[test]
    fn melting_solids_become_one_water_in_the_ray_traced_scene() {
        // the floor's top is y = 200: straight down through the scene's middle (x = 150, between the cubes), what is hit
        let first_hit = |time: f64| {
            let job = ray_job(&melting_scene(time)).expect("a ray-traced scene");
            let s = &job.scene;
            // the scene's depth: where a ray along z through the floor enters and leaves it
            let near = s.sweep([150.0, 206.0, 1e4], [150.0, 206.0, -1e4]).map(|h| h.0[2]).unwrap();
            let far = s.sweep([150.0, 206.0, -1e4], [150.0, 206.0, 1e4]).map(|h| h.0[2]).unwrap();
            let z = (near + far) / 2.0;
            s.sweep([150.0, -1e3, z], [150.0, 1e3, z]).map(|h| h.0[1]).unwrap()
        };
        // at the start the water still stands where the cubes were: the ray meets the floor
        assert!((first_hit(0.0) - 200.0).abs() < 0.5, "{}", first_hit(0.0));
        // later both cubes' water has fallen and spread over the floor, meeting in the middle: the ray meets water first
        let top = first_hit(2.5);
        assert!(top < 199.0, "water lies on the floor between them: hit at y = {top:.1}");
    }

    #[test]
    fn the_waters_colour_mixes_its_sources_by_how_much_each_gave() {
        let w = Water { pours: vec![], bodies: vec![], colors: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], spacing: 4.0, gravity: 700.0 };
        let c = w.color(&[0, 0, 0, 1]);
        assert!((c[0] - 0.75).abs() < 1e-9 && (c[2] - 0.25).abs() < 1e-9, "{c:?}");
    }
}
