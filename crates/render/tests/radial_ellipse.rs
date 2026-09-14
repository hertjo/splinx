//! Elliptical, rotated radial gradients: the extent is an ellipse centred on the start, its major
//! axis the vector (start → end), its minor axis `aspect` × the vector's length. The pixels along
//! both axes follow the gradient exactly.

use jonzier_color::{Gradient, GradientGeom, GradientKind, GradientPaint, Paint};
use jonzier_doc::{Appearance, Document};
use jonzier_geom::{Point, Rect, Vec2, shapes};
use jonzier_testkit::fixtures::DocBuilder;
use jonzier_testkit::raster::{Image, render_view};

/// A 200 pt square filled with a white-to-black radial on `geom`.
fn radial(geom: GradientGeom) -> Document {
    let mut gp = GradientPaint::new(Gradient { kind: GradientKind::Radial, ..Gradient::default() });
    gp.geom = Some(geom);
    let mut b = DocBuilder::new(200.0, 200.0);
    b.path(shapes::rectangle(Rect::new(0.0, 0.0, 200.0, 200.0)), Appearance::basic(Paint::Gradient(Box::new(gp)), Paint::None, 0.0), |_| {});
    b.build()
}

/// The red channel over white at document point `p` (the pixel whose centre is nearest).
fn red_at(img: &Image, p: Point) -> u8 {
    img.over_white((p.x - 0.5).round() as u32, (p.y - 0.5).round() as u32)[0]
}

/// White → black at gradient parameter `t` (padded past the extent).
fn want(t: f64) -> u8 {
    ((1.0 - t.clamp(0.0, 1.0)) * 255.0).round() as u8
}

#[test]
fn a_rotated_ellipse_follows_its_axes() {
    let centre = Point::new(100.0, 100.0);
    let angle = 30f64.to_radians();
    let (major, aspect) = (80.0, 0.4);
    let u = Vec2::new(angle.cos(), angle.sin());
    let w = Vec2::new(-u.y, u.x);
    let geom = GradientGeom { start: centre, end: centre + u * major, aspect, focal: None };
    let img = render_view(&radial(geom), 200, 200);
    // Along the major axis the gradient reaches black at 80 pt, along the minor axis at 32 pt.
    for k in 0..=10 {
        let d = k as f64 * 0.1;
        for sign in [-1.0, 1.0] {
            let on_major = centre + u * (sign * d * major);
            let on_minor = centre + w * (sign * d * major * aspect);
            let (a, b) = (red_at(&img, on_major), red_at(&img, on_minor));
            assert!(a.abs_diff(want(d)) <= 8, "major {d:.1}: got {a}, want {}", want(d));
            assert!(b.abs_diff(want(d)) <= 12, "minor {d:.1}: got {b}, want {}", want(d));
        }
    }
    // Halfway out it is mid grey along both axes, but at the same distance across the vector it
    // is already black: the extent is an ellipse, not a circle.
    let across = centre + w * (0.5 * major);
    assert!(red_at(&img, across) < 10, "{}", red_at(&img, across));
    // Every sampled pixel follows the model's parameter.
    for y in (4..200).step_by(9) {
        for x in (4..200).step_by(9) {
            let p = Point::new(x as f64 + 0.5, y as f64 + 0.5);
            let t = geom.param_at(GradientKind::Radial, p);
            let got = img.over_white(x, y)[0];
            assert!(got.abs_diff(want(t)) <= 8, "({x},{y}) t={t:.3}: got {got}, want {}", want(t));
        }
    }
}

#[test]
fn aspect_100_without_rotation_is_the_circle() {
    let c = Point::new(100.0, 100.0);
    let circle = render_view(&radial(GradientGeom { start: c, end: Point::new(170.0, 100.0), aspect: 1.0, focal: None }), 200, 200);
    for (dx, dy) in [(35.0, 0.0), (0.0, 35.0), (-24.75, 24.75)] {
        let got = red_at(&circle, c + Vec2::new(dx, dy));
        assert!(got.abs_diff(want(0.5)) <= 6, "({dx},{dy}): {got}");
    }
}
