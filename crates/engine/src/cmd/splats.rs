//! Gaussian splat scenes (3D Gaussian Splatting point clouds) as art: `splats.import` reads a PLY
//! or `.splat` scene ([`splinx_splat`]), views it with an orbit camera and places it as one group
//! on the artboard — the most important splats as vector ellipses with elliptical radial-gradient
//! fills that follow the Gaussian, a soft raster render of every splat as a placed image, or both.
//! `splats.info` reports what a file holds. See `docs/splats.md`.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_color::{Color, Gradient, GradientGeom, GradientKind, GradientPaint, GradientStop, Paint};
use splinx_doc::{Appearance, Document, ImageBlob, ImageObject, Node, NodeKind};
use splinx_geom::{Affine, Point, Rect, Vec2, shapes};
use splinx_splat::{Bounds, Camera, ColourBy, ColourMap, Ellipse, Projected, Splats, fit_to_picture, project, render_with_weights, vectorize_by};

use super::*;
use crate::MAX_COORD;

const IMPORT: &str = "splats.import";
const INFO: &str = "splats.info";
/// The most vector splats one import makes.
const MAX_VECTOR: usize = 50_000;
/// The longest side of the soft render (px; 8000² stays under the renderer's pixel cap).
const MAX_SOFT_SIDE: f64 = 8000.0;
/// The longest side of the view the vector splats are chosen and fitted in (px; 1 px per pt up to
/// this, scaled down beyond).
const MAX_VECTOR_VIEW: f64 = 4096.0;
/// Gradient stops per vector splat (the Gaussian sampled from the centre out to 3σ).
const STOPS: usize = 7;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "splats.import",
            "Import Gaussian Splats…",
            [],
            None,
            "{path | name+dataBase64 (a 3D Gaussian Splatting file: .ply, binary or ASCII, or PlayCanvas's compressed .ply; a 32-byte-record .splat; Niantic's .spz (Scaniverse); PlayCanvas's .sog bundle (SuperSplat)) | key (style live: a scene already in this document, by the key a live import returned: its file isn't read again, for animations that place it every frame), camera?: {target?: [x,y,z] (default: the middle of the cropped splats as seen from the camera), azimuth?: deg (0), elevation?: deg (0), distance? (default: every cropped splat at least 10% opaque in view), fov?: vertical deg (50), orthographic?: false, up?: [x,y,z] (the scene's up; default [0,-1,0], the 3DGS/COLMAP convention: azimuth 0 / elevation 0 look along +z like the first training camera)}, width?/height?: pt (default: fit the artboard; one given, the other follows the artboard's aspect), style?: \"live\" (a live object: the scene kept in the document and drawn in a frame through an orbit camera, turned with the canvas's orbit puck and the 3D panel, cleaned up with crop, minOpacity and dropLargest: effect threeD.splats; returns its key) | \"hybrid\" (default: a soft render of every splat as an image under vector ellipses for the top maxVector) | \"vector\" | \"soft\", maxVector?: 2000 (≤ 50000; the splats that contribute most to the picture: Σ α·T over their pixels, after occlusion), match?: true for vector, false for hybrid (when not every splat is kept, the vector splats' colours and opacities are fitted so that on their own they look like the full render — each takes the colour and coverage the render shows under it, weighted by its own contribution — so the few stand in for the many; false keeps their own colours and opacities), colour?: \"rgb\" (default: the scene's colours) | \"pca\" (the first three principal components of the f_lang_* or language_feature_* channels as RGB) | {pca: attribute name prefix} | {attribute: name, map?: [colour…] (evenly spaced stops; default viridis), range?: [lo, hi] (default: the channel's 1st–99th percentile)}, crop?: \"robust\" (default: the robust bounds padded by 10% on every side, dropping floaters and far background) | \"none\" | {min: [x,y,z], max: [x,y,z]} (scene coordinates: only splats centred inside), resolution?: ppi of the soft render (144; its longer side ≤ 8000 px), at?: [x, y] centre (default: the artboard's centre), clip?: true (a clipping rectangle frames the picture; false lets vector splats spill past it)} place the scene as ONE group (named \"Gaussian Splats <file>\"): vector splats are ellipse paths at $3\\sigma$ named \"Splat N\" with an elliptical radial-gradient fill whose stops follow $e^{-r^2/2}$ in the splat's colour and opacity, no stroke, back to front; the soft render is an embedded image. One undo step; selects the group → {ids, name, splats, visible, vector, image, width, height, camera: {target, azimuth, elevation, distance, fov, orthographic, up}, ms}",
            has_doc,
            import
        ),
        cmd!(
            query "splats.info",
            "Gaussian Splat Info",
            [],
            None,
            "{path | name+dataBase64} what a Gaussian splat file holds → {format, splats, bounds: {min, max}, robustBounds: {min, max} (1st–99th percentile of the centres of splats at least 10% opaque), attributes: [name…], groups: [{prefix, channels}] (numbered attribute families such as f_lang_0..17, usable as colour: {pca: prefix}), opacity: {mean}}",
            always,
            info
        ),
    ]
}

