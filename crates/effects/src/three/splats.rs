//! A live Gaussian splat scene (3D Gaussian Splatting): Effect → 3D and Materials → Splats on a frame (a rectangle).
//! The scene's file lives in the document's blobs (`key`); it is parsed once ([`register_splats`]) and drawn in the
//! frame through an orbit camera, re-rendered at the output's resolution whenever the camera or the clean-up changes
//! (the canvas on the GPU where there is one, exports on the CPU).
//!
//! The camera is the orbit the 3D effects share: `rotateX` the elevation and `rotateY` the azimuth (degrees about the
//! scene's `up`), so the canvas's orbit puck and the 3D panel's trackball turn it; `distance` and `target` place it,
//! `fov` is its vertical field of view. Clean-up: `crop` keeps the splats in a box (scene coordinates), `minOpacity`
//! drops faint ones, `dropLargest` the biggest (the soft blobs a capture leaves in the sky and round its edges).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;
use splinx_doc::{ImageBlob, Node};
use splinx_geom::{Affine, Rect};
use splinx_splat::{Bounds, Camera, Splats};

/// Effect → 3D and Materials → Splats.
pub const SPLATS: &str = "threeD.splats";

/// The blob mime of a splat scene (not `model/…`: those are meshes).
pub const MIME_PLY: &str = "splats/ply";
pub const MIME_SPLAT: &str = "splats/splat";

/// Filtered scenes kept at once (each a copy of the splats that pass).
const KEEP: usize = 4;

#[derive(Default)]
struct Store {
    parsed: HashMap<String, Arc<Splats>>,
    /// (key, filter) → the splats that pass, and when each was last used
    filtered: HashMap<(String, u64), (u64, Arc<Splats>)>,
    clock: u64,
}

fn store() -> &'static Mutex<Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Store::default()))
}

/// Make the splat file `bytes` (`splats/ply` 3DGS or compressed PLY, `splats/splat`, `splats/spz` or `splats/sog`, by
/// `mime`) known under `key` (its blob's key). Parsed once per key; an unreadable file is an error.
pub fn register_splats(key: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    if has_splats(key) {
        return Ok(());
    }
    let name = format!("scene.{}", mime.strip_prefix("splats/").unwrap_or("ply"));
    let (s, _) = splinx_splat::read(&name, bytes).map_err(|e| e.to_string())?;
    s.validate().map_err(|e| e.to_string())?;
    if let Ok(mut st) = store().lock() {
        st.parsed.insert(key.to_string(), Arc::new(s));
    }
    Ok(())
}

/// Is a splat scene known under `key`?
pub fn has_splats(key: &str) -> bool {
    store().lock().is_ok_and(|s| s.parsed.contains_key(key))
}

/// The scene under `key` as its file holds it.
pub fn splats_of(key: &str) -> Option<Arc<Splats>> {
    store().lock().ok()?.parsed.get(key).cloned()
}

/// The clean-up an effect asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub crop: Option<Bounds>,
    /// 0..1: splats fainter than this go.
    pub min_opacity: f32,
    /// 0..1: this share of the splats, the biggest (by their largest σ), go (0: none go). A share rather than a size, so
    /// it means the same in every capture whatever its scale: the few big soft blobs a capture leaves in its sky and
    /// round its edges are its biggest splats.
    pub drop_largest: f32,
}

impl Filter {
    fn hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.crop.map(|b| (b.min.map(f32::to_bits), b.max.map(f32::to_bits))).hash(&mut h);
        (self.min_opacity.to_bits(), self.drop_largest.to_bits()).hash(&mut h);
        h.finish()
    }
}

/// The splats of `key` that pass `f` (kept for the last few filters, so turning the camera doesn't filter again).
pub fn filtered(key: &str, f: &Filter) -> Option<Arc<Splats>> {
    let fh = f.hash();
    let all = {
        let mut st = store().lock().ok()?;
        st.clock += 1;
        let clock = st.clock;
        if let Some(e) = st.filtered.get_mut(&(key.to_string(), fh)) {
            e.0 = clock;
            return Some(e.1.clone());
        }
        st.parsed.get(key)?.clone()
    };
    let out = if f.crop.is_none() && f.min_opacity <= 0.0 && f.drop_largest <= 0.0 { all } else { Arc::new(apply(&all, f)) };
    if let Ok(mut st) = store().lock() {
        if st.filtered.len() >= KEEP
            && let Some(old) = st.filtered.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone())
        {
            st.filtered.remove(&old);
        }
        let clock = st.clock;
        st.filtered.insert((key.to_string(), fh), (clock, out.clone()));
    }
    Some(out)
}

