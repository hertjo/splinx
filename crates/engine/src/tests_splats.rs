//! Gaussian splat scenes through `splats.import` and `splats.info`, with synthetic PLY files made
//! here (no fixtures).

use std::collections::BTreeMap;

use jonzier_color::{GradientKind, Paint};
use jonzier_doc::{Node, NodeKind};
use jonzier_splat::ply::write_gaussians;
use serde_json::{Value, json};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
    s
}

/// A 6 × 5 grid of splats in the z = 0 plane (seen face-on by the default camera), splat `i`
/// with opacity logit `i / 10` and attributes `f_lang_0` = i, `f_lang_1` = −i, `f_lang_2` = i².
fn grid() -> Vec<u8> {
    let n = 30;
    let means: Vec<[f32; 3]> = (0..n).map(|i| [(i % 6) as f32, (i / 6) as f32, 0.0]).collect();
    let mut attrs = BTreeMap::new();
    attrs.insert("f_lang_0".to_string(), (0..n).map(|i| i as f32).collect());
    attrs.insert("f_lang_1".to_string(), (0..n).map(|i| -(i as f32)).collect());
    attrs.insert("f_lang_2".to_string(), (0..n).map(|i| (i * i) as f32).collect());
    let logits: Vec<f32> = (0..n).map(|i| i as f32 / 10.0).collect();
    write_gaussians(&means, &vec![[(0.15f32).ln(); 3]; n], &vec![[1.0, 0.0, 0.0, 0.0]; n], &vec![[0.5, 0.0, -0.5]; n], &logits, &attrs)
}

/// An orthographic camera that sees the whole grid with room to spare.
fn cam() -> Value {
    json!({"target": [2.5, 2.0, 0.0], "distance": 20, "orthographic": true})
}

fn data(bytes: &[u8]) -> Value {
    json!({"name": "grid.ply", "dataBase64": jonzier_format::base64_encode(bytes)})
}

fn with(mut p: Value, extra: Value) -> Value {
    if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            o.insert(k.clone(), v.clone());
        }
    }
    p
}

fn group(s: &Session, r: &Value) -> Node {
    let id = NodeId(r["ids"][0].as_u64().unwrap());
    s.doc().unwrap().doc.node(id).unwrap().clone()
}

/// The group's art (its clipping frame left out).
fn children(g: &Node) -> Vec<Node> {
    match &g.kind {
        NodeKind::Group { children, clip } => {
            let all: Vec<Node> = children.iter().map(|c| (**c).clone()).collect();
            let framed = matches!(all.first().map(|c| &c.kind), Some(NodeKind::Path { clipping: true, .. }));
            assert_eq!(framed, *clip, "a clip group starts with its frame");
            all.into_iter().skip(usize::from(framed)).collect()
        }
        k => panic!("not a group: {k:?}"),
    }
}

fn gradient(n: &Node) -> jonzier_color::GradientPaint {
    match n.appearance.fill_paint() {
        Paint::Gradient(g) => (*g).clone(),
        p => panic!("{:?}: not a gradient fill: {p:?}", n.name),
    }
}

#[test]
fn vector_import_makes_one_group_of_gaussian_ellipses_and_undoes_in_one_step() {
    let mut s = session();
    let before = s.doc().unwrap().doc.clone();
    let r = s.execute("splats.import", &with(data(&grid()), json!({"style": "vector", "maxVector": 10, "crop": "none", "camera": cam()}))).unwrap();
    assert_eq!((r["splats"].as_u64(), r["vector"].as_u64(), r["image"].as_bool()), (Some(30), Some(10), Some(false)), "{r}");
    let g = group(&s, &r);
    assert_eq!(g.name.as_deref(), Some("Gaussian Splats grid.ply"));
    let kids = children(&g);
    assert_eq!(kids.len(), 10);
    for k in &kids {
        assert!(k.name.as_deref().is_some_and(|n| n.starts_with("Splat ")), "{:?}", k.name);
        assert!(matches!(k.kind, NodeKind::Path { .. }));
        assert!(k.appearance.stroke_paint().is_none(), "no stroke");
        let gp = gradient(k);
        assert_eq!(gp.gradient.kind, GradientKind::Radial);
        let stops = &gp.gradient.stops;
        assert_eq!(stops.len(), 7);
        // exp(−r²/2) to 3σ: from the splat's opacity at the centre to ~1% of it at the rim.
        let i: f32 = k.name.as_deref().unwrap()["Splat ".len()..].parse().unwrap();
        let opacity = 1.0 / (1.0 + (-i / 10.0).exp());
        assert!((stops[0].opacity - opacity).abs() < 1e-5, "{} vs {opacity}", stops[0].opacity);
        assert!((stops[6].opacity - opacity * (-4.5f32).exp()).abs() < 1e-5);
        assert!(stops.windows(2).all(|w| w[1].opacity < w[0].opacity && w[1].offset > w[0].offset));
        // The extent: the path's own 3σ ellipse, a circle (isotropic splats, orthographic view).
        let geom = gp.geom.unwrap();
        let b = k.geometric_bounds().unwrap();
        assert!((geom.aspect - 1.0).abs() < 1e-4, "{geom:?}");
        assert!(geom.start.distance(b.center()) < 1e-6 && (geom.length() - b.width() / 2.0).abs() < 1e-3, "{geom:?} {b:?}");
    }
    // The most opaque splats win (equal sizes): 20..29.
    let mut names: Vec<u32> = kids.iter().map(|k| k.name.as_deref().unwrap()["Splat ".len()..].parse().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, (20..30).collect::<Vec<_>>());
    assert_eq!(s.doc().unwrap().selection.objects, vec![g.id]);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().doc.layers, before.layers, "one undo step removes it");
}