/// The scene a command's params name.
fn load(p: &Value, cmd: &str) -> Result<(Splats, splinx_splat::Layout, String)> {
    let src = fileio::source(p, cmd)?;
    let name = fileio::file_name(src.name);
    let (s, layout) = splinx_splat::read(src.name, &src.bytes).map_err(|e| bad(cmd, format!("{name}: {e}")))?;
    s.validate().map_err(|e| bad(cmd, format!("{name}: {e}")))?;
    Ok((s, layout, name))
}

fn bounds_json(b: &Bounds) -> Value {
    json!({ "min": b.min, "max": b.max })
}

/// Numbered attribute families (`prefix` + 0, 1, …) with at least two channels.
fn groups(s: &Splats) -> Vec<(String, usize)> {
    let mut out: std::collections::BTreeMap<String, usize> = Default::default();
    for k in s.attributes.keys() {
        let stem = k.trim_end_matches(|c: char| c.is_ascii_digit());
        if stem.len() < k.len() && !stem.is_empty() {
            *out.entry(stem.to_string()).or_default() += 1;
        }
    }
    out.into_iter().filter(|(_, n)| *n >= 2).collect()
}

/// Names in natural order: `f_lang_2` before `f_lang_10`.
fn natural(mut names: Vec<String>) -> Vec<String> {
    names.sort_by_key(|k| {
        let stem = k.trim_end_matches(|c: char| c.is_ascii_digit());
        (stem.to_string(), k.get(stem.len()..).and_then(|d| d.parse::<u64>().ok()), k.clone())
    });
    names
}

fn info(_: &mut Session, p: &Value) -> Result<Value> {
    let (s, layout, _) = load(p, INFO)?;
    let mean_opacity = if s.is_empty() { 0.0 } else { s.opacities.iter().map(|&o| o as f64).sum::<f64>() / s.len() as f64 };
    Ok(json!({
        "format": layout.id(),
        "splats": s.len(),
        "bounds": s.bounds().as_ref().map(bounds_json),
        "robustBounds": s.robust_bounds(0.01, 0.99).as_ref().map(bounds_json),
        "attributes": natural(s.attribute_names()),
        "groups": groups(&s).into_iter().map(|(prefix, channels)| json!({ "prefix": prefix, "channels": channels })).collect::<Vec<_>>(),
        "opacity": { "mean": mean_opacity },
    }))
}

// ---------- params ----------

enum Crop {
    None,
    Robust,
    Box(Bounds),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Vector,
    Soft,
    Hybrid,
    /// A live object: the scene kept in the document and drawn through an orbit camera ([`splinx_render::effects::THREE_D_SPLATS`]).
    Live,
}

fn finite(p: &Value, key: &str, cmd: &str) -> Result<Option<f64>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be a number"))),
    }
}

fn vec3(v: &Value, what: &str) -> Result<[f64; 3]> {
    let a: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match a[..] {
        [x, y, z] if a.iter().all(|c| c.abs() <= 1e12) => Ok([x, y, z]),
        _ => Err(bad(IMPORT, format!("`{what}` must be [x, y, z]"))),
    }
}

