//! glTF 2.0 scenes (`.glb`, or `.gltf` with its `.bin` buffers and textures) read for import: the scene graph (names,
//! hierarchy, transforms), meshes as triangles with texture coordinates and vertex colours, metallic-roughness
//! materials, cameras, `KHR_lights_punctual` lights, skins (posed at rest) and animations. Blender, and most other 3D
//! tools, export it (File › Export › glTF 2.0); it is the interchange format, so no tool's code is needed.
//!
//! [`Gltf::parse`] reads the file without touching the file system: files the document refers to (buffers, images)
//! are asked for through a resolver, by a relative path checked to stay beside the document. Input is untrusted:
//! counts are capped ([`MAX_ELEMENTS`]), every index and byte range is checked, non-finite numbers are zeroed, and a
//! broken primitive, material or animation is left out with a warning instead of failing the whole file.
//!
//! - [`space`]: matrices, quaternions, the axis map onto a Splinx scene, member turns, the stage camera.
//! - [`anim`]: the samplers (STEP, LINEAR, CUBICSPLINE) evaluated as the specification says.
//! - [`bake`]: what the importer stores: a primitive as a binary PLY (positions, texture coordinates, colours), a
//!   texture averaged into vertex colours where a surface can't show the image.

pub mod anim;
pub mod bake;
mod read;
pub mod space;
#[cfg(test)]
mod tests;

use serde_json::Value;

pub use anim::{Animation, Channel, Interpolation, Path, Sampler};
pub use read::{Accessor, MAX_FILE, safe_relative};
use read::{Data, arr, f64_of, nums, str_of, usize_of};
use space::{M4, Trs};

use crate::{P2, V3};

/// At most this many elements are read from one accessor, and this many triangles from the whole file.
pub const MAX_ELEMENTS: usize = crate::MAX_READ;
/// At most this many nodes, meshes, materials, animations… of each kind.
pub const MAX_ITEMS: usize = 100_000;
/// Hierarchies at most this deep.
pub const MAX_DEPTH: usize = 64;
/// The largest image read, bytes.
pub const MAX_IMAGE: usize = 256 << 20;

/// What a primitive's material asks of its surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlphaMode {
    #[default]
    Opaque,
    Mask,
    Blend,
}

/// How a texture repeats past 0–1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    Repeat,
    Clamp,
    Mirror,
}

impl Wrap {
    fn of(code: Option<u64>) -> Self {
        match code {
            Some(33071) => Self::Clamp,
            Some(33648) => Self::Mirror,
            _ => Self::Repeat,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Repeat => "repeat",
            Self::Clamp => "clamp",
            Self::Mirror => "mirror",
        }
    }

    /// A coordinate brought into 0–1 the way this mode repeats the image.
    pub fn apply(self, u: f64) -> f64 {
        if !u.is_finite() {
            return 0.0;
        }
        match self {
            Self::Clamp => u.clamp(0.0, 1.0),
            Self::Repeat => u - u.floor(),
            Self::Mirror => {
                let f = u.rem_euclid(2.0);
                if f > 1.0 { 2.0 - f } else { f }
            }
        }
    }
}

/// A material's use of a texture: which one, which texture coordinates, and the `KHR_texture_transform` (as the
/// affine map u' = a·u + c·v + e, v' = b·u + d·v + f).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureRef {
    pub texture: usize,
    pub tex_coord: usize,
    pub transform: Option<[f64; 6]>,
}

impl TextureRef {
    /// `uv` through the texture transform.
    pub fn map(&self, uv: P2) -> P2 {
        match self.transform {
            Some([a, b, c, d, e, f]) => [a * uv[0] + c * uv[1] + e, b * uv[0] + d * uv[1] + f],
            None => uv,
        }
    }
}

/// A texture: its image and how it repeats (s, t).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texture {
    pub image: Option<usize>,
    pub wrap: [Wrap; 2],
}

/// An image's encoded bytes (PNG, JPEG, WebP) and MIME type.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// A metallic-roughness material (colours linear, as the file holds them).
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub base: [f64; 4],
    pub base_texture: Option<TextureRef>,
    /// The metallic-roughness texture (blue: metallic, green: roughness, linear), times the factors.
    pub metallic_roughness_texture: Option<TextureRef>,
    /// The emissive texture (sRGB), times `emissive`.
    pub emissive_texture: Option<TextureRef>,
    /// The tangent-space normal map (linear; x along the texture's u, y up the image, z out of the surface) and the
    /// scale on its x and y.
    pub normal_texture: Option<TextureRef>,
    pub normal_scale: f64,
    /// The ambient occlusion map (red, linear: 1 open, 0 fully occluded) and its strength (0–1).
    pub occlusion_texture: Option<TextureRef>,
    pub occlusion_strength: f64,
    pub metallic: f64,
    pub roughness: f64,
    pub emissive: V3,
    /// `KHR_materials_emissive_strength` (1 without it).
    pub emissive_strength: f64,
    pub alpha_mode: AlphaMode,
    pub alpha_cutoff: f64,
    pub double_sided: bool,
    /// `KHR_materials_transmission` (0 without it).
    pub transmission: f64,
    /// `KHR_materials_ior` (1.5 without it).
    pub ior: f64,
    /// Parts of the material Splinx doesn't use (clearcoat, sheen, other extensions…), for the import report.
    pub ignored: Vec<String>,
}

