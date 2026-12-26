//! Effect → 3D and Materials: the object turned into a solid (Extrude & Bevel, Revolve), seen
//! through a camera and lit, drawn as shaded vector faces ([`splinx_three`]). Like Crop Marks it
//! adds art of its own: the renderer, the exporters ([`crate::bake_document`]) and Expand
//! Appearance draw the object as [`three_d_art`].

use std::borrow::Cow;
use std::sync::Arc;

use serde_json::Value;
use splinx_doc::color::{Color, Gradient, GradientGeom, GradientKind, GradientPaint, GradientStop, Paint};
use splinx_doc::{Appearance, AppearanceItem, FillLayer, Node, NodeKind, StrokeLayer};
use splinx_geom::{FillRule, PathData, Point, SubPath};
use splinx_three::{Bevel, Camera, Light, Lighting, Material, MaterialKind, Mesh, P2};

mod deform;
mod detail;
mod extent;
mod imported;
pub mod line;
mod presets;
mod splats;
mod trace;
pub use deform::{Deform, register_deform};
pub use detail::{
    Anchor as DetailAnchor, DETAIL, DetailParts, DetailPicture, Region as DetailRegion, ZOOM as DETAIL_ZOOM, detail_image, detail_parts,
    detail_region, is_detail, pick_surface, region_at, surface_near_middle,
};
pub use imported::{eye_size, has_texture, register_texture};
pub use presets::{MaterialPreset, material_preset, material_presets, preset_params};
pub use splats::{
    MIME_PLY as SPLATS_MIME_PLY, MIME_SPLAT as SPLATS_MIME_SPLAT, SPLATS, SplatJob, camera_of as splat_camera, filter_of as splat_filter, has_splats,
    is_splats, register_splats, render_region as splat_render_region, reset_view as splat_reset_view, splat_image, splat_job, splats_of,
};
pub use trace::{RayJob, is_raytraced, lights_replaced, ray_image, ray_job, ray_job_of};

/// Effect → 3D and Materials → Extrude & Bevel.
pub const EXTRUDE: &str = "threeD.extrude";
/// Effect → 3D and Materials → Revolve.
pub const REVOLVE: &str = "threeD.revolve";
/// Effect → 3D and Materials → Inflate.
pub const INFLATE: &str = "threeD.inflate";
/// Effect → 3D and Materials → Rotate: the art itself turned in space, without depth.
pub const ROTATE: &str = "threeD.rotate";
/// Effect → 3D and Materials → Scene (on a group): its members share one camera and lights and hide
/// each other by depth.
pub const SCENE: &str = "threeD.scene";
/// An imported 3D model (OBJ, PLY) fitted to the object's bounds: `key` names its file in the document's
/// blobs ([`register_model`]).
pub const MODEL: &str = "threeD.model";

/// Is `id` a 3D effect?
pub fn is_three_d(id: &str) -> bool {
    matches!(id, EXTRUDE | REVOLVE | INFLATE | ROTATE | SCENE | MODEL | SPLATS | DETAIL)
}

/// Does `n` carry a visible 3D effect?
pub fn has_three_d(n: &Node) -> bool {
    n.appearance.effects.iter().any(|e| e.visible && is_three_d(&e.id))
}

/// Does this 3D effect's solid melt into simulated water?
fn melts(p: &Value) -> bool {
    p.get("melt").and_then(Value::as_bool).unwrap_or_else(|| p.get("material").and_then(Value::as_str) == Some("water"))
}

/// Evaluate the 3D art in `n` now when it simulates water (its outermost 3D objects, as they are drawn), so
/// drawing the same objects later (an animation's frames played back or scrubbed to) reuses the water
/// simulated here instead of simulating it again. Other 3D art is cheap to draw and left alone.
pub fn bake_three_d(n: &Node) {
    fn simulates(n: &Node) -> bool {
        n.appearance.effects.iter().any(|e| e.visible && is_three_d(&e.id) && melts(&e.params))
            || n.children().is_some_and(|c| c.iter().any(|c| simulates(c)))
    }
    if has_three_d(n) {
        if simulates(n) {
            let _ = three_d_art(n);
        }
        return;
    }
    for c in n.children().into_iter().flatten() {
        bake_three_d(c);
    }
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(default)
}

/// The object's outline as closed polygons (type as its glyphs, groups as their members).
fn outline(n: &Node) -> Vec<(PathData, FillRule)> {
    match &n.kind {
        NodeKind::Path { guide: false, .. } | NodeKind::Compound { .. } => crate::reshape::leaf_geometry(n).into_iter().collect(),
        NodeKind::Text(t) => {
            let (_, all) = crate::reshape::glyph_outlines(t);
            if all.elements().is_empty() { vec![] } else { vec![(PathData::from_bezpath(&all).transformed(t.xf), FillRule::NonZero)] }
        }
        _ => crate::member_shapes(n),
    }
}

/// The colour the solid is made of: the object's fill, else its stroke, else a light grey.
fn base_color(n: &Node) -> [f64; 3] {
    let solid = |p: &Paint| p.color().map(|c| c.to_rgb());
    let own = |n: &Node| n.appearance.fill().and_then(|f| solid(&f.paint)).or_else(|| n.appearance.stroke().and_then(|s| solid(&s.paint)));
    // type paints its characters: the first run's colour (its outline's first piece)
    let first_run = || crate::reshape::outline_text(n).and_then(|o| o.children().and_then(|c| c.first().and_then(|c| own(c))).or_else(|| own(&o)));
    let c = own(n).or_else(|| matches!(n.kind, NodeKind::Text(_)).then(first_run).flatten());
    let [r, g, b] = c.unwrap_or([0.8, 0.8, 0.8]);
    [f64::from(r), f64::from(g), f64::from(b)]
}

/// The camera and lights an effect's parameters describe (percentages as 0–100).
/// A scene set out as a stage (`stage: true`, every scene made since): the page is its floor, solids stand on it and
/// the turn (`rotateZ`) orbits the camera round the floor's vertical. Older scenes keep their view: the turn spins
/// the picture after the tilt, and solids run into the page.
pub fn is_stage(p: &Value) -> bool {
    p.get("stage").and_then(Value::as_bool) == Some(true)
}

fn view(p: &Value) -> (Camera, Lighting) {
    // spin: the solid turned about its own vertical axis first (a turntable: the camera's tilt stays put)
    let spin = |c: Camera| c.spun_about(num(p, "spin", 0.0), p.get("spinAxis").and_then(Value::as_str) == Some("page"));
    let camera = if is_stage(p) {
        // a stage: the floor turned about its vertical first, then tilted back (R = Ry·Rx·Rz)
        spin(
            Camera { x: num(p, "rotateX", -18.0), y: num(p, "rotateY", -26.0), z: 0.0, perspective: num(p, "perspective", 0.0) }
                .spun_about(num(p, "rotateZ", 8.0), true),
        )
    } else {
        spin(Camera { x: num(p, "rotateX", -18.0), y: num(p, "rotateY", -26.0), z: num(p, "rotateZ", 8.0), perspective: num(p, "perspective", 0.0) })
    };
    let pct = |key, d| num(p, key, d) / 100.0;
    // the key light: its angle round the object as seen on screen (0° from the right, counter-clockwise)
    // and its height above the art plane (90° straight from the viewer); the preset adds the others
    let (a, h) = (num(p, "lightAngle", 130.0), num(p, "lightHeight", 45.0).clamp(-90.0, 90.0));
    let dir = |a: f64, h: f64| {
        let (a, h) = (a.to_radians(), h.to_radians());
        [h.cos() * a.cos(), -h.cos() * a.sin(), h.sin()]
    };
    let color = p.get("lightColor").and_then(Value::as_str).and_then(hex_rgb).unwrap_or([1.0; 3]);
    let key = Light {
        dir: dir(a, h),
        intensity: pct("lightIntensity", 100.0),
        highlight: pct("highlight", 60.0),
        highlight_size: pct("highlightSize", 90.0),
        color,
    };
    let mut ambient = pct("ambient", 50.0);
    let cool = [0.82, 0.88, 1.0];
    let mut lights = vec![key];
    match p.get("lights").and_then(Value::as_str).unwrap_or("standard") {
        // key, a cool fill from the other side, and a rim light from behind that edges the silhouette
        "studio" => {
            lights.push(Light { dir: dir(a + 150.0, 15.0), intensity: 0.45, highlight: 0.15, highlight_size: 0.9, color: cool });
            lights.push(Light { dir: dir(a + 200.0, -20.0), intensity: 0.8, highlight: 0.9, highlight_size: 0.6, color: [1.0; 3] });
        }
        // a softer key, a fill opposite and light from above: few shadows, gentle contrast
        "soft" => {
            lights[0].intensity *= 0.7;
            lights[0].highlight *= 0.6;
            lights.push(Light { dir: dir(a + 180.0, 30.0), intensity: 0.5, highlight: 0.1, highlight_size: 0.95, color: cool });
            lights.push(Light { dir: dir(90.0, 80.0), intensity: 0.35, highlight: 0.1, highlight_size: 0.95, color: [1.0; 3] });
            ambient = (ambient + 0.1).min(1.0);
        }
        // the key alone with little ambient light and a hard highlight
        "dramatic" => {
            ambient *= 0.35;
            lights[0].highlight = (lights[0].highlight * 1.4).min(1.0);
            lights[0].highlight_size *= 0.6;
        }
        _ => {}
    }
    // more lights, each from its own direction with its colour and strength (an imported file's other lights)
    for l in p.get("fileLights").and_then(Value::as_array).into_iter().flatten().take(MAX_FILE_LIGHTS) {
        let n = |k: &str, d: f64| l.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d);
        lights.push(Light {
            dir: dir(n("angle", 130.0), n("height", 45.0).clamp(-90.0, 90.0)),
            intensity: (n("intensity", 50.0) / 100.0).clamp(0.0, 4.0),
            highlight: lights[0].highlight * 0.5,
            highlight_size: 0.9,
            color: l.get("color").and_then(Value::as_str).and_then(hex_rgb).unwrap_or([1.0; 3]),
        });
    }
    (camera, Lighting { ambient, lights })
}

/// The most `fileLights` a scene takes.
pub const MAX_FILE_LIGHTS: usize = 8;

/// `#rrggbb` as RGB 0–1.
fn hex_rgb(s: &str) -> Option<[f64; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|v| f64::from(v) / 255.0);
    Some([c(0)?, c(2)?, c(4)?])
}

/// How a shadow is seen: the camera and lights, the projection, its darkness (0–1) and the key light's
/// softness (0–1; `None`: the blur follows the casters' height above the plane).
struct ShadowView<'a> {
    camera: &'a Camera,
    lighting: &'a Lighting,
    pr: &'a splinx_three::Projector,
    darkness: f64,
    softness: Option<f64>,
}

/// The blur radius of a shadow at full softness on a plane touching the solid, as a share of the solid's
/// largest size, and what each point of distance between them adds.
const BLUR_NEAR: f64 = 0.05;
const BLUR_PER_POINT: f64 = 0.2;

/// The most blur a shadow takes, in points (as the Gaussian Blur effect).
const MAX_SHADOW_BLUR: f64 = 1000.0;

/// The soft shadow of `casters` on `plane` (object space) from the key light, projected with `v.pr`: one
/// path filled with the non-zero rule (overlapping parts don't darken twice), blurred like a penumbra. With
/// the light's softness the blur grows with the solid's size and its distance from the plane; without it,
/// with the casters' mean height above the plane. With `clip`, the shadow is clipped to those outlines (the
/// faces that receive it).
fn shadow_nodes(
    id: splinx_doc::NodeId,
    casters: &[&Mesh],
    plane: &splinx_three::ShadowPlane,
    v: &ShadowView,
    clip: Option<Vec<Vec<P2>>>,
) -> Vec<Arc<Node>> {
    let ShadowView { camera, lighting, pr, darkness, softness } = *v;
    let Some(key) = lighting.lights.first() else { return vec![] };
    let mut passes = vec![];
    let d = key.dir;
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if l.is_finite() && l > 0.0 {
        let obj = camera.to_object([d[0] / l, d[1] / l, d[2] / l]);
        let subs: Vec<SubPath> = casters
            .iter()
            .flat_map(|m| splinx_three::cast_shadow_on(m, obj, plane))
            .map(|ring| SubPath::polyline(&ring.iter().map(|q| Point::new(pr.project(*q).0[0], pr.project(*q).0[1])).collect::<Vec<_>>(), true))
            .collect();
        if !subs.is_empty() {
            let n = plane.normal;
            let above = |q: &[f64; 3]| n[0] * q[0] + n[1] * q[1] + n[2] * q[2] - plane.level;
            let pts = || casters.iter().flat_map(|m| m.faces.iter().flat_map(|f| f.contours.iter().flatten()));
            let (sum, cnt, gap) = pts().fold((0.0, 0usize, f64::INFINITY), |(s, k, g), q| (s + above(q).max(0.0), k + 1, g.min(above(q))));
            let (lo, hi) = pts().fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(lo, hi), q| {
                ([lo[0].min(q[0]), lo[1].min(q[1]), lo[2].min(q[2])], [hi[0].max(q[0]), hi[1].max(q[1]), hi[2].max(q[2])])
            });
            let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max);
            let radius = match softness {
                Some(s) => (s * (BLUR_NEAR * size + BLUR_PER_POINT * gap.max(0.0))).min(MAX_SHADOW_BLUR),
                None => {
                    let height = if cnt > 0 { sum / cnt as f64 } else { 0.0 };
                    let reach = n[0] * obj[0] + n[1] * obj[1] + n[2] * obj[2];
                    (0.12 * height / reach.max(0.2)).clamp(1.5, 24.0)
                }
            };
            let mut fill = FillLayer::new(Paint::solid(Color::rgb(0.02, 0.02, 0.06)));
            fill.opacity = (0.85 * darkness) as f32;
            let mut ap = Appearance { items: vec![AppearanceItem::Fill(fill)], ..Appearance::default() };
            if radius.is_finite() && radius >= 0.01 {
                ap.effects.push(splinx_doc::Effect { id: "blur.gaussian".into(), params: serde_json::json!({ "radius": radius }), visible: true });
            }
            let mut node = Node::path(id, PathData::new(subs), ap);
            if let NodeKind::Path { rule, .. } = &mut node.kind {
                *rule = FillRule::NonZero;
            }
            passes.push(Arc::new(node));
        }
    }
    match clip {
        Some(rings) if !passes.is_empty() => {
            let subs = rings.iter().map(|c| SubPath::polyline(&c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)).collect();
            let mut path = Node::path(id, PathData::new(subs), Appearance::default());
            if let NodeKind::Path { rule, clipping, .. } = &mut path.kind {
                *rule = FillRule::EvenOdd;
                *clipping = true;
            }
            let mut g = Node::group(id, std::iter::once(Arc::new(path)).chain(passes).collect());
            if let NodeKind::Group { clip, .. } = &mut g.kind {
                *clip = true;
            }
            vec![Arc::new(g)]
        }
        _ => passes,
    }
}

/// The key light's softness an effect sets (`lightSoftness`: %, 0 hard-edged … 100), or `None` when unset.
fn softness_of(p: &Value) -> Option<f64> {
    p.get("lightSoftness").and_then(Value::as_f64).filter(|v| v.is_finite()).map(|v| (v / 100.0).clamp(0.0, 1.0))
}

/// Where a single solid's shadow falls (`shadowPosition`): on the wall behind it (`behind`, the default: a plane
/// facing the viewer before the turn, `shadowDistance` points behind its back) or on the floor below it (`below`:
/// square to its own vertical axis, `shadowDistance` under its lowest point). `shadowBounds` (%, 100) ends the
/// plane at a square about the foot of the solid's centre, four times the solid's largest size across at 100.
fn shadow_plane(p: &Value, mesh: &Mesh) -> Option<splinx_three::ShadowPlane> {
    let below = p.get("shadowPosition").and_then(Value::as_str) == Some("below");
    // y points down: the floor's normal points up, towards the solid
    let normal = if below { [0.0, -1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let pts = || mesh.faces.iter().flat_map(|f| f.contours.iter().flatten());
    let (lo, hi) = pts().fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(lo, hi), q| {
        ([lo[0].min(q[0]), lo[1].min(q[1]), lo[2].min(q[2])], [hi[0].max(q[0]), hi[1].max(q[1]), hi[2].max(q[2])])
    });
    if lo[0] > hi[0] {
        return None;
    }
    let dot = |q: [f64; 3]| normal[0] * q[0] + normal[1] * q[1] + normal[2] * q[2];
    let level = pts().map(|q| dot(*q)).fold(f64::INFINITY, f64::min) - num(p, "shadowDistance", 30.0).max(0.0);
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let off = dot(centre) - level;
    let foot = [centre[0] - normal[0] * off, centre[1] - normal[1] * off, centre[2] - normal[2] * off];
    let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max);
    let bounds = (num(p, "shadowBounds", 100.0) / 100.0).clamp(0.1, 4.0);
    Some(splinx_three::ShadowPlane { normal, level, bounds: Some((foot, 2.0 * bounds * size.max(1e-6))) })
}

/// The solid an effect makes of the object's outline polygons.
fn solid(id: &str, p: &Value, polys: &[(Vec<P2>, bool)]) -> Mesh {
    if id == ROTATE {
        // a plane (ray traced): the art's outline, flat at the art plane; an open surface, both sides seen
        let rings: Vec<Vec<P2>> = polys.iter().filter(|(_, closed)| *closed).map(|(c, _)| c.clone()).collect();
        return splinx_three::flat(&rings);
    }
    if id == REVOLVE {
        // the axis is the left (or right) edge of the outline's bounds, moved by `offset`
        let xs = polys.iter().flat_map(|(c, _)| c.iter().map(|q| q[0]));
        let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        if lo > hi {
            return Mesh::default();
        }
        let right = p.get("from").and_then(Value::as_str) == Some("right");
        let axis = if right { hi + num(p, "offset", 0.0) } else { lo - num(p, "offset", 0.0) };
        let angle = num(p, "angle", 360.0);
        let segments = num(p, "segments", 64.0).clamp(3.0, 360.0) as usize;
        let mut mesh = Mesh { faces: vec![], closed: true, vertex_normals: vec![], vertex_colors: vec![], concave: false };
        for (c, closed) in polys {
            let m = splinx_three::revolve(c, *closed, axis, angle, segments);
            mesh.closed &= m.closed;
            mesh.faces.extend(m.faces);
        }
        if mesh.faces.is_empty() { Mesh::default() } else { mesh }
    } else if id == INFLATE {
        let rings: Vec<Vec<P2>> = polys.iter().map(|(c, _)| c.clone()).collect();
        let both = p.get("bothSides").and_then(Value::as_bool).unwrap_or(true);
        splinx_three::inflate(&rings, num(p, "depth", 20.0), both, num(p, "resolution", 40.0).clamp(8.0, 96.0) as usize)
    } else {
        let rings: Vec<Vec<P2>> = polys.iter().map(|(c, _)| c.clone()).collect();
        let caps = p.get("cap").and_then(Value::as_bool).unwrap_or(true);
        let (w, h) = (num(p, "bevelWidth", 4.0), num(p, "bevelHeight", 4.0));
        let bevel = match p.get("bevel").and_then(Value::as_str).unwrap_or("none") {
            "classic" => Some(Bevel::classic(w, h)),
            "round" => Some(Bevel::round(w, h, 8)),
            "cove" => Some(Bevel::cove(w, h, 8)),
            "steps" => Some(Bevel::steps(w, h)),
            _ => None,
        };
        splinx_three::extrude_bevelled(&rings, num(p, "depth", 50.0), caps, bevel.as_ref())
    }
}

/// A solid built from an object's 3D effect, ready to draw: its mesh (with its depth offset and any
/// jelly bounce applied), material and colour, and the effect's parameters.
struct Built {
    /// Shared with the kept models: turning or lighting a solid never copies it.
    mesh: Arc<Mesh>,
    /// The solid's bounds at rest (before a jelly's drop or bounce moves it): a scene turns about these,
    /// so an animated member doesn't move the camera.
    rest: ([f64; 3], [f64; 3]),
    material: Material,
    base: [f64; 3],
    water: bool,
    time: f64,
    p: Value,
}

// ---------------------------------------------------------------- models

/// Models by the key of their file in a document's blobs (the key names its content, so one registry
/// serves every document): parsed once, simplified once per detail, unwrapped once per layout and size.
struct Models {
    parsed: std::collections::HashMap<String, Arc<splinx_three::Model>>,
    /// (key, detail) → simplified
    simplified: std::collections::HashMap<(String, usize), Arc<splinx_three::Model>>,
    /// the last solids made, by everything that shapes them; when each was last used
    solids: std::collections::HashMap<u64, (u64, Arc<Mesh>)>,
    clock: u64,
}

fn models() -> &'static std::sync::Mutex<Models> {
    static M: std::sync::OnceLock<std::sync::Mutex<Models>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        std::sync::Mutex::new(Models { parsed: Default::default(), simplified: Default::default(), solids: Default::default(), clock: 0 })
    })
}

/// Make the model file `bytes` (OBJ or PLY) known under `key` (its blob's key in the document), so solids
/// naming it can be drawn. Parsing happens once per key; an unreadable file is an error.
pub fn register_model(key: &str, bytes: &[u8]) -> Result<(), String> {
    if has_model(key) {
        return Ok(());
    }
    let m = splinx_three::Model::parse(bytes)?;
    if let Ok(mut r) = models().lock() {
        r.parsed.insert(key.to_string(), Arc::new(m));
    }
    Ok(())
}

/// Is a model known under `key`?
pub fn has_model(key: &str) -> bool {
    models().lock().is_ok_and(|r| r.parsed.contains_key(key))
}

/// The size of the model under `key` (width, height, depth, in its own units), to frame it.
pub fn model_size(key: &str) -> Option<[f64; 3]> {
    let r = models().lock().ok()?;
    let (lo, hi) = r.parsed.get(key)?.bounds()?;
    Some([hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]])
}

/// Default and limit of a model's detail (triangles).
const MODEL_DETAIL: usize = 8000;
/// The detail of a model the ray tracer draws: all of it, up to this many triangles (`detail` can ask for fewer). Its
/// faces are never drawn as vector shapes, and its BVH takes far more than a vector frame can: simplified to the
/// vector budget, a thin glass shell's two walls collapse into each other and the glass speckles.
const TRACED_MODEL_DETAIL: usize = 500_000;

/// The solid an imported model makes: simplified to `detail` triangles, fitted inside the object's bounds
/// (centred, its depth about the art plane), laid out in UV space (`unwrap`: the file's own coordinates,
/// else smart charts).
fn model_solid(n: &Node, p: &Value, traced: bool, asked: Option<f64>) -> Arc<Mesh> {
    let Some(key) = p.get("key").and_then(Value::as_str) else { return Default::default() };
    let Some(frame) = n.geometric_bounds() else { return Default::default() };
    let method = p.get("unwrap").and_then(Value::as_str).and_then(splinx_three::Unwrap::parse).unwrap_or_default();
    let mapped = p.get("maps").and_then(Value::as_array).is_some_and(|m| !m.is_empty());
    // a traced model with no art mapped onto it needs no chart layout (its surface detail needs no UVs): smart charts
    // take seconds on a large model (10 s for 200,000 triangles, against 0.6 s with a planar layout)
    let charts = !traced || method != splinx_three::Unwrap::Auto || mapped;
    // `asked`: the detail the effect itself sets (the merged parameters always hold the vector default). Traced, a
    // model keeps all of it, unless art is mapped onto it: then the vector budget, so laying out its charts stays fast
    let default = if traced && !mapped { TRACED_MODEL_DETAIL } else { MODEL_DETAIL };
    let limit = if traced { TRACED_MODEL_DETAIL } else { splinx_three::MAX_FACES };
    let detail = (asked.filter(|d| d.is_finite()).unwrap_or(default as f64) as usize).clamp(100, limit);
    let smooth = smoothed(p);
    // an anchored model (an imported scene's member) keeps the file's size and place: built once about its origin,
    // then turned, scaled and moved to its frame's centre on every call
    let anchor = imported::anchor_of(p);
    let finish = |m: Arc<Mesh>| match &anchor {
        Some(a) => Arc::new(imported::place((*m).clone(), a, [(frame.x0 + frame.x1) / 2.0, (frame.y0 + frame.y1) / 2.0, 0.0])),
        None => m,
    };
    let sig = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (key, detail, method.name(), smooth, charts, deform::signature(p)).hash(&mut h);
        match &anchor {
            Some(a) => (a.unit.to_bits(), a.axes.name()).hash(&mut h),
            None => [frame.x0, frame.y0, frame.x1, frame.y1].map(f64::to_bits).hash(&mut h),
        }
        h.finish()
    };
    let Ok(mut r) = models().lock() else { return Default::default() };
    r.clock += 1;
    let now = r.clock;
    if let Some(hit) = r.solids.get_mut(&sig) {
        hit.0 = now;
        return finish(hit.1.clone());
    }
    let Some(full) = r.parsed.get(key).cloned() else { return Default::default() };
    // a bending member: its stored mesh bent by its numbers now (then simplified, if it must be, every time)
    let bent = deform::deform_of(p).and_then(|(d, morph, joints)| {
        let positions = d.apply(&full.positions, &morph, &joints)?;
        let mut m = splinx_three::Model { positions, ..(*full).clone() };
        m.simplify(detail);
        Some(Arc::new(m))
    });
    let cached = r.simplified.get(&(key.to_string(), detail)).cloned();
    let model = match (bent, cached) {
        (Some(m), _) | (None, Some(m)) => m,
        (None, None) => {
            let mut m = (*full).clone();
            m.simplify(detail);
            let m = Arc::new(m);
            r.simplified.insert((key.to_string(), detail), m.clone());
            m
        }
    };
    let Some((lo, hi)) = model.bounds() else { return Default::default() };
    let mut mesh = match &anchor {
        Some(a) => model.mesh_anchored(a.axes, a.unit),
        None => {
            let scale = (frame.width() / (hi[0] - lo[0]).max(1e-12)).min(frame.height() / (hi[1] - lo[1]).max(1e-12));
            model.mesh(scale, [(frame.x0 + frame.x1) / 2.0, (frame.y0 + frame.y1) / 2.0, 0.0])
        }
    };
    let own = model.uvs.is_some() && method == splinx_three::Unwrap::Auto;
    if !own {
        mesh.unwrap(match method {
            splinx_three::Unwrap::Auto if charts => splinx_three::Unwrap::Smart,
            splinx_three::Unwrap::Auto => splinx_three::Unwrap::Planar,
            m => m,
        });
    }
    // smoothed once here, with the mesh kept (thousands of faces: too slow for every frame of a turn)
    if smooth {
        mesh.smooth(SMOOTH_CREASE);
    }
    // the last few solids kept (a model turned or relit draws again without rebuilding it)
    if r.solids.len() >= 8
        && let Some(oldest) = r.solids.iter().min_by_key(|(_, e)| e.0).map(|(k, _)| *k)
    {
        r.solids.remove(&oldest);
    }
    let mesh = Arc::new(mesh);
    r.solids.insert(sig, (now, mesh.clone()));
    finish(mesh)
}