fn colour_param(p: &Value, s: &Splats) -> Result<ColourBy> {
    let pca_prefix = || -> Result<String> {
        let g = groups(s);
        ["f_lang_", "language_feature_"].iter().find(|pre| g.iter().any(|(k, _)| k == *pre)).map(|pre| pre.to_string()).ok_or_else(|| {
            bad(
                IMPORT,
                format!(
                    "colour \"pca\": no f_lang_* or language_feature_* channels (groups: {})",
                    g.iter().map(|(k, n)| format!("{k}×{n}")).collect::<Vec<_>>().join(", ")
                ),
            )
        })
    };
    match p.get("colour").or_else(|| p.get("color")) {
        None | Some(Value::Null) => Ok(ColourBy::Rgb),
        Some(Value::String(k)) if k == "rgb" => Ok(ColourBy::Rgb),
        Some(Value::String(k)) if k == "pca" => Ok(ColourBy::Pca { prefix: pca_prefix()? }),
        Some(o @ Value::Object(_)) => {
            if let Some(pre) = o.get("pca") {
                let prefix = match pre {
                    Value::String(x) => x.clone(),
                    Value::Bool(true) => pca_prefix()?,
                    _ => return Err(bad(IMPORT, "colour.pca must be an attribute name prefix")),
                };
                return Ok(ColourBy::Pca { prefix });
            }
            let name = str_param(o, "attribute")
                .ok_or_else(|| bad(IMPORT, "colour: give \"rgb\", \"pca\", {pca: prefix} or {attribute: name, map?, range?}"))?;
            let map = match o.get("map") {
                None | Some(Value::Null) => ColourMap::default(),
                Some(Value::Array(stops)) => {
                    let stops: Option<Vec<[f32; 3]>> = stops.iter().map(|v| color_value(v).map(|c| c.to_rgb())).collect();
                    let stops = stops.filter(|s| (2..=64).contains(&s.len())).ok_or_else(|| bad(IMPORT, "colour.map must be 2–64 colours"))?;
                    ColourMap { stops }
                }
                Some(_) => return Err(bad(IMPORT, "colour.map must be an array of colours")),
            };
            let range = match o.get("range") {
                None | Some(Value::Null) => None,
                Some(r) => {
                    let a: Vec<f64> =
                        r.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
                    match a[..] {
                        [lo, hi] if hi != lo => Some((lo as f32, hi as f32)),
                        _ => return Err(bad(IMPORT, "colour.range must be [lo, hi] with lo ≠ hi")),
                    }
                }
            };
            Ok(ColourBy::Attribute { name: name.to_string(), map, range })
        }
        Some(_) => Err(bad(IMPORT, "colour: give \"rgb\", \"pca\", {pca: prefix} or {attribute: name, map?, range?}")),
    }
}

/// The camera the params ask for, fitted to the scene's robust bounds where they leave it open.
fn camera_param(p: &Value, s: &Splats, aspect: f64) -> Result<Camera> {
    let c = match p.get("camera") {
        None | Some(Value::Null) => &Value::Null,
        Some(c @ Value::Object(_)) => c,
        Some(_) => return Err(bad(IMPORT, "camera must be an object")),
    };
    let mut cam = Camera::default();
    if let Some(v) = finite(c, "azimuth", IMPORT)? {
        cam.azimuth = v;
    }
    if let Some(v) = finite(c, "elevation", IMPORT)? {
        cam.elevation = v.clamp(-89.9, 89.9);
    }
    if let Some(v) = finite(c, "fov", IMPORT)? {
        if !(1.0..=170.0).contains(&v) {
            return Err(bad(IMPORT, "camera.fov must be 1–170°"));
        }
        cam.fov_y = v;
    }
    cam.orthographic = bool_or(c, "orthographic", false);
    if let Some(u) = c.get("up").filter(|v| !v.is_null()) {
        let u = vec3(u, "camera.up")?;
        if u.iter().map(|x| x * x).sum::<f64>() < 1e-18 {
            return Err(bad(IMPORT, "camera.up must not be zero"));
        }
        cam.up = u;
    }
    if s.is_empty() {
        return Err(bad(IMPORT, "the scene has no splats"));
    }
    // every splat kept (≥ 10% opaque) in view: the crop, not the camera, is what drops floaters
    let fitted = cam.fit_splats(s, aspect, 1.05, 1.0);
    cam.distance = fitted.distance;
    cam.target = fitted.target;
    if let Some(t) = c.get("target").filter(|v| !v.is_null()) {
        cam.target = vec3(t, "camera.target")?;
    }
    if let Some(d) = finite(c, "distance", IMPORT)? {
        if !(d > 0.0 && d <= 1e12) {
            return Err(bad(IMPORT, "camera.distance must be positive"));
        }
        cam.distance = d;
    }
    Ok(cam)
}

