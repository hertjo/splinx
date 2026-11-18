//! Effect › SVG Filters: the filter list, defining, deleting and importing filters, applying them
//! as live effects, and SVG export and import keeping them.

use serde_json::json;
use splinx_doc::{Effect, NodeKind};

use super::*;

fn session_with_square() -> (Session, u64) {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
    let id = s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.set", &json!({"ids": [id]})).unwrap();
    (s, id)
}

fn effects_of(s: &Session, id: u64) -> Vec<Effect> {
    s.doc().unwrap().doc.node(NodeId(id)).unwrap().appearance.effects.clone()
}

const MINE: &str = r#"<filter id="Mine"><feOffset dx="3" dy="3"/></filter>"#;

#[test]
fn the_list_holds_the_defaults_then_the_documents_filters() {
    let (mut s, _) = session_with_square();
    let names = |s: &mut Session| -> Vec<String> {
        s.execute("svgFilter.list", &json!({})).unwrap()["filters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap().to_string())
            .collect()
    };
    let before = names(&mut s);
    assert_eq!(before.len(), splinx_render::effects::svg_filter::DEFAULT_FILTERS.len());
    s.execute("svgFilter.define", &json!({"xml": MINE})).unwrap();
    assert_eq!(names(&mut s).last().map(String::as_str), Some("Mine"));
    // A name taken is refused; a default's name stands in its place.
    assert!(s.execute("svgFilter.define", &json!({"xml": MINE})).is_err());
    let glow = r#"<filter id="Glow"><feFlood flood-color="red"/></filter>"#;
    s.execute("svgFilter.define", &json!({"xml": glow, "replace": "Glow"})).unwrap();
    let list = s.execute("svgFilter.list", &json!({})).unwrap();
    let g = list["filters"].as_array().unwrap().iter().find(|f| f["name"] == "Glow").unwrap().clone();
    assert_eq!((g["default"].as_bool(), g["inDocument"].as_bool()), (Some(true), Some(true)));
    assert!(g["xml"].as_str().unwrap().contains("feFlood"));
    assert_eq!(names(&mut s).len(), before.len() + 1);
    // Deleting the document's version lists the default again; defaults can't be deleted.
    s.execute("svgFilter.delete", &json!({"name": "Glow"})).unwrap();
    assert!(s.execute("svgFilter.delete", &json!({"name": "Glow"})).is_err());
    assert!(s.execute("svgFilter.define", &json!({"xml": "<filter/>"})).is_err(), "no primitives");
}

#[test]
fn applying_a_filter_carries_its_code_and_is_one_undo_step() {
    let (mut s, id) = session_with_square();
    s.execute("svgFilter.apply", &json!({"name": "Glow"})).unwrap();
    let fx = effects_of(&s, id);
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].id, "svg.filter");
    assert_eq!(fx[0].params["xml"].as_str(), Some(splinx_render::effects::svg_filter::default_filter("Glow").unwrap().xml));
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(effects_of(&s, id).is_empty());
    // effect.apply with a name fills in the code too; unknown names and bad code are refused.
    s.execute("effect.apply", &json!({"effect": "svg.filter", "params": {"name": "Sepia"}})).unwrap();
    assert!(effects_of(&s, id)[0].params["xml"].as_str().unwrap().contains("feColorMatrix"));
    assert!(s.execute("svgFilter.apply", &json!({"name": "No such filter"})).is_err());
    assert!(s.execute("svgFilter.apply", &json!({"xml": "<filter><nope/></filter>"})).is_err());
    // Switching the filter of an applied effect.
    s.execute("effect.setParams", &json!({"index": 0, "params": {"name": "Invert"}})).unwrap();
    assert!(effects_of(&s, id)[0].params["xml"].as_str().unwrap().contains("tableValues"));
    s.execute("svgFilter.apply", &json!({"name": "Emboss", "index": 0})).unwrap();
    assert_eq!(effects_of(&s, id)[0].params["name"], "Emboss");
}

