//! Members imported from a 3D scene file (glTF, `threeD.importScene`): their placement, their textures and the
//! scene camera's pinned eye distance.
//!
//! - **Anchored models.** A `threeD.model` with `unit` (points per file unit) isn't fitted to its frame: its mesh keeps
//!   the file's size and place, its local origin at the centre of its frame, so moving the frame (keys X, Y) and its
//!   depth (Z) move it. `axes` maps the file's axes onto the scene's ([`splinx_three::gltf::space::Axes`]), `turnX`,
//!   `turnY`, `turnZ` (degrees, R = Rz·Ry·Rx about the scene's axes) and `scaleX/Y/Z` turn and scale it about its
//!   origin (`shearXY`, `shearXZ`, `shearYZ` fill in the rest of a symmetric stretch, for a transform that shears),
//!   `open` draws both sides of a surface that doesn't close.
//! - **Textures.** `texture: {image, width, height, wrap: [s, t]}` names an image in the document's blobs laid on the
//!   surface through the model's texture coordinates ([`splinx_three::UV_SPAN`] points per image). Vector drawings
//!   lay the image over each visible face (one affine map per triangle), multiplied onto the lit faces; the ray tracer
//!   samples it ([`register_texture`]). `shade` (same shape) replaces it in vector drawings: the texture darkened by
//!   the material's occlusion map.
//! - **Material maps.** `normalMap` (with `scale`), `occlusionMap` (with `strength`), `metalRoughMap` and
//!   `emissiveMap` (with their factors and means), each an image as above plus an optional `transform` (the affine
//!   map from the mesh's texture coordinates to the map's), are read by the ray tracer per texel
//!   ([`splinx_three::trace::SurfaceMaps`]).
//! - **Eye distance.** A scene's `eyeDistance` (points) puts its perspective eye that far from the target, whatever
//!   the scene's size: an imported camera's view, exactly.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;
use splinx_doc::color::BlendMode;
use splinx_doc::{ImageObject, Node, NodeKind};
use splinx_geom::{PathData, Point, SubPath};
use splinx_three::gltf::Wrap;
use splinx_three::gltf::space::{Axes, turn_matrix};
use splinx_three::{DrawnFace, Mesh, UV_SPAN};

use super::num;

/// How an anchored model member is placed (see the module's docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Anchor {
    pub unit: f64,
    pub axes: Axes,
    pub turn: [f64; 3],
    pub scale: [f64; 3],
    /// The stretch's off-diagonal parts (`shearXY`, `shearXZ`, `shearYZ`): a member whose file transform shears.
    pub shear: [f64; 3],
    pub open: bool,
}

/// The anchor a model effect's parameters set, if it has `unit`.
pub(super) fn anchor_of(p: &Value) -> Option<Anchor> {
    let unit = p.get("unit").and_then(Value::as_f64).filter(|u| u.is_finite() && *u > 0.0)?;
    let axes = p.get("axes").and_then(Value::as_str).and_then(Axes::parse).unwrap_or_default();
    let s = |k: &str| {
        let v = num(p, k, 1.0);
        if v.abs() < 1e-6 { 1e-6 } else { v.clamp(-1e4, 1e4) }
    };
    Some(Anchor {
        unit: unit.min(1e7),
        axes,
        turn: [num(p, "turnX", 0.0), num(p, "turnY", 0.0), num(p, "turnZ", 0.0)],
        scale: [s("scaleX"), s("scaleY"), s("scaleZ")],
        shear: ["shearXY", "shearXZ", "shearYZ"].map(|k| num(p, k, 0.0).clamp(-1e4, 1e4)),
        open: p.get("open").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// Is this model effect's member anchored (it keeps its own height in a stage scene instead of standing on the floor)?
pub(super) fn is_anchored(p: &Value) -> bool {
    anchor_of(p).is_some()
}

/// The anchored mesh `local` (built at the file's place, about its origin) stretched, turned and moved to `origin`:
/// p ↦ origin + R·U·p, R the turn, U the symmetric stretch (the scale on its diagonal, the shear off it).
pub(super) fn place(mut local: Mesh, a: &Anchor, origin: [f64; 3]) -> Mesh {
    let r = turn_matrix(a.turn);
    let ([sx, sy, sz], [xy, xz, yz]) = (a.scale, a.shear);
    let u = [[sx, xy, xz], [xy, sy, yz], [xz, yz, sz]];
    let m = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| r[i][k] * u[k][j]).sum::<f64>()));
    local.transform(m, origin);
    local.closed = !a.open;
    local
}

/// A scene's projection size that puts its perspective eye `eyeDistance` points from the target (the projector puts
/// it at size / 2 · (1 / tan(fov / 2) + 1)); `size` itself without the parameter or without perspective.
pub fn eye_size(p: &Value, size: f64) -> f64 {
    let d = num(p, "eyeDistance", 0.0);
    let fov = num(p, "perspective", 0.0).clamp(0.0, 160.0);
    if d > 0.0 && fov > 0.0 {
        let t = (fov.to_radians() / 2.0).tan();
        if t > 1e-9 {
            return (2.0 * d / (1.0 / t + 1.0)).max(1e-6);
        }
    }
    size
}

