#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use splinx_doc::NodeId;

use crate::Session;

/// A glTF document built in code: its binary data as a base64 data URI.
#[derive(Default)]
struct B {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl B {
    fn floats(&mut self, data: &[f32], ty: &str, minmax: bool) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": data.len() * 4}));
        self.bin.extend(data.iter().flat_map(|v| v.to_le_bytes()));
        let width = match ty {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            _ => 4,
        };
        let mut a = json!({"bufferView": self.views.len() - 1, "componentType": 5126, "count": data.len() / width, "type": ty});
        if minmax {
            let col = |k: usize| data.iter().skip(k).step_by(width).copied().collect::<Vec<f32>>();
            a["min"] = json!((0..width).map(|k| col(k).into_iter().fold(f32::MAX, f32::min)).collect::<Vec<_>>());
            a["max"] = json!((0..width).map(|k| col(k).into_iter().fold(f32::MIN, f32::max)).collect::<Vec<_>>());
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn indices(&mut self, data: &[u16]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": data.len() * 2}));
        self.bin.extend(data.iter().flat_map(|v| v.to_le_bytes()));
        self.accessors.push(json!({"bufferView": self.views.len() - 1, "componentType": 5123, "count": data.len(), "type": "SCALAR"}));
        self.accessors.len() - 1
    }

    fn gltf(&self, extra: Value) -> Vec<u8> {
        let uri = format!("data:application/octet-stream;base64,{}", splinx_format::base64_encode(&self.bin));
        let mut j = json!({"asset": {"version": "2.0"}, "buffers": [{"uri": uri, "byteLength": self.bin.len()}], "bufferViews": self.views, "accessors": self.accessors});
        for (k, v) in extra.as_object().unwrap() {
            j[k] = v.clone();
        }
        serde_json::to_vec(&j).unwrap()
    }
}

/// A unit cube (counter-clockwise from outside).
fn cube(b: &mut B) -> (usize, usize) {
    let p: Vec<f32> = (0..8)
        .flat_map(|i| [if i & 1 == 0 { -0.5 } else { 0.5 }, if i & 2 == 0 { -0.5 } else { 0.5 }, if i & 4 == 0 { -0.5 } else { 0.5 }])
        .collect();
    let quads = [[0u16, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let idx: Vec<u16> = quads.iter().flat_map(|q| [q[0], q[1], q[2], q[0], q[2], q[3]]).collect();
    (b.floats(&p, "VEC3", true), b.indices(&idx))
}

/// A small scene as Blender would export it: a table (a parent) with a red cube on it and a metal ball-ish cube
/// beside it, a camera, a sun, and a clip that slides the cube 2 m along x and turns it 90° about its vertical.
fn scene_file() -> Vec<u8> {
    let mut b = B::default();
    let (pos, idx) = cube(&mut b);
    let times = b.floats(&[0.0, 2.0], "SCALAR", true);
    let slide = b.floats(&[0.0, 0.5, 0.0, 2.0, 0.5, 0.0], "VEC3", false);
    let (s, c) = (std::f32::consts::FRAC_PI_4.sin(), std::f32::consts::FRAC_PI_4.cos());
    let turn = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, s, 0.0, c], "VEC4", false);
    // camera 6 m in front of the origin, 2 m up, looking at it (tilted down by atan(2/6))
    let tilt = -(2.0f64 / 6.0).atan() / 2.0;
    b.gltf(json!({
        "scene": 0,
        "scenes": [{"nodes": [0, 3, 4]}],
        "nodes": [
            {"name": "Table", "mesh": 0, "children": [1]},
            {"name": "Cube", "mesh": 1, "translation": [0, 0.5, 0], "scale": [0.25, 2.5, 0.5]},
            {"name": "unused"},
            {"name": "Camera", "camera": 0, "translation": [0, 2, 6], "rotation": [tilt.sin(), 0, 0, tilt.cos()]},
            {"name": "Sun", "rotation": [-0.5, 0.5, 0.0, 0.7], "extensions": {"KHR_lights_punctual": {"light": 0}}},
        ],
        "meshes": [
            {"name": "TableMesh", "primitives": [{"attributes": {"POSITION": pos}, "indices": idx, "material": 1}]},
            {"name": "CubeMesh", "primitives": [{"attributes": {"POSITION": pos}, "indices": idx, "material": 0}]},
        ],
        "materials": [
            {"name": "Red", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.05, 0.05, 1], "metallicFactor": 0, "roughnessFactor": 0.4}},
            {"name": "Steel", "pbrMetallicRoughness": {"baseColorFactor": [0.6, 0.6, 0.62, 1], "metallicFactor": 1, "roughnessFactor": 0.25}},
        ],
        "cameras": [{"type": "perspective", "perspective": {"yfov": 0.6, "znear": 0.1}}],
        "extensions": {"KHR_lights_punctual": {"lights": [{"type": "directional", "intensity": 3}]}},
        "animations": [{"name": "Slide", "samplers": [{"input": times, "output": slide}, {"input": times, "output": turn}],
            "channels": [{"sampler": 0, "target": {"node": 1, "path": "translation"}}, {"sampler": 1, "target": {"node": 1, "path": "rotation"}}]}],
    }))
}