#[test]
fn redefining_a_filter_updates_the_objects_that_use_it() {
    let (mut s, id) = session_with_square();
    s.execute("svgFilter.define", &json!({"xml": MINE})).unwrap();
    s.execute("svgFilter.apply", &json!({"name": "Mine"})).unwrap();
    let new = r#"<filter id="Mine"><feOffset dx="9" dy="9"/></filter>"#;
    s.execute("svgFilter.define", &json!({"xml": new, "replace": "Mine"})).unwrap();
    assert!(effects_of(&s, id)[0].params["xml"].as_str().unwrap().contains("dx=\"9\""));
    // Deleting it leaves the effect drawing with its copy.
    s.execute("svgFilter.delete", &json!({"name": "Mine"})).unwrap();
    assert!(effects_of(&s, id)[0].params["xml"].as_str().unwrap().contains("dx=\"9\""));
}

#[test]
fn importing_the_filters_of_an_svg_file() {
    let (mut s, _) = session_with_square();
    s.execute("svgFilter.define", &json!({"xml": MINE})).unwrap();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><defs>{MINE}<filter id="b"><feGaussianBlur stdDeviation="2"/></filter><filter id="bad"/></defs></svg>"#
    );
    let r = s.execute("svgFilter.import", &json!({"svg": svg})).unwrap();
    assert_eq!(r["added"], json!(["Mine 2", "b"]));
    assert_eq!(r["skipped"], 1);
    let held = &s.doc().unwrap().doc.svg_filters;
    assert!(held[1].xml.contains("id=\"Mine 2\""));
}

#[test]
fn svg_export_writes_the_filter_and_import_brings_the_effect_back() {
    let (mut s, id) = session_with_square();
    s.execute("svgFilter.apply", &json!({"name": "Rough Edges", "scale": 2})).unwrap();
    let out = s.execute("document.export", &json!({"format": "svg"})).unwrap();
    let svg = String::from_utf8(splinx_format::base64_decode(out["dataBase64"].as_str().unwrap()).unwrap()).unwrap();
    assert!(svg.contains("feTurbulence") && svg.contains("data-name=\"Rough Edges\""), "{svg}");
    let _ = id;
    s.execute("document.open", &json!({"name": "back.svg", "dataBase64": splinx_format::base64_encode(svg.as_bytes())})).unwrap();
    let mut found = vec![];
    s.doc().unwrap().doc.walk(|n| found.extend(n.appearance.effects.iter().filter(|e| e.id == "svg.filter").cloned()));
    assert_eq!(found.len(), 1, "{svg}");
    assert_eq!(found[0].params["name"], "Rough Edges");
    assert!((found[0].params["scale"].as_f64().unwrap() - 2.0).abs() < 1e-6, "{:?}", found[0].params);
    // An SVG of some other origin keeps a filter Splinx has no built-in effect for.
    let other = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="t"><feTurbulence baseFrequency="0.05"/><feComposite in2="SourceAlpha" operator="in"/></filter></defs><rect width="60" height="40" fill="#08f" filter="url(#t)"/></svg>"##;
    s.execute("document.open", &json!({"name": "other.svg", "dataBase64": splinx_format::base64_encode(other.as_bytes())})).unwrap();
    let mut kept = vec![];
    s.doc().unwrap().doc.walk(|n| kept.extend(n.appearance.effects.iter().cloned()));
    assert!(matches!(&kept[..], [e] if e.id == "svg.filter" && e.params["name"] == "t"), "{kept:?}");
}

#[test]
fn pdf_export_draws_the_filter_as_an_image() {
    let (mut s, _) = session_with_square();
    s.execute("svgFilter.apply", &json!({"name": "Grayscale"})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let flat = super::rasterfx::flatten_raster_effects(&doc).expect("the filtered object becomes an image");
    let mut images = 0;
    flat.walk(|n| images += matches!(n.kind, NodeKind::Image(_)) as usize);
    assert_eq!(images, 1);
}