/// A member's texture: the image's key and size, how it repeats, and (a map laid with a texture transform of its
/// own) the affine map from the mesh's texture coordinates to the image's.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tex {
    pub key: String,
    pub width: u32,
    pub height: u32,
    pub wrap: [Wrap; 2],
    pub transform: Option<[f64; 6]>,
    /// Its mean colour over the surface (sRGB 0–1), when the importer recorded it.
    pub mean: Option<[f64; 3]>,
}

/// The base colour texture a member lays on its surface (`texture`).
pub(super) fn texture_of(p: &Value) -> Option<Tex> {
    image_param(p, "texture")
}

/// The image vector drawings multiply onto a member's faces: `shade` (its base colour texture darkened by its occlusion
/// map, made at import), else its base colour texture.
pub(super) fn shade_of(p: &Value) -> Option<Tex> {
    image_param(p, "shade").or_else(|| texture_of(p))
}

/// The texture under `key` in a model effect's parameters: `{image, width, height, wrap?: [s, t], transform?: [a, b,
/// c, d, e, f]}`.
fn image_param(p: &Value, key: &str) -> Option<Tex> {
    let t = p.get(key).filter(|t| t.is_object())?;
    let key = t.get("image").and_then(Value::as_str).filter(|k| !k.is_empty())?.to_string();
    let dim = |k: &str| t.get(k).and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()).filter(|v| (1..=1 << 15).contains(v));
    let wrap = |i: usize| match t.get("wrap").and_then(|w| w.get(i)).and_then(Value::as_str) {
        Some("clamp") => Wrap::Clamp,
        Some("mirror") => Wrap::Mirror,
        _ => Wrap::Repeat,
    };
    let transform = t.get("transform").and_then(Value::as_array).filter(|a| a.len() == 6).and_then(|a| {
        let m: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite()).collect();
        <[f64; 6]>::try_from(m).ok()
    });
    let mean = t.get("mean").and_then(Value::as_array).filter(|a| a.len() == 3).and_then(|a| {
        let m: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0)).collect();
        <[f64; 3]>::try_from(m).ok()
    });
    Some(Tex { key, width: dim("width")?, height: dim("height")?, wrap: [wrap(0), wrap(1)], transform, mean })
}

/// At most this many copies of a repeating texture are laid on one face.
const MAX_TILES: i64 = 16;
/// How far (points) a piece reaches past each edge it shares with another drawn face of the member, so that where a
/// later piece's smooth edge only partly covers a pixel, the piece under it already covers that pixel in full: no
/// hairline between them. Edges no other drawn face shares (the silhouette) don't reach, so nothing spills past it.
const REACH: f64 = 1.0;

/// Triangle `t` with each edge `i` (from `t[i]` to `t[i + 1]`) moved outwards by `reach[i]`, its corners bevelled:
/// nothing reaches farther than its reach from the triangle (a mitre on a thin triangle would shoot far past it).
fn bevelled_out(t: [Point; 3], reach: [f64; 3]) -> Vec<Point> {
    let side = if (t[1] - t[0]).cross(t[2] - t[0]) >= 0.0 { 1.0 } else { -1.0 };
    let normal = |i: usize| {
        let d = t[(i + 1) % 3] - t[i];
        kurbo::Vec2::new(d.y, -d.x) * (side / d.hypot().max(1e-12))
    };
    let mut out: Vec<Point> = Vec::with_capacity(6);
    for v in 0..3 {
        let a = (v + 2) % 3;
        for p in [if reach[a] > 0.0 { t[v] + normal(a) * reach[a] } else { t[v] }, if reach[v] > 0.0 { t[v] + normal(v) * reach[v] } else { t[v] }] {
            if out.last().is_none_or(|q| q.distance(p) > 1e-9) {
                out.push(p);
            }
        }
    }
    out
}

fn affine_between(s: [Point; 3], d: [Point; 3]) -> Option<kurbo::Affine> {
    let basis = |p: [Point; 3]| kurbo::Affine::new([p[1].x - p[0].x, p[1].y - p[0].y, p[2].x - p[0].x, p[2].y - p[0].y, p[0].x, p[0].y]);
    let bs = basis(s);
    if bs.determinant().abs() < 1e-12 {
        return None;
    }
    let a = basis(d) * bs.inverse();
    a.is_finite().then_some(a)
}

