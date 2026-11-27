//! File › Import 3D Scene… (`threeD.importScene`): a glTF 2.0 file (`.glb`, or `.gltf` with its
//! buffers and textures; Blender's File › Export › glTF 2.0) built as a native 3D scene.
//!
//! - **Members.** Every mesh of the file's scene becomes a member: a 3D Model frame (`threeD.model`) whose mesh, kept
//!   in the document's blobs as a PLY, is *anchored*: the file's size (`unit` points per metre) and place, its local
//!   origin at its frame's centre ([`splinx_render::effects`]). Its node's translation is the frame's place and its
//!   depth (Z), its rotation and scale the effect's `turnX/Y/Z`, `scaleX/Y/Z`. Members and groups carry the file's
//!   names (Blender's object names); the file's hierarchy becomes groups; a mesh with several materials becomes a
//!   group of one member per material (`Node · Material`).
//! - **Materials.** Metallic-roughness materials map onto Splinx's ([`splinx_three::gltf::bake::look`]); a base colour
//!   texture is laid on the surface through its texture coordinates (`texture`), or, where the mesh had to be
//!   simplified (its coordinates then no longer fit), averaged into vertex colours.
//! - **Camera and lights.** The file's camera becomes the scene's stage camera (turn, target, `eyeDistance`, field of
//!   view and zoom); its brightest light the scene's key light, the others lights from their own directions (`fileLights`).
//! - **Refresh.** Imported again into the same scene (`refresh`), members keep their ids where the file still has
//!   them (matched by their path of names); members added in Splinx are left alone.

mod anim;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use splinx_color::Paint;
use splinx_doc::{Appearance, Document, Effect, ImageBlob, Node, NodeId, NodeKind, Place3d};
use splinx_geom::{Rect, shapes};
use splinx_render::effects as fx;
use splinx_three::gltf::space::{self, Axes};
use splinx_three::gltf::{self, Gltf, Projection, bake};

use super::*;
use crate::MAX_COORD;

pub const IMPORT: &str = "threeD.importScene";

/// The extensions of glTF files.
pub const GLTF_EXTS: &[&str] = &["glb", "gltf"];

/// The key prefix of an imported model's texture in the document's blobs.
pub const TEXTURE_PREFIX: &str = "texture-";

/// A new scene's file fits this many points across (its horizontal extent), unless `scale` says otherwise.
const FIT: f64 = 360.0;
/// Each member's stored mesh keeps at most this many triangles by default (`faces`).
const FACES: usize = 200_000;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "threeD.importScene",
        "Import 3D Scene…",
        [],
        None,
        "{path | name + dataBase64 (a .glb or .gltf: glTF 2.0, as Blender's File › Export › glTF 2.0 writes; a .gltf's buffers and textures are read from beside it), scale?: pt per metre (default: the scene fits 360 pt across; a refresh keeps the scene's), into?: a 3D scene's id (default: a new stage scene), at?: [x, y] (where the file's origin lands; default the artboard's centre), faces?: most triangles kept per member (200000; larger meshes are simplified), detail?: triangles drawn as vector faces per member (8000), cameras?: true | false | camera name | index (default true for a new scene: the file's first camera becomes the stage camera), lights?: bool (default true for a new scene: the brightest light becomes the key light, the others `fileLights` from their own directions), animation?: true | false | clip name | index (default true: every clip played together, as keys), textures?: \"image\" (default: the texture laid on the surface) | \"colors\" (averaged into vertex colours), refresh?: bool (read the file again into `into`: members keep their ids where the file still has them, ones it no longer has are removed, new ones added)} build a glTF scene as a native 3D scene: one member per mesh (named as in the file, grouped by its hierarchy), materials, textures, the camera as the stage camera, lights, animation as keys → {scene, members: [{id, name, source, triangles, texture?: \"image\"|\"colors\"}], groups: [{id, name}], scale, origin, camera?, cameras: [names], lights, animations: [names], animation?: {name, duration, keys}, warnings}",
        has_doc,
        import
    )]
}

/// Decode the texture blob `bytes` (PNG, JPEG, WebP…) and make it known to the ray tracer under `key`.
pub fn register_texture(key: &str, bytes: &[u8]) -> std::result::Result<(), String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("texture {key}: {e}"))?.to_rgba8();
    let (w, h) = img.dimensions();
    fx::register_texture(key, w as usize, h as usize, img.as_raw())
}

/// Which of several (cameras, clips) to use.
#[derive(Clone, Debug, PartialEq)]
enum Pick {
    No,
    First,
    Name(String),
    Index(usize),
}

impl Pick {
    fn parse(p: &Value, key: &str, default: bool) -> Result<Pick> {
        Ok(match p.get(key) {
            None | Some(Value::Null) => {
                if default {
                    Pick::First
                } else {
                    Pick::No
                }
            }
            Some(Value::Bool(b)) => {
                if *b {
                    Pick::First
                } else {
                    Pick::No
                }
            }
            Some(Value::String(s)) => Pick::Name(s.clone()),
            Some(v) => Pick::Index(
                v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(|| bad(IMPORT, format!("{key}: true, false, a name or an index")))?,
            ),
        })
    }

    /// The chosen one of `items` (index, name).
    fn choose<'a>(&self, items: impl Iterator<Item = (usize, &'a str)>) -> Option<usize> {
        let mut items = items;
        match self {
            Pick::No => None,
            Pick::First => items.next().map(|(i, _)| i),
            Pick::Name(n) => items.find(|(_, s)| s == n).map(|(i, _)| i),
            Pick::Index(k) => items.nth(*k).map(|(i, _)| i),
        }
    }
}

/// How a member looks and where it is: everything but its ids.
struct MemberPlan {
    name: String,
    source: String,
    /// The glTF node it shows.
    node: usize,
    /// Its transform is the node's (its keys follow the node's animation); `false` for a mesh baked into the scene's
    /// space (skinned, or a matrix that shears).
    posed: bool,
    pose: Pose,
    /// Half its frame's width and height (its footprint at rest).
    half: [f64; 2],
    params: Value,
    fill: [f64; 3],
    triangles: usize,
    texture: Option<&'static str>,
    deform: Option<Bend>,
}

/// What bends a member as its clip plays: its mesh's morph targets (how many) and its skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bend {
    pub targets: usize,
    pub skin: Option<usize>,
}

/// A member's place: its frame's centre on the page, its depth, its turn, and its stretch: the scale along the
/// scene's axes and, for a transform that shears, the stretch's off-diagonal parts (xy, xz, yz; 0 otherwise).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub page: [f64; 2],
    pub z: f64,
    pub turn: [f64; 3],
    pub scale: [f64; 3],
    pub shear: [f64; 3],
}

enum Plan {
    Group { name: String, source: String, children: Vec<Plan> },
    Member(Box<MemberPlan>),
}

/// Where the file lands and how big.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placing {
    pub axes: Axes,
    pub unit: f64,
    /// Where the file's origin lands on the page.
    pub origin: [f64; 2],
}

impl Placing {
    /// The pose of a world matrix (glTF): its translation on the page and in depth, its rotation and scale about the
    /// scene's axes. A matrix that shears (a child turned under a parent scaled unevenly) is split exactly instead, as
    /// L = R·U (the polar decomposition, in the scene's axes): R the turn, U the symmetric stretch (its diagonal the
    /// scale, the rest the shear). `None` for a shearing matrix that also mirrors (det < 0), which has no such split.
    pub fn pose_exact(&self, world: &space::M4) -> Option<Pose> {
        let (trs, err) = space::decompose(world);
        let t = self.axes.map(trs.t).map(|v| v * self.unit);
        let (page, z) = ([self.origin[0] + t[0], self.origin[1] + t[1]], t[2]);
        if err < 1e-6 {
            let r = self.axes.rotation(&space::quat_m3(trs.r));
            return Some(Pose { page, z, turn: space::turn_of(&r), scale: self.axes.scale(trs.s), shear: [0.0; 3] });
        }
        let (r, u) = space::polar(&self.axes.rotation(&space::linear(world)))?;
        Some(Pose { page, z, turn: space::turn_of(&r), scale: [u[0][0], u[1][1], u[2][2]], shear: [u[0][1], u[0][2], u[1][2]] })
    }

