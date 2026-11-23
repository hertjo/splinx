//! 3D objects written out for other 3D apps: Wavefront OBJ (with its MTL material library) and glTF 2.0 (`.gltf`
//! with its buffer inline, or one binary `.glb`).
//!
//! Each solid's faces are triangulated (holes and concave outlines too), turned as the page shows them (its scene's
//! turn about the scene's centre; perspective is a view, not geometry, and is left out) and written in a
//! right-handed space with +Y up: Splinx's space has y down and z towards the viewer, so y is flipped and every
//! triangle wound counter-clockwise seen from outside. Positions are in `unit`s per point (metres by default: glTF's
//! unit, 1 pt = 0.3528 mm). Corners that share a position, normal and UV share a vertex.
//!
//! Materials: glTF's metallic-roughness model (plastic and matte are dielectrics, metal is metallic), see-through
//! glass, water and jelly with `KHR_materials_transmission` and `KHR_materials_ior`, glowing solids with an emissive
//! colour (and `KHR_materials_emissive_strength` beyond 1). OBJ gets the classic MTL fields plus the PBR ones
//! (`Pr`, `Pm`) that newer readers take.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::{Camera, Material, MaterialKind, Mesh, V3, dot};

/// One solid to write: its mesh (as built, in the document's space), its colour (sRGB, 0–1) and material, and how
/// the page shows it: turned by `turn` about `pivot` (its scene's centre; `None`: as built).
#[derive(Clone, Debug)]
pub struct ExportSolid {
    pub name: String,
    pub mesh: Mesh,
    pub color: [f64; 3],
    pub material: Material,
    pub turn: Option<Camera>,
    pub pivot: V3,
}

/// Where the export is centred (`center`, in the document's space: the origin of the file) and its scale, `unit`s
/// per point.
#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub center: V3,
    pub unit: f64,
}

/// Metres per point (glTF's unit).
pub const METRES_PER_POINT: f64 = 0.0254 / 72.0;

impl Default for ExportOptions {
    fn default() -> Self {
        ExportOptions { center: [0.0; 3], unit: METRES_PER_POINT }
    }
}

