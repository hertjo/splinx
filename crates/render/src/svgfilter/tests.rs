use serde_json::json;
use splinx_doc::color::{Color, Paint};
use splinx_doc::{Appearance, Document, Effect, Node};
use splinx_effects::svg_filter::parse;
use splinx_geom::{Affine, Rect, shapes};

use super::run::{Img, Space, gaussian_blur, run};
use crate::{RenderOptions, Renderer};

/// A `w` × `h` grid with an opaque square of colour `c` over x0..x1 × y0..y1.
fn square(w: usize, h: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), c: [f32; 3]) -> Img {
    let mut img = Img::new(w, h, false);
    for y in y0..y1 {
        for x in x0..x1 {
            img.px[y * w + x] = [c[0], c[1], c[2], 1.0];
        }
    }
    img
}

/// One pixel per user unit, the box being the square, the region the whole grid.
fn space(w: usize, h: usize, bbox: Rect) -> Space {
    Space { ppu: 1.0, corner: (0.0, 0.0), bbox, region: Rect::new(0.0, 0.0, w as f64, h as f64) }
}

/// `xml` run on `img` for an object whose box is 10..30 × 10..30, over the filter's own region.
fn go(xml: &str, img: Img) -> Img {
    let (w, h) = (img.w, img.h);
    let bbox = Rect::new(10.0, 10.0, 30.0, 30.0);
    let fx = splinx_effects::SvgFilterFx::of(&json!({ "xml": xml })).unwrap();
    run(&parse(xml).unwrap(), img, &Space { region: fx.region(bbox), ..space(w, h, bbox) })
}

fn px(img: &Img, x: usize, y: usize) -> [f32; 4] {
    img.px[y * img.w + x]
}