    /// [`Self::pose_exact`], or for a mirrored shear the nearest turn and scale.
    pub fn pose(&self, world: &space::M4) -> Pose {
        self.pose_exact(world).unwrap_or_else(|| {
            let (trs, _) = space::decompose(world);
            let t = self.axes.map(trs.t).map(|v| v * self.unit);
            let r = self.axes.rotation(&space::quat_m3(trs.r));
            Pose {
                page: [self.origin[0] + t[0], self.origin[1] + t[1]],
                z: t[2],
                turn: space::turn_of(&r),
                scale: self.axes.scale(trs.s),
                shear: [0.0; 3],
            }
        })
    }

    fn rest(&self) -> Pose {
        Pose { page: self.origin, z: 0.0, turn: [0.0; 3], scale: [1.0; 3], shear: [0.0; 3] }
    }
}

/// The blobs an import adds: model meshes and textures, by key.
#[derive(Default)]
struct Blobs {
    list: Vec<(String, ImageBlob)>,
}

impl Blobs {
    fn add(&mut self, key: &str, blob: ImageBlob) {
        if !self.list.iter().any(|(k, _)| k == key) {
            self.list.push((key.to_string(), blob));
        }
    }
}

/// A texture decoded: width, height, RGBA.
type Decoded = (usize, usize, Arc<Vec<u8>>);

/// What a texture's mean over a surface is taken of.
#[derive(Clone, Copy)]
enum Mean {
    /// Metalness (blue) and roughness (green), linear.
    MetalRough,
    /// The colour, sRGB-encoded, as linear light.
    Color,
}

/// A texture decoded and kept as a blob (once per texture).
#[derive(Clone)]
struct Tex {
    key: String,
    width: u32,
    height: u32,
    rgba: Arc<Vec<u8>>,
    wrap: [gltf::Wrap; 2],
}

impl Tex {
    /// As a model effect's image parameter (`texture`, `normalMap`…), with the map from the mesh's texture
    /// coordinates to this image's when it has its own.
    fn param(&self, transform: Option<[f64; 6]>) -> Value {
        let mut v = json!({"image": self.key, "width": self.width, "height": self.height, "wrap": self.wrap.map(gltf::Wrap::name)});
        if let Some(t) = transform {
            v["transform"] = json!(t);
        }
        v
    }
}

/// The key prefix and MIME type of a bending member's data (morph targets, skin) in the document's blobs.
pub const DEFORM_PREFIX: &str = "deform-";
const DEFORM_MIME: &str = "application/x-splinx-deform";

/// A member's stretch parameters off the diagonal (`shearXY`, `shearXZ`, `shearYZ`).
pub(super) const SHEAR: [&str; 3] = ["shearXY", "shearXZ", "shearYZ"];

/// A pose's stretch U: the scale on the diagonal, the shear off it (symmetric).
fn stretch(p: &Pose) -> space::M3 {
    let ([a, b, c], [xy, xz, yz]) = (p.scale, p.shear);
    [[a, xy, xz], [xy, b, yz], [xz, yz, c]]
}

/// Does the material glow at all (an emissive factor and strength above zero)?
fn look_glows(m: &gltf::Material) -> bool {
    m.emissive_strength > 0.0 && m.emissive.iter().any(|e| *e > 0.0)
}

/// How the vector drawing's texture is darkened by an occlusion map: the share of a face's light that is ambient in
/// the default lighting (`Lighting::ambient`), the light an occlusion map dims.
const SHADE_SHARE: f64 = 0.5;

/// The prefix of a texture darkened by its occlusion map for vector drawings (not registered for the ray tracer, which
/// reads the occlusion map itself).
pub const SHADE_PREFIX: &str = "shade-";

/// The affine map from texture coordinates laid by `from` to those `to` uses (`to`'s transform after `from`'s
/// inverse); `Ok(None)` when they are the same, `Err` when `to` reads another set of coordinates or `from` can't be
/// inverted.
fn relative_transform(from: gltf::TextureRef, to: gltf::TextureRef) -> std::result::Result<Option<[f64; 6]>, ()> {
    if from.tex_coord != to.tex_coord {
        return Err(());
    }
    if from.transform == to.transform {
        return Ok(None);
    }
    const ID: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let [a, b, c, d, e, f] = from.transform.unwrap_or(ID);
    let det = a * d - b * c;
    if det.abs() <= 1e-12 || det.is_nan() {
        return Err(());
    }
    // the inverse of u' = a·u + c·v + e, v' = b·u + d·v + f
    let inv = [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det];
    let [p, q, r, s, t, w] = to.transform.unwrap_or(ID);
    // to ∘ inv
    Ok(Some([
        p * inv[0] + r * inv[1],
        q * inv[0] + s * inv[1],
        p * inv[2] + r * inv[3],
        q * inv[2] + s * inv[3],
        p * inv[4] + r * inv[5] + t,
        q * inv[4] + s * inv[5] + w,
    ]))
}

/// The base colour texture `base` (RGBA, `w` × `h`; or plain white without one) darkened by the occlusion map `ao`
/// (its red, sampled at the same texture point) by `share` × `strength` of the way to black: what vector drawings
/// multiply onto the faces.
fn shade_image(base: Option<(&[u8], usize, usize)>, ao: (&[u8], usize, usize), strength: f64, share: f64) -> image::RgbaImage {
    let (aw, ah) = (ao.1.max(1), ao.2.max(1));
    let (w, h) = base.map_or((aw, ah), |b| (b.1.max(1), b.2.max(1)));
    let k = (share * strength).clamp(0.0, 1.0);
    let lut: Vec<f64> = (0..256).map(|v| space::linear_of(f64::from(v as u8) / 255.0)).collect();
    // the occlusion at a texel's centre (bilinear over the map)
    let occlusion = |x: usize, y: usize| -> f64 {
        let u = (x as f64 + 0.5) / w as f64 * aw as f64 - 0.5;
        let v = (y as f64 + 0.5) / h as f64 * ah as f64 - 0.5;
        let (x0, y0) = (u.floor().max(0.0) as usize, v.floor().max(0.0) as usize);
        let (x1, y1) = ((x0 + 1).min(aw - 1), (y0 + 1).min(ah - 1));
        let (tx, ty) = ((u - x0 as f64).clamp(0.0, 1.0), (v - y0 as f64).clamp(0.0, 1.0));
        let r = |x: usize, y: usize| f64::from(ao.0.get((y.min(ah - 1) * aw + x.min(aw - 1)) * 4).copied().unwrap_or(255)) / 255.0;
        let top = r(x0, y0) * (1.0 - tx) + r(x1, y0) * tx;
        let bottom = r(x0, y1) * (1.0 - tx) + r(x1, y1) * tx;
        top * (1.0 - ty) + bottom * ty
    };
    image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let dim = 1.0 - k * (1.0 - occlusion(x, y).clamp(0.0, 1.0));
        let px = base.and_then(|b| b.0.get((y * w + x) * 4..(y * w + x) * 4 + 4)).map_or([255; 4], |p| [p[0], p[1], p[2], p[3]]);
        // darkened in linear light
        let c = |v: u8| (space::srgb(lut.get(usize::from(v)).copied().unwrap_or(0.0) * dim) * 255.0).round().clamp(0.0, 255.0) as u8;
        image::Rgba([c(px[0]), c(px[1]), c(px[2]), px[3]])
    })
}