/// The splats of `s` that pass `f`.
pub fn apply(s: &Splats, f: &Filter) -> Splats {
    // a splat's size: its largest variance along an axis (the largest σ², exact for splats along the axes)
    let size = |i: usize| {
        let c = s.covariances[i];
        c[0].max(c[3]).max(c[5])
    };
    // the size above which the biggest `drop_largest` of them lie
    let limit = if f.drop_largest > 0.0 && !s.is_empty() {
        let mut all: Vec<f32> = (0..s.len()).map(size).collect();
        let k = ((1.0 - f.drop_largest.min(1.0)) * (all.len() - 1) as f32).round() as usize;
        let (_, v, _) = all.select_nth_unstable_by(k.min(s.len() - 1), f32::total_cmp);
        *v
    } else {
        f32::INFINITY
    };
    let keep: Vec<usize> = (0..s.len())
        .filter(|&i| {
            let m = s.means[i];
            let inside = f.crop.is_none_or(|b| (0..3).all(|k| m[k] >= b.min[k] && m[k] <= b.max[k]));
            inside && s.opacities[i] >= f.min_opacity && size(i) <= limit
        })
        .collect();
    s.select(&keep)
}

/// What a splat effect draws: the splats (filtered), the camera, and the frame on the page it fills.
#[derive(Clone, Debug)]
pub struct SplatJob {
    pub splats: Arc<Splats>,
    pub camera: Camera,
    /// The frame (page coordinates): the picture fills it.
    pub frame: Rect,
    /// Changes whenever the picture would.
    pub signature: u64,
}

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

fn vec3(p: &Value, k: &str) -> Option<[f64; 3]> {
    let a = p.get(k)?.as_array()?;
    let v: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite()).collect();
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

/// The camera an effect's params ask for.
pub fn camera_of(p: &Value) -> Camera {
    let mut c = Camera {
        elevation: num(p, "rotateX", 0.0).clamp(-89.9, 89.9),
        azimuth: num(p, "rotateY", 0.0),
        distance: num(p, "distance", 5.0).max(1e-6),
        fov_y: num(p, "fov", 50.0).clamp(1.0, 170.0),
        orthographic: p.get("orthographic").and_then(Value::as_bool).unwrap_or(false),
        ..Camera::default()
    };
    if let Some(t) = vec3(p, "target") {
        c.target = t;
    }
    if let Some(u) = vec3(p, "up").filter(|u| u.iter().map(|v| v * v).sum::<f64>() > 1e-18) {
        c.up = u;
    }
    c
}

/// The clean-up an effect's params ask for.
pub fn filter_of(p: &Value) -> Filter {
    let crop = p.get("crop").and_then(|c| {
        let (lo, hi) = (vec3(c, "min")?, vec3(c, "max")?);
        Some(Bounds { min: lo.map(|v| v as f32), max: hi.map(|v| v as f32) })
    });
    Filter {
        crop,
        min_opacity: (num(p, "minOpacity", 0.0) / 100.0).clamp(0.0, 1.0) as f32,
        drop_largest: (num(p, "dropLargest", 0.0) / 100.0).clamp(0.0, 0.9) as f32,
    }
}

/// The splat effect on `n`, if it is the one that draws it (its last visible 3D effect).
fn effect(n: &Node) -> Option<&splinx_doc::Effect> {
    n.appearance.effects.iter().rev().find(|e| e.visible && super::is_three_d(&e.id)).filter(|e| e.id == SPLATS)
}

/// Does `n` draw a splat scene?
pub fn is_splats(n: &Node) -> bool {
    effect(n).is_some()
}

/// What `n` draws, if it is a splat scene whose file is known.
pub fn splat_job(n: &Node) -> Option<SplatJob> {
    let fx = effect(n)?;
    let p = crate::merged_params(&fx.id, &fx.params);
    let key = p.get("key").and_then(Value::as_str)?;
    let frame = n.geometric_bounds().filter(|r| r.width() > 0.0 && r.height() > 0.0)?;
    let f = filter_of(&p);
    let splats = filtered(key, &f)?;
    let camera = camera_of(&p);
    let signature = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut h);
        f.hash().hash(&mut h);
        let c = &camera;
        (c.target, c.azimuth, c.elevation, c.distance, c.fov_y, c.up).map_bits().hash(&mut h);
        c.orthographic.hash(&mut h);
        [frame.x0, frame.y0, frame.x1, frame.y1].map(f64::to_bits).hash(&mut h);
        h.finish()
    };
    Some(SplatJob { splats, camera, frame, signature })
}