fn import(s: &mut Session, bytes: &[u8], extra: Value) -> Value {
    let mut p = json!({"name": "room.gltf", "dataBase64": splinx_format::base64_encode(bytes)});
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    s.execute("threeD.importScene", &p).unwrap()
}

fn new_doc() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
    s
}

fn member<'a>(r: &'a Value, name: &str) -> &'a Value {
    r["members"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap_or_else(|| panic!("no member {name}: {r}"))
}

fn params(s: &Session, id: u64) -> Value {
    let d = &s.doc().unwrap().doc;
    let n = d.node(NodeId(id)).unwrap();
    n.appearance.effects.last().unwrap().params.clone()
}

#[test]
fn a_scene_imports_as_named_members_with_materials_camera_and_light() {
    let mut s = new_doc();
    let r = import(&mut s, &scene_file(), json!({"scale": 100}));
    assert_eq!(r["name"], "room");
    assert_eq!(r["scale"], 100.0);
    // the table holds the cube: a group named after it, the table's own mesh a member of it
    assert_eq!(r["groups"].as_array().unwrap().len(), 1);
    assert_eq!(r["groups"][0]["name"], "Table");
    let table = member(&r, "Table");
    let cube = member(&r, "Cube");
    assert_eq!(cube["source"], "Table/Cube");
    assert_eq!(cube["triangles"], 12);
    let d = &s.doc().unwrap().doc;
    let scene = d.node(NodeId(r["scene"].as_u64().unwrap())).unwrap();
    let sp = &scene.appearance.effects[0].params;
    assert_eq!(sp["stage"], true);
    // the cube stands 0.5 m up at the file's origin
    let origin = [r["origin"][0].as_f64().unwrap(), r["origin"][1].as_f64().unwrap()];
    let cn = d.node(NodeId(cube["id"].as_u64().unwrap())).unwrap();
    let c = cn.geometric_bounds().unwrap().center();
    assert!((c.x - origin[0]).abs() < 1e-6 && (c.y - origin[1]).abs() < 1e-6, "the cube's frame centre is the origin: {c:?} {origin:?}");
    assert!((cn.place3d.unwrap().z - 50.0).abs() < 1e-6, "0.5 m up = 50 pt: {:?}", cn.place3d);
    // its scale (0.25, 2.5, 0.5) on the stage's axes (x, z → y, y → z)
    let cp = params(&s, cube["id"].as_u64().unwrap());
    for (k, want) in [("scaleX", 0.25), ("scaleY", 0.5), ("scaleZ", 2.5)] {
        assert!((cp[k].as_f64().unwrap() - want).abs() < 1e-6, "{k}: {cp}");
    }
    assert_eq!(cp["unit"], 100.0);
    assert_eq!(cp["material"], "plastic");
    assert_eq!(cp["axes"], "stage");
    assert!((cp["roughness"].as_f64().unwrap() - 40.0).abs() < 1e-6);
    let tp = params(&s, table["id"].as_u64().unwrap());
    assert_eq!(tp["material"], "metal");
    // the fill: the base colour in sRGB
    let fill = cn.appearance.fill().unwrap().paint.color().unwrap().to_rgb();
    assert!((f64::from(fill[0]) - 0.906).abs() < 0.01, "{fill:?}");
    // the camera: perspective 0.6 rad; the scene's centre (0, 0.5, 0) lies 1.5 sin a + 6 cos a = 6.17 m down its
    // view (a = atan ⅓, its tilt): the eye that far from the target
    assert!((sp["perspective"].as_f64().unwrap() - 0.6f64.to_degrees()).abs() < 1e-6, "{sp}");
    let eye = sp["eyeDistance"].as_f64().unwrap();
    let a = (1.0f64 / 3.0).atan();
    assert!((eye - 100.0 * (1.5 * a.sin() + 6.0 * a.cos())).abs() < 1e-6, "{eye}");
    // a stage seen straight from the front is tilted 90°; this camera looks down atan ⅓ = 18.4° more steeply
    assert!((sp["rotateX"].as_f64().unwrap() - (90.0 - a.to_degrees())).abs() < 1e-6, "{sp}");
    assert!(sp["rotateY"].as_f64().unwrap().abs() < 1e-6 && sp["rotateZ"].as_f64().unwrap().abs() < 1e-6, "{sp}");
    assert!(sp["lightAngle"].is_number() && sp["lightColor"] == "#ffffff");
    assert_eq!(r["cameras"], json!(["Camera"]));
    assert_eq!(r["animations"], json!(["Slide"]));
    // it draws
    assert!(splinx_render::effects::three_d_art(scene).is_some());
}