struct Ctx<'a> {
    g: &'a Gltf,
    placing: Placing,
    faces: usize,
    detail: Option<usize>,
    textures_as_image: bool,
    path: String,
    blobs: Blobs,
    /// Textures kept as blobs, by texture index.
    tex: HashMap<usize, Option<Tex>>,
    /// Textures decoded, by texture index.
    decoded: HashMap<usize, Option<Decoded>>,
    /// The paths of names given so far: a name a file repeats under one parent gets ` (2)`, ` (3)`… in its path, so
    /// every member and group has its own (a refresh matches by it).
    used: HashMap<String, usize>,
    warnings: Vec<String>,
    /// The clip played, if any: meshes it bends (morph weights, skin joints) keep what bends them.
    clip: Option<&'a gltf::Animation>,
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    const ALLOWED: [&str; 14] =
        ["path", "name", "dataBase64", "scale", "into", "at", "faces", "detail", "cameras", "lights", "animation", "textures", "refresh", "camera"];
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !ALLOWED.contains(&k.as_str()))) {
        return Err(bad(IMPORT, format!("unknown parameter {k} ({})", ALLOWED.join(", "))));
    }
    let num = |k: &str, lo: f64, hi: f64| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v
                .as_f64()
                .filter(|x| x.is_finite() && (lo..=hi).contains(x))
                .map(Some)
                .ok_or_else(|| bad(IMPORT, format!("{k} must be a number from {lo} to {hi}"))),
        }
    };
    let scale = num("scale", 1e-3, 1e6)?;
    let faces = num("faces", 100.0, gltf::MAX_ELEMENTS as f64)?.map_or(FACES, |f| f as usize);
    let detail = num("detail", 100.0, splinx_three::MAX_FACES as f64)?.map(|d| d as usize);
    let at = point_param(p, "at");
    if p.get("at").is_some() && !at.is_some_and(|c| c.x.abs() <= MAX_COORD && c.y.abs() <= MAX_COORD) {
        return Err(bad(IMPORT, "at must be [x, y] on the canvas"));
    }
    let textures_as_image = match str_param(p, "textures") {
        None | Some("image") => true,
        Some("colors" | "colours") => false,
        Some(o) => return Err(bad(IMPORT, format!("textures {o:?}: \"image\" or \"colors\""))),
    };
    let refresh = bool_or(p, "refresh", false);
    let into = match p.get("into") {
        None | Some(Value::Null) => None,
        Some(v) => Some(NodeId(v.as_u64().ok_or_else(|| bad(IMPORT, "into must be a scene's id"))?)),
    };
    if refresh && into.is_none() {
        return Err(bad(IMPORT, "refresh reads the file again into a scene: give into (the scene's id)"));
    }
    // the scene imported into, its parameters and what an earlier import of the file left in it
    let existing = match into {
        Some(id) => {
            let d = &s.doc()?.doc;
            let n = d.node(id).ok_or_else(|| bad(IMPORT, format!("no object {}", id.0)))?;
            let fxp = n
                .appearance
                .effects
                .iter()
                .rev()
                .find(|e| e.visible && e.id == fx::THREE_D_SCENE)
                .map(|e| fx::merged_params(&e.id, &e.params))
                .ok_or_else(|| bad(IMPORT, format!("object {} is not a 3D scene (a group with threeD.scene)", id.0)))?;
            Some(fxp)
        }
        None => None,
    };
    let source = existing.as_ref().and_then(|e| e.get("source")).cloned();
    // the file: given, else (refresh) the one the scene was imported from
    let mut q = p.clone();
    if q.get("path").is_none()
        && q.get("dataBase64").is_none()
        && let Some(path) = source.as_ref().and_then(|s| s.get("path")).and_then(Value::as_str)
    {
        q["path"] = json!(path);
    }
    let src = fileio::source(&q, IMPORT)?;
    let name = fileio::file_name(src.name);
    let dir = src.path.map(|p| std::path::Path::new(p).parent().map(std::path::Path::to_path_buf).unwrap_or_default());
    let resolve = |rel: &str| -> Option<Vec<u8>> {
        let dir = dir.as_ref()?;
        let path = dir.join(rel);
        let len = std::fs::metadata(&path).ok()?.len();
        (len <= gltf::MAX_FILE as u64).then(|| std::fs::read(&path).ok()).flatten()
    };
    let g = Gltf::parse(&src.bytes, &resolve).map_err(|e| bad(IMPORT, format!("{name}: {e}")))?;
    let path_text = src.path.map(str::to_string).unwrap_or_else(|| name.clone());

    // where it lands, how big, which axes
    let axes =
        existing.as_ref().map_or(Axes::Stage, |e| if e.get("stage").and_then(Value::as_bool) == Some(true) { Axes::Stage } else { Axes::Page });
    let board = {
        let d = &s.doc()?.doc;
        at.and_then(|c| d.artboards.iter().find(|a| a.rect.contains(c)))
            .or(d.artboards.first())
            .map(|a| a.rect)
            .unwrap_or(Rect::new(0.0, 0.0, 612.0, 792.0))
    };
    let bounds = g.bounds();
    let unit = scale.or_else(|| source.as_ref().and_then(|s| s.get("scale")).and_then(Value::as_f64)).unwrap_or_else(|| {
        let ext = bounds.map_or(1.0, |(lo, hi)| match axes {
            Axes::Stage => (hi[0] - lo[0]).max(hi[2] - lo[2]),
            Axes::Page => (hi[0] - lo[0]).max(hi[1] - lo[1]),
        });
        (FIT / ext.max(1e-9)).clamp(1e-3, 1e6)
    });
    let origin = match (at, source.as_ref().and_then(|s| s.get("origin")).and_then(Value::as_array)) {
        (Some(c), _) => [c.x, c.y],
        (None, Some(o)) if o.len() == 2 => [o[0].as_f64().unwrap_or(0.0), o[1].as_f64().unwrap_or(0.0)],
        _ => {
            // the file's middle (at its floor) over the artboard's centre
            let mid =
                bounds.map_or([0.0; 3], |(lo, hi)| axes.map([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]).map(|v| v * unit));
            [board.center().x - mid[0], board.center().y - mid[1]]
        }
    };
    let placing = Placing { axes, unit, origin };
    // the clip played: one by name or index, or (true) every clip together (Blender exports each object's action as a
    // clip of its own)
    let anim_pick = Pick::parse(p, "animation", true)?;
    let merged = merge_clips(&g.animations);
    let clip: Option<&gltf::Animation> = match anim_pick {
        Pick::No => None,
        Pick::First => merged.as_ref(),
        _ => anim_pick.choose(g.animations.iter().enumerate().map(|(i, a)| (i, a.name.as_str()))).and_then(|i| g.animations.get(i)),
    };
    if matches!(anim_pick, Pick::Name(_) | Pick::Index(_)) && clip.is_none() {
        let names: Vec<&str> = g.animations.iter().map(|a| a.name.as_str()).collect();
        return Err(bad(IMPORT, format!("no such animation in {name} (animations: {})", names.join(", "))));
    }
    let mut cx = Ctx {
        g: &g,
        placing,
        faces,
        detail,
        textures_as_image,
        path: path_text.clone(),
        blobs: Blobs::default(),
        tex: HashMap::new(),
        decoded: HashMap::new(),
        used: HashMap::new(),
        warnings: g.warnings.clone(),
        clip,
    };
    let plans: Vec<Plan> = g.roots.iter().filter_map(|r| cx.plan(*r, "")).collect();
    if plans.is_empty() {
        return Err(bad(IMPORT, format!("{name}: the scene has no meshes to import")));
    }
    // the meshes made known to the 3D effects before the document draws them
    for (key, blob) in &cx.blobs.list {
        if blob.mime.starts_with("model/") {
            fx::register_model(key, &blob.bytes).map_err(|e| bad(IMPORT, format!("{name}: {e}")))?;
        } else if key.starts_with(DEFORM_PREFIX) {
            fx::register_deform(key, &blob.bytes).map_err(|e| bad(IMPORT, format!("{name}: {e}")))?;
        } else if key.starts_with(TEXTURE_PREFIX) && !fx::has_texture(key) {
            let _ = register_texture(key, &blob.bytes);
        }
    }
    let mut warnings = std::mem::take(&mut cx.warnings);
    let blobs = std::mem::take(&mut cx.blobs.list);

    // the scene's parameters: camera, lights, where the file came from
    let new_scene = into.is_none();
    let cameras_pick = Pick::parse(p, "cameras", new_scene)?;
    let cameras_pick = match p.get("camera") {
        Some(v) if !v.is_null() => Pick::parse(&json!({"c": v}), "c", true)?,
        _ => cameras_pick,
    };
    let camera_nodes: Vec<usize> = g.shown().into_iter().filter(|i| g.nodes.get(*i).is_some_and(|n| n.camera.is_some())).collect();
    let camera_names: Vec<String> = camera_nodes.iter().filter_map(|i| g.nodes.get(*i)).map(|n| n.name.clone()).collect();
    let camera_node = cameras_pick.choose(camera_nodes.iter().zip(&camera_names).map(|(i, n)| (*i, n.as_str())));
    if matches!(cameras_pick, Pick::Name(_) | Pick::Index(_)) && camera_node.is_none() {
        return Err(bad(IMPORT, format!("no such camera in {name} (cameras: {})", camera_names.join(", "))));
    }
    let mut scene_params = Map::new();
    let centre = bounds.map(|(lo, hi)| [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0));
    let extent = bounds.map_or(1.0, |(lo, hi)| (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-6));
    let mut camera_json = Value::Null;
    if let Some(ci) = camera_node {
        let (params, cam) = camera_params(&g, ci, &placing, centre.unwrap_or([0.0; 3]), extent, board);
        scene_params.extend(params);
        camera_json = cam;
    }
    let lights_on = bool_or(p, "lights", new_scene);
    let mut lights_json = vec![];
    if lights_on {
        let view = scene_view(&scene_params, existing.as_ref(), axes);
        let (params, list, warn) = light_params(&g, &placing, centre.unwrap_or([0.0; 3]), &view);
        scene_params.extend(params);
        lights_json = list;
        warnings.extend(warn);
    }
    scene_params.insert("source".into(), json!({"path": path_text, "scale": unit, "origin": origin, "file": name}));

    let scene_name = fileio::file_stem(&name);
    let parent = s.doc()?.insertion_parent();
    let built = s.edit("Import 3D Scene", |d, sel| {
        for (key, blob) in &blobs {
            d.images.entry(key.clone()).or_insert_with(|| blob.clone());
        }
        // refresh: the members (and groups) the file made last time, by their path of names
        let mut reuse: HashMap<String, NodeId> = HashMap::new();
        if let (true, Some(scene)) = (refresh, into) {
            for (src, id) in imported_nodes(d, scene) {
                reuse.insert(src, id);
                let _ = d.remove(id);
            }
        }
        let mut out = Built::default();
        let nodes: Vec<Node> = plans.iter().map(|pl| realize(d, pl, &mut reuse, &mut out)).collect();
        let scene = match into {
            Some(id) => {
                for n in nodes {
                    d.insert(Some(id), usize::MAX, n)?;
                }
                let sn = d.node_mut(id).ok_or_else(|| bad(IMPORT, "the scene is gone"))?;
                if let Some(e) = sn.appearance.effects.iter_mut().rev().find(|e| e.visible && e.id == fx::THREE_D_SCENE) {
                    if !e.params.is_object() {
                        e.params = json!({});
                    }
                    if let Some(o) = e.params.as_object_mut() {
                        o.extend(scene_params.clone());
                    }
                }
                id
            }
            None => {
                let mut gnode = Node::group(d.alloc_id(), nodes.into_iter().map(Arc::new).collect());
                gnode.name = Some(scene_name.clone());
                let e = fx::new_effect(fx::THREE_D_SCENE, &Value::Object(scene_params.clone())).ok_or_else(|| bad(IMPORT, "no 3D scene effect"))?;
                gnode.appearance.effects.push(e);
                d.insert(parent, usize::MAX, gnode)?
            }
        };
        // ids no longer in the file: their keys go with them
        if let Some(a) = d.animation.as_deref_mut() {
            let gone: Vec<NodeId> = reuse.values().copied().collect();
            a.tracks.retain(|t| !gone.contains(&t.node));
        }
        out.scene = scene;
        if let Some(ci) = clip {
            out.animation =
                Some(anim::key(d, &g, ci, &out.members, &placing, camera_node.map(|c| (c, scene, centre.unwrap_or([0.0; 3]), extent, board))));
        }
        sel.set([scene]);
        Ok(out)
    })?;
    if new_scene && camera_node.is_none() {
        // no camera in the file: framed as Frame with Camera would
        let ids: Vec<u64> = built.members.iter().map(|m| m.id.0).collect();
        let _ = s.execute("camera.frame", &json!({"scene": built.scene.0, "ids": ids, "margin": 0.1}));
    }
    let members: Vec<Value> = built
        .members
        .iter()
        .map(|m| {
            let mut v = json!({"id": m.id.0, "name": m.name, "source": m.source, "triangles": m.triangles});
            if let Some(t) = m.texture {
                v["texture"] = json!(t);
            }
            v
        })
        .collect();
    let groups: Vec<Value> = built.groups.iter().map(|(id, n)| json!({"id": id.0, "name": n})).collect();
    Ok(json!({
        "scene": built.scene.0,
        "name": scene_name,
        "members": members,
        "groups": groups,
        "scale": unit,
        "origin": origin,
        "camera": camera_json,
        "cameras": camera_names,
        "lights": lights_json,
        "animations": g.animations.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
        "animation": built.animation.unwrap_or(Value::Null),
        "warnings": warnings,
    }))
}