fn camera_json(c: &Camera) -> Value {
    json!({ "target": c.target, "azimuth": c.azimuth, "elevation": c.elevation, "distance": c.distance, "fov": c.fov_y, "orthographic": c.orthographic, "up": c.up })
}

// ---------- building the art ----------

/// A vector splat: an ellipse path at its 3σ extent (view px × `scale`, then moved by `offset`),
/// filled with an elliptical radial gradient whose stops follow the Gaussian `exp(−r²/2)` (r in σ)
/// in its colour, scaled by its opacity.
fn splat_node(d: &mut Document, e: &Ellipse, scale: f64, offset: Vec2) -> Option<Node> {
    let [a, b] = e.radii.map(|r| r * scale);
    if !(a.is_finite() && b.is_finite() && a > 1e-6 && b > 1e-9) {
        return None;
    }
    let centre = Point::new(e.centre[0] * scale, e.centre[1] * scale) + offset;
    if !(centre.x.abs() <= MAX_COORD && centre.y.abs() <= MAX_COORD && a <= MAX_COORD) {
        return None;
    }
    let xf = Affine::translate(centre.to_vec2()) * Affine::rotate(e.angle);
    let path = shapes::ellipse(Rect::new(-a, -b, a, b)).transformed(xf);
    let [r, g, bl] = e.colour.map(|c| if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.5 });
    let colour = Color::rgb(r, g, bl);
    let stops = (0..STOPS)
        .map(|k| {
            let t = k as f32 / (STOPS - 1) as f32;
            let sigma = 3.0 * t;
            GradientStop { opacity: (e.opacity * (-0.5 * sigma * sigma).exp()).clamp(0.0, 1.0), ..GradientStop::new(t, colour) }
        })
        .collect();
    let dir = Vec2::new(e.angle.cos(), e.angle.sin());
    let geom = GradientGeom { start: centre, end: centre + dir * a, aspect: b / a, focal: None };
    let gp = GradientPaint {
        gradient: Gradient::new(GradientKind::Radial, stops),
        geom: Some(geom),
        angle: geom.angle_deg(),
        swatch: None,
        freeform: None,
    };
    let mut n = Node::path(d.alloc_id(), path, Appearance::basic(Paint::Gradient(Box::new(gp)), Paint::None, 0.0));
    n.name = Some(format!("Splat {}", e.index));
    Some(n)
}

