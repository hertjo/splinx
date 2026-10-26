//! 3D models placed from OBJ and PLY files: a framed 3D Model solid whose file is kept in the document's
//! blobs, saved and copied with it like an image.

use serde_json::{Value, json};
use splinx_doc::NodeKind;

use super::*;

const CUBE: &str = "v -1 -1 -1\nv 1 -1 -1\nv 1 1 -1\nv -1 1 -1\nv -1 -1 1\nv 1 -1 1\nv 1 1 1\nv -1 1 1\n\
f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 4 8 7 3\nf 1 5 8 4\nf 2 3 7 6\n";

/// A box twice as wide as it is tall (so its frame's shape is checked).
const WIDE: &str = "v -2 -1 -1\nv 2 -1 -1\nv 2 1 -1\nv -2 1 -1\nv -2 -1 1\nv 2 -1 1\nv 2 1 1\nv -2 1 1\n\
f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 4 8 7 3\nf 1 5 8 4\nf 2 3 7 6\n";

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 600, "height": 400})).unwrap();
    s
}

fn place(s: &mut Session, name: &str, bytes: &[u8], extra: Value) -> Result<Value> {
    let mut p = json!({ "name": name, "dataBase64": splinx_format::base64_encode(bytes) });
    if let (Some(o), Value::Object(e)) = (p.as_object_mut(), extra) {
        o.extend(e);
    }
    s.execute("file.place", &p)
}

fn node(s: &Session, id: u64) -> splinx_doc::Node {
    s.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().clone()
}

fn model_key(n: &splinx_doc::Node) -> String {
    let e = n.appearance.effects.iter().find(|e| e.id == splinx_render::effects::THREE_D_MODEL).expect("a 3D Model effect");
    e.params["key"].as_str().unwrap().to_string()
}

#[test]
fn placing_a_model_makes_a_framed_solid_with_its_file_kept() {
    let mut s = session();
    let r = place(&mut s, "wide.obj", WIDE.as_bytes(), json!({"at": [300, 200]})).unwrap();
    assert_eq!(r["format"], "model");
    let id = r["ids"][0].as_u64().unwrap();
    let n = node(&s, id);
    assert_eq!(n.name.as_deref(), Some("wide.obj"));
    // the frame: 288 pt along the model's longer side, its aspect kept, centred where asked
    let b = n.geometric_bounds().unwrap();
    assert!((b.width() - 288.0).abs() < 1e-6 && (b.height() - 144.0).abs() < 1e-6, "{b:?}");
    assert!((b.center().x - 300.0).abs() < 1e-6 && (b.center().y - 200.0).abs() < 1e-6);
    // the file, whole, in the blobs under its content's key
    let key = model_key(&n);
    let blob = &s.active().unwrap().doc.images[&key];
    assert_eq!(blob.mime, "model/obj");
    assert_eq!(blob.bytes.as_slice(), WIDE.as_bytes());
    // and it draws: the box's visible faces as shaded paths
    let art = splinx_render::effects::three_d_art(&n).expect("3D art");
    assert!(art.children().unwrap().len() >= 3);
    // the same file again: the same blob
    let r2 = place(&mut s, "again.obj", WIDE.as_bytes(), json!({})).unwrap();
    assert_eq!(model_key(&node(&s, r2["ids"][0].as_u64().unwrap())), key);
    assert_eq!(s.active().unwrap().doc.images.len(), 1);
}

#[test]
fn a_model_fits_a_rect_and_a_bad_file_is_refused() {
    let mut s = session();
    let r = place(&mut s, "cube.obj", CUBE.as_bytes(), json!({"rect": [10, 10, 100, 50]})).unwrap();
    let b = node(&s, r["ids"][0].as_u64().unwrap()).geometric_bounds().unwrap();
    assert!((b.width() - 50.0).abs() < 1e-6 && (b.height() - 50.0).abs() < 1e-6, "{b:?}");
    let e = place(&mut s, "empty.obj", b"v 0 0 0\n", json!({})).unwrap_err().to_string();
    assert!(e.contains("empty.obj") && e.contains("no faces"), "{e}");
    let e = place(&mut s, "junk.ply", b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\n", json!({})).unwrap_err().to_string();
    assert!(e.contains("junk.ply"), "{e}");
}

#[test]
fn a_saved_model_comes_back_and_copies_carry_its_file() {
    let mut s = session();
    let r = place(&mut s, "cube.obj", CUBE.as_bytes(), json!({})).unwrap();
    let id = r["ids"][0].as_u64().unwrap();
    let key = model_key(&node(&s, id));
    // saved and read back: the blob is kept (its key is named by the effect)
    let bytes = splinx_format::save(&s.active().unwrap().doc, false);
    let back = splinx_format::load(&bytes).unwrap();
    assert_eq!(back.images[&key].bytes.as_slice(), CUBE.as_bytes());
    // copied into another document: the file comes along
    s.execute("select.set", &json!({"ids": [id]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
    assert!(s.active().unwrap().doc.images.is_empty());
    s.execute("edit.paste", &json!({})).unwrap();
    let d = &s.active().unwrap().doc;
    let pasted = d.layers[0]
        .children()
        .unwrap()
        .iter()
        .find(|c| c.appearance.effects.iter().any(|e| e.id == splinx_render::effects::THREE_D_MODEL))
        .expect("the pasted model")
        .clone();
    let k = model_key(&pasted);
    assert_eq!(d.images[&k].bytes.as_slice(), CUBE.as_bytes());
    assert!(splinx_render::effects::three_d_art(&pasted).is_some_and(|a| !a.children().unwrap().is_empty()));
    // nothing placed under a key the registry doesn't know draws nothing (rather than failing)
    let mut orphan = (*pasted).clone();
    orphan.appearance.effects[0].params = json!({"key": "model-nowhere"});
    assert!(matches!(orphan.kind, NodeKind::Path { .. }));
    assert!(splinx_render::effects::three_d_art(&orphan).is_none_or(|a| a.children().is_none_or(|c| c.is_empty())));
}
