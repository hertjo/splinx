//! Freeform gradients: the rendered colour grid against the colour field.

use super::*;
use splinx_color::freeform::spread_scale;
use splinx_color::{Color, Freeform, FreeformPoint, Gradient, GradientKind, GradientPaint, Paint};
use splinx_doc::{Appearance, Node};
use splinx_geom::{Point, shapes};

/// Red at the top left, blue at the bottom right, a half-transparent green at the top right.
fn freeform() -> Freeform {
    let p = |x, y, c, opacity| FreeformPoint { opacity, spread: 0.1, ..FreeformPoint::new(Point::new(x, y), c) };
    Freeform {
        points: vec![
            p(20.0, 20.0, Color::rgb(1.0, 0.0, 0.0), 1.0),
            p(80.0, 80.0, Color::rgb(0.0, 0.0, 1.0), 1.0),
            p(80.0, 20.0, Color::rgb(0.0, 1.0, 0.0), 0.5),
        ],
        ..Default::default()
    }
}

fn paint(f: Option<Freeform>) -> Paint {
    let mut g = GradientPaint::new(Gradient { kind: GradientKind::Freeform, ..Default::default() });
    g.freeform = f;
    Paint::Gradient(Box::new(g))
}

/// A 100 × 100 document with `shape` (on 0..100) painted `fill`, at `opacity`.
fn doc(shape: splinx_geom::PathData, fill: Paint, opacity: f32) -> Document {
    let mut d = Document::new(100.0, 100.0);
    let id = d.alloc_id();
    let mut n = Node::path(id, shape, Appearance::basic(fill, Paint::None, 0.0));
    n.opacity = opacity;
    d.insert(Some(d.layers[0].id), 0, n).unwrap();
    d
}

fn render(d: &Document) -> Rendered {
    Renderer::new().render(d, 100, 100, Affine::IDENTITY, &RenderOptions { background: Some([255, 255, 255, 255]), ..Default::default() })
}

/// The field's colour at `p` composited over white (8-bit).
fn expected(f: &Freeform, p: Point, opacity: f32) -> [u8; 4] {
    let ([r, g, b], a) = f.field(spread_scale(Rect::new(0.0, 0.0, 100.0, 100.0))).sample(p);
    let a = a * opacity;
    let q = |v: f32| ((v * a + (1.0 - a)) * 255.0).round() as u8;
    [q(r), q(g), q(b), 255]
}

fn near(a: [u8; 4], b: [u8; 4], tol: i32) -> bool {
    a.iter().zip(b).all(|(x, y)| (*x as i32 - y as i32).abs() <= tol)
}

#[test]
fn the_rendered_grid_follows_the_colour_field() {
    let f = freeform();
    let r = render(&doc(shapes::rectangle(Rect::new(0.0, 0.0, 100.0, 100.0)), paint(Some(f.clone())), 1.0));
    assert_eq!(r.pixel(20, 20), [255, 0, 0, 255], "the red point's colour");
    assert_eq!(r.pixel(80, 80), [0, 0, 255, 255], "the blue point's colour");
    for (x, y) in [(50, 50), (35, 60), (65, 30), (10, 90), (95, 5), (50, 20)] {
        let want = expected(&f, Point::new(x as f64 + 0.5, y as f64 + 0.5), 1.0);
        assert!(near(r.pixel(x, y), want, 6), "({x}, {y}): {:?} vs {want:?}", r.pixel(x, y));
    }
}

#[test]
fn the_grid_is_clipped_to_the_path_and_takes_the_object_opacity() {
    let f = freeform();
    let r = render(&doc(shapes::ellipse(Rect::new(0.0, 0.0, 100.0, 100.0)), paint(Some(f.clone())), 0.5));
    assert_eq!(r.pixel(2, 2), [255, 255, 255, 255], "outside the ellipse");
    let want = expected(&f, Point::new(50.5, 50.5), 0.5);
    assert!(near(r.pixel(50, 50), want, 6), "{:?} vs {want:?}", r.pixel(50, 50));
}

#[test]
fn unplaced_freeform_gradients_seed_points_on_the_box() {
    // Without points: the automatic ones, coloured white → black along the default stops.
    let r = render(&doc(shapes::rectangle(Rect::new(0.0, 0.0, 100.0, 100.0)), paint(None), 1.0));
    let auto = Freeform::auto(Rect::new(0.0, 0.0, 100.0, 100.0), &Gradient::default(), &|_| true);
    let at = |i: usize| auto.points[i].at;
    // (Pixel centres sit half a pixel off the points.)
    assert!(near(r.pixel(at(0).x as u32, at(0).y as u32), [255, 255, 255, 255], 3));
    assert!(near(r.pixel(at(3).x as u32, at(3).y as u32), [0, 0, 0, 255], 3));
}

#[test]
fn strokes_take_freeform_paint() {
    let mut d = Document::new(100.0, 100.0);
    let id = d.alloc_id();
    let line = shapes::rectangle(Rect::new(20.0, 20.0, 80.0, 80.0));
    let n = Node::path(id, line, Appearance::basic(Paint::None, paint(Some(freeform())), 10.0));
    d.insert(Some(d.layers[0].id), 0, n).unwrap();
    let r = render(&d);
    assert_eq!(r.pixel(20, 20), [255, 0, 0, 255], "the stroke's corner sits on the red point");
    assert_eq!(r.pixel(50, 50), [255, 255, 255, 255], "unfilled inside");
}

/// A smooth solid's two faces side by side, each a linear gradient carrying its exact shading (triangles of
/// corner colours), painted one after the other with an edge through the middle of a pixel column.
fn two_shaded_faces(bg: [u8; 4]) -> Rendered {
    let corner = |x: f64, y: f64, c: Color| FreeformPoint::new(Point::new(x, y), c);
    let (a, b) = (Color::rgb(0.3, 0.5, 0.8), Color::rgb(0.6, 0.7, 0.9));
    let face = |x0: f64, x1: f64, c0: Color, c1: Color| {
        let f = Freeform {
            points: vec![corner(x0, 10.0, c0), corner(x1, 10.0, c1), corner(x1, 90.0, c1), corner(x0, 90.0, c0)],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            ..Default::default()
        };
        let mut g = GradientPaint::new(Gradient { kind: GradientKind::Linear, ..Default::default() });
        g.freeform = Some(f);
        (shapes::rectangle(Rect::new(x0, 10.0, x1, 90.0)), Paint::Gradient(Box::new(g)))
    };
    let mut d = Document::new(100.0, 100.0);
    let l = d.layers[0].id;
    for (path, fill) in [face(10.0, 50.5, a, b), face(50.5, 90.0, b, a)] {
        let id = d.alloc_id();
        d.insert(Some(l), 0, Node::path(id, path, Appearance::basic(fill, Paint::None, 0.0))).unwrap();
    }
    Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &RenderOptions { background: Some(bg), ..Default::default() })
}

#[test]
fn shaded_faces_meet_without_a_seam() {
    // on black, any background showing through the shared edge would darken it
    for bg in [[0, 0, 0, 255], [255, 255, 255, 255]] {
        let r = two_shaded_faces(bg);
        for y in [20, 50, 80] {
            let (l, m, rt) = (r.pixel(49, y), r.pixel(50, y), r.pixel(51, y));
            for k in 0..3 {
                let between = (l[k].min(rt[k]) as i32 - 2)..=(l[k].max(rt[k]) as i32 + 2);
                assert!(between.contains(&(m[k] as i32)), "the edge pixel {m:?} lies between its neighbours {l:?} and {rt:?} on {bg:?}");
            }
        }
    }
}
