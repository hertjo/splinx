//! Conic and diamond gradients and Repeat/Reflect in PDF: a conic is a sweep shading (an image in
//! PDF/A), a diamond four axial shadings, repeats axial and radial shadings over their runs.

use splinx_color::{Color, Gradient, GradientGeom, GradientKind, GradientPaint, GradientSpread, GradientStop, Paint};
use splinx_doc::{Appearance, Document, Node, NodeId};
use splinx_geom::{Point, Rect, shapes};

use crate::{PdfOptions, Standard, export_with_report};

fn doc(g: Gradient) -> Document {
    let mut gp = GradientPaint::new(g);
    gp.geom = Some(GradientGeom { start: Point::new(100.0, 80.0), end: Point::new(150.0, 80.0), aspect: 1.0, focal: None });
    let mut d = Document::new(200.0, 160.0);
    let mut n = Node::path(
        NodeId(0),
        shapes::rectangle(Rect::new(20.0, 20.0, 180.0, 140.0)),
        Appearance::basic(Paint::Gradient(Box::new(gp)), Paint::None, 0.0),
    );
    n.id = d.alloc_id();
    let l = d.layers[0].id;
    d.insert(Some(l), 0, n).unwrap();
    d
}

fn stops() -> Vec<GradientStop> {
    vec![GradientStop::new(0.0, Color::rgb(1.0, 0.2, 0.1)), GradientStop::new(1.0, Color::rgb(0.1, 0.3, 1.0))]
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Does the file hold an image XObject?
fn has_image(s: &str) -> bool {
    s.contains("/Subtype/Image") || s.contains("/Subtype /Image")
}

#[test]
fn a_conic_is_a_sweep_shading_and_an_image_in_pdf_a() {
    let d = doc(Gradient::new(GradientKind::Conic, stops()));
    let opts = PdfOptions::uncompressed();
    let r = export_with_report(&d, &opts).unwrap();
    let s = text(&r.bytes);
    assert!(s.contains("/ShadingType 1") && s.contains("/FunctionType 4"), "a function shading");
    assert!(!has_image(&s));
    let mut a = PdfOptions::uncompressed();
    (a.settings.standard, a.settings.compatibility) = (Standard::PdfA2b, Standard::PdfA2b.version());
    a.created = Some(1_700_000_000);
    let r = export_with_report(&d, &a).unwrap();
    let s = text(&r.bytes);
    assert!(!s.contains("/FunctionType 4"), "{:?}", r.warnings);
    assert!(has_image(&s), "{:?}", r.warnings);
}

#[test]
fn a_diamond_is_four_axial_shadings_and_repeats_are_written_out() {
    let mut g = Gradient::new(GradientKind::Diamond, stops());
    g.spread = GradientSpread::Reflect;
    g.repeats = 2;
    let r = export_with_report(&doc(g), &PdfOptions::uncompressed()).unwrap();
    let s = text(&r.bytes);
    assert_eq!(s.matches("/ShadingType 2").count(), 4, "{:?}", r.warnings);
    assert!(r.warnings.iter().any(|w| w.contains("four linear")));
    let mut lin = Gradient::new(GradientKind::Linear, stops());
    lin.spread = GradientSpread::Repeat;
    lin.repeats = 4;
    let r = export_with_report(&doc(lin), &PdfOptions::uncompressed()).unwrap();
    let s = text(&r.bytes);
    assert!(s.contains("/ShadingType 2") && !s.contains("/FunctionType 4"));
}
