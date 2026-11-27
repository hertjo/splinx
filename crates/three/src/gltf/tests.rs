#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};

use super::space::{self, Axes};
use super::*;

/// Builds a glTF's binary buffer, buffer views and accessors.
#[derive(Default)]
struct B {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl B {
    fn view(&mut self, bytes: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()}));
        self.bin.extend_from_slice(bytes);
        self.views.len() - 1
    }

    fn f32s(&mut self, data: &[f32], ty: &str) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes);
        let width = match ty {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        self.accessors.push(json!({"bufferView": view, "componentType": 5126, "count": data.len() / width, "type": ty}));
        self.accessors.len() - 1
    }

    fn u16s(&mut self, data: &[u16]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes);
        self.accessors.push(json!({"bufferView": view, "componentType": 5123, "count": data.len(), "type": "SCALAR"}));
        self.accessors.len() - 1
    }

    /// The document as a GLB, `extra` merged into its JSON.
    fn glb(&self, extra: Value) -> Vec<u8> {
        let mut j = json!({
            "asset": {"version": "2.0"},
            "buffers": [{"byteLength": self.bin.len()}],
            "bufferViews": self.views,
            "accessors": self.accessors,
        });
        for (k, v) in extra.as_object().unwrap() {
            j[k] = v.clone();
        }
        glb(&j, &self.bin)
    }
}

fn glb(j: &Value, bin: &[u8]) -> Vec<u8> {
    let mut js = serde_json::to_vec(j).unwrap();
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    let mut b = bin.to_vec();
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    let total = 12 + 8 + js.len() + 8 + b.len();
    let mut out = vec![];
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&js);
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&b);
    out
}

fn none(_: &str) -> Option<Vec<u8>> {
    None
}

/// A unit cube's 8 corners and 12 triangles, wound counter-clockwise seen from outside (glTF's front faces).
fn cube() -> (Vec<f32>, Vec<u16>) {
    let p = vec![-0.5, -0.5, -0.5, 0.5, -0.5, -0.5, 0.5, 0.5, -0.5, -0.5, 0.5, -0.5, -0.5, -0.5, 0.5, 0.5, -0.5, 0.5, 0.5, 0.5, 0.5, -0.5, 0.5, 0.5];
    let i = vec![0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 6, 2, 3, 7, 6, 0, 4, 7, 0, 7, 3, 1, 2, 6, 1, 6, 5];
    (p, i)
}