/// Faces meeting at less than this (degrees) are shaded as one smooth surface.
const SMOOTH_CREASE: f64 = 40.0;

fn smoothed(p: &Value) -> bool {
    p.get("smooth").and_then(Value::as_bool).unwrap_or(true)
}

/// The solid `n`'s 3D effect `fx` (not Rotate or Scene) makes of it; `traced`: for the ray tracer (a model keeps its
/// detail, [`TRACED_MODEL_DETAIL`]), else for vector faces.
fn build(n: &Node, fx: &splinx_doc::Effect, traced: bool) -> Built {
    let p = crate::merged_params(&fx.id, &fx.params);
    let polys: Vec<(Vec<P2>, bool)> = outline(n)
        .iter()
        .flat_map(|(path, _)| crate::stylize::flatten(path))
        .map(|ring| {
            let closed = ring.len() > 2 && ring.first().zip(ring.last()).is_some_and(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs() < 1e-9);
            (ring.iter().map(|q| [q.x, q.y]).collect(), closed)
        })
        .collect();
    let mut mesh = if fx.id == MODEL {
        model_solid(n, &p, traced, fx.params.get("detail").and_then(Value::as_f64))
    } else {
        Arc::new(solid(&fx.id, &p, &polys))
    };
    // laid out again in UV space when asked (a model's own layout is chosen with its mesh, and kept)
    if fx.id != MODEL
        && let Some(method) = p.get("unwrap").and_then(Value::as_str).and_then(splinx_three::Unwrap::parse)
    {
        Arc::make_mut(&mut mesh).unwrap(method);
    }
    if !smoothed(&p) {
        // faceted, as asked (a mesh made with smooth normals drops them)
        if !mesh.vertex_normals.is_empty() {
            Arc::make_mut(&mut mesh).vertex_normals.clear();
        }
    } else if fx.id != MODEL {
        Arc::make_mut(&mut mesh).smooth(SMOOTH_CREASE);
    }
    // a solid can stand in front of the art plane (offsetZ)
    let forward = num(&p, "offsetZ", 0.0);
    if forward != 0.0 {
        Arc::make_mut(&mut mesh).translate([0.0, 0.0, forward]);
    }
    // jelly bounces: it hops (higher first, then settling), squashes as it lands and stretches as
    // it leaves, and sways; time in seconds, jiggle the hop's height in points
    let (jiggle, time) = (num(&p, "jiggle", 0.0), num(&p, "time", 0.0));
    if jiggle != 0.0 && time > 0.0 {
        let pts = || mesh.faces.iter().flat_map(|f| f.contours.iter().flatten());
        let (lo, hi) = pts().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[1]), b.max(q[1])));
        let (l, r) = pts().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
        let (span, cx) = ((hi - lo).max(1.0), (l + r) / 2.0);
        let decay = (-1.3 * time).exp();
        let phase = 7.0 * time;
        // hop: |sin| arcs; squash: largest at each landing (where the hop passes zero)
        let hop = jiggle * decay * phase.sin().abs();
        let squash = 0.16 * decay * (2.0 * phase).cos().max(0.0).powi(3) * (1.0 - phase.sin().abs());
        let stretch = 0.08 * decay * phase.sin().abs();
        let sy = 1.0 - squash + stretch;
        let sx = 1.0 + 0.7 * squash - 0.5 * stretch;
        Arc::make_mut(&mut mesh).warp(|q| {
            let up = (hi - q[1]) / span;
            let sway = 0.25 * jiggle * decay * (11.0 * time).sin() * up;
            [(q[0] - cx) * (sx - 1.0) + sway, -(hi - q[1]) * (sy - 1.0) - hop, 0.0]
        });
    }
    let rest = extent::of(&mesh).bounds;
    // jelly dropped onto what lies below it (along the depth): it falls from dropHeight, lands and
    // bounces lower each time (restitution 0.45), squashes flat on each landing and stretches as it
    // leaves, then wobbles as it settles (time in seconds since the drop)
    let drop = num(&p, "dropHeight", 0.0);
    if drop > 0.0 && time >= 0.0 {
        let st = splinx_sim::jelly_state(drop, time);
        let pts = || mesh.faces.iter().flat_map(|f| f.contours.iter().flatten());
        let (zlo, zhi) = pts().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[2]), b.max(q[2])));
        let (xlo, xhi, ylo, yhi) =
            pts().fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |(a, b, c, d), q| (a.min(q[0]), b.max(q[0]), c.min(q[1]), d.max(q[1])));
        let (cx, cy) = ((xlo + xhi) / 2.0, (ylo + yhi) / 2.0);
        let span = (xhi - xlo).max(yhi - ylo).max(1.0);
        let h = (zhi - zlo).max(1.0);
        let energy = (st.squash.abs() + 1.5 * (st.sway[0].abs() + st.sway[1].abs())).min(0.6);
        Arc::make_mut(&mut mesh).warp(|q| {
            // u: how far up the body (0 at the bottom); r: where across it (−½…½)
            let u = (q[2] - zlo) / h;
            let r = [(q[0] - cx) / span, (q[1] - cy) / span];
            // squashed flat it bulges most around its middle; stretched it narrows
            let bulge = st.squash.max(-0.15) * (0.3 + 0.7 * (std::f64::consts::PI * u).sin());
            // the top lags behind the bottom (sway), and a ripple runs across the body
            let wave = (r[0] * 11.0 + r[1] * 7.0 - time * 16.0).sin();
            let wave2 = (r[1] * 9.0 - r[0] * 5.0 - time * 13.0).cos();
            let sx = 0.45 * st.sway[0] * span * u.powf(1.2) + 0.012 * energy * span * wave2 * u;
            let sy = 0.45 * st.sway[1] * span * u.powf(1.2) + 0.012 * energy * span * wave * u;
            let dz = -(q[2] - zlo) * st.squash.clamp(-0.18, 0.5) + 0.18 * energy * h * wave * u + st.lift;
            [(q[0] - cx) * 0.22 * bulge + sx, (q[1] - cy) * 0.22 * bulge + sy, dz]
        });
    }
    // melting into water is a simulation, not a look: `melt` runs it (time, gravity, box). The water
    // material on its own is still water; documents made before `melt` existed melt as they did.
    let water = melts(&p);
    let kind = p.get("material").and_then(Value::as_str).and_then(MaterialKind::parse).unwrap_or(if water {
        MaterialKind::Water
    } else {
        MaterialKind::default()
    });
    let mut material = Material::of(kind);
    if let Some(o) = p.get("opacity").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        material.opacity = (o / 100.0).clamp(0.0, 1.0);
    }
    if let Some(r) = p.get("roughness").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        material.roughness = Some((r / 100.0).clamp(0.0, 1.0));
    }
    if let Some(v) = p.get("subsurface").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        material.subsurface = (v / 100.0).clamp(0.0, 1.0);
    }
    if let Some(d) = p.get("scatterDistance").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        material.scatter = d.clamp(0.01, 10_000.0);
    }
    if let Some(e) = p.get("emission").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        material.emission = e.clamp(0.0, 1000.0);
    }
    if let Some(d) = p.get("dispersion").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        material.dispersion = (d / 100.0).clamp(0.0, 1.0);
    }
    material.detail = detail_of(&p, &mesh);
    Built { mesh, rest, material, base: base_color(n), water, time, p }
}

/// The surface detail an effect's `detail` option asks for: {pattern: "noise"|"brushed"|"hammered"|"wood", scale: pt
/// (6), bump: % (50), roughness: % (0), color: % (0), angle: °}, centred on the solid.
fn detail_of(p: &Value, mesh: &Mesh) -> Option<splinx_three::Detail> {
    let d = p.get("detail").filter(|v| v.is_object())?;
    let pattern = d.get("pattern").and_then(Value::as_str).and_then(splinx_three::Pattern::parse)?;
    let pct = |k: &str, default: f64| (num(d, k, default) / 100.0).clamp(0.0, 1.0);
    Some(splinx_three::Detail {
        pattern,
        scale: num(d, "scale", 6.0).clamp(0.05, 10_000.0),
        bump: pct("bump", 50.0),
        roughness: pct("roughness", 0.0),
        color: pct("color", 0.0),
        angle: num(d, "angle", 0.0),
        origin: mesh.center(),
    })
}

/// The pivot an effect's parameters name, if any (pivotX, pivotY, pivotZ, pivotSize).
fn pivot_of(p: &Value) -> Option<([f64; 3], f64)> {
    match (p.get("pivotX").and_then(Value::as_f64), p.get("pivotY").and_then(Value::as_f64)) {
        (Some(x), Some(y)) => Some(([x, y, num(p, "pivotZ", 0.0)], num(p, "pivotSize", 0.0))),
        _ => None,
    }
}

/// A built solid drawn through `camera` and `lighting` (about `pivot`, else its own centre), as nodes
/// back to front.
/// One object melting into water: the object (its colour), its effect's parameters and its drawn faces.
struct WaterSource<'a> {
    node: &'a Node,
    p: &'a Value,
    faces: Vec<splinx_three::DrawnFace>,
}

/// The water of `sources` (one object, or every melting solid of a scene), simulated together as one
/// body of water keyed by `key`; poured into a `box` (the first source's, object space, projected
/// about `pivot`) it is clipped to that outline.
fn water_nodes(key: &Node, sources: &[WaterSource], camera: &Camera, pivot: ([f64; 3], f64), lighting: &Lighting, time: f64) -> Vec<Arc<Node>> {
    let Some(first) = sources.first() else { return vec![] };
    // water poured into a box: the box's opening (object space) projected gives the walls, the floor
    // and the outline the water is clipped to
    let opening: Vec<P2> = first.p.get("box").and_then(Value::as_array).map_or(vec![], |pts| {
        let z = num(first.p, "boxZ", 0.0);
        let pr = camera.projector(pivot.0, pivot.1);
        pts.iter().filter_map(|q| Some(pr.project([q.get(0)?.as_f64()?, q.get(1)?.as_f64()?, z]).0)).collect()
    });
    let art = water_art(key, sources, lighting, time, (opening.len() >= 3).then_some(&opening[..]));
    if opening.len() < 3 {
        return art;
    }
    let subs = vec![SubPath::polyline(&opening.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)];
    let mut path = Node::path(key.id, PathData::new(subs), Appearance::default());
    if let NodeKind::Path { clipping, .. } = &mut path.kind {
        *clipping = true;
    }
    let mut g = Node::group(key.id, std::iter::once(Arc::new(path)).chain(art).collect());
    if let NodeKind::Group { clip, .. } = &mut g.kind {
        *clip = true;
    }
    vec![Arc::new(g)]
}

/// At most this many shapes of mapped art per solid (untrusted documents).
const MAX_MAP_SHAPES: usize = 2000;

/// The art a 3D effect maps onto its solid (`maps`: [{art: [{d, fill, opacity?}], island, x, y, scale,
/// rotate, align, shade}]), in UV coordinates. Art is placed about its own centre: scaled, turned
/// (degrees, clockwise as on screen), then moved so that its centre lands where it is in the document
/// (align "art", the default on the front and the back: art drawn over the solid's front lands where it
/// was drawn) or at the island's centre (align "center", the default on the sides and on every face),
/// plus (x, y).
fn map_arts(p: &Value, mesh: &Mesh) -> Vec<splinx_three::MapArt> {
    let Some(list) = p.get("maps").and_then(Value::as_array) else { return vec![] };
    let mut budget = MAX_MAP_SHAPES;
    list.iter()
        .filter_map(|m| {
            // a checker covers every face unless told otherwise; art goes on the front
            let checker = m.get("checker").filter(|c| c.is_object());
            let island = match m.get("island").and_then(Value::as_str).unwrap_or(if checker.is_some() { "all" } else { "front" }) {
                "all" => None,
                s => Some(splinx_three::Island::parse(s)?),
            };
            if let Some(c) = checker {
                return checker_art(c, island, mesh, m.get("shade").and_then(Value::as_bool).unwrap_or(true));
            }
            let mut shapes: Vec<splinx_three::MapShape> = m
                .get("art")
                .and_then(Value::as_array)?
                .iter()
                .filter_map(|a| {
                    let bp = splinx_geom::BezPath::from_svg(a.get("d")?.as_str()?).ok()?;
                    let contours: Vec<Vec<P2>> = crate::stylize::flatten(&PathData::from_bezpath(&bp))
                        .into_iter()
                        .map(|r| r.iter().map(|q| [q.x, q.y]).filter(|q| q[0].is_finite() && q[1].is_finite()).collect::<Vec<P2>>())
                        .filter(|r| r.len() >= 3)
                        .collect();
                    let rgb = a.get("fill").and_then(Value::as_str).and_then(hex_rgb)?;
                    let alpha = a.get("opacity").and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(1.0, |o| (o / 100.0).clamp(0.0, 1.0));
                    (!contours.is_empty()).then_some(splinx_three::MapShape { contours, rgb, alpha })
                })
                .take(budget)
                .collect();
            budget -= shapes.len();
            let (lo, hi) =
                shapes.iter().flat_map(|s| s.contours.iter().flatten()).fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
                    ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
                });
            if lo[0] > hi[0] {
                return None;
            }
            let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let on_island = match m.get("align").and_then(Value::as_str) {
                Some("art") => false,
                Some("center" | "centre") => true,
                _ => !matches!(island, Some(splinx_three::Island::Front | splinx_three::Island::Back)),
            };
            let target =
                if on_island { mesh.island_bounds(island).map_or(centre, |(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]) } else { centre };
            let (scale, turn) = (num(m, "scale", 1.0).clamp(0.01, 100.0), num(m, "rotate", 0.0).to_radians());
            let (sin, cos) = turn.sin_cos();
            let (dx, dy) = (target[0] + num(m, "x", 0.0), target[1] + num(m, "y", 0.0));
            for q in shapes.iter_mut().flat_map(|s| s.contours.iter_mut().flatten()) {
                let (x, y) = ((q[0] - centre[0]) * scale, (q[1] - centre[1]) * scale);
                *q = [x * cos - y * sin + dx, x * sin + y * cos + dy];
            }
            let shade = m.get("shade").and_then(Value::as_bool).unwrap_or(true);
            Some(splinx_three::MapArt { island, shapes, shade })
        })
        .collect()
}

/// At most this many shapes, and this deep a nesting of symbols, in art turned into map art ([`map_art_shapes`]).
const MAX_ART_SHAPES: usize = 2000;
const MAX_ART_DEPTH: usize = 8;

/// The art of `n` as map art for a 3D effect's `maps` (`[{d, fill, opacity}]`, in paint order): every visible
/// filled path, compound path and type outline in it, with its fill's colour (a gradient by its first stop) and
/// opacity (the fill's times the objects'), in the coordinates the art has; symbol instances as their symbol's art
/// (`symbols` looks a symbol's art up by name). Strokes, images and unfilled shapes add nothing.
pub fn map_art_shapes(n: &Node, symbols: &dyn Fn(&str) -> Option<Arc<Node>>) -> Vec<Value> {
    fn walk(n: &Node, opacity: f64, depth: usize, symbols: &dyn Fn(&str) -> Option<Arc<Node>>, out: &mut Vec<Value>) {
        if !n.visible || depth > MAX_ART_DEPTH || out.len() >= MAX_ART_SHAPES {
            return;
        }
        let opacity = opacity * f64::from(n.opacity).clamp(0.0, 1.0);
        match &n.kind {
            NodeKind::Path { guide: false, clipping: false, .. } | NodeKind::Compound { .. } => {
                let Some(fill) = n.appearance.fill() else { return };
                let rgb = match &fill.paint {
                    Paint::Gradient(g) => g.gradient.stops.first().map(|s| s.color.to_rgb()),
                    p => p.color().map(|c| c.to_rgb()),
                };
                let Some([r, g, b]) = rgb else { return };
                let Some((path, _)) = crate::reshape::leaf_geometry(n) else { return };
                let d = path.to_bezpath().to_svg();
                if d.is_empty() {
                    return;
                }
                let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                out.push(serde_json::json!({
                    "d": d,
                    "fill": format!("#{:02x}{:02x}{:02x}", q(r), q(g), q(b)),
                    "opacity": (opacity * f64::from(fill.opacity).clamp(0.0, 1.0) * 100.0 * 10.0).round() / 10.0,
                }));
            }
            NodeKind::Text(_) => {
                if let Some(o) = crate::reshape::outline_text(n) {
                    walk(&o, opacity / f64::from(n.opacity).clamp(1e-9, 1.0), depth + 1, symbols, out);
                }
            }
            NodeKind::SymbolInstance { symbol, .. } => {
                if let Some(art) = symbols(symbol) {
                    let placed = crate::reshape::as_art(n, Some(&art));
                    if let Some(p) = placed {
                        walk(&p, opacity / f64::from(n.opacity).clamp(1e-9, 1.0), depth + 1, symbols, out);
                    }
                }
            }
            _ => {
                let clip = usize::from(n.clips());
                for c in n.children().into_iter().flatten().skip(clip) {
                    walk(c, opacity, depth + 1, symbols, out);
                }
            }
        }
    }
    let mut out = vec![];
    walk(n, 1.0, 0, symbols, &mut out);
    out
}

/// At most this many squares in a checker (larger squares past it).
const MAX_CHECKER_SQUARES: f64 = 40_000.0;

/// A UV checker (the test texture of 3D work): squares of `size` points in two colours over the island's
/// UV bounds (or every face's), the grid starting at their top left corner. One shape per colour: the
/// first colour under everything, the second's squares on it.
fn checker_art(c: &Value, island: Option<splinx_three::Island>, mesh: &Mesh, shade: bool) -> Option<splinx_three::MapArt> {
    let (lo, hi) = mesh.island_bounds(island)?;
    let (w, h) = ((hi[0] - lo[0]).max(1e-9), (hi[1] - lo[1]).max(1e-9));
    let size = num(c, "size", 20.0).max(0.01).max((w * h / MAX_CHECKER_SQUARES).sqrt());
    let colors: Vec<[f64; 3]> =
        c.get("colors").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().and_then(hex_rgb)).collect()).unwrap_or_default();
    let (a, b) = match colors.as_slice() {
        [a, b, ..] => (*a, *b),
        [a] => (*a, [1.0, 1.0, 1.0]),
        [] => ([0.15, 0.15, 0.18], [0.92, 0.92, 0.94]),
    };
    let (nx, ny) = ((w / size).ceil() as usize, (h / size).ceil() as usize);
    let square = |i: usize, j: usize| {
        let (x, y) = (lo[0] + i as f64 * size, lo[1] + j as f64 * size);
        vec![[x, y], [x + size, y], [x + size, y + size], [x, y + size]]
    };
    let under = vec![vec![[lo[0] - size, lo[1] - size], [hi[0] + size, lo[1] - size], [hi[0] + size, hi[1] + size], [lo[0] - size, hi[1] + size]]];
    let squares: Vec<Vec<P2>> =
        (0..ny).flat_map(|j| (0..nx).filter(move |i| (i + j) % 2 == 1).map(move |i| (i, j))).map(|(i, j)| square(i, j)).collect();
    Some(splinx_three::MapArt {
        island,
        shapes: vec![
            splinx_three::MapShape { contours: under, rgb: a, alpha: 1.0 },
            splinx_three::MapShape { contours: squares, rgb: b, alpha: 1.0 },
        ],
        shade,
    })
}

/// The map art laid on a solid, kept for its few latest (mesh, maps): turning a mapped solid only
/// reprojects its pieces instead of laying the art again (a checkered model's tens of thousands of squares).
fn laid_maps(p: &Value, mesh: &Mesh) -> Arc<splinx_three::MapPieces> {
    use std::hash::{Hash, Hasher};
    const KEEP: usize = 4;
    static LAID: std::sync::Mutex<Vec<(u64, Arc<splinx_three::MapPieces>)>> = std::sync::Mutex::new(Vec::new());
    let Some(maps) = p.get("maps").filter(|m| !m.is_null()) else { return Arc::new(splinx_three::map_pieces(mesh, &[])) };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    maps.to_string().hash(&mut h);
    for f in &mesh.faces {
        f.island.hash(&mut h);
        for q in f.contours.iter().flatten() {
            q.map(f64::to_bits).hash(&mut h);
        }
        for t in f.uv.iter().flatten() {
            t.map(f64::to_bits).hash(&mut h);
        }
    }
    mesh.vertex_normals.len().hash(&mut h);
    let key = h.finish();
    if let Some(hit) = LAID.lock().ok().and_then(|l| l.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return hit;
    }
    let laid = Arc::new(splinx_three::map_pieces(mesh, &map_arts(p, mesh)));
    if let Ok(mut l) = LAID.lock() {
        l.retain(|(k, _)| *k != key);
        l.insert(0, (key, laid.clone()));
        l.truncate(KEEP);
    }
    laid
}

/// A built solid's faces as drawn, back to front.
fn drawn_faces(b: &Built, camera: &Camera, lighting: &Lighting, pivot: Option<([f64; 3], f64)>) -> Vec<splinx_three::DrawnFace> {
    let laid = if b.water { Arc::new(splinx_three::map_pieces(&b.mesh, &[])) } else { laid_maps(&b.p, &b.mesh) };
    let pivot = pivot.or_else(|| Some(extent::of(&b.mesh).pivot()));
    splinx_three::draw_mapped_with(&b.mesh, camera, lighting, b.base, pivot, &b.material, &laid)
}

fn draw_built(n: &Node, b: &Built, camera: &Camera, lighting: &Lighting, pivot: Option<([f64; 3], f64)>) -> Vec<Arc<Node>> {
    let faces = drawn_faces(b, camera, lighting, pivot);
    if b.water {
        let (c, size) = pivot.unwrap_or_else(|| extent::of(&b.mesh).pivot());
        return water_nodes(n, &[WaterSource { node: n, p: &b.p, faces }], camera, (c, size), lighting, b.time);
    }
    solid_face_nodes(n, b, faces)
}

/// A built solid's drawn faces as art: [`face_nodes`], with its texture (an imported model's) multiplied over them.
fn solid_face_nodes(n: &Node, b: &Built, faces: Vec<splinx_three::DrawnFace>) -> Vec<Arc<Node>> {
    let layer = imported::shade_of(&b.p).and_then(|t| imported::texture_layer(n, &b.mesh, &faces, &t));
    let mut out = face_nodes(n, faces, b.material.see_through());
    out.extend(layer);
    out
}

/// Does this 3D effect draw the edges of its faces (Render › Wireframe, `render: "wireframe"`)?
pub fn renders_wireframe(p: &Value) -> bool {
    p.get("render").and_then(Value::as_str) == Some("wireframe")
}

/// How hidden edges are drawn: left out, dashed, or like the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HiddenEdges {
    Show,
    Hide,
    Dash,
}

/// The look of a wireframe from a 3D effect's parameters: `wireEdges` ("all" | "outline"), `wireHidden`
/// ("show" | "hide" | "dash"), `wireCrease` (°, 30), `wireColor` (#rrggbb; the object's stroke colour, else black)
/// and `wireWidth` (pt, 0.5).
struct WireLook {
    opts: splinx_three::WireOptions,
    hidden: HiddenEdges,
    color: Color,
    width: f64,
}

fn wire_look(n: &Node, p: &Value) -> WireLook {
    let edges = p.get("wireEdges").and_then(Value::as_str).and_then(splinx_three::WireEdges::parse).unwrap_or_default();
    let hidden = match p.get("wireHidden").and_then(Value::as_str) {
        Some("hide") => HiddenEdges::Hide,
        Some("dash" | "dashed") => HiddenEdges::Dash,
        _ => HiddenEdges::Show,
    };
    let own = || n.appearance.stroke().and_then(|s| s.paint.color());
    let color = match p.get("wireColor").and_then(Value::as_str).and_then(hex_rgb) {
        Some([r, g, b]) => Color::rgb(r as f32, g as f32, b as f32),
        None => own().unwrap_or(Color::BLACK),
    };
    let opts = splinx_three::WireOptions { edges, hidden: hidden != HiddenEdges::Show, crease: num(p, "wireCrease", 30.0).clamp(0.0, 180.0) };
    WireLook { opts, hidden, color, width: num(p, "wireWidth", 0.5).clamp(0.01, 100.0) }
}

/// The wireframe of `meshes` seen through `pr` as stroked paths, one per line of edges met end to end: a
/// group of the hidden edges (dashed, when asked) under a group of the seen ones.
fn wire_nodes(n: &Node, meshes: &[&Mesh], pr: &splinx_three::Projector, look: &WireLook) -> Vec<Arc<Node>> {
    let wire = splinx_three::wireframe(meshes, pr, &look.opts);
    let lines = |lines: &[Vec<P2>], dash: bool| -> Vec<Arc<Node>> {
        let mut stroke = StrokeLayer::new(Paint::solid(look.color), look.width);
        (stroke.join, stroke.cap) = (splinx_doc::LineJoin::Round, splinx_doc::LineCap::Round);
        if dash {
            // dashes a few widths long, so a thin or a thick line reads as dashed alike
            let k = (look.width * 4.0).max(1.5);
            stroke.dash = Some(splinx_doc::Dash { pattern: vec![k, 0.75 * k], offset: 0.0, align_corners: false });
            stroke.cap = splinx_doc::LineCap::Butt;
        }
        let ap = Appearance { items: vec![AppearanceItem::Stroke(stroke)], ..Appearance::default() };
        lines
            .iter()
            .filter(|l| l.len() >= 2)
            .map(|l| {
                let closed = l.len() > 3 && l.first().zip(l.last()).is_some_and(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-6);
                let pts: Vec<Point> = l[..if closed { l.len() - 1 } else { l.len() }].iter().map(|q| Point::new(q[0], q[1])).collect();
                Arc::new(Node::path(n.id, PathData::new(vec![SubPath::polyline(&pts, closed)]), ap.clone()))
            })
            .collect()
    };
    let mut out = vec![];
    if look.hidden == HiddenEdges::Dash && !wire.hidden.is_empty() {
        let mut g = Node::group(n.id, lines(&wire.hidden, true));
        g.name = Some("Hidden edges".into());
        out.push(Arc::new(g));
    }
    let mut seen = wire.visible;
    if look.hidden == HiddenEdges::Show {
        seen.extend(wire.hidden);
    }
    let mut g = Node::group(n.id, lines(&seen, false));
    g.name = Some("Edges".into());
    out.push(Arc::new(g));
    out
}

/// The art of an object with a 3D effect: a group (with the object's id, name and transparency)
/// of the solid's visible faces as filled paths, back to front. Each face is filled with its
/// shaded colour and edged with a hairline of the same colour, so neighbouring faces meet without
/// a seam. A group with a Scene effect draws its members' solids (and its flat art, turned) through
/// the scene's camera and lights, nearer solids over farther ones. `None` without a visible 3D
/// effect or without an outline to turn into a solid.
/// A solid's UV map: its faces at their texture coordinates, with their islands, and the art mapped onto
/// it (`maps`), in the same coordinates (`None` island: on every face).
pub struct UvMap {
    pub faces: Vec<(splinx_three::Island, Vec<Vec<P2>>)>,
    pub art: Vec<(Option<splinx_three::Island>, Vec<splinx_three::MapShape>)>,
}