impl Material {
    /// The texture whose coordinates a primitive keeps: the base colour texture's, else the first other map's (normal,
    /// occlusion, metallic-roughness, emissive). Maps that use another set of coordinates can't be laid on the surface.
    pub fn uv_map(&self) -> Option<TextureRef> {
        self.base_texture.or(self.normal_texture).or(self.occlusion_texture).or(self.metallic_roughness_texture).or(self.emissive_texture)
    }
}

impl Default for Material {
    fn default() -> Self {
        Material {
            name: String::new(),
            base: [1.0; 4],
            base_texture: None,
            metallic_roughness_texture: None,
            emissive_texture: None,
            normal_texture: None,
            normal_scale: 1.0,
            occlusion_texture: None,
            occlusion_strength: 1.0,
            metallic: 1.0,
            roughness: 1.0,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            alpha_mode: AlphaMode::Opaque,
            alpha_cutoff: 0.5,
            double_sided: false,
            transmission: 0.0,
            ior: 1.5,
            ignored: vec![],
        }
    }
}

/// One drawable part of a mesh (one material): indexed triangles in the mesh's own space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Primitive {
    pub positions: Vec<V3>,
    pub triangles: Vec<[usize; 3]>,
    pub normals: Option<Vec<V3>>,
    /// The texture coordinates the material's textures use ([`Material::uv_map`]'s set; glTF's: v down the image), per
    /// vertex.
    pub uvs: Option<Vec<P2>>,
    /// Vertex colours (`COLOR_0`), linear RGBA.
    pub colors: Option<Vec<[f64; 4]>>,
    pub joints: Option<Vec<[usize; 4]>>,
    pub weights: Option<Vec<[f64; 4]>>,
    /// Morph targets' position offsets.
    pub targets: Vec<Vec<V3>>,
    pub material: Option<usize>,
}

/// A mesh: its primitives and default morph weights.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub primitives: Vec<Primitive>,
    pub weights: Vec<f64>,
}

/// A camera's projection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Vertical field of view (radians), aspect ratio (width / height) if the file sets one.
    Perspective { yfov: f64, aspect: Option<f64> },
    /// Half the view's width and height (metres).
    Orthographic { xmag: f64, ymag: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub name: String,
    pub projection: Projection,
}

/// A `KHR_lights_punctual` light's kind (spot cone angles in radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    Directional,
    Point,
    Spot { inner: f64, outer: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub name: String,
    pub kind: LightKind,
    /// Linear RGB.
    pub color: V3,
    /// Lux (directional) or candela (point, spot).
    pub intensity: f64,
    pub range: Option<f64>,
}

/// A skin: its joints (nodes) and their inverse bind matrices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<M4>,
}

/// A node of the scene graph.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Its transform relative to its parent: as a matrix, and split (exactly, unless the file's matrix shears).
    pub local: M4,
    pub trs: Trs,
    /// Its transform in the scene (its parents' applied).
    pub world: M4,
    pub mesh: Option<usize>,
    pub camera: Option<usize>,
    pub light: Option<usize>,
    pub skin: Option<usize>,
    /// Morph weights set on the node (else the mesh's).
    pub weights: Option<Vec<f64>>,
}

/// A glTF file read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gltf {
    pub nodes: Vec<Node>,
    /// The shown scene's top nodes (the file's default scene, else its first, else every node without a parent).
    pub roots: Vec<usize>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub textures: Vec<Texture>,
    /// The images the materials' textures use (base colour, metallic-roughness, emissive, normal, occlusion; others
    /// are not read: `None`).
    pub images: Vec<Option<Image>>,
    pub cameras: Vec<Camera>,
    pub lights: Vec<Light>,
    pub skins: Vec<Skin>,
    pub animations: Vec<Animation>,
    /// What was left out or approximated, for the import report.
    pub warnings: Vec<String>,
}

/// Reads a URI (a data URI, or a file beside the document): its bytes and the MIME type it names.
type Resolve<'a> = dyn Fn(&str) -> Result<(Vec<u8>, String), String> + 'a;

/// Geometry compression a file may need; Splinx reads plain buffers (Blender: leave Compression off).
const COMPRESSION: [&str; 2] = ["KHR_draco_mesh_compression", "EXT_meshopt_compression"];
/// Extensions read (others the file requires are reported).
const KNOWN: [&str; 7] = [
    "KHR_lights_punctual",
    "KHR_materials_emissive_strength",
    "KHR_materials_transmission",
    "KHR_materials_ior",
    "KHR_texture_transform",
    "KHR_mesh_quantization",
    "KHR_materials_unlit",
];

/// Is `bytes` a glTF file (a GLB, or JSON with an `asset` naming version 2)?
pub fn sniff(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"glTF") {
        return true;
    }
    let head = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(head);
    text.trim_start().starts_with('{') && text.contains("\"asset\"")
}