/// One solid's triangles in the output space: vertices (position, normal, UV) and counter-clockwise triangles.
#[derive(Clone, Debug, Default)]
struct Primitive {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Primitive {
    fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `s`'s triangles placed as `o` asks.
fn primitive(s: &ExportSolid, o: &ExportOptions) -> Primitive {
    let m = s.turn.map(|c| c.matrix());
    let turn = |v: V3| m.map_or(v, |m| [dot(m[0], v), dot(m[1], v), dot(m[2], v)]);
    // turned about its pivot where the page shows it, then about the export's centre; y flipped: right-handed, +Y up
    let place = |p: V3| {
        let q = turn(sub(p, s.pivot));
        let q = [q[0] + s.pivot[0] - o.center[0], q[1] + s.pivot[1] - o.center[1], q[2] + s.pivot[2] - o.center[2]];
        [q[0] * o.unit, -q[1] * o.unit, q[2] * o.unit]
    };
    let orient = |n: V3| {
        let q = turn(n);
        crate::unit([q[0], -q[1], q[2]]).unwrap_or([0.0, 0.0, 1.0])
    };
    // UVs (points on each island) into 0–1 over the solid's whole layout, v down from the top as glTF reads them
    let (mut ulo, mut uhi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in s.mesh.faces.iter().flat_map(|f| f.uv.iter().flatten()) {
        for k in 0..2 {
            ulo[k] = ulo[k].min(q[k]);
            uhi[k] = uhi[k].max(q[k]);
        }
    }
    let span = (uhi[0] - ulo[0]).max(uhi[1] - ulo[1]);
    let span = if span.is_finite() && span > 1e-12 { span } else { 1.0 };
    let uv = |q: [f64; 2]| if ulo[0].is_finite() { [((q[0] - ulo[0]) / span) as f32, ((q[1] - ulo[1]) / span) as f32] } else { [0.0, 0.0] };
    let mut out = Primitive::default();
    let mut seen: HashMap<[u32; 8], u32> = HashMap::new();
    let mut vertex = |p: [f64; 3], n: V3, t: [f32; 2], out: &mut Primitive| -> u32 {
        let (p, n) = (p.map(|v| v as f32), n.map(|v| v as f32));
        let key = [p[0].to_bits(), p[1].to_bits(), p[2].to_bits(), n[0].to_bits(), n[1].to_bits(), n[2].to_bits(), t[0].to_bits(), t[1].to_bits()];
        *seen.entry(key).or_insert_with(|| {
            out.positions.push(p);
            out.normals.push(n);
            out.uvs.push(t);
            (out.positions.len() - 1) as u32
        })
    };
    for (fi, f) in s.mesh.faces.iter().enumerate() {
        let smooth = s.mesh.vertex_normals.get(fi).filter(|v| !v.is_empty());
        let outward = orient(f.normal);
        for (corners, (normals, uvs)) in crate::trace::face_triangles(f, smooth) {
            let p = corners.map(place);
            let mut ids = [0usize, 1, 2];
            // counter-clockwise seen from outside: the triangle's own normal agrees with the face's
            if dot(cross(sub(p[1], p[0]), sub(p[2], p[0])), outward) < 0.0 {
                ids = [0, 2, 1];
            }
            for i in ids {
                let v = vertex(p[i], orient(normals[i]), uv(uvs[i]), &mut out);
                out.indices.push(v);
            }
        }
    }
    out
}

/// An sRGB component (0–1) as linear light, as glTF's colour factors are given.
fn linear(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// The metallic-roughness reading of a material: (metallic, roughness).
fn pbr(m: &Material) -> (f64, f64) {
    let r = |d: f64| m.roughness.filter(|r| r.is_finite()).unwrap_or(d).clamp(0.0, 1.0);
    match m.kind {
        MaterialKind::Metal => (1.0, r(0.2)),
        MaterialKind::Matte => (0.0, r(0.95)),
        MaterialKind::Plastic => (0.0, r(0.3)),
        MaterialKind::Glass | MaterialKind::Water => (0.0, r(0.0)),
        MaterialKind::Jelly => (0.0, r(0.1)),
    }
}

/// How much light a see-through material lets through (0 for the opaque kinds).
fn transmission(m: &Material) -> f64 {
    if m.ior(None).is_some() { (1.0 - m.opacity).clamp(0.0, 1.0) } else { 0.0 }
}

/// A name fit for OBJ and MTL (no spaces), unique among `taken`.
fn clean_name(name: &str, taken: &mut Vec<String>) -> String {
    let mut base: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if base.is_empty() {
        base = "solid".into();
    }
    let mut n = base.clone();
    let mut k = 2;
    while taken.contains(&n) {
        n = format!("{base}_{k}");
        k += 1;
    }
    taken.push(n.clone());
    n
}

/// The solids as an OBJ file and its MTL library (the OBJ names the library `mtl_name`).
pub fn to_obj(solids: &[ExportSolid], o: &ExportOptions, mtl_name: &str) -> (String, String) {
    let mut obj = String::from("# Splinx 3D export\n");
    let _ = writeln!(obj, "mtllib {mtl_name}");
    let mut mtl = String::from("# Splinx 3D export\n");
    let mut taken = vec![];
    let mut base = 1usize;
    for s in solids {
        let prim = primitive(s, o);
        let name = clean_name(&s.name, &mut taken);
        let _ = writeln!(obj, "o {name}");
        for p in &prim.positions {
            let _ = writeln!(obj, "v {} {} {}", p[0], p[1], p[2]);
        }
        // OBJ's v runs up from the bottom
        for t in &prim.uvs {
            let _ = writeln!(obj, "vt {} {}", t[0], 1.0 - t[1]);
        }
        for n in &prim.normals {
            let _ = writeln!(obj, "vn {} {} {}", n[0], n[1], n[2]);
        }
        let _ = writeln!(obj, "usemtl {name}");
        for t in prim.indices.as_chunks::<3>().0 {
            let i = |k: usize| t[k] as usize + base;
            let _ = writeln!(obj, "f {0}/{0}/{0} {1}/{1}/{1} {2}/{2}/{2}", i(0), i(1), i(2));
        }
        base += prim.positions.len();
        // its material
        let m = &s.material;
        let (metallic, rough) = pbr(m);
        let [r, g, b] = s.color.map(|c| c.clamp(0.0, 1.0));
        let _ = writeln!(mtl, "newmtl {name}");
        let _ = writeln!(mtl, "Kd {r:.4} {g:.4} {b:.4}");
        let ks = if metallic > 0.5 { [r, g, b] } else { [0.04, 0.04, 0.04] };
        let _ = writeln!(mtl, "Ks {:.4} {:.4} {:.4}", ks[0], ks[1], ks[2]);
        // shininess from roughness: a mirror near 1000, fully rough near 0
        let _ = writeln!(mtl, "Ns {:.1}", ((1.0 - rough) * (1.0 - rough) * 1000.0).max(1.0));
        let t = transmission(m);
        if let Some(ior) = m.ior(None) {
            let _ = writeln!(mtl, "Ni {ior:.3}");
            let _ = writeln!(mtl, "d {:.4}", 1.0 - t);
            let _ = writeln!(mtl, "Tr {t:.4}");
            let _ = writeln!(mtl, "illum 7");
        } else {
            let _ = writeln!(mtl, "d 1");
            let _ = writeln!(mtl, "illum 2");
        }
        if m.emission > 0.0 {
            let e = m.emission.min(1.0);
            let _ = writeln!(mtl, "Ke {:.4} {:.4} {:.4}", r * e, g * e, b * e);
        }
        let _ = writeln!(mtl, "Pr {rough:.3}");
        let _ = writeln!(mtl, "Pm {metallic:.3}");
        mtl.push('\n');
    }
    (obj, mtl)
}

/// JSON text of a string.
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A JSON number (finite; glTF readers take plain decimals).
fn jn(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" { "0".into() } else { s.to_string() }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

/// The glTF document (JSON) and its binary buffer. `inline`: the buffer as a data URI in the JSON (`.gltf`), else
/// left for the GLB's binary chunk.
fn gltf_parts(solids: &[ExportSolid], o: &ExportOptions, inline: bool) -> (String, Vec<u8>) {
    let mut bin: Vec<u8> = vec![];
    let mut views = vec![];
    let mut accessors = vec![];
    let mut meshes = vec![];
    let mut nodes = vec![];
    let mut materials = vec![];
    let mut used: Vec<&str> = vec![];
    // a buffer view over `bytes` (4-byte aligned) for `target`
    let mut view = |bin: &mut Vec<u8>, bytes: &[u8], target: u32| -> usize {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let at = bin.len();
        bin.extend_from_slice(bytes);
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{at},\"byteLength\":{},\"target\":{target}}}", bytes.len()));
        views.len() - 1
    };
    for (i, s) in solids.iter().enumerate() {
        let prim = primitive(s, o);
        if prim.indices.is_empty() {
            continue;
        }
        let f32s = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let pos = view(&mut bin, &f32s(&prim.positions.concat()), 34962);
        let nor = view(&mut bin, &f32s(&prim.normals.concat()), 34962);
        let tex = view(&mut bin, &f32s(&prim.uvs.concat()), 34962);
        let idx = view(&mut bin, &prim.indices.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), 34963);
        let (lo, hi) = prim.bounds();
        let n = prim.positions.len();
        let a = accessors.len();
        accessors.push(format!(
            "{{\"bufferView\":{pos},\"componentType\":5126,\"count\":{n},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}",
            jn(f64::from(lo[0])),
            jn(f64::from(lo[1])),
            jn(f64::from(lo[2])),
            jn(f64::from(hi[0])),
            jn(f64::from(hi[1])),
            jn(f64::from(hi[2]))
        ));
        accessors.push(format!("{{\"bufferView\":{nor},\"componentType\":5126,\"count\":{n},\"type\":\"VEC3\"}}"));
        accessors.push(format!("{{\"bufferView\":{tex},\"componentType\":5126,\"count\":{n},\"type\":\"VEC2\"}}"));
        accessors.push(format!("{{\"bufferView\":{idx},\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}", prim.indices.len()));
        // its material
        let m = &s.material;
        let (metallic, rough) = pbr(m);
        let c = s.color.map(linear);
        let mut ext = vec![];
        let t = transmission(m);
        if t > 0.0 {
            ext.push(format!("\"KHR_materials_transmission\":{{\"transmissionFactor\":{}}}", jn(t)));
            used.push("KHR_materials_transmission");
            if let Some(ior) = m.ior(None) {
                ext.push(format!("\"KHR_materials_ior\":{{\"ior\":{}}}", jn(ior)));
                used.push("KHR_materials_ior");
            }
        }
        let mut emissive = String::new();
        if m.emission > 0.0 {
            let e = m.emission.min(1.0);
            emissive = format!(",\"emissiveFactor\":[{},{},{}]", jn(c[0] * e), jn(c[1] * e), jn(c[2] * e));
            if m.emission > 1.0 {
                ext.push(format!("\"KHR_materials_emissive_strength\":{{\"emissiveStrength\":{}}}", jn(m.emission)));
                used.push("KHR_materials_emissive_strength");
            }
        }
        let ext = if ext.is_empty() { String::new() } else { format!(",\"extensions\":{{{}}}", ext.join(",")) };
        materials.push(format!(
            "{{\"name\":{},\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},1],\"metallicFactor\":{},\"roughnessFactor\":{}}}{emissive},\"doubleSided\":{}{ext}}}",
            js(&s.name),
            jn(c[0]),
            jn(c[1]),
            jn(c[2]),
            jn(metallic),
            jn(rough),
            !s.mesh.closed
        ));
        let mi = materials.len() - 1;
        meshes.push(format!(
            "{{\"name\":{},\"primitives\":[{{\"attributes\":{{\"POSITION\":{},\"NORMAL\":{},\"TEXCOORD_0\":{}}},\"indices\":{},\"material\":{mi}}}]}}",
            js(&s.name),
            a,
            a + 1,
            a + 2,
            a + 3
        ));
        nodes.push(format!("{{\"name\":{},\"mesh\":{}}}", js(if s.name.is_empty() { "solid" } else { &s.name }), meshes.len() - 1));
        let _ = i;
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    used.sort_unstable();
    used.dedup();
    let used =
        if used.is_empty() { String::new() } else { format!(",\"extensionsUsed\":[{}]", used.iter().map(|u| js(u)).collect::<Vec<_>>().join(",")) };
    let buffer = if bin.is_empty() {
        String::new()
    } else if inline {
        format!(",\"buffers\":[{{\"byteLength\":{},\"uri\":\"data:application/octet-stream;base64,{}\"}}]", bin.len(), base64(&bin))
    } else {
        format!(",\"buffers\":[{{\"byteLength\":{}}}]", bin.len())
    };
    let list = |v: &[String]| v.join(",");
    let scene_nodes: Vec<String> = (0..nodes.len()).map(|i| i.to_string()).collect();
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"Splinx\"}}{used},\"scene\":0,\"scenes\":[{{\"nodes\":[{}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}]{buffer}}}",
        scene_nodes.join(","),
        list(&nodes),
        list(&meshes),
        list(&materials),
        list(&accessors),
        list(&views)
    );
    (json, bin)
}

/// The solids as a glTF 2.0 document with its buffer inline (a `.gltf` file that stands alone).
pub fn to_gltf(solids: &[ExportSolid], o: &ExportOptions) -> String {
    gltf_parts(solids, o, true).0
}

/// The solids as binary glTF (a `.glb` file): a 12-byte header, the JSON chunk and the binary chunk.
pub fn to_glb(solids: &[ExportSolid], o: &ExportOptions) -> Vec<u8> {
    let (json, bin) = gltf_parts(solids, o, false);
    let mut j = json.into_bytes();
    while !j.len().is_multiple_of(4) {
        j.push(b' ');
    }
    let total = 12 + 8 + j.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(j.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&j);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extrude;

    /// A 100 × 60 × 20 pt box: an extruded rectangle.
    fn boxed(material: Material) -> ExportSolid {
        let rect = vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 60.0], [0.0, 60.0]]];
        ExportSolid { name: "my box".into(), mesh: extrude(&rect, 20.0, true), color: [0.8, 0.2, 0.2], material, turn: None, pivot: [0.0; 3] }
    }

    fn centre(m: &Mesh) -> V3 {
        let pts: Vec<V3> = m.faces.iter().flat_map(|f| f.contours.iter().flatten().copied()).collect();
        let n = pts.len() as f64;
        [0, 1, 2].map(|k| pts.iter().map(|p| p[k]).sum::<f64>() / n)
    }

    #[test]
    fn a_box_comes_out_closed_wound_outward_with_y_up() {
        let mut b = boxed(Material::default());
        b.pivot = centre(&b.mesh);
        let o = ExportOptions { center: b.pivot, unit: 1.0 };
        let p = primitive(&b, &o);
        assert_eq!(p.indices.len(), 12 * 3, "six faces, two triangles each");
        // every triangle faces away from the box's centre (the origin, now)
        for t in p.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| p.positions[t[k] as usize].map(f64::from));
            let n = cross(sub(b, a), sub(c, a));
            let mid = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            assert!(dot(n, mid) > 0.0, "a triangle faces inward at {mid:?}");
        }
        // the page's top (small y) is up (large y)
        let (lo, hi) = p.bounds();
        assert!((hi[1] - lo[1] - 60.0).abs() < 1e-3 && (hi[0] - lo[0] - 100.0).abs() < 1e-3);
        let top = b.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).fold(f64::MAX, |m, q| m.min(q[1]));
        assert!((f64::from(hi[1]) - (o.center[1] - top)).abs() < 1e-3);
        // a turn is baked in: turned 90° about y, the box's 100 pt width lies along z
        let turned = ExportSolid { turn: Some(Camera { x: 0.0, y: 90.0, z: 0.0, perspective: 30.0 }), ..b.clone() };
        let (lo, hi) = primitive(&turned, &o).bounds();
        assert!((hi[2] - lo[2] - 100.0).abs() < 1e-3, "{lo:?} {hi:?}");
    }

    #[test]
    fn obj_and_mtl_name_one_material_per_solid() {
        let solids = [boxed(Material::of(MaterialKind::Metal)), boxed(Material::of(MaterialKind::Glass))];
        let (obj, mtl) = to_obj(&solids, &ExportOptions { unit: 1.0, ..Default::default() }, "scene.mtl");
        assert!(obj.contains("mtllib scene.mtl") && obj.contains("o my_box\n") && obj.contains("o my_box_2\n"));
        assert_eq!(obj.lines().filter(|l| l.starts_with("f ")).count(), 24);
        // indices run on across objects: the second box's faces start after the first's vertices
        let first_vertices = obj.split("o my_box_2").next().unwrap().lines().filter(|l| l.starts_with("v ")).count();
        let second_first_face = obj.split("o my_box_2").nth(1).unwrap().lines().find(|l| l.starts_with("f ")).unwrap();
        let k: usize = second_first_face[2..].split('/').next().unwrap().parse().unwrap();
        assert!(k > first_vertices, "{k} after {first_vertices}");
        assert!(mtl.contains("newmtl my_box\n") && mtl.contains("Pm 1.000") && mtl.contains("Ni 1.500") && mtl.contains("illum 7"));
    }

    #[test]
    fn gltf_and_glb_hold_the_same_document() {
        let mut lamp = Material::of(MaterialKind::Plastic);
        lamp.emission = 3.0;
        let solids = [boxed(Material::of(MaterialKind::Glass)), boxed(lamp)];
        let o = ExportOptions::default();
        let doc: serde_json::Value = serde_json::from_str(&to_gltf(&solids, &o)).expect("valid JSON");
        assert_eq!(doc["asset"]["version"], "2.0");
        assert_eq!(doc["meshes"].as_array().unwrap().len(), 2);
        let used: Vec<&str> = doc["extensionsUsed"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert!(
            used.contains(&"KHR_materials_transmission") && used.contains(&"KHR_materials_ior") && used.contains(&"KHR_materials_emissive_strength")
        );
        let glass = &doc["materials"][0];
        assert!((glass["extensions"]["KHR_materials_transmission"]["transmissionFactor"].as_f64().unwrap() - 0.86).abs() < 1e-6);
        // the inline buffer decodes to its stated length, and every view and accessor fits in it
        let buf = &doc["buffers"][0];
        let len = buf["byteLength"].as_u64().unwrap() as usize;
        let data = buf["uri"].as_str().unwrap().split(',').nth(1).unwrap();
        assert!(data.len().is_multiple_of(4));
        assert!((data.len() / 4 * 3).abs_diff(len) <= 2);
        for v in doc["bufferViews"].as_array().unwrap() {
            assert!(v["byteOffset"].as_u64().unwrap() as usize + v["byteLength"].as_u64().unwrap() as usize <= len);
        }
        // metres: a 100 pt box is 35.3 mm wide
        let pos = &doc["accessors"][0];
        let w = pos["max"][0].as_f64().unwrap() - pos["min"][0].as_f64().unwrap();
        assert!((w - 100.0 * METRES_PER_POINT).abs() < 1e-6, "{w}");
        // GLB: header, a JSON chunk with the same document (no URI), the binary chunk
        let glb = to_glb(&solids, &o);
        assert_eq!(&glb[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
        let jl = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        assert_eq!(&glb[16..20], b"JSON");
        let j: serde_json::Value = serde_json::from_slice(&glb[20..20 + jl]).unwrap();
        assert!(j["buffers"][0].get("uri").is_none());
        assert_eq!(&glb[20 + jl + 4..20 + jl + 8], b"BIN\0");
        assert_eq!(u32::from_le_bytes(glb[20 + jl..24 + jl].try_into().unwrap()) as u64, j["buffers"][0]["byteLength"].as_u64().unwrap());
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
    }
}