/// The solid `n`'s 3D effect makes, as its mesh in UV space with the art mapped onto it. `None` without
/// a solid (no 3D effect, or a scene or 3D Rotate).
pub fn uv_map(n: &Node) -> Option<UvMap> {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    if fx.id == SCENE || fx.id == ROTATE || fx.id == SPLATS || fx.id == DETAIL {
        return None;
    }
    let b = build(n, fx, false);
    let art = map_arts(&b.p, &b.mesh).into_iter().map(|m| (m.island, m.shapes)).collect();
    Some(UvMap { faces: b.mesh.faces.iter().map(|f| (f.island, f.uv.clone())).collect(), art })
}

pub fn three_d_art(n: &Node) -> Option<Node> {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    if fx.id == SCENE {
        return scene_art(n, &crate::merged_params(&fx.id, &fx.params));
    }
    if fx.id == ROTATE {
        let p = crate::merged_params(&fx.id, &fx.params);
        if renders_wireframe(&p) {
            // the art's outline, flat and turned: its edges about the art's centre, as Rotate turns it
            let b = n.geometric_bounds()?;
            let mesh = build(n, fx, false).mesh;
            let (c, size) = ([(b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0, 0.0], (b.width().powi(2) + b.height().powi(2)).sqrt());
            return Some(group_like(n, wire_nodes(n, &[&mesh], &view(&p).0.projector(c, size), &wire_look(n, &p))));
        }
        return rotated_art(n, &p, None);
    }
    if fx.id == SPLATS {
        return Some(splat_frame_art(n));
    }
    if fx.id == DETAIL {
        return detail::detail_art(n);
    }
    let b = build(n, fx, false);
    let (camera, lighting) = view(&b.p);
    let pivot = pivot_of(&b.p);
    if renders_wireframe(&b.p) {
        let (c, size) = pivot.unwrap_or_else(|| extent::of(&b.mesh).pivot());
        return Some(group_like(n, wire_nodes(n, &[&b.mesh], &camera.projector(c, size), &wire_look(n, &b.p))));
    }
    let mut art = vec![];
    // a single solid can throw a soft shadow on the wall just behind it or the floor below it
    if b.p.get("shadow").and_then(Value::as_bool).unwrap_or(false)
        && !b.water
        && let Some(plane) = shadow_plane(&b.p, &b.mesh)
    {
        let (c, size) = pivot.unwrap_or_else(|| extent::of(&b.mesh).pivot());
        let pr = camera.projector(c, size);
        let darkness = num(&b.p, "shadowDarkness", 45.0) / 100.0;
        let v = ShadowView { camera: &camera, lighting: &lighting, pr: &pr, darkness, softness: softness_of(&b.p) };
        art.extend(shadow_nodes(n.id, &[&b.mesh], &plane, &v, None));
    }
    art.extend(draw_built(n, &b, &camera, &lighting, pivot));
    Some(group_like(n, art))
}

/// A solid of `n` alone as triangles in paint order, the picture [`three_d_art`] gives as one path a face: what the canvas
/// draws while the solid is turned and lit. `None` when there is more to it than its opaque faces (a scene, a shadow,
/// mapped art, a texture, water, a wireframe, an adjustment of its own).
pub fn solid_triangles(n: &Node) -> Option<Vec<splinx_three::FaceTriangle>> {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    if !matches!(fx.id.as_str(), EXTRUDE | REVOLVE | INFLATE | MODEL) || n.appearance.effects.iter().filter(|e| e.visible).count() > 1 {
        return None;
    }
    let shown = |k: &str| fx.params.get(k).is_some_and(|v| !(v.is_null() || v.as_bool() == Some(false) || v.as_array().is_some_and(Vec::is_empty)));
    if shown("shadow") || shown("maps") || renders_wireframe(&fx.params) || melts(&fx.params) {
        return None;
    }
    let b = build(n, fx, false);
    if b.water || imported::shade_of(&b.p).is_some() {
        return None;
    }
    let (camera, lighting) = view(&b.p);
    let pivot = pivot_of(&b.p).or_else(|| Some(extent::of(&b.mesh).pivot()));
    splinx_three::draw_triangles(&b.mesh, &camera, &lighting, b.base, pivot, &b.material)
}

/// One member of a scene: a solid, or flat art turned with the scene.
enum Member<'a> {
    Solid(&'a Node, Box<Built>),
    /// Flat art (a label of a linear map of space is worked out first: owned).
    Flat(Cow<'a, Node>),
    /// A line in space ([`line`]): drawn through its own 3D points (worked out first under a linear map of space).
    Line(Cow<'a, Node>),
}

/// A 3D scene: the group's members (in groups too) share the scene's camera and lights, turn about
/// the centre of them all and are painted back to front by their depth, so a nearer solid covers a
/// farther one. Members keep their own kind, size, bevel, material and depth offset; their own view
/// and light settings give way to the scene's. Members without a 3D effect turn as flat art.
/// A scene's members (its solids built, its flat art as is), in nested groups too.
fn scene_members(n: &Node, traced: bool) -> Vec<Member<'_>> {
    let stage = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == SCENE).is_some_and(|fx| is_stage(&fx.params));
    // a linear map of space: its members are worked out from its matrix
    let space = crate::linear_space::space_of(n).map(|p| {
        let p = crate::merged_params(crate::linear_space::LINEAR_SPACE, p);
        let m = crate::linear_space::space_matrix(&p);
        (p, m)
    });
    fn collect<'a>(n: &'a Node, traced: bool, stage: bool, space: Option<&(Value, splinx_math::linalg::Mat)>, out: &mut Vec<Member<'a>>) {
        for c in n.children().into_iter().flatten() {
            if !c.visible {
                continue;
            }
            if let Some((sp, m)) = space
                && let Some(r) = crate::linear_space::resolve(sp, m, c)
            {
                if !r.visible {
                    continue;
                }
                if line::is_line(&r) {
                    if line::points_of(&r).is_some() {
                        out.push(Member::Line(Cow::Owned(r)));
                    }
                } else {
                    out.push(Member::Flat(Cow::Owned(r)));
                }
                continue;
            }
            // a flow in space: the lines it draws now
            if let Some(lines) = crate::flow3d::resolve(c) {
                out.extend(lines.into_iter().filter(|l| line::points_of(l).is_some()).map(|l| Member::Line(Cow::Owned(l))));
                continue;
            }
            if line::is_line(c) {
                if line::points_of(c).is_some() {
                    out.push(Member::Line(Cow::Borrowed(c)));
                }
                continue;
            }
            match c.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id)) {
                // a plane is the art itself in a vector scene, a surface with its material in a traced one
                // a splat scene has no solid to share a scene with: left out of it
                Some(fx) if fx.id == SPLATS || fx.id == DETAIL => {}
                Some(fx) if fx.id != SCENE && (fx.id != ROTATE || traced) => {
                    let mut b = Box::new(build(c, fx, traced));
                    // (an imported member keeps the file's height)
                    if stage && !(fx.id == MODEL && imported::is_anchored(&b.p)) {
                        // on a stage it stands on the floor: from its offset up, its front face (the art) on top
                        let up = num(&b.p, "offsetZ", 0.0) - b.rest.0[2];
                        lift(&mut b, up);
                        b.rest.0[2] += up;
                        b.rest.1[2] += up;
                    }
                    // its depth in the scene (Place in 3D, keyable as z): the solid moves along the scene's z
                    lift(&mut b, c.place3d.map_or(0.0, |p| p.z));
                    out.push(Member::Solid(c, b))
                }
                Some(_) => out.push(Member::Flat(Cow::Borrowed(c))),
                None if matches!(c.kind, NodeKind::Group { .. } | NodeKind::Layer { .. }) => collect(c, traced, stage, space, out),
                None => out.push(Member::Flat(Cow::Borrowed(c))),
            }
        }
    }
    let mut members = vec![];
    collect(n, traced, stage, space.as_ref(), &mut members);
    if let Some(op) = scene_boolean(n) {
        combine_members(&mut members, op);
    }
    members
}

/// The members of scene `n` that are faded out: at opacity 0, or in a group of the scene at opacity 0. They still
/// count for the scene's camera framing (so a member fading in doesn't move the camera) but aren't drawn or traced.
fn faded_out(n: &Node) -> std::collections::HashSet<splinx_doc::NodeId> {
    fn walk(n: &Node, faded: bool, out: &mut std::collections::HashSet<splinx_doc::NodeId>) {
        for c in n.children().into_iter().flatten() {
            let f = faded || c.opacity <= 0.0;
            if f {
                out.insert(c.id);
            }
            if matches!(c.kind, NodeKind::Group { .. } | NodeKind::Layer { .. }) {
                walk(c, f, out);
            }
        }
    }
    let mut out = std::collections::HashSet::new();
    walk(n, false, &mut out);
    out
}

/// A scene member's own effects after its 3D effect (an outer glow, a blur, a drop shadow) round the art it draws
/// in the scene: a group with those effects, so they apply to the solid as drawn, as they do to a solid of its own.
fn with_own_effects(c: &Node, art: Vec<Arc<Node>>) -> Vec<Arc<Node>> {
    let fx = &c.appearance.effects;
    let Some(at) = fx.iter().rposition(|e| e.visible && is_three_d(&e.id)) else { return art };
    let after: Vec<splinx_doc::Effect> = fx[at + 1..].iter().filter(|e| e.visible).cloned().collect();
    if after.is_empty() || art.is_empty() {
        return art;
    }
    let mut g = Node::group(c.id, art);
    g.appearance.effects = after;
    vec![Arc::new(g)]
}

/// Move a built solid `dz` along the scene's z (its surface detail with it). Its bounds at rest stay where they were
/// built, so a solid raised or dropped in over time doesn't move the scene's camera.
fn lift(b: &mut Built, dz: f64) {
    if dz == 0.0 || !dz.is_finite() {
        return;
    }
    Arc::make_mut(&mut b.mesh).translate([0.0, 0.0, dz]);
    if let Some(d) = &mut b.material.detail {
        d.origin[2] += dz;
    }
}

/// The boolean a scene's `boolean` option asks for: its solids combined into one.
fn scene_boolean(n: &Node) -> Option<splinx_three::csg::Op> {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == SCENE)?;
    fx.params.get("boolean").and_then(Value::as_str).and_then(splinx_three::csg::Op::parse)
}

/// A scene's closed solids (not melting into water) combined by `op` into one, in place of the first of them
/// (the base: the backmost in the stacking order, as Pathfinder's Minus Front keeps the back object). The result
/// keeps the base's material, colour and settings; the scene still turns about all of them, so changing the
/// boolean doesn't move the camera. Combined meshes are kept, so turning the scene doesn't combine them again.
fn combine_members<'a>(members: &mut Vec<Member<'a>>, op: splinx_three::csg::Op) {
    use std::hash::{Hash, Hasher};
    use std::sync::{Mutex, OnceLock};
    let at: Vec<usize> = members
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m, Member::Solid(_, b) if !b.water && b.mesh.closed && !b.mesh.faces.is_empty()))
        .map(|(i, _)| i)
        .collect();
    if at.len() < 2 {
        return;
    }
    let built = |i: usize| match &members[i] {
        Member::Solid(_, b) => Some(&**b),
        Member::Flat(_) | Member::Line(_) => None,
    };
    let meshes: Vec<&Mesh> = at.iter().filter_map(|i| built(*i)).map(|b| &*b.mesh).collect();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (op as u8).hash(&mut h);
    for m in &meshes {
        m.faces.len().hash(&mut h);
        for f in &m.faces {
            for q in f.contours.iter().flatten() {
                q.map(f64::to_bits).hash(&mut h);
            }
            for u in f.uv.iter().flatten() {
                u.map(f64::to_bits).hash(&mut h);
            }
        }
    }
    let key = h.finish();
    type Done = Mutex<Vec<(u64, Arc<Mesh>)>>;
    static DONE: OnceLock<Done> = OnceLock::new();
    let done = DONE.get_or_init(|| Mutex::new(vec![]));
    let cached = done.lock().ok().and_then(|d| d.iter().find(|(k, _)| *k == key).map(|(_, m)| m.clone()));
    let result = match cached {
        Some(m) => m,
        None => {
            let Some(m) = splinx_three::csg::boolean(&meshes, op) else { return };
            let m = Arc::new(m);
            if let Ok(mut d) = done.lock() {
                d.retain(|(k, _)| *k != key);
                d.push((key, m.clone()));
                // a handful of scenes being edited at once
                if d.len() > 8 {
                    d.remove(0);
                }
            }
            m
        }
    };
    let rest = at.iter().filter_map(|i| built(*i)).fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(lo, hi), b| {
        (std::array::from_fn(|k| lo[k].min(b.rest.0[k])), std::array::from_fn(|k| hi[k].max(b.rest.1[k])))
    });
    let first = at[0];
    let (node, combined): (&'a Node, Built) = match &members[first] {
        Member::Solid(node, base) => {
            let mut mesh = (*result).clone();
            if smoothed(&base.p) {
                mesh.smooth(SMOOTH_CREASE);
            }
            (node, Built { mesh: Arc::new(mesh), rest, material: base.material, base: base.base, water: false, time: base.time, p: base.p.clone() })
        }
        Member::Flat(_) | Member::Line(_) => return,
    };
    let mut k = 0;
    members.retain(|_| {
        let keep = k == first || !at.contains(&k);
        k += 1;
        keep
    });
    // the members before the base are unchanged, so it is still at `first`
    members[first] = Member::Solid(node, Box::new(combined));
}

/// What a scene turns about: the centre and size of everything in it (solids at rest). Lines in space are left out
/// (one that follows moving points doesn't move the camera), unless there is nothing else.
fn scene_frame(members: &[Member]) -> Option<([f64; 3], f64)> {
    let only_lines = members.iter().all(|m| matches!(m, Member::Line(_)));
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut grow = |q: [f64; 3]| {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    };
    for m in members {
        match m {
            Member::Solid(_, b) => {
                grow(b.rest.0);
                grow(b.rest.1);
            }
            Member::Flat(c) => {
                if let Some(r) = c.geometric_bounds() {
                    grow([r.x0, r.y0, 0.0]);
                    grow([r.x1, r.y1, 0.0]);
                }
            }
            Member::Line(c) if only_lines => line::points_of(c).into_iter().flatten().for_each(&mut grow),
            Member::Line(_) => {}
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let center = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let size = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt();
    Some((center, size))
}

/// Faces `faces` (indices into the mesh the solid `solid` makes, as in [`uv_map`]) where they are drawn
/// on the page: their outlines projected through the view of `root` (the solid itself, or the scene it
/// is in), faces turned away from the viewer left out. For highlighting part of a solid.
pub fn faces_on_page(root: &Node, solid: splinx_doc::NodeId, faces: &[usize]) -> Vec<Vec<P2>> {
    let Some(fx) = root.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id)) else { return vec![] };
    let (mesh, camera, (center, size)) = if fx.id == SCENE {
        let p = crate::merged_params(&fx.id, &fx.params);
        let members = scene_members(root, false);
        let Some(frame) = scene_frame(&members) else { return vec![] };
        let Some(b) = members.into_iter().find_map(|m| match m {
            Member::Solid(c, b) if c.id == solid => Some(b),
            _ => None,
        }) else {
            return vec![];
        };
        (b.mesh.clone(), view(&p).0, (frame.0, eye_size(&p, frame.1)))
    } else if root.id == solid && fx.id != ROTATE && fx.id != SPLATS && fx.id != DETAIL {
        let b = build(root, fx, false);
        let frame = pivot_of(&b.p).unwrap_or_else(|| extent::of(&b.mesh).pivot());
        (b.mesh, view(&b.p).0, frame)
    } else {
        return vec![];
    };
    let pr = camera.projector(center, size);
    let toward = camera.to_object([0.0, 0.0, 1.0]);
    faces
        .iter()
        .filter_map(|i| mesh.faces.get(*i))
        .filter(|f| !mesh.closed || f.normal[0] * toward[0] + f.normal[1] * toward[1] + f.normal[2] * toward[2] > 0.0)
        .flat_map(|f| f.contours.iter().map(|c| c.iter().map(|q| pr.project(*q).0).collect::<Vec<P2>>()).collect::<Vec<_>>())
        .collect()
}

fn scene_art(n: &Node, p: &Value) -> Option<Node> {
    let members = scene_members(n, false);
    let faded = faded_out(n);
    if members.is_empty() {
        return None;
    }
    let (center, size) = scene_frame(&members)?;
    let size = eye_size(p, size);
    // the camera: turned about its target, which is shown at the view point, enlarged by the zoom
    let lens = Lens::of(p, center);
    let target = lens.target;
    let pivot = Some((target, size));
    let (camera, lighting) = view(p);
    let pr = camera.projector(target, size);
    if renders_wireframe(p) {
        // every solid's edges at once, so nearer solids hide the edges of farther ones (flat art as flat faces)
        let flats: Vec<Mesh> = members
            .iter()
            .filter_map(|m| match m {
                Member::Flat(c) => Some(splinx_three::flat(
                    &outline(c)
                        .iter()
                        .flat_map(|(path, _)| crate::stylize::flatten(path))
                        .map(|r| r.iter().map(|q| [q.x, q.y]).collect())
                        .collect::<Vec<_>>(),
                )),
                Member::Solid(..) | Member::Line(_) => None,
            })
            .collect();
        let meshes: Vec<&Mesh> = members
            .iter()
            .filter_map(|m| match m {
                Member::Solid(_, b) => Some(&*b.mesh),
                Member::Flat(_) | Member::Line(_) => None,
            })
            .chain(flats.iter())
            .collect();
        let mut art = wire_nodes(n, &meshes, &pr, &wire_look(n, p));
        // lines in space over the edges, as they are
        art.extend(members.iter().filter_map(|m| match m {
            Member::Line(c) => line::drawn(c, &|q| pr.project(q), lens.zoom).map(|(_, a)| Arc::new(a)),
            _ => None,
        }));
        return Some(lens.frame(group_like(n, art)));
    }
    // each member's art and its depth (the mean depth of its points: larger is nearer)
    // (depth, art, the member it draws)
    let mut layers: Vec<(f64, Vec<Arc<Node>>, Option<usize>)> = vec![];
    // the members drawn upright (labels), with the point in space they are pinned to and their half size on the page
    let mut billboards: Vec<(usize, [f64; 3], [f64; 2])> = vec![];
    // each solid's box in space and its mean depth (melting ones and faded-out ones have none)
    let solid_at: Vec<Option<SolidAt>> = members
        .iter()
        .map(|m| match m {
            Member::Solid(c, b) if !b.water && c.opacity > 0.0 => {
                let (mut lo, mut hi, mut sum, mut cnt) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], 0.0, 0usize);
                for q in b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                    sum += pr.project(*q).1;
                    cnt += 1;
                }
                (cnt > 0).then_some((lo, hi, sum / cnt as f64))
            }
            _ => None,
        })
        .collect();
    // the extent of all the solids across the floor: a solid reaching across a large part of it (a table, a cloth) is
    // ordered by its farthest point
    let span = solid_at.iter().flatten().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(l, h), (lo, hi, _)| {
        ([l[0].min(lo[0]), l[1].min(lo[1])], [h[0].max(hi[0]), h[1].max(hi[1])])
    });
    let wide = |lo: [f64; 3], hi: [f64; 3]| (0..2).any(|k| hi[k] - lo[k] > WIDE * (span.1[k] - span.0[k]).max(1e-9));
    // the solids whose box lies inside solid `mi`'s box `lo`…`hi` (and isn't the same box)
    let inside = |mi: usize, lo: [f64; 3], hi: [f64; 3]| -> Vec<usize> {
        (0..solid_at.len())
            .filter(|j| *j != mi)
            .filter(|j| {
                solid_at[*j].is_some_and(|(l, h, _)| {
                    (0..3).all(|k| l[k] >= lo[k] - 0.5 && h[k] <= hi[k] + 0.5) && (0..3).any(|k| l[k] > lo[k] + 0.5 || h[k] < hi[k] - 0.5)
                })
            })
            .collect()
    };
    // the solids each solid lies inside
    let mut holders: Vec<Vec<usize>> = vec![vec![]; solid_at.len()];
    for (i, s) in solid_at.iter().enumerate() {
        if let Some((lo, hi, _)) = s {
            for j in inside(i, *lo, *hi) {
                holders[j].push(i);
            }
        }
    }
    // a solid and what lies inside its box go in as one unit at the solid's depth (its back faces, what it holds by
    // their own depth, its front faces), so nothing else is drawn between its back and its front: a book stack whose
    // books hold their spine bands stays in order book by book. A solid inside several goes with the largest.
    // each solid's depth in the order: a wide solid (a table, a cloth) goes in at its farthest point, since at its
    // mean depth its near parts would pull it over what stands beside or behind them (a book stack next to a cloth
    // hanging towards the viewer); what stands on a support or beside it is drawn after it
    let several = solid_at.iter().flatten().count() > 1;
    let placed: Vec<Option<f64>> = members
        .iter()
        .zip(&solid_at)
        .map(|(m, at)| {
            let (lo, hi, depth) = (*at)?;
            Some(match m {
                Member::Solid(_, b) if several && wide(lo, hi) => {
                    b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|q| pr.project(*q).1).fold(f64::INFINITY, f64::min)
                }
                _ => depth,
            })
        })
        .collect();
    let volume = |i: usize| solid_at[i].map_or(0.0, |(lo, hi, _)| (0..3).map(|k| (hi[k] - lo[k]).max(0.0)).product::<f64>());
    // an opaque solid ordered face by face (a small scene member: a book, its paint order worked out where its faces
    // overlap) is drawn whole, and what it holds after it, the faces it covers left out; cut in two by depth, its
    // order would come apart at the cut (the book's board went under its pages in steps)
    let whole = |c: &Node, b: &Built| b.mesh.concave && !b.material.see_through() && c.opacity >= 1.0;
    let opaque_holder = |i: usize| -> Option<usize> {
        let outer = holders.get(i)?.iter().copied().max_by(|a, b| volume(*a).total_cmp(&volume(*b)))?;
        match members.get(outer) {
            Some(Member::Solid(hc, hb)) if whole(hc, hb) => Some(outer),
            _ => None,
        }
    };
    let unit_depth = |i: usize| -> Option<f64> {
        let outer = holders.get(i)?.iter().copied().max_by(|a, b| volume(*a).total_cmp(&volume(*b)))?;
        let (h, own) = (placed[outer]?, solid_at[i]?.2);
        Some(h + UNIT_GAP * 1e-2 * ((own - h) / 100.0).tanh())
    };
    for (mi, m) in members.iter().enumerate() {
        match m {
            // melting solids are poured into one body of water below
            Member::Solid(_, b) if b.water => {}
            // faded out: nothing to draw
            Member::Solid(c, _) if c.opacity <= 0.0 => {}
            // in a faded-out group: nothing to draw
            Member::Solid(c, _) if faded.contains(&c.id) => {}
            Member::Flat(c) | Member::Line(c) if faded.contains(&c.id) => {}
            Member::Solid(c, b) => {
                let Some((lo, hi, depth)) = solid_at[mi] else { continue };
                // a fading solid fades as one: its faces composited together at its opacity, so its hidden faces
                // never show through; its own effects (a glow) round them
                let fade = |faces: Vec<Arc<Node>>| {
                    let faces = with_own_effects(c, faces);
                    if c.opacity < 1.0 { vec![Arc::new(group_like(c, faces))] } else { faces }
                };
                // solids inside this one's box (a ball in a glass case): its faces behind them are drawn before
                // them and the rest after, so they show through its front, not over it
                let inner: Vec<f64> = inside(mi, lo, hi).into_iter().filter_map(|j| solid_at[j]).map(|s| s.2).collect();
                if inner.is_empty() {
                    let depth = unit_depth(mi).or(placed[mi]).unwrap_or(depth);
                    // inside an opaque solid (a band round a book's spine), drawn after it: its faces the solid
                    // covers there are left out
                    if let Some(Member::Solid(_, hb)) = opaque_holder(mi).and_then(|h| solid_at[h].and(members.get(h)))
                        && !b.water
                    {
                        let faces = uncovered(drawn_faces(b, &camera, &lighting, pivot), &b.mesh, &hb.mesh, &pr);
                        layers.push((depth, fade(solid_face_nodes(c, b, faces)), Some(mi)));
                        continue;
                    }
                    layers.push((depth, fade(draw_built(c, b, &camera, &lighting, pivot)), Some(mi)));
                    continue;
                }
                let at = unit_depth(mi).or(placed[mi]).unwrap_or(depth);
                if whole(c, b) {
                    layers.push((at - UNIT_GAP, with_own_effects(c, draw_built(c, b, &camera, &lighting, pivot)), Some(mi)));
                    continue;
                }
                let split = inner.iter().sum::<f64>() / inner.len() as f64;
                let faces = drawn_faces(b, &camera, &lighting, pivot);
                let (back, front): (Vec<_>, Vec<_>) = faces.into_iter().partition(|f| f.depth < split);
                layers.push((at - UNIT_GAP, fade(solid_face_nodes(c, b, back)), Some(mi)));
                layers.push((at + UNIT_GAP, fade(solid_face_nodes(c, b, front)), Some(mi)));
            }
            Member::Flat(c) => {
                let place = c.place3d.unwrap_or_default();
                let Some(r) = c.geometric_bounds() else { continue };
                let anchor = [(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, place.z];
                let (at, depth) = pr.project(anchor);
                if place.face {
                    // upright at its projected centre: moved, never turned, so text stays crisp
                    let mut art = (**c).clone();
                    art.appearance.effects.retain(|e| !is_three_d(&e.id));
                    art.transform(kurbo::Affine::translate((at[0] - anchor[0], at[1] - anchor[1])), false);
                    billboards.push((mi, anchor, [r.width() / 2.0, r.height() / 2.0]));
                    layers.push((depth, vec![Arc::new(art)], Some(mi)));
                } else if let Some(art) = rotated_art_at(c, p, pivot, place.z) {
                    layers.push((depth, vec![Arc::new(art)], Some(mi)));
                }
            }
            Member::Line(c) => {
                if let Some((depth, art)) = line::drawn(c, &|q| pr.project(q), lens.zoom) {
                    layers.push((depth, vec![Arc::new(art)], Some(mi)));
                }
            }
        }
    }
    // every melting solid of the scene in one simulation: their waters meet, push and merge
    let waters: Vec<(usize, WaterSource)> = members
        .iter()
        .enumerate()
        .filter_map(|(mi, m)| match m {
            Member::Solid(c, b) if b.water => {
                Some((mi, WaterSource { node: c, p: &b.p, faces: splinx_three::draw_with(&b.mesh, &camera, &lighting, b.base, pivot, &b.material) }))
            }
            _ => None,
        })
        .collect();
    if let Some(&(mi, _)) = waters.first() {
        let time = members.iter().find_map(|m| match m {
            Member::Solid(_, b) if b.water => Some(b.time),
            _ => None,
        });
        let sources: Vec<WaterSource> = waters.into_iter().map(|(_, s)| s).collect();
        let art = water_nodes(n, &sources, &camera, (target, size), &lighting, time.unwrap_or(0.0));
        layers.push((f64::INFINITY, art, Some(mi)));
    }
    layers.sort_by(|a, b| a.0.total_cmp(&b.0));
    order_planes(&mut layers, &members, &pr);
    order_billboards(&mut layers, &billboards, &members, &pr);
    order_lines(&mut layers, &members, &pr);
    // cast shadows: solids standing in front of the scene's main front face (the largest, e.g. a logo's
    // plate) shadow it, clipped to the faces at that depth. The order is then: what lies behind, the
    // receiving faces, their shadows, and the solids standing on them, each part back to front.
    if p.get("shadows").and_then(Value::as_bool).unwrap_or(true) {
        let front_of = |b: &Built| -> Option<(f64, f64)> {
            let f = b.mesh.faces.iter().find(|f| f.part == splinx_three::Part::Front)?;
            let pts = || f.contours.iter().flatten();
            let z = pts().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
            let (x0, x1, y0, y1) =
                pts().fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |(a, b, c, d), q| (a.min(q[0]), b.max(q[0]), c.min(q[1]), d.max(q[1])));
            Some((z, (x1 - x0) * (y1 - y0)))
        };
        let solids: Vec<(usize, &Built)> = members
            .iter()
            .enumerate()
            .filter_map(|(i, m)| match m {
                Member::Solid(_, b) if !b.water => Some((i, &**b)),
                _ => None,
            })
            .collect();
        let plane = solids.iter().filter_map(|(_, b)| front_of(b)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|f| f.0);
        if let Some(plane) = plane {
            let receivers: Vec<usize> =
                solids.iter().filter(|(_, b)| front_of(b).is_some_and(|f| (f.0 - plane).abs() < 0.75)).map(|(i, _)| *i).collect();
            let casters: Vec<usize> = solids
                .iter()
                .filter(|(i, b)| {
                    // (a solid inside another, a ball in a glass case, stays between the case's back and front)
                    !receivers.contains(i)
                        && holders[*i].is_empty()
                        && b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|q| q[2]).fold(f64::INFINITY, f64::min) >= plane - 0.5
                })
                .map(|(i, _)| *i)
                .collect();
            let built = |i: usize| match members.get(i) {
                Some(Member::Solid(_, b)) => Some(b),
                _ => None,
            };
            let meshes: Vec<&Mesh> = casters.iter().filter_map(|i| built(*i)).map(|b| &*b.mesh).collect();
            if !meshes.is_empty() {
                let clip: Vec<Vec<P2>> = receivers
                    .iter()
                    .filter_map(|i| built(*i))
                    .flat_map(|b| b.mesh.faces.iter().filter(|f| f.part == splinx_three::Part::Front))
                    .flat_map(|f| f.contours.iter().map(|c| c.iter().map(|q| pr.project(*q).0).collect::<Vec<P2>>()))
                    .collect();
                let darkness = num(p, "shadowDarkness", 45.0) / 100.0;
                let v = ShadowView { camera: &camera, lighting: &lighting, pr: &pr, darkness, softness: softness_of(p) };
                let shade = shadow_nodes(n.id, &meshes, &splinx_three::ShadowPlane::wall(plane), &v, Some(clip));
                // (what lies inside a caster goes with it: a ball in a glass case stays between its back and front)
                let (front, rest): (Vec<_>, Vec<_>) = layers.into_iter().partition(|l| {
                    l.2.is_some_and(|i| casters.contains(&i) || holders.get(i).is_some_and(|h| h.iter().any(|c| casters.contains(c))))
                });
                let last_receiver = rest.iter().rposition(|l| l.2.is_some_and(|i| receivers.contains(&i)));
                let mut ordered = rest;
                ordered.insert(last_receiver.map_or(0, |k| k + 1), (0.0, shade, None));
                ordered.extend(front);
                layers = ordered;
                // the casters moved to the end: the planes lying on them (a sheet on a stacked slab) go after them
                // again
                order_planes(&mut layers, &members, &pr);
                // and put the upright members among the solids again, so a label over a
                // caster (a lid on a box) stays over it
                order_billboards(&mut layers, &billboards, &members, &pr);
                order_lines(&mut layers, &members, &pr);
            }
        }
    }
    order_line_ends(&mut layers, &members);
    // each member's points on the page with their depth, for depth of field along a member reaching through depth
    let reach = |mi: usize| -> Vec<([f64; 2], f64)> {
        match members.get(mi) {
            Some(Member::Solid(_, b)) if !b.water => b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|q| pr.project(*q)).collect(),
            Some(Member::Flat(c)) if !c.place3d.unwrap_or_default().face => {
                let z = c.place3d.unwrap_or_default().z;
                c.geometric_bounds().map_or(vec![], |r| {
                    [[r.x0, r.y0, z], [r.x1, r.y0, z], [r.x0, r.y1, z], [r.x1, r.y1, z]].into_iter().map(|q| pr.project(q)).collect()
                })
            }
            Some(Member::Line(c)) => line::points_of(c).unwrap_or_default().into_iter().map(|q| pr.project(q)).collect(),
            _ => vec![],
        }
    };
    depth_of_field(&mut layers, p, size, lens.affine(), &reach);
    Some(lens.frame(group_like(n, layers.into_iter().flat_map(|(_, l, _)| l).collect())))
}