impl Gltf {
    /// Read a `.glb` or `.gltf` file. `resolve` reads a file the document refers to, by a path relative to the
    /// document's folder (already checked to stay inside it); it returns `None` when there is no such file.
    pub fn parse(bytes: &[u8], resolve: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Gltf, String> {
        if bytes.len() > MAX_FILE {
            return Err("the glTF file is larger than 1 GiB".into());
        }
        let (json_bytes, bin) = if bytes.starts_with(b"glTF") { read::split_glb(bytes)? } else { (bytes, None) };
        let json: Value = serde_json::from_slice(json_bytes).map_err(|e| format!("not a glTF file: {e}"))?;
        let version = json.get("asset").and_then(|a| str_of(a, "version")).ok_or("not a glTF file: no asset version")?;
        if !version.starts_with("2.") {
            return Err(format!("glTF {version}: only glTF 2.0 is read (export glTF 2.0 from your 3D tool)"));
        }
        let mut g = Gltf::default();
        for e in arr(&json, "extensionsRequired").iter().filter_map(Value::as_str) {
            if COMPRESSION.contains(&e) {
                return Err(format!(
                    "the file needs {e} (compressed geometry): export it again without compression (Blender: glTF export › Data › Compression off)"
                ));
            }
            if !KNOWN.contains(&e) {
                g.warnings.push(format!("the file requires {e}, which Splinx doesn't read: parts of it may look different"));
            }
        }
        let resolve_uri = |uri: &str| -> Result<(Vec<u8>, String), String> {
            if let Some(d) = read::data_uri(uri) {
                return d;
            }
            let rel = safe_relative(uri).ok_or_else(|| format!("`{uri}`: only files beside the document are read"))?;
            let b = resolve(&rel).ok_or_else(|| format!("`{rel}` couldn't be read (is it beside the document?)"))?;
            if b.len() > MAX_FILE {
                return Err(format!("`{rel}` is larger than 1 GiB"));
            }
            Ok((b, String::new()))
        };
        // buffers: the GLB's binary chunk (buffer 0 without a uri), data URIs, files
        let mut buffers = vec![];
        for (i, b) in arr(&json, "buffers").iter().take(MAX_ITEMS).enumerate() {
            let bytes = match str_of(b, "uri") {
                None if i == 0 => bin.map(<[u8]>::to_vec),
                None => None,
                Some(uri) => match resolve_uri(uri) {
                    Ok((b, _)) => Some(b),
                    Err(e) => {
                        g.warnings.push(format!("buffer {i}: {e}"));
                        None
                    }
                },
            };
            buffers.push(bytes);
        }
        let data = Data { json: &json, buffers };
        g.read_nodes(&json)?;
        g.read_materials(&json);
        g.read_meshes(&data);
        g.read_textures(&json, &data, &resolve_uri);
        g.read_cameras(&json);
        g.read_lights(&json);
        g.read_skins(&data);
        g.read_animations(&data);
        Ok(g)
    }

    fn read_nodes(&mut self, json: &Value) -> Result<(), String> {
        let list = arr(json, "nodes");
        if list.len() > MAX_ITEMS {
            return Err(format!("the file has {} nodes: more than the {MAX_ITEMS} read", list.len()));
        }
        let n = list.len();
        let idx = |v: &Value, k: &str, len: usize| usize_of(v, k).filter(|i| *i < len);
        let (meshes, cameras, skins) = (arr(json, "meshes").len(), arr(json, "cameras").len(), arr(json, "skins").len());
        let lights = json.get("extensions").and_then(|e| e.get("KHR_lights_punctual")).map_or(0, |l| arr(l, "lights").len());
        for (i, v) in list.iter().enumerate() {
            let (local, trs) = match nums::<16>(v, "matrix") {
                Some(m) => {
                    let (trs, shear) = space::decompose(&m);
                    if shear > 1e-6 {
                        self.warnings.push(format!("node {i}: its matrix shears; animations of it use the nearest rotation"));
                    }
                    (m, trs)
                }
                None => {
                    let mut trs = Trs::default();
                    if let Some(t) = nums::<3>(v, "translation") {
                        trs.t = t;
                    }
                    if let Some(r) = nums::<4>(v, "rotation") {
                        trs.r = space::quat_unit(r);
                    }
                    if let Some(s) = nums::<3>(v, "scale") {
                        trs.s = s;
                    }
                    (trs.matrix(), trs)
                }
            };
            let children: Vec<usize> = arr(v, "children").iter().filter_map(Value::as_u64).filter_map(|c| usize::try_from(c).ok()).collect();
            if children.iter().any(|c| *c >= n) {
                return Err(format!("node {i} has a child that doesn't exist"));
            }
            let light = v.get("extensions").and_then(|e| e.get("KHR_lights_punctual")).and_then(|l| usize_of(l, "light")).filter(|l| *l < lights);
            let weights = v.get("weights").and_then(Value::as_array).map(|w| w.iter().take(MAX_ITEMS).map(|x| x.as_f64().unwrap_or(0.0)).collect());
            self.nodes.push(Node {
                name: str_of(v, "name").filter(|s| !s.is_empty()).map_or_else(|| format!("Node {i}"), str::to_string),
                parent: None,
                children,
                local,
                trs,
                world: local,
                mesh: idx(v, "mesh", meshes),
                camera: idx(v, "camera", cameras),
                light,
                skin: idx(v, "skin", skins),
                weights,
            });
        }
        // parents: a node is the child of at most one node, never of itself
        for i in 0..n {
            let children = self.nodes.get(i).map(|n| n.children.clone()).unwrap_or_default();
            for c in children {
                let node = self.nodes.get_mut(c).ok_or("a child that doesn't exist")?;
                if c == i || node.parent.is_some() {
                    return Err(format!("node {c} has two parents (or is its own child): the node hierarchy isn't a tree"));
                }
                node.parent = Some(i);
            }
        }
        // world transforms, parents first; a chain longer than MAX_DEPTH (or a cycle) is refused
        let mut done = vec![false; n];
        let mut depth = vec![0usize; n];
        for i in 0..n {
            let mut chain = vec![i];
            let mut at = i;
            while let Some(p) = self.nodes.get(at).and_then(|n| n.parent) {
                if done.get(p).copied().unwrap_or(true) {
                    break;
                }
                chain.push(p);
                at = p;
                if chain.len() > MAX_DEPTH {
                    return Err(format!("the node hierarchy is deeper than {MAX_DEPTH} levels (or loops)"));
                }
            }
            for &k in chain.iter().rev() {
                if done.get(k).copied().unwrap_or(true) {
                    continue;
                }
                let parent = self.nodes.get(k).and_then(|n| n.parent);
                let d = parent.and_then(|p| depth.get(p)).map_or(0, |d| d + 1);
                if d >= MAX_DEPTH {
                    return Err(format!("the node hierarchy is deeper than {MAX_DEPTH} levels"));
                }
                if let Some(slot) = depth.get_mut(k) {
                    *slot = d;
                }
                let parent_world = parent.and_then(|p| self.nodes.get(p)).map(|p| p.world);
                if let Some(node) = self.nodes.get_mut(k) {
                    node.world = parent_world.map_or(node.local, |w| space::mul(&w, &node.local));
                }
                if let Some(d) = done.get_mut(k) {
                    *d = true;
                }
            }
        }
        // the scene shown: the default one, else the first, else every node without a parent
        let scenes = arr(json, "scenes");
        let scene = usize_of(json, "scene").and_then(|s| scenes.get(s)).or_else(|| scenes.first());
        self.roots = match scene {
            Some(s) => arr(s, "nodes").iter().filter_map(Value::as_u64).filter_map(|i| usize::try_from(i).ok()).filter(|i| *i < n).collect(),
            None => (0..n).filter(|i| self.nodes.get(*i).is_some_and(|n| n.parent.is_none())).collect(),
        };
        self.roots.dedup();
        Ok(())
    }

    fn read_materials(&mut self, json: &Value) {
        let textures = arr(json, "textures").len();
        for (i, v) in arr(json, "materials").iter().take(MAX_ITEMS).enumerate() {
            let mut m = Material {
                name: str_of(v, "name").filter(|s| !s.is_empty()).map_or_else(|| format!("Material {i}"), str::to_string),
                ..Default::default()
            };
            let ext = |name: &str| v.get("extensions").and_then(|e| e.get(name));
            if let Some(pbr) = v.get("pbrMetallicRoughness") {
                if let Some(c) = nums::<4>(pbr, "baseColorFactor") {
                    m.base = c.map(|x| x.clamp(0.0, 1.0));
                }
                m.metallic = f64_of(pbr, "metallicFactor").unwrap_or(1.0).clamp(0.0, 1.0);
                m.roughness = f64_of(pbr, "roughnessFactor").unwrap_or(1.0).clamp(0.0, 1.0);
                m.base_texture = pbr.get("baseColorTexture").and_then(|t| texture_ref(t, textures));
                m.metallic_roughness_texture = pbr.get("metallicRoughnessTexture").and_then(|t| texture_ref(t, textures));
            }
            if let Some(e) = nums::<3>(v, "emissiveFactor") {
                m.emissive = e.map(|x| x.max(0.0));
            }
            if let Some(s) = ext("KHR_materials_emissive_strength").and_then(|e| f64_of(e, "emissiveStrength")) {
                m.emissive_strength = s.max(0.0);
            }
            if let Some(t) = ext("KHR_materials_transmission") {
                m.transmission = f64_of(t, "transmissionFactor").unwrap_or(0.0).clamp(0.0, 1.0);
                if t.get("transmissionTexture").is_some() {
                    m.ignored.push("transmission texture".into());
                }
            }
            if let Some(ior) = ext("KHR_materials_ior").and_then(|e| f64_of(e, "ior")) {
                m.ior = ior.clamp(1.0, 5.0);
            }
            m.alpha_mode = match str_of(v, "alphaMode") {
                Some("BLEND") => AlphaMode::Blend,
                Some("MASK") => AlphaMode::Mask,
                _ => AlphaMode::Opaque,
            };
            m.alpha_cutoff = f64_of(v, "alphaCutoff").unwrap_or(0.5);
            m.double_sided = v.get("doubleSided").and_then(Value::as_bool).unwrap_or(false);
            m.emissive_texture = v.get("emissiveTexture").and_then(|t| texture_ref(t, textures));
            if let Some(t) = v.get("normalTexture") {
                m.normal_texture = texture_ref(t, textures);
                m.normal_scale = f64_of(t, "scale").unwrap_or(1.0).clamp(-10.0, 10.0);
            }
            if let Some(t) = v.get("occlusionTexture") {
                m.occlusion_texture = texture_ref(t, textures);
                m.occlusion_strength = f64_of(t, "strength").unwrap_or(1.0).clamp(0.0, 1.0);
            }
            if let Some(exts) = v.get("extensions").and_then(Value::as_object) {
                for k in exts.keys().filter(|k| !KNOWN.contains(&k.as_str())) {
                    m.ignored.push(k.clone());
                }
            }
            self.materials.push(m);
        }
    }

    fn read_meshes(&mut self, data: &Data) {
        let mut budget = MAX_ELEMENTS;
        for (i, v) in arr(data.json, "meshes").iter().take(MAX_ITEMS).enumerate() {
            let name = str_of(v, "name").filter(|s| !s.is_empty()).map_or_else(|| format!("Mesh {i}"), str::to_string);
            let weights = arr(v, "weights").iter().take(MAX_ITEMS).map(|x| x.as_f64().unwrap_or(0.0)).collect();
            let mut primitives = vec![];
            for (k, p) in arr(v, "primitives").iter().take(MAX_ITEMS).enumerate() {
                match self.read_primitive(data, p, &mut budget) {
                    Ok(Some(prim)) => primitives.push(prim),
                    Ok(None) => {}
                    Err(e) => self.warnings.push(format!("mesh `{name}`, primitive {k} left out: {e}")),
                }
            }
            self.meshes.push(Mesh { name, primitives, weights });
        }
    }

    /// A primitive's triangles, or `None` for points and lines (reported).
    fn read_primitive(&mut self, data: &Data, p: &Value, budget: &mut usize) -> Result<Option<Primitive>, String> {
        if p.get("extensions").is_some_and(|e| COMPRESSION.iter().any(|c| e.get(*c).is_some())) {
            return Err("compressed geometry (export without compression)".into());
        }
        let attrs = p.get("attributes").ok_or("no attributes")?;
        let pos = data.accessor(usize_of(attrs, "POSITION").ok_or("no POSITION")?)?;
        let n = pos.count();
        let positions: Vec<V3> = (0..n).map(|i| pos.get::<3>(i)).collect();
        let mode = usize_of(p, "mode").unwrap_or(4);
        if mode < 4 {
            self.warnings.push("points and lines are left out (only surfaces are imported)".into());
            return Ok(None);
        }
        let order: Vec<usize> = match usize_of(p, "indices") {
            Some(a) => data.indices(a, n)?,
            None => (0..n).collect(),
        };
        let mut triangles: Vec<[usize; 3]> = match mode {
            4 => order.as_chunks::<3>().0.to_vec(),
            // a strip: every other triangle turned round, so all face the same way
            5 => order.windows(3).enumerate().map(|(i, w)| if i % 2 == 0 { [w[0], w[1], w[2]] } else { [w[1], w[0], w[2]] }).collect(),
            6 => match order.split_first() {
                Some((&c, rest)) => rest.windows(2).map(|w| [w[0], w[1], c]).collect(),
                None => vec![],
            },
            m => return Err(format!("unknown primitive mode {m}")),
        };
        triangles.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
        if triangles.len() > *budget {
            self.warnings.push(format!("the file has more than {MAX_ELEMENTS} triangles: the rest are left out"));
            triangles.truncate(*budget);
        }
        *budget -= triangles.len();
        if triangles.is_empty() {
            return Ok(None);
        }
        let attr = |key: &str| -> Option<Accessor> { usize_of(attrs, key).and_then(|a| data.accessor(a).ok()).filter(|a| a.count() == n) };
        let material = usize_of(p, "material").filter(|m| *m < self.materials.len());
        let set = material.and_then(|m| self.materials.get(m)).and_then(Material::uv_map).map_or(0, |t| t.tex_coord);
        let normals = attr("NORMAL").map(|a| (0..n).map(|i| a.get::<3>(i)).collect());
        let uvs = attr(&format!("TEXCOORD_{set}")).map(|a| (0..n).map(|i| a.get::<2>(i)).collect());
        let colors = attr("COLOR_0").map(|a| {
            (0..n)
                .map(|i| {
                    let c = a.get::<4>(i);
                    [c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), if a.width == 4 { c[3].clamp(0.0, 1.0) } else { 1.0 }]
                })
                .collect()
        });
        let joints = attr("JOINTS_0").map(|a| (0..n).map(|i| a.get::<4>(i).map(|j| j.max(0.0) as usize)).collect());
        let weights = attr("WEIGHTS_0").map(|a| (0..n).map(|i| a.get::<4>(i)).collect());
        let targets = arr(p, "targets")
            .iter()
            .take(MAX_ITEMS)
            .map(|t| {
                usize_of(t, "POSITION")
                    .and_then(|a| data.accessor(a).ok())
                    .filter(|a| a.count() == n)
                    .map_or_else(|| vec![[0.0; 3]; n], |a| (0..n).map(|i| a.get::<3>(i)).collect())
            })
            .collect();
        Ok(Some(Primitive { positions, triangles, normals, uvs, colors, joints, weights, targets, material }))
    }