/// Every clip played together: their channels in one clip (a property two clips move: the first's), named after
/// them all; `None` without clips.
fn merge_clips(clips: &[gltf::Animation]) -> Option<gltf::Animation> {
    if clips.len() <= 1 {
        return clips.first().cloned();
    }
    let mut out = gltf::Animation { name: clips.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(" + "), ..Default::default() };
    for c in clips {
        for ch in &c.channels {
            if out.channels.iter().any(|o| o.node == ch.node && o.path == ch.path) {
                continue;
            }
            let Some(s) = c.samplers.get(ch.sampler) else { continue };
            out.channels.push(gltf::Channel { node: ch.node, path: ch.path, sampler: out.samplers.len() });
            out.samplers.push(s.clone());
        }
    }
    Some(out)
}

/// A member made: its id and what the result reports.
pub(super) struct MemberMade {
    pub id: NodeId,
    pub name: String,
    pub source: String,
    pub node: usize,
    pub posed: bool,
    pub rest: Pose,
    pub triangles: usize,
    pub texture: Option<&'static str>,
    pub deform: Option<Bend>,
}

#[derive(Default)]
struct Built {
    scene: NodeId,
    members: Vec<MemberMade>,
    groups: Vec<(NodeId, String)>,
    animation: Option<Value>,
}

