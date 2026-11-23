//! Images drawn at whole pixels (cached drop shadows, flattened backdrops, offscreen groups) ignore
//! the paint transform an earlier gradient or pattern fill left on the context: a stale one moved the
//! shadow's raster, so the shadow vanished and, at some scales, its far edge showed as a grey bar.

use std::sync::Arc;

use serde_json::json;
use splinx_color::{Color, Gradient, GradientGeom, GradientKind, GradientPaint, GradientStop, Paint};
use splinx_doc::{Appearance, Effect, Node, NodeId, NodeKind, Place3d};
use splinx_geom::{Point, shapes};

use super::*;

fn rect(id: u64, r: Rect, radius: f64, fill: Paint) -> Node {
    Node::path(NodeId(id), shapes::rounded_rectangle(r, radius), Appearance::basic(fill, Paint::None, 0.0))
}

fn solid(c: Color) -> Paint {
    Paint::solid(c)
}

fn rgb(hex: u32) -> Color {
    Color::rgb(((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0)
}

/// The card of the explainer's top panel: a light rounded rectangle with a soft drop shadow (blur 18, opacity 12).
fn card(id: u64) -> Node {
    let mut c = Node::path(
        NodeId(id),
        shapes::rounded_rectangle(Rect::new(24.0, 62.0, 516.0, 268.0), 20.0),
        Appearance::basic(solid(rgb(0xFCFAF6)), solid(rgb(0xE4DACB)), 1.0),
    );
    c.appearance.effects.push(Effect {
        id: "stylize.dropShadow".into(),
        params: json!({"mode": "multiply", "opacity": 12, "x": 0, "y": 6, "blur": 18, "color": "#5A4A38"}),
        visible: true,
    });
    c
}

fn page(nodes: Vec<Node>) -> Document {
    let mut d = Document::new(540.0, 960.0);
    let mut layer = (*d.layers[0]).clone();
    if let NodeKind::Layer { children, .. } = &mut layer.kind {
        children.push(Arc::new(rect(2, Rect::new(0.0, 0.0, 540.0, 960.0), 0.0, solid(rgb(0xF3EEE6)))));
        children.extend(nodes.into_iter().map(Arc::new));
    }
    d.layers[0] = Arc::new(layer);
    d
}

/// A stage below the card: a floor, a half-transparent box and a lid on it at z 66 (a shadow caster), seen
/// by a stage scene's camera, its cast shadows on.
fn stage() -> Node {
    let (ox, oy) = (270.0, 600.0);
    let floor = rect(3, Rect::new(ox - 315.0, oy - 290.0, ox + 275.0, oy + 310.0), 44.0, solid(rgb(0xEAE3D6)));
    let mut bx = rect(4, Rect::new(ox - 52.0, oy - 82.0, ox + 52.0, oy + 2.0), 16.0, solid(rgb(0xC8643F)));
    bx.opacity = 0.5;
    bx.appearance.effects.push(Effect {
        id: "threeD.extrude".into(),
        params: json!({"depth": 66, "bevel": "round", "bevelWidth": 3, "bevelHeight": 3}),
        visible: true,
    });
    let mut lid = rect(5, Rect::new(ox - 42.0, oy - 71.0, ox + 42.0, oy - 9.0), 8.0, solid(rgb(0xD49A3A)));
    lid.appearance.effects.push(Effect {
        id: "threeD.extrude".into(),
        params: json!({"depth": 5, "bevel": "round", "bevelWidth": 1.2, "bevelHeight": 1.2}),
        visible: true,
    });
    lid.place3d = Some(Place3d { z: 66.0, face: false });
    let mut g = Node::group(NodeId(7), vec![Arc::new(floor), Arc::new(bx), Arc::new(lid)]);
    g.appearance.effects.push(Effect {
        id: "threeD.scene".into(),
        params: json!({
            "rotateX": 54, "rotateY": 0.0, "rotateZ": -31.849241262463114, "perspective": 0.0, "ambient": 78,
            "lightAngle": 310, "lights": "soft", "zoom": 81.7101, "targetX": 87.8073, "targetY": 807.775, "targetZ": 0,
            "viewX": 270.0, "viewY": 638.4, "stage": true
        }),
        visible: true,
    });
    g
}

fn render_at(d: &Document, scale: f64) -> Rendered {
    let opts = RenderOptions { background: Some([255; 4]), ..Default::default() };
    let (w, h) = ((540.0 * scale).round() as u32, (960.0 * scale).round() as u32);
    Renderer::new().render(d, w, h, Affine::scale(scale), &opts)
}

/// The colour around document point (`x`, `y`): the mean of the pixels of the 2×2 pt square centred on it (the
/// same area at every scale, so antialiased edges compare too).
fn at(img: &Rendered, scale: f64, x: f64, y: f64) -> [f64; 3] {
    let (x0, x1) = (((x - 1.0) * scale).round() as u32, ((x + 1.0) * scale).round() as u32);
    let (y0, y1) = (((y - 1.0) * scale).round() as u32, ((y + 1.0) * scale).round() as u32);
    let mut sum = [0.0; 3];
    let mut n = 0.0;
    for py in y0..y1.max(y0 + 1) {
        for px in x0..x1.max(x0 + 1) {
            let p = img.pixel(px, py);
            (0..3).for_each(|k| sum[k] += f64::from(p[k]));
            n += 1.0;
        }
    }
    sum.map(|s| s / n)
}

fn background_level(img: &Rendered, scale: f64) -> f64 {
    at(img, scale, 270.0, 20.0)[1]
}

#[test]
fn a_cached_shadow_ignores_a_gradients_paint_transform() {
    // A radial gradient squashed into an ellipse leaves its squash as the context's paint transform.
    let g = Gradient::new(GradientKind::Radial, vec![GradientStop::new(0.0, Color::WHITE), GradientStop::new(1.0, rgb(0x8090A0))]);
    let mut paint = GradientPaint::new(g);
    paint.geom = Some(GradientGeom { start: Point::new(400.0, 600.0), end: Point::new(500.0, 600.0), aspect: 0.3, focal: None });
    let blob = rect(3, Rect::new(300.0, 500.0, 500.0, 700.0), 0.0, Paint::Gradient(Box::new(paint)));
    for scale in [1.0, 2.0] {
        let img = render_at(&page(vec![blob.clone(), card(6)]), scale);
        let bg = background_level(&img, scale);
        // Right under the card's bottom edge, and beside its right edge, the shadow darkens the background.
        for (x, y) in [(270.0, 274.0), (521.0, 165.0)] {
            let v = at(&img, scale, x, y)[1];
            assert!(v < bg - 3.0, "scale {scale}: no shadow at ({x}, {y}): {v} vs background {bg}");
        }
    }
}

/// The region under the card looks the same at every scale: the shadow, and no grey bar (at scale 2 the
/// stale paint transform showed the shadow's far edge as a bar from about (140, 275) to (290, 300)).
#[test]
fn the_shadow_under_a_card_above_a_scene_matches_at_every_scale() {
    let d = page(vec![stage(), card(6)]);
    let one = render_at(&d, 1.0);
    let bg = background_level(&one, 1.0);
    assert!(at(&one, 1.0, 270.0, 274.0)[1] < bg - 3.0, "the card casts its shadow at scale 1");
    for scale in [1.5, 2.0, 3.0] {
        let img = render_at(&d, scale);
        for yi in 0..17 {
            let y = 271.0 + yi as f64 * 2.0;
            for xi in 0..48 {
                let x = 31.0 + xi as f64 * 10.0;
                let (a, b) = (at(&one, 1.0, x, y), at(&img, scale, x, y));
                let diff = (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max);
                assert!(diff <= 4.0, "scale {scale} at ({x}, {y}): {b:?} vs {a:?} at scale 1");
            }
        }
    }
}