/// The clip's keys put the cube where the file's sampler does, at its keys and between them.
#[test]
fn animation_keys_follow_the_files_samplers() {
    let mut s = new_doc();
    let r = import(&mut s, &scene_file(), json!({"scale": 100}));
    assert_eq!(r["animation"]["name"], "Slide");
    assert!(r["animation"]["keys"].as_u64().unwrap() > 0);
    let cube = member(&r, "Cube")["id"].as_u64().unwrap();
    let d = s.doc().unwrap().doc.clone();
    let a = d.animation.as_deref().unwrap();
    assert!(a.duration >= 2.0);
    let rest = d.node(NodeId(cube)).unwrap().geometric_bounds().unwrap().center();
    for t in [0.0, 0.5, 1.0, 1.7, 2.0] {
        let posed = a.frame(&d, a.time(t));
        let n = posed.node(NodeId(cube)).unwrap();
        let c = n.geometric_bounds().unwrap().center();
        // the slide: x from 0 to 2 m: 0 → 200 pt over 2 s
        let want = 200.0 * t / 2.0;
        assert!((c.x - rest.x - want).abs() < 0.05, "t {t}: x {} vs {want}", c.x - rest.x);
        assert!((c.y - rest.y).abs() < 0.05);
        // the turn: 90° about glTF's y (the stage's z) at the end; slerp: linear in angle
        let p = &n.appearance.effects.last().unwrap().params;
        let turn = p["turnZ"].as_f64().unwrap();
        let want = 90.0 * t / 2.0;
        // y up → z up mirrors the turn's sense: its size is what matters here
        assert!((turn.abs() - want).abs() < 0.1, "t {t}: turn {turn} vs {want}");
    }
}

#[test]
fn refresh_keeps_ids_and_native_members() {
    let mut s = new_doc();
    let r = import(&mut s, &scene_file(), json!({"scale": 100}));
    let scene = r["scene"].as_u64().unwrap();
    let cube = member(&r, "Cube")["id"].as_u64().unwrap();
    // a native member added in Splinx
    s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 30, "height": 20})).unwrap();
    let label = s.doc().unwrap().selection.objects[0];
    s.execute("object.moveTo", &json!({"ids": [label.0], "parent": scene})).ok();
    let r2 = import(&mut s, &scene_file(), json!({"into": scene, "refresh": true}));
    assert_eq!(r2["scene"].as_u64().unwrap(), scene);
    assert_eq!(member(&r2, "Cube")["id"].as_u64().unwrap(), cube, "the cube keeps its id");
    assert_eq!(r2["scale"], 100.0, "the scale the scene was imported at");
    let d = &s.doc().unwrap().doc;
    assert!(d.node(label).is_some(), "the native member stays");
    let cubes = {
        let mut n = 0;
        d.node(NodeId(scene)).unwrap().walk(&mut |c: &splinx_doc::Node| n += usize::from(c.name.as_deref() == Some("Cube")));
        n
    };
    assert_eq!(cubes, 1, "not imported twice");
}

#[test]
fn bad_input_is_refused_cleanly() {
    let mut s = new_doc();
    let e = |s: &mut Session, p: Value| s.execute("threeD.importScene", &p).unwrap_err().to_string();
    assert!(e(&mut s, json!({"name": "x.glb", "dataBase64": "AAAA"})).contains("x.glb"));
    assert!(
        e(&mut s, json!({"name": "x.gltf", "dataBase64": splinx_format::base64_encode(br#"{"asset":{"version":"2.0"}}"#)})).contains("no meshes")
    );
    assert!(e(&mut s, json!({"refresh": true})).contains("into"));
    assert!(e(&mut s, json!({"name": "x.gltf", "dataBase64": "", "scale": -1})).contains("scale"));
    assert!(e(&mut s, json!({"name": "x.gltf", "dataBase64": "", "bogus": 1})).contains("unknown parameter"));
    let f = splinx_format::base64_encode(&scene_file());
    assert!(e(&mut s, json!({"name": "a.gltf", "dataBase64": f, "cameras": "Nope"})).contains("no such camera"));
    assert!(e(&mut s, json!({"name": "a.gltf", "dataBase64": f, "into": 99999})).contains("99999"));
}

/// A Splinx scene exported as glTF reads back: the same triangles, a solid's colour and material.
#[test]
fn an_exported_scene_imports_again() {
    let mut s = new_doc();
    s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap();
    s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 30, "material": "metal", "roughness": 20}})).unwrap();
    let out = s.execute("threeD.export", &json!({})).unwrap();
    let glb = splinx_format::base64_decode(out["dataBase64"].as_str().unwrap()).unwrap();
    let r = s.execute("threeD.importScene", &json!({"name": "box.glb", "dataBase64": splinx_format::base64_encode(&glb)})).unwrap();
    let m = &r["members"][0];
    assert_eq!(m["triangles"].as_u64().unwrap(), out["triangles"].as_u64().unwrap());
    assert_eq!(params(&s, m["id"].as_u64().unwrap())["material"], "metal");
}