    /// The textures, and the images the materials use (read now: only those).
    fn read_textures(&mut self, json: &Value, data: &Data, resolve: &Resolve) {
        let images = arr(json, "images");
        for t in arr(json, "textures").iter().take(MAX_ITEMS) {
            let ext = |name: &str| t.get("extensions").and_then(|e| e.get(name)).and_then(|e| usize_of(e, "source"));
            let image = usize_of(t, "source").or_else(|| ext("EXT_texture_webp")).filter(|i| *i < images.len());
            let sampler = usize_of(t, "sampler").and_then(|s| arr(json, "samplers").get(s));
            let wrap = |k: &str| Wrap::of(sampler.and_then(|s| s.get(k)).and_then(Value::as_u64));
            self.textures.push(Texture { image, wrap: [wrap("wrapS"), wrap("wrapT")] });
        }
        self.images = vec![None; images.len().min(MAX_ITEMS)];
        let used: Vec<usize> = self
            .materials
            .iter()
            .flat_map(|m| [m.base_texture, m.metallic_roughness_texture, m.emissive_texture, m.normal_texture, m.occlusion_texture])
            .flatten()
            .filter_map(|t| self.textures.get(t.texture))
            .filter_map(|t| t.image)
            .collect();
        for i in used {
            if self.images.get(i).is_some_and(Option::is_some) {
                continue;
            }
            let Some(v) = images.get(i) else { continue };
            let name = str_of(v, "name")
                .or_else(|| str_of(v, "uri").filter(|u| !u.starts_with("data:")))
                .map_or_else(|| format!("Image {i}"), str::to_string);
            let read = match (str_of(v, "uri"), usize_of(v, "bufferView")) {
                (Some(uri), _) => resolve(uri),
                (None, Some(view)) => data.view_bytes(view).map(|b| (b.to_vec(), String::new())),
                (None, None) => Err("an image with neither a uri nor a buffer view".into()),
            };
            match read {
                Ok((bytes, _)) if bytes.len() > MAX_IMAGE => self.warnings.push(format!("image `{name}` is larger than 256 MiB: left out")),
                Ok((bytes, mime)) => {
                    let mime = str_of(v, "mimeType").map(str::to_string).filter(|m| !m.is_empty()).unwrap_or(mime);
                    if let Some(slot) = self.images.get_mut(i) {
                        *slot = Some(Image { name, mime, bytes });
                    }
                }
                Err(e) => self.warnings.push(format!("image `{name}`: {e}")),
            }
        }
    }

