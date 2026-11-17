use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

#[test]
fn lists_the_built_in_libraries() {
    let mut s = session();
    let b = s.execute("brush.libraries", &json!({})).unwrap();
    let ids: Vec<&str> = b["libraries"].as_array().unwrap().iter().map(|l| l["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["arrows", "science-lines", "pens-and-nibs", "scatter-marks", "borders"]);
    let y = s.execute("symbol.libraries", &json!({})).unwrap();
    assert_eq!(y["libraries"].as_array().unwrap().len(), 6);
    let lib = s.execute("symbol.library", &json!({"library": "Circuit Elements"})).unwrap();
    assert_eq!(lib["id"], "circuit-elements");
    assert!(lib["symbols"].as_array().unwrap().iter().any(|v| v["name"] == "Resistor"));
    assert!(s.execute("brush.library", &json!({"library": "nope"})).is_err());
}

#[test]
fn adds_brushes_and_applies_one_in_one_undo_step() {
    let mut s = session();
    let path = s.execute("path.create", &json!({"anchors": [{"x": 10, "y": 10}, {"x": 200, "y": 40}]})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.set", &json!({"ids": [path]})).unwrap();
    let undo = s.doc().unwrap().history.undo.len();
    let r = s.execute("brush.addFromLibrary", &json!({"library": "science-lines", "names": ["Spring", "Wave"], "apply": true})).unwrap();
    assert_eq!(r["added"], json!(["Spring", "Wave"]));
    assert_eq!(r["applied"], "Spring");
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    let list = s.execute("brush.list", &json!({})).unwrap();
    assert!(list["brushes"].as_array().unwrap().iter().any(|b| b["name"] == "Spring"));
    // Again: already there.
    let again = s.execute("brush.addFromLibrary", &json!({"library": "science-lines", "name": "Spring"})).unwrap();
    assert_eq!(again["existing"], json!(["Spring"]));
    assert_eq!(again["added"], json!([]));
    assert!(s.execute("brush.addFromLibrary", &json!({"library": "arrows", "name": "No Such"})).is_err());
}

#[test]
fn adds_symbols_at_their_natural_size_and_places_one() {
    let mut s = session();
    let r = s.execute("symbol.addFromLibrary", &json!({"library": "lab-equipment", "name": "Beaker", "place": true, "x": 100, "y": 100})).unwrap();
    assert_eq!(r["added"], json!(["Beaker"]));
    let id = r["placed"].as_u64().unwrap();
    let n = s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().clone();
    let b = n.geometric_bounds().unwrap();
    let lib = builtin_symbol_library("lab-equipment").unwrap();
    let nat = lib.symbol("Beaker").unwrap().art.geometric_bounds().unwrap();
    assert!((b.width() - nat.width()).abs() < 1e-6 && (b.center().x - 100.0).abs() < 1e-6, "{b:?} {nat:?}");
    let again = s.execute("symbol.addFromLibrary", &json!({"library": "lab-equipment", "name": "Beaker"})).unwrap();
    assert_eq!(again["existing"], json!(["Beaker"]));
}

#[test]
fn saves_and_loads_user_libraries() {
    let mut s = session();
    let dir = tempfile::tempdir().unwrap();
    let bdir = dir.path().join("Brushes");
    let ydir = dir.path().join("Symbols");
    s.brush_libraries.set_user_dir(Some(bdir.to_string_lossy().to_string()));
    s.symbol_libraries.set_user_dir(Some(ydir.to_string_lossy().to_string()));
    s.execute("brush.addFromLibrary", &json!({"library": "arrows", "name": "Harpoon"})).unwrap();
    let r = s.execute("brush.saveLibrary", &json!({"user": true, "name": "My Lines", "names": ["Harpoon"]})).unwrap();
    assert_eq!(r["count"], 1);
    let libs = s.execute("brush.libraries", &json!({})).unwrap();
    assert!(libs["libraries"].as_array().unwrap().iter().any(|l| l["name"] == "My Lines" && l["category"] == "user"));
    // A symbol made from art, saved and read back at its natural size.
    let rect = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 60, "height": 30})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.set", &json!({"ids": [rect]})).unwrap();
    s.execute("symbol.new", &json!({"name": "Box"})).unwrap();
    let r = s.execute("symbol.saveLibrary", &json!({"user": true, "name": "Mine"})).unwrap();
    assert_eq!(r["count"], 1);
    let lib = s.execute("symbol.library", &json!({"library": "Mine"})).unwrap();
    let size = &lib["symbols"][0]["size"];
    assert!((size[0].as_f64().unwrap() - 60.0).abs() < 1e-6 && (size[1].as_f64().unwrap() - 30.0).abs() < 1e-6, "{size}");
    // Loaded from data.
    let data = s.execute("symbol.saveLibrary", &json!({"name": "Inline"})).unwrap()["data"].as_str().unwrap().to_string();
    let r = s.execute("symbol.loadLibrary", &json!({"data": data, "name": "inline.sxsymbols"})).unwrap();
    assert_eq!(r["count"], 1);
    assert!(s.execute("brush.saveLibrary", &json!({"names": ["missing"]})).is_err());
}