fn cube_glb(nodes: Value, extra: Value) -> Vec<u8> {
    let mut b = B::default();
    let (p, i) = cube();
    let pos = b.f32s(&p, "VEC3");
    let idx = b.u16s(&i);
    let mut j = json!({
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "meshes": [{"name": "Cube", "primitives": [{"attributes": {"POSITION": pos}, "indices": idx, "material": 0}]}],
        "materials": [{"name": "Red", "pbrMetallicRoughness": {"baseColorFactor": [1.0, 0.0, 0.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.4}}],
    });
    for (k, v) in extra.as_object().unwrap() {
        j[k] = v.clone();
    }
    b.glb(j)
}

#[test]
fn a_cube_in_a_glb_is_read_with_its_material() {
    let g = Gltf::parse(&cube_glb(json!([{"name": "Box", "mesh": 0}]), json!({})), &none).unwrap();
    assert_eq!(g.nodes[0].name, "Box");
    assert_eq!(g.roots, vec![0]);
    let p = &g.meshes[0].primitives[0];
    assert_eq!((p.positions.len(), p.triangles.len()), (8, 12));
    assert_eq!(p.positions[6], [0.5, 0.5, 0.5]);
    assert!(bake::watertight(&p.positions, &p.triangles));
    let m = &g.materials[0];
    assert_eq!((m.name.as_str(), m.base, m.metallic, m.roughness), ("Red", [1.0, 0.0, 0.0, 1.0], 0.0, 0.4));
    let look = bake::look(m);
    assert_eq!(look.kind, crate::MaterialKind::Plastic);
    assert!((look.color[0] - 1.0).abs() < 1e-9 && look.color[1] == 0.0);
}

#[test]
fn a_gltf_with_a_data_uri_and_one_with_a_file_beside_it() {
    let (p, _) = cube();
    let bytes: Vec<u8> = p[..9].iter().flat_map(|v| v.to_le_bytes()).collect();
    let doc = |uri: &str| {
        json!({
            "asset": {"version": "2.0"},
            "buffers": [{"uri": uri, "byteLength": bytes.len()}],
            "bufferViews": [{"buffer": 0, "byteLength": bytes.len()}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "nodes": [{"mesh": 0}],
        })
    };
    let b64 = {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bytes.chunks(3) {
            let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
            for k in 0..=c.len() {
                s.push(A[((n >> (18 - 6 * k)) & 63) as usize] as char);
            }
            for _ in c.len()..3 {
                s.push('=');
            }
        }
        s
    };
    let embedded = serde_json::to_vec(&doc(&format!("data:application/octet-stream;base64,{b64}"))).unwrap();
    let g = Gltf::parse(&embedded, &none).unwrap();
    assert_eq!(g.meshes[0].primitives[0].triangles, vec![[0, 1, 2]]);
    assert_eq!(g.meshes[0].primitives[0].positions[1], [0.5, -0.5, -0.5]);
    // a file beside it, by a percent-encoded name
    let external = serde_json::to_vec(&doc("my%20mesh.bin")).unwrap();
    let g = Gltf::parse(&external, &|p: &str| (p == "my mesh.bin").then(|| bytes.clone())).unwrap();
    assert_eq!(g.meshes[0].primitives[0].positions.len(), 3);
    // files outside its folder are never asked for
    for uri in ["../secret.bin", "/etc/passwd", "C:/x.bin", "http://example.com/a.bin"] {
        let asked = std::cell::Cell::new(false);
        let g = Gltf::parse(&serde_json::to_vec(&doc(uri)).unwrap(), &|_: &str| {
            asked.set(true);
            None
        })
        .unwrap();
        assert!(!asked.get(), "{uri}");
        assert!(g.meshes[0].primitives.is_empty() && !g.warnings.is_empty(), "{uri}");
    }
}

#[test]
fn strips_fans_sparse_and_quantized_accessors() {
    let mut b = B::default();
    // a strip of 4 vertices: two triangles both facing +z
    let pos = b.f32s(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0], "VEC3");
    // a fan round vertex 0
    let fan = b.f32s(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0], "VEC3");
    // sparse: base positions with vertex 2 replaced
    let base = b.f32s(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 9.0, 9.0, 9.0], "VEC3");
    let si = b.view(&2u16.to_le_bytes());
    let sv = b.view(&[0.0f32, 1.0, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
    let mut acc = b.accessors[base].clone();
    acc["sparse"] = json!({"count": 1, "indices": {"bufferView": si, "componentType": 5123}, "values": {"bufferView": sv}});
    b.accessors.push(acc);
    let sparse = b.accessors.len() - 1;
    // KHR_mesh_quantization: normalized i16 positions
    let q = b.view(&[0i16, 0, 0, 0, 32767, 0, 0, 0, -32767, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
    b.accessors.push(json!({"bufferView": q, "byteStride": 8, "componentType": 5122, "normalized": true, "count": 3, "type": "VEC3"}));
    b.views[q]["byteStride"] = json!(8);
    let quant = b.accessors.len() - 1;
    let g = Gltf::parse(
        &b.glb(json!({
            "meshes": [
                {"primitives": [{"attributes": {"POSITION": pos}, "mode": 5}]},
                {"primitives": [{"attributes": {"POSITION": fan}, "mode": 6}]},
                {"primitives": [{"attributes": {"POSITION": sparse}}]},
                {"primitives": [{"attributes": {"POSITION": quant}}]},
                {"primitives": [{"attributes": {"POSITION": pos}, "mode": 1}]},
            ],
            "nodes": [{"mesh": 0}, {"mesh": 1}, {"mesh": 2}, {"mesh": 3}, {"mesh": 4}],
        })),
        &none,
    )
    .unwrap();
    let normal = |p: &Primitive, t: [usize; 3]| {
        let (a, b, c) = (p.positions[t[0]], p.positions[t[1]], p.positions[t[2]]);
        let (u, v) = (crate::sub(b, a), crate::sub(c, a));
        u[0] * v[1] - u[1] * v[0]
    };
    let strip = &g.meshes[0].primitives[0];
    assert_eq!(strip.triangles.len(), 2);
    let signs: Vec<bool> = strip.triangles.iter().map(|t| normal(strip, *t) > 0.0).collect();
    assert_eq!(signs[0], signs[1], "a strip's triangles all face one way: {:?}", strip.triangles);
    let fan = &g.meshes[1].primitives[0];
    assert_eq!(fan.triangles.len(), 2);
    assert!(fan.triangles.iter().all(|t| normal(fan, *t) > 0.0 && t.contains(&0)));
    assert_eq!(g.meshes[2].primitives[0].positions[2], [0.0, 1.0, 0.0], "sparse value substituted");
    let qp = &g.meshes[3].primitives[0].positions;
    assert!((qp[1][0] - 1.0).abs() < 1e-9 && (qp[2][0] + 1.0).abs() < 1e-9, "{qp:?}");
    assert!(g.meshes[4].primitives.is_empty() && g.warnings.iter().any(|w| w.contains("lines")));
}

#[test]
fn bad_indices_and_ranges_are_refused_per_primitive() {
    let mut b = B::default();
    let pos = b.f32s(&[0.0; 9], "VEC3");
    let idx = b.u16s(&[0, 1, 7]);
    let mut over = b.accessors[pos].clone();
    over["count"] = json!(1000);
    b.accessors.push(over);
    let g = Gltf::parse(
        &b.glb(json!({
            "meshes": [{"primitives": [{"attributes": {"POSITION": pos}, "indices": idx}, {"attributes": {"POSITION": 2}}]}],
            "nodes": [{"mesh": 0}],
        })),
        &none,
    )
    .unwrap();
    assert!(g.meshes[0].primitives.is_empty());
    assert!(g.warnings.iter().any(|w| w.contains("out of range")), "{:?}", g.warnings);
    assert!(g.warnings.iter().any(|w| w.contains("runs past")), "{:?}", g.warnings);
}

#[test]
fn hierarchies_must_be_trees_and_not_too_deep() {
    let mk = |nodes: Value| Gltf::parse(&serde_json::to_vec(&json!({"asset": {"version": "2.0"}, "nodes": nodes})).unwrap(), &none);
    assert!(mk(json!([{"children": [1]}, {"children": [0]}])).is_err(), "a loop");
    assert!(mk(json!([{"children": [0]}])).is_err(), "its own child");
    assert!(mk(json!([{"children": [2]}, {"children": [2]}, {}])).is_err(), "two parents");
    assert!(mk(json!([{"children": [5]}])).is_err(), "a missing child");
    let deep: Vec<Value> = (0..80).map(|i| if i < 79 { json!({"children": [i + 1]}) } else { json!({}) }).collect();
    assert!(mk(Value::Array(deep)).is_err(), "too deep");
    let ok: Vec<Value> = (0..40).map(|i| if i < 39 { json!({"children": [i + 1], "translation": [1, 0, 0]}) } else { json!({}) }).collect();
    let g = mk(Value::Array(ok)).unwrap();
    assert_eq!(g.roots, vec![0]);
    assert!((g.nodes[39].world[12] - 39.0).abs() < 1e-9, "world = the chain's translations summed");
    assert!(Gltf::parse(br#"{"asset": {"version": "1.0"}}"#, &none).is_err());
    assert!(Gltf::parse(b"glTF\x01\0\0\0", &none).is_err());
}

#[test]
fn compressed_files_are_refused_with_a_hint() {
    let j = json!({"asset": {"version": "2.0"}, "extensionsRequired": ["KHR_draco_mesh_compression"]});
    let e = Gltf::parse(&serde_json::to_vec(&j).unwrap(), &none).unwrap_err();
    assert!(e.contains("Compression off"), "{e}");
}

/// A child's world transform is its parent's times its own: a point of the child's mesh lands where T·R·S of the
/// parent, then the child, take it.
#[test]
fn world_transforms_follow_the_hierarchy() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let g = Gltf::parse(
        &cube_glb(
            json!([
                {"name": "Parent", "translation": [10, 0, 0], "rotation": [0, half, 0, half], "children": [1]},
                {"name": "Child", "mesh": 0, "translation": [0, 0, 2], "scale": [2, 2, 2]},
            ]),
            json!({}),
        ),
        &none,
    )
    .unwrap();
    // the child's corner (0.5, 0.5, 0.5): scaled (1, 1, 1), moved (1, 1, 3), turned 90° about y (3, 1, −1), moved (13, 1, −1)
    let q = space::point(&g.nodes[1].world, [0.5, 0.5, 0.5]);
    for (a, b) in q.iter().zip([13.0, 1.0, -1.0]) {
        assert!((a - b).abs() < 1e-9, "{q:?}");
    }
    let (lo, hi) = g.bounds().unwrap();
    assert!((lo[0] - 11.0).abs() < 1e-9 && (hi[0] - 13.0).abs() < 1e-9 && (hi[1] - 1.0).abs() < 1e-9, "{lo:?} {hi:?}");
    // a matrix node splits into the same TRS
    let (trs, err) = space::decompose(&g.nodes[0].local);
    assert!(err < 1e-12 && (trs.r[1] - half).abs() < 1e-9 && (trs.t[0] - 10.0).abs() < 1e-12);
}

/// glTF's up (+Y) is the stage's up (+z) and the page's up (−y); its front (+Z) comes towards the stage's front (+y,
/// down the page) and towards the viewer of a page scene. Both maps mirror (det −1), and a rotation stays a rotation.
#[test]
fn axes_put_up_up_and_mirror_once() {
    assert_eq!(Axes::Stage.map([1.0, 2.0, 3.0]), [1.0, 3.0, 2.0]);
    assert_eq!(Axes::Page.map([1.0, 2.0, 3.0]), [1.0, -2.0, 3.0]);
    for a in [Axes::Stage, Axes::Page] {
        assert!((space::det3(&a.matrix()) + 1.0).abs() < 1e-12);
        let r = space::quat_m3(space::quat_unit([0.3, -0.2, 0.5, 0.8]));
        let rs = a.rotation(&r);
        assert!((space::det3(&rs) - 1.0).abs() < 1e-9, "a proper rotation");
        // rotating then mapping = mapping then rotating the mapped way
        let p = [0.4, -1.2, 2.0];
        let (x, y) = (a.map(space::apply3(&r, p)), space::apply3(&rs, a.map(p)));
        assert!(x.iter().zip(y).all(|(a, b)| (a - b).abs() < 1e-12));
    }
}

#[test]
fn turns_and_stage_angles_read_back() {
    for t in [[10.0, 20.0, 30.0], [-70.0, 45.0, 170.0], [0.0, -89.0, 0.0], [120.0, 10.0, -45.0]] {
        let back = space::turn_of(&space::turn_matrix(t));
        let (m0, m1) = (space::turn_matrix(t), space::turn_matrix(back));
        assert!((0..3).all(|r| (0..3).all(|c| (m0[r][c] - m1[r][c]).abs() < 1e-9)), "{t:?} → {back:?}");
        let s = space::stage_matrix(t[0], t[1], t[2]);
        let b = space::stage_angles(&s);
        let s2 = space::stage_matrix(b[0], b[1], b[2]);
        assert!((0..3).all(|r| (0..3).all(|c| (s[r][c] - s2[r][c]).abs() < 1e-9)), "{t:?} → {b:?}");
        // the scene effect's stage camera: Camera { x, y, z: 0 } spun about the page's normal by rotateZ
        let cam = crate::Camera { x: t[0], y: t[1], z: 0.0, perspective: 0.0 }.spun_about(t[2], true).matrix();
        assert!((0..3).all(|r| (0..3).all(|c| (cam[r][c] - s[r][c]).abs() < 1e-9)), "the effect builds the same view");
    }
}

/// A camera at glTF (0, 1, 5) looking down −Z: on a stage the view shows glTF's +X to the right, +Y up the picture,
/// and the target lies `depth` in front of it.
#[test]
fn a_gltf_camera_becomes_the_stage_camera() {
    let world = space::Trs { t: [0.0, 1.0, 5.0], ..Default::default() }.matrix();
    let c = space::stage_camera(&world, Axes::Stage, 100.0, [300.0, 200.0, 0.0], 5.0);
    assert!((c.distance - 500.0).abs() < 1e-9);
    for (a, b) in c.target.iter().zip([300.0, 200.0, 100.0]) {
        assert!((a - b).abs() < 1e-9, "{:?}", c.target);
    }
    let m = space::stage_matrix(c.turn[0], c.turn[1], c.turn[2]);
    let right = space::apply3(&m, Axes::Stage.map([1.0, 0.0, 0.0]));
    let up = space::apply3(&m, Axes::Stage.map([0.0, 1.0, 0.0]));
    let towards = space::apply3(&m, Axes::Stage.map([0.0, 0.0, 1.0]));
    assert!((right[0] - 1.0).abs() < 1e-9, "right is right: {right:?}");
    assert!((up[1] + 1.0).abs() < 1e-9, "up is up the picture (view y down): {up:?}");
    assert!((towards[2] - 1.0).abs() < 1e-9, "glTF's +Z comes towards the viewer: {towards:?}");
    // a camera turned 30° about Y and tilted down 20°: every scene direction lands where the glTF camera sees it
    let r = space::mul3(
        &space::quat_m3([0.0, (15f64).to_radians().sin(), 0.0, (15f64).to_radians().cos()]),
        &space::quat_m3([(-10f64).to_radians().sin(), 0.0, 0.0, (-10f64).to_radians().cos()]),
    );
    let q = space::m3_quat(&r);
    let world = space::Trs { t: [2.0, 3.0, 4.0], r: q, s: [1.0; 3] }.matrix();
    let c = space::stage_camera(&world, Axes::Stage, 1.0, [0.0; 3], 3.0);
    let m = space::stage_matrix(c.turn[0], c.turn[1], c.turn[2]);
    for d in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.3, -0.4, 0.8]] {
        // the camera's own view of d: Rcᵀ d, its y flipped
        let cam = space::apply3(&space::transpose3(&r), d);
        let v = space::apply3(&m, Axes::Stage.map(d));
        assert!((v[0] - cam[0]).abs() < 1e-9 && (v[1] + cam[1]).abs() < 1e-9 && (v[2] - cam[2]).abs() < 1e-9, "{d:?}: {v:?} vs {cam:?}");
    }
}

#[test]
fn light_angles_follow_the_key_lights_convention() {
    let id = space::stage_matrix(0.0, 0.0, 0.0);
    let (a, h) = space::light_angles(&id, [0.0, 0.0, 1.0]);
    assert!((h - 90.0).abs() < 1e-9, "straight from the viewer: {a} {h}");
    let (a, h) = space::light_angles(&id, [-1.0, -1.0, 0.0]);
    assert!((a - 135.0).abs() < 1e-9 && h.abs() < 1e-9, "upper left: {a} {h}");
}

fn sampler(times: &[f64], values: &[f64], width: usize, i: Interpolation) -> Sampler {
    Sampler { times: times.to_vec(), values: values.to_vec(), width, interpolation: i }
}

#[test]
fn samplers_match_the_specification() {
    let lin = sampler(&[0.0, 1.0, 3.0], &[0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 20.0, 0.0], 3, Interpolation::Linear);
    assert_eq!(lin.at(-1.0, false), vec![0.0, 0.0, 0.0], "before the first key: the first value");
    assert_eq!(lin.at(0.5, false), vec![5.0, 0.0, 0.0]);
    assert_eq!(lin.at(2.0, false), vec![10.0, 10.0, 0.0]);
    assert_eq!(lin.at(9.0, false), vec![10.0, 20.0, 0.0], "after the last: the last");
    let step = Sampler { interpolation: Interpolation::Step, ..lin.clone() };
    assert_eq!(step.at(0.99, false), vec![0.0, 0.0, 0.0]);
    assert_eq!(step.at(1.0, false), vec![10.0, 0.0, 0.0]);
    // a cubic Hermite: p0 = 0, p1 = 1 over 2 s, out-tangent of key 0 = 1/s, in-tangent of key 1 = 0
    // at u = ½: h00 p0 + h10 Δt m0 + h01 p1 + h11 Δt m1 = 0 + ⅛·2·1 + ½·1 + 0 = 0.75
    let cub = sampler(&[0.0, 2.0], &[0.0, 0.0, 1.0, 0.0, 1.0, 0.0], 1, Interpolation::CubicSpline);
    assert!((cub.at(1.0, false)[0] - 0.75).abs() < 1e-12);
    assert_eq!(cub.at(2.0, false), vec![1.0]);
    // rotations slerp: half way from the identity to 90° about y is 45°
    let (s, c) = (std::f64::consts::FRAC_PI_4.sin(), std::f64::consts::FRAC_PI_4.cos());
    let rot = sampler(&[0.0, 1.0], &[0.0, 0.0, 0.0, 1.0, 0.0, s, 0.0, c], 4, Interpolation::Linear);
    let q = rot.at(0.5, true);
    let half = (std::f64::consts::PI / 8.0).sin();
    assert!((q[1] - half).abs() < 1e-12 && (q[3] - (std::f64::consts::PI / 8.0).cos()).abs() < 1e-12, "{q:?}");
    assert!(!sampler(&[1.0, 0.0], &[0.0, 0.0], 1, Interpolation::Linear).valid(), "times must increase");
    assert!(!sampler(&[0.0, 1.0], &[0.0], 1, Interpolation::Linear).valid(), "enough values");
}

#[test]
fn an_animation_moves_a_node_and_its_children() {
    let mut b = B::default();
    let (p, i) = cube();
    let pos = b.f32s(&p, "VEC3");
    let idx = b.u16s(&i);
    let times = b.f32s(&[0.0, 2.0], "SCALAR");
    let moves = b.f32s(&[0.0, 0.0, 0.0, 4.0, 0.0, 0.0], "VEC3");
    let g = Gltf::parse(
        &b.glb(json!({
            "meshes": [{"primitives": [{"attributes": {"POSITION": pos}, "indices": idx}]}],
            "nodes": [{"name": "Arm", "children": [1]}, {"name": "Hand", "mesh": 0, "translation": [0, 1, 0]}],
            "animations": [{"name": "Wave", "samplers": [{"input": times, "output": moves}], "channels": [{"sampler": 0, "target": {"node": 0, "path": "translation"}}, {"sampler": 7, "target": {"node": 0, "path": "scale"}}]}],
        })),
        &none,
    )
    .unwrap();
    let a = &g.animations[0];
    assert_eq!((a.name.as_str(), a.channels.len(), a.duration()), ("Wave", 1, 2.0));
    assert!(g.warnings.iter().any(|w| w.contains("Wave")), "the broken channel is reported");
    assert!(g.moved_by(1, a) && !g.curved(1, a));
    assert_eq!(g.key_times(1, a), vec![0.0, 2.0]);
    let w = g.world_at(1, Some(a), 1.0);
    assert!((w[12] - 2.0).abs() < 1e-9 && (w[13] - 1.0).abs() < 1e-9, "the hand follows the arm half way");
}

#[test]
fn a_skinned_mesh_is_posed_at_rest_and_morph_weights_apply() {
    let mut b = B::default();
    let pos = b.f32s(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], "VEC3");
    let j = b.view(&[0u8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    b.accessors.push(json!({"bufferView": j, "componentType": 5121, "count": 3, "type": "VEC4"}));
    let joints = b.accessors.len() - 1;
    let weights = b.f32s(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0], "VEC4");
    let target = b.f32s(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0], "VEC3");
    let g = Gltf::parse(
        &b.glb(json!({
            "meshes": [{"primitives": [{"attributes": {"POSITION": pos, "JOINTS_0": joints, "WEIGHTS_0": weights}, "targets": [{"POSITION": target}]}], "weights": [0.5]}],
            "skins": [{"joints": [1, 2]}],
            "nodes": [{"mesh": 0, "skin": 0}, {"translation": [0, 0, 0]}, {"translation": [10, 0, 0]}],
        })),
        &none,
    )
    .unwrap();
    let (p, world) = g.rest_positions(0, &g.meshes[0].primitives[0]);
    assert!(world);
    // morphed z + 0.5 first; vertex 1 follows joint 1 (moved 10 along x); vertex 2 has only weight 0.5 on joint 0
    assert_eq!(p[0], [0.0, 0.0, 0.5]);
    assert_eq!(p[1], [11.0, 0.0, 0.5]);
    assert_eq!(p[2], [0.0, 1.0, 0.5]);
}

#[test]
fn cameras_lights_and_materials_with_extensions() {
    let g = Gltf::parse(
        &cube_glb(
            json!([{"mesh": 0, "children": [1, 2]}, {"camera": 0}, {"extensions": {"KHR_lights_punctual": {"light": 1}}}]),
            json!({
                "cameras": [{"type": "perspective", "perspective": {"yfov": 0.6, "aspectRatio": 1.5, "znear": 0.1}}, {"name": "Top", "type": "orthographic", "orthographic": {"xmag": 2, "ymag": 1, "znear": 0, "zfar": 10}}],
                "extensions": {"KHR_lights_punctual": {"lights": [{"type": "directional", "intensity": 3}, {"name": "Bulb", "type": "spot", "color": [1, 0.5, 0], "intensity": 80, "spot": {"outerConeAngle": 0.5}}]}},
                "materials": [{"name": "Glass", "doubleSided": true, "alphaMode": "BLEND", "emissiveFactor": [1, 1, 0], "normalTexture": {"index": 0, "scale": 0.5}, "occlusionTexture": {"index": 0, "strength": 0.25},
                    "pbrMetallicRoughness": {"baseColorFactor": [0.2, 0.2, 0.2, 0.5], "metallicFactor": 0},
                    "extensions": {"KHR_materials_transmission": {"transmissionFactor": 0.9}, "KHR_materials_ior": {"ior": 1.33}, "KHR_materials_emissive_strength": {"emissiveStrength": 4}, "KHR_materials_clearcoat": {}}}],
            }),
        ),
        &none,
    )
    .unwrap();
    assert_eq!(g.nodes[1].camera, Some(0));
    assert_eq!(g.cameras[0].projection, Projection::Perspective { yfov: 0.6, aspect: Some(1.5) });
    assert_eq!(g.cameras[1].projection, Projection::Orthographic { xmag: 2.0, ymag: 1.0 });
    assert_eq!(g.nodes[2].light, Some(1));
    assert_eq!(g.lights[1].name, "Bulb");
    assert_eq!(g.lights[1].kind, LightKind::Spot { inner: 0.0, outer: 0.5 });
    let m = &g.materials[0];
    assert_eq!((m.transmission, m.ior, m.emissive_strength, m.double_sided, m.alpha_mode), (0.9, 1.33, 4.0, true, AlphaMode::Blend));
    assert!(m.ignored.iter().any(|i| i == "KHR_materials_clearcoat"));
    // normal and occlusion maps are read, with their scale and strength (the cube file has no textures array: no
    // texture 0, so no references)
    assert!(!m.ignored.iter().any(|i| i.contains("normal") || i.contains("occlusion")), "{:?}", m.ignored);
    assert_eq!((m.normal_scale, m.occlusion_strength), (0.5, 0.25));
    let look = bake::look(m);
    assert_eq!(look.kind, crate::MaterialKind::Water);
    assert!((look.emission - 4.0).abs() < 1e-12);
    assert!(look.color[2] < 1e-9 && look.color[0] > 0.99, "the glow outshines the grey: the colour is its hue {:?}", look.color);
}

#[test]
fn texture_transforms_map_uvs() {
    let t = texture_ref(
        &json!({"index": 0, "extensions": {"KHR_texture_transform": {"offset": [0.5, 0], "scale": [2, 2], "rotation": std::f64::consts::FRAC_PI_2}}}),
        1,
    )
    .unwrap();
    // scaled (2, 0), turned 90° as the extension turns ([cos sin; −sin cos]: (2, 0) → (0, −2)), moved by (0.5, 0)
    let q = t.map([1.0, 0.0]);
    assert!((q[0] - 0.5).abs() < 1e-12 && (q[1] + 2.0).abs() < 1e-12, "{q:?}");
    assert_eq!(Wrap::Repeat.apply(1.25), 0.25);
    assert_eq!(Wrap::Mirror.apply(1.25), 0.75);
    assert_eq!(Wrap::Clamp.apply(1.25), 1.0);
}

#[test]
fn a_primitive_stored_as_ply_reads_back_as_a_model() {
    let pos = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let uvs = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    let colors = vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.004]];
    let bytes = bake::ply(&pos, &[[0, 1, 2]], Some(&uvs), Some(&colors));
    let m = crate::Model::parse(&bytes).unwrap();
    assert_eq!(m.positions, pos);
    assert_eq!(m.triangles, vec![[0, 1, 2]]);
    // v turned up, as model files store it
    assert_eq!(m.uvs.unwrap()[0], [[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]);
    let c = m.colors.unwrap();
    assert!((c[2][2] - 0.004).abs() < 1e-6, "dark colours stay 0–1 (floats): {c:?}");
    assert!(!bake::watertight(&pos, &[[0, 1, 2]]));
}