    fn read_cameras(&mut self, json: &Value) {
        for (i, c) in arr(json, "cameras").iter().take(MAX_ITEMS).enumerate() {
            let name = str_of(c, "name").filter(|s| !s.is_empty()).map_or_else(|| format!("Camera {i}"), str::to_string);
            let projection = match str_of(c, "type") {
                Some("orthographic") => {
                    let o = c.get("orthographic");
                    let mag = |k: &str| o.and_then(|o| f64_of(o, k)).map(f64::abs).filter(|m| *m > 1e-9).unwrap_or(1.0);
                    Projection::Orthographic { xmag: mag("xmag"), ymag: mag("ymag") }
                }
                _ => {
                    let p = c.get("perspective");
                    let yfov = p.and_then(|p| f64_of(p, "yfov")).filter(|f| *f > 1e-4 && *f < 3.1).unwrap_or(0.8);
                    Projection::Perspective { yfov, aspect: p.and_then(|p| f64_of(p, "aspectRatio")).filter(|a| *a > 1e-3 && *a < 1e3) }
                }
            };
            self.cameras.push(Camera { name, projection });
        }
    }

    fn read_lights(&mut self, json: &Value) {
        let Some(l) = json.get("extensions").and_then(|e| e.get("KHR_lights_punctual")) else { return };
        for (i, v) in arr(l, "lights").iter().take(MAX_ITEMS).enumerate() {
            let name = str_of(v, "name").filter(|s| !s.is_empty()).map_or_else(|| format!("Light {i}"), str::to_string);
            let kind = match str_of(v, "type") {
                Some("directional") => LightKind::Directional,
                Some("spot") => {
                    let s = v.get("spot");
                    let inner = s.and_then(|s| f64_of(s, "innerConeAngle")).unwrap_or(0.0);
                    let outer = s.and_then(|s| f64_of(s, "outerConeAngle")).unwrap_or(std::f64::consts::FRAC_PI_4);
                    LightKind::Spot { inner, outer }
                }
                _ => LightKind::Point,
            };
            let color = nums::<3>(v, "color").unwrap_or([1.0; 3]).map(|c| c.clamp(0.0, 1.0));
            let intensity = f64_of(v, "intensity").unwrap_or(1.0).max(0.0);
            self.lights.push(Light { name, kind, color, intensity, range: f64_of(v, "range").filter(|r| *r > 0.0) });
        }
    }

