//! A blur whose radius changes across the page (`blur.depth`, depth of field along a member reaching through depth):
//! sharp where the radius is 0, softer and softer along the slope without seams, and never more coverage outside the
//! art than one blur at the largest radius.

use std::sync::Arc;

use serde_json::json;
use splinx_color::{Color, Paint};
use splinx_doc::{Appearance, Effect, Node};
use splinx_geom::shapes;

use super::*;

/// A black bar 320 × 40 (x 40..360, y 40..80) on a 400 × 120 page, in a group with `effects`, rendered transparent at
/// one pixel a point: its alpha plane.
fn bar(effects: Vec<Effect>) -> Vec<Vec<i32>> {
    let mut d = Document::new(400.0, 120.0);
    let r = Node::path(
        d.alloc_id(),
        shapes::rectangle(Rect::new(40.0, 40.0, 360.0, 80.0)),
        Appearance::basic(Paint::solid(Color::BLACK), Paint::None, 0.0),
    );
    let mut g = Node::group(d.alloc_id(), vec![Arc::new(r)]);
    g.appearance.effects = effects;
    let l = d.layers[0].id;
    d.insert(Some(l), 0, g).unwrap();
    let img = Renderer::new().render_region(&d, Rect::new(0.0, 0.0, 400.0, 120.0), 1.0, false);
    (0..120).map(|y| (0..400).map(|x| img.pixel(x, y)[3] as i32).collect()).collect()
}

/// The radius 0 at the bar's left end, growing 0.04 pt a point to 12.8 at its right end.
fn receding() -> Effect {
    Effect { id: effects::DEPTH_BLUR.into(), params: json!({"at": [40, 60], "slope": [0.04, 0], "radius": 0, "min": 0, "max": 12.8}), visible: true }
}

#[test]
fn level_weights_sum_to_one() {
    let lv = effects::blur_levels(0.0, 6.4);
    assert!(lv.len() > 2 && lv.len() <= effects::MAX_BLUR_LEVELS && lv[0] == 0.0, "{lv:?}");
    for i in 0..=200 {
        let s = -1.0 + 9.0 * i as f64 / 200.0;
        let sum: f64 = (0..lv.len()).map(|k| effects::level_weight(&lv, k, s)).sum();
        assert!((sum - 1.0).abs() < 1e-9, "σ {s}: {sum}");
    }
}

#[test]
fn depth_blur_grows_along_its_slope_without_seams() {
    let soft = bar(vec![receding()]);
    let sharp = bar(vec![]);
    // the end at radius 0 is the art as it is
    for (y, (a, b)) in soft.iter().zip(&sharp).enumerate() {
        for x in 30..48 {
            assert!((a[x] - b[x]).abs() <= 8, "sharp end at ({x}, {y}): {} vs {}", a[x], b[x]);
        }
    }
    // the blur widens along the bar: how many rows the top and bottom edges take
    let edge = |x: usize| (0..120).filter(|y| (26..230).contains(&soft[*y][x])).count() as i32;
    for x in (50..350).step_by(5) {
        assert!(edge(x + 5) >= edge(x) - 1, "edge width at {x}: {} then {}", edge(x), edge(x + 5));
    }
    assert!(edge(350) > edge(50) + 10, "{} → {}", edge(50), edge(350));
    // across the bar's middle no dip, and just inside and outside an edge the alpha changes smoothly and one way
    assert!(soft[60][50..330].iter().all(|a| *a >= 250), "{:?}", &soft[60][50..330]);
    for (y, down) in [(43, true), (36, false)] {
        let row = &soft[y][46..350];
        for w in row.windows(3) {
            let step = if down { w[1] - w[0] } else { w[0] - w[1] };
            assert!(step <= 2, "row {y}: not monotone, {w:?}");
            assert!((w[2] - 2 * w[1] + w[0]).abs() <= 6, "row {y}: a seam, {w:?}");
        }
    }
}

#[test]
fn depth_blur_is_no_darker_than_one_blur_at_its_largest_radius() {
    let soft = bar(vec![receding()]);
    let one = bar(vec![Effect { id: "blur.gaussian".into(), params: json!({"radius": 12.8}), visible: true }]);
    for y in 0..120 {
        for x in 0..400 {
            let (a, b) = (soft[y][x], one[y][x]);
            let outside = !(40..360).contains(&x) || !(40..80).contains(&y);
            if outside {
                assert!(a <= b + 8, "outside ({x}, {y}): {a} over one blur's {b}");
            } else {
                assert!(a + 8 >= b, "inside ({x}, {y}): {a} under one blur's {b}");
            }
        }
    }
    // at the far end the radius is the largest: as one blur there
    for y in 20..100 {
        assert!((soft[y][350] - one[y][350]).abs() <= 14, "far end, row {y}: {} vs {}", soft[y][350], one[y][350]);
    }
}