/// The blur radius (pt) depth of field gives art at view depth `depth`: with the lens's `aperture` (pt: what lies one
/// scene `size` off the focus spreads over that many points) and the sharp depth `focus`, a spread of
/// aperture · |depth − focus| / size, drawn as a Gaussian of half that radius. 0 without an aperture.
pub fn blur_at(aperture: f64, focus: f64, size: f64, depth: f64) -> f64 {
    if !(aperture > 0.0 && depth.is_finite()) {
        return 0.0;
    }
    (aperture * (depth - focus).abs() / size.max(1e-6) / 2.0).min(200.0)
}

/// Depth of field for a vector scene (`aperture`, `focus`): each member's art blurred by its distance from the focus
/// depth, with the live Gaussian blur (a group around the member's art, so a solid's faces blur as one). A member
/// reaching through depth (a long block receding from the viewer, a floor) is blurred along its length: `reach` gives
/// its points on the page with their depths, and when their blur radii differ by more than [`DOF_SPREAD`] the
/// member's art gets one blur whose radius changes continuously across the page ([`crate::DEPTH_BLUR`]), from the
/// depth fitted as a plane over the page. `page` is the transform the scene's art is placed by afterwards (its lens).
fn depth_of_field(layers: &mut [SceneLayer], p: &Value, size: f64, page: kurbo::Affine, reach: &dyn Fn(usize) -> Vec<([f64; 2], f64)>) {
    let (aperture, focus) = (num(p, "aperture", 0.0), num(p, "focus", 0.0));
    if aperture <= 0.0 {
        return;
    }
    for (depth, art, member) in layers.iter_mut() {
        if art.is_empty() {
            continue;
        }
        let id = art[0].id;
        let effect = match member.and_then(|mi| depth_field(&reach(mi), aperture, focus, size)) {
            Some(field) => splinx_doc::Effect { id: crate::DEPTH_BLUR.into(), params: field.moved(page).params(), visible: true },
            None => {
                let r = blur_at(aperture, focus, size, *depth);
                if r < 0.05 {
                    continue;
                }
                splinx_doc::Effect { id: "blur.gaussian".into(), params: serde_json::json!({ "radius": r }), visible: true }
            }
        };
        let mut g = Node::group(id, std::mem::take(art));
        g.appearance.effects.push(effect);
        *art = vec![Arc::new(g)];
    }
}

/// A member is blurred along its depth once its blur radii differ by more than this (pt).
const DOF_SPREAD: f64 = 0.5;

/// The blur radius across the page of a member with page points and depths `pts`, `None` when one radius serves (it
/// is level in depth, or its radii differ by at most [`DOF_SPREAD`]). Its depth is fitted as a plane over the page by
/// least squares, $z \approx \bar z + a\,(x - \bar x) + b\,(y - \bar y)$, so the radius
/// $A\,\lvert z - f\rvert / (2S)$ ([`blur_at`]) is the absolute value of a linear function of the page point, held to
/// the range the member's points take.
fn depth_field(pts: &[([f64; 2], f64)], aperture: f64, focus: f64, size: f64) -> Option<crate::RadiusField> {
    let pts: Vec<&([f64; 2], f64)> = pts.iter().filter(|(q, d)| q[0].is_finite() && q[1].is_finite() && d.is_finite()).collect();
    if pts.len() < 3 {
        return None;
    }
    let rs = pts.iter().map(|(_, d)| blur_at(aperture, focus, size, *d));
    let (rlo, rhi) = rs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), r| (a.min(r), b.max(r)));
    if rhi - rlo <= DOF_SPREAD {
        return None;
    }
    // least squares about the centroid: [Sxx Sxy; Sxy Syy] (a, b) = (Sxd, Syd)
    let n = pts.len() as f64;
    let (mx, my, md) = pts.iter().fold((0.0, 0.0, 0.0), |(x, y, d), (q, dq)| (x + q[0] / n, y + q[1] / n, d + dq / n));
    let (mut sxx, mut sxy, mut syy, mut sxd, mut syd) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (q, d) in &pts {
        let (x, y, d) = (q[0] - mx, q[1] - my, d - md);
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sxd += x * d;
        syd += y * d;
    }
    let det = sxx * syy - sxy * sxy;
    if !det.is_finite() || det.abs() <= 1e-9 * (sxx * syy).max(1e-12) {
        return None;
    }
    let (a, b) = ((sxd * syy - syd * sxy) / det, (syd * sxx - sxd * sxy) / det);
    if !(a.hypot(b).is_finite() && a.hypot(b) > 1e-9) {
        return None;
    }
    // r = k |z − f| with k = A / (2S): the signed radius k (z − f) is linear over the page
    let k = aperture / size.max(1e-6) / 2.0;
    Some(crate::RadiusField { at: [mx, my], slope: [k * a, k * b], radius: k * (md - focus), min: rlo, max: rhi.min(200.0) })
}

/// A scene's camera beyond its turn: the point it looks at and turns about (`targetX/Y/Z`), where that point is
/// shown on the page (`viewX/Y`) and how much it enlarges (`zoom`, %). The scene is projected about the target,
/// then moved and scaled on the page, $q \mapsto v + z\,(q - t_{xy})$; with every number unset this is the
/// identity and the scene draws as it always has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub target: [f64; 3],
    pub view: [f64; 2],
    pub zoom: f64,
}

impl Lens {
    /// The lens of scene parameters `p` for a scene whose members are centred at `center`.
    pub fn of(p: &Value, center: [f64; 3]) -> Lens {
        let target = [num(p, "targetX", center[0]), num(p, "targetY", center[1]), num(p, "targetZ", center[2])];
        let view = [num(p, "viewX", center[0]), num(p, "viewY", center[1])];
        Lens { target, view, zoom: (num(p, "zoom", 100.0) / 100.0).clamp(0.01, 100.0) }
    }

    /// The page transform after projecting about the target.
    pub fn affine(&self) -> kurbo::Affine {
        kurbo::Affine::translate((self.view[0], self.view[1]))
            * kurbo::Affine::scale(self.zoom)
            * kurbo::Affine::translate((-self.target[0], -self.target[1]))
    }

    /// `art` (drawn about the target) placed by the lens; untouched when the lens changes nothing.
    fn frame(&self, mut art: Node) -> Node {
        let a = self.affine();
        if a.as_coeffs().iter().zip(kurbo::Affine::IDENTITY.as_coeffs()).all(|(x, y)| (x - y).abs() < 1e-12) {
            return art;
        }
        if let Some(children) = art.children_mut() {
            for c in children.iter_mut() {
                Arc::make_mut(c).transform(a, true);
            }
        }
        art
    }
}

/// The lens scene `n` draws through with parameters `p` (its unset numbers filled in from its members' centre).
pub fn scene_lens(n: &Node, p: &Value) -> Option<Lens> {
    let members = scene_members(n, false);
    let (center, _) = scene_frame(&members)?;
    Some(Lens::of(p, center))
}

/// What `camera.frame` writes: the target, zoom and view point that show `ids` (members of scene `n`, or groups
/// holding them) as large as fits in `area` (x0, y0, x1, y1: the artboard), shown at its centre, less `margin` (a
/// share of its width and height on each side), at the scene's camera turn `p`. Without an area, the area the whole
/// scene takes on the page at rest, about the scene's view point.
/// The view depth (pt from the camera's target, + towards the viewer) of members `ids` of scene `n` (and what lies
/// inside them), the mean of their corners': the `focus` that keeps them sharp.
pub fn member_depth(n: &Node, p: &Value, ids: &[splinx_doc::NodeId]) -> Option<f64> {
    let members = scene_members(n, false);
    let (center, size) = scene_frame(&members)?;
    let (camera, _) = view(p);
    let pr = camera.projector(Lens::of(p, center).target, eye_size(p, size));
    let mut chosen = std::collections::HashSet::new();
    n.walk(&mut |c: &Node| {
        if ids.contains(&c.id) {
            c.walk(&mut |d: &Node| {
                chosen.insert(d.id);
            });
        }
    });
    let (mut sum, mut cnt) = (0.0, 0usize);
    for m in &members {
        let pts: Vec<[f64; 3]> = match m {
            Member::Solid(c, b) if chosen.contains(&c.id) => b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten().copied()).collect(),
            Member::Flat(c) if chosen.contains(&c.id) => {
                let z = c.place3d.unwrap_or_default().z;
                c.geometric_bounds().map(|r| vec![[(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, z]]).unwrap_or_default()
            }
            Member::Line(c) if chosen.contains(&c.id) => line::points_of(c).unwrap_or_default(),
            _ => vec![],
        };
        for q in pts {
            sum += pr.project(q).1;
            cnt += 1;
        }
    }
    (cnt > 0).then_some(sum / cnt as f64)
}

/// Where member `id` of scene `n` is in the scene's space (x, y on the page, z off it): a flat member's centre at its
/// depth, a solid's box centre as it is placed, a line's first point. `None` when `id` isn't a member.
pub fn member_point(n: &Node, id: splinx_doc::NodeId) -> Option<[f64; 3]> {
    scene_members(n, false).iter().find_map(|m| match m {
        Member::Solid(c, b) if c.id == id => {
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for q in b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                }
            }
            (lo[0] <= hi[0]).then(|| std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0))
        }
        Member::Flat(c) if c.id == id => {
            let r = c.geometric_bounds()?;
            Some([(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, c.place3d.unwrap_or_default().z])
        }
        Member::Line(c) if c.id == id => line::points_of(c)?.first().copied(),
        _ => None,
    })
}

/// Where scene `n` (parameters `p`) draws `id` on the page: a member, a group holding members, or an object inside a
/// flat member, projected through the scene's camera and placed by its lens (a solid by its corners, flat art lying
/// in its plane by its turned outline, an upright label moved to its projected centre). `None` when the scene draws
/// nothing of `id`.
pub fn member_bounds(n: &Node, p: &Value, id: splinx_doc::NodeId) -> Option<kurbo::Rect> {
    let members = scene_members(n, false);
    let (center, size) = scene_frame(&members)?;
    let lens = Lens::of(p, center);
    let (camera, _) = view(p);
    let size = eye_size(p, size);
    let pr = camera.projector(lens.target, size);
    let pivot = Some((lens.target, size));
    // `id` and everything inside it
    let mut chosen = std::collections::HashSet::new();
    n.walk(&mut |c: &Node| {
        if c.id == id {
            c.walk(&mut |d: &Node| {
                chosen.insert(d.id);
            });
        }
    });
    let mut out: Option<kurbo::Rect> = None;
    let mut add = |r: kurbo::Rect| out = Some(out.map_or(r, |o| o.union(r)));
    for m in &members {
        match m {
            Member::Solid(c, b) if chosen.contains(&c.id) => {
                for q in b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
                    let (a, _) = pr.project(*q);
                    add(kurbo::Rect::new(a[0], a[1], a[0], a[1]));
                }
            }
            Member::Solid(..) => {}
            Member::Line(c) if chosen.contains(&c.id) => {
                if let Some(r) = line::drawn(c, &|q| pr.project(q), lens.zoom).and_then(|(_, a)| a.geometric_bounds()) {
                    add(r);
                }
            }
            Member::Line(_) => {}
            Member::Flat(c) => {
                // the member itself, or the object inside it
                let mut part = None;
                c.walk(&mut |d: &Node| {
                    if part.is_none() && chosen.contains(&d.id) && (d.id == id || d.id == c.id) {
                        part = Some(d);
                    }
                });
                let Some(part) = part else { continue };
                let place = c.place3d.unwrap_or_default();
                if place.face {
                    let (Some(r), Some(pb)) = (c.geometric_bounds(), part.geometric_bounds()) else { continue };
                    let anchor = [(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, place.z];
                    let (at, _) = pr.project(anchor);
                    add(pb + kurbo::Vec2::new(at[0] - anchor[0], at[1] - anchor[1]));
                } else if let Some(r) = rotated_art_at(part, p, pivot, place.z).and_then(|a| a.geometric_bounds()) {
                    add(r);
                }
            }
        }
    }
    out.map(|r| lens.affine().transform_rect_bbox(r))
}

