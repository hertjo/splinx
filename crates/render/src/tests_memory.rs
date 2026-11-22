//! Memory over a long animation: every frame poses new nodes, and the renderer's caches must keep only what the
//! frame being drawn still uses, so an export's memory stays flat however many frames it renders.

use std::sync::Arc;

use serde_json::json;
use splinx_color::{Color, Paint};
use splinx_doc::text::{CharStyle, TextObject};
use splinx_doc::{Appearance, Effect, Node, NodeKind};
use splinx_geom::{Point, shapes};

use super::*;

/// Frame `k` of an animation: an extruded square and a line of type, both moved, as new nodes each frame (as a
/// posed frame has them), and one still square shared by every frame.
fn frame(still: &Arc<Node>, k: usize) -> Document {
    let mut d = Document::new(200.0, 200.0);
    let x = k as f64 * 0.25;
    let mut solid = Node::path(
        d.alloc_id(),
        shapes::rectangle(Rect::new(40.0 + x, 40.0, 100.0 + x, 100.0)),
        Appearance::basic(Paint::solid(Color::rgb(0.2, 0.4, 0.9)), Paint::None, 0.0),
    );
    solid.appearance.effects.push(Effect { id: "threeD.extrude".into(), params: json!({"depth": 30}), visible: true });
    let style = CharStyle { size: 24.0, fill: Paint::solid(Color::BLACK), ..Default::default() };
    let text = Node::new(d.alloc_id(), NodeKind::Text(Box::new(TextObject::point(Point::new(20.0 + x, 180.0), "frame", style))));
    let mut layer = (*d.layers[0]).clone();
    if let NodeKind::Layer { children, .. } = &mut layer.kind {
        children.extend([still.clone(), Arc::new(solid), Arc::new(text)]);
    }
    d.layers[0] = Arc::new(layer);
    d
}

#[test]
fn caches_keep_only_the_nodes_still_drawn_over_a_long_animation() {
    let still = Arc::new(Node::path(
        splinx_doc::NodeId(900),
        shapes::rectangle(Rect::new(150.0, 10.0, 190.0, 50.0)),
        Appearance::basic(Paint::solid(Color::BLACK), Paint::None, 0.0),
    ));
    let mut r = Renderer::new();
    r.threads = 0;
    let opts = RenderOptions { background: Some([255, 255, 255, 255]), ..Default::default() };
    for k in 0..300 {
        let d = frame(&still, k);
        let img = r.render(&d, 200, 200, Affine::IDENTITY, &opts);
        assert!(img.pixels.chunks(4).any(|p| u16::from(p[2]) > u16::from(p[0]) + 60), "frame {k} draws the solid");
        drop(d);
        // before this frame's document is dropped its results were cached; afterwards only the still square's stay
        assert!(r.fx_arts.len() <= 1, "frame {k}: {} 3D arts kept", r.fx_arts.len());
        assert!(r.texts.len() <= 1, "frame {k}: {} type layouts kept", r.texts.len());
        assert!(r.geom.len() <= 8, "frame {k}: {} geometries kept", r.geom.len());
    }
    // the still square, drawn every frame, kept its cached geometry throughout
    assert!(r.geom.values().any(|e| e.node.is(&still)));
}