#[test]
fn metal_and_roughness_average_over_the_surface_used() {
    // 2×1: left texel metal (blue 255) and smooth, right texel plastic and rough (green 255)
    let rgba = [0, 0, 255, 255, 0, 255, 0, 255];
    let px = bake::Pixels { width: 2, height: 1, rgba: &rgba };
    // a triangle on the left half only: all metal, smooth
    let left = [[0.0, 0.0], [0.5, 0.0], [0.0, 1.0]];
    let (m, r) = bake::metal_rough(Some(&left), &[[0, 1, 2]], &px, [Wrap::Clamp; 2]).unwrap();
    assert!((m - 1.0).abs() < 1e-9 && r.abs() < 1e-9, "{m} {r}");
    // without coordinates: the whole image's mean
    let (m, r) = bake::metal_rough(None, &[], &px, [Wrap::Clamp; 2]).unwrap();
    assert!((m - 0.5).abs() < 1e-9 && (r - 0.5).abs() < 1e-9);
    // an emissive texture's colour, in linear light: black on the left, white on the right
    let glow = [0, 0, 0, 255, 255, 255, 255, 255];
    let px = bake::Pixels { width: 2, height: 1, rgba: &glow };
    assert!(bake::mean_color(Some(&left), &[[0, 1, 2]], &px, [Wrap::Clamp; 2]).unwrap()[0].abs() < 1e-9, "the left half is dark");
    assert!((bake::mean_color(None, &[], &px, [Wrap::Clamp; 2]).unwrap()[1] - 0.5).abs() < 1e-9);
}