/// The Khronos glTF samples (corpus/gltf; skipped when absent) import: textures laid on the surface (or averaged
/// into colours when the mesh is simplified), cameras, animation, a skinned mesh at rest.
#[test]
fn khronos_samples_import() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/gltf");
    if !root.is_dir() {
        eprintln!("corpus/gltf absent: skipped");
        return;
    }
    let path = |rel: &str| root.join(rel).to_string_lossy().to_string();
    let mut s = new_doc();
    let r = s.execute("threeD.importScene", &json!({"path": path("BoxTextured/glTF-Binary/BoxTextured.glb")})).unwrap();
    assert_eq!(r["members"][0]["texture"], "image");
    let id = r["members"][0]["id"].as_u64().unwrap();
    let key = params(&s, id)["texture"]["image"].as_str().unwrap().to_string();
    assert!(s.doc().unwrap().doc.images.contains_key(&key));
    let r = s.execute("threeD.importScene", &json!({"path": path("Avocado/glTF-Binary/Avocado.glb"), "faces": 300})).unwrap();
    assert_eq!(r["members"][0]["texture"], "colors", "simplified: the texture as colours");
    // metalness, roughness and glow from textures: the water bottle's emissive factor is 1, but only its small
    // logo glows, so it barely does; and it is not fully rough
    let r = s.execute("threeD.importScene", &json!({"path": path("WaterBottle/glTF-Binary/WaterBottle.glb")})).unwrap();
    let bottle = params(&s, r["members"][0]["id"].as_u64().unwrap());
    assert!(bottle["emission"].as_f64().unwrap_or(0.0) < 0.2, "{bottle}");
    assert!(bottle["roughness"].as_f64().unwrap() < 90.0, "{bottle}");
    let r = s.execute("threeD.importScene", &json!({"path": path("Box/glTF/Box.gltf")})).unwrap();
    assert_eq!(r["members"][0]["triangles"], 12);
    let r = s.execute("threeD.importScene", &json!({"path": path("AnimatedCube/glTF/AnimatedCube.gltf")})).unwrap();
    assert!(r["animation"]["keys"].as_u64().unwrap() > 0, "{r}");
    let r = s.execute("threeD.importScene", &json!({"path": path("Cameras/glTF/Cameras.gltf")})).unwrap();
    assert_eq!(r["cameras"].as_array().unwrap().len(), 2);
    assert!(r["camera"]["params"]["eyeDistance"].is_number() || r["camera"]["params"]["perspective"] == 0.0, "{r}");
    let r = s.execute("threeD.importScene", &json!({"path": path("SimpleSkin/glTF/SimpleSkin.gltf")})).unwrap();
    assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("rest pose")), "{r}");
    for rel in [
        "Lantern/glTF-Binary/Lantern.glb",
        "InterpolationTest/glTF-Binary/InterpolationTest.glb",
        "MetalRoughSpheres/glTF-Binary/MetalRoughSpheres.glb",
    ] {
        let r = s.execute("threeD.importScene", &json!({"path": path(rel)})).unwrap();
        let scene = s.doc().unwrap().doc.node(NodeId(r["scene"].as_u64().unwrap())).unwrap().clone();
        assert!(splinx_render::effects::three_d_art(&scene).is_some(), "{rel}");
    }
}