/// The nodes in `scene` an import made (members with a `source`, groups holding only such), with their sources.
fn imported_nodes(d: &Document, scene: NodeId) -> Vec<(String, NodeId)> {
    fn walk(n: &Node, out: &mut Vec<(String, NodeId)>) -> bool {
        if let Some(src) =
            n.appearance.effects.iter().find(|e| e.id == fx::THREE_D_MODEL).and_then(|e| e.params.get("source")).and_then(Value::as_str)
        {
            out.push((src.to_string(), n.id));
            return true;
        }
        match &n.kind {
            NodeKind::Group { children, .. } if !children.is_empty() => {
                let mut mine = vec![];
                let each: Vec<bool> = children.iter().map(|c| walk(c, &mut mine)).collect();
                let all = each.iter().all(|b| *b);
                if all && let Some(src) = n.attrs.as_ref().and_then(|a| a.note.strip_prefix("gltf:")) {
                    // the whole group goes, its members with it (their ids are kept for the new ones too)
                    out.extend(mine);
                    out.push((src.to_string(), n.id));
                    return true;
                }
                out.extend(mine);
                false
            }
            _ => false,
        }
    }
    let mut out = vec![];
    if let Some(NodeKind::Group { children, .. }) = d.node(scene).map(|n| &n.kind) {
        for c in children {
            walk(c, &mut out);
        }
    }
    out
}

/// The plan as nodes of `d`: ids reused from `reuse` (by source) where they are, else new.
fn realize(d: &mut Document, plan: &Plan, reuse: &mut HashMap<String, NodeId>, out: &mut Built) -> Node {
    let mut id_for = |d: &mut Document, src: &str| reuse.remove(src).unwrap_or_else(|| d.alloc_id());
    match plan {
        Plan::Group { name, source, children } => {
            let id = id_for(d, &format!("group:{source}"));
            let kids: Vec<Arc<Node>> = children.iter().map(|c| Arc::new(realize(d, c, reuse, out))).collect();
            let mut g = Node::group(id, kids);
            g.name = Some(name.clone());
            // where it came from, so a refresh finds it (the Attributes panel's note)
            let attrs = splinx_doc::ObjectAttributes { note: format!("gltf:group:{source}"), ..Default::default() };
            g.attrs = Some(Box::new(attrs));
            out.groups.push((id, name.clone()));
            g
        }
        Plan::Member(m) => {
            let id = id_for(d, &m.source);
            let half = [m.half[0].max(1.0), m.half[1].max(1.0)];
            let r = Rect::new(m.pose.page[0] - half[0], m.pose.page[1] - half[1], m.pose.page[0] + half[0], m.pose.page[1] + half[1]);
            let color = splinx_doc::color::Color::rgb(m.fill[0] as f32, m.fill[1] as f32, m.fill[2] as f32);
            let mut n = Node::path(id, shapes::rectangle(r), Appearance::basic(Paint::solid(color), Paint::None, 0.0));
            n.name = Some(m.name.clone());
            n.place3d = Some(Place3d { z: m.pose.z, face: false });
            n.appearance.effects.push(Effect { id: fx::THREE_D_MODEL.into(), params: m.params.clone(), visible: true });
            out.members.push(MemberMade {
                id,
                name: m.name.clone(),
                source: m.source.clone(),
                node: m.node,
                posed: m.posed,
                rest: m.pose,
                triangles: m.triangles,
                texture: m.texture,
                deform: m.deform,
            });
            n
        }
    }
}