/// The view Reset to Captured View goes back to: the captured angles and field of view (`captureView`), moved and
/// pulled back to frame the scene as it is now cleaned up, fitted as the import fitted it: every splat kept (inside
/// the crop, if any) at least 10% opaque in view. A distance or target given to the import (`captureView.keep`)
/// is kept as captured.
pub fn reset_view(n: &Node) -> Option<Value> {
    let fx = effect(n)?;
    let p = crate::merged_params(&fx.id, &fx.params);
    let view = p.get("captureView").filter(|v| v.is_object())?.clone();
    let job = splat_job(n)?;
    let mut at = p.clone();
    if let (Some(o), Some(v)) = (at.as_object_mut(), view.as_object()) {
        o.extend(v.clone());
    }
    let cam = camera_of(&at);
    let aspect = job.frame.width() / job.frame.height();
    let fitted = cam.fit_splats(&job.splats, aspect, 1.05, 1.0);
    let keep = |k: &str| view.get("keep").and_then(Value::as_array).is_some_and(|a| a.iter().any(|v| v == k));
    let (keep_distance, keep_target) = (keep("distance"), keep("target"));
    let mut out = view;
    if let Some(o) = out.as_object_mut() {
        o.remove("keep");
    }
    if !keep_distance {
        out["distance"] = Value::from(fitted.distance);
    }
    if !keep_target {
        out["target"] = Value::from(fitted.target.to_vec());
    }
    Some(out)
}

/// f64 fields as bits, to hash.
trait MapBits {
    fn map_bits(&self) -> Vec<u64>;
}

impl MapBits for ([f64; 3], f64, f64, f64, f64, [f64; 3]) {
    fn map_bits(&self) -> Vec<u64> {
        let mut v: Vec<u64> = self.0.iter().map(|x| x.to_bits()).collect();
        v.extend([self.1, self.2, self.3, self.4].map(f64::to_bits));
        v.extend(self.5.iter().map(|x| x.to_bits()));
        v
    }
}

/// The pixels of `job`'s picture that fall in `w` × `h` pixels `px` points wide from (`x0`, `y0`) on the page
/// (straight RGBA8). `cpu`: the CPU's render (exports: the same pixels on every machine), else the GPU's where one is
/// registered.
pub fn render_region(job: &SplatJob, (x0, y0, px, w, h): (f64, f64, f64, u32, u32), cpu: bool) -> Option<splinx_splat::Image> {
    if !(px > 0.0 && px.is_finite()) || w == 0 || h == 0 {
        return None;
    }
    let f = job.frame;
    // the whole frame at this pixel size, then shifted to the part asked for
    let (fw, fh) = ((f.width() / px).round().max(1.0), (f.height() / px).round().max(1.0));
    let mut view = job.camera.view(fw.min(1e6) as u32, fh.min(1e6) as u32);
    view.cx -= (x0 - f.x0) / px;
    view.cy -= (y0 - f.y0) / px;
    view.width = f64::from(w);
    view.height = f64::from(h);
    let projected = splinx_splat::project(&job.splats, &view);
    let img =
        if cpu { splinx_splat::cpu_projected(&projected, &view, w, h, None) } else { splinx_splat::render_projected(&projected, &view, w, h, None) };
    img.ok()
}

/// Most pixels an exported splat picture has.
const MAX_EXPORT_PIXELS: f64 = 16.0e6;

/// `n`'s splat picture for export at `ppi` (on the CPU): the image, its size, and where it goes on the page.
pub fn splat_image(n: &Node, ppi: f64) -> Option<(ImageBlob, u32, u32, Affine)> {
    let job = splat_job(n)?;
    let b = job.frame;
    let mut px = 72.0 / ppi.max(1.0);
    let count = (b.width() / px) * (b.height() / px);
    if count > MAX_EXPORT_PIXELS {
        px *= (count / MAX_EXPORT_PIXELS).sqrt();
    }
    let (w, h) = ((b.width() / px).ceil().max(1.0) as u32, (b.height() / px).ceil().max(1.0) as u32);
    let img = render_region(&job, (b.x0, b.y0, px, w, h), true)?;
    let blob = ImageBlob::from_rgba(w, h, img.rgba)?;
    Some((blob, w, h, Affine::translate((b.x0, b.y0)) * Affine::scale(px)))
}
