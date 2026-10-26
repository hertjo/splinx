//! A 3D effect drawn ray traced (`render: "raytraced"`): the solid as a scene for the ray tracer, with the camera,
//! lights and material the vector drawing uses, so switching modes changes the realism, not the picture. The
//! renderer draws it at the screen's resolution and refines it over the frames ([`RayJob`]).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use splinx_doc::Node;
use splinx_geom::Rect;
use splinx_three::trace::{TraceLights, TraceOptions, TraceScene, TraceSolid, TraceView};

use super::{ROTATE, SCENE, build, is_three_d, pivot_of, view};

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
}

/// Is `n` a 3D solid drawn ray traced?
pub fn is_raytraced(n: &Node) -> bool {
    n.appearance
        .effects
        .iter()
        .rev()
        .find(|e| e.visible && is_three_d(&e.id))
        .is_some_and(|e| e.id != SCENE && e.id != ROTATE && e.params.get("render").and_then(Value::as_str) == Some("raytraced"))
}

/// The ray tracer's job for `n`, if it is a ray-traced solid (a melting solid stays vector: its water is drawn
/// as such).
pub fn ray_job(n: &Node) -> Option<RayJob> {
    if !is_raytraced(n) {
        return None;
    }
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    let b = build(n, fx);
    if b.water || b.mesh.faces.is_empty() {
        return None;
    }
    let (camera, lighting) = view(&b.p);
    let (center, size) =
        pivot_of(&b.p).filter(|(c, s)| c.iter().all(|v| v.is_finite()) && s.is_finite() && *s > 0.0).unwrap_or((b.mesh.center(), b.mesh.size()));
    let pr = camera.projector(center, size);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
        let (q, _) = pr.project(*p);
        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
    }
    if lo[0] > hi[0] {
        return None;
    }
    // the scene: by the mesh, its colour and material (the camera doesn't change it)
    let mut h = DefaultHasher::new();
    for f in &b.mesh.faces {
        for q in f.contours.iter().flatten() {
            q.map(f64::to_bits).hash(&mut h);
        }
    }
    b.mesh.vertex_normals.len().hash(&mut h);
    b.base.map(f64::to_bits).hash(&mut h);
    format!("{:?}", b.material).hash(&mut h);
    let scene_key = h.finish();
    let scene = scene_for(scene_key, || TraceScene::new(&[TraceSolid { mesh: b.mesh.clone(), color: b.base, material: b.material }]));
    let view = TraceView::new(&camera, center, size);
    let lights = TraceLights::new(&lighting, &view);
    let quality = b.p.get("quality").and_then(Value::as_str).unwrap_or("good");
    let (samples, bounces) = match quality {
        "draft" => (16, 2),
        "best" => (512, 6),
        _ => (96, 4),
    };
    let mut h = DefaultHasher::new();
    (scene_key, fx.id.as_str(), b.p.to_string(), samples, bounces).hash(&mut h);
    // a pad of a few points so soft edges aren't cut
    let pad = 0.02 * (hi[0] - lo[0]).max(hi[1] - lo[1]) + 1.0;
    Some(RayJob {
        scene,
        view,
        lights,
        options: TraceOptions { bounces, ..Default::default() },
        bounds: Rect::new(lo[0] - pad, lo[1] - pad, hi[0] + pad, hi[1] + pad),
        signature: h.finish(),
        samples,
    })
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