pub fn scene_fit(n: &Node, p: &Value, ids: &[splinx_doc::NodeId], margin: f64, area: Option<[f64; 4]>) -> Option<Lens> {
    let members = scene_members(n, false);
    let (center, size) = scene_frame(&members)?;
    let size = eye_size(p, size);
    let (camera, _) = view(p);
    // the ids and everything inside them
    let mut chosen = std::collections::HashSet::new();
    n.walk(&mut |c: &Node| {
        if ids.contains(&c.id) {
            c.walk(&mut |d: &Node| {
                chosen.insert(d.id);
            });
        }
    });
    let corners = |m: &Member| -> Vec<[f64; 3]> {
        match m {
            Member::Solid(c, b) => {
                // where it is placed now (its rest bounds at its depth)
                let (lo, hi) = b.rest;
                let dz = c.place3d.map_or(0.0, |p| p.z);
                (0..8)
                    .map(|k| {
                        [if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, dz + if k & 4 == 0 { lo[2] } else { hi[2] }]
                    })
                    .collect()
            }
            Member::Flat(c) => {
                let z = c.place3d.unwrap_or_default().z;
                c.geometric_bounds().map(|r| vec![[r.x0, r.y0, z], [r.x1, r.y0, z], [r.x0, r.y1, z], [r.x1, r.y1, z]]).unwrap_or_default()
            }
            Member::Line(c) => line::points_of(c).unwrap_or_default(),
        }
    };
    let id_of = |m: &Member| match m {
        Member::Solid(c, _) => c.id,
        Member::Flat(c) | Member::Line(c) => c.id,
    };
    let all: Vec<[f64; 3]> = members.iter().flat_map(corners).collect();
    let picked: Vec<[f64; 3]> = members.iter().filter(|m| chosen.contains(&id_of(m))).flat_map(corners).collect();
    if picked.is_empty() {
        return None;
    }
    let bbox3 = |pts: &[[f64; 3]]| {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for q in pts {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]
    };
    let extent = |pr: &splinx_three::Projector, pts: &[[f64; 3]]| {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for q in pts {
            let (a, _) = pr.project(*q);
            (x0, y0, x1, y1) = (x0.min(a[0]), y0.min(a[1]), x1.max(a[0]), y1.max(a[1]));
        }
        ([(x0 + x1) / 2.0, (y0 + y1) / 2.0], (x1 - x0).max(1e-6), (y1 - y0).max(1e-6))
    };
    // the area the whole scene takes as drawn at rest, and the chosen ones' extent about their own centre
    let (w_all, h_all) = match area {
        Some([x0, y0, x1, y1]) => (x1 - x0, y1 - y0),
        None => {
            let (_, w, h) = extent(&camera.projector(center, size), &all);
            (w, h)
        }
    };
    let target = bbox3(&picked);
    let pr = camera.projector(target, size);
    let (_, w, h) = extent(&pr, &picked);
    let m = margin.clamp(0.0, 0.45);
    let zoom = ((1.0 - 2.0 * m) * w_all / w).min((1.0 - 2.0 * m) * h_all / h).clamp(0.01, 100.0);
    // shown at the area's centre, else where the scene's view point is (the members' centre unless set)
    let view = match area {
        Some([x0, y0, x1, y1]) => [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
        None => Lens::of(p, center).view,
    };
    Some(Lens { target, view, zoom })
}

/// The faces as filled paths (see [`three_d_art`]).
fn face_nodes(n: &Node, faces: Vec<splinx_three::DrawnFace>, see_through: bool) -> Vec<Arc<Node>> {
    let made = splinx_three::in_stretches(faces.len(), 1500, &|stretch| {
        faces
            .get(stretch)
            .unwrap_or_default()
            .iter()
            .map(|f| {
                let subs =
                    f.contours.iter().map(|c| SubPath::polyline(&c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)).collect();
                let rgb = |c: [f64; 3]| Color::rgb(c[0] as f32, c[1] as f32, c[2] as f32);
                let paint = match f.gradient() {
                    Some(g) => {
                        let mut gp = GradientPaint::new(Gradient::new(
                            GradientKind::Linear,
                            vec![
                                GradientStop { opacity: g.from_alpha as f32, ..GradientStop::new(0.0, rgb(g.from)) },
                                GradientStop { opacity: g.to_alpha as f32, ..GradientStop::new(1.0, rgb(g.to)) },
                            ],
                        ));
                        gp.geom = Some(GradientGeom {
                            start: Point::new(g.start[0], g.start[1]),
                            end: Point::new(g.end[0], g.end[1]),
                            aspect: 1.0,
                            focal: None,
                        });
                        // and the exact shading behind it: the corners' colours interpolated across triangles, which
                        // the renderer draws (two faces then agree along the edge they share: no grid of faces, nothing
                        // to crawl as the solid turns); exports keep the linear gradient
                        gp.freeform = shading_triangles(f);
                        Paint::Gradient(Box::new(gp))
                    }
                    None => Paint::solid(rgb(f.rgb)),
                };
                let gradient = matches!(paint, Paint::Gradient(_));
                // a see-through face: its opacity on the fill (a gradient carries it in its stops), and no
                // seam hairline (overlapping translucent edges would show as darker lines)
                let mut fill = FillLayer::new(paint.clone());
                if !gradient {
                    fill.opacity = f.alpha as f32;
                }
                // (mapped art overlaps its neighbours a hair already: no hairline, which would fatten it)
                let items = if see_through || f.mapped {
                    vec![AppearanceItem::Fill(fill)]
                } else {
                    // round joins: a mitred hairline would shoot spikes out of the sliver triangles along a silhouette
                    let mut seam = StrokeLayer::new(paint, 0.3);
                    seam.join = splinx_doc::LineJoin::Round;
                    vec![AppearanceItem::Fill(fill), AppearanceItem::Stroke(seam)]
                };
                let mut face = Node::path(n.id, PathData::new(subs), Appearance { items, ..Appearance::default() });
                if let NodeKind::Path { rule, .. } = &mut face.kind {
                    *rule = FillRule::EvenOdd;
                }
                // art on a face that isn't convex: clipped to the face's outline
                if let Some(outline) = &f.clip {
                    let subs =
                        outline.iter().map(|c| SubPath::polyline(&c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)).collect();
                    let mut mask = Node::path(n.id, PathData::new(subs), Appearance::default());
                    if let NodeKind::Path { clipping, rule, .. } = &mut mask.kind {
                        (*clipping, *rule) = (true, FillRule::EvenOdd);
                    }
                    let mut g = Node::group(n.id, vec![Arc::new(mask), Arc::new(face)]);
                    if let NodeKind::Group { clip, .. } = &mut g.kind {
                        *clip = true;
                    }
                    return Arc::new(g);
                }
                Arc::new(face)
            })
            .collect::<Vec<Arc<Node>>>()
    });
    made.into_iter().flatten().collect()
}

/// A smooth face's exact shading: its corners with their colours and opacities, and the fan of triangles across
/// it (a face of one convex contour), as a freeform field the renderer interpolates linearly (Gouraud).
fn shading_triangles(f: &splinx_three::DrawnFace) -> Option<splinx_doc::color::Freeform> {
    use splinx_doc::color::freeform::{Freeform, FreeformPoint};
    let (cols, contour) = (f.vertex_rgb.as_ref()?.first()?, f.contours.first()?);
    if f.contours.len() != 1 || contour.len() < 3 || cols.len() != contour.len() || f.clip.is_some() {
        return None;
    }
    let alphas = f.vertex_alpha.as_ref().and_then(|a| a.first());
    let points = contour
        .iter()
        .zip(cols)
        .enumerate()
        .map(|(i, (p, c))| FreeformPoint {
            opacity: alphas.and_then(|a| a.get(i)).copied().unwrap_or(f.alpha) as f32,
            ..FreeformPoint::new(Point::new(p[0], p[1]), Color::rgb(c[0] as f32, c[1] as f32, c[2] as f32))
        })
        .collect();
    let n = contour.len() as u32;
    Some(Freeform { points, triangles: (1..n - 1).map(|i| [0, i, i + 1]).collect(), ..Default::default() })
}

/// A group of `children` that takes over `n`'s identity, name and transparency.
/// What a splat scene's frame is as art: the frame itself, unpainted (it bounds the picture for culling and is what a
/// click hits; the picture is drawn by the renderer, [`splat_job`]).
fn splat_frame_art(n: &Node) -> Node {
    let mut frame = n.clone();
    frame.appearance = splinx_doc::Appearance::default();
    group_like(n, vec![Arc::new(frame)])
}

fn group_like(n: &Node, children: Vec<Arc<Node>>) -> Node {
    let mut g = Node::group(n.id, children);
    (g.visible, g.locked) = (n.visible, n.locked);
    g.name = n.name.clone();
    g.opacity = n.opacity;
    g.blend = n.blend;
    g.isolate = n.isolate;
    g.mask = n.mask.clone();
    g.attrs = n.attrs.clone();
    g
}

/// The water a solid melts into, `time` seconds after it melted, simulated from where the solid is
/// drawn (`faces`), each source's water dyed its colour. The simulation is kept between calls, keyed
/// by everything but the time, and stepped forward, so playing the time forward costs one step per
/// frame (also when the art is rebuilt each frame). Params:
/// `shelfX0`, `shelfX1`, `shelfY` (a ledge the water lands on and pours off), `floorY`.
fn water_art(n: &Node, sources: &[WaterSource], lighting: &Lighting, time: f64, opening: Option<&[P2]>) -> Vec<Arc<Node>> {
    let Some(first) = sources.first() else { return vec![] };
    let p = first.p;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    // the last few bodies of water, keyed by what they are (shape, parameters, colours) rather than by
    // object, so art rebuilt each frame (an animation script) still steps forward instead of starting
    // over: when each was last used, the water, and snapshots of it on the way (going back in time starts
    // from the latest one before, not from the beginning)
    static CACHE: OnceLock<Mutex<HashMap<u64, Body>>> = OnceLock::new();
    // the water drawn at a moment, per object: frames played back or scrubbed to (kept from a recording, so
    // the same objects) are drawn again without simulating; the value: when it was last used, its size in
    // bytes, the shapes
    type Drawn = (HashMap<u64, (u64, usize, Vec<Arc<Node>>)>, usize);
    static DRAWN: OnceLock<Mutex<Drawn>> = OnceLock::new();
    static USE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    const KEPT: usize = 8;
    const DRAWN_BYTES: usize = 256 << 20;
    // a snapshot every this many ticks (1/240 s) of water, at most SNAPSHOTS of them (then every other one
    // goes and the spacing doubles)
    const SNAPSHOT_EVERY: i64 = 240;
    const SNAPSHOTS: usize = 12;
    struct Body {
        used: u64,
        fluid: splinx_sim::Fluid,
        snapshots: Vec<splinx_sim::Fluid>,
        every: i64,
    }
    // a moment in whole ticks, as `Fluid::advance_to` rounds it
    let ticks = |t: f64| ((t.max(0.0) * 240.0) + 1e-6).floor() as i64;
    let faces: Vec<&splinx_three::DrawnFace> = sources.iter().flat_map(|s| s.faces.iter()).collect();
    let shape: Vec<Vec<P2>> = faces.iter().flat_map(|f| f.contours.iter().cloned()).collect();
    let sig = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for s in sources {
            let mut key_params = s.p.clone();
            if let Some(m) = key_params.as_object_mut() {
                m.remove("time");
            }
            key_params.to_string().hash(&mut h);
            // its colour dyes the water from the start
            base_color(s.node).map(f64::to_bits).hash(&mut h);
        }
        for q in shape.iter().flatten() {
            q[0].to_bits().hash(&mut h);
            q[1].to_bits().hash(&mut h);
        }
        h.finish()
    };
    // the moment on the water's clock (whole 1/240 s), as `Fluid::advance_to` rounds it
    let tick = ticks(time);
    let time = tick as f64 / 240.0;
    let lights: Vec<splinx_sim::SurfaceLight> =
        lighting.lights.iter().map(|l| splinx_sim::SurfaceLight { dir: l.dir, highlight: l.highlight }).collect();
    let drawn_key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (sig, n.id.0, tick).hash(&mut h);
        for l in &lights {
            l.dir.map(f64::to_bits).hash(&mut h);
            l.highlight.to_bits().hash(&mut h);
        }
        h.finish()
    };
    if let Ok(mut d) = DRAWN.get_or_init(|| Mutex::new((HashMap::new(), 0))).lock()
        && let Some(hit) = d.0.get_mut(&drawn_key)
    {
        hit.0 = USE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return hit.2.clone();
    }
    let bottom = shape.iter().flatten().fold(f64::MIN, |m, q| m.max(q[1]));
    let fresh = || {
        // one even grid over the union of the drawn faces (a point is water if any face covers it):
        // the faces overlap, so seeding each would pack the water far too densely
        let mut f = splinx_sim::Fluid::from_region(&[], 2.5, -1e5, 1e5, 1e5);
        let inside = |q: P2, c: &[P2]| {
            let n = c.len();
            let mut odd = false;
            for i in 0..n {
                let (a, b) = (c[i], c[(i + n - 1) % n]);
                if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0] {
                    odd = !odd;
                }
            }
            odd
        };
        // which source's water a point is: the first whose drawn faces cover it
        let covered = |q: P2| sources.iter().position(|s| s.faces.iter().any(|face| face.contours.iter().filter(|c| inside(q, c)).count() % 2 == 1));
        let (x0, x1, y0, y1) = shape
            .iter()
            .flatten()
            .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |(a, b, c, d), q| (a.min(q[0]), b.max(q[0]), c.min(q[1]), d.max(q[1])));
        let h = num(p, "waterSpacing", 2.5).clamp(1.0, 40.0);
        // more water than the shape holds (waterVolume > 1): the shape swollen outwards, cell by cell, until
        // it holds that much more, at the water's own density (packing it tighter would burst)
        let volume = num(p, "waterVolume", 1.0).clamp(0.5, 4.0);
        let margin = if volume > 1.0 { 24 } else { 0 };
        let (gx0, gy0) = (x0 - margin as f64 * h, y0 - margin as f64 * h);
        let (nx, ny) = (((x1 - x0) / h).ceil() as usize + 1 + 2 * margin, ((y1 - y0) / h).ceil() as usize + 1 + 2 * margin);
        let mut cells: Vec<Option<usize>> = vec![None; nx * ny];
        for j in margin..ny.saturating_sub(margin) {
            for i in margin..nx.saturating_sub(margin) {
                cells[j * nx + i] = covered([gx0 + (i as f64 + 0.5) * h, gy0 + (j as f64 + 0.5) * h]);
            }
        }
        let want = (cells.iter().flatten().count() as f64 * volume) as usize;
        for _ in 0..margin {
            if cells.iter().flatten().count() >= want {
                break;
            }
            let prev = cells.clone();
            for j in 1..ny.saturating_sub(1) {
                for i in 1..nx.saturating_sub(1) {
                    let k = j * nx + i;
                    if prev[k].is_none() {
                        // the swollen water takes its neighbour's colour
                        cells[k] = prev[k - 1].or(prev[k + 1]).or(prev[k - nx]).or(prev[k + nx]);
                    }
                }
            }
        }
        let dyes: Vec<[f64; 3]> = sources.iter().map(|s| splinx_sim::dye(base_color(s.node))).collect();
        let (mut pts, mut dye) = (vec![], vec![]);
        for (k, c) in cells.iter().enumerate() {
            if let Some(src) = c
                && pts.len() < splinx_sim::MAX_PARTICLES
            {
                pts.push([gx0 + ((k % nx) as f64 + 0.5) * h, gy0 + ((k / nx) as f64 + 0.5) * h]);
                dye.push(dyes[*src]);
            }
        }
        f.spacing = h;
        f.vel = vec![[0.0; 2]; pts.len()];
        f.pos = pts;
        f.dye = dye;
        f.mixing = num(p, "mixing", 1.0).clamp(0.0, 20.0);
        f.floor = num(p, "floorY", bottom + 600.0);
        // in a box: its opening's sides are the walls and its bottom the floor
        if let Some(o) = opening {
            let (x0, x1, y1) = o.iter().fold((f64::MAX, f64::MIN, f64::MIN), |(a, b, c), q| (a.min(q[0]), b.max(q[0]), c.max(q[1])));
            (f.left, f.right, f.floor) = (x0, x1, y1);
            f.container = Some(o.to_vec());
        }
        if let (Some(x0), Some(x1), Some(y)) =
            (p.get("shelfX0").and_then(Value::as_f64), p.get("shelfX1").and_then(Value::as_f64), p.get("shelfY").and_then(Value::as_f64))
        {
            f.shelf = Some((x0, x1, y));
        }
        f.gravity = num(p, "gravity", 700.0);
        f
    };
    let fluid = {
        let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() else { return vec![] };
        let now = USE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if !cache.contains_key(&sig)
            && cache.len() >= KEPT
            && let Some(oldest) = cache.iter().min_by_key(|(_, b)| b.used).map(|(k, _)| *k)
        {
            cache.remove(&oldest);
        }
        let body = cache.entry(sig).or_insert_with(|| Body { used: now, fluid: fresh(), snapshots: vec![], every: SNAPSHOT_EVERY });
        body.used = now;
        if body.fluid.time > time + 1e-9 {
            // back in time: from the latest snapshot at or before it
            body.fluid = body.snapshots.iter().rev().find(|f| f.time <= time + 1e-9).cloned().unwrap_or_else(&fresh);
        }
        // at most 20 s of catching up per call, keeping a snapshot at each whole step of `every` ticks
        let mut at = ticks(body.fluid.time);
        let to = tick.min(at + 20 * 240);
        loop {
            let next = (at / body.every + 1) * body.every;
            if next > to {
                break;
            }
            body.fluid.advance_to(next as f64 / 240.0);
            at = next;
            if body.snapshots.last().is_none_or(|f| ticks(f.time) < at) {
                body.snapshots.push(body.fluid.clone());
                if body.snapshots.len() > SNAPSHOTS {
                    body.every *= 2;
                    let every = body.every;
                    body.snapshots.retain(|f| ticks(f.time) % every == 0);
                }
            }
        }
        body.fluid.advance_to(to as f64 / 240.0);
        body.fluid.clone()
    };
    let mut out: Vec<Arc<Node>> = vec![];
    // the solid fades out in the first quarter second as the water takes its place
    let fade = (1.0 - time / 0.25).clamp(0.0, 1.0);
    if fade > 0.0 {
        for f in &faces {
            let subs = f.contours.iter().map(|c| SubPath::polyline(&c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)).collect();
            let mut fill = FillLayer::new(Paint::solid(Color::rgb(f.rgb[0] as f32, f.rgb[1] as f32, f.rgb[2] as f32)));
            fill.opacity = (f.alpha * fade) as f32;
            let mut face = Node::path(n.id, PathData::new(subs), Appearance { items: vec![AppearanceItem::Fill(fill)], ..Appearance::default() });
            if let NodeKind::Path { rule, .. } = &mut face.kind {
                *rule = FillRule::EvenOdd;
            }
            out.push(Arc::new(face));
        }
    }
    let grow = 1.0 - fade;
    for w in splinx_sim::water(&fluid, &lights) {
        let subs = w.contours.iter().map(|c| SubPath::polyline(&c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)).collect();
        let mut fill = FillLayer::new(Paint::solid(Color::rgb(w.rgb[0] as f32, w.rgb[1] as f32, w.rgb[2] as f32)));
        fill.opacity = (w.alpha * grow) as f32;
        let mut shape = Node::path(n.id, PathData::new(subs), Appearance { items: vec![AppearanceItem::Fill(fill)], ..Appearance::default() });
        if let NodeKind::Path { rule, .. } = &mut shape.kind {
            *rule = FillRule::EvenOdd;
        }
        out.push(Arc::new(shape));
    }
    // kept for drawing this moment again, the least recently used going first past the budget
    if let Ok(mut d) = DRAWN.get_or_init(|| Mutex::new((HashMap::new(), 0))).lock() {
        let bytes = 256 + out.iter().map(|n| 512 + path_bytes(n)).sum::<usize>();
        let (map, total) = &mut *d;
        while *total + bytes > DRAWN_BYTES {
            let Some(oldest) = map.iter().min_by_key(|(_, e)| e.0).map(|(k, _)| *k) else { break };
            if let Some(e) = map.remove(&oldest) {
                *total -= e.1;
            }
        }
        if bytes <= DRAWN_BYTES {
            let used = USE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if let Some(old) = map.insert(drawn_key, (used, bytes, out.clone())) {
                *total -= old.1;
            }
            *total += bytes;
        }
    }
    out
}

/// About how many bytes a drawn path's geometry takes.
fn path_bytes(n: &Node) -> usize {
    match &n.kind {
        NodeKind::Path { path, .. } => path.subpaths.iter().map(|s| 32 + std::mem::size_of::<splinx_geom::Anchor>() * s.anchors.len()).sum(),
        _ => 0,
    }
}

/// 3D Rotate: the object's own art (fills, strokes, type as outlines) with every point turned and
/// projected, so it keeps its look and only tilts in space. Curves are flattened finely first.
/// `faces` of `mesh` drawn, without those a face of `cover` lies in front of at their middle on the page (a band round
/// a book's spine, its parts inside the book left out). Paint order is kept.
fn uncovered(faces: Vec<splinx_three::DrawnFace>, mesh: &Mesh, cover: &Mesh, pr: &splinx_three::Projector) -> Vec<splinx_three::DrawnFace> {
    // the cover's triangles on the page (x, y, depth; larger nearer) with their boxes
    let tris: Vec<([[f64; 3]; 3], [f64; 4])> = cover
        .faces
        .iter()
        .filter_map(|f| {
            let c = f.contours.first().filter(|c| c.len() == 3)?;
            let t = [0, 1, 2].map(|k| {
                let (q, z) = pr.project(c[k]);
                [q[0], q[1], z]
            });
            let b = [
                t[0][0].min(t[1][0]).min(t[2][0]),
                t[0][1].min(t[1][1]).min(t[2][1]),
                t[0][0].max(t[1][0]).max(t[2][0]),
                t[0][1].max(t[1][1]).max(t[2][1]),
            ];
            Some((t, b))
        })
        .collect();
    let covered = |fi: usize| {
        let Some(c) = mesh.faces.get(fi).and_then(|f| f.contours.first()).filter(|c| !c.is_empty()) else { return false };
        let n = c.len() as f64;
        let (x, y, z) = c.iter().map(|q| pr.project(*q)).fold((0.0, 0.0, 0.0), |a, (q, z)| (a.0 + q[0] / n, a.1 + q[1] / n, a.2 + z / n));
        tris.iter().any(|(t, b)| {
            if x < b[0] || x > b[2] || y < b[1] || y > b[3] {
                return false;
            }
            let d = (t[1][1] - t[2][1]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][1] - t[2][1]);
            if d.abs() < 1e-12 {
                return false;
            }
            let l1 = ((t[1][1] - t[2][1]) * (x - t[2][0]) + (t[2][0] - t[1][0]) * (y - t[2][1])) / d;
            let l2 = ((t[2][1] - t[0][1]) * (x - t[2][0]) + (t[0][0] - t[2][0]) * (y - t[2][1])) / d;
            let l3 = 1.0 - l1 - l2;
            l1 >= 0.0 && l2 >= 0.0 && l3 >= 0.0 && l1 * t[0][2] + l2 * t[1][2] + l3 * t[2][2] > z + 1e-6
        })
    };
    // a mapped piece goes with the face before it
    let mut keep = true;
    faces
        .into_iter()
        .filter(|f| {
            if let Some(fi) = f.face {
                keep = !covered(fi);
            }
            keep
        })
        .collect()
}

/// How far (in depth) a solid's back and front faces go in before and after its depth when it holds other solids; what
/// it holds goes in between, within a hundredth of this.
const UNIT_GAP: f64 = 1e-4;

/// A solid reaching across more than this share of the scene's solids (in x or y on the floor) is ordered by its
/// farthest point (see the scene's layers).
const WIDE: f64 = 0.3;

/// One layer of a scene's painter's order: its depth, its art, and the member it draws.
type SceneLayer = (f64, Vec<Arc<Node>>, Option<usize>);

/// A solid's box in space (low and high corners) and its mean view depth.
type SolidAt = ([f64; 3], [f64; 3], f64);
/// A solid's box: its member, its corners in space, and its extent on the page (x0, y0, x1, y1).
type SolidBox = (usize, [f64; 3], [f64; 3], [f64; 4]);

/// A solid at most this thick (points) lies level as a plane ([`order_planes`]).
const LEVEL: f64 = 1e-3;

/// Flat members lying in the scene (not facing the camera) are planes parallel to the page at their depth z, so
/// their order needs no depth estimate: between two of them the one farther along the side the viewer looks from is
/// drawn first (at the same z, in the order they have on the page), and a plane is drawn before every solid standing
/// wholly on the viewer's side of it and after every solid wholly beyond it. The rest keep their order by mean depth,
/// which for a large plane (a floor) would put it over the solids standing behind its middle. A solid with no
/// thickness lying level (a floor imported from a 3D file) is such a plane too.
fn order_planes(layers: &mut Vec<SceneLayer>, members: &[Member], pr: &splinx_three::Projector) {
    // the planes' z, by member
    // a solid with no thickness lying level (an imported floor, a sheet) is a plane too
    let level = |b: &Built| {
        let zs = b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|q| q[2]);
        let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| (a.min(z), b.max(z)));
        (lo <= hi && hi - lo <= LEVEL).then_some(lo)
    };
    let plane_z = |mi: usize| match members.get(mi) {
        Some(Member::Flat(c)) if !c.place3d.unwrap_or_default().face => Some(c.place3d.unwrap_or_default().z),
        Some(Member::Solid(_, b)) if !b.water => level(b),
        _ => None,
    };
    if !layers.iter().any(|l| l.2.is_some_and(|mi| plane_z(mi).is_some())) {
        return;
    }
    // which way along z is towards the viewer: +1 when a point higher in z is nearer
    let toward = {
        let c = pr.project([0.0, 0.0, 0.0]).1;
        if pr.project([0.0, 0.0, 1.0]).1 >= c { 1.0 } else { -1.0 }
    };
    // the upright members' (labels') z, by member: one standing above a plane is drawn after it wherever it stands,
    // also behind the plane's middle, where by mean depth it would come first
    let upright_z = |mi: usize| match members.get(mi) {
        Some(Member::Flat(c)) if c.place3d.unwrap_or_default().face => Some(c.place3d.unwrap_or_default().z),
        _ => None,
    };
    // each solid's extent in z
    let span = |mi: usize| match members.get(mi) {
        Some(Member::Solid(_, b)) if !b.water && level(b).is_none() => {
            let zs = b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|q| q[2]);
            let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| (a.min(z), b.max(z)));
            (lo <= hi).then_some((lo, hi))
        }
        // a line in space: its points' heights (one joining two members on the floor is drawn after the floor)
        Some(Member::Line(c)) => {
            let (lo, hi) = line::points_of(c)?.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q[2]), b.max(q[2])));
            (lo <= hi).then_some((lo, hi))
        }
        _ => None,
    };
    const EPS: f64 = 0.5;
    let n = layers.len();
    let planes: Vec<Option<f64>> = layers.iter().map(|l| l.2.and_then(plane_z)).collect();
    let spans: Vec<Option<(f64, f64)>> = layers.iter().map(|l| l.2.and_then(span)).collect();
    let uprights: Vec<Option<f64>> = layers.iter().map(|l| l.2.and_then(upright_z)).collect();
    // where each plane and solid is drawn on the page: only those overlapping there need an order
    let page = |pts: &mut dyn Iterator<Item = [f64; 3]>| {
        pts.map(|q| pr.project(q).0).fold(None, |b: Option<[f64; 4]>, a| {
            Some(b.map_or([a[0], a[1], a[0], a[1]], |b| [b[0].min(a[0]), b[1].min(a[1]), b[2].max(a[0]), b[3].max(a[1])]))
        })
    };
    let boxes: Vec<Option<[f64; 4]>> = layers
        .iter()
        .map(|l| match l.2.and_then(|mi| members.get(mi)) {
            Some(Member::Solid(_, b)) => page(&mut b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten().copied())),
            Some(Member::Flat(c)) => {
                let place = c.place3d.unwrap_or_default();
                let r = c.geometric_bounds()?;
                if place.face {
                    // upright: its own size round its projected centre
                    let (at, _) = pr.project([(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, place.z]);
                    let (hw, hh) = (r.width() / 2.0, r.height() / 2.0);
                    return Some([at[0] - hw, at[1] - hh, at[0] + hw, at[1] + hh]);
                }
                let z = place.z;
                page(&mut [[r.x0, r.y0, z], [r.x1, r.y0, z], [r.x0, r.y1, z], [r.x1, r.y1, z]].into_iter())
            }
            Some(Member::Line(c)) => page(&mut line::points_of(c)?.into_iter()),
            None => None,
        })
        .collect();
    let overlap = |i: usize, j: usize| match (boxes[i], boxes[j]) {
        (Some(a), Some(b)) => a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3],
        _ => false,
    };
    // after[i]: the layers drawn after layer i; need[j]: how many must be drawn before layer j
    let mut after: Vec<Vec<usize>> = vec![vec![]; n];
    let mut need = vec![0usize; n];
    for i in 0..n {
        let Some(zi) = planes[i] else { continue };
        for j in 0..n {
            if i == j || !overlap(i, j) {
                continue;
            }
            let first = if let Some(zj) = planes[j] {
                // two planes: the farther first; level ones in page order (each pair once)
                let (si, sj) = (toward * zi, toward * zj);
                Some(if (si - sj).abs() > 1e-9 { si < sj } else { layers[i].2 < layers[j].2 }).filter(|f| *f)
            } else if let Some(zj) = uprights[j] {
                // an upright member on the plane or on the viewer's side of it after the plane, one beyond it before
                Some(toward * (zj - zi) >= -EPS)
            } else if let Some((lo, hi)) = spans[j] {
                let (near, far) = if toward > 0.0 { (lo >= zi - EPS, hi <= zi + EPS) } else { (hi <= zi + EPS, lo >= zi - EPS) };
                match (near, far) {
                    (true, false) => Some(true),
                    (false, true) => Some(false),
                    _ => None,
                }
            } else {
                None
            };
            match first {
                Some(true) => {
                    after[i].push(j);
                    need[j] += 1;
                }
                // a solid wholly beyond the plane (its pair with another plane is added from that plane's side)
                Some(false) => {
                    after[j].push(i);
                    need[i] += 1;
                }
                None => {}
            }
        }
    }
    // the order by depth wherever the geometry leaves it open (Kahn's algorithm, smallest depth rank first)
    let mut ready: std::collections::BTreeSet<usize> = (0..n).filter(|i| need[*i] == 0).collect();
    let mut order = Vec::with_capacity(n);
    while let Some(i) = ready.pop_first() {
        order.push(i);
        for &j in &after[i] {
            need[j] -= 1;
            if need[j] == 0 {
                ready.insert(j);
            }
        }
    }
    if order.len() < n {
        // contradicting constraints (solids cutting through planes): keep the order by depth
        return;
    }
    let mut old: Vec<Option<SceneLayer>> = std::mem::take(layers).into_iter().map(Some).collect();
    *layers = order.into_iter().filter_map(|i| old[i].take()).collect();
}

/// Each solid's box in space and its extent on the page.
fn solid_boxes(members: &[Member], pr: &splinx_three::Projector) -> Vec<SolidBox> {
    members
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match m {
            Member::Solid(_, b) if !b.water => {
                let pts: Vec<[f64; 3]> = b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten().copied()).collect();
                if pts.is_empty() {
                    return None;
                }
                let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                let mut page = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
                for q in &pts {
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                    let (r, _) = pr.project(*q);
                    page = [page[0].min(r[0]), page[1].min(r[1]), page[2].max(r[0]), page[3].max(r[1])];
                }
                Some((i, lo, hi, page))
            }
            _ => None,
        })
        .collect()
}

/// Lines in space among the solids, as upright members are placed among them ([`order_billboards`]): a line goes
/// before the first solid that hides some part of it (a point outside the solid's box from which the way towards the
/// viewer enters the box) and after every other solid it overlaps on the page. By the mean depth of its points alone,
/// a curve drawn over a solid's near side (a spiral on a shell, a wireframe over glass) would go under the solid.
fn order_lines(layers: &mut Vec<SceneLayer>, members: &[Member], pr: &splinx_three::Projector) {
    let lines: Vec<(usize, Vec<[f64; 3]>)> = members
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match m {
            Member::Line(c) => line::points_of(c).map(|p| (i, p)),
            _ => None,
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    let boxes = solid_boxes(members, pr);
    if boxes.is_empty() {
        return;
    }
    for (li, pts) in &lines {
        let card = pts.iter().map(|q| pr.project(*q).0).fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, a| {
            [b[0].min(a[0]), b[1].min(a[1]), b[2].max(a[0]), b[3].max(a[1])]
        });
        let Some(from) = layers.iter().position(|l| l.2 == Some(*li)) else { continue };
        let item = layers.remove(from);
        let first = |si: usize| layers.iter().position(|l| l.2 == Some(si));
        let last = |si: usize| layers.iter().rposition(|l| l.2 == Some(si));
        let (mut behind, mut front): (Option<usize>, Option<usize>) = (None, None);
        for (si, lo, hi, page) in &boxes {
            if card[2] < page[0] || page[2] < card[0] || card[3] < page[1] || page[3] < card[1] {
                continue;
            }
            let (Some(k0), Some(k1)) = (first(*si), last(*si)) else { continue };
            // a point inside the box (an end at a member's centre) neither hides nor shows
            let inside = |q: &[f64; 3]| (0..3).all(|k| lo[k] < q[k] && q[k] < hi[k]);
            let hidden = pts.iter().any(|q| !inside(q) && ray_enters_box(*q, toward_viewer(pr, *q), *lo, *hi));
            if hidden {
                behind = Some(behind.map_or(k0, |b: usize| b.min(k0)));
            } else {
                front = Some(front.map_or(k1, |f: usize| f.max(k1)));
            }
        }
        let to = match (behind, front) {
            (Some(b), _) => b.min(from),
            (None, Some(f)) => (f + 1).max(from),
            (None, None) => from,
        };
        layers.insert(to.min(layers.len()), item);
    }
}

/// The direction from scene point `p` that keeps its place on the page and brings it nearer the viewer.
fn toward_viewer(pr: &splinx_three::Projector, p: [f64; 3]) -> [f64; 3] {
    let (at, d0) = pr.project(p);
    let mut jac = [[0.0; 3]; 3];
    for k in 0..3 {
        let mut q = p;
        q[k] += 1.0;
        let (r, d) = pr.project(q);
        jac[0][k] = r[0] - at[0];
        jac[1][k] = r[1] - at[1];
        jac[2][k] = d - d0;
    }
    solve3(&jac, [0.0, 0.0, 1.0]).unwrap_or(jac[2])
}