#[test]
fn styles_place_a_soft_render_and_fit_the_artboard() {
    let mut s = session();
    let r = s.execute("splats.import", &with(data(&grid()), json!({"style": "hybrid", "maxVector": 5}))).unwrap();
    let kids = children(&group(&s, &r));
    assert!(matches!(kids[0].kind, NodeKind::Image(_)), "the soft render underneath");
    assert_eq!(kids.len(), 6);
    // Framed to the artboard by its clipping rectangle.
    let b = group(&s, &r).geometric_bounds().unwrap();
    assert!((b.width() - 800.0).abs() < 1e-6 && (b.height() - 600.0).abs() < 1e-6, "{b:?}");
    let r = s.execute("splats.import", &with(data(&grid()), json!({"style": "vector", "clip": false}))).unwrap();
    assert!(group(&s, &r).geometric_bounds().unwrap().width() > 800.0, "unclipped splats spill past the frame");
    let r = s.execute("splats.import", &with(data(&grid()), json!({"style": "soft", "width": 200, "at": [100, 100]}))).unwrap();
    let kids = children(&group(&s, &r));
    assert_eq!(kids.len(), 1);
    let NodeKind::Image(im) = &kids[0].kind else { panic!() };
    // 200 pt wide at 144 ppi, the artboard's aspect.
    assert_eq!((im.width, im.height), (400, 300));
    let b = kids[0].geometric_bounds().unwrap();
    assert!((b.width() - 200.0).abs() < 1e-6 && b.center().distance(jonzier_geom::Point::new(100.0, 100.0)) < 1e-6, "{b:?}");
}

#[test]
fn colour_by_attribute_and_by_pca() {
    let mut s = session();
    let p = with(
        data(&grid()),
        json!({"style": "vector", "crop": "none", "camera": cam(), "colour": {"attribute": "f_lang_0", "map": ["#000000", "#ffffff"], "range": [0, 29]}}),
    );
    let r = s.execute("splats.import", &p).unwrap();
    let kids = children(&group(&s, &r));
    let colour_of = |name: &str| {
        let k = kids.iter().find(|k| k.name.as_deref() == Some(name)).unwrap();
        gradient(k).gradient.stops[0].color.to_rgb()
    };
    assert_eq!(colour_of("Splat 0"), [0.0, 0.0, 0.0]);
    assert_eq!(colour_of("Splat 29"), [1.0, 1.0, 1.0]);
    let mid = colour_of("Splat 15")[0];
    assert!((mid - 15.0 / 29.0).abs() < 0.01, "{mid}");
    // The default colour: SH degree 0, 0.5 + C0 · f_dc; with only some splats kept, colour
    // matching gives each what the full render shows under it (here: itself, to 8 bits).
    let want = [0.5 + 0.5 * jonzier_splat::SH_C0, 0.5, 0.5 - 0.5 * jonzier_splat::SH_C0];
    for (matching, tol) in [(false, 1e-5), (true, 1.5 / 255.0)] {
        let r =
            s.execute("splats.import", &with(data(&grid()), json!({"style": "vector", "crop": "none", "maxVector": 1, "match": matching}))).unwrap();
        let c = gradient(&children(&group(&s, &r))[0]).gradient.stops[0].color.to_rgb();
        assert!(c.iter().zip(want).all(|(a, b)| (a - b).abs() < tol), "match {matching}: {c:?}");
    }
    // PCA of f_lang_*: the channels vary along one direction, so the first component (red) runs
    // from one end of the grid to the other.
    let r = s.execute("splats.import", &with(data(&grid()), json!({"style": "vector", "crop": "none", "camera": cam(), "colour": "pca"}))).unwrap();
    let kids = children(&group(&s, &r));
    let red = |name: &str| gradient(kids.iter().find(|k| k.name.as_deref() == Some(name)).unwrap()).gradient.stops[0].color.to_rgb()[0];
    assert!((red("Splat 0") - red("Splat 29")).abs() > 0.9, "{} {}", red("Splat 0"), red("Splat 29"));
    // Unknown attributes are named in the error.
    let err = s.execute("splats.import", &with(data(&grid()), json!({"colour": {"attribute": "nope"}}))).unwrap_err().to_string();
    assert!(err.contains("nope") && err.contains("f_lang_0"), "{err}");
}