impl Ctx<'_> {
    /// Node `i` (under the path `parent`) as a member, a group of them, or nothing (no mesh below it).
    fn plan(&mut self, i: usize, parent: &str) -> Option<Plan> {
        let node = self.g.nodes.get(i)?;
        let source = if parent.is_empty() { node.name.clone() } else { format!("{parent}/{}", node.name) };
        let seen = self.used.entry(source.clone()).or_insert(0);
        *seen += 1;
        let source = if *seen > 1 { format!("{source} ({seen})") } else { source };
        let mut children: Vec<Plan> = vec![];
        if let Some(mesh) = node.mesh.and_then(|m| self.g.meshes.get(m)) {
            let n = mesh.primitives.len();
            for (k, prim) in mesh.primitives.iter().enumerate() {
                let mat = prim.material.and_then(|m| self.g.materials.get(m));
                let (name, src) = if n == 1 {
                    (node.name.clone(), source.clone())
                } else {
                    let label = mat.map_or_else(|| format!("{}", k + 1), |m| m.name.clone());
                    (format!("{} · {label}", node.name), format!("{source}#{k}"))
                };
                if let Some(m) = self.member(i, prim, name, src) {
                    children.push(Plan::Member(Box::new(m)));
                }
            }
        }
        let own = children.len();
        let kids = node.children.clone();
        for c in kids {
            if let Some(pl) = self.plan(c, &source) {
                children.push(pl);
            }
        }
        match (own, children.len()) {
            (_, 0) => None,
            // a single mesh with nothing below it: the member itself
            (1, 1) => children.pop(),
            _ => Some(Plan::Group { name: node.name.clone(), source, children }),
        }
    }

    fn member(&mut self, i: usize, prim: &gltf::Primitive, name: String, source: String) -> Option<MemberPlan> {
        let g = self.g;
        let node = g.nodes.get(i)?;
        let (mut positions, world_space) = g.rest_positions(i, prim);
        // a mesh the clip bends (its morph weights animated, or its skin's joints moved) keeps its base shape and what
        // bends it; its numbers are keyed ([`anim::key`])
        let skin = node.skin.filter(|_| prim.joints.is_some() && prim.weights.is_some()).and_then(|s| g.skins.get(s).map(|k| (s, k)));
        let morphs =
            self.clip.is_some_and(|c| c.channels.iter().any(|ch| ch.node == i && ch.path == gltf::Path::Weights)) && !prim.targets.is_empty();
        let skinned = self.clip.is_some_and(|c| skin.is_some_and(|(_, k)| k.joints.iter().any(|j| g.moved_by(*j, c))));
        let bend = (morphs || skinned).then_some(Bend { targets: prim.targets.len(), skin: skin.map(|(s, _)| s) });
        let bend = bend.filter(|_| {
            let fits = prim.triangles.len() <= self.faces;
            if !fits {
                self.warnings.push(format!("{name}: too many triangles to bend as the clip plays (faces): shown at rest"));
            }
            fits
        });
        if bend.is_some() {
            positions = prim.positions.clone();
        }
        // a skinned mesh (posed in the scene's space) or a transform that both shears and mirrors: baked into the mesh
        let posed = !world_space && self.placing.pose_exact(&node.world).is_some();
        let world_space = world_space || (bend.is_some() && skin.is_some());
        let posed = posed && !world_space;
        if !world_space && !posed {
            positions = positions.iter().map(|q| space::point(&node.world, *q)).collect();
            self.warnings.push(format!("{name}: its transform shears and mirrors; it is baked into the mesh and its animation left out"));
        }
        let pose = if posed { self.placing.pose(&node.world) } else { self.placing.rest() };
        let mut material = prim.material.and_then(|m| g.materials.get(m)).cloned().unwrap_or_default();
        // metallic-roughness and emissive textures: their means over the surface this primitive covers, times the
        // factors (the member's one value, which vector drawings show; the ray tracer reads the maps per texel)
        let (factors, mut mr_mean, mut glow_mean) = ((material.metallic, material.roughness), None, None);
        if let Some(m) = prim.material {
            if let Some(r) = material.metallic_roughness_texture
                && let Some([metal, rough, _]) = self.mean_of(m, r, prim, Mean::MetalRough)
            {
                material.metallic *= metal;
                material.roughness *= rough;
                mr_mean = Some([metal, rough]);
            }
            if let Some(r) = material.emissive_texture
                && let Some(glow) = self.mean_of(m, r, prim, Mean::Color)
            {
                material.emissive = [0, 1, 2].map(|k| material.emissive[k] * glow[k]);
                glow_mean = Some(glow);
            }
        }
        let look = bake::look(&material);
        let base_lin = [material.base[0], material.base[1], material.base[2]];
        // the texture: laid on the surface, or averaged into vertex colours; the coordinates kept are those of the base
        // colour texture (else of the first other map), through its transform
        let tex = material.base_texture.and_then(|r| self.tex(r.texture));
        let uv_map = material.uv_map();
        let uvs: Option<Vec<[f64; 2]>> = match (uv_map, &prim.uvs) {
            (Some(r), Some(uv)) => Some(uv.iter().map(|q| r.map(*q)).collect()),
            _ => None,
        };
        let too_big = prim.triangles.len() > self.faces;
        let use_image = tex.is_some() && uvs.is_some() && self.textures_as_image && !too_big;
        // the normal and occlusion maps, read per texel by the ray tracer, need the coordinates too
        let mut maps: Vec<(&str, Value)> = vec![];
        let mut shade: Option<Tex> = None;
        let per_texel = [
            ("normalMap", material.normal_texture),
            ("occlusionMap", material.occlusion_texture),
            ("metalRoughMap", material.metallic_roughness_texture.filter(|_| mr_mean.is_some())),
            ("emissiveMap", material.emissive_texture.filter(|_| glow_mean.is_some() && look_glows(&material))),
        ];
        let wants_maps = per_texel.iter().any(|(_, r)| r.is_some());
        if wants_maps && (uvs.is_none() || too_big) {
            self.warnings.push(format!(
                "{name}: its texture maps are used as averages only ({})",
                if too_big { "the mesh was simplified" } else { "it has no texture coordinates" }
            ));
        } else if let Some(base) = uv_map.filter(|_| wants_maps) {
            for (key, r) in per_texel {
                let Some(r) = r else { continue };
                let Ok(transform) = relative_transform(base, r) else {
                    self.warnings.push(format!("{name}: its {key} uses another set of texture coordinates: left out"));
                    continue;
                };
                let Some(t) = self.tex(r.texture) else { continue };
                let mut v = t.param(transform);
                if key == "normalMap" {
                    v["scale"] = json!(material.normal_scale);
                } else if key == "metalRoughMap" {
                    v["metallic"] = json!(factors.0);
                    v["roughness"] = json!(factors.1);
                    v["mean"] = json!(mr_mean.unwrap_or([1.0; 2]));
                } else if key == "emissiveMap" {
                    v["mean"] = json!(glow_mean.unwrap_or([1.0; 3]));
                } else {
                    v["strength"] = json!(material.occlusion_strength);
                    // vector drawings: the texture (or white) darkened by the occlusion, where the two line up
                    if transform.is_none() && (use_image || tex.is_none()) {
                        shade = self.shade(tex.as_ref().filter(|_| use_image), &t, material.occlusion_strength);
                    }
                }
                maps.push((key, v));
            }
        }
        let mut colors_lin: Option<Vec<[f64; 3]>> = prim.colors.as_ref().map(|c| c.iter().map(|c| [c[0], c[1], c[2]]).collect());
        let mut texture_mode = None;
        if let (Some(t), Some(uv), false) = (&tex, &uvs, use_image) {
            let px = bake::Pixels { width: t.width as usize, height: t.height as usize, rgba: &t.rgba };
            if let Some(tc) = bake::texture_colors(uv, &prim.triangles, &px, t.wrap) {
                colors_lin = Some(match colors_lin {
                    Some(c) => c.iter().zip(&tc).map(|(a, b)| [a[0] * b[0], a[1] * b[1], a[2] * b[2]]).collect(),
                    None => tc.iter().map(|b| [b[0], b[1], b[2]]).collect(),
                });
                texture_mode = Some("colors");
            }
        }
        if use_image {
            texture_mode = Some("image");
        }
        // vertex colours replace the solid's colour: the base colour factor goes into them
        let colors: Option<Vec<[f64; 3]>> = colors_lin.map(|c| c.iter().map(|c| [0, 1, 2].map(|k| space::srgb(c[k] * base_lin[k]))).collect());
        let flat = prim.normals.as_ref().is_some_and(|n| faceted(&positions, &prim.triangles, n));
        let keep_uvs = use_image || !maps.is_empty();
        let (model_positions, triangles, uv_out, colors_out) = if too_big {
            let mut m = splinx_three::Model {
                positions: positions.clone(),
                triangles: prim.triangles.clone(),
                uvs: None,
                colors: colors.clone().filter(|c| c.len() == positions.len()),
            };
            m.simplify(self.faces);
            self.warnings.push(format!("{name}: simplified from {} to {} triangles (faces)", prim.triangles.len(), m.triangles.len()));
            (m.positions, m.triangles, None, m.colors)
        } else {
            (positions, prim.triangles.clone(), if keep_uvs { uvs } else { None }, colors)
        };
        let ply = bake::ply(&model_positions, &triangles, uv_out.as_deref(), colors_out.as_deref());
        let key = format!("model-{}", splinx_doc::links::hash_bytes(&ply));
        self.blobs.add(&key, ImageBlob::new("model/ply", ply));
        let open = material.double_sided && !bake::watertight(&model_positions, &triangles);
        // the footprint at rest: the mesh turned, scaled and mapped about its origin
        let r = space::turn_matrix(pose.turn);
        let u = stretch(&pose);
        let mut half = [1.0f64, 1.0];
        for q in &model_positions {
            let v = self.placing.axes.map(*q).map(|v| v * self.placing.unit);
            let w = space::apply3(&r, space::apply3(&u, v));
            half = [half[0].max(w[0].abs()), half[1].max(w[1].abs())];
        }
        let mut params = json!({
            "key": key,
            "unit": self.placing.unit,
            "axes": self.placing.axes.name(),
            "turnX": pose.turn[0],
            "turnY": pose.turn[1],
            "turnZ": pose.turn[2],
            "scaleX": pose.scale[0],
            "scaleY": pose.scale[1],
            "scaleZ": pose.scale[2],
            "smooth": !flat,
            "material": kind_name(look.kind),
            "roughness": look.roughness.unwrap_or(0.5) * 100.0,
            "source": source,
            "file": self.path,
        });
        if pose.shear.iter().any(|v| v.abs() > 1e-9) {
            for (k, name) in SHEAR.iter().enumerate() {
                params[*name] = json!(pose.shear[k]);
            }
        }
        if look.opacity < 1.0 {
            params["opacity"] = json!(look.opacity * 100.0);
        }
        if look.emission > 0.0 {
            params["emission"] = json!(look.emission);
        }
        if open {
            params["open"] = json!(true);
        }
        if let Some(d) = self.detail {
            params["detail"] = json!(d);
        }
        if let Some(b) = bend {
            params["deform"] = self.deform_param(i, prim, b, skin.map(|(_, k)| k));
            // drawn whole, so every frame bends the mesh it stores (a simplified one has other vertices)
            params["detail"] = json!(triangles.len().max(self.detail.unwrap_or(0)).max(100));
        }
        // a laid image's mean colour over the surface (sRGB): vector drawings put it under the image's pieces
        let mean_of = |t: &Tex| {
            let px = bake::Pixels { width: t.width as usize, height: t.height as usize, rgba: &t.rgba };
            bake::mean_color(uv_out.as_deref(), &triangles, &px, t.wrap).map(|m| m.map(space::srgb))
        };
        if let (Some(t), true) = (&tex, use_image) {
            params["texture"] = t.param(None);
            if let Some(m) = mean_of(t) {
                params["texture"]["mean"] = json!(m);
            }
        }
        for (key, v) in maps {
            params[key] = v;
        }
        if let Some(t) = shade {
            params["shade"] = t.param(None);
            if let Some(m) = mean_of(&t) {
                params["shade"]["mean"] = json!(m);
            }
        }
        if !material.ignored.is_empty() {
            let note = format!("{}: {} not used", material.name, material.ignored.join(", "));
            if !self.warnings.contains(&note) {
                self.warnings.push(note);
            }
        }
        Some(MemberPlan {
            name,
            source,
            node: i,
            posed,
            pose,
            half,
            params,
            fill: look.color,
            triangles: triangles.len(),
            texture: texture_mode,
            deform: bend,
        })
    }

    /// The mean of `f` over the surface `prim` covers, of texture `r` (decoded once per texture; [`bake::mean_over`]).
    /// The primitive's coordinates are those of the material's [`gltf::Material::uv_map`]; for a texture using another
    /// set, the whole image's mean.
    fn mean_of(&mut self, m: usize, r: gltf::TextureRef, prim: &gltf::Primitive, f: Mean) -> Option<[f64; 3]> {
        let g = self.g;
        let base_set = g.materials.get(m)?.uv_map().map_or(0, |b| b.tex_coord);
        let wrap = g.textures.get(r.texture)?.wrap;
        let (w, h, rgba) = self.decode(r.texture)?;
        let uvs: Option<Vec<[f64; 2]>> = prim.uvs.as_ref().filter(|_| r.tex_coord == base_set).map(|u| u.iter().map(|q| r.map(*q)).collect());
        let px = bake::Pixels { width: w, height: h, rgba: &rgba };
        match f {
            Mean::MetalRough => bake::metal_rough(uvs.as_deref(), &prim.triangles, &px, wrap).map(|(a, b)| [a, b, 0.0]),
            Mean::Color => bake::mean_color(uvs.as_deref(), &prim.triangles, &px, wrap),
        }
    }

    /// A bending member's `deform` parameter: its blob (the morph targets' offsets, the skin's joints and weights) and
    /// its numbers at rest (the morph weights the node or mesh sets; each joint's matrix, its place in the scene times
    /// its inverse bind matrix, 3 × 4 row by row).
    fn deform_param(&mut self, i: usize, prim: &gltf::Primitive, b: Bend, skin: Option<&gltf::Skin>) -> Value {
        let g = self.g;
        let n = prim.positions.len();
        let d = fx::Deform {
            vertices: n,
            targets: prim.targets.iter().map(|t| t.iter().map(|v| v.map(|x| x as f32)).collect()).collect(),
            joints: if skin.is_some() {
                prim.joints.as_ref().map(|j| j.iter().map(|q| q.map(|v| u16::try_from(v).unwrap_or(0))).collect()).unwrap_or_default()
            } else {
                vec![]
            },
            weights: if skin.is_some() {
                prim.weights.as_ref().map(|w| w.iter().map(|q| q.map(|v| v as f32)).collect()).unwrap_or_default()
            } else {
                vec![]
            },
        };
        let bytes = d.to_bytes();
        let key = format!("{DEFORM_PREFIX}{}", splinx_doc::links::hash_bytes(&bytes));
        self.blobs.add(&key, ImageBlob::new(DEFORM_MIME, bytes));
        let morph = g.morph_weights(i, b.targets);
        let joints: Vec<Value> = skin.map(|k| g.skin_matrices(k, None, 0.0)).unwrap_or_default().iter().map(|m| json!(m)).collect();
        json!({"key": key, "morph": morph, "joints": joints})
    }

    /// Texture `i`'s image decoded (once per texture).
    fn decode(&mut self, i: usize) -> Option<Decoded> {
        if let Some(d) = self.decoded.get(&i) {
            return d.clone();
        }
        let g = self.g;
        let made = (|| {
            let img = g.images.get(g.textures.get(i)?.image?)?.as_ref()?;
            match image::load_from_memory(&img.bytes) {
                Ok(px) => {
                    let px = px.to_rgba8();
                    Some((px.width() as usize, px.height() as usize, Arc::new(px.into_raw())))
                }
                Err(e) => {
                    self.warnings.push(format!("texture {}: {e} (left out)", img.name));
                    None
                }
            }
        })();
        self.decoded.insert(i, made.clone());
        made
    }

    /// Texture `i` decoded and kept as a blob (once per texture).
    fn tex(&mut self, i: usize) -> Option<Tex> {
        if let Some(t) = self.tex.get(&i) {
            return t.clone();
        }
        let g = self.g;
        let made = (|| {
            let (width, height, rgba) = self.decode(i)?;
            let t = g.textures.get(i)?;
            let img = g.images.get(t.image?)?.as_ref()?;
            // kept as the file has it where Splinx draws that format, else as PNG
            let (mime, bytes) = match image::guess_format(&img.bytes) {
                Ok(image::ImageFormat::Png) => ("image/png", img.bytes.clone()),
                Ok(image::ImageFormat::Jpeg) => ("image/jpeg", img.bytes.clone()),
                Ok(image::ImageFormat::WebP) => ("image/webp", img.bytes.clone()),
                _ => {
                    let px = image::RgbaImage::from_raw(u32::try_from(width).ok()?, u32::try_from(height).ok()?, rgba.to_vec())?;
                    let mut png = vec![];
                    px.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
                    ("image/png", png)
                }
            };
            let key = format!("{TEXTURE_PREFIX}{}", splinx_doc::links::hash_bytes(&bytes));
            self.blobs.add(&key, ImageBlob::new(mime, bytes));
            Some(Tex { key, width: u32::try_from(width).ok()?, height: u32::try_from(height).ok()?, rgba, wrap: t.wrap })
        })();
        self.tex.insert(i, made.clone());
        made
    }

    /// The image vector drawings multiply onto a member's faces when its material has an occlusion map: `base` (or
    /// white) darkened by `ao` ([`shade_image`]), kept as a blob (JPEG, or PNG where the texture has see-through
    /// texels).
    fn shade(&mut self, base: Option<&Tex>, ao: &Tex, strength: f64) -> Option<Tex> {
        let img = shade_image(
            base.map(|b| (b.rgba.as_slice(), b.width as usize, b.height as usize)),
            (ao.rgba.as_slice(), ao.width as usize, ao.height as usize),
            strength,
            SHADE_SHARE,
        );
        let clear = img.pixels().any(|p| p.0[3] < 255);
        let mut bytes = vec![];
        let mime = if clear {
            img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).ok()?;
            "image/png"
        } else {
            let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut std::io::Cursor::new(&mut bytes), 90).encode_image(&rgb).ok()?;
            "image/jpeg"
        };
        let key = format!("{SHADE_PREFIX}{}", splinx_doc::links::hash_bytes(&bytes));
        self.blobs.add(&key, ImageBlob::new(mime, bytes));
        Some(Tex { key, width: img.width(), height: img.height(), rgba: Arc::new(img.into_raw()), wrap: base.map_or(ao.wrap, |b| b.wrap) })
    }
}