/// The texture over drawn `faces` of `mesh` (back to front): each triangle's piece of the image under the affine map
/// its corners take from texture space to the page, in one group multiplied onto the lit faces below. A piece reaches
/// [`REACH`] past the edges it shares with other drawn faces, so neighbours overlap where they meet and leave no
/// seam (the group multiplies once). `None` without a visible face.
pub(super) fn texture_layer(n: &Node, mesh: &Mesh, faces: &[DrawnFace], tex: &Tex) -> Option<Arc<Node>> {
    let (w, h) = (f64::from(tex.width), f64::from(tex.height));
    // the drawn triangles' edges on the page, by their corners (a corner shared by two faces is drawn at exactly the
    // same point), and how many triangles have each
    let corner = |q: &[f64; 2]| q.map(|v| (if v == 0.0 { 0.0 } else { v }).to_bits());
    let edge = |a: &[f64; 2], b: &[f64; 2]| {
        let (a, b) = (corner(a), corner(b));
        if a <= b { (a, b) } else { (b, a) }
    };
    let mut shared: HashMap<([u64; 2], [u64; 2]), u32> = HashMap::with_capacity(faces.len() * 3);
    for f in faces {
        if let Some(c) = f.contours.first().filter(|c| c.len() == 3 && f.face.is_some()) {
            for k in 0..3 {
                *shared.entry(edge(&c[k], &c[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
    }
    let mut pieces = vec![];
    for f in faces {
        let (Some(fi), Some(page)) = (f.face, f.contours.first()) else { continue };
        let Some(face) = mesh.faces.get(fi) else { continue };
        let Some(uv) = face.uv.first() else { continue };
        if page.len() != 3 || uv.len() != 3 {
            continue;
        }
        let pt = |q: &[f64; 2]| Point::new(q[0], q[1]);
        let dst = [pt(&page[0]), pt(&page[1]), pt(&page[2])];
        // texture space in image units (0–1 across the image)
        let src = [0, 1, 2].map(|k| Point::new(uv[k][0] / UV_SPAN, uv[k][1] / UV_SPAN));
        let Some(to_page) = affine_between(src, dst) else { continue };
        // the triangle, its shared edges moved out, as the clip: by [`REACH`], but never by more than one texel of the
        // image (past its edge the piece shows its own map carried on, which is the neighbour's only where the
        // surface's texture coordinates run on evenly)
        let inv = to_page.inverse();
        let reach = [0, 1, 2].map(|k| {
            if !shared.get(&edge(&page[k], &page[(k + 1) % 3])).is_some_and(|n| *n > 1) {
                return 0.0;
            }
            let d = dst[(k + 1) % 3] - dst[k];
            let normal = kurbo::Vec2::new(d.y, -d.x) / d.hypot().max(1e-12);
            let c = inv.as_coeffs();
            let (du, dv) = (c[0] * normal.x + c[2] * normal.y, c[1] * normal.x + c[3] * normal.y);
            let texels = (du * w).hypot(dv * h);
            if texels > 1e-12 { REACH.min(1.0 / texels) } else { REACH }
        });
        let tri = bevelled_out(dst, reach);
        let mut clip = Node::path(n.id, PathData::single(SubPath::polyline(&tri, true)), Default::default());
        if let NodeKind::Path { clipping, .. } = &mut clip.kind {
            *clipping = true;
        }
        let mut children = vec![Arc::new(clip)];
        // the copies of the image the triangle reaches (one where the texture is clamped)
        let range = |k: usize| {
            let lo = src.iter().map(|p| if k == 0 { p.x } else { p.y }).fold(f64::INFINITY, f64::min);
            let hi = src.iter().map(|p| if k == 0 { p.x } else { p.y }).fold(f64::NEG_INFINITY, f64::max);
            if tex.wrap[k] == Wrap::Clamp || !lo.is_finite() || !hi.is_finite() {
                (0, 0)
            } else {
                (lo.floor() as i64, (hi.ceil() as i64 - 1).max(lo.floor() as i64))
            }
        };
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        if (x1 - x0 + 1) * (y1 - y0 + 1) > MAX_TILES {
            continue;
        }
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                // pixel (x, y) of copy (tx, ty) sits at texture point (tx + x / w, ty + y / h); a mirrored copy runs
                // the other way on odd copies
                let flip = |t: i64, k: usize| tex.wrap[k] == Wrap::Mirror && t.rem_euclid(2) == 1;
                let (sx, ox) = if flip(tx, 0) { (-1.0 / w, (tx + 1) as f64) } else { (1.0 / w, tx as f64) };
                let (sy, oy) = if flip(ty, 1) { (-1.0 / h, (ty + 1) as f64) } else { (1.0 / h, ty as f64) };
                let to_tex = kurbo::Affine::new([sx, 0.0, 0.0, sy, ox, oy]);
                let im = ImageObject {
                    key: tex.key.clone(),
                    width: tex.width,
                    height: tex.height,
                    xf: to_page * to_tex,
                    link: None,
                    placement: Default::default(),
                };
                children.push(Arc::new(Node::new(n.id, NodeKind::Image(im))));
            }
        }
        let mut g = Node::group(n.id, children);
        if let NodeKind::Group { clip, .. } = &mut g.kind {
            *clip = true;
        }
        pieces.push(Arc::new(g));
    }
    if pieces.is_empty() {
        return None;
    }
    // clipped by the drawn faces together (each triangle turned the same way round, filled non-zero: one smooth edge
    // round the whole member, none between its faces), so a piece reaching past a shared edge never shows past the
    // member's outline
    let outline: Vec<SubPath> = faces
        .iter()
        .filter_map(|f| f.contours.first().filter(|c| c.len() == 3 && f.face.is_some()))
        .map(|c| {
            let mut q: Vec<Point> = c.iter().map(|p| Point::new(p[0], p[1])).collect();
            if (q[1] - q[0]).cross(q[2] - q[0]) < 0.0 {
                q.swap(1, 2);
            }
            SubPath::polyline(&q, true)
        })
        .collect();
    let mut clip = Node::path(n.id, PathData::new(outline), Default::default());
    if let NodeKind::Path { clipping, .. } = &mut clip.kind {
        *clipping = true;
    }
    // under the pieces, the outline in the texture's mean colour: where pieces still meet with a hairline of partial
    // coverage, the mean shows through instead of the untextured face
    let under = tex.mean.or_else(|| registered_mean(&tex.key)).map(|m| {
        let fill = splinx_doc::color::Paint::solid(splinx_doc::color::Color::rgb(m[0] as f32, m[1] as f32, m[2] as f32));
        let mut u = clip.clone();
        if let NodeKind::Path { clipping, .. } = &mut u.kind {
            *clipping = false;
        }
        u.appearance = splinx_doc::Appearance::basic(fill, splinx_doc::color::Paint::None, 0.0);
        Arc::new(u)
    });
    pieces.insert(0, Arc::new(clip));
    if let Some(u) = under {
        pieces.insert(1, u);
    }
    let mut clipped = Node::group(n.id, pieces);
    if let NodeKind::Group { clip, .. } = &mut clipped.kind {
        *clip = true;
    }
    let mut layer = Node::group(n.id, vec![Arc::new(clipped)]);
    layer.blend = BlendMode::Multiply;
    layer.isolate = true;
    Some(Arc::new(layer))
}

/// Decoded textures by their blob's key, for the ray tracer: the engine decodes a document's texture blobs and
/// registers them ([`register_texture`]). A decoded texture: width, height, RGBA texels as stored (a colour image is
/// made linear as it is sampled; a normal, occlusion or metallic-roughness map is data).
type Texels = (usize, usize, Arc<Vec<[u8; 4]>>);

fn textures() -> &'static Mutex<HashMap<String, Texels>> {
    static T: OnceLock<Mutex<HashMap<String, Texels>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The largest texture kept for ray tracing (texels).
const MAX_TEXELS: usize = 1 << 24;

/// Make the decoded image `rgba` (8-bit sRGB RGBA, rows top to bottom) known under `key`, for ray-traced surfaces.
pub fn register_texture(key: &str, width: usize, height: usize, rgba: &[u8]) -> Result<(), String> {
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_TEXELS || rgba.len() < width * height * 4 {
        return Err(format!("texture {key}: {width} × {height} isn't an image Splinx keeps"));
    }
    let texels: Vec<[u8; 4]> = rgba.as_chunks::<4>().0.iter().take(width * height).copied().collect();
    if let Ok(mut t) = textures().lock() {
        t.insert(key.to_string(), (width, height, Arc::new(texels)));
    }
    Ok(())
}

/// The mean colour (sRGB 0–1, averaged in linear light) of the registered texture `key`, worked out once.
fn registered_mean(key: &str) -> Option<[f64; 3]> {
    static MEANS: OnceLock<Mutex<HashMap<String, [f64; 3]>>> = OnceLock::new();
    let means = MEANS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(m) = means.lock().ok()?.get(key) {
        return Some(*m);
    }
    let (_, _, texels) = textures().lock().ok()?.get(key).cloned()?;
    if texels.is_empty() {
        return None;
    }
    let lut: Vec<f64> = (0..256).map(|v| splinx_three::gltf::space::linear_of(f64::from(v as u8) / 255.0)).collect();
    let mut sum = [0.0; 3];
    for p in texels.iter() {
        for k in 0..3 {
            sum[k] += lut.get(usize::from(p[k])).copied().unwrap_or(0.0);
        }
    }
    let m = sum.map(|v| splinx_three::gltf::space::srgb(v / texels.len() as f64));
    if let Ok(mut t) = means.lock() {
        t.insert(key.to_string(), m);
    }
    Some(m)
}

/// Is a texture known under `key`?
pub fn has_texture(key: &str) -> bool {
    textures().lock().is_ok_and(|t| t.contains_key(key))
}

/// The surface image a member's texture makes for the ray tracer, if its image is registered.
pub(super) fn surface_image(p: &Value) -> Option<splinx_three::trace::SurfaceImage> {
    registered(&texture_of(p)?, true)
}

/// The registered image of `tex` for the ray tracer: a colour image (`srgb`) or data.
fn registered(tex: &Tex, srgb: bool) -> Option<splinx_three::trace::SurfaceImage> {
    let (width, height, texels) = textures().lock().ok()?.get(&tex.key).cloned()?;
    Some(splinx_three::trace::SurfaceImage { width, height, texels, srgb, span: UV_SPAN, wrap: tex.wrap, transform: tex.transform })
}

/// A member's material maps beyond its base colour for the ray tracer: `normalMap` (`scale`), `occlusionMap`
/// (`strength`), `metalRoughMap` (`metallic`, `roughness`: the factors; `mean`: the map's mean metalness and
/// roughness over the surface), `emissiveMap` (`mean`: its mean colour over the surface, linear), each `{image,
/// width, height, wrap, transform?}`; `None` without any registered one.
pub(super) fn surface_maps(p: &Value) -> Option<Arc<splinx_three::trace::SurfaceMaps>> {
    let factor = |key: &str, k: &str, lo: f64, hi: f64| {
        p.get(key).and_then(|t| t.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(lo, hi))
    };
    let maps = splinx_three::trace::SurfaceMaps {
        normal: image_param(p, "normalMap").and_then(|t| registered(&t, false)),
        normal_scale: factor("normalMap", "scale", -10.0, 10.0),
        occlusion: image_param(p, "occlusionMap").and_then(|t| registered(&t, false)),
        occlusion_strength: factor("occlusionMap", "strength", 0.0, 1.0),
        metal_rough: image_param(p, "metalRoughMap").and_then(|t| registered(&t, false)),
        metallic: factor("metalRoughMap", "metallic", 0.0, 1.0),
        roughness: factor("metalRoughMap", "roughness", 0.0, 1.0),
        roughness_mean: p.pointer("/metalRoughMap/mean/1").and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(0.0, 1.0)),
        emissive: image_param(p, "emissiveMap").and_then(|t| registered(&t, true)),
        emissive_mean: [0, 1, 2]
            .map(|k| p.pointer(&format!("/emissiveMap/mean/{k}")).and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(1.0, |v| v.max(0.0))),
    };
    maps.any().then(|| Arc::new(maps))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;
    use splinx_doc::{Appearance, Effect, NodeId};
    use splinx_geom::Rect;
    use splinx_three::gltf::bake;

    use super::super::{MODEL, SCENE, build, is_stage, register_model, scene_members, three_d_art};
    use super::*;

    /// A unit cube about the origin (glTF: counter-clockwise from outside), stored as the importer stores a primitive,
    /// with texture coordinates on its +Z face.
    fn cube_key() -> String {
        let p: Vec<[f64; 3]> =
            (0..8).map(|i| [if i & 1 == 0 { -0.5 } else { 0.5 }, if i & 2 == 0 { -0.5 } else { 0.5 }, if i & 4 == 0 { -0.5 } else { 0.5 }]).collect();
        // faces as quads (outward, counter-clockwise), split into triangles
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let tris: Vec<[usize; 3]> = quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
        let uvs: Vec<[f64; 2]> = p.iter().map(|q| [q[0] + 0.5, 0.5 - q[1]]).collect();
        let key = "model-test-anchored-cube".to_string();
        register_model(&key, &bake::ply(&p, &tris, Some(&uvs), None)).unwrap();
        key
    }

    fn member(id: u64, params: Value) -> Node {
        let frame = splinx_geom::shapes::rectangle(Rect::new(190.0, 290.0, 210.0, 310.0));
        let mut n = Node::path(NodeId(id), frame, Appearance::default());
        n.appearance.effects.push(Effect { id: MODEL.into(), params, visible: true });
        n
    }

    fn points(m: &Mesh) -> Vec<[f64; 3]> {
        m.faces.iter().flat_map(|f| f.contours.iter().flatten().copied()).collect()
    }

    /// An anchored member keeps the file's size (unit points per metre) about its frame's centre, its up the stage's
    /// up, turned about the scene's z and scaled; its normals point out.
    #[test]
    fn an_anchored_model_keeps_its_size_place_and_turn() {
        let key = cube_key();
        let n = member(2, json!({"key": key, "unit": 100.0, "axes": "stage", "turnZ": 90.0, "scaleX": 2.0, "smooth": false}));
        let b = build(&n, &n.appearance.effects[0], false);
        let pts = points(&b.mesh);
        let lo = (0..3).map(|k| pts.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min)).collect::<Vec<_>>();
        let hi = (0..3).map(|k| pts.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max)).collect::<Vec<_>>();
        // x scaled ×2 (100 wide → 200), then turned 90° about z: it runs along y; centred at (200, 300), z −50…50
        for (got, want) in lo.iter().zip([150.0, 200.0, -50.0]) {
            assert!((got - want).abs() < 1e-6, "lo {lo:?}");
        }
        for (got, want) in hi.iter().zip([250.0, 400.0, 50.0]) {
            assert!((got - want).abs() < 1e-6, "hi {hi:?}");
        }
        let c = [200.0, 300.0, 0.0];
        for f in &b.mesh.faces {
            let q = f.contours[0].iter().fold([0.0; 3], |a, p| [a[0] + p[0] / 3.0, a[1] + p[1] / 3.0, a[2] + p[2] / 3.0]);
            let out = (q[0] - c[0]) * f.normal[0] + (q[1] - c[1]) * f.normal[1] + (q[2] - c[2]) * f.normal[2];
            assert!(out > 0.0, "normal {:?} at {q:?} points in", f.normal);
        }
        assert!(b.mesh.closed);
        let open = member(3, json!({"key": key, "unit": 100.0, "open": true}));
        assert!(!build(&open, &open.appearance.effects[0], false).mesh.closed);
    }

    /// A hardback as the still life exports it (boards overhanging a page block, cut into faces of different sizes,
    /// open), with a brass band inside its box: the book's faces keep the order they are painted in alone, the band
    /// drawn after them. Cut in two by the faces' depth instead, a far board's faces went under the page block's in
    /// steps.
    #[test]
    fn a_book_with_a_band_inside_keeps_its_face_order() {
        // boxes (metres, y up) cut into n × n quads per kept side, wound outwards
        let mut p: Vec<[f64; 3]> = vec![];
        let mut tris: Vec<[usize; 3]> = vec![];
        let mut slab = |lo: [f64; 3], hi: [f64; 3], n: usize, keep: &dyn Fn(usize, f64) -> bool| {
            for axis in 0..3 {
                for side in [-1.0, 1.0] {
                    if !keep(axis, side) {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let corner = |i: usize, j: usize| {
                        let mut q = [0.0; 3];
                        q[axis] = if side < 0.0 { lo[axis] } else { hi[axis] };
                        q[u] = lo[u] + (hi[u] - lo[u]) * i as f64 / n as f64;
                        q[v] = lo[v] + (hi[v] - lo[v]) * j as f64 / n as f64;
                        q
                    };
                    for i in 0..n {
                        for j in 0..n {
                            let base = p.len();
                            p.extend([corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)]);
                            // (u, v, axis) is right-handed: the quad runs counter-clockwise seen from +axis
                            let quad = if side > 0.0 { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                            tris.push([base + quad[0], base + quad[1], base + quad[2]]);
                            tris.push([base + quad[0], base + quad[2], base + quad[3]]);
                        }
                    }
                }
            }
        };
        let (w, h, d, t, over) = (2.5, 0.42, 1.8, 0.03, 0.03);
        let board = |axis: usize, side: f64| !(axis == 1 && side < 0.0);
        slab([-w / 2.0, -h / 2.0, -d / 2.0], [w / 2.0, -h / 2.0 + t, d / 2.0], 6, &board);
        slab([-w / 2.0, h / 2.0 - t, -d / 2.0], [w / 2.0, h / 2.0, d / 2.0], 6, &board);
        slab([-w / 2.0 + over, -h / 2.0 + t, -d / 2.0 + over], [w / 2.0 - over, h / 2.0 - t, d / 2.0 - over], 10, &|axis, _| axis != 1);
        let key = "model-test-open-book".to_string();
        register_model(&key, &bake::ply(&p, &tris, None, None)).unwrap();
        let cube = cube_key();
        let order = |with_band: bool| {
            let mut kids = vec![Arc::new(member(2, json!({"key": key, "unit": 100.0, "open": true, "smooth": false})))];
            if with_band {
                kids.push(Arc::new(member(3, json!({"key": cube, "unit": 100.0, "scaleX": 0.1, "scaleY": 0.1, "scaleZ": 0.1}))));
            }
            let mut g = Node::group(NodeId(1), kids);
            let params = json!({"stage": true, "rotateX": 70, "rotateZ": -6, "perspective": 33, "shadows": false});
            g.appearance.effects.push(Effect { id: SCENE.into(), params, visible: true });
            let art = three_d_art(&g).unwrap();
            // the book's faces in paint order, each by its outline
            let mut faces = vec![];
            art.walk(&mut |c: &Node| {
                if c.id.0 == 2 && c.children().is_none() && c.appearance.fill().is_some() {
                    faces.push(format!("{:?}", c.geometric_bounds().map(|r| [r.x0, r.y0, r.x1, r.y1].map(|v| (v * 100.0).round()))));
                }
            });
            faces
        };
        let (alone, banded) = (order(false), order(true));
        assert!(alone.len() > 500, "the book's faces are drawn: {}", alone.len());
        assert_eq!(alone, banded, "the band inside changes the order of the book's faces");
        // a smaller book lying on it, turned: drawn after all of the lower book, band or not (cut into a back and a
        // front half about its band, the lower book's front half came over the upper book)
        let upper_key = "model-test-open-book-upper".to_string();
        let (c, s) = (0.25f64.cos(), 0.25f64.sin());
        let up: Vec<[f64; 3]> = p.iter().map(|q| [0.8 * (c * q[0] + s * q[2]), 0.8 * q[1] + 0.38, 0.8 * (-s * q[0] + c * q[2])]).collect();
        register_model(&upper_key, &bake::ply(&up, &tris, None, None)).unwrap();
        for with_band in [false, true] {
            let mut kids = vec![Arc::new(member(2, json!({"key": key, "unit": 100.0, "open": true, "smooth": false})))];
            if with_band {
                kids.push(Arc::new(member(3, json!({"key": cube, "unit": 100.0, "scaleX": 0.1, "scaleY": 0.1, "scaleZ": 0.1}))));
            }
            kids.push(Arc::new(member(4, json!({"key": upper_key, "unit": 100.0, "open": true, "smooth": false}))));
            let mut g = Node::group(NodeId(1), kids);
            let params = json!({"stage": true, "rotateX": 70, "rotateZ": -6, "perspective": 33, "shadows": false});
            g.appearance.effects.push(Effect { id: SCENE.into(), params, visible: true });
            let art = three_d_art(&g).unwrap();
            let mut ids = vec![];
            art.walk(&mut |c: &Node| {
                if c.children().is_none() && c.appearance.fill().is_some() {
                    ids.push(c.id.0);
                }
            });
            let last_lower = ids.iter().rposition(|i| *i == 2).unwrap();
            let first_upper = ids.iter().position(|i| *i == 4).unwrap();
            let mut runs: Vec<(u64, usize)> = vec![];
            for i in &ids {
                match runs.last_mut() {
                    Some((j, n)) if j == i => *n += 1,
                    _ => runs.push((*i, 1)),
                }
            }
            assert!(last_lower < first_upper, "band {with_band}: the lower book, then the upper one: {runs:?}");
        }
    }

    /// On a stage, solids stand on the floor; an imported member keeps the file's height instead.
    #[test]
    fn an_anchored_member_is_not_lifted_onto_the_stage_floor() {
        let key = cube_key();
        let mut g = Node::group(NodeId(1), vec![Arc::new(member(2, json!({"key": key, "unit": 100.0, "smooth": false})))]);
        g.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"stage": true}), visible: true });
        assert!(is_stage(&g.appearance.effects[0].params));
        let members = scene_members(&g, false);
        let super::super::Member::Solid(_, b) = &members[0] else { panic!("a solid") };
        assert!((b.rest.0[2] + 50.0).abs() < 1e-6, "its bottom stays at −50: {:?}", b.rest);
    }

    /// A ray-traced scene goes through the scene's lens as the vector drawing does: twice the zoom, twice the size on
    /// the page, the target shown at the view point.
    #[test]
    fn a_traced_scene_follows_the_camera_lens() {
        let key = cube_key();
        let job = |extra: Value| {
            let mut params = json!({"stage": true, "render": "raytraced", "rotateX": 50, "rotateY": 0, "rotateZ": 20});
            for (k, v) in extra.as_object().unwrap() {
                params[k] = v.clone();
            }
            let mut g = Node::group(NodeId(1), vec![Arc::new(member(2, json!({"key": key, "unit": 100.0})))]);
            g.appearance.effects.push(Effect { id: SCENE.into(), params, visible: true });
            super::super::ray_job(&g).unwrap()
        };
        let plain = job(json!({}));
        let zoomed = job(json!({"zoom": 200, "targetX": 200, "targetY": 300, "targetZ": 0, "viewX": 500, "viewY": 100}));
        let (a, b) = (plain.bounds, zoomed.bounds);
        assert!((b.width() / a.width() - 2.0).abs() < 0.02, "{a:?} {b:?}");
        // the cube's centre (the target) is drawn at the view point
        assert!(((b.x0 + b.x1) / 2.0 - 500.0).abs() < 0.05 * b.width(), "{b:?}");
    }

    #[test]
    fn eye_distance_pins_the_perspective_eye() {
        let p = json!({"perspective": 40.0, "eyeDistance": 900.0});
        let s = eye_size(&p, 123.0);
        let t = (20f64).to_radians().tan();
        assert!((s / 2.0 * (1.0 / t + 1.0) - 900.0).abs() < 1e-9);
        assert_eq!(eye_size(&json!({"eyeDistance": 900.0}), 123.0), 123.0, "orthographic: no eye");
        assert_eq!(eye_size(&json!({"perspective": 40.0}), 123.0), 123.0);
    }

    /// A textured member's faces carry the image: each visible triangle's piece maps its corners' texture points to
    /// where the corners are drawn, all in one group multiplied onto the lit faces.
    #[test]
    fn a_texture_is_laid_over_the_drawn_faces() {
        let key = cube_key();
        let n = member(2, json!({"key": key, "unit": 100.0, "smooth": false, "texture": {"image": "texture-x", "width": 64, "height": 32}}));
        let fx = &n.appearance.effects[0];
        let b = build(&n, fx, false);
        let camera = splinx_three::Camera { x: -30.0, y: 20.0, z: 0.0, perspective: 0.0 };
        let faces = super::super::drawn_faces(&b, &camera, &splinx_three::Lighting::default(), None);
        let tex = texture_of(&b.p).unwrap();
        assert_eq!((tex.width, tex.height, tex.wrap), (64, 32, [Wrap::Repeat; 2]));
        let layer = texture_layer(&n, &b.mesh, &faces, &tex).unwrap();
        assert_eq!(layer.blend, BlendMode::Multiply);
        // one clip group: the faces' outline, then the pieces
        let pieces = &layer.children().unwrap()[0].children().unwrap()[1..];
        // one piece per drawn face whose texture coordinates span a triangle (the cube's sides map to lines)
        let spans = |f: &&DrawnFace| {
            let uv = &b.mesh.faces[f.face.unwrap()].uv[0];
            ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1])).abs() > 1e-9
        };
        let textured: Vec<&DrawnFace> = faces.iter().filter(|f| f.face.is_some()).filter(spans).collect();
        assert!(!textured.is_empty());
        assert_eq!(pieces.len(), textured.len());
        // the first piece: its image's corner pixels land on the face's corners
        let f = textured[0];
        let mesh_face = &b.mesh.faces[f.face.unwrap()];
        let NodeKind::Image(im) = &pieces[0].children().unwrap()[1].kind else { panic!("an image") };
        for k in 0..3 {
            let uv = mesh_face.uv[0][k];
            let px = kurbo::Point::new(uv[0] / UV_SPAN * 64.0, uv[1] / UV_SPAN * 32.0);
            let q = im.xf * px;
            let want = f.contours[0][k];
            assert!((q.x - want[0]).abs() < 1e-6 && (q.y - want[1]).abs() < 1e-6, "{q:?} vs {want:?}");
        }
        // decoded for the tracer
        assert!(surface_image(&b.p).is_none());
        register_texture("texture-x", 2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
        let img = surface_image(&b.p).unwrap();
        assert!(img.sample([0.25 * UV_SPAN, 0.5 * UV_SPAN]).unwrap()[0] > 0.99);
        assert!(register_texture("texture-y", 4, 4, &[0; 8]).is_err(), "too few pixels");
    }

    /// A member's normal and occlusion maps reach the ray tracer as data images (not made linear), with their scale,
    /// strength and transform; vector drawings multiply its `shade` instead of its texture.
    #[test]
    fn material_maps_reach_the_tracer_and_the_shade_the_vector_drawing() {
        let p = json!({
            "texture": {"image": "texture-base", "width": 2, "height": 1},
            "shade": {"image": "shade-base", "width": 2, "height": 1},
            "normalMap": {"image": "texture-nrm", "width": 1, "height": 1, "scale": 0.5, "transform": [2, 0, 0, 2, 0, 0]},
            "occlusionMap": {"image": "texture-ao", "width": 1, "height": 1, "strength": 0.75},
        });
        assert!(surface_maps(&p).is_none(), "nothing registered yet");
        register_texture("texture-nrm", 1, 1, &[255, 128, 255, 255]).unwrap();
        register_texture("texture-ao", 1, 1, &[64, 0, 0, 255]).unwrap();
        let maps = surface_maps(&p).unwrap();
        let n = maps.normal.as_ref().unwrap();
        assert!(!n.srgb && n.transform == Some([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]) && maps.normal_scale == 0.5);
        // data, not colour: 128 reads 0.502, not 0.216
        assert!((n.sample([0.0, 0.0]).unwrap()[1] - 128.0 / 255.0).abs() < 1e-6);
        assert!((maps.occlusion_at([0.0, 0.0]) - (1.0 - 0.75 * (1.0 - 64.0 / 255.0))).abs() < 1e-6);
        assert!(maps.metal_rough.is_none() && maps.emissive.is_none());
        let q = json!({
            "metalRoughMap": {"image": "texture-ao", "width": 1, "height": 1, "metallic": 0.5, "roughness": 0.9, "mean": [0.1, 0.4]},
            "emissiveMap": {"image": "texture-nrm", "width": 1, "height": 1, "mean": [0.2, 0.3, 0.4]},
        });
        let m = surface_maps(&q).unwrap();
        assert!(!m.metal_rough.as_ref().unwrap().srgb && m.emissive.as_ref().unwrap().srgb, "roughness is data, emission colour");
        assert_eq!((m.metallic, m.roughness, m.roughness_mean, m.emissive_mean), (0.5, 0.9, 0.4, [0.2, 0.3, 0.4]));
        assert_eq!(shade_of(&p).unwrap().key, "shade-base");
        assert_eq!(texture_of(&p).unwrap().key, "texture-base");
        assert_eq!(shade_of(&json!({"texture": {"image": "texture-base", "width": 2, "height": 1}})).unwrap().key, "texture-base");
    }

    /// A sheared member: each point p of its mesh lands at origin + R·U·p, U holding the shear off its diagonal.
    #[test]
    fn an_anchored_model_takes_its_shear() {
        let key = cube_key();
        let n = member(2, json!({"key": key, "unit": 100.0, "axes": "page", "shearXY": 0.5, "smooth": false}));
        let b = build(&n, &n.appearance.effects[0], false);
        // the cube's corner (50, 50, 50) (page axes flip y: file (0.5, −0.5, 0.5)) goes to (50 + 25, 25 + 50, 50)
        // about the frame's centre (200, 300)
        let pts = points(&b.mesh);
        let want = [200.0 + 50.0 + 0.5 * 50.0, 300.0 + 50.0 + 0.5 * 50.0, 50.0];
        assert!(pts.iter().any(|p| (0..3).all(|k| (p[k] - want[k]).abs() < 1e-6)), "{want:?} not among {pts:?}");
    }

    /// A bending member draws its stored mesh bent by its numbers now: here a morph target lifting every vertex half
    /// a file unit, at weight 0.5 and 1.
    #[test]
    fn a_bending_member_draws_its_mesh_bent_by_its_numbers() {
        let key = cube_key();
        let deform = super::super::deform::Deform { vertices: 8, targets: vec![vec![[0.0, 0.0, 0.5]; 8]], ..Default::default() };
        super::super::register_deform("deform-test-lift", &deform.to_bytes()).unwrap();
        let top = |w: f64| {
            let n =
                member(2, json!({"key": key, "unit": 100.0, "axes": "page", "smooth": false, "deform": {"key": "deform-test-lift", "morph": [w]}}));
            let b = build(&n, &n.appearance.effects[0], false);
            points(&b.mesh).iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max)
        };
        assert!((top(0.0) - 50.0).abs() < 1e-6);
        assert!((top(0.5) - 75.0).abs() < 1e-6);
        assert!((top(1.0) - 100.0).abs() < 1e-6, "{}", top(1.0));
    }

    /// A traced scene's signature (its cached picture's key) changes with a member's material maps: a member with a
    /// normal map isn't shown the picture of the same member without it.
    #[test]
    fn material_maps_change_the_traced_pictures_key() {
        let key = cube_key();
        register_texture("texture-sig-nrm", 1, 1, &[200, 128, 255, 255]).unwrap();
        let job = |extra: Value| {
            let mut p = json!({"key": key, "unit": 100.0});
            for (k, v) in extra.as_object().unwrap() {
                p[k] = v.clone();
            }
            let mut g = Node::group(NodeId(1), vec![Arc::new(member(2, p))]);
            g.appearance.effects.push(Effect { id: SCENE.into(), params: json!({"stage": true, "render": "raytraced"}), visible: true });
            super::super::ray_job(&g).unwrap().signature
        };
        let plain = job(json!({}));
        let mapped = job(json!({"normalMap": {"image": "texture-sig-nrm", "width": 1, "height": 1}}));
        let stronger = job(json!({"normalMap": {"image": "texture-sig-nrm", "width": 1, "height": 1, "scale": 2.0}}));
        assert_ne!(plain, mapped);
        assert_ne!(mapped, stronger);
    }
}
