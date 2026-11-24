//! A raster image cut into triangles by a warp (envelopes, 3D scenes under perspective) joins without seams.

use super::*;
use splinx_doc::{ImageBlob, ImageObject, Node, NodeId, NodeKind};
use splinx_geom::Point;

/// A 160 × 40 pixel image: a red ramp over constant blue, at `alpha`.
fn ramp(alpha: u8) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(160, 40, |x, _| image::Rgba([40 + x as u8, 0, 90, alpha]));
    let mut png = vec![];
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    png
}

/// The image at (20, 30.5), 2 pt a pixel, tilted back `deg` degrees about its middle row under perspective (camera
/// distance 400 pt), cut into 12² cells; drawn at 1:1 on white.
fn tilted(deg: f64, alpha: u8) -> Rendered {
    let mut d = Document::new(400.0, 200.0);
    d.images.insert("ramp".into(), ImageBlob::png(ramp(alpha)));
    let im = ImageObject {
        key: "ramp".into(),
        width: 160,
        height: 40,
        xf: Affine::translate((20.0, 30.5)) * Affine::scale(2.0),
        link: None,
        placement: Default::default(),
    };
    let n = Node::new(NodeId(7), NodeKind::Image(im.clone()));
    let (cy, a, dist) = (70.0, deg.to_radians(), 400.0);
    let f = |p: Point| {
        let (y, z) = ((p.y - cy) * a.cos(), (p.y - cy) * a.sin());
        let s = dist / (dist + z);
        Point::new(200.0 + (p.x - 200.0) * s, cy + y * s)
    };
    let warped = splinx_doc::live::warp_image_by(&n, &im, &f, 12);
    assert!(splinx_doc::live::is_tiled_warp(&warped));
    let layer = d.default_layer();
    d.insert(layer, 0, warped).unwrap();
    let opts = RenderOptions { background: Some([255; 4]), ..Default::default() };
    Renderer::new().render(&d, 400, 200, Affine::IDENTITY, &opts)
}

/// Pixels well inside the image that stand out from both neighbours along the row or the column: in green (none in
/// the image, so the white page showing through a seam raises it, and a see-through image drawn twice lowers it) by
/// more than 4 levels, or in any channel by more than 12 (rounding where many pieces meet stays within a few levels).
fn seams(r: &Rendered) -> usize {
    let px = |x: i32, y: i32| r.pixel(x as u32, y as u32);
    let inside = |x: i32, y: i32| (-3..=3).all(|d| (-3..=3).all(|e| px(x + d, y + e)[1] < 250));
    let bend = |a: [u8; 4], p: [u8; 4], b: [u8; 4]| {
        let d = |c: usize| (2 * p[c] as i32 - a[c] as i32 - b[c] as i32).abs();
        d(1) > 4 || d(0).max(d(2)) > 12
    };
    let mut n = 0;
    for y in 4..196 {
        for x in 4..396 {
            if inside(x, y) && (bend(px(x - 1, y), px(x, y), px(x + 1, y)) || bend(px(x, y - 1), px(x, y), px(x, y + 1))) {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn a_tilted_image_shows_no_seams_between_its_pieces() {
    for alpha in [255, 128] {
        for deg in [0.0, 15.0, 30.0, 45.0, 60.0] {
            let r = tilted(deg, alpha);
            assert!(r.pixel(200, 70)[1] < 200, "drawn at {deg}°");
            assert_eq!(seams(&r), 0, "{deg}°, alpha {alpha}");
        }
    }
}

#[test]
fn the_outer_edge_stays_smooth() {
    // the top edge of the untilted image lies at y = 30.5: half covered pixels there, as an image's own edge
    let r = tilted(0.0, 255);
    let p = r.pixel(100, 30);
    assert!(p[1] > 60 && p[1] < 200, "{p:?}");
}