/// Put each upright member (a label pinned to a point in space) exactly among the solids, instead of by mean depth:
/// after every solid it is in front of and overlaps on the page, before every solid that hides it. The label is a
/// flat card facing the viewer at its point's depth; it is sampled over its whole extent (a grid of points on that
/// card), and a solid whose page box overlaps the label's hides it when the ray towards the viewer from a sample that
/// lies over the solid on the page enters the solid's box. So a label passing behind a block goes under it as soon
/// as any part of it is covered, not only once its centre is, at any camera. Upright members stacked at one point
/// (a label's text over its plate, an icon over its disc: one's centre lies on the other's card, at nearly the same
/// height) keep their order by
/// their z and then their order in the scene, so moving them among the solids never puts the text under its plate.
fn order_billboards(layers: &mut Vec<SceneLayer>, billboards: &[(usize, [f64; 3], [f64; 2])], members: &[Member], pr: &splinx_three::Projector) {
    if billboards.is_empty() {
        return;
    }
    let boxes = solid_boxes(members, pr);
    if boxes.is_empty() {
        return;
    }
    // each upright member's centre on the page, half size and z, by member
    // (a faded-out member holds no other one in place)
    let shown = |mi: usize| matches!(members.get(mi), Some(Member::Flat(c)) if c.opacity > 0.0);
    let card_of = |mi: usize| billboards.iter().find(|b| b.0 == mi && shown(mi)).map(|(_, p, half)| (pr.project(*p).0, *half, p[2]));
    // are upright members `a` and `b` stacked at one point: one's centre on the other's card, at nearly the same height
    // (a text one point over its card, an icon on its disc; not a label high above a badge that it overlaps on the page)
    const STACK_DZ: f64 = 4.0;
    let stacked = |a: usize, b: usize| -> bool {
        let (Some((pa, ha, za)), Some((pb, hb, zb))) = (card_of(a), card_of(b)) else { return false };
        let on = |p: [f64; 2], c: [f64; 2], h: [f64; 2]| (p[0] - c[0]).abs() <= h[0] && (p[1] - c[1]).abs() <= h[1];
        (za - zb).abs() <= STACK_DZ && (on(pa, pb, hb) || on(pb, pa, ha))
    };
    // of two stacked members, is `a` the lower one: the smaller z, then the earlier in the scene
    let before = |a: usize, b: usize| -> bool {
        let (Some((_, _, za)), Some((_, _, zb))) = (card_of(a), card_of(b)) else { return a < b };
        if (za - zb).abs() > 1e-9 { za < zb } else { a < b }
    };
    for (mi, p, half) in billboards {
        // how the page position and the depth change with each coordinate (by differences)
        let (at, d0) = pr.project(*p);
        let mut jac = [[0.0; 3]; 3]; // rows: page x, page y, depth; columns: x, y, z
        for k in 0..3 {
            let mut q = *p;
            q[k] += 1.0;
            let (r, d) = pr.project(q);
            jac[0][k] = r[0] - at[0];
            jac[1][k] = r[1] - at[1];
            jac[2][k] = d - d0;
        }
        // towards the viewer: the direction that keeps the page position and makes the point nearer (larger depth)
        let dir = solve3(&jac, [0.0, 0.0, 1.0]).unwrap_or(jac[2]);
        // the label as a card at its point's depth: a grid of samples over its page box, each with its point in space
        let (nx, ny) = (5usize, 3usize);
        let samples: Vec<([f64; 2], [f64; 3])> = (0..nx)
            .flat_map(|i| (0..ny).map(move |j| (i, j)))
            .filter_map(|(i, j)| {
                let dx = half[0] * (2.0 * i as f64 / (nx - 1) as f64 - 1.0);
                let dy = half[1] * (2.0 * j as f64 / (ny - 1) as f64 - 1.0);
                let d = solve3(&jac, [dx, dy, 0.0])?;
                Some(([at[0] + dx, at[1] + dy], [p[0] + d[0], p[1] + d[1], p[2] + d[2]]))
            })
            .collect();
        let card = [at[0] - half[0], at[1] - half[1], at[0] + half[0], at[1] + half[1]];
        let Some(from) = layers.iter().position(|l| l.2 == Some(*mi)) else { continue };
        let item = layers.remove(from);
        // a solid may be drawn as two layers (a glass case's back faces before what it holds, its front faces after):
        // a label it hides goes before its first layer, one in front of it after its last
        let first = |si: usize| layers.iter().position(|l| l.2 == Some(si));
        let last = |si: usize| layers.iter().rposition(|l| l.2 == Some(si));
        // the solids the label overlaps on the page: the first that hides it, and the last it is in front of
        let (mut behind, mut front): (Option<usize>, Option<usize>) = (None, None);
        for (si, lo, hi, page) in &boxes {
            if card[2] < page[0] || page[2] < card[0] || card[3] < page[1] || page[3] < card[1] {
                continue;
            }
            let (Some(k0), Some(k1)) = (first(*si), last(*si)) else { continue };
            let over = |a: &[f64; 2]| page[0] <= a[0] && a[0] <= page[2] && page[1] <= a[1] && a[1] <= page[3];
            // a point of the card inside the solid (a label standing on a top, its lower edge sunk in) neither hides nor shows
            let inside = |q: &[f64; 3]| (0..3).all(|k| lo[k] < q[k] && q[k] < hi[k]);
            let hidden = samples.iter().any(|(a, q)| over(a) && !inside(q) && ray_enters_box(*q, dir, *lo, *hi)) || ray_enters_box(*p, dir, *lo, *hi);
            if hidden {
                behind = Some(behind.map_or(k0, |b: usize| b.min(k0)));
            } else {
                front = Some(front.map_or(k1, |f: usize| f.max(k1)));
            }
        }
        // hiding wins (it can't disagree for boxes standing on one floor)
        let to = match (behind, front) {
            (Some(b), _) => b.min(from),
            (None, Some(f)) => (f + 1).max(from),
            (None, None) => from,
        };
        layers.insert(to.min(layers.len()), item);
    }
    // upright members stacked at one point stay in their order: the upper one is drawn right after the lower one
    // (so a text whose plate went behind a solid goes behind it with the plate, and one whose plate came in front of
    // a solid comes with it)
    for _ in 0..billboards.len() * billboards.len() {
        let pos = |layers: &[SceneLayer], mi: usize| layers.iter().position(|l| l.2 == Some(mi));
        let wrong = billboards.iter().flat_map(|a| billboards.iter().map(move |b| (a.0, b.0))).find_map(|(a, b)| {
            let (pa, pb) = (pos(layers, a)?, pos(layers, b)?);
            (a != b && pa > pb && stacked(a, b) && before(a, b)).then_some((a, pb))
        });
        let Some((a, pb)) = wrong else { break };
        let item = layers.remove(pb);
        let at = pos(layers, a).map_or(layers.len(), |p| p + 1);
        layers.insert(at, item);
    }
}