/// A floor imported from a file (a level plane with no thickness) is drawn before the solids standing on it and the
/// lines in space above it, wherever they stand, as a floor drawn in Splinx is.
#[test]
fn an_imported_floor_lies_under_solids_and_lines() {
    let mut b = B::default();
    let (pos, idx) = cube(&mut b);
    let floor = b.floats(&[-4.0, 0.0, -4.0, 4.0, 0.0, -4.0, 4.0, 0.0, 4.0, -4.0, 0.0, 4.0], "VEC3", true);
    let quad = b.indices(&[0, 2, 1, 0, 3, 2]);
    let file = b.gltf(json!({
        "nodes": [{"name": "Floor", "mesh": 0}, {"name": "Box", "mesh": 1, "translation": [0, 0.5, -3]}, {"name": "Cam", "camera": 0, "translation": [0, 3, 8], "rotation": [-0.17, 0, 0, 0.985]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": floor}, "indices": quad}]}, {"primitives": [{"attributes": {"POSITION": pos}, "indices": idx}]}],
        "cameras": [{"type": "perspective", "perspective": {"yfov": 0.7}}],
    }));
    let mut s = new_doc();
    let r = import(&mut s, &file, json!({"scale": 40}));
    let scene = r["scene"].as_u64().unwrap();
    let (floor, boxed) = (member(&r, "Floor")["id"].as_u64().unwrap(), member(&r, "Box")["id"].as_u64().unwrap());
    // a line 30 pt above the front of the floor (drawn over it)
    let line = s.execute("threeD.addLine", &json!({"points": [[340, 400, 30], [460, 400, 30]], "scene": scene})).unwrap()["id"].as_u64().unwrap();
    let d = &s.doc().unwrap().doc;
    let art = splinx_render::effects::three_d_art(d.node(NodeId(scene)).unwrap()).unwrap();
    let at = |id: u64| art.children().unwrap().iter().position(|c| c.id == NodeId(id)).unwrap_or_else(|| panic!("{id} not drawn"));
    assert!(at(floor) < at(boxed), "the box stands on the floor");
    assert!(at(floor) < at(line), "the line is above the floor");
}

#[test]
fn every_light_of_the_file_lights_the_scene_from_its_own_direction() {
    let mut b = B::default();
    let (pos, idx) = cube(&mut b);
    // the camera 6 m in front, looking at the cube; a blue point light 4 m to the right (16 cd: 1 lx at the cube) listed
    // before a sun shining from behind the camera (3 lx), which is brighter and so the key light
    let file = b.gltf(json!({
        "scene": 0,
        "scenes": [{"nodes": [0, 1, 2, 3]}],
        "nodes": [
            {"name": "Cube", "mesh": 0},
            {"name": "Camera", "camera": 0, "translation": [0, 0, 6]},
            {"name": "Blue", "translation": [4, 0, 0], "extensions": {"KHR_lights_punctual": {"light": 0}}},
            {"name": "Sun", "extensions": {"KHR_lights_punctual": {"light": 1}}},
        ],
        "meshes": [{"name": "CubeMesh", "primitives": [{"attributes": {"POSITION": pos}, "indices": idx}]}],
        "cameras": [{"type": "perspective", "perspective": {"yfov": 0.6, "znear": 0.1}}],
        "extensions": {"KHR_lights_punctual": {"lights": [
            {"type": "point", "color": [0, 0, 1], "intensity": 16},
            {"type": "directional", "intensity": 3},
        ]}},
    }));
    let mut s = new_doc();
    let r = import(&mut s, &file, json!({}));
    assert_eq!(r["lights"].as_array().unwrap().len(), 2);
    let d = &s.doc().unwrap().doc;
    let scene = d.node(NodeId(r["scene"].as_u64().unwrap())).unwrap();
    let sp = &scene.appearance.effects[0].params;
    // the sun shines from the viewer: the key light straight from the front, white
    assert!((sp["lightHeight"].as_f64().unwrap() - 90.0).abs() < 1e-6, "{sp}");
    assert_eq!(sp["lightColor"], "#ffffff");
    assert_eq!(sp["lights"], "standard");
    // the point light: from the right of the view, level with it, blue, a third as strong at the cube
    let fl = sp["fileLights"].as_array().unwrap();
    assert_eq!(fl.len(), 1, "{sp}");
    assert!(fl[0]["angle"].as_f64().unwrap().abs() < 1e-6 && fl[0]["height"].as_f64().unwrap().abs() < 1e-6, "{sp}");
    assert_eq!(fl[0]["color"], "#0000ff");
    assert!((fl[0]["intensity"].as_f64().unwrap() - 100.0 / 3.0).abs() < 1e-6, "{sp}");
    assert!(r["warnings"].as_array().unwrap().iter().all(|w| !w.as_str().unwrap().contains("lights")), "{r}");
    assert!(splinx_render::effects::three_d_art(scene).is_some());
}

/// A PNG of `w` × `h` RGBA pixels as a data URI.
fn png_uri(w: u32, h: u32, px: &[[u8; 4]]) -> String {
    let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(px[(y * w + x) as usize]));
    let mut bytes = vec![];
    img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    format!("data:image/png;base64,{}", splinx_format::base64_encode(&bytes))
}

/// A textured square (two triangles, texture coordinates over the whole image) whose material has a base colour
/// texture, a normal map laid with a texture transform of its own and an occlusion map; `extra` merged into the
/// material.
fn mapped_square(material: Value) -> Vec<u8> {
    let mut b = B::default();
    let pos = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0], "VEC3", true);
    let uv = b.floats(&[0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], "VEC2", false);
    let idx = b.indices(&[0, 1, 2, 0, 2, 3]);
    let base = png_uri(2, 1, &[[200, 120, 40, 255], [40, 120, 200, 255]]);
    let normal = png_uri(1, 1, &[[200, 128, 230, 255]]);
    // occlusion in red: open on the left, half on the right
    let ao = png_uri(2, 1, &[[255, 0, 0, 255], [128, 0, 0, 255]]);
    b.gltf(json!({
        "nodes": [{"name": "Square", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": pos, "TEXCOORD_0": uv}, "indices": idx, "material": 0}]}],
        "materials": [material],
        "textures": [{"source": 0}, {"source": 1}, {"source": 2}],
        "images": [{"uri": base}, {"uri": normal}, {"uri": ao}],
    }))
}

/// Normal and occlusion maps reach the member for the ray tracer (decoded, registered, with their scale, strength and
/// the transform between their coordinates and the base colour texture's); vector drawings get the texture darkened
/// by the occlusion (`shade`).
#[test]
fn normal_and_occlusion_maps_are_kept_per_texel() {
    let mut s = new_doc();
    let material = json!({"name": "Leather",
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}},
        "normalTexture": {"index": 1, "scale": 0.7, "extensions": {"KHR_texture_transform": {"scale": [4, 4]}}},
        "occlusionTexture": {"index": 2, "strength": 0.8}});
    let r = import(&mut s, &mapped_square(material), json!({}));
    let id = member(&r, "Square")["id"].as_u64().unwrap();
    let p = params(&s, id);
    assert!(!r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("not used")), "{r}");
    let normal = &p["normalMap"];
    assert_eq!(normal["scale"], 0.7);
    assert_eq!(normal["transform"], json!([4.0, 0.0, 0.0, 4.0, 0.0, 0.0]), "the normal map repeats four times over the base texture's coordinates");
    let ao = &p["occlusionMap"];
    assert_eq!(ao["strength"], 0.8);
    assert!(ao.get("transform").is_none());
    for m in [normal, ao] {
        assert!(splinx_render::effects::has_texture(m["image"].as_str().unwrap()), "registered for the ray tracer: {m}");
    }
    // the shade: the base texture, its right half dimmed by 0.5 (share) × 0.8 (strength) × (1 − 128/255) in linear
    // light, its left half as it was
    let shade = p["shade"]["image"].as_str().unwrap();
    assert!(shade.starts_with(super::SHADE_PREFIX));
    assert!(!splinx_render::effects::has_texture(shade), "the tracer reads the occlusion map itself");
    let blob = s.doc().unwrap().doc.images.get(shade).unwrap().clone();
    let img = image::load_from_memory(&blob.bytes).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (2, 1));
    let lin = |v: u8| splinx_three::gltf::space::linear_of(f64::from(v) / 255.0);
    let left = img.get_pixel(0, 0).0;
    assert!((i32::from(left[0]) - 200).abs() <= 3, "{left:?}");
    let right = img.get_pixel(1, 0).0;
    let dim = 1.0 - 0.5 * 0.8 * (1.0 - 128.0 / 255.0);
    let want = splinx_three::gltf::space::srgb(lin(200) * dim) * 255.0;
    // the right texel's centre is a quarter of the way into the occlusion's blend from its left texel
    assert!(f64::from(right[2]) < 200.0 && (f64::from(right[2]) - want).abs() < 12.0, "{right:?} vs {want}");
    // the texture coordinates are kept in the stored mesh
    let key = p["key"].as_str().unwrap();
    let ply = s.doc().unwrap().doc.images.get(key).unwrap().bytes.clone();
    assert!(String::from_utf8_lossy(&ply[..300]).contains("property float u"));
}

