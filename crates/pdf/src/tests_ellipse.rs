//! Elliptical, rotated radial gradients: a radial shading of the extent circle under a pattern
//! matrix that squashes and rotates it, and back in as the same ellipse.

use jonzier_color::{Gradient, GradientGeom, GradientKind, GradientPaint, Paint};
use jonzier_doc::{Appearance, Document, Node};
use jonzier_geom::{Point, Rect, Vec2, shapes};
use jonzier_testkit::raster::{assert_similar, render_artboard};

use crate::*;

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

/// The numbers of the first `/key [ … ]` array in `pdf`.
fn array(pdf: &str, key: &str) -> Vec<f64> {
    let at = pdf.find(&format!("/{key}")).unwrap_or_else(|| panic!("no /{key}"));
    let rest = &pdf[at..];
    let (open, close) = (rest.find('[').unwrap(), rest.find(']').unwrap());
    rest[open + 1..close].split_whitespace().map(|s| s.parse().unwrap()).collect()
}

fn rotated() -> GradientGeom {
    let angle = 30f64.to_radians();
    let c = Point::new(100.0, 80.0);
    GradientGeom { start: c, end: c + Vec2::new(angle.cos(), angle.sin()) * 80.0, aspect: 0.4, focal: None }
}

#[test]
fn the_shading_matrix_maps_the_circle_onto_the_extent_ellipse() {
    let g = rotated();
    let bytes = export(&doc(g), &PdfOptions::uncompressed()).unwrap();
    let pdf = String::from_utf8_lossy(&bytes);
    assert!(pdf.contains("/ShadingType 3"), "a radial shading");
    let m = array(&pdf, "Matrix");
    let coords = array(&pdf, "Coords");
    assert_eq!((m.len(), coords.len()), (6, 6));
    // Not a plain scale: the matrix rotates (off-diagonal terms) and squashes (|det| = aspect).
    assert!(m[1].abs() > 0.05 && m[2].abs() > 0.05, "{m:?}");
    assert!(((m[0] * m[3] - m[1] * m[2]).abs() - 0.4).abs() < 0.02, "{m:?}");
    // Points on the outer circle land on the ellipse (pattern space → PDF page, y up, 200 tall).
    let (cx, cy, r) = (coords[3], coords[4], coords[5]);
    for k in 0..12 {
        let phi = k as f64 * std::f64::consts::PI / 6.0;
        let (x, y) = (cx + r * phi.cos(), cy + r * phi.sin());
        let page = Point::new(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        let doc_pt = Point::new(page.x, 200.0 - page.y);
        let t = g.param_at(GradientKind::Radial, doc_pt);
        assert!((t - 1.0).abs() < 0.02, "φ={phi:.2}: {doc_pt:?} has t={t}");
    }
}

#[test]
fn a_rotated_ellipse_round_trips() {
    let d = doc(rotated());
    let back = import(&export(&d, &PdfOptions::default()).unwrap()).unwrap();
    let (a, b) = (geom(&d), geom(&back));
    for p in [Point::new(30.0, 100.0), Point::new(100.0, 170.0), Point::new(140.0, 60.0), Point::new(90.0, 125.0), Point::new(160.0, 110.0)] {
        let (s, t) = (a.param_at(GradientKind::Radial, p), b.param_at(GradientKind::Radial, p));
        assert!((s - t).abs() < 2e-3, "{p:?}: {s} vs {t}: {b:?}");
    }
    assert_similar(&render_artboard(&back), &render_artboard(&d), 3.0, 0.01);
}
