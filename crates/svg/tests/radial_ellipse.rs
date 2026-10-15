//! Elliptical, rotated radial gradients: written as a unit-free circle with a `gradientTransform`
//! matrix in user space, and read back (from our own files and from foreign ones) as the same
//! extent ellipse. Circles keep their plain `cx`/`cy`/`r` form.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use jonzier_color::{Gradient, GradientGeom, GradientKind, GradientPaint, Paint};
use jonzier_doc::{Appearance, Document, Node};
use jonzier_geom::{Point, Rect, Vec2, shapes};
use jonzier_svg::{ExportOptions, export, import};

fn doc(geom: GradientGeom) -> Document {
    let mut gp = GradientPaint::new(Gradient { kind: GradientKind::Radial, ..Gradient::default() });
    gp.geom = Some(geom);
    let mut d = Document::new(200.0, 200.0);
    let l = d.layers[0].id;
    let id = d.alloc_id();
    let ap = Appearance::basic(Paint::Gradient(Box::new(gp)), Paint::None, 0.0);
    d.insert(Some(l), 0, Node::path(id, shapes::rectangle(Rect::new(0.0, 0.0, 200.0, 200.0)), ap)).unwrap();
    d
}

fn geom(d: &Document) -> GradientGeom {
    let mut out = None;
    d.walk(|n| {
        if let Paint::Gradient(g) = n.appearance.fill_paint() {
            out = g.geom;
        }
    });
    out.expect("a gradient fill")
}

/// The same extent ellipse: the gradient parameter agrees everywhere we sample.
fn same_extent(a: &GradientGeom, b: &GradientGeom) {
    for y in (0..=200).step_by(20) {
        for x in (0..=200).step_by(20) {
            let p = Point::new(x as f64, y as f64);
            let (s, t) = (a.param_at(GradientKind::Radial, p), b.param_at(GradientKind::Radial, p));
            assert!((s - t).abs() < 2e-3, "{p:?}: {s} vs {t}\n{a:?}\n{b:?}");
        }
    }
}

#[test]
fn a_rotated_ellipse_writes_a_gradient_transform_and_reads_it_back() {
    let angle = 30f64.to_radians();
    let c = Point::new(100.0, 100.0);
    let g = GradientGeom { start: c, end: c + Vec2::new(angle.cos(), angle.sin()) * 80.0, aspect: 0.4, focal: None };
    let svg = export(&doc(g), &ExportOptions::default());
    // cos 30°, sin 30°; the minor axis is 0.4 × the major (unit-scale terms get 3 more decimals).
    assert!(
        svg.contains(r#"cx="0" cy="0" r="80" gradientTransform="matrix(0.866025 0.5 -0.2 0.34641 100 100)" gradientUnits="userSpaceOnUse""#),
        "{svg}"
    );
    let back = geom(&import(&svg).unwrap());
    assert!(back.start.distance(c) < 1e-3 && (back.aspect - 0.4).abs() < 2e-3, "{back:?}");
    assert!((back.length() - 80.0).abs() < 0.05 && (back.angle_deg() - g.angle_deg()).abs() < 0.1, "{back:?}");
    same_extent(&g, &back);
    // And out again: the same bytes.
    assert_eq!(export(&import(&svg).unwrap(), &ExportOptions::default()), svg);
}

#[test]
fn a_circle_keeps_the_plain_form() {
    let g = GradientGeom { start: Point::new(100.0, 100.0), end: Point::new(180.0, 100.0), aspect: 1.0, focal: None };
    let svg = export(&doc(g), &ExportOptions::default());
    assert!(svg.contains(r#"<radialGradient id="radial-gradient-1" cx="100" cy="100" r="80" gradientUnits="userSpaceOnUse">"#), "{svg}");
    assert!(!svg.contains("gradientTransform"), "{svg}");
}

#[test]
fn a_foreign_gradient_transform_reads_as_the_ellipse_it_draws() {
    // A unit circle in the object's bounding box, rotated and squashed by the transform.
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
        <radialGradient id="g" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse"
            gradientTransform="translate(100 100) rotate(-45) scale(70 20)">
            <stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient>
        <rect width="200" height="200" fill="url(#g)"/></svg>"##;
    let g = geom(&import(svg).unwrap());
    let u = Vec2::new(1.0, -1.0) / 2f64.sqrt();
    let want = GradientGeom { start: Point::new(100.0, 100.0), end: Point::new(100.0, 100.0) + u * 70.0, aspect: 20.0 / 70.0, focal: None };
    same_extent(&want, &g);
    // Written back with its rotation.
    let out = export(&import(svg).unwrap(), &ExportOptions::default());
    assert!(out.contains("gradientTransform=\"matrix(0.707107 -0.707107"), "{out}");
}