fn close(a: [f32; 4], b: [f32; 4], tol: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

const RED: [f32; 3] = [1.0, 0.0, 0.0];

#[test]
fn blur_keeps_the_mass_and_spreads_it() {
    for sigma in [0.8, 3.0, 7.5] {
        // A band far taller than the blur: at its middle row the blur is one-dimensional.
        let img = square(80, 120, (30, 30, 50, 90), RED);
        let before: f32 = img.px.iter().map(|p| p[3]).sum();
        let out = gaussian_blur(img, sigma, sigma);
        let after: f32 = out.px.iter().map(|p| p[3]).sum();
        assert!((before - after).abs() / before < 1e-3, "σ {sigma}: {before} → {after}");
        assert!(px(&out, 29, 60)[3] > 0.0 && px(&out, 29, 60)[3] < 1.0);
        // The first pixel inside the edge keeps a little over half: Φ(0.5 / σ).
        let edge = px(&out, 30, 60)[3];
        assert!(edge > 0.5 && edge < 0.8, "σ {sigma}: {edge}");
    }
}

#[test]
fn shadow_chain_offsets_floods_and_merges() {
    let xml = r##"<filter filterUnits="userSpaceOnUse" x="0" y="0" width="80" height="80" color-interpolation-filters="sRGB"><feOffset in="SourceAlpha" dx="5" dy="3" result="o"/><feFlood flood-color="#0000ff" flood-opacity="0.5"/><feComposite in2="o" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##;
    let out = go(xml, square(40, 40, (10, 10, 30, 30), RED));
    assert_eq!(px(&out, 20, 20), [1.0, 0.0, 0.0, 1.0], "the object stays on top");
    assert!(close(px(&out, 33, 31), [0.0, 0.0, 0.5, 0.5], 1e-6), "{:?}", px(&out, 33, 31));
    assert_eq!(px(&out, 12, 8), [0.0; 4]);
}

#[test]
fn colour_primitives() {
    let gray = go(
        r#"<filter color-interpolation-filters="sRGB"><feColorMatrix type="saturate" values="0"/></filter>"#,
        square(40, 40, (10, 10, 30, 30), RED),
    );
    assert!(close(px(&gray, 20, 20), [0.213, 0.213, 0.213, 1.0], 1e-5));
    let inv = go(
        r#"<filter color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="table" tableValues="1 0"/><feFuncG type="table" tableValues="1 0"/></feComponentTransfer></filter>"#,
        square(40, 40, (10, 10, 30, 30), [0.25, 0.5, 0.75]),
    );
    assert!(close(px(&inv, 20, 20), [0.75, 0.5, 0.75, 1.0], 2e-3), "{:?}", px(&inv, 20, 20));
    // In linear RGB, a 50 % sRGB grey multiplied by itself is darker than in sRGB.
    let mul = |space: &str| {
        let xml =
            format!(r#"<filter color-interpolation-filters="{space}"><feBlend in="SourceGraphic" in2="SourceGraphic" mode="multiply"/></filter>"#);
        px(&go(&xml, square(40, 40, (10, 10, 30, 30), [0.5; 3])), 20, 20)[0]
    };
    assert!((mul("sRGB") - 0.25).abs() < 1e-5);
    let lin = mul("linearRGB");
    assert!(lin < 0.25 && lin > 0.1, "{lin}");
}

#[test]
fn a_result_read_twice_by_one_primitive_is_there_both_times() {
    let xml =
        r#"<filter color-interpolation-filters="sRGB"><feOffset result="a"/><feMerge><feMergeNode in="a"/><feMergeNode in="a"/></feMerge></filter>"#;
    let half = Img { px: vec![[0.25, 0.0, 0.0, 0.5]; 40 * 40], ..Img::new(40, 40, false) };
    let out = go(xml, half);
    // 0.5 over 0.5 is 0.75 opaque.
    assert!(close(px(&out, 20, 20), [0.375, 0.0, 0.0, 0.75], 1e-6), "{:?}", px(&out, 20, 20));
}

#[test]
fn morphology_grows_and_shrinks() {
    let grown = go(
        r#"<filter filterUnits="userSpaceOnUse" x="0" y="0" width="80" height="80"><feMorphology operator="dilate" radius="3"/></filter>"#,
        square(40, 40, (10, 10, 30, 30), RED),
    );
    assert_eq!(px(&grown, 7, 20)[3], 1.0);
    assert_eq!(px(&grown, 6, 20)[3], 0.0);
    let thin = go(r#"<filter><feMorphology operator="erode" radius="3"/></filter>"#, square(40, 40, (10, 10, 30, 30), RED));
    assert_eq!(px(&thin, 12, 20)[3], 0.0);
    assert_eq!(px(&thin, 13, 20)[3], 1.0);
}

#[test]
fn turbulence_is_seeded_and_in_range() {
    let noise = |seed: i32, kind: &str| {
        let xml = format!(
            r#"<filter filterUnits="userSpaceOnUse" x="0" y="0" width="80" height="80"><feTurbulence type="{kind}" baseFrequency="0.1" numOctaves="3" seed="{seed}"/></filter>"#
        );
        go(&xml, Img::new(32, 32, false))
    };
    let a = noise(1, "fractalNoise");
    assert_eq!(a, noise(1, "fractalNoise"));
    assert_ne!(a, noise(2, "fractalNoise"));
    assert!(a.px.iter().all(|p| p.iter().all(|c| (0.0..=1.0).contains(c)) && p[0] <= p[3] + 1e-6));
    // Fractal noise is centred on one half; turbulence (sums of |noise|) sits lower.
    let mean = |img: &Img| img.px.iter().map(|p| p[3]).sum::<f32>() / img.px.len() as f32;
    assert!((mean(&a) - 0.5).abs() < 0.1, "{}", mean(&a));
    assert!(mean(&noise(1, "turbulence")) < 0.4);
}

#[test]
fn convolution_identity_and_emboss() {
    let src = square(40, 40, (10, 10, 30, 30), [0.2, 0.4, 0.6]);
    let same =
        go(r#"<filter color-interpolation-filters="sRGB"><feConvolveMatrix order="3" kernelMatrix="0 0 0 0 1 0 0 0 0"/></filter>"#, src.clone());
    assert!(src.px.iter().zip(&same.px).all(|(a, b)| close(*a, *b, 1e-6)));
    // An edge detector is zero on flat colour.
    let edges = go(
        r#"<filter color-interpolation-filters="sRGB"><feConvolveMatrix order="3" kernelMatrix="0 -1 0 -1 4 -1 0 -1 0" preserveAlpha="true"/></filter>"#,
        src,
    );
    assert!(close(px(&edges, 20, 20), [0.0, 0.0, 0.0, 1.0], 1e-6));
}

#[test]
fn lighting_a_flat_surface_from_straight_above() {
    let xml = r#"<filter color-interpolation-filters="sRGB"><feDiffuseLighting diffuseConstant="0.8" lighting-color="white"><feDistantLight azimuth="0" elevation="90"/></feDiffuseLighting></filter>"#;
    let out = go(xml, square(40, 40, (0, 0, 40, 40), RED));
    assert!(close(px(&out, 20, 20), [0.8, 0.8, 0.8, 1.0], 1e-5), "{:?}", px(&out, 20, 20));
    // Lit from the left, the left edge of a raised square faces the light.
    let xml = r#"<filter color-interpolation-filters="sRGB"><feDiffuseLighting surfaceScale="5"><feDistantLight azimuth="180" elevation="30"/></feDiffuseLighting></filter>"#;
    let out = go(xml, square(40, 40, (10, 10, 30, 30), RED));
    assert!(px(&out, 10, 20)[0] > px(&out, 20, 20)[0] && px(&out, 29, 20)[0] < px(&out, 20, 20)[0]);
}

#[test]
fn subregions_tile_and_the_filter_region_cut_results() {
    let xml = r#"<filter filterUnits="userSpaceOnUse" x="0" y="0" width="30" height="40"><feFlood flood-color="white" x="5" y="5" width="4" height="4"/><feTile/></filter>"#;
    let out = go(xml, Img::new(40, 40, false));
    // The 4 × 4 tile repeats from (5, 5) across the region; past x = 30 it is cut.
    assert_eq!(px(&out, 1, 1)[3], 1.0);
    assert_eq!(px(&out, 29, 39)[3], 1.0);
    assert_eq!(px(&out, 31, 20)[3], 0.0);
    let flood = go(r#"<filter><feFlood flood-color="white" width="10%"/></filter>"#, Img::new(40, 40, false));
    // The default region starts 10 % of the 20-unit box before it (x = 8); 10 % wide is 2 units.
    assert_eq!((px(&flood, 8, 20)[3], px(&flood, 9, 20)[3], px(&flood, 10, 20)[3]), (1.0, 1.0, 0.0));
}

fn doc_with(effects: Vec<serde_json::Value>) -> Document {
    doc_at(Rect::new(30.0, 30.0, 70.0, 70.0), effects)
}

fn doc_at(r: Rect, effects: Vec<serde_json::Value>) -> Document {
    let mut d = Document::new(100.0, 100.0);
    let id = d.alloc_id();
    let mut n = Node::path(id, shapes::rectangle(r), Appearance::basic(Paint::solid(Color::rgb(1.0, 0.0, 0.0)), Paint::None, 0.0));
    n.appearance.effects = effects.into_iter().map(|p| Effect { id: splinx_effects::SVG_FILTER.into(), params: p, visible: true }).collect();
    let l = d.layers[0].id;
    d.insert(Some(l), 0, n).unwrap();
    d
}

fn opts() -> RenderOptions {
    RenderOptions { background: Some([255, 255, 255, 255]), ..Default::default() }
}

#[test]
fn objects_draw_through_their_filters() {
    let d = doc_with(vec![json!({"name": "Grayscale"})]);
    let img = Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &opts());
    let p = img.pixel(50, 50);
    assert!(p[0] == p[1] && p[1] == p[2] && p[0] > 40 && p[0] < 80, "{p:?}");
    // A drop shadow paints outside the object, below and to the right.
    let d = doc_with(vec![json!({"name": "Drop Shadow"})]);
    let img = Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &opts());
    assert_eq!(img.pixel(50, 50), [255, 0, 0, 255]);
    assert!(img.pixel(72, 72)[0] < 230, "{:?}", img.pixel(72, 72));
    assert_eq!(img.pixel(27, 27), [255, 255, 255, 255]);
    // Filters chain in stack order; a hidden one is skipped.
    let mut d = doc_with(vec![json!({"name": "Grayscale"}), json!({"name": "Invert"})]);
    let img = Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &opts());
    assert!(img.pixel(50, 50)[0] > 170, "{:?}", img.pixel(50, 50));
    let id = d.layers[0].children().unwrap()[0].id;
    d.node_mut(id).unwrap().appearance.effects[1].visible = false;
    let img = Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &opts());
    assert!(img.pixel(50, 50)[0] < 80);
}

#[test]
fn results_are_cached_per_zoom_and_reused_when_panning() {
    let d = doc_with(vec![json!({"name": "Strong Blur"})]);
    let mut r = Renderer::new();
    let a = r.render(&d, 100, 100, Affine::IDENTITY, &opts());
    assert_eq!(r.svg_filters.len(), 1);
    let first = r.svg_filters.values().next().unwrap().image.clone();
    // Panning by whole pixels reuses the pixels and draws them moved.
    let b = r.render(&d, 100, 100, Affine::translate((5.0, 0.0)), &opts());
    assert!(std::sync::Arc::ptr_eq(&first, &r.svg_filters.values().next().unwrap().image));
    assert_eq!(a.pixel(40, 50), b.pixel(45, 50));
    // Zooming computes them again.
    r.render(&d, 100, 100, Affine::scale(1.5), &opts());
    assert!(!std::sync::Arc::ptr_eq(&first, &r.svg_filters.values().next().unwrap().image));
}

#[test]
fn multithreaded_rendering_matches_single_threaded() {
    for name in ["Drop Shadow", "Glow", "Bevel", "Rough Edges", "Grain"] {
        let d = doc_with(vec![json!({"name": name})]);
        let mut st = Renderer::new();
        st.threads = 0;
        let mut mt = Renderer::new();
        mt.threads = 3;
        let a = st.render(&d, 100, 100, Affine::IDENTITY, &opts());
        let b = mt.render(&d, 100, 100, Affine::IDENTITY, &opts());
        let worst = a.pixels.iter().zip(&b.pixels).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
        assert!(worst <= 2, "{name}: {worst}");
    }
}

#[test]
fn a_filter_reaching_into_view_is_drawn_for_an_object_outside_it() {
    let xml = r##"<filter x="0" y="0" width="3" height="1"><feFlood flood-color="#0000ff"/></filter>"##;
    let d = doc_at(Rect::new(-30.0, 30.0, 10.0, 70.0), vec![json!({"xml": xml})]);
    let img = Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &opts());
    assert_eq!(img.pixel(50, 50), [0, 0, 255, 255]);
}

#[test]
fn neon_is_a_pale_tube_with_a_coloured_glow_round_it() {
    // A red square: its edge becomes a near-white tube, the inside keeps its colour, and a saturated
    // glow in its own hue spreads out from it, still visible well past a soft blur's reach.
    let d = doc_with(vec![json!({"name": "Neon"})]);
    let img = Renderer::new().render(&d, 100, 100, Affine::IDENTITY, &opts());
    let edge = img.pixel(31, 50);
    assert!(edge[..3].iter().all(|&c| c > 185), "tube {edge:?}");
    assert_eq!(img.pixel(50, 50), [255, 0, 0, 255]);
    let near = img.pixel(26, 50);
    assert!(near[0] > 240 && near[1] < 200 && near[2] > near[1], "near glow {near:?}");
    let far = img.pixel(20, 50);
    assert!(far[1] < 245 && far[0] > far[1], "far glow {far:?}");
}
