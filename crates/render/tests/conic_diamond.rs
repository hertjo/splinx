//! Conic and diamond gradients, hue mixing and Repeat/Reflect on the canvas: the pixels follow the
//! model's gradient parameter, spread and mix.

use splinx_color::{Color, Gradient, GradientGeom, GradientKind, GradientMethod, GradientPaint, GradientSpread, GradientStop, Paint};
use splinx_doc::{Appearance, Document};
use splinx_geom::{Point, Rect, shapes};
use splinx_testkit::fixtures::DocBuilder;
use splinx_testkit::raster::{Image, render_view};

/// A 100 pt square filled with `g` on `geom`.
fn square(g: &Gradient, geom: GradientGeom) -> Document {
    let mut gp = GradientPaint::new(g.clone());
    gp.geom = Some(geom);
    let mut b = DocBuilder::new(100.0, 100.0);
    b.path(shapes::rectangle(Rect::new(0.0, 0.0, 100.0, 100.0)), Appearance::basic(Paint::Gradient(Box::new(gp)), Paint::None, 0.0), |_| {});
    b.build()
}

/// Every pixel on a grid away from `skip` matches the model's colour within `tol` levels.
fn assert_follows_model(img: &Image, g: &Gradient, geom: &GradientGeom, tol: u8, skip: impl Fn(Point) -> bool) {
    for y in (2..100).step_by(6) {
        for x in (2..100).step_by(6) {
            let p = Point::new(x as f64 + 0.5, y as f64 + 0.5);
            if skip(p) {
                continue;
            }
            // The pixel's mean colour (where the colours turn fast, a pixel spans several).
            let mut acc = [0.0f32; 3];
            for (dx, dy) in [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3), (0.0, 0.0)] {
                let q = Point::new(p.x + dx, p.y + dy);
                let c = g.sample(g.spread_param(geom.param_at(g.kind, q)).clamp(0.0, 1.0) as f32).0.to_rgb();
                (0..3).for_each(|k| acc[k] += c[k] / 5.0);
            }
            let t = g.spread_param(geom.param_at(g.kind, p));
            let want = acc.map(|v| (v * 255.0).round() as u8);
            let got = img.over_white(x, y);
            for k in 0..3 {
                assert!(got[k].abs_diff(want[k]) <= tol, "{:?} ({x},{y}) t={t:.3}: got {got:?}, want {want:?}", g.kind);
            }
        }
    }
}

fn three() -> Vec<GradientStop> {
    vec![
        GradientStop::new(0.0, Color::rgb(0.95, 0.3, 0.1)),
        GradientStop::new(0.6, Color::rgb(0.1, 0.4, 0.9)),
        GradientStop::new(1.0, Color::rgb(0.9, 0.9, 0.3)),
    ]
}

#[test]
fn a_conic_sweeps_clockwise_from_its_vector_and_mirrors() {
    let g = Gradient::new(GradientKind::Conic, three());
    let c = Point::new(50.0, 50.0);
    // Near the centre and the seam (along the vector, to the right) a pixel mixes two turns.
    let skip = |p: Point| p.distance(c) < 6.0 || (p.x > 50.0 && (p.y - 50.0).abs() < 3.0);
    for aspect in [1.0, -0.6] {
        let geom = GradientGeom { start: c, end: Point::new(90.0, 50.0), aspect, focal: None };
        assert_follows_model(&render_view(&square(&g, geom), 100, 100), &g, &geom, 6, skip);
    }
}

#[test]
fn a_diamond_follows_its_squares() {
    let g = Gradient::new(GradientKind::Diamond, three());
    let geom = GradientGeom { start: Point::new(45.0, 55.0), end: Point::new(80.0, 40.0), aspect: 0.7, focal: None };
    assert_follows_model(&render_view(&square(&g, geom), 100, 100), &g, &geom, 6, |_| false);
}

#[test]
fn repeat_and_reflect_with_hue_mixing_follow_the_model() {
    for (kind, spread) in [
        (GradientKind::Linear, GradientSpread::Reflect),
        (GradientKind::Radial, GradientSpread::Repeat),
        (GradientKind::Conic, GradientSpread::Reflect),
        (GradientKind::Diamond, GradientSpread::Repeat),
    ] {
        let mut g = Gradient::new(kind, vec![GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)), GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0))]);
        g.method = GradientMethod::HueCounterclockwise;
        g.spread = spread;
        g.repeats = 3;
        let c = Point::new(50.0, 50.0);
        let geom = GradientGeom { start: c, end: Point::new(90.0, 50.0), aspect: 1.0, focal: None };
        // Where a Repeat run starts again the colour jumps: pixels there mix both sides.
        let skip = |p: Point| {
            let t = g.spread_param(geom.param_at(kind, p));
            let edge = spread == GradientSpread::Repeat && !(0.06..=0.94).contains(&t);
            let seam = kind == GradientKind::Conic && (p.distance(c) < 8.0 || (p.x > 50.0 && (p.y - 50.0).abs() < 3.0));
            edge || seam
                || (kind == GradientKind::Conic && {
                    let a = geom.param_at(kind, p) * 3.0;
                    (a - a.round()).abs() < 0.03
                })
        };
        assert_follows_model(&render_view(&square(&g, geom), 100, 100), &g, &geom, 12, skip);
    }
}
