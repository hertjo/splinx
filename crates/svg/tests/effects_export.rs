//! Live effects in SVG export: a fill or stroke's own raster effects become filters on that item's
//! element, and geometry effects on type are baked through its outlines.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use splinx_color::{Color, Paint};
use splinx_doc::{Appearance, CharStyle, Document, Effect, Node, NodeId, NodeKind, TextObject};
use splinx_geom::{Point, Rect, shapes};
use splinx_svg::{ExportOptions, export};

fn doc_with(mut n: Node) -> Document {
    let mut d = Document::new(200.0, 200.0);
    n.id = d.alloc_id();
    let l = d.layers[0].id;
    d.insert(Some(l), 0, n).unwrap();
    d
}

fn fx(id: &str) -> Effect {
    Effect { id: id.into(), params: json!({}), visible: true }
}

#[test]
fn a_strokes_own_glow_filters_the_stroke_element_only() {
    let mut n = Node::path(
        NodeId(0),
        shapes::rectangle(Rect::new(20.0, 20.0, 80.0, 80.0)),
        Appearance::basic(Paint::solid(Color::WHITE), Paint::solid(Color::BLACK), 2.0),
    );
    n.appearance.items[1].effects_mut().push(fx("stylize.outerGlow"));
    let svg = export(&doc_with(n), &ExportOptions::default());
    assert_eq!(svg.matches("<filter ").count(), 1, "{svg}");
    // The filter group holds the stroke's path, and the fill's path comes before it, unfiltered.
    let open = svg.find("<g filter=\"url(#").expect("a filter group");
    let inside = &svg[open..svg[open..].find("</g>").map(|i| open + i).unwrap()];
    assert!(inside.contains("stroke=\"#000000\"") && !inside.contains("fill=\"#ffffff\""), "{inside}");
    assert!(svg[..open].contains("fill=\"#ffffff\""), "{svg}");
    // A hidden effect exports nothing.
    let mut n = Node::path(
        NodeId(0),
        shapes::rectangle(Rect::new(20.0, 20.0, 80.0, 80.0)),
        Appearance::basic(Paint::solid(Color::WHITE), Paint::solid(Color::BLACK), 2.0),
    );
    n.appearance.items[1].effects_mut().push(Effect { visible: false, ..fx("stylize.outerGlow") });
    assert!(!export(&doc_with(n), &ExportOptions::default()).contains("<filter "));
}

#[test]
fn geometry_effects_on_type_export_as_its_reshaped_outlines() {
    let style = CharStyle { size: 40.0, fill: Paint::solid(Color::BLACK), ..Default::default() };
    let mut n = Node::new(NodeId(0), NodeKind::Text(Box::new(TextObject::point(Point::new(10.0, 60.0), "Hi", style))));
    let plain = export(&doc_with(n.clone()), &ExportOptions::default());
    assert!(plain.contains("<text"), "{plain}");
    n.appearance.effects =
        vec![Effect { id: "distort.roughen".into(), params: json!({"size": 3, "relative": false}), visible: true }, fx("stylize.dropShadow")];
    let svg = export(&doc_with(n), &ExportOptions::default());
    assert!(!svg.contains("<text") && svg.contains("<path"), "{svg}");
    assert!(svg.contains("<filter "), "the shadow stays a filter: {svg}");
}

/// A blur whose radius changes across the page is written as its levels, sharpest first, each blurred and masked
/// along the slope; at every stop some level shows whole (opaque art stays opaque), and the masks change gradually.
#[test]
fn a_depth_blur_exports_as_masked_levels() {
    let r = Node::path(
        NodeId(0),
        shapes::rectangle(Rect::new(20.0, 80.0, 180.0, 120.0)),
        Appearance::basic(Paint::solid(Color::BLACK), Paint::None, 0.0),
    );
    let mut g = Node::group(NodeId(0), vec![std::sync::Arc::new(r)]);
    g.appearance.effects.push(Effect {
        id: splinx_effects::DEPTH_BLUR.into(),
        params: json!({"at": [20, 100], "slope": [0.05, 0], "radius": 0, "min": 0, "max": 8}),
        visible: true,
    });
    let svg = export(&doc_with(g), &ExportOptions::default());
    let levels = svg.matches("<mask ").count();
    assert!((2..=splinx_effects::MAX_BLUR_LEVELS).contains(&levels), "{svg}");
    // the sharpest level has no filter
    assert_eq!(svg.matches("<feGaussianBlur").count(), levels - 1, "{svg}");
    let stops = |grad: &str| -> Vec<(f64, f64)> {
        grad.split("<stop offset=\"")
            .skip(1)
            .map(|s| {
                let num = |s: &str| s[..s.find('"').unwrap()].parse::<f64>().unwrap();
                (num(s), num(&s[s.find("stop-opacity=\"").unwrap() + 14..]))
            })
            .collect()
    };
    let grads: Vec<Vec<(f64, f64)>> = svg.split("<linearGradient").skip(1).map(|g| stops(&g[..g.find("</linearGradient>").unwrap()])).collect();
    assert_eq!(grads.len(), levels);
    for i in 0..grads[0].len() {
        let top = grads.iter().map(|g| g[i].1).fold(0.0, f64::max);
        assert!((top - 1.0).abs() < 1e-6, "stop {i}: no level whole");
    }
    assert!(grads[0].first().unwrap().1 == 1.0 && grads[0].last().unwrap().1 == 0.0, "sharp at the start only: {:?}", grads[0]);
}