/// A line in space ends under the members it joins: a flat member whose anchor (its centre at its depth) one of the
/// line's points lies on, drawn before the line by depth (the far end's dot), is drawn right after it instead, so a line
/// from a dot always starts at the dot's edge, never over it.
fn order_line_ends(layers: &mut Vec<SceneLayer>, members: &[Member]) {
    const ON: f64 = 0.5;
    for li in 0..members.len() {
        let Some(Member::Line(c)) = members.get(li) else { continue };
        let Some(pts) = line::points_of(c) else { continue };
        let on_end = |mi: usize| match members.get(mi) {
            Some(Member::Flat(f)) => f.geometric_bounds().is_some_and(|r| {
                let a = [(r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, f.place3d.unwrap_or_default().z];
                pts.iter().any(|q| (0..3).all(|k| (q[k] - a[k]).abs() <= ON))
            }),
            _ => false,
        };
        let Some(at) = layers.iter().position(|l| l.2 == Some(li)) else { continue };
        let (ends, mut rest): (Vec<_>, Vec<_>) =
            std::mem::take(layers).into_iter().enumerate().partition(|(i, l)| *i < at && l.2.is_some_and(on_end));
        let after = rest.iter().position(|(_, l)| l.2 == Some(li)).map_or(rest.len(), |k| k + 1);
        rest.splice(after..after, ends);
        *layers = rest.into_iter().map(|(_, l)| l).collect();
    }
}

/// `m` · x = `b` for a 3×3 matrix (Cramer's rule); None when it is singular.
fn solve3(m: &[[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |a: &[[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(m);
    if d.abs() < 1e-12 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut a = *m;
        for r in 0..3 {
            a[r][k] = b[r];
        }
        *o = det(&a) / d;
    }
    Some(out)
}

/// Does the ray `p + s·dir` (s > 0) enter the box `lo`–`hi`?
fn ray_enters_box(p: [f64; 3], dir: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> bool {
    let (mut t0, mut t1) = (1e-9_f64, f64::INFINITY);
    for k in 0..3 {
        if dir[k].abs() < 1e-12 {
            if p[k] < lo[k] || p[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (mut a, mut b) = ((lo[k] - p[k]) / dir[k], (hi[k] - p[k]) / dir[k]);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        t0 = t0.max(a);
        t1 = t1.min(b);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Most rows (and columns) of pieces an image in a scene under perspective is cut into.
const IMAGE_CELLS: f64 = 24.0;
/// How far (points) a piece of an image under perspective may stray from where the camera shows it.
const IMAGE_TOLERANCE: f64 = 0.1;

fn rotated_art(n: &Node, p: &Value, pivot: Option<([f64; 3], f64)>) -> Option<Node> {
    rotated_art_at(n, p, pivot, 0.0)
}

/// [`rotated_art`] with the art lying in the plane `z` points off the page.
fn rotated_art_at(n: &Node, p: &Value, pivot: Option<([f64; 3], f64)>, z: f64) -> Option<Node> {
    let b = n.geometric_bounds()?;
    let (center, size) = pivot.unwrap_or(([(b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0, 0.0], (b.width().powi(2) + b.height().powi(2)).sqrt()));
    let (camera, _) = view(p);
    let pr = camera.projector(center, size);
    fn map(n: &Node, pr: &splinx_three::Projector, z: f64) -> Option<Node> {
        let mut out = n.clone();
        out.appearance.effects.retain(|e| !is_three_d(&e.id));
        match &mut out.kind {
            NodeKind::Path { path, live, .. } => {
                *live = None;
                let subs: Vec<SubPath> = path
                    .subpaths
                    .iter()
                    .filter_map(|sp| {
                        let one = PathData::single(sp.clone());
                        let ring = crate::stylize::flatten(&one).into_iter().next()?;
                        let pts: Vec<Point> = ring
                            .iter()
                            .map(|q| {
                                let (r, _) = pr.project([q.x, q.y, z]);
                                Point::new(r[0], r[1])
                            })
                            .collect();
                        Some(SubPath::polyline(&pts, sp.closed))
                    })
                    .collect();
                *path = PathData::new(subs);
                Some(out)
            }
            NodeKind::Compound { children, .. } | NodeKind::Group { children, .. } => {
                *children = children.iter().filter_map(|c| map(c, pr, z).map(Arc::new)).collect();
                Some(out)
            }
            // a raster image: its pixels cut into triangles, each under the affine map its corners take (one cell
            // when the view is affine, a mesh under perspective)
            NodeKind::Image(im) => {
                let im = im.clone();
                let f = |q: Point| {
                    let (r, _) = pr.project([q.x, q.y, z]);
                    Point::new(r[0], r[1])
                };
                let corners =
                    [Point::new(0.0, 0.0), Point::new(f64::from(im.width), 0.0), Point::new(0.0, f64::from(im.height))].map(|q| f(im.xf * q));
                let far = f(im.xf * Point::new(f64::from(im.width), f64::from(im.height)));
                // how far perspective bends the image from a parallelogram: an affine piece of a grid of k × k cells
                // is off by about a quarter of that over k² (no more than a tenth of a point here)
                let bend = (corners[1] + (corners[2] - corners[0]) - far).hypot();
                let cells = if bend < 1e-3 { 1 } else { (bend / (4.0 * IMAGE_TOLERANCE)).sqrt().ceil().clamp(2.0, IMAGE_CELLS) as usize };
                Some(splinx_doc::live::warp_image_by(&out, &im, &f, cells))
            }
            // type with text animators: its glyphs moved, spaced and set in depth before the turn. The outlines
            // keep the type's transparency (its opacity, keyed or not, fades them).
            NodeKind::Text(_) => {
                let o = crate::type_animate::animate(&out).or_else(|| crate::reshape::outline_text(&out))?;
                let mut g = map(&o, pr, z)?;
                g.opacity = out.opacity;
                g.blend = out.blend;
                g.isolate = out.isolate;
                g.knockout = out.knockout;
                g.mask = out.mask.take();
                Some(g)
            }
            _ => None,
        }
    }
    map(n, &pr, z)
}

/// The solids `n` is made of, ready to write as a 3D file ([`splinx_three::to_gltf`], [`splinx_three::to_obj`]): a
/// solid, or a scene's solids (and its flat art, as thin matte sheets, as the ray tracer sees it), at the ray
/// tracer's detail, each with its colour, material and the turn the page shows about its scene's centre (a plane
/// as a flat surface). Water a solid melts into isn't included. `None` when `n` holds no 3D solid or plane.
pub fn export_solids(n: &Node) -> Option<Vec<splinx_three::ExportSolid>> {
    use splinx_three::ExportSolid;
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    let name_of = |c: &Node, k: usize| c.name.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("solid {}", k + 1));
    if fx.id == SPLATS || fx.id == DETAIL {
        return None;
    }
    if fx.id != SCENE {
        let b = build(n, fx, true);
        if b.water || b.mesh.faces.is_empty() {
            return None;
        }
        let (camera, _) = view(&b.p);
        let pivot = pivot_of(&b.p).map(|(c, _)| c).filter(|c| c.iter().all(|v| v.is_finite())).unwrap_or_else(|| b.mesh.center());
        return Some(vec![ExportSolid {
            name: name_of(n, 0),
            mesh: (*b.mesh).clone(),
            color: b.base,
            material: b.material,
            turn: Some(camera),
            pivot,
        }]);
    }
    let p = crate::merged_params(&fx.id, &fx.params);
    let members = scene_members(n, true);
    let (pivot, _) = scene_frame(&members)?;
    let (camera, _) = view(&p);
    let mut out = vec![];
    for (k, m) in members.iter().enumerate() {
        match m {
            Member::Solid(c, b) if !b.water && !b.mesh.faces.is_empty() => {
                out.push(ExportSolid {
                    name: name_of(c, k),
                    mesh: (*b.mesh).clone(),
                    color: b.base,
                    material: b.material,
                    turn: Some(camera),
                    pivot,
                });
            }
            Member::Flat(c) => {
                let rings: Vec<Vec<P2>> =
                    outline(c).iter().flat_map(|(path, _)| crate::stylize::flatten(path)).map(|r| r.iter().map(|q| [q.x, q.y]).collect()).collect();
                let mesh = splinx_three::flat(&rings);
                if !mesh.faces.is_empty() {
                    let material = Material::of(MaterialKind::Matte);
                    out.push(ExportSolid { name: name_of(c, k), mesh, color: base_color(c), material, turn: Some(camera), pivot });
                }
            }
            // a line has no surface to export
            Member::Solid(..) | Member::Line(_) => {}
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::{Effect, NodeId};
    use splinx_geom::Rect;

    use super::*;

    #[test]
    fn file_lights_add_lights_from_their_own_directions() {
        let p = json!({"lightAngle": 180, "lightHeight": 0, "fileLights": [
            {"angle": 0, "height": 0, "color": "#8080ff", "intensity": 40},
            {"angle": 90, "height": 90},
        ]});
        let (_, l) = view(&p);
        assert_eq!(l.lights.len(), 3, "the key and two more");
        let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        assert!(close(l.lights[0].dir, [-1.0, 0.0, 0.0]), "the key from the left: {:?}", l.lights[0].dir);
        assert!(close(l.lights[1].dir, [1.0, 0.0, 0.0]), "from the right: {:?}", l.lights[1].dir);
        assert!((l.lights[1].intensity - 0.4).abs() < 1e-9 && (l.lights[1].color[2] - 1.0).abs() < 1e-9);
        assert!((l.lights[1].color[0] - 128.0 / 255.0).abs() < 1e-9);
        assert!(close(l.lights[2].dir, [0.0, 0.0, 1.0]), "straight from the viewer: {:?}", l.lights[2].dir);
        assert!((l.lights[2].intensity - 0.5).abs() < 1e-9, "unset strength: half the key's");
        // a scene takes at most MAX_FILE_LIGHTS of them
        let many = json!({"fileLights": vec![json!({"angle": 10}); MAX_FILE_LIGHTS + 3]});
        assert_eq!(view(&many).1.lights.len(), 1 + MAX_FILE_LIGHTS);
    }

    fn square_with(effect: &str, params: Value) -> Node {
        let path = PathData::single(SubPath::polyline(
            &[Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 100.0), Point::new(0.0, 100.0)],
            true,
        ));
        let mut n = Node::path(NodeId(7), path, Appearance::basic(Paint::solid(Color::rgb(0.2, 0.4, 0.9)), Paint::None, 0.0));
        n.appearance.effects.push(Effect { id: effect.into(), params, visible: true });
        n
    }

    #[test]
    fn an_upright_member_in_front_of_a_glass_case_goes_after_its_front_faces() {
        // a glass case drawn as two layers (its back faces before what it holds, its front faces after) and an eye 5 pt
        // in front of its front face, put between the two by an earlier pass (the planes' order can do that): the eye
        // must end up after the front faces, not after the back ones
        let p = json!({"depth": 100, "rotateX": 0, "rotateY": 0, "rotateZ": 0});
        let case = square_with(EXTRUDE, p.clone());
        let built = build(&case, &case.appearance.effects[0], false);
        let path = PathData::single(SubPath::polyline(&[Point::new(45.0, 45.0), Point::new(55.0, 45.0), Point::new(55.0, 55.0)], true));
        let mut eye = Node::path(NodeId(8), path, Appearance::basic(Paint::solid(Color::WHITE), Paint::None, 0.0));
        eye.place3d = Some(splinx_doc::Place3d { z: 5.0, face: true });
        let members = vec![Member::Solid(&case, Box::new(built)), Member::Flat(Cow::Borrowed(&eye))];
        let pr = view(&p).0.projector([50.0, 50.0, -50.0], 150.0);
        let mut layers: Vec<SceneLayer> = vec![(-100.0, vec![], Some(0)), (5.0, vec![], Some(1)), (0.0, vec![], Some(0))];
        order_billboards(&mut layers, &[(1, [50.0, 50.0, 5.0], [5.0, 5.0])], &members, &pr);
        assert_eq!(layers.iter().map(|l| l.2).collect::<Vec<_>>(), vec![Some(0), Some(0), Some(1)]);
        // and one behind the case goes before its back faces
        eye.place3d = Some(splinx_doc::Place3d { z: -130.0, face: true });
        let members = vec![Member::Solid(&case, Box::new(build(&case, &case.appearance.effects[0], false))), Member::Flat(Cow::Borrowed(&eye))];
        let mut layers: Vec<SceneLayer> = vec![(-100.0, vec![], Some(0)), (-130.0, vec![], Some(1)), (0.0, vec![], Some(0))];
        order_billboards(&mut layers, &[(1, [50.0, 50.0, -130.0], [5.0, 5.0])], &members, &pr);
        assert_eq!(layers.iter().map(|l| l.2).collect::<Vec<_>>(), vec![Some(1), Some(0), Some(0)]);
    }

    #[test]
    fn a_wide_sheet_goes_under_a_box_beside_its_near_part() {
        // a gently waved sheet of 20 × 20 quads, 400 pt square (a cloth: not level, so not ordered as a plane), and a
        // box 40 pt square and 80 pt tall standing on its middle, then on the floor beside its near half, seen from a low
        // oblique camera: the sheet is drawn first and the box over it (by mean depth the sheet came last, over the
        // box's foot)
        let n = 20usize;
        let mut obj = String::new();
        for j in 0..=n {
            for i in 0..=n {
                let (x, y) = (i as f64 / n as f64, j as f64 / n as f64);
                obj.push_str(&format!("v {x} {} {y}\n", 0.01 * (x * 9.0).sin() * (y * 7.0).cos()));
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = j * (n + 1) + i + 1;
                obj.push_str(&format!("f {a} {} {} {}\n", a + 1, a + n + 2, a + n + 1));
            }
        }
        register_model("wavy-sheet-test.obj", obj.as_bytes()).unwrap();
        for at in [(180.0, 180.0), (-30.0, 300.0)] {
            let mut sheet = square_with(MODEL, json!({"key": "wavy-sheet-test.obj"}));
            sheet.transform(kurbo::Affine::scale(4.0), false);
            let boxed = block(8, at.0, at.1, 40.0, 80.0);
            let p = crate::merged_params(SCENE, &json!({"stage": true, "rotateX": 72, "rotateZ": 10, "perspective": 30, "shadows": false}));
            let art = three_d_art(&scene_of(vec![sheet, boxed], p)).unwrap();
            let mut order = vec![];
            art.walk(&mut |c: &Node| {
                if c.children().is_none() && c.appearance.fill().is_some() {
                    order.push(c.id.0);
                }
            });
            let last_sheet = order.iter().rposition(|id| *id == 7).unwrap();
            let first_box = order.iter().position(|id| *id == 8).unwrap();
            assert!(last_sheet < first_box, "box at {at:?}: the sheet first, then the box: {order:?}");
        }
    }

    #[test]
    fn seam_hairlines_are_round_joined_so_slivers_grow_no_spikes() {
        // a sliver: a wedge 100 pt long and 2 pt wide at its end, its tip an angle of about 1.1°, extruded and turned
        // so its long thin faces show on edge, as triangles along a silhouette do; a mitred 0.3 pt hairline would
        // reach up to 10 × 0.15 pt past each sharp corner
        let path = PathData::single(SubPath::polyline(&[Point::new(0.0, 0.0), Point::new(100.0, 1.0), Point::new(100.0, -1.0)], true));
        let mut n = Node::path(NodeId(7), path, Appearance::basic(Paint::solid(Color::rgb(0.8, 0.7, 0.5)), Paint::None, 0.0));
        n.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"depth": 40, "rotateX": -70, "rotateY": 20}), visible: true });
        let art = three_d_art(&n).unwrap();
        let mut seams = 0;
        art.walk(&mut |c: &Node| {
            for item in &c.appearance.items {
                if let AppearanceItem::Stroke(s) = item {
                    seams += 1;
                    assert_eq!(s.join, splinx_doc::LineJoin::Round, "a face's seam hairline is round-joined");
                }
            }
        });
        assert!(seams >= 2, "the wedge's faces are drawn with seam hairlines: {seams}");
    }

    #[test]
    fn a_line_over_a_solids_near_side_goes_after_it_and_one_behind_before_it() {
        // a box 100 deep seen face on (its front face at z 0, its back at -100), and two lines across it: one 5 pt in
        // front of the front face, one 10 pt behind the back; by mean depth both would sort against the box's middle
        let p = json!({"depth": 100, "rotateX": 0, "rotateY": 0, "rotateZ": 0});
        let case = square_with(EXTRUDE, p.clone());
        let line_at = |id: u64, z: f64| {
            let path = PathData::single(SubPath::polyline(&[Point::new(0.0, 0.0), Point::new(10.0, 0.0)], false));
            let mut n = Node::path(NodeId(id), path, Appearance::basic(Paint::None, Paint::solid(Color::BLACK), 1.0));
            n.appearance.effects.push(Effect { id: line::LINE.into(), params: json!({"points": [[20, 50, z], [80, 50, z]]}), visible: true });
            n
        };
        let (near, far) = (line_at(8, 5.0), line_at(9, -110.0));
        let members = vec![
            Member::Solid(&case, Box::new(build(&case, &case.appearance.effects[0], false))),
            Member::Line(Cow::Borrowed(&near)),
            Member::Line(Cow::Borrowed(&far)),
        ];
        let pr = view(&p).0.projector([50.0, 50.0, -50.0], 150.0);
        // the order by mean depth: the box's middle (-50) after the far line and before the near one, but put the
        // near line first to see it moved
        let mut layers: Vec<SceneLayer> = vec![(5.0, vec![], Some(1)), (-110.0, vec![], Some(2)), (-50.0, vec![], Some(0))];
        order_lines(&mut layers, &members, &pr);
        assert_eq!(layers.iter().map(|l| l.2).collect::<Vec<_>>(), vec![Some(2), Some(0), Some(1)]);
    }

    #[test]
    fn a_traced_model_keeps_its_detail_and_vector_faces_stay_on_budget() {
        // a sphere of 30,000 triangles, more than vector faces ever take
        let (nu, nv) = (150usize, 101usize);
        let mut obj = String::new();
        for j in 0..nv {
            for i in 0..nu {
                let (u, v) = (i as f64 / nu as f64 * std::f64::consts::TAU, j as f64 / (nv - 1) as f64 * std::f64::consts::PI);
                obj.push_str(&format!("v {} {} {}\n", v.sin() * u.cos(), v.cos(), v.sin() * u.sin()));
            }
        }
        for j in 0..nv - 1 {
            for i in 0..nu {
                let (a, b) = (j * nu + i + 1, j * nu + (i + 1) % nu + 1);
                let (c, d) = (a + nu, b + nu);
                obj.push_str(&format!("f {a} {c} {b}\nf {b} {c} {d}\n"));
            }
        }
        register_model("traced-detail-test.obj", obj.as_bytes()).unwrap();
        let faces = |params: Value, traced: bool| {
            let n = square_with(MODEL, params);
            let fx = n.appearance.effects[0].clone();
            build(&n, &fx, traced).mesh.faces.len()
        };
        let key = json!({"key": "traced-detail-test.obj"});
        assert!(faces(key.clone(), true) >= 29_000, "traced: all of it ({})", faces(key.clone(), true));
        assert!(faces(key.clone(), false) <= MODEL_DETAIL, "vector: the default budget ({})", faces(key.clone(), false));
        // a detail the effect asks for holds for the tracer too
        assert!(faces(json!({"key": "traced-detail-test.obj", "detail": 3000}), true) <= 3000);
        // with art mapped onto it, the vector budget by default (its charts stay quick to lay out), more when asked
        let mapped = |detail: Option<u64>| {
            let mut p = json!({"key": "traced-detail-test.obj", "maps": [{"checker": {"size": 20}}]});
            if let Some(d) = detail {
                p["detail"] = json!(d);
            }
            faces(p, true)
        };
        assert!(mapped(None) <= MODEL_DETAIL, "{}", mapped(None));
        assert!(mapped(Some(25_000)) > 20_000, "{}", mapped(Some(25_000)));
    }

    #[test]
    fn extrude_draws_shaded_faces_in_the_objects_place() {
        let n = square_with(EXTRUDE, json!({}));
        assert!(has_three_d(&n) && !crate::is_geometry(EXTRUDE));
        let art = three_d_art(&n).unwrap();
        assert_eq!(art.id, NodeId(7));
        let faces = art.children().unwrap();
        assert!(faces.len() >= 3, "the face and two walls");
        // shades of the fill's blue: never brighter than full light plus highlight
        let b = art.visual_bounds().unwrap();
        assert!(b.intersect(Rect::new(0.0, 0.0, 100.0, 100.0)).area() > 1000.0, "{b:?}");
    }

    #[test]
    fn front_view_without_depth_effect_is_one_face() {
        let n = square_with(EXTRUDE, json!({"rotateX": 0.0, "rotateY": 0.0, "rotateZ": 0.0}));
        assert_eq!(three_d_art(&n).unwrap().children().unwrap().len(), 1);
    }

    #[test]
    fn revolve_sweeps_round_the_left_edge() {
        let n = square_with(REVOLVE, json!({"segments": 24}));
        let art = three_d_art(&n).unwrap();
        let w = art.visual_bounds().unwrap().width();
        // a 100 pt square swept round its left edge is a cylinder 200 pt across
        assert!(w > 150.0, "{w}");
    }

    #[test]
    fn hidden_effect_and_empty_outline_draw_nothing() {
        let mut n = square_with(EXTRUDE, json!({}));
        n.appearance.effects[0].visible = false;
        assert!(three_d_art(&n).is_none());
        let empty = Node::group(NodeId(1), vec![]);
        assert!(three_d_art(&empty).is_none());
    }

    #[test]
    fn inflate_and_rotate_draw_art() {
        let n = square_with(INFLATE, json!({"resolution": 16}));
        assert!(three_d_art(&n).unwrap().children().unwrap().len() > 16);
        let r = square_with(ROTATE, json!({"rotateX": 0.0, "rotateY": 60.0, "rotateZ": 0.0}));
        let art = three_d_art(&r).unwrap();
        // the square itself, half as wide, keeping its blue fill
        let b = art.visual_bounds().unwrap();
        assert!((b.width() - 50.0).abs() < 1.0 && (b.height() - 100.0).abs() < 1.0, "{b:?}");
        assert_eq!(art.appearance.fill().and_then(|f| f.paint.color()), Some(Color::rgb(0.2, 0.4, 0.9)));
        assert!(art.appearance.effects.is_empty());
    }

    #[test]
    fn glass_is_see_through_and_keeps_its_far_side() {
        let opaque = three_d_art(&square_with(EXTRUDE, json!({}))).unwrap().children().unwrap().len();
        let glass = three_d_art(&square_with(EXTRUDE, json!({"material": "glass"}))).unwrap();
        let faces = glass.children().unwrap();
        assert!(faces.len() > opaque, "the far faces show through: {} vs {opaque}", faces.len());
        // translucent fills (opacity on the fill or in the gradient's stops), no seam strokes
        let see_through = faces.iter().any(|f| {
            let fill = f.appearance.fill().unwrap();
            fill.opacity < 0.9 || matches!(&fill.paint, Paint::Gradient(g) if g.gradient.stops.iter().any(|s| s.opacity < 0.9))
        });
        assert!(see_through);
        assert!(faces.iter().all(|f| f.appearance.stroke().is_none()));
    }

    #[test]
    fn a_faded_opaque_solid_is_drawn_at_its_opacity() {
        let solid = three_d_art(&square_with(EXTRUDE, json!({}))).unwrap();
        let faded = three_d_art(&square_with(EXTRUDE, json!({"opacity": 40}))).unwrap();
        let alphas = |n: &Node| -> Vec<f32> {
            n.children()
                .unwrap()
                .iter()
                .map(|f| {
                    let fill = f.appearance.fill().unwrap();
                    match &fill.paint {
                        Paint::Gradient(g) => g.gradient.stops.iter().map(|s| s.opacity).fold(0.0, f32::max),
                        _ => fill.opacity,
                    }
                })
                .collect()
        };
        assert!(alphas(&solid).iter().all(|a| *a > 0.99));
        let a = alphas(&faded);
        assert!(a.iter().all(|a| *a < 0.41) && a.iter().any(|a| *a > 0.2), "{a:?}");
        assert!(a.len() > alphas(&solid).len(), "the far faces show through");
        for m in ["matte", "metal"] {
            let art = three_d_art(&square_with(EXTRUDE, json!({"material": m, "opacity": 50}))).unwrap();
            assert!(alphas(&art).iter().all(|a| *a < 0.51), "{m}");
        }
    }

    #[test]
    fn water_melts_and_falls_as_time_runs() {
        let shapes =
            |t: f64| three_d_art(&square_with(EXTRUDE, json!({"material": "water", "time": t, "rotateX": 0, "rotateY": 0, "rotateZ": 0}))).unwrap();
        let start = shapes(0.0);
        let later = shapes(1.0);
        let b0 = start.visual_bounds().unwrap();
        let b1 = later.visual_bounds().unwrap();
        // a second later the water has fallen (its top is lower) and nothing of the solid is left
        assert!(b1.y0 > b0.y0 + 80.0, "{b0:?} → {b1:?}");
        assert!(later.children().unwrap().iter().all(|c| c.appearance.fill().is_some_and(|f| f.opacity < 1.0)));
        // stepping back in time starts the simulation again (same result as fresh)
        assert_eq!(shapes(0.0).visual_bounds(), Some(b0));
    }

    /// A facing label orbiting a tall extruded block (80 × 80, 160 deep; the label at z −80, 80 pt from the axis;
    /// tilt 60°, turn 25°): wherever the label overlaps the block on the page it is drawn before the block on the far
    /// side and after it on the near side, also while only part of it overlaps (its centre still beside the block).
    #[test]
    fn a_label_orbiting_a_block_goes_behind_it_as_soon_as_it_overlaps() {
        let (cx, cy, r, w, h) = (300.0, 300.0, 80.0, 52.0, 26.0);
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
            PathData::single(SubPath::polyline(&[Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1), Point::new(x0, y1)], true))
        };
        let blue = Color::rgb(0.2, 0.3, 0.9);
        let orange = Color::rgb(0.9, 0.4, 0.1);
        let params = json!({"rotateX": 60, "rotateY": 0, "rotateZ": 25});
        let mut checked = (0, 0, 0);
        for k in 0..72 {
            let a = std::f64::consts::TAU * f64::from(k) / 72.0;
            let mut tower =
                Node::path(NodeId(2), rect(cx - 40.0, cy - 40.0, cx + 40.0, cy + 40.0), Appearance::basic(Paint::solid(blue), Paint::None, 0.0));
            tower.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"depth": 160}), visible: true });
            let (lx, ly) = (cx + r * a.cos(), cy + r * a.sin());
            let mut label = Node::path(
                NodeId(3),
                rect(lx - w / 2.0, ly - h / 2.0, lx + w / 2.0, ly + h / 2.0),
                Appearance::basic(Paint::solid(orange), Paint::None, 0.0),
            );
            label.place3d = Some(splinx_doc::Place3d { z: -80.0, face: true });
            let mut g = Node::group(NodeId(1), vec![Arc::new(tower), Arc::new(label)]);
            g.appearance.effects.push(Effect { id: SCENE.into(), params: params.clone(), visible: true });
            // the camera the scene uses, to tell the near side from the far one
            let p = crate::merged_params(SCENE, &params);
            let members = scene_members(&g, false);
            let (center, size) = scene_frame(&members).unwrap();
            let lens = Lens::of(&p, center);
            let pr = view(&p).0.projector(lens.target, size);
            let (at, label_depth) = pr.project([lx, ly, -80.0]);
            let axis_depth = pr.project([cx, cy, -80.0]).1;
            let art = three_d_art(&g).unwrap();
            let parts = art.children().unwrap();
            let colour = |n: &Node| n.appearance.fill().and_then(|f| f.paint.color()).map(|c| c.to_rgb()[0]);
            let label_at = parts.iter().position(|n| colour(n).is_some_and(|c| c > 0.8)).unwrap();
            let block: Vec<usize> = parts.iter().enumerate().filter(|(_, n)| colour(n).is_some_and(|c| c < 0.5)).map(|(i, _)| i).collect();
            // how much of the label the block's drawn faces cover on the page
            let faces: Vec<kurbo::BezPath> = block.iter().filter_map(|i| parts[*i].path_data().map(|d| d.to_bezpath())).collect();
            let covered = |q: Point| faces.iter().any(|f| kurbo::Shape::winding(f, q) != 0);
            let grid: Vec<Point> = (0..15)
                .flat_map(|i| (0..9).map(move |j| Point::new(at[0] - w / 2.0 + w * f64::from(i) / 14.0, at[1] - h / 2.0 + h * f64::from(j) / 8.0)))
                .collect();
            let share = grid.iter().filter(|q| covered(**q)).count() as f64 / grid.len() as f64;
            if share < 0.1 {
                continue;
            }
            let centre_outside = !covered(Point::new(at[0], at[1]));
            if label_depth < axis_depth {
                assert!(block.iter().all(|i| label_at < *i), "far side at {k}: the label goes under the block ({label_at} vs {block:?})");
                checked.0 += 1;
            } else {
                assert!(block.iter().all(|i| label_at > *i), "near side at {k}: the label goes over the block ({label_at} vs {block:?})");
                checked.1 += 1;
            }
            checked.2 += usize::from(centre_outside);
        }
        assert!(checked.0 > 3 && checked.1 > 3 && checked.2 > 0, "{checked:?}");
    }

    #[test]
    fn a_scene_draws_its_members_together_nearest_last() {
        // a plate and a small square standing in front of it, in a group with a Scene
        let sq = |x: f64, y: f64, s: f64| {
            PathData::single(SubPath::polyline(&[Point::new(x, y), Point::new(x + s, y), Point::new(x + s, y + s), Point::new(x, y + s)], true))
        };
        let mut plate = Node::path(NodeId(2), sq(0.0, 0.0, 200.0), Appearance::basic(Paint::solid(Color::rgb(0.1, 0.3, 0.2)), Paint::None, 0.0));
        plate.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"depth": 40}), visible: true });
        let mut chip = Node::path(NodeId(3), sq(80.0, 80.0, 40.0), Appearance::basic(Paint::solid(Color::rgb(0.9, 0.9, 0.9)), Paint::None, 0.0));
        chip.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"depth": 20, "offsetZ": 20}), visible: true });
        let mut g = Node::group(NodeId(1), vec![Arc::new(chip), Arc::new(plate)]);
        g.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"rotateX": -20, "rotateY": 30}), visible: true });
        let art = three_d_art(&g).unwrap();
        let faces = art.children().unwrap();
        // each box shows its front and two walls (plus the chip's shadow on the plate)
        assert_eq!(faces.iter().filter(|f| !matches!(f.kind, NodeKind::Group { clip: true, .. })).count(), 6);
        // the chip, in front of the plate, is painted after it whatever their order in the group
        let first_chip = faces.iter().position(|f| f.appearance.fill().and_then(|f| f.paint.color()).is_some_and(|c| c.to_rgb()[0] > 0.5)).unwrap();
        let last_plate = faces.iter().rposition(|f| f.appearance.fill().and_then(|f| f.paint.color()).is_some_and(|c| c.to_rgb()[0] < 0.3)).unwrap();
        assert!(first_chip > last_plate, "{first_chip} vs {last_plate}");
    }

    /// The pieces of a scene's art drawn for member `id`: their positions among the scene's children, and their bounds.
    fn drawn_of(art: &Node, id: u64) -> (Vec<usize>, Option<Rect>) {
        let kids = art.children().unwrap();
        let pos: Vec<usize> = kids.iter().enumerate().filter(|(_, c)| c.id == NodeId(id)).map(|(i, _)| i).collect();
        let bounds = pos.iter().filter_map(|i| kids[*i].geometric_bounds()).reduce(|a, b| a.union(b));
        (pos, bounds)
    }

    fn scene_of(members: Vec<Node>, params: Value) -> Node {
        let mut g = Node::group(NodeId(1), members.into_iter().map(Arc::new).collect());
        g.appearance.effects.push(Effect { id: SCENE.into(), params, visible: true });
        g
    }

    fn block(id: u64, x: f64, y: f64, s: f64, depth: f64) -> Node {
        let mut n = square_with(EXTRUDE, json!({"depth": depth}));
        n.id = NodeId(id);
        n.transform(kurbo::Affine::translate((x, y)) * kurbo::Affine::scale(s / 100.0), false);
        n
    }

    /// A solid in a scene moves along z with its Place in 3D depth (keyable as `z`), and fades with its opacity: as
    /// one (a group at its opacity), not drawn at all at 0.
    #[test]
    fn a_scene_solid_moves_in_z_and_fades_with_its_opacity() {
        let params = json!({"rotateX": 50, "rotateY": 0, "rotateZ": 0, "shadows": false});
        let anchor = || block(3, 300.0, 0.0, 20.0, 20.0);
        let at = |z: Option<f64>, opacity: f32| {
            let mut b = block(2, 0.0, 0.0, 60.0, 40.0);
            b.place3d = z.map(|z| splinx_doc::Place3d { z, face: false });
            b.opacity = opacity;
            three_d_art(&scene_of(vec![b, anchor()], params.clone())).unwrap()
        };
        let rest = drawn_of(&at(None, 1.0), 2).1.unwrap();
        let raised = drawn_of(&at(Some(30.0), 1.0), 2).1.unwrap();
        // tilted back 50°: 30 pt up along z shows 30·sin 50° higher on the page
        let up = rest.y0 - raised.y0;
        assert!((up - 30.0 * 50f64.to_radians().sin()).abs() < 0.5, "raised by {up}");
        assert!((rest.x0 - raised.x0).abs() < 1e-6);
        // faded: one group at its opacity
        let faded = at(None, 0.4);
        let (pos, _) = drawn_of(&faded, 2);
        assert_eq!(pos.len(), 1);
        let g = &faded.children().unwrap()[pos[0]];
        assert!(matches!(g.kind, NodeKind::Group { .. }) && (g.opacity - 0.4).abs() < 1e-6);
        assert!(drawn_of(&at(None, 0.0), 2).0.is_empty(), "invisible at opacity 0");
    }

    /// A scene member's own effects after its 3D effect (an outer glow) are applied round the solid it draws, and a
    /// member in a group faded to 0 isn't drawn, like one faded to 0 itself.
    #[test]
    fn a_scene_solid_keeps_its_own_glow_and_a_faded_group_hides_its_members() {
        let params = json!({"rotateX": 50, "rotateY": 0, "rotateZ": 0, "shadows": false});
        let mut glowing = block(2, 0.0, 0.0, 60.0, 40.0);
        let glow = Effect { id: "stylize.outerGlow".into(), params: json!({"color": "#1EAAF3", "blur": 6.0, "opacity": 70}), visible: true };
        glowing.appearance.effects.push(glow.clone());
        let art = three_d_art(&scene_of(vec![glowing, block(3, 300.0, 0.0, 20.0, 20.0)], params.clone())).unwrap();
        let (pos, _) = drawn_of(&art, 2);
        assert_eq!(pos.len(), 1, "the solid's faces in one group");
        let g = &art.children().unwrap()[pos[0]];
        assert!(matches!(g.kind, NodeKind::Group { .. }), "{:?}", g.kind);
        assert_eq!(g.appearance.effects.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["stylize.outerGlow"]);
        // an effect before the 3D effect is the art's own (it was extruded): not applied again
        let mut before = block(2, 0.0, 0.0, 60.0, 40.0);
        before.appearance.effects.insert(0, glow);
        let art = three_d_art(&scene_of(vec![before, block(3, 300.0, 0.0, 20.0, 20.0)], params.clone())).unwrap();
        assert!(drawn_of(&art, 2).0.iter().all(|i| art.children().unwrap()[*i].appearance.effects.is_empty()));
        // a group at opacity 0 inside the scene: its solid isn't drawn, the other is
        let mut hidden = Node::group(NodeId(7), vec![Arc::new(block(2, 0.0, 0.0, 60.0, 40.0))]);
        hidden.opacity = 0.0;
        let mut scene = Node::group(NodeId(1), vec![Arc::new(hidden), Arc::new(block(3, 300.0, 0.0, 20.0, 20.0))]);
        scene.appearance.effects.push(Effect { id: SCENE.into(), params, visible: true });
        let art = three_d_art(&scene).unwrap();
        assert!(drawn_of(&art, 2).0.is_empty(), "in a faded-out group");
        assert!(!drawn_of(&art, 3).0.is_empty());
    }

    /// Type lying in a scene (on a solid's top) fades with its opacity: its outlines keep it, as a path would.
    #[test]
    fn type_in_a_scene_keeps_its_opacity() {
        use splinx_doc::{CharStyle, TextObject};
        let params = json!({"rotateX": 54, "rotateY": 0, "rotateZ": -24, "shadows": false});
        let at = |opacity: f32| {
            let style = CharStyle { size: 24.0, ..Default::default() };
            let mut t = Node::new(NodeId(4), NodeKind::Text(Box::new(TextObject::point(kurbo::Point::new(20.0, 30.0), "f(t)", style))));
            t.place3d = Some(splinx_doc::Place3d { z: 30.3, face: false });
            t.opacity = opacity;
            three_d_art(&scene_of(vec![block(2, 0.0, 0.0, 100.0, 30.0), t], params.clone())).unwrap()
        };
        for o in [0.0, 0.35, 1.0] {
            let art = at(o);
            let (pos, _) = drawn_of(&art, 4);
            let drawn: Vec<f32> = pos.iter().map(|i| art.children().unwrap()[*i].opacity).collect();
            assert!(o == 0.0 && drawn.iter().all(|d| *d == 0.0) || !drawn.is_empty() && drawn.iter().all(|d| (d - o).abs() < 1e-6), "{o}: {drawn:?}");
        }
    }

    /// A stage: the turn orbits the camera round the floor's vertical, so verticals stay vertical at every turn and
    /// a turn of 90° brings a point on the floor where a quarter turn round the target takes it; solids stand on the
    /// floor (up on the page at a tilt of 55°). Scenes made before keep their turn as a spin of the picture.
    #[test]
    fn a_stage_turn_orbits_and_its_solids_stand_on_the_floor() {
        let proj = |stage: bool, turn: f64, q: [f64; 3]| {
            let p = json!({"stage": stage, "rotateX": 55, "rotateY": 0, "rotateZ": turn});
            view(&p).0.projector([0.0, 0.0, 0.0], 100.0).project(q).0
        };
        for turn in [0.0, 30.0, 90.0, 160.0, 275.0] {
            let up = proj(true, turn, [0.0, 0.0, 10.0]);
            assert!(up[0].abs() < 1e-9 && up[1] < -8.0, "turn {turn}: up is straight up the page: {up:?}");
        }
        let tilted = proj(false, 30.0, [0.0, 0.0, 10.0]);
        assert!(tilted[0].abs() > 1.0, "an older scene's turn spins the picture: {tilted:?}");
        // a quarter turn: (100, 0, 0) lands where (0, ±100, 0) is without turning
        let a = proj(true, 90.0, [100.0, 0.0, 0.0]);
        let b = [proj(true, 0.0, [0.0, 100.0, 0.0]), proj(true, 0.0, [0.0, -100.0, 0.0])];
        assert!(b.iter().any(|q| (q[0] - a[0]).abs() < 1e-6 && (q[1] - a[1]).abs() < 1e-6), "{a:?} vs {b:?}");
        // a block on a stage rises from its footprint (a flat copy of its outline on the floor), one in an older
        // scene hangs below it
        let drawn = |stage: bool| {
            let mut foot = block(4, 0.0, 100.0, 60.0, 50.0);
            foot.appearance.effects.clear();
            let art = three_d_art(&scene_of(
                vec![block(2, 0.0, 100.0, 60.0, 50.0), foot],
                json!({"stage": stage, "rotateX": 55, "rotateY": 0, "rotateZ": 20, "shadows": false}),
            ))
            .unwrap();
            (drawn_of(&art, 2).1.unwrap(), drawn_of(&art, 4).1.unwrap())
        };
        let (solid, foot) = drawn(true);
        assert!(foot.y0 - solid.y0 > 30.0 && (solid.y1 - foot.y1).abs() < 1.0, "standing: {solid:?} on {foot:?}");
        let (solid, foot) = drawn(false);
        assert!(solid.y1 - foot.y1 > 30.0, "hanging: {solid:?} from {foot:?}");
        // new scenes are stages, seen from above
        let fx = crate::new_effect(SCENE, &json!({})).unwrap();
        assert_eq!((fx.params["stage"].as_bool(), fx.params["rotateX"].as_f64()), (Some(true), Some(55.0)));
        let fx = crate::new_effect(SCENE, &json!({"rotateX": 10, "stage": false})).unwrap();
        assert_eq!((fx.params["stage"].as_bool(), fx.params["rotateX"].as_f64()), (Some(false), Some(10.0)));
    }

    /// Where a scene draws a member, measured without drawing it: a solid, an upright label, flat art lying in the
    /// floor and an object inside a flat group all match the drawn art, through a turned and zoomed camera.
    #[test]
    fn member_bounds_match_where_the_scene_draws_its_members() {
        let flat = |id: u64, x: f64, y: f64, s: f64, z: f64, face: bool| {
            let mut n = block(id, x, y, s, 1.0);
            n.appearance.effects.clear();
            n.place3d = Some(splinx_doc::Place3d { z, face });
            n
        };
        let mut group =
            Node::group(NodeId(7), vec![Arc::new(flat(8, 200.0, 0.0, 30.0, 0.0, false)), Arc::new(flat(9, 250.0, 40.0, 20.0, 0.0, false))]);
        group.place3d = None;
        let members = vec![block(2, 0.0, 0.0, 60.0, 50.0), flat(5, 20.0, 20.0, 20.0, 90.0, true), flat(6, -150.0, 80.0, 50.0, 0.0, false), group];
        for (turn, zoom) in [(20.0, 100.0), (140.0, 180.0)] {
            let p = crate::merged_params(
                SCENE,
                &json!({"stage": true, "rotateX": 55, "rotateY": 0, "rotateZ": turn, "zoom": zoom, "targetX": 30, "shadows": false}),
            );
            let scene = scene_of(members.clone(), p.clone());
            let art = three_d_art(&scene).unwrap();
            let drawn = |id: u64| {
                let mut r: Option<Rect> = None;
                art.walk(&mut |n: &Node| {
                    if n.id == NodeId(id) && n.children().is_none() {
                        let b = n.geometric_bounds().unwrap();
                        r = Some(r.map_or(b, |a| a.union(b)));
                    }
                });
                r.unwrap()
            };
            for (id, leaves) in [(2, vec![2]), (5, vec![5]), (6, vec![6]), (8, vec![8]), (7, vec![8, 9])] {
                let want = leaves.into_iter().map(drawn).reduce(|a, b| a.union(b)).unwrap();
                let got = member_bounds(&scene, &p, NodeId(id)).unwrap();
                for (a, b) in [(got.x0, want.x0), (got.y0, want.y0), (got.x1, want.x1), (got.y1, want.y1)] {
                    assert!((a - b).abs() < 0.01, "turn {turn}, member {id}: {got:?} vs drawn {want:?}");
                }
            }
            // the label stands upright: its size on the page is its own, times the zoom
            let label = member_bounds(&scene, &p, NodeId(5)).unwrap();
            assert!((label.width() - 20.0 * zoom / 100.0).abs() < 1e-6, "{label:?}");
            assert!(member_bounds(&scene, &p, NodeId(99)).is_none());
        }
    }

    /// Upright members stacked at one point (a label's plate and its text, a badge's disc and its icon) keep their
    /// order when they are moved among the solids: the text stays over its plate whether both go in front of a solid
    /// or behind it, at any turn.
    #[test]
    fn upright_members_at_one_point_keep_their_order_among_the_solids() {
        let flat = |id: u64, x: f64, y: f64, s: f64, z: f64| {
            let mut n = block(id, x, y, s, 1.0);
            n.appearance.effects.clear();
            n.place3d = Some(splinx_doc::Place3d { z, face: true });
            n
        };
        let mut checked = (0, 0);
        for turn in [-40.0, -24.0, 0.0, 30.0, 150.0, 200.0] {
            // a plate standing above the block (in front of it) and one behind it, each with a smaller card one point nearer
            for (x, y, z, behind) in [(30.0, 30.0, 90.0, false), (30.0, -25.0, 10.0, true)] {
                let members = vec![block(2, 0.0, 0.0, 60.0, 60.0), flat(3, x - 10.0, y - 4.0, 40.0, z), flat(4, x, y, 20.0, z + 1.0)];
                let p = crate::merged_params(SCENE, &json!({"stage": true, "rotateX": 54, "rotateZ": turn, "zoom": 220, "shadows": false}));
                let art = three_d_art(&scene_of(members, p)).unwrap();
                let (plate, text, solid) = (drawn_of(&art, 3), drawn_of(&art, 4), drawn_of(&art, 2));
                let overlaps = |a: Option<Rect>, b: Option<Rect>| a.zip(b).is_some_and(|(a, b)| a.intersect(b).area() > 0.0);
                assert!(text.0[0] > plate.0[0], "turn {turn}, behind {behind}: the text is drawn under its plate ({text:?} vs {plate:?})");
                if overlaps(plate.1, solid.1) {
                    if behind {
                        checked.1 += usize::from(text.0[0] < solid.0[0]);
                    } else {
                        checked.0 += usize::from(plate.0[0] > *solid.0.iter().max().unwrap());
                    }
                }
            }
        }
        // both cases came up: the pair moved in front of the solid, and the pair hidden behind it
        assert!(checked.0 > 0 && checked.1 > 0, "{checked:?}");
        // a label high above a box with a lid is drawn over the lid: a badge low on the box's front (far below it) and
        // a faded-out label at the same point (larger, partly behind the lid) don't hold it down
        for turn in [-40.0, -30.0, -24.0, 0.0, 30.0] {
            let mut lid = block(5, 10.0, 10.0, 40.0, 5.0);
            lid.place3d = Some(splinx_doc::Place3d { z: 60.0, face: false });
            let mut gone = flat(8, -40.0, -10.0, 140.0, 95.0);
            gone.opacity = 0.0;
            let members = vec![block(2, 0.0, 0.0, 60.0, 60.0), lid, flat(6, 22.0, 58.0, 12.0, 35.0), gone, flat(7, 15.0, 25.0, 30.0, 95.0)];
            // (with shadows: the lid casts one on the box's top, which moves the lid after everything else)
            let p = crate::merged_params(SCENE, &json!({"stage": true, "rotateX": 54, "rotateZ": turn, "zoom": 210, "shadows": true}));
            let art = three_d_art(&scene_of(members, p)).unwrap();
            let (lid, label) = (drawn_of(&art, 5), drawn_of(&art, 7));
            assert!(label.0[0] > *lid.0.iter().max().unwrap(), "turn {turn}: the label is drawn under the lid ({label:?} vs {lid:?})");
        }
    }

    /// A solid inside another's box (a ball in a glass case): the case's faces behind it come first, its front
    /// faces after it, so the inner solid shows through the front pane instead of being drawn over it.
    #[test]
    fn a_solid_inside_a_glass_case_is_drawn_between_its_back_and_front() {
        for (tilt, turn, shadows) in [(50.0, 0.0, false), (-30.0, 30.0, true), (60.0, 200.0, true), (-126.0, 30.0, true)] {
            // with shadows the case stands on a plate, in front of it, so it casts a shadow on it
            let up = if shadows { 80.0 } else { 0.0 };
            let mut case = block(2, 0.0, 0.0, 100.0, 80.0);
            case.appearance.effects[0].params = json!({"depth": 80, "material": "glass", "offsetZ": up});
            let mut ball = block(3, 35.0, 35.0, 30.0, 30.0);
            ball.appearance.effects[0].params = json!({"depth": 30, "offsetZ": up - 25.0});
            let plate = block(4, -100.0, -100.0, 300.0, 20.0);
            // and a small plane far off on the page, level between the ball's bottom and the case's: no reason to
            // order the ball against it
            let path = PathData::single(SubPath::polyline(
                &[Point::new(600.0, 600.0), Point::new(640.0, 600.0), Point::new(640.0, 640.0), Point::new(600.0, 640.0)],
                true,
            ));
            let mut far = Node::path(NodeId(5), path, Appearance::basic(Paint::solid(Color::rgb(0.5, 0.5, 0.5)), Paint::None, 0.0));
            far.place3d = Some(splinx_doc::Place3d { z: up - 60.0, face: false });
            let members = if shadows { vec![case, ball, plate, far] } else { vec![case, ball, far] };
            let art = three_d_art(&scene_of(members, json!({"rotateX": tilt, "rotateY": 0, "rotateZ": turn, "shadows": shadows}))).unwrap();
            let (glass, inner) = (drawn_of(&art, 2).0, drawn_of(&art, 3).0);
            assert!(!inner.is_empty());
            let (first, last) = (inner[0], *inner.last().unwrap());
            assert!(glass.iter().any(|g| *g < first), "{tilt}/{turn}: the case's back first: {glass:?} {inner:?}");
            assert!(glass.iter().any(|g| *g > last), "{tilt}/{turn}: the case's front last: {glass:?} {inner:?}");
            assert!(!glass.iter().any(|g| first < *g && *g < last), "the inner solid's faces stay together");
        }
    }

    /// A large flat floor under solids: drawn before every solid standing on it, also those behind its middle (by
    /// mean depth the floor's middle is nearer than they are); a plane below the floor comes before it.
    #[test]
    fn a_floor_is_drawn_under_the_solids_standing_on_it() {
        let rect = |id: u64, x0: f64, y0: f64, x1: f64, y1: f64, z: f64| {
            let path = PathData::single(SubPath::polyline(&[Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1), Point::new(x0, y1)], true));
            let mut n = Node::path(NodeId(id), path, Appearance::basic(Paint::solid(Color::rgb(0.9, 0.9, 0.85)), Paint::None, 0.0));
            n.place3d = Some(splinx_doc::Place3d { z, face: false });
            n
        };
        // blocks 60 deep (z −60 … 0) standing on a floor at z −60: one far back, one at the front
        let members = vec![
            block(2, 180.0, 20.0, 40.0, 60.0),
            block(3, 180.0, 340.0, 40.0, 60.0),
            rect(4, 0.0, 0.0, 400.0, 400.0, -60.0),
            rect(5, 100.0, 100.0, 300.0, 300.0, -90.0),
        ];
        for turn in [0.0, 40.0, 160.0] {
            let art = three_d_art(&scene_of(members.clone(), json!({"rotateX": 55, "rotateY": 0, "rotateZ": turn}))).unwrap();
            let (floor, back, front, under) = (drawn_of(&art, 4).0, drawn_of(&art, 2).0, drawn_of(&art, 3).0, drawn_of(&art, 5).0);
            assert!(floor[0] < back[0] && floor[0] < front[0], "turn {turn}: floor {floor:?}, blocks {back:?} {front:?}");
            assert!(under[0] < floor[0], "turn {turn}: the plane below first");
        }
    }

    /// A placed raster image in a scene is drawn, turned with the scene and at its opacity: one piece without
    /// perspective, cut into a mesh of pieces with it, each a clip group showing the image.
    #[test]
    fn a_raster_image_in_a_scene_is_drawn_turned_and_faded() {
        use splinx_doc::ImageObject;
        let image = || {
            let im = ImageObject {
                key: "thumb".into(),
                width: 64,
                height: 32,
                xf: kurbo::Affine::translate((20.0, 30.0)),
                link: None,
                placement: Default::default(),
            };
            let mut n = Node::new(NodeId(6), NodeKind::Image(im));
            n.place3d = Some(splinx_doc::Place3d { z: 20.5, face: false });
            n.opacity = 0.6;
            n
        };
        for perspective in [0.0, 40.0] {
            let params = json!({"rotateX": 54, "rotateY": 0, "rotateZ": -24, "perspective": perspective, "shadows": false});
            let art = three_d_art(&scene_of(vec![block(2, 0.0, 0.0, 100.0, 20.0), image()], params)).unwrap();
            let (pos, bounds) = drawn_of(&art, 6);
            assert_eq!(pos.len(), 1, "perspective {perspective}: drawn once");
            let g = &art.children().unwrap()[pos[0]];
            assert!((g.opacity - 0.6).abs() < 1e-6);
            if perspective == 0.0 {
                assert!(matches!(g.kind, NodeKind::Image(_)), "affine: the image itself under one map");
            } else {
                // a mesh of pieces in the warped frame's outline
                assert!(splinx_doc::live::is_tiled_warp(g));
                let pieces = &g.children().unwrap()[1..];
                let images = |c: &Arc<Node>| c.children().unwrap().iter().filter(|k| matches!(k.kind, NodeKind::Image(_))).count();
                assert!(pieces.iter().all(|c| images(c) == 1));
                assert!(pieces.len() >= 8, "perspective: a mesh ({} pieces)", pieces.len());
            }
            // turned: no longer the upright 64 x 32 box, and drawn after the block it lies on
            let b = bounds.unwrap();
            assert!((b.width() - 64.0).abs() > 1.0 || (b.height() - 32.0).abs() > 1.0, "{b:?}");
            assert!(pos[0] > *drawn_of(&art, 2).0.iter().max().unwrap());
        }
    }

    /// A printed sheet lying on a stack of two slabs (or a few points above it) is drawn after both, at every turn of
    /// the camera, also when the upper slab casts a shadow on the lower one (the casters drawn last used to cover it).
    #[test]
    fn a_sheet_on_a_stack_of_slabs_is_drawn_after_them() {
        let sheet = |z: f64| {
            let path = PathData::single(SubPath::polyline(
                &[Point::new(25.0, 25.0), Point::new(115.0, 25.0), Point::new(115.0, 95.0), Point::new(25.0, 95.0)],
                true,
            ));
            let mut n = Node::path(NodeId(4), path, Appearance::basic(Paint::solid(Color::rgb(0.96, 0.94, 0.9)), Paint::None, 0.0));
            n.place3d = Some(splinx_doc::Place3d { z, face: false });
            n
        };
        // slab 2: z −20 … 0; slab 3 on it: z 0 … 16
        let mut upper = block(3, 10.0, 10.0, 120.0, 16.0);
        upper.place3d = Some(splinx_doc::Place3d { z: 16.0, face: false });
        for shadows in [true, false] {
            for z in [16.0, 16.3, 19.0] {
                for turn in [-60.0, -24.0, 0.0, 30.0, 70.0, 150.0, 210.0] {
                    let members = vec![block(2, 0.0, 0.0, 140.0, 20.0), upper.clone(), sheet(z)];
                    let params = json!({"rotateX": 54, "rotateY": 0, "rotateZ": turn, "perspective": 0, "shadows": shadows});
                    let art = three_d_art(&scene_of(members, params)).unwrap();
                    let (lower, top, paper) = (drawn_of(&art, 2).0, drawn_of(&art, 3).0, drawn_of(&art, 4).0);
                    assert!(!paper.is_empty() && !top.is_empty() && !lower.is_empty());
                    let last = lower.iter().chain(&top).copied().max().unwrap();
                    assert!(paper[0] > last, "shadows {shadows}, z {z}, turn {turn}: sheet {paper:?}, slabs {lower:?} {top:?}");
                }
            }
        }
    }

    /// An upright label standing above a large floor is drawn after the floor wherever it stands, also far back
    /// (by mean depth the floor's middle is nearer than a label behind it, so the floor was drawn over it); one below
    /// the floor comes before it.
    #[test]
    fn an_upright_label_above_a_floor_is_drawn_after_it() {
        let plane = |id: u64, x0: f64, y0: f64, x1: f64, y1: f64, z: f64, face: bool| {
            let path = PathData::single(SubPath::polyline(&[Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1), Point::new(x0, y1)], true));
            let mut n = Node::path(NodeId(id), path, Appearance::basic(Paint::solid(Color::rgb(0.9, 0.9, 0.85)), Paint::None, 0.0));
            n.place3d = Some(splinx_doc::Place3d { z, face });
            n
        };
        for turn in [-30.0, 0.0, 40.0, 160.0] {
            // a floor 600 across, a block on it near the front, a label at height 60 near the back (clear of the
            // block on the page) and one sunk below the floor
            let members = vec![
                plane(2, 0.0, 0.0, 600.0, 600.0, 0.0, false),
                block(3, 280.0, 480.0, 40.0, 30.0),
                plane(4, 280.0, 80.0, 360.0, 105.0, 60.0, true),
                plane(5, 280.0, 300.0, 360.0, 325.0, -40.0, true),
            ];
            let p = crate::merged_params(SCENE, &json!({"stage": true, "rotateX": 54, "rotateZ": turn, "shadows": false}));
            let art = three_d_art(&scene_of(members, p)).unwrap();
            let (floor, label, sunk) = (drawn_of(&art, 2).0, drawn_of(&art, 4).0, drawn_of(&art, 5).0);
            assert!(label[0] > floor[0], "turn {turn}: the floor is drawn over the label ({label:?} vs {floor:?})");
            assert!(sunk[0] < floor[0], "turn {turn}: the label below the floor comes first ({sunk:?} vs {floor:?})");
        }
    }

    /// A long member receding in depth is blurred along its length: one blur whose radius changes across the page,
    /// 0 at the end in focus and growing towards the other; a small member stays one blur.
    #[test]
    fn depth_of_field_blurs_a_long_member_along_its_depth() {
        // a bar 40 wide and 400 long on a stage (its far end at the back), a small cube by its near end
        let mut bar = block(2, 0.0, 0.0, 40.0, 20.0);
        bar.transform(kurbo::Affine::scale_non_uniform(1.0, 10.0), false);
        let cube = block(3, 80.0, 360.0, 30.0, 30.0);
        let p = crate::merged_params(SCENE, &json!({"stage": true, "rotateX": 54, "rotateZ": 0, "shadows": false, "zoom": 150}));
        // the focus at the bar's near end, where the cube stands
        let near = member_depth(&scene_of(vec![bar.clone(), cube.clone()], p.clone()), &p, &[NodeId(3)]).unwrap();
        let mut p = p;
        p["aperture"] = json!(60);
        p["focus"] = json!(near);
        let art = three_d_art(&scene_of(vec![bar, cube], p)).unwrap();
        let kids = art.children().unwrap();
        let bar = kids.iter().find(|c| c.id == NodeId(2)).unwrap();
        let fx = bar.appearance.effects.iter().find(|e| e.id == crate::DEPTH_BLUR).expect("the bar blurs along its depth");
        let field = crate::RadiusField::of(&fx.params);
        // on the page (after the lens), the radius at the bar's near and far ends
        let b = bar.geometric_bounds().unwrap();
        let ends = [[b.center().x, b.y0], [b.center().x, b.y1]].map(|q| field.at(q));
        let (soft, sharp) = (ends[0].max(ends[1]), ends[0].min(ends[1]));
        assert!(sharp < 1.0 && soft > 5.0, "{ends:?} ({field:?})");
        // the radius changes continuously: halfway along it is between the two
        let mid = field.at([b.center().x, b.center().y]);
        assert!(mid > sharp + 1.0 && mid < soft - 1.0, "{mid} between {ends:?}");
        // the cube, short in depth and in focus, gets one radius (or none)
        let cube: Vec<_> = kids.iter().filter(|c| c.id == NodeId(3)).collect();
        assert!(!cube.is_empty() && cube.iter().all(|c| !c.appearance.effects.iter().any(|e| e.id == crate::DEPTH_BLUR)));
    }

    /// Depth of field in a vector scene: flat members placed at three depths, the focus on the middle one; it stays
    /// sharp, the others are blurred by their distance from it (the nearer and farther equally), and without an
    /// aperture nothing is.
    #[test]
    fn depth_of_field_blurs_members_by_their_distance_from_the_focus() {
        let sq = |x: f64| {
            PathData::single(SubPath::polyline(
                &[Point::new(x, 0.0), Point::new(x + 40.0, 0.0), Point::new(x + 40.0, 40.0), Point::new(x, 40.0)],
                true,
            ))
        };
        let card = |id: u64, x: f64, z: f64| {
            let mut c = Node::path(NodeId(id), sq(x), Appearance::basic(Paint::solid(Color::rgb(0.2, 0.3, 0.9)), Paint::None, 0.0));
            c.place3d = Some(splinx_doc::Place3d { z, face: true });
            Arc::new(c)
        };
        let scene = |params: Value| {
            let mut g = Node::group(NodeId(1), vec![card(2, 0.0, -100.0), card(3, 60.0, 0.0), card(4, 120.0, 100.0)]);
            g.appearance.effects.push(Effect { id: SCENE.into(), params, visible: true });
            three_d_art(&g).unwrap()
        };
        let blur = |n: &Node| n.appearance.effects.iter().find(|e| e.id == "blur.gaussian").and_then(|e| e.params["radius"].as_f64()).unwrap_or(0.0);
        let radii = |art: &Node| -> Vec<f64> { art.children().unwrap().iter().map(|c| blur(c)).collect() };
        let plain = scene(json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0}));
        assert!(radii(&plain).iter().all(|r| *r == 0.0), "no aperture: sharp");
        let r = radii(&scene(json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0, "aperture": 40, "focus": 0})));
        assert_eq!(r.len(), 3, "{r:?}");
        let mut sorted = r.clone();
        sorted.sort_by(f64::total_cmp);
        assert_eq!(sorted[0], 0.0, "the member in focus stays sharp: {r:?}");
        assert!(sorted[1] > 1.0 && (sorted[1] - sorted[2]).abs() < 1e-9, "100 pt in front and behind blur alike: {r:?}");
        assert!((blur_at(40.0, 0.0, 200.0, 100.0) - 10.0).abs() < 1e-9, "40 pt over a 200 pt scene at 100 pt: a spread of 20, radius 10");
    }

    #[test]
    fn a_scene_shadows_its_plate_and_a_solid_its_wall() {
        let sq = |x: f64, y: f64, s: f64| {
            PathData::single(SubPath::polyline(&[Point::new(x, y), Point::new(x + s, y), Point::new(x + s, y + s), Point::new(x, y + s)], true))
        };
        let mut plate = Node::path(NodeId(2), sq(0.0, 0.0, 200.0), Appearance::basic(Paint::solid(Color::rgb(0.1, 0.3, 0.2)), Paint::None, 0.0));
        plate.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"depth": 40}), visible: true });
        let mut chip = Node::path(NodeId(3), sq(80.0, 80.0, 40.0), Appearance::basic(Paint::solid(Color::rgb(0.9, 0.9, 0.9)), Paint::None, 0.0));
        chip.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"depth": 20, "offsetZ": 30}), visible: true });
        let mut g = Node::group(NodeId(1), vec![Arc::new(chip.clone()), Arc::new(plate)]);
        g.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"rotateX": -10, "rotateY": 10, "lights": "studio"}), visible: true });
        let art = three_d_art(&g).unwrap();
        // a clip group (the plate's face) holding the shadow passes
        let clipped = art.children().unwrap().iter().find(|c| matches!(c.kind, NodeKind::Group { clip: true, .. })).cloned();
        let clipped = clipped.expect("a clipped shadow");
        assert_eq!(clipped.children().unwrap().len(), 2, "the clip path and one soft shadow");
        // shadows off: none
        g.appearance.effects[0].params = json!({"shadows": false});
        assert!(!three_d_art(&g).unwrap().children().unwrap().iter().any(|c| matches!(c.kind, NodeKind::Group { clip: true, .. })));
        // a single solid with a shadow on its wall: shadow passes first, then its faces
        chip.appearance.effects[0].params = json!({"depth": 20, "shadow": true});
        let one = three_d_art(&chip).unwrap();
        let first = one.children().unwrap().first().unwrap();
        assert!(first.appearance.fill().is_some_and(|f| f.opacity < 0.5));
    }

    #[test]
    fn more_water_volume_makes_more_water_and_stays_put() {
        let count = |v: f64| {
            let n = square_with(EXTRUDE, json!({"material": "water", "time": 0.3, "waterVolume": v, "rotateX": 0, "rotateY": 0, "rotateZ": 0}));
            let art = three_d_art(&n).unwrap();
            art.visual_bounds().unwrap()
        };
        let (one, two) = (count(1.0), count(2.0));
        // the bigger pool is wider or taller, and nothing flew far away
        assert!(two.area() > one.area(), "{one:?} {two:?}");
        assert!(two.width() < 600.0 && two.height() < 600.0, "{two:?}");
    }

    #[test]
    fn a_scenes_melting_solids_pour_into_one_water() {
        let sq = |x: f64, y: f64, s: f64| {
            PathData::single(SubPath::polyline(&[Point::new(x, y), Point::new(x + s, y), Point::new(x + s, y + s), Point::new(x, y + s)], true))
        };
        let solid = |id: u64, x: f64, c: Color| {
            let mut n = Node::path(NodeId(id), sq(x, 0.0, 60.0), Appearance::basic(Paint::solid(c), Paint::None, 0.0));
            n.appearance.effects.push(Effect { id: EXTRUDE.into(), params: json!({"material": "water", "time": 0.6}), visible: true });
            Arc::new(n)
        };
        let mut g = Node::group(NodeId(1), vec![solid(2, 0.0, Color::rgb(1.0, 0.0, 0.0)), solid(3, 100.0, Color::rgb(0.0, 0.0, 1.0))]);
        g.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0}), visible: true });
        let art = three_d_art(&g).unwrap();
        let shapes = art.children().unwrap();
        // one body of water (no solid faces left), every shape drawn for the scene
        assert!(!shapes.is_empty() && shapes.iter().all(|c| c.id == NodeId(1)), "{:?}", shapes.iter().map(|c| c.id).collect::<Vec<_>>());
        // each solid's water keeps its own colour (dye carried by the water), not one averaged tint
        let colours: Vec<[f32; 3]> = shapes.iter().filter_map(|c| c.appearance.fill().and_then(|f| f.paint.color())).map(|c| c.to_rgb()).collect();
        assert!(colours.iter().any(|c| c[0] > c[2] + 0.1), "red water: {colours:?}");
        assert!(colours.iter().any(|c| c[2] > c[0] + 0.1), "blue water: {colours:?}");
    }

    #[test]
    fn water_is_a_look_and_melting_a_simulation() {
        let faces = |params: Value| three_d_art(&square_with(EXTRUDE, params)).unwrap().children().unwrap().len();
        // still water: a solid drawn as clear water, the same faces at any time
        let still = json!({"material": "water", "melt": false, "time": 1.0});
        assert_eq!(faces(still.clone()), faces(json!({"material": "water", "melt": false})));
        let bounds = |params: Value| three_d_art(&square_with(EXTRUDE, params)).unwrap().visual_bounds().unwrap();
        assert!(bounds(still).y0 < 10.0, "still water stays put");
        // melting any material makes water that falls
        assert!(bounds(json!({"material": "glass", "melt": true, "time": 1.0, "rotateX": 0, "rotateY": 0, "rotateZ": 0})).y0 > 80.0);
        // older documents: the water material alone still melts
        assert!(bounds(json!({"material": "water", "time": 1.0, "rotateX": 0, "rotateY": 0, "rotateZ": 0})).y0 > 80.0);
    }

    #[test]
    fn water_played_frame_by_frame_is_the_water_jumped_to_and_survives_rebuilt_art() {
        let shapes = |id: u64, t: f64| {
            let mut n = square_with(EXTRUDE, json!({"melt": true, "time": t, "gravity": 650.5, "rotateX": 0, "rotateY": 0, "rotateZ": 0}));
            n.id = NodeId(id);
            let art = three_d_art(&n).unwrap();
            art.children().unwrap().iter().map(|c| c.visual_bounds().map(|b| [b.x0, b.y0, b.x1, b.y1])).collect::<Vec<_>>()
        };
        // played forward a frame at a time, each frame a new object (as an animation script rebuilds its art)
        let mut played = vec![];
        for k in 1..=45u32 {
            played = shapes(1000 + u64::from(k), f64::from(k) / 30.0);
        }
        // the same moment from a fresh start (back in time first, so the water starts over)
        let _ = shapes(5000, 0.0);
        let jumped = shapes(5001, 1.5);
        assert_eq!(played, jumped);
    }

    #[test]
    fn played_back_frames_reuse_their_water_and_going_back_starts_from_a_snapshot() {
        let at = |id: u64, t: f64| {
            let mut n = square_with(EXTRUDE, json!({"melt": true, "time": t, "gravity": 651.25, "rotateX": 0, "rotateY": 0, "rotateZ": 0}));
            n.id = NodeId(id);
            three_d_art(&n).unwrap().children().unwrap().to_vec()
        };
        // recorded: each frame its own object
        let frames: Vec<Vec<Arc<Node>>> = (1..=40u32).map(|k| at(2000 + u64::from(k), f64::from(k) / 30.0)).collect();
        // played back (the same objects): the very shapes drawn while recording, nothing simulated again
        for k in [5usize, 1, 33, 12] {
            let again = at(2000 + k as u64 + 1, (k + 1) as f64 / 30.0);
            assert!(again.iter().zip(&frames[k]).all(|(a, b)| Arc::ptr_eq(a, b)), "frame {k}");
        }
        // another object at an earlier moment (back in time, from a snapshot): the same water as from the start
        let bounds = |v: &[Arc<Node>]| v.iter().map(|c| c.visual_bounds().map(|b| [b.x0, b.y0, b.x1, b.y1])).collect::<Vec<_>>();
        let back = at(3000, 1.2);
        let _ = at(3001, 0.0);
        let from_start = at(3002, 1.2);
        assert_eq!(bounds(&back), bounds(&from_start));
    }

    #[test]
    fn maps_put_art_on_the_front_and_round_the_sides() {
        let count = |params: Value| three_d_art(&square_with(EXTRUDE, params)).unwrap().children().unwrap().len();
        let plain = count(json!({"depth": 30, "rotateX": -20, "rotateY": 30, "rotateZ": 0}));
        let label = json!({"island": "front", "art": [{"d": "M 20 20 L 80 20 L 80 50 L 20 50 Z", "fill": "#ff0000"}]});
        let band = json!({"island": "sides", "art": [{"d": "M 0 0 L 300 0 L 300 10 L 0 10 Z", "fill": "#00aa44"}], "shade": false});
        // one piece on the front; the band in pieces on the walls in view
        assert_eq!(count(json!({"depth": 30, "rotateX": -20, "rotateY": 30, "rotateZ": 0, "maps": [label.clone()]})), plain + 1);
        assert!(count(json!({"depth": 30, "rotateX": -20, "rotateY": 30, "rotateZ": 0, "maps": [band]})) >= plain + 2);
        // unknown islands, bad path data and missing colours are skipped
        let junk = json!([{"island": "lid", "art": [{"d": "M 0 0 L 9 9 Z", "fill": "#fff"}]}, {"art": [{"d": "nonsense", "fill": "#ffffff"}]}, {"art": [{"d": "M 0 0 L 9 0 L 9 9 Z"}]}]);
        assert_eq!(count(json!({"depth": 30, "rotateX": -20, "rotateY": 30, "rotateZ": 0, "maps": junk})), plain);
        // the unshaded band keeps its colour exactly
        let art = three_d_art(&square_with(
            EXTRUDE,
            json!({"depth": 30, "rotateX": -20, "rotateY": 30, "rotateZ": 0, "maps": [{"island": "sides", "align": "center", "art": [{"d": "M 0 0 L 300 0 L 300 10 L 0 10 Z", "fill": "#00aa44"}], "shade": false}]}),
        ))
        .unwrap();
        let green = Color::rgb(0.0, 170.0 / 255.0, 68.0 / 255.0).to_rgb();
        assert!(art.children().unwrap().iter().any(|c| c.appearance.fill().and_then(|f| f.paint.color()).is_some_and(|c| c.to_rgb() == green)));
    }

    #[test]
    fn a_label_on_a_revolved_bottle_s_side_faces_the_viewer_a_quarter_turn_on_and_reads_left_to_right() {
        // the guide's bottle: an open profile from the axis out and back to it (as sx.revolve sends it), radius 40
        let bottle = [(0.0, 0.0), (12.0, 0.0), (12.0, 34.0), (40.0, 64.0), (40.0, 176.0), (0.0, 176.0)];
        let path = PathData::single(SubPath::polyline(&bottle.map(|(x, y)| Point::new(x, y)), false));
        let quarter = 40.0 * std::f64::consts::FRAC_PI_2;
        let label = |x: f64| {
            let mut n = Node::path(NodeId(7), path.clone(), Appearance::basic(Paint::solid(Color::rgb(0.2, 0.4, 0.3)), Paint::None, 0.0));
            // red on the label's left half, blue on its right, unshaded so their colours stay exact
            let art = json!([{"d": "M -40 -10 L 0 -10 L 0 10 L -40 10 Z", "fill": "#ff0000"}, {"d": "M 0 -10 L 40 -10 L 40 10 L 0 10 Z", "fill": "#0000ff"}]);
            let params =
                json!({"rotateX": -12, "rotateY": 0, "rotateZ": 0, "maps": [{"island": "sides", "art": art, "x": x, "y": 36, "shade": false}]});
            n.appearance.effects.push(Effect { id: REVOLVE.into(), params, visible: true });
            let art = three_d_art(&n).unwrap();
            // the mean x on the page of the pieces in one colour (none: nothing of it in view)
            let mean_x = |rgb| {
                let xs: Vec<f64> = art
                    .children()
                    .unwrap()
                    .iter()
                    .filter(|c| c.appearance.fill().and_then(|f| f.paint.color()).is_some_and(|c| c.to_rgb() == rgb))
                    .filter_map(|c| c.visual_bounds().map(|b| (b.x0 + b.x1) / 2.0))
                    .collect();
                (!xs.is_empty()).then(|| xs.iter().sum::<f64>() / xs.len() as f64)
            };
            (mean_x(Color::rgb(1.0, 0.0, 0.0).to_rgb()), mean_x(Color::rgb(0.0, 0.0, 1.0).to_rgb()))
        };
        // a quarter of the way round from the island's centre (the left edge as drawn) the label is in front, the
        // right way round: its left half on the left
        let (Some(l), Some(r)) = label(quarter) else { panic!("the label is hidden: {:?}", label(quarter)) };
        assert!(l < r, "the label is mirrored: {l} {r}");
        // a quarter turn the other way puts it on the far side, where the closed body hides it
        assert_eq!(label(-quarter), (None, None));
    }

    #[test]
    fn the_uv_map_is_the_solid_s_faces_at_their_texture_coordinates() {
        let map = uv_map(&square_with(EXTRUDE, json!({"depth": 30}))).unwrap().faces;
        // four walls on the sides strip (100 pt each, 30 deep), the two caps on their islands
        let sides: Vec<_> = map.iter().filter(|(i, _)| *i == splinx_three::Island::Sides).collect();
        assert_eq!(sides.len(), 4);
        assert_eq!(map.iter().filter(|(i, _)| *i == splinx_three::Island::Front).count(), 1);
        let (lo, hi) = sides.iter().flat_map(|(_, r)| r.iter().flatten()).fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
        assert!((hi - lo - 400.0).abs() < 1e-6, "{lo} {hi}");
        // nothing to unwrap on a scene or a turned flat object
        assert!(uv_map(&square_with(ROTATE, json!({}))).is_none());
    }

    #[test]
    fn faces_on_the_page_are_where_the_solid_draws_them_and_hidden_when_turned_away() {
        let n = square_with(EXTRUDE, json!({"depth": 30, "rotateX": 0, "rotateY": 0, "rotateZ": 0}));
        let map = uv_map(&n).unwrap();
        let front = map.faces.iter().position(|(i, _)| *i == splinx_three::Island::Front).unwrap();
        let back = map.faces.iter().position(|(i, _)| *i == splinx_three::Island::Back).unwrap();
        let on = faces_on_page(&n, n.id, &[front]);
        assert_eq!(on.len(), 1);
        assert_eq!(on[0].len(), 4);
        // seen straight on, the front cap covers what the solid draws
        let art = three_d_art(&n).unwrap().visual_bounds().unwrap();
        let (lo, hi) =
            on[0].iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]));
        assert!((lo[0] - art.x0).abs() < 1.0 && (hi[0] - art.x1).abs() < 1.0, "{lo:?} {hi:?} {art:?}");
        assert!(faces_on_page(&n, n.id, &[back]).is_empty(), "the back is turned away");
        // a solid in a scene: through the scene's view
        let mut g = Node::group(NodeId(1), vec![Arc::new(n.clone())]);
        g.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0}), visible: true });
        assert_eq!(faces_on_page(&g, n.id, &[front]).len(), 1);
        assert!(faces_on_page(&g, NodeId(999), &[front]).is_empty());
    }
}
