//! Gradient meshes on the canvas: translucent meshes show no seams where their pieces overlap.

use splinx_color::Color;
use splinx_doc::live::GradientMesh;
use splinx_geom::Point;

use super::*;

/// A 6 × 7 mesh of one colour at `opacity` over (10.3, 10.3)..(189.7, 189.7) on a 200 × 200 page,
/// so piece edges fall between pixel centres.
fn render(opacity: f32, background: Option<[u8; 4]>) -> Rendered {
    let mut m = GradientMesh::from_surface(6, 7, &|u, v| Point::new(10.3 + 179.4 * u, 10.3 + 179.4 * v), &|_, _| Color::rgb(0.2, 0.4, 0.9));
    for p in &mut m.points {
        p.opacity = opacity;
    }
    let mut d = Document::new(200.0, 200.0);
    let n = Node::new(d.alloc_id(), NodeKind::Mesh(m));
    let l = d.layers[0].id;
    d.insert(Some(l), 0, n).unwrap();
    Renderer::new().render(&d, 200, 200, Affine::IDENTITY, &RenderOptions { background, ..Default::default() })
}

/// The largest difference of any channel across the mesh's inside, pixel by pixel.
fn spread(img: &Rendered) -> u8 {
    let mut lo = [255u8; 4];
    let mut hi = [0u8; 4];
    for y in 14..186 {
        for x in 14..186 {
            let p = img.pixel(x, y);
            for c in 0..4 {
                lo[c] = lo[c].min(p[c]);
                hi[c] = hi[c].max(p[c]);
            }
        }
    }
    (0..4).map(|c| hi[c] - lo[c]).max().unwrap()
}

#[test]
fn a_translucent_mesh_has_no_seams() {
    // Opaque meshes were already seamless; translucent ones double-blended where pieces overlap.
    assert!(spread(&render(1.0, None)) <= 1);
    for background in [None, Some([255, 255, 255, 255])] {
        let img = render(0.5, background);
        assert!(spread(&img) <= 2, "seams: spread {} over {background:?}", spread(&img));
        if background.is_none() {
            let a = img.pixel(100, 100)[3] as i32;
            assert!((a - 128).abs() <= 2, "half opaque: {a}");
        }
    }
}