#[test]
fn textures_average_into_vertex_colours() {
    // 4×1: two red texels then two blue ones
    let rgba = [255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255];
    let px = bake::Pixels { width: 4, height: 1, rgba: &rgba };
    let uvs = [[0.1, 0.5], [0.9, 0.5], [0.5, 0.5]];
    let c = bake::texture_colors(&uvs, &[[0, 1, 2]], &px, [Wrap::Repeat; 2]).unwrap();
    assert!(c[0][0] > 0.99 && c[0][2] < 0.01, "{:?}", c[0]);
    assert!(c[1][2] > 0.99 && c[1][0] < 0.01, "{:?}", c[1]);
    // repeat: 1.1 wraps to 0.1 (red)
    let c = bake::texture_colors(&[[1.1, 0.5]], &[], &px, [Wrap::Repeat; 2]).unwrap();
    assert!(c[0][0] > 0.99);
}

mod fuzz {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(400))]
        /// Random bytes, and a valid file with bytes changed or cut short, never panic.
        #[test]
        fn never_panics(junk in proptest::collection::vec(any::<u8>(), 0..512), at in any::<usize>(), byte in any::<u8>(), cut in any::<usize>()) {
            let _ = Gltf::parse(&junk, &none);
            let mut b = cube_glb(json!([{"mesh": 0, "children": [1]}, {"camera": 0, "translation": [0, 0, 3]}]), json!({"cameras": [{"type": "perspective", "perspective": {"yfov": 0.7}}]}));
            let n = b.len();
            b[at % n] = byte;
            let _ = Gltf::parse(&b, &none).map(|g| (g.bounds(), g.shown()));
            let _ = Gltf::parse(&b[..cut % n], &none);
        }

        /// Wild numbers in the JSON (counts, offsets, strides, indices) are refused or capped, never trusted.
        #[test]
        fn wild_json_numbers(count in any::<u32>(), off in any::<u32>(), stride in any::<u8>(), idx in any::<u16>()) {
            let mut b = B::default();
            let pos = b.f32s(&[0.0; 9], "VEC3");
            b.accessors[pos]["count"] = json!(count);
            b.accessors[pos]["byteOffset"] = json!(off);
            b.views[0]["byteStride"] = json!(stride);
            let ix = b.u16s(&[0, 1, idx]);
            let _ = Gltf::parse(&b.glb(json!({"meshes": [{"primitives": [{"attributes": {"POSITION": pos}, "indices": ix, "mode": idx % 8}]}], "nodes": [{"mesh": 0}]})), &none);
        }
    }
}

