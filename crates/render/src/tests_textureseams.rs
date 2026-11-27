//! An imported model's texture, laid over its faces one triangle at a time, joins without seams.

use std::sync::Arc;

use super::*;
use splinx_color::Paint;
use splinx_doc::{Appearance, Effect, ImageBlob, Node, NodeId};
use splinx_geom::Rect;
use splinx_three::gltf::bake;

/// A 160 × 40 pixel image: a red ramp over constant blue (no green).
fn ramp() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(160, 40, |x, _| image::Rgba([60 + x as u8, 0, 120, 255]));
    let mut png = vec![];
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    png
}

/// A flat sheet 3 × 1.6 file units, facing the viewer, cut into `nx` × `ny` cells of two triangles each (long thin
/// ones), its texture coordinates spanning the image once; stored as the importer stores a primitive.
fn sheet_key(nx: usize, ny: usize) -> String {
    let (w, h) = (3.0, 1.6);
    let mut p = vec![];
    let mut uv = vec![];
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f64 / nx as f64, j as f64 / ny as f64);
            p.push([(u - 0.5) * w, (0.5 - v) * h, 0.0]);
            uv.push([u, v]);
        }
    }
    let at = |i: usize, j: usize| j * (nx + 1) + i;
    let mut tris = vec![];
    for j in 0..ny {
        for i in 0..nx {
            // counter-clockwise seen from +z (the file's y up)
            tris.push([at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]);
            tris.push([at(i, j + 1), at(i + 1, j), at(i, j)]);
        }
    }
    let key = format!("model-test-sheet-{nx}-{ny}");
    effects::register_model(&key, &bake::ply(&p, &tris, Some(&uv), None)).unwrap();
    key
}

/// The sheet as a textured member of a scene seen face on, 100 pt per unit, centred at (200, 100); drawn at `scale`
/// pixels per point on white.
fn render_sheet(nx: usize, ny: usize, turn: f64, scale: f64) -> Rendered {
    let mut d = Document::new(400.0, 200.0);
    d.images.insert("texture-ramp".into(), ImageBlob::png(ramp()));
    let frame = splinx_geom::shapes::rectangle(Rect::new(190.0, 90.0, 210.0, 110.0));
    let mut m = Node::path(NodeId(2), frame, Appearance::basic(Paint::solid(splinx_doc::color::Color::rgb(1.0, 1.0, 1.0)), Paint::None, 0.0));
    let params = serde_json::json!({"key": sheet_key(nx, ny), "unit": 100.0, "axes": "page", "turnY": turn, "smooth": false, "open": true,
        "texture": {"image": "texture-ramp", "width": 160, "height": 40}});
    m.appearance.effects.push(Effect { id: effects::THREE_D_MODEL.into(), params, visible: true });
    let mut g = Node::group(NodeId(1), vec![Arc::new(m)]);
    let scene = serde_json::json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0, "perspective": 40, "shadows": false});
    g.appearance.effects.push(Effect { id: effects::THREE_D_SCENE.into(), params: scene, visible: true });
    let layer = d.default_layer();
    d.insert(layer, 0, g).unwrap();
    let opts = RenderOptions { background: Some([255; 4]), ..Default::default() };
    let (w, h) = ((400.0 * scale) as u32, (200.0 * scale) as u32);
    Renderer::new().render(&d, w, h, Affine::scale(scale), &opts)
}

/// Pixels well inside the sheet that stand out from both neighbours along the row or the column in green (none in
/// the texture: the white page showing through a seam raises it).
fn seams(r: &Rendered) -> usize {
    let (w, h) = (r.width as i32, r.height as i32);
    let px = |x: i32, y: i32| r.pixel(x as u32, y as u32);
    let inside = |x: i32, y: i32| (-3..=3).all(|d| (-3..=3).all(|e| px(x + d, y + e)[1] < 200));
    let bump = |a: [u8; 4], p: [u8; 4], b: [u8; 4]| 2 * i32::from(p[1]) - i32::from(a[1]) - i32::from(b[1]) > 6;
    let mut n = 0;
    for y in 4..h - 4 {
        for x in 4..w - 4 {
            if inside(x, y) && (bump(px(x - 1, y), px(x, y), px(x + 1, y)) || bump(px(x, y - 1), px(x, y), px(x, y + 1))) {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn a_textured_member_shows_no_seams_between_its_triangles() {
    for (turn, scale) in [(0.0, 1.0), (35.0, 1.0), (60.0, 2.0)] {
        let r = render_sheet(25, 80, turn, scale);
        let mid = r.pixel(r.width / 2, r.height / 2);
        assert!(mid[1] < 30 && mid[0] > 40 && mid[2] > 40, "the texture is drawn: {mid:?}");
        assert_eq!(seams(&r), 0, "turned {turn}°, ×{scale}");
    }
}

#[test]
fn the_silhouette_casts_no_halo() {
    // outside the sheet the page stays white: a piece reaches only under its neighbours, not past the sheet's edge
    let r = render_sheet(25, 80, 0.0, 1.0);
    // the sheet spans x 50…350 at the target plane; two pixels left of its left edge
    let row = r.height / 2;
    let left = (0..r.width).find(|x| r.pixel(*x, row)[1] < 200).unwrap();
    assert!(r.pixel(left - 2, row)[1] > 250, "{:?}", r.pixel(left - 2, row));
}