    fn read_skins(&mut self, data: &Data) {
        let n = self.nodes.len();
        for (i, s) in arr(data.json, "skins").iter().take(MAX_ITEMS).enumerate() {
            let joints: Vec<usize> =
                arr(s, "joints").iter().filter_map(Value::as_u64).filter_map(|j| usize::try_from(j).ok()).filter(|j| *j < n).collect();
            let inverse_bind = match usize_of(s, "inverseBindMatrices").map(|a| data.accessor(a)) {
                Some(Ok(a)) if a.width == 16 && a.count() >= joints.len() => (0..joints.len()).map(|k| a.get::<16>(k)).collect(),
                Some(_) => {
                    self.warnings.push(format!("skin {i}: unreadable inverse bind matrices (identity used)"));
                    vec![space::IDENTITY; joints.len()]
                }
                None => vec![space::IDENTITY; joints.len()],
            };
            self.skins.push(Skin { joints, inverse_bind });
        }
    }

    fn read_animations(&mut self, data: &Data) {
        let n = self.nodes.len();
        for (i, a) in arr(data.json, "animations").iter().take(MAX_ITEMS).enumerate() {
            let name = str_of(a, "name").filter(|s| !s.is_empty()).map_or_else(|| format!("Animation {i}"), str::to_string);
            let mut anim = Animation { name: name.clone(), ..Default::default() };
            // each sampler read once; a broken one drops its channels
            let mut samplers: Vec<Option<Sampler>> = vec![];
            for s in arr(a, "samplers").iter().take(MAX_ITEMS) {
                let read = || -> Result<Sampler, String> {
                    let input = data.accessor(usize_of(s, "input").ok_or("a sampler without input")?)?;
                    let output = data.accessor(usize_of(s, "output").ok_or("a sampler without output")?)?;
                    let interpolation = Interpolation::parse(str_of(s, "interpolation").unwrap_or("LINEAR")).ok_or("unknown interpolation")?;
                    Ok(Sampler { times: input.values, values: output.values, width: output.width, interpolation })
                };
                samplers.push(read().ok());
            }
            let mut dropped = 0;
            for c in arr(a, "channels").iter().take(MAX_ITEMS) {
                let target = c.get("target");
                let node = target.and_then(|t| usize_of(t, "node")).filter(|k| *k < n);
                let path = target.and_then(|t| str_of(t, "path")).and_then(Path::parse);
                let sampler = usize_of(c, "sampler");
                let (Some(node), Some(path), Some(si)) = (node, path, sampler) else {
                    dropped += 1;
                    continue;
                };
                let Some(Some(s)) = samplers.get(si) else {
                    dropped += 1;
                    continue;
                };
                let mut s = s.clone();
                // weights: as many numbers per key as the output holds per input time
                s.width = match path {
                    Path::Translation | Path::Scale => 3,
                    Path::Rotation => 4,
                    Path::Weights => {
                        let per = if s.interpolation == Interpolation::CubicSpline { 3 } else { 1 };
                        (s.values.len() / (s.times.len() * per).max(1)).max(1)
                    }
                };
                // a rotation stored as a VEC4 with any width: the values are read as given
                if !s.valid() {
                    dropped += 1;
                    continue;
                }
                anim.channels.push(Channel { node, path, sampler: anim.samplers.len() });
                anim.samplers.push(s);
            }
            if dropped > 0 {
                self.warnings.push(format!("animation `{name}`: {dropped} channel(s) couldn't be read and are left out"));
            }
            if !anim.channels.is_empty() {
                self.animations.push(anim);
            }
        }
    }