/// Do the file's normals show a faceted surface (each vertex's normal its triangle's, within about 2°)?
fn faceted(pos: &[[f64; 3]], tris: &[[usize; 3]], normals: &[[f64; 3]]) -> bool {
    let unit = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (l > 1e-12).then(|| v.map(|x| x / l))
    };
    tris.iter().all(|t| {
        let (Some(a), Some(b), Some(c)) = (pos.get(t[0]), pos.get(t[1]), pos.get(t[2])) else { return true };
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let Some(n) = unit([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]) else { return true };
        t.iter().all(|i| normals.get(*i).and_then(|m| unit(*m)).is_none_or(|m| n[0] * m[0] + n[1] * m[1] + n[2] * m[2] > 0.999))
    })
}

fn kind_name(k: splinx_three::MaterialKind) -> &'static str {
    use splinx_three::MaterialKind as K;
    match k {
        K::Plastic => "plastic",
        K::Matte => "matte",
        K::Metal => "metal",
        K::Glass => "glass",
        K::Water => "water",
        K::Jelly => "jelly",
    }
}

/// The scene parameters a glTF camera (node `ci`) sets: the stage camera's turn, its target `depth` down its view
/// (where the scene's centre lies along it), the eye at the camera, the field of view and the zoom that shows its
/// vertical field across the artboard's height; and the camera as JSON for the result.
pub(super) fn camera_params(g: &Gltf, ci: usize, pl: &Placing, centre: [f64; 3], extent: f64, board: Rect) -> (Map<String, Value>, Value) {
    let mut out = Map::new();
    let Some(node) = g.nodes.get(ci) else { return (out, Value::Null) };
    let Some(cam) = node.camera.and_then(|c| g.cameras.get(c)) else { return (out, Value::Null) };
    let world = node.world;
    let depth = camera_depth(&world, centre, extent);
    let origin = [pl.origin[0], pl.origin[1], 0.0];
    let sc = space::stage_camera(&world, pl.axes, pl.unit, origin, depth);
    let turn = match pl.axes {
        Axes::Stage => sc.turn,
        // a scene seen face on turns as Rz · Ry · Rx
        Axes::Page => {
            let (trs, _) = space::decompose(&world);
            space::turn_of(&space::view_matrix(&space::quat_m3(trs.r), pl.axes))
        }
    };
    out.insert("rotateX".into(), json!(turn[0]));
    out.insert("rotateY".into(), json!(turn[1]));
    out.insert("rotateZ".into(), json!(turn[2]));
    out.insert("spin".into(), json!(0.0));
    out.insert("targetX".into(), json!(sc.target[0]));
    out.insert("targetY".into(), json!(sc.target[1]));
    out.insert("targetZ".into(), json!(sc.target[2]));
    out.insert("viewX".into(), json!(board.center().x));
    out.insert("viewY".into(), json!(board.center().y));
    let h = board.height().max(1.0);
    match cam.projection {
        Projection::Perspective { yfov, .. } => {
            let fov = yfov.to_degrees().clamp(1.0, 160.0);
            out.insert("perspective".into(), json!(fov));
            out.insert("eyeDistance".into(), json!(sc.distance));
            out.insert("zoom".into(), json!(100.0 * h / (2.0 * sc.distance * (fov.to_radians() / 2.0).tan()).max(1e-9_f64)));
        }
        Projection::Orthographic { ymag, .. } => {
            out.insert("perspective".into(), json!(0.0));
            out.insert("zoom".into(), json!(100.0 * h / (2.0 * ymag * pl.unit).max(1e-9)));
        }
    }
    let info = json!({"name": node.name, "params": Value::Object(out.clone())});
    (out, info)
}