/// The Khronos glTF sample assets (corpus/gltf, pinned; see `cargo xtask corpus`) read without errors, with the
/// meshes, cameras and animations they hold. Skipped when the corpus is absent.
#[test]
fn khronos_samples_read() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/gltf");
    if !root.is_dir() {
        eprintln!("corpus/gltf absent: skipped (cargo xtask corpus --download)");
        return;
    }
    let read = |rel: &str| -> Gltf {
        let path = root.join(rel);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let dir = path.parent().unwrap().to_path_buf();
        Gltf::parse(&bytes, &|p: &str| std::fs::read(dir.join(p)).ok()).unwrap_or_else(|e| panic!("{rel}: {e}"))
    };
    let tris = |g: &Gltf| g.meshes.iter().flat_map(|m| &m.primitives).map(|p| p.triangles.len()).sum::<usize>();
    let g = read("Box/glTF-Binary/Box.glb");
    assert_eq!(tris(&g), 12);
    assert!(g.bounds().is_some());
    let g = read("Box/glTF/Box.gltf");
    assert_eq!(tris(&g), 12);
    let g = read("Box/glTF-Embedded/Box.gltf");
    assert_eq!(tris(&g), 12);
    let g = read("WaterBottle/glTF-Binary/WaterBottle.glb");
    assert!(g.materials[0].metallic_roughness_texture.is_some() && g.materials[0].emissive_texture.is_some());
    assert_eq!(g.images.iter().flatten().count(), 3, "base colour, metallic-roughness and emissive images read");
    let g = read("BoxTextured/glTF-Binary/BoxTextured.glb");
    assert!(g.materials[0].base_texture.is_some());
    assert!(g.images.iter().flatten().next().is_some_and(|i| i.bytes.starts_with(b"\x89PNG")));
    assert!(g.meshes[0].primitives[0].uvs.is_some());
    let g = read("Avocado/glTF-Binary/Avocado.glb");
    assert!(tris(&g) > 500 && g.meshes[0].primitives[0].uvs.is_some());
    let g = read("AnimatedCube/glTF/AnimatedCube.gltf");
    assert_eq!(g.animations.len(), 1);
    assert!(g.animations[0].duration() > 0.0);
    let g = read("Cameras/glTF/Cameras.gltf");
    assert_eq!(g.cameras.len(), 2);
    assert!(g.nodes.iter().filter(|n| n.camera.is_some()).count() >= 2);
    let g = read("SimpleSkin/glTF/SimpleSkin.gltf");
    assert_eq!(g.skins.len(), 1);
    let g = read("InterpolationTest/glTF-Binary/InterpolationTest.glb");
    let kinds: std::collections::HashSet<_> = g.animations.iter().flat_map(|a| a.samplers.iter().map(|s| s.interpolation)).collect();
    assert_eq!(kinds.len(), 3, "STEP, LINEAR and CUBICSPLINE");
    for rel in [
        "SimpleSparseAccessor/glTF/SimpleSparseAccessor.gltf",
        "Triangle/glTF/Triangle.gltf",
        "TriangleWithoutIndices/glTF/TriangleWithoutIndices.gltf",
        "AnimatedTriangle/glTF/AnimatedTriangle.gltf",
        "BoxAnimated/glTF-Binary/BoxAnimated.glb",
        "OrientationTest/glTF-Binary/OrientationTest.glb",
        "TextureCoordinateTest/glTF-Binary/TextureCoordinateTest.glb",
        "TransmissionTest/glTF-Binary/TransmissionTest.glb",
        "MetalRoughSpheres/glTF-Binary/MetalRoughSpheres.glb",
        "Lantern/glTF-Binary/Lantern.glb",
        "WaterBottle/glTF-Binary/WaterBottle.glb",
        "BoomBox/glTF-Binary/BoomBox.glb",
    ] {
        let g = read(rel);
        assert!(tris(&g) > 0, "{rel}");
    }
}

#[test]
fn polar_splits_a_shearing_map_into_a_turn_and_a_symmetric_stretch() {
    // a 40° turn about y after a stretch along a tilted axis: L = R · U
    let r = space::quat_m3([0.0, (20f64).to_radians().sin(), 0.0, (20f64).to_radians().cos()]);
    let u = [[2.0, 0.3, 0.1], [0.3, 1.0, -0.2], [0.1, -0.2, 0.5]];
    let l = space::mul3(&r, &u);
    let (r2, u2) = space::polar(&l).unwrap();
    for i in 0..3 {
        for j in 0..3 {
            assert!((r2[i][j] - r[i][j]).abs() < 1e-9 && (u2[i][j] - u[i][j]).abs() < 1e-9, "{r2:?} {u2:?}");
        }
    }
    assert!((space::det3(&r2) - 1.0).abs() < 1e-12);
    // a mirror has no such split
    assert!(space::polar(&[[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]).is_none());
}