    /// Node `i`'s transform relative to its parent at time `t` of `anim` (its rest transform without one).
    pub fn local_at(&self, i: usize, anim: Option<&Animation>, t: f64) -> M4 {
        let Some(node) = self.nodes.get(i) else { return space::IDENTITY };
        let Some(a) = anim.filter(|a| a.animates(i)) else { return node.local };
        let mut trs = node.trs;
        for (c, s) in a.moves(i) {
            let v = s.at(t, c.path == Path::Rotation);
            match (c.path, &v[..]) {
                (Path::Translation, [x, y, z, ..]) => trs.t = [*x, *y, *z],
                (Path::Rotation, [x, y, z, w, ..]) => trs.r = [*x, *y, *z, *w],
                (Path::Scale, [x, y, z, ..]) => trs.s = [*x, *y, *z],
                _ => {}
            }
        }
        trs.matrix()
    }

    /// Node `i`'s transform in the scene at time `t` of `anim` (its parents' at that time applied).
    pub fn world_at(&self, i: usize, anim: Option<&Animation>, t: f64) -> M4 {
        let Some(a) = anim else { return self.nodes.get(i).map_or(space::IDENTITY, |n| n.world) };
        let mut chain = vec![];
        let mut at = Some(i);
        while let Some(k) = at {
            chain.push(k);
            at = self.nodes.get(k).and_then(|n| n.parent);
            if chain.len() > MAX_DEPTH {
                break;
            }
        }
        chain.iter().rev().fold(space::IDENTITY, |w, &k| space::mul(&w, &self.local_at(k, Some(a), t)))
    }

    /// Is node `i` or one of its parents animated by `anim`?
    pub fn moved_by(&self, i: usize, anim: &Animation) -> bool {
        let mut at = Some(i);
        let mut steps = 0;
        while let Some(k) = at {
            if anim.animates(k) {
                return true;
            }
            at = self.nodes.get(k).and_then(|n| n.parent);
            steps += 1;
            if steps > MAX_DEPTH {
                break;
            }
        }
        false
    }