/// How far down a camera's view the scene's centre lies (metres; at least a tenth of the scene's size).
pub(super) fn camera_depth(world: &space::M4, centre: [f64; 3], extent: f64) -> f64 {
    let (trs, _) = space::decompose(world);
    let fwd = space::apply3(&space::quat_m3(trs.r), [0.0, 0.0, -1.0]);
    let d = (0..3).map(|k| (centre[k] - trs.t[k]) * fwd[k]).sum::<f64>();
    if d.is_finite() && d > 0.1 * extent { d } else { extent.max(1e-3) }
}

/// The scene's view rotation (for placing the key light): the camera just set, else the scene's own.
fn scene_view(set: &Map<String, Value>, existing: Option<&Value>, axes: Axes) -> space::M3 {
    let get = |k: &str, d: f64| set.get(k).or_else(|| existing.and_then(|e| e.get(k))).and_then(Value::as_f64).unwrap_or(d);
    let (x, y, z) = (get("rotateX", -18.0), get("rotateY", -26.0), get("rotateZ", 8.0));
    match axes {
        Axes::Stage => space::stage_matrix(x, y, z),
        Axes::Page => space::turn_matrix([x, y, z]),
    }
}

/// The lights the file's lights set, seen from the scene's view: the brightest (point and spot lights by what reaches
/// the scene's centre) as the key light, the others as `fileLights`, each from its own direction with its colour and
/// its strength beside the key's. Also each light for the result.
fn light_params(g: &Gltf, pl: &Placing, centre: [f64; 3], view: &space::M3) -> (Map<String, Value>, Vec<Value>, Vec<String>) {
    let mut out = Map::new();
    let mut list = vec![];
    let mut found: Vec<(f64, [f64; 3], [f64; 3])> = vec![];
    for i in g.shown() {
        let Some(node) = g.nodes.get(i) else { continue };
        let Some(l) = node.light.and_then(|l| g.lights.get(l)) else { continue };
        let (trs, _) = space::decompose(&node.world);
        let (towards, strength) = match l.kind {
            gltf::LightKind::Directional => (space::apply3(&space::quat_m3(trs.r), [0.0, 0.0, 1.0]), l.intensity),
            _ => {
                let d = [0, 1, 2].map(|k| trs.t[k] - centre[k]);
                let r2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-6);
                (d, l.intensity / r2)
            }
        };
        let kind = match l.kind {
            gltf::LightKind::Directional => "directional",
            gltf::LightKind::Point => "point",
            gltf::LightKind::Spot { .. } => "spot",
        };
        list.push(json!({"name": node.name, "type": kind, "intensity": l.intensity}));
        found.push((if strength.is_finite() { strength.max(0.0) } else { 0.0 }, pl.axes.map(towards), l.color));
    }
    // the brightest first (a stable sort: equal lights keep the file's order)
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let hex = |c: [f64; 3]| {
        let h = c.map(|c| (space::srgb(c) * 255.0).round() as u8);
        format!("#{:02x}{:02x}{:02x}", h[0], h[1], h[2])
    };
    let Some(&(key, dir, color)) = found.first() else { return (out, list, vec![]) };
    let (a, h) = space::light_angles(view, dir);
    out.insert("lightAngle".into(), json!(a));
    out.insert("lightHeight".into(), json!(h.clamp(-90.0, 90.0)));
    out.insert("lightColor".into(), json!(hex(color)));
    // the others: their strength a share of the key's (the key light at full strength)
    let others: Vec<Value> = found
        .iter()
        .skip(1)
        .take(fx::THREE_D_MAX_FILE_LIGHTS)
        .map(|&(strength, dir, color)| {
            let (a, h) = space::light_angles(view, dir);
            let share = if key > 0.0 { strength / key } else { 1.0 };
            json!({"angle": a, "height": h.clamp(-90.0, 90.0), "color": hex(color), "intensity": (100.0 * share).clamp(0.0, 100.0)})
        })
        .collect();
    let mut warn = vec![];
    if found.len() > 1 + fx::THREE_D_MAX_FILE_LIGHTS {
        warn.push(format!("{} lights: the {} brightest light the scene", found.len(), 1 + fx::THREE_D_MAX_FILE_LIGHTS));
    }
    out.insert("fileLights".into(), Value::Array(others));
    // the file's lights replace a preset's fill and rim
    out.insert("lights".into(), json!("standard"));
    (out, list, warn)
}