#[test]
fn a_rotated_anisotropic_splat_exports_an_elliptical_gradient() {
    // Long along x, turned 30° about the view axis.
    let h = 15f32.to_radians();
    let ply = write_gaussians(
        &[[0.0; 3]],
        &[[0.0, (0.25f32).ln(), (0.25f32).ln()]],
        &[[h.cos(), 0.0, 0.0, h.sin()]],
        &[[1.0, 0.0, 0.0]],
        &[3.0],
        &BTreeMap::new(),
    );
    let mut s = session();
    let r = s.execute("splats.import", &with(data(&ply), json!({"style": "vector", "camera": {"orthographic": true, "distance": 10}}))).unwrap();
    let kids = children(&group(&s, &r));
    let geom = gradient(&kids[0]).geom.unwrap();
    let v = geom.end - geom.start;
    assert!((v.y.atan2(v.x).to_degrees().rem_euclid(180.0) - 30.0).abs() < 0.01, "{geom:?}");
    assert!((geom.aspect - 0.25).abs() < 0.01, "{geom:?}");
    let svg = jonzier_svg::export(&s.doc().unwrap().doc, &Default::default());
    assert!(svg.contains("gradientTransform=\"matrix(0.866025 0.5 ") || svg.contains("gradientTransform=\"matrix(-0.866025 -0.5 "), "{svg}");
    assert!(svg.contains("gradientUnits=\"userSpaceOnUse\""));
}

#[test]
fn very_large_art_is_chosen_in_a_scaled_view() {
    // 20 000 pt wide: the vector view is capped, the ellipses scaled back up.
    let mut s = session();
    let p = with(data(&grid()), json!({"style": "vector", "crop": "none", "camera": cam(), "width": 20000, "height": 15000, "at": [400, 300]}));
    let r = s.execute("splats.import", &p).unwrap();
    assert_eq!(r["vector"], 30);
    let g = group(&s, &r);
    let b = g.geometric_bounds().unwrap();
    assert!((b.width() - 20000.0).abs() < 1e-6, "{b:?}");
    // The grid spans the same share of the frame as at 800 pt: splat 0 to splat 5 is 5 units of
    // an 18.65-unit-tall orthographic view.
    let kids = children(&g);
    let c = |n: &str| kids.iter().find(|k| k.name.as_deref() == Some(n)).unwrap().geometric_bounds().unwrap().center();
    let span = c("Splat 5").x - c("Splat 0").x;
    let want = 5.0 / (2.0 * 20.0 * 25f64.to_radians().tan()) * 15000.0;
    assert!((span - want).abs() < want * 1e-3, "{span} vs {want}");
}

#[test]
fn info_reports_counts_bounds_and_attributes() {
    let mut s = Session::new();
    let r = s.execute("splats.info", &data(&grid())).unwrap();
    assert_eq!(r["format"], "ply");
    assert_eq!(r["splats"], 30);
    assert_eq!(r["attributes"], json!(["f_lang_0", "f_lang_1", "f_lang_2"]));
    assert_eq!(r["groups"], json!([{"prefix": "f_lang_", "channels": 3}]));
    assert_eq!(r["bounds"]["max"], json!([5.0, 4.0, 0.0]));
}

#[test]
fn bad_params_and_files_are_errors() {
    let mut s = session();
    let d = data(&grid());
    for (extra, needle) in [
        (json!({"style": "oil"}), "style"),
        (json!({"maxVector": -1}), "maxVector"),
        (json!({"camera": {"fov": 0}}), "fov"),
        (json!({"camera": {"up": [0, 0, 0]}}), "up"),
        (json!({"crop": {"min": [100, 100, 100], "max": [101, 101, 101]}}), "crop"),
        (json!({"crop": 5}), "crop"),
        (json!({"colour": "plaid"}), "colour"),
        (json!({"width": -5}), "width"),
        (json!({"camera": {"azimuth": 180, "distance": 0.001, "fov": 1}}), "in view"),
    ] {
        let err = s.execute("splats.import", &with(d.clone(), extra.clone())).unwrap_err().to_string();
        assert!(err.contains(needle), "{extra}: {err}");
    }
    let err = s.execute("splats.import", &json!({"name": "x.ply", "dataBase64": "AAAA"})).unwrap_err().to_string();
    assert!(err.contains("x.ply"), "{err}");
    assert!(s.execute("splats.info", &json!({})).is_err());
    assert!(s.doc().unwrap().history.undo.is_empty(), "failed imports change nothing");
}
