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

use super::{Member, ROTATE, SCENE, base_color, build, is_three_d, map_arts, num, outline, pivot_of, scene_frame, scene_members, view};

/// Scenes kept for the latest few solids (a turn only moves the camera: the scene stays).
const KEEP: usize = 4;

/// What the renderer needs to draw a ray-traced solid.
pub struct RayJob {
    pub scene: Arc<TraceScene>,
    pub view: TraceView,
    pub lights: TraceLights,
    pub options: TraceOptions,
    /// Where the solid shows on the page (its projection's bounds).
    pub bounds: Rect,
    /// Changes whenever the picture would: the scene, the camera or the lights.
    pub signature: u64,
    /// Samples per pixel to refine to.
    pub samples: u32,
    /// Smooth the noise while the samples are few.
    pub denoise: bool,
}

/// Is `n` a 3D solid or scene drawn ray traced?
pub fn is_raytraced(n: &Node) -> bool {
    n.appearance
        .effects
        .iter()
        .rev()
        .find(|e| e.visible && is_three_d(&e.id))
        .is_some_and(|e| e.id != ROTATE && e.params.get("render").and_then(Value::as_str) == Some("raytraced"))
}

/// The ray tracer's job for `n`, if it is a ray-traced solid or scene. A melting solid stays vector (its water is
/// drawn as such); in a scene, its water is left out of the render.
pub fn ray_job(n: &Node) -> Option<RayJob> {
    if !is_raytraced(n) {
        return None;
    }
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    let p = crate::merged_params(&fx.id, &fx.params);
    // the solids (with their colours and materials), what they turn about, and the wall shadows may fall on
    let (solids, (center, size)) = if fx.id == SCENE {
        let members = scene_members(n);
        let frame = scene_frame(&members)?;
        let solids: Vec<(TraceSolid, Option<Value>)> = members
            .iter()
            .filter_map(|m| match m {
                Member::Solid(_, b) if !b.water => {
                    Some((TraceSolid { mesh: b.mesh.clone(), color: b.base, material: b.material, maps: vec![] }, b.p.get("maps").cloned()))
                }
                Member::Solid(..) => None,
                // flat art in the scene: a thin matte sheet of its colour (it catches and casts shadows)
                Member::Flat(c) => {
                    let rings: Vec<Vec<splinx_three::P2>> = outline(c)
                        .iter()
                        .flat_map(|(path, _)| crate::stylize::flatten(path))
                        .map(|r| r.iter().map(|q| [q.x, q.y]).collect())
                        .collect();
                    let mesh = splinx_three::flat(&rings);
                    (!mesh.faces.is_empty())
                        .then(|| (TraceSolid { mesh, color: base_color(c), material: Material::of(MaterialKind::Matte), maps: vec![] }, None))
                }
            })
            .collect();
        (solids, frame)
    } else {
        let b = build(n, fx);
        if b.water {
            return None;
        }
        let frame =
            pivot_of(&b.p).filter(|(c, s)| c.iter().all(|v| v.is_finite()) && s.is_finite() && *s > 0.0).unwrap_or((b.mesh.center(), b.mesh.size()));
        (vec![(TraceSolid { mesh: b.mesh, color: b.base, material: b.material, maps: vec![] }, b.p.get("maps").cloned())], frame)
    };
    if solids.iter().all(|(s, _)| s.mesh.faces.is_empty()) {
        return None;
    }
    let (camera, lighting) = view(&p);
    let pr = camera.projector(center, size);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    let mut back = f64::INFINITY;
    let mut grow = |q: [f64; 3]| {
        let (s, _) = pr.project(q);
        lo = [lo[0].min(s[0]), lo[1].min(s[1])];
        hi = [hi[0].max(s[0]), hi[1].max(s[1])];
    };
    for q in solids.iter().flat_map(|(s, _)| s.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten())) {
        grow(*q);
        back = back.min(q[2]);
    }
    // a pour's stream starts at its nozzle, maybe above everything
    if let Some((pour, spacing, _)) = p.get("pour").filter(|v| v.is_object()).and_then(pour_of) {
        let r = pour.radius + 2.0 * spacing;
        for (dx, dy) in [(-r, -r), (r, r)] {
            grow([pour.at[0] + dx, pour.at[1] + dy, pour.at[2]]);
        }
    }
    // the wall behind (as the vector drawing's soft shadow): the page, shadowDistance behind the solids
    let catcher = p.get("shadow").and_then(Value::as_bool).unwrap_or(false).then(|| Catcher {
        point: [center[0], center[1], back - num(&p, "shadowDistance", 30.0).max(0.0)],
        normal: [0.0, 0.0, 1.0],
        darkness: (num(&p, "shadowDarkness", 45.0) / 100.0).clamp(0.0, 1.0),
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
        for light in &lighting.lights {
            let d = camera.to_object(light.dir);
            if d[2].is_nan() || d[2] <= 0.08 {
                continue;
            }
            for corner in 0..8 {
                let q = [0, 1, 2].map(|k| if corner >> k & 1 == 1 { bhi[k] } else { blo[k] });
                let t = (q[2] - c.point[2]) / d[2];
                let (s, _) = pr.project([q[0] - t * d[0], q[1] - t * d[1], c.point[2]]);
                lo = [lo[0].min(s[0]), lo[1].min(s[1])];
                hi = [hi[0].max(s[0]), hi[1].max(s[1])];
            }
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    // the scene: by its meshes, colours and materials (the camera doesn't change it)
    let mut h = DefaultHasher::new();
    for (s, maps) in &solids {
        for f in &s.mesh.faces {
            for q in f.contours.iter().flatten() {
                q.map(f64::to_bits).hash(&mut h);
            }
        }
        s.mesh.vertex_normals.len().hash(&mut h);
        s.color.map(f64::to_bits).hash(&mut h);
        format!("{:?}", s.material).hash(&mut h);
        // the maps follow from their parameters and the mesh
        maps.as_ref().map(Value::to_string).hash(&mut h);
    }
    let scene_key = h.finish();
    let focusing = solids.iter().any(|(s, _)| s.material.transparent() || s.material.kind == MaterialKind::Metal);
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
    // a pour: water simulated in 3D into the scene's solids, its surface traced as water with them
    let pour = p.get("pour").filter(|v| v.is_object()).and_then(pour_of);
    let scene = match pour {
        None => scene_for(scene_key, || TraceScene::new(&with_maps(solids))),
        Some((pour, spacing, color)) => {
            let solids_too = solids.clone();
            let obstacles = scene_for(scene_key, || TraceScene::new(&with_maps(solids_too)));
            let time = num(&p, "time", 0.0);
            let water = liquid_at(scene_key, &pour, spacing, time, &obstacles);
            let mut h = DefaultHasher::new();
            (scene_key, water.len(), water.iter().map(|q| q.map(f64::to_bits)).collect::<Vec<_>>()).hash(&mut h);
            scene_for(h.finish(), || {
                let mut all = with_maps(solids);
                let mesh = splinx_three::liquid_surface(&water, spacing);
                if !mesh.faces.is_empty() {
                    all.push(TraceSolid { mesh, color, material: Material::of(MaterialKind::Water), maps: vec![] });
                }
                TraceScene::new(&all)
            })
        }
    };
    let view = TraceView::new(&camera, center, size);
    let mut lights = TraceLights::new(&lighting, &view);
    lights.softboxes = p.get("lights").and_then(Value::as_str) == Some("studio");
    let quality = p.get("quality").and_then(Value::as_str).unwrap_or("good");
    let (samples, bounces) = match quality {
        "draft" => (16, 2),
        "best" => (512, 6),
        _ => (96, 4),
    };
    // an exact number of samples per pixel, when given (1–4096)
    let samples = p.get("samples").and_then(Value::as_u64).map_or(samples, |n| n.clamp(1, 4096) as u32);
    let mut h = DefaultHasher::new();
    (scene_key, fx.id.as_str(), p.to_string(), samples, bounces).hash(&mut h);
    let signature = h.finish();
    // caustics: light focused by glass, water and metal, from photons traced from the lights (kept per view: the
    // lights turn with the camera)
    let caustics = (focusing && p.get("caustics").and_then(Value::as_bool).unwrap_or(true)).then(|| {
        let count = match quality {
            "draft" => 100_000,
            "best" => 2_000_000,
            _ => 500_000,
        };
        photons_for(signature, || PhotonMap::build(&scene, &lights, count, 0))
    });
    let caustics = caustics.flatten();
    // a pad of a few points so soft edges aren't cut
    let pad = 0.02 * (hi[0] - lo[0]).max(hi[1] - lo[1]) + 1.0;
    Some(RayJob {
        scene,
        view,
        lights,
        options: TraceOptions { bounces, catcher, caustics, ..Default::default() },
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
    let job = ray_job(n)?;
    let b = job.bounds;
    let mut px = 72.0 / ppi.clamp(36.0, 1200.0);
    let count = (b.width() / px).ceil() * (b.height() / px).ceil();
    if count > MAX_EXPORT_PIXELS {
        px *= (count / MAX_EXPORT_PIXELS).sqrt();
    }
    let (w, h) = ((b.width() / px).ceil().max(1.0) as u32, (b.height() / px).ceil().max(1.0) as u32);
    let region = splinx_three::trace::Region { x0: b.x0, y0: b.y0, px, w, h };
    let mut film = splinx_three::trace::Film::new(region);
    splinx_three::trace::render(&job.scene, &job.view, &job.lights, &job.options, &mut film, job.samples);
    let blob = splinx_doc::ImageBlob::from_rgba(w, h, film.rgba8_straight())?;
    Some((blob, w, h, splinx_geom::Affine::translate((b.x0, b.y0)) * splinx_geom::Affine::scale(px)))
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

/// The scene's solids as obstacles the water can't pass into.
struct Obstacles<'a>(&'a TraceScene);

impl splinx_sim::Collider for Obstacles<'_> {
    fn sweep(&self, from: [f64; 3], to: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
        self.0.sweep(from, to)
    }
}

/// Snapshots kept per pour: one every this many simulated seconds, so going back in time doesn't start over.
const SNAPSHOT: f64 = 0.25;

/// The pour's particles at `time`, simulated into `obstacles` (kept with snapshots for the latest few pours).
fn liquid_at(scene_key: u64, pour: &splinx_sim::Pour, spacing: f64, time: f64, obstacles: &TraceScene) -> Vec<[f64; 3]> {
    type Run = (u64, Vec<splinx_sim::Liquid>);
    static RUNS: Mutex<Vec<Run>> = Mutex::new(Vec::new());
    let mut h = DefaultHasher::new();
    (scene_key, format!("{pour:?}"), spacing.to_bits()).hash(&mut h);
    let key = h.finish();
    let time = if time.is_finite() { time.clamp(0.0, 60.0) } else { 0.0 };
    // the latest snapshot at or before `time`, else a fresh liquid
    let mut liquid = RUNS
        .lock()
        .ok()
        .and_then(|runs| runs.iter().find(|(k, _)| *k == key).and_then(|(_, snaps)| snaps.iter().rev().find(|l| l.time() <= time + 1e-9).cloned()))
        .unwrap_or_else(|| splinx_sim::Liquid::new(*pour, spacing, 700.0));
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
    liquid.pos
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
    use splinx_doc::{Appearance, Effect, Node, NodeId};
    use splinx_geom::{PathData, Point, SubPath};

    use super::*;

    fn square(id: u64, x: f64, fill: Color) -> Node {
        let path = PathData::single(SubPath::polyline(
            &[Point::new(x, 0.0), Point::new(x + 40.0, 0.0), Point::new(x + 40.0, 40.0), Point::new(x, 40.0)],
            true,
        ));
        Node::path(NodeId(id), path, Appearance::basic(Paint::solid(fill), Paint::None, 0.0))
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
        TraceScene::new(&[TraceSolid { mesh, color: [1.0; 3], material: Material::of(MaterialKind::Glass), maps: vec![] }])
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
}