/// Without a base colour texture, the maps still lay on the surface through their own coordinates, and vector drawings
/// multiply the occlusion alone; a map on another set of coordinates is left out with a warning.
#[test]
fn maps_without_a_base_texture() {
    let mut s = new_doc();
    let r = import(&mut s, &mapped_square(json!({"name": "Plain", "occlusionTexture": {"index": 2}})), json!({}));
    let p = params(&s, member(&r, "Square")["id"].as_u64().unwrap());
    assert!(p.get("texture").is_none() && p["occlusionMap"].is_object() && p["shade"].is_object(), "{p}");
    let material = json!({"name": "Plain", "normalTexture": {"index": 1}, "occlusionTexture": {"index": 2, "texCoord": 1}});
    let r = import(&mut s, &mapped_square(material), json!({}));
    let p = params(&s, member(&r, "Square")["id"].as_u64().unwrap());
    assert!(p["normalMap"].is_object() && p.get("occlusionMap").is_none() && p.get("shade").is_none(), "{p}");
    assert!(r["warnings"].to_string().contains("another set of texture coordinates"), "{r}");
}

/// Metallic-roughness and emissive textures reach the member per texel for the ray tracer, with their factors and
/// their means over the surface (which set the member's one value, as vector drawings show it).
#[test]
fn metallic_roughness_and_emissive_maps_are_kept_per_texel() {
    let mut s = new_doc();
    // texture 1 (the 1 × 1 normal map's pixel) as the metallic-roughness map, texture 0 as the emissive one
    let material = json!({"name": "Lamp", "emissiveFactor": [1, 1, 1], "pbrMetallicRoughness": {"baseColorTexture": {"index": 0},
        "metallicFactor": 0.5, "roughnessFactor": 0.8, "metallicRoughnessTexture": {"index": 1}}, "emissiveTexture": {"index": 0}});
    let r = import(&mut s, &mapped_square(material), json!({}));
    let p = params(&s, member(&r, "Square")["id"].as_u64().unwrap());
    let mr = &p["metalRoughMap"];
    assert_eq!((mr["metallic"].as_f64(), mr["roughness"].as_f64()), (Some(0.5), Some(0.8)), "{p}");
    // the normal map texture (200, 128, 230) read as metallic-roughness: blue 230/255, green 128/255
    let mean = mr["mean"].as_array().unwrap();
    assert!((mean[0].as_f64().unwrap() - 230.0 / 255.0).abs() < 1e-3 && (mean[1].as_f64().unwrap() - 128.0 / 255.0).abs() < 1e-3, "{mr}");
    assert!((p["roughness"].as_f64().unwrap() - 80.0 * 128.0 / 255.0).abs() < 0.1, "the member's roughness is the mean: {p}");
    let glow = &p["emissiveMap"];
    assert_eq!(glow["mean"].as_array().unwrap().len(), 3);
    for m in [mr, glow] {
        assert!(splinx_render::effects::has_texture(m["image"].as_str().unwrap()), "{m}");
    }
    // without an emissive factor, no emissive map
    let r = import(&mut s, &mapped_square(json!({"name": "Dark", "emissiveTexture": {"index": 0}})), json!({}));
    assert!(params(&s, member(&r, "Square")["id"].as_u64().unwrap()).get("emissiveMap").is_none());
}