/// Straight RGBA8 pixels as PNG.
fn png(img: &splinx_splat::Image) -> Result<Vec<u8>> {
    let buf = image::RgbaImage::from_raw(img.width, img.height, img.rgba.clone())
        .ok_or_else(|| EngineError::Other("splat render: bad pixel buffer".into()))?;
    let mut out = Vec::new();
    buf.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| EngineError::Other(format!("splat render: {e}")))?;
    Ok(out)
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    let started = web_time();
    let style = match str_param(p, "style") {
        None | Some("hybrid") => Style::Hybrid,
        Some("vector") => Style::Vector,
        Some("soft") => Style::Soft,
        Some("live") => Style::Live,
        Some(o) => return Err(bad(IMPORT, format!("style `{o}`: use live, vector, soft or hybrid"))),
    };
    let max_vector = match p.get("maxVector") {
        None | Some(Value::Null) => 2000,
        Some(v) => {
            v.as_u64().filter(|&n| n as usize <= MAX_VECTOR).ok_or_else(|| bad(IMPORT, format!("maxVector must be a whole number ≤ {MAX_VECTOR}")))?
                as usize
        }
    };
    // Over a soft render, fitted splats would only blur its detail: matching is for vector art.
    let matching = bool_or(p, "match", style == Style::Vector);
    let ppi = finite(p, "resolution", IMPORT)?.unwrap_or(144.0);
    if !(1.0..=2400.0).contains(&ppi) {
        return Err(bad(IMPORT, "resolution must be 1–2400 ppi"));
    }
    let at = point_param(p, "at");
    if p.get("at").is_some() && !at.is_some_and(|c| c.x.abs() <= MAX_COORD && c.y.abs() <= MAX_COORD) {
        return Err(bad(IMPORT, "at must be [x, y] on the canvas"));
    }
    let (width, height) = (finite(p, "width", IMPORT)?, finite(p, "height", IMPORT)?);
    for v in [width, height].into_iter().flatten() {
        if !(v > 0.0 && v <= MAX_COORD) {
            return Err(bad(IMPORT, "width and height must be positive pt"));
        }
    }
    // Default: the robust box (1st–99th percentile), padded by 10% of its size on every side.
    let crop = match p.get("crop") {
        None | Some(Value::Null) => Crop::Robust,
        Some(Value::String(k)) if k == "robust" => Crop::Robust,
        Some(Value::String(k)) if k == "none" => Crop::None,
        Some(c @ Value::Object(_)) => {
            let (lo, hi) = (vec3(c.get("min").unwrap_or(&Value::Null), "crop.min")?, vec3(c.get("max").unwrap_or(&Value::Null), "crop.max")?);
            Crop::Box(Bounds { min: lo.map(|v| v as f32), max: hi.map(|v| v as f32) })
        }
        Some(_) => return Err(bad(IMPORT, "crop: \"robust\", \"none\" or {min: [x,y,z], max: [x,y,z]}")),
    };
    // Where it lands: the artboard under `at`, else the first.
    let board = {
        let d = &s.doc()?.doc;
        at.and_then(|c| d.artboards.iter().find(|a| a.rect.contains(c)))
            .or(d.artboards.first())
            .map(|a| a.rect)
            .unwrap_or(Rect::new(0.0, 0.0, 612.0, 792.0))
    };
    let board_aspect = board.width() / board.height().max(1e-9);
    let (w, h) = match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, w / board_aspect),
        (None, Some(h)) => (h * board_aspect, h),
        (None, None) => (board.width(), board.height()),
    };
    if !(w >= 1.0 && h >= 1.0) {
        return Err(bad(IMPORT, "the picture must be at least 1 × 1 pt"));
    }

    // live, a scene already in the document named by its key (an animation places it again every frame): its file
    // isn't read again
    let known = p
        .get("key")
        .and_then(Value::as_str)
        .filter(|k| style == Style::Live && splinx_render::effects::has_splats(k))
        .filter(|k| s.doc().is_ok_and(|d| d.doc.images.contains_key(*k)))
        .map(str::to_string);
    let (mut scene, file) = match &known {
        Some(k) => ((*splinx_render::effects::splats_of(k).ok_or_else(|| bad(IMPORT, "the scene isn't loaded"))?).clone(), k.clone()),
        None => {
            let (scene, _, file) = load(p, IMPORT)?;
            (scene, file)
        }
    };
    let total = scene.len();
    if scene.is_empty() {
        return Err(bad(IMPORT, "the scene has no splats"));
    }
    let crop_box = match crop {
        Crop::None => None,
        Crop::Box(b) => Some(b),
        Crop::Robust => scene.robust_bounds(0.01, 0.99).map(|b| {
            let pad = b.size().map(|v| v * 0.1);
            Bounds { min: [0, 1, 2].map(|i| b.min[i] - pad[i]), max: [0, 1, 2].map(|i| b.max[i] + pad[i]) }
        }),
    };
    if let Some(b) = &crop_box {
        scene = scene.crop(b);
    }
    if scene.is_empty() {
        return Err(bad(IMPORT, "no splats inside the crop box"));
    }
    colour_param(p, &scene)?.apply(&mut scene).map_err(|e| bad(IMPORT, e.to_string()))?;
    let cam = camera_param(p, &scene, w / h)?;
    if style == Style::Live {
        return place_live(s, p, (board, at, w, h), (&cam, crop_box), (total, scene.len(), file, started));
    }

    // Vector splats: projected at 1 px per pt (scaled down for very large art).
    let vs = (MAX_VECTOR_VIEW / w.max(h)).min(1.0);
    let vw = (w * vs).round().max(1.0) as u32;
    let vh = (h * vs).round().max(1.0) as u32;
    let view = cam.view(vw, vh);
    let projected = project(&scene, &view);
    let visible = projected.len();
    if visible == 0 {
        return Err(bad(IMPORT, "nothing of the scene is in view (check the camera)"));
    }
    // The vector splats: the ones that contribute most to the picture (after occlusion).
    let ellipses = if style == Style::Soft {
        Vec::new()
    } else {
        let (picture, weights) = render_with_weights(&projected, &view, vw, vh, None).map_err(|e| bad(IMPORT, e.to_string()))?;
        let scores: Vec<f64> = weights.iter().map(|&x| x as f64).collect();
        let mut ellipses = vectorize_by(&projected, &scores, max_vector);
        // Matching: when only some splats are kept, fit their colours and opacities so that on
        // their own they look like the full picture (the few stand in for the many).
        if matching && ellipses.len() < projected.len() {
            // `project` keeps scene order: the indices are sorted.
            let mut kept: Vec<Projected> = ellipses
                .iter()
                .filter_map(|e| projected.binary_search_by_key(&e.index, |p| p.index).ok().and_then(|i| projected.get(i)).copied())
                .collect();
            kept.sort_unstable_by_key(|p| p.index);
            fit_to_picture(&mut kept, &view, &picture, 3).map_err(|e| bad(IMPORT, e.to_string()))?;
            for e in &mut ellipses {
                if let Ok(i) = kept.binary_search_by_key(&e.index, |p| p.index)
                    && let Some(p) = kept.get(i)
                {
                    e.colour = p.colour;
                    e.opacity = p.opacity;
                }
            }
        }
        ellipses
    };
    drop(projected);
    // The soft render.
    let soft = if style == Style::Vector {
        None
    } else {
        let k = (ppi / 72.0).min(MAX_SOFT_SIDE / w.max(h));
        let (pw, ph) = ((w * k).round().max(1.0) as u32, (h * k).round().max(1.0) as u32);
        let img = splinx_splat::render(&scene, &cam, pw, ph, None).map_err(|e| bad(IMPORT, e.to_string()))?;
        Some((png(&img)?, pw, ph))
    };

    let centre = at.unwrap_or_else(|| board.center());
    let origin = Point::new(centre.x - w / 2.0, centre.y - h / 2.0);
    let name = format!("Gaussian Splats {file}");
    let clip = bool_or(p, "clip", true);
    let image = soft.is_some();
    let parent = s.doc()?.insertion_parent();
    let n_vector = ellipses.len();
    let id = s.edit("Import Gaussian Splats", |d, sel| {
        let mut children: Vec<Arc<Node>> = Vec::new();
        if let Some((bytes, pw, ph)) = soft {
            let blob = ImageBlob::png(bytes);
            let key = blob.content_key();
            super::links::store_image(d, &key, blob, false);
            let im = ImageObject {
                key,
                width: pw,
                height: ph,
                xf: Affine::translate(origin.to_vec2()) * Affine::scale_non_uniform(w / pw as f64, h / ph as f64),
                link: None,
                placement: Default::default(),
            };
            let mut n = Node::new(d.alloc_id(), NodeKind::Image(im));
            n.name = Some("Soft render".into());
            children.push(Arc::new(n));
        }
        for e in &ellipses {
            if let Some(n) = splat_node(d, e, 1.0 / vs, origin.to_vec2()) {
                children.push(Arc::new(n));
            }
        }
        if children.is_empty() {
            return Err(bad(IMPORT, "nothing of the scene is in view (check the camera)"));
        }
        if clip {
            let frame = Rect::new(origin.x, origin.y, origin.x + w, origin.y + h);
            let mut c = Node::path(d.alloc_id(), shapes::rectangle(frame), Appearance::basic(Paint::None, Paint::None, 0.0));
            if let NodeKind::Path { clipping, .. } = &mut c.kind {
                *clipping = true;
            }
            children.insert(0, Arc::new(c));
        }
        let mut g = Node::new(d.alloc_id(), NodeKind::Group { children, clip });
        g.name = Some(name.clone());
        let id = d.insert(parent, usize::MAX, g)?;
        sel.set([id]);
        Ok(id)
    })?;
    Ok(json!({
        "ids": [id.0],
        "name": name,
        "splats": total,
        "visible": visible,
        "vector": n_vector,
        "image": image,
        "width": w,
        "height": h,
        "camera": camera_json(&cam),
        "ms": elapsed_ms(started),
    }))
}

