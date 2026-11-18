//! Gradients SVG has no element for: a conic fill of opaque stops is written as solid wedges
//! clipped to its shape, a diamond one as four linear gradients (one a quadrant), translucent ones
//! as images; read back, each looks as the canvas paints it. Repeat and Reflect become
//! `spreadMethod` and read back as the gradient's own spread.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use splinx_color::{Color, Gradient, GradientGeom, GradientKind, GradientMethod, GradientPaint, GradientSpread, GradientStop, Paint};
use splinx_doc::{Appearance, Document, Node, NodeId};
use splinx_geom::{Point, Rect, shapes};
use splinx_svg::{ExportOptions, export_full, import};
use splinx_testkit::raster::{assert_similar, render_artboard};

fn rgb3() -> Vec<GradientStop> {
    vec![
        GradientStop::new(0.0, Color::rgb(0.9, 0.2, 0.1)),
        GradientStop::new(0.5, Color::rgb(0.2, 0.4, 0.9)),
        GradientStop::new(1.0, Color::rgb(0.95, 0.85, 0.2)),
    ]
}

fn placed(g: Gradient, aspect: f64) -> Paint {
    let mut p = GradientPaint::new(g);
    p.geom = Some(GradientGeom { start: Point::new(100.0, 80.0), end: Point::new(160.0, 90.0), aspect, focal: None });
    Paint::Gradient(Box::new(p))
}

/// A 200 × 160 document holding a shape filled with `fill`.
fn doc_with(fill: Paint) -> Document {
    let mut d = Document::new(200.0, 160.0);
    let mut n = Node::path(NodeId(0), shapes::ellipse(Rect::new(15.0, 10.0, 185.0, 150.0)), Appearance::basic(fill, Paint::None, 0.0));
    n.id = d.alloc_id();
    let l = d.layers[0].id;
    d.insert(Some(l), 0, n).unwrap();
    d
}

#[test]
fn a_conic_fill_is_wedges_that_read_back_alike() {
    let d = doc_with(placed(Gradient::new(GradientKind::Conic, rgb3()), 1.0));
    let o = export_full(&d, &ExportOptions::default(), None);
    assert!(!o.svg.contains("<image ") && o.svg.contains("<clipPath"), "{}", &o.svg[..400.min(o.svg.len())]);
    assert_eq!(o.svg.matches("<path d=").count() - 1, 360, "a wedge a degree");
    assert!(o.warnings.iter().any(|w| w.contains("wedges")), "{:?}", o.warnings);
    assert_similar(&render_artboard(&d), &render_artboard(&import(&o.svg).unwrap()), 6.0, 0.01);
}

#[test]
fn a_diamond_fill_is_four_linear_gradients_that_read_back_alike() {
    let mut g = Gradient::new(GradientKind::Diamond, rgb3());
    g.spread = GradientSpread::Reflect;
    g.repeats = 2;
    let d = doc_with(placed(g, 0.7));
    let o = export_full(&d, &ExportOptions::default(), None);
    assert_eq!(o.svg.matches("<linearGradient").count(), 4, "one a quadrant");
    assert!(o.svg.contains("spreadMethod=\"reflect\""));
    assert_similar(&render_artboard(&d), &render_artboard(&import(&o.svg).unwrap()), 6.0, 0.01);
}

#[test]
fn translucent_conic_and_diamond_fills_are_images() {
    for kind in [GradientKind::Conic, GradientKind::Diamond] {
        // One opacity throughout: the canvas mixes colours premultiplied, the image as the model does, and
        // those agree when the opacity doesn't change between stops.
        let mut stops = rgb3();
        stops.iter_mut().for_each(|s| s.opacity = 0.6);
        let d = doc_with(placed(Gradient::new(kind, stops), 1.0));
        let o = export_full(&d, &ExportOptions::default(), None);
        assert_eq!(o.svg.matches("<image ").count(), 1, "{kind:?}");
        assert_similar(&render_artboard(&d), &render_artboard(&import(&o.svg).unwrap()), 8.0, 0.02);
    }
}

#[test]
fn hue_mixing_and_repeats_survive_export() {
    // A linear gradient mixed around the hue wheel is written as stops on its curve; repeats are a
    // spreadMethod over one run, which reads back as the gradient's own spread.
    let mut g = Gradient::new(
        GradientKind::Linear,
        vec![GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)), GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0))],
    );
    g.method = GradientMethod::HueCounterclockwise;
    g.spread = GradientSpread::Repeat;
    g.repeats = 3;
    let d = doc_with(placed(g, 1.0));
    let o = export_full(&d, &ExportOptions::default(), None);
    // Counter-clockwise from red to blue passes yellow, green and cyan.
    assert!(o.svg.contains("spreadMethod=\"repeat\"") && o.svg.contains("#00ff00") && o.svg.contains("#ffff00"), "{}", o.svg);
    let back = import(&o.svg).unwrap();
    assert_similar(&render_artboard(&d), &render_artboard(&back), 4.0, 0.01);
    let mut found = None;
    back.walk(|n| {
        if let Paint::Gradient(g) = n.appearance.fill_paint() {
            found = Some(g.gradient.spread);
        }
    });
    assert_eq!(found, Some(GradientSpread::Repeat));
}