/// A child turned under a parent scaled unevenly shears: the member's turn and stretch (R·U, the polar decomposition)
/// are its world matrix exactly, at rest and in every keyed sample of its animation.
#[test]
fn a_child_turning_under_an_unevenly_scaled_parent_is_placed_exactly() {
    use splinx_three::gltf::space::{self, Axes};
    let mut b = B::default();
    let (pos, idx) = cube(&mut b);
    let times = b.floats(&[0.0, 1.0, 2.0], "SCALAR", true);
    let q = |deg: f32| {
        let h = deg.to_radians() / 2.0;
        [0.0, h.sin(), 0.0, h.cos()]
    };
    let turn: Vec<f32> = [q(30.0), q(75.0), q(120.0)].concat();
    let turn = b.floats(&turn, "VEC4", false);
    let file = b.gltf(json!({
        "nodes": [
            {"name": "Stretched", "scale": [2.0, 1.0, 0.5], "children": [1]},
            {"name": "Box", "mesh": 0, "rotation": q(30.0), "translation": [0.5, 0.0, 0.0]},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": pos}, "indices": idx}]}],
        "animations": [{"samplers": [{"input": times, "output": turn}], "channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}]}],
    }));
    let mut s = new_doc();
    let r = import(&mut s, &file, json!({"scale": 100}));
    let id = member(&r, "Box")["id"].as_u64().unwrap();
    assert!(!r["warnings"].to_string().contains("shears"), "{r}");
    // the placed linear map R·U against A·L·Aᵀ, L the world matrix's linear part
    let placed = |p: &Value| {
        let n = |k: &str, d: f64| p.get(k).and_then(Value::as_f64).unwrap_or(d);
        let r = space::turn_matrix([n("turnX", 0.0), n("turnY", 0.0), n("turnZ", 0.0)]);
        let u = [
            [n("scaleX", 1.0), n("shearXY", 0.0), n("shearXZ", 0.0)],
            [n("shearXY", 0.0), n("scaleY", 1.0), n("shearYZ", 0.0)],
            [n("shearXZ", 0.0), n("shearYZ", 0.0), n("scaleZ", 1.0)],
        ];
        space::mul3(&r, &u)
    };
    let exact = |deg: f32| {
        let parent = space::Trs { s: [2.0, 1.0, 0.5], ..Default::default() }.matrix();
        let child = space::Trs { r: q(deg).map(f64::from), t: [0.5, 0.0, 0.0], ..Default::default() }.matrix();
        Axes::Stage.rotation(&space::linear(&space::mul(&parent, &child)))
    };
    let close = |a: space::M3, b: space::M3| (0..3).all(|i| (0..3).all(|j| (a[i][j] - b[i][j]).abs() < 2e-3));
    let p = params(&s, id);
    assert!(close(placed(&p), exact(30.0)), "{p}");
    // (the file's x–z plane is the stage's x–y)
    assert!(p["shearXY"].as_f64().unwrap_or(0.0).abs() > 0.1, "it shears: {p}");
    // the keys at 1 s (a key time) give the matrix at 75°
    let d = &s.doc().unwrap().doc;
    let a = d.animation.as_deref().unwrap();
    let mut at1 = p.clone();
    for name in ["turnX", "turnY", "turnZ", "scaleX", "scaleY", "scaleZ", "shearXY", "shearXZ", "shearYZ"] {
        let prop = splinx_doc::animation::Prop::Effect { effect: "threeD.model".into(), param: format!("/{name}") };
        if let Some(tr) = a.tracks.iter().find(|t| t.node == NodeId(id) && t.prop == prop) {
            // the keys (thinned to within 0.05° and 0.0001) read at 1 s, between the two either side
            let num = |k: &splinx_doc::animation::Key| match k.value {
                splinx_doc::animation::AnimValue::Number(x) => x,
                _ => f64::NAN,
            };
            let i = tr.keys.iter().position(|k| k.t >= 1.0 - 1e-9).unwrap();
            let v = if i == 0 || (tr.keys[i].t - 1.0).abs() < 1e-9 {
                num(&tr.keys[i])
            } else {
                let (a, b) = (&tr.keys[i - 1], &tr.keys[i]);
                num(a) + (num(b) - num(a)) * (1.0 - a.t) / (b.t - a.t)
            };
            at1[name] = json!(v);
        }
    }
    assert!(close(placed(&at1), exact(75.0)), "{at1}");
}

/// The value of member `id`'s keyed effect number `param` at `t` (linear between its keys), if it has keys.
fn keyed(s: &Session, id: u64, param: &str, t: f64) -> Option<f64> {
    use splinx_doc::animation::{AnimValue, Prop};
    let d = &s.doc().unwrap().doc;
    let prop = Prop::Effect { effect: "threeD.model".into(), param: param.into() };
    let tr = d.animation.as_deref()?.tracks.iter().find(|t| t.node == NodeId(id) && t.prop == prop)?;
    let num = |k: &splinx_doc::animation::Key| match k.value {
        AnimValue::Number(x) => x,
        _ => f64::NAN,
    };
    let i = tr.keys.iter().position(|k| k.t >= t - 1e-9).unwrap_or(tr.keys.len() - 1);
    if i == 0 || (tr.keys[i].t - t).abs() < 1e-9 {
        return Some(num(&tr.keys[i]));
    }
    let (a, b) = (&tr.keys[i - 1], &tr.keys[i]);
    Some(num(a) + (num(b) - num(a)) * (t - a.t) / (b.t - a.t))
}

/// A skinned strip whose second joint turns 90° about z, and a triangle with a morph target whose weight goes 0 → 1:
/// both bend as the clip plays. The members keep their base shapes and what bends them; the keyed joint matrices and
/// weights give the specification's positions (Σ wⱼ Jⱼ·IBMⱼ·p, p + Σ mₖ Δₖ).
#[test]
fn skins_and_morph_targets_bend_as_the_clip_plays() {
    let mut b = B::default();
    let strip = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 0.1, 0.0], "VEC3", true);
    let strip_idx = b.indices(&[0, 1, 2, 0, 2, 3]);
    let joints = b.floats(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0], "VEC4", false);
    let weights = b.floats(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0], "VEC4", false);
    let tri = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], "VEC3", true);
    let lift = b.floats(&[0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], "VEC3", true);
    let tri_idx = b.indices(&[0, 1, 2]);
    let times = b.floats(&[0.0, 1.0], "SCALAR", true);
    let h = std::f32::consts::FRAC_PI_4;
    let turn = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, h.sin(), h.cos()], "VEC4", false);
    let grow = b.floats(&[0.0, 1.0], "SCALAR", false);
    let file = b.gltf(json!({
        "nodes": [
            {"name": "Rig", "children": [1, 3, 4]},
            {"name": "Root joint", "children": [2]},
            {"name": "Tip joint", "translation": [1.0, 0.0, 0.0]},
            {"name": "Strip", "mesh": 0, "skin": 0},
            {"name": "Leaf", "mesh": 1, "translation": [0.0, 0.0, 2.0]},
        ],
        "meshes": [
            {"primitives": [{"attributes": {"POSITION": strip, "JOINTS_0": joints, "WEIGHTS_0": weights}, "indices": strip_idx}]},
            {"primitives": [{"attributes": {"POSITION": tri}, "indices": tri_idx, "targets": [{"POSITION": lift}]}], "weights": [0.0]},
        ],
        "skins": [{"joints": [1, 2]}],
        "animations": [{"samplers": [{"input": times, "output": turn}, {"input": times, "output": grow}],
            "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}, {"sampler": 1, "target": {"node": 4, "path": "weights"}}]}],
    }));
    let mut s = new_doc();
    let r = import(&mut s, &file, json!({"scale": 100}));
    assert!(!r["warnings"].to_string().contains("isn't imported"), "{r}");
    // the strip: its base shape and skin kept, rest matrices in its parameters
    let strip_id = member(&r, "Strip")["id"].as_u64().unwrap();
    let p = params(&s, strip_id);
    let key = p["deform"]["key"].as_str().unwrap().to_string();
    assert_eq!(p["deform"]["joints"].as_array().unwrap().len(), 2, "{p}");
    let blob = s.doc().unwrap().doc.images.get(&key).unwrap().bytes.clone();
    let d = splinx_render::effects::Deform::parse(&blob).unwrap();
    assert_eq!((d.vertices, d.joints.len(), d.targets.len()), (4, 4, 0));
    // at 1 s: the tip joint at (1, 0, 0) turned 90° about z, its inverse bind matrix the identity
    let mats: Vec<[f64; 12]> = (0..2)
        .map(|j| {
            std::array::from_fn(|e| {
                keyed(&s, strip_id, &format!("/deform/joints/{j}/{e}"), 1.0).unwrap_or(p["deform"]["joints"][j][e].as_f64().unwrap())
            })
        })
        .collect();
    let base = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.1, 0.0]];
    let bent = d.apply(&base, &[], &mats).unwrap();
    let want = [1.0 - 0.1, 2.0, 0.0];
    assert!((0..3).all(|k| (bent[3][k] - want[k]).abs() < 1e-3), "{:?} vs {want:?}", bent[3]);
    assert!((0..3).all(|k| (bent[2][k] - [1.0, 2.0, 0.0][k]).abs() < 1e-3), "{:?}", bent[2]);
    // the leaf: its weight keyed 0 → 1, its node still posed (translation as before)
    let leaf_id = member(&r, "Leaf")["id"].as_u64().unwrap();
    let lp = params(&s, leaf_id);
    assert_eq!(lp["deform"]["morph"], json!([0.0]), "{lp}");
    let tracks: Vec<String> =
        s.doc().unwrap().doc.animation.as_deref().unwrap().tracks.iter().map(|t| format!("{} {:?} {}", t.node.0, t.prop, t.keys.len())).collect();
    assert!(keyed(&s, leaf_id, "/deform/morph/0", 0.5).is_some(), "leaf {leaf_id}: {tracks:?} {r}");
    assert!((keyed(&s, leaf_id, "/deform/morph/0", 0.5).unwrap() - 0.5).abs() < 1e-6);
    assert!((keyed(&s, leaf_id, "/deform/morph/0", 1.0).unwrap() - 1.0).abs() < 1e-6);
    // without the clip, both are baked at rest as before
    let r = import(&mut s, &file, json!({"scale": 100, "animation": false}));
    assert!(params(&s, member(&r, "Strip")["id"].as_u64().unwrap()).get("deform").is_none());
}