/// `splats.import` with `style: "live"`: the scene's file kept in the document (a blob, its key in the effect) and a frame
/// on the artboard drawing it through the camera the import would have chosen ([`splinx_render::effects::THREE_D_SPLATS`]).
fn place_live(
    s: &mut Session,
    p: &Value,
    (board, at, w, h): (Rect, Option<Point>, f64, f64),
    (cam, crop): (&Camera, Option<Bounds>),
    (total, kept, file, started): (usize, usize, String, Option<Started>),
) -> Result<Value> {
    use splinx_render::effects as fx;
    // the file: already in the document (by its key), else read, kept as a blob and parsed
    let known = p.get("key").and_then(Value::as_str).filter(|k| fx::has_splats(k) && s.doc().is_ok_and(|d| d.doc.images.contains_key(*k)));
    let (key, blob) = match known {
        Some(k) => (k.to_string(), None),
        None => {
            let src = fileio::source(p, IMPORT)?;
            // the blob's kind is the format the file is in (PLY, .splat, .spz, .sog)
            let layout = splinx_splat::detect(src.name, &src.bytes).ok_or_else(|| bad(IMPORT, format!("{file}: not a Gaussian splat file")))?;
            let mime = format!("splats/{}", layout.id());
            let bytes: Vec<u8> = src.bytes.to_vec();
            let key = format!("splats-{}", splinx_doc::links::hash_bytes(&bytes));
            fx::register_splats(&key, &mime, &bytes).map_err(|e| bad(IMPORT, format!("{file}: {e}")))?;
            (key, Some(ImageBlob::new(&mime, bytes)))
        }
    };
    let mut view = json!({"rotateX": cam.elevation, "rotateY": cam.azimuth, "distance": cam.distance, "target": cam.target, "fov": cam.fov_y});
    // a distance or target given to the import is part of the captured view: Reset to Captured View keeps it
    // instead of fitting again
    let given = p.get("camera").filter(|c| c.is_object());
    let keep: Vec<&str> = ["distance", "target"].into_iter().filter(|k| given.and_then(|c| c.get(*k)).is_some_and(|v| !v.is_null())).collect();
    if !keep.is_empty() {
        view["keep"] = json!(keep);
    }
    let mut params = json!({
        "key": key,
        "rotateX": cam.elevation,
        "rotateY": cam.azimuth,
        "distance": cam.distance,
        "target": cam.target,
        "fov": cam.fov_y,
        "up": cam.up,
        "orthographic": cam.orthographic,
        "captureView": view,
    });
    if let Some(b) = crop {
        // the box it was cropped to, kept for the 3D panel's crop controls
        params["crop"] = json!({"min": b.min, "max": b.max});
        params["captureCrop"] = params["crop"].clone();
    }
    let centre = at.unwrap_or_else(|| board.center());
    let frame = Rect::new(centre.x - w / 2.0, centre.y - h / 2.0, centre.x + w / 2.0, centre.y + h / 2.0);
    let name = format!("Gaussian Splats {file}");
    let parent = s.doc()?.insertion_parent();
    let id = s.edit("Place Gaussian Splats", |d, sel| {
        if let Some(b) = &blob {
            d.images.entry(key.clone()).or_insert_with(|| b.clone());
        }
        let mut n = Node::path(d.alloc_id(), shapes::rectangle(frame), Appearance::basic(Paint::None, Paint::None, 0.0));
        n.appearance.effects.push(splinx_doc::Effect { id: fx::THREE_D_SPLATS.to_string(), params: params.clone(), visible: true });
        n.name = Some(name.clone());
        let id = d.insert(parent, usize::MAX, n)?;
        sel.set([id]);
        Ok(id)
    })?;
    Ok(json!({
        "ids": [id.0],
        "name": name,
        "splats": total,
        "visible": kept,
        "live": true,
        "key": key,
        "width": w,
        "height": h,
        "camera": camera_json(cam),
        "ms": elapsed_ms(started),
    }))
}

/// When a placement began (timed on the desktop; the web has no `Instant`).
#[cfg(not(target_arch = "wasm32"))]
type Started = std::time::Instant;
#[cfg(target_arch = "wasm32")]
type Started = ();

#[cfg(not(target_arch = "wasm32"))]
fn web_time() -> Option<Started> {
    Some(std::time::Instant::now())
}
#[cfg(target_arch = "wasm32")]
fn web_time() -> Option<Started> {
    None
}
#[cfg(not(target_arch = "wasm32"))]
fn elapsed_ms(t: Option<Started>) -> Option<u64> {
    t.map(|t| t.elapsed().as_millis() as u64)
}
#[cfg(target_arch = "wasm32")]
fn elapsed_ms(_: Option<Started>) -> Option<u64> {
    None
}