    /// Every key time moving node `i` (or its parents) in `anim`, sorted, without repeats.
    pub fn key_times(&self, i: usize, anim: &Animation) -> Vec<f64> {
        let mut out = vec![];
        let mut at = Some(i);
        let mut steps = 0;
        while let Some(k) = at {
            out.extend(anim.moves(k).flat_map(|(_, s)| s.times.iter().copied()));
            at = self.nodes.get(k).and_then(|n| n.parent);
            steps += 1;
            if steps > MAX_DEPTH {
                break;
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        out
    }

    /// Does `anim` move node `i` or its parents with anything but straight lines between keys (rotations, curves)?
    pub fn curved(&self, i: usize, anim: &Animation) -> bool {
        let mut at = Some(i);
        let mut steps = 0;
        while let Some(k) = at {
            if anim.moves(k).any(|(c, s)| c.path == Path::Rotation || s.interpolation == Interpolation::CubicSpline) {
                return true;
            }
            at = self.nodes.get(k).and_then(|n| n.parent);
            steps += 1;
            if steps > MAX_DEPTH {
                break;
            }
        }
        false
    }

    /// The positions of primitive `p` of node `i`'s mesh as shown at rest: morph targets weighted by the node's (or
    /// mesh's) weights; a skinned mesh posed by its joints at rest, in the scene's space (`true`: the node's own
    /// transform no longer applies, as the specification says for skinned meshes).
    pub fn rest_positions(&self, i: usize, p: &Primitive) -> (Vec<V3>, bool) {
        let mut pos = p.positions.clone();
        let node = self.nodes.get(i);
        let weights =
            node.and_then(|n| n.weights.clone()).or_else(|| node.and_then(|n| n.mesh).and_then(|m| self.meshes.get(m)).map(|m| m.weights.clone()));
        if let Some(w) = weights {
            for (t, wt) in p.targets.iter().zip(w) {
                if wt != 0.0 && wt.is_finite() {
                    for (q, d) in pos.iter_mut().zip(t) {
                        for k in 0..3 {
                            q[k] += wt * d[k];
                        }
                    }
                }
            }
        }
        let skin = node.and_then(|n| n.skin).and_then(|s| self.skins.get(s));
        if let (Some(skin), Some(joints), Some(weights)) = (skin, &p.joints, &p.weights) {
            let mats: Vec<M4> = skin
                .joints
                .iter()
                .zip(&skin.inverse_bind)
                .map(|(j, ibm)| space::mul(&self.nodes.get(*j).map_or(space::IDENTITY, |n| n.world), ibm))
                .collect();
            for (k, q) in pos.iter_mut().enumerate() {
                let (Some(js), Some(ws)) = (joints.get(k), weights.get(k)) else { continue };
                let total: f64 = ws.iter().sum();
                if total <= 1e-9 {
                    continue;
                }
                let mut out = [0.0; 3];
                for (j, w) in js.iter().zip(ws) {
                    if let Some(m) = mats.get(*j) {
                        let r = space::point(m, *q);
                        for c in 0..3 {
                            out[c] += w / total * r[c];
                        }
                    }
                }
                *q = out;
            }
            return (pos, true);
        }
        (pos, false)
    }

    /// Node `i`'s morph weights at rest, `targets` of them: the node's, else its mesh's, else 0.
    pub fn morph_weights(&self, i: usize, targets: usize) -> Vec<f64> {
        let node = self.nodes.get(i);
        let w =
            node.and_then(|n| n.weights.clone()).or_else(|| node.and_then(|n| n.mesh).and_then(|m| self.meshes.get(m)).map(|m| m.weights.clone()));
        let w = w.unwrap_or_default();
        (0..targets).map(|k| w.get(k).copied().filter(|v| v.is_finite()).unwrap_or(0.0)).collect()
    }

    /// Node `i`'s morph weights at `t` of `anim` (its weights channel, else its rest weights), `targets` of them.
    pub fn morph_weights_at(&self, i: usize, targets: usize, anim: &Animation, t: f64) -> Vec<f64> {
        let rest = self.morph_weights(i, targets);
        match anim.weights(i) {
            Some(s) => {
                let v = s.at(t, false);
                (0..targets).map(|k| v.get(k).copied().filter(|x| x.is_finite()).unwrap_or(0.0)).collect()
            }
            None => rest,
        }
    }

    /// Each joint's skin matrix at `t` of `anim` (at rest without one): the joint's place in the scene times its
    /// inverse bind matrix, the 3 × 4 part row by row (a vertex of the bind pose → where that joint holds it).
    pub fn skin_matrices(&self, skin: &Skin, anim: Option<&Animation>, t: f64) -> Vec<[f64; 12]> {
        skin.joints
            .iter()
            .zip(&skin.inverse_bind)
            .map(|(j, ibm)| {
                let m = space::mul(&self.world_at(*j, anim, t), ibm);
                // column-major 4 × 4 → rows of the upper 3 × 4
                [m[0], m[4], m[8], m[12], m[1], m[5], m[9], m[13], m[2], m[6], m[10], m[14]]
            })
            .collect()
    }

    /// The scene's bounds at rest (glTF space), over every mesh the shown scene holds.
    pub fn bounds(&self) -> Option<(V3, V3)> {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for i in self.shown() {
            let Some(node) = self.nodes.get(i) else { continue };
            let Some(mesh) = node.mesh.and_then(|m| self.meshes.get(m)) else { continue };
            for p in &mesh.primitives {
                let (pos, world) = self.rest_positions(i, p);
                for q in pos {
                    let q = if world { q } else { space::point(&node.world, q) };
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                }
            }
        }
        (lo[0] <= hi[0] && lo.iter().chain(&hi).all(|v| v.is_finite())).then_some((lo, hi))
    }

    /// Every node of the shown scene, parents before children.
    pub fn shown(&self) -> Vec<usize> {
        let mut out = vec![];
        let mut stack: Vec<usize> = self.roots.iter().rev().copied().collect();
        let mut seen = vec![false; self.nodes.len()];
        while let Some(i) = stack.pop() {
            if seen.get(i).copied().unwrap_or(true) {
                continue;
            }
            if let Some(s) = seen.get_mut(i) {
                *s = true;
            }
            out.push(i);
            if let Some(n) = self.nodes.get(i) {
                stack.extend(n.children.iter().rev());
            }
        }
        out
    }
}

/// A material's texture reference (`{index, texCoord, extensions: {KHR_texture_transform}}`).
fn texture_ref(t: &Value, textures: usize) -> Option<TextureRef> {
    let texture = usize_of(t, "index").filter(|i| *i < textures)?;
    let mut tex_coord = usize_of(t, "texCoord").unwrap_or(0).min(7);
    let transform = t.get("extensions").and_then(|e| e.get("KHR_texture_transform")).map(|x| {
        if let Some(c) = usize_of(x, "texCoord") {
            tex_coord = c.min(7);
        }
        let [ox, oy] = nums::<2>(x, "offset").unwrap_or([0.0; 2]);
        let [sx, sy] = nums::<2>(x, "scale").unwrap_or([1.0; 2]);
        let (s, c) = f64_of(x, "rotation").unwrap_or(0.0).sin_cos();
        // T · R · S, with R = [cos, sin; −sin, cos] as the extension defines it
        [c * sx, -s * sx, s * sy, c * sy, ox, oy]
    });
    Some(TextureRef { texture, tex_coord, transform })
}
