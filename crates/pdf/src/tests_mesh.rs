//! Gradient meshes in exported PDFs: a smooth Coons patch mesh shading per mesh (that reads back
//! as the same patches), translucent points through a soft mask, and the tessellation where an
//! embedded page isn't allowed (PDF/A, PDF/X, PDF 1.3) or colours are tagged.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::live::{BlendSpacing, BlendSpec, GradientMesh};
use splinx_doc::{Appearance, Document, Node, NodeKind};
use splinx_geom::{Point, Rect, shapes};

use crate::*;

/// A 2×2 mesh over (20, 10)–(180, 90), bowed, with a different colour at every point.
fn mesh() -> GradientMesh {
    let s = |u: f64, v: f64| Point::new(20.0 + 160.0 * u, 10.0 + 80.0 * v + 12.0 * (u * std::f64::consts::PI).sin());
    let col = |u: f64, v: f64| Color::rgb(u as f32, (1.0 - v) as f32, (0.5 + 0.5 * u * v) as f32);
    GradientMesh::from_surface(2, 2, &s, &col)
}

fn doc_with(m: GradientMesh) -> Document {
    let mut d = Document::new(200.0, 100.0);
    let l = d.default_layer().unwrap();
    let n = Node::new(d.alloc_id(), NodeKind::Mesh(m));
    d.insert(Some(l), 0, n).unwrap();
    d
}

/// Export with settings `v`, content streams readable, at a fixed date.
fn export(d: &Document, v: Value) -> Vec<u8> {
    let mut settings: PdfSettings = serde_json::from_value(v).unwrap();
    settings.compression.compress_text = false;
    export_with_report(d, &PdfOptions { settings, created: Some(1_700_000_000), ..Default::default() }).unwrap().bytes
}

fn text(pdf: &[u8]) -> String {
    String::from_utf8_lossy(pdf).into_owned()
}

/// Filled paths in the page content: the tessellation writes 8×8 quads per patch.
fn quads(pdf: &[u8]) -> usize {
    text(pdf).matches(" re\n").count() + text(pdf).matches("h\nf\n").count()
}

fn meshes(d: &Document) -> Vec<GradientMesh> {
    let mut out = vec![];
    d.walk(|n| {
        if let NodeKind::Mesh(m) = &n.kind {
            out.push(m.clone());
        }
    });
    out
}

#[test]
fn a_mesh_is_one_type_6_shading_that_reads_back_as_its_patches() {
    let m = mesh();
    let pdf = export(&doc_with(m.clone()), json!({}));
    let t = text(&pdf);
    assert_eq!(t.matches("/ShadingType 6").count(), 1, "one shading for the mesh");
    assert!(t.contains("/ColorSpace/DeviceRGB/Decode"), "RGB colours");
    assert!(quads(&pdf) < 4, "no tessellation: {} quads", quads(&pdf));
    // Imported, each patch comes back as a mesh of its own with the same corners and colours.
    let back = meshes(&import(&pdf).unwrap());
    assert_eq!(back.len(), 4, "a mesh per patch");
    for r in 0..2 {
        for c in 0..2 {
            let corner = |rr: usize, cc: usize| &m.points[m.idx(rr, cc)];
            let found = back.iter().find(|b| b.points[0].p.distance(corner(r, c).p) < 0.01);
            let b = found.unwrap_or_else(|| panic!("patch ({r}, {c}) at {:?}", corner(r, c).p));
            for (rr, cc) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let (want, got) = (corner(r + rr, c + cc), &b.points[b.idx(rr, cc)]);
                assert!(want.p.distance(got.p) < 0.01, "patch ({r}, {c}) corner ({rr}, {cc}): {:?} vs {:?}", want.p, got.p);
                let (w, g) = (want.color.to_rgb(), got.color.to_rgb());
                assert!((0..3).all(|i| (w[i] - g[i]).abs() < 3e-3), "patch ({r}, {c}) corner ({rr}, {cc}): {w:?} vs {g:?}");
                // The boundary curves keep their handles.
                for h in 0..4 {
                    let at = |p: &splinx_doc::MeshPoint| p.p + p.handles[h];
                    let inside = (h == 0 && cc == 0) || (h == 1 && cc == 1) || (h == 2 && rr == 0) || (h == 3 && rr == 1);
                    if inside {
                        assert!(at(want).distance(at(got)) < 0.01, "patch ({r}, {c}) corner ({rr}, {cc}) handle {h}");
                    }
                }
            }
        }
    }
}

#[test]
fn cmyk_and_grey_meshes_keep_their_model() {
    let mut m = mesh();
    for (i, p) in m.points.iter_mut().enumerate() {
        p.color = Color::cmyk(i as f32 / 8.0, 0.2, 1.0 - i as f32 / 8.0, 0.1);
    }
    let t = text(&export(&doc_with(m.clone()), json!({})));
    assert!(t.contains("/ColorSpace/DeviceCMYK/Decode"), "CMYK shading");
    // RGB points of a CMYK document are separated, so the shading is CMYK there too.
    let mut d = doc_with(mesh());
    d.color_mode = splinx_doc::ColorMode::Cmyk;
    let t = text(&export(&d, json!({})));
    assert!(t.contains("/ColorSpace/DeviceCMYK/Decode"), "RGB points in a CMYK document");
    for p in m.points.iter_mut() {
        p.color = Color::Gray { k: 0.3 };
    }
    let t = text(&export(&doc_with(m), json!({})));
    assert!(t.contains("/ColorSpace/DeviceGray/Decode"), "grey shading");
}

#[test]
fn translucent_points_paint_through_a_soft_mask_of_their_opacities() {
    let mut m = mesh();
    for (i, p) in m.points.iter_mut().enumerate() {
        p.opacity = if i % 2 == 0 { 1.0 } else { 0.25 };
    }
    let t = text(&export(&doc_with(m), json!({})));
    assert_eq!(t.matches("/ShadingType 6").count(), 2, "the colours and the opacities");
    assert!(t.contains("/ColorSpace/DeviceGray/Decode"), "opacities as grey");
    assert!(t.contains("/S/Luminosity"), "a luminosity soft mask");
}

#[test]
fn pdf_a_pdf_x_and_pdf_1_3_files_write_the_tessellation() {
    let d = doc_with(mesh());
    for v in [
        json!({"standard": "pdfA2b"}),
        json!({"standard": "pdfX1a", "compatibility": "1.3"}),
        json!({"standard": "pdfX3", "compatibility": "1.3"}),
        json!({"standard": "pdfX4", "compatibility": "1.6"}),
        json!({"compatibility": "1.3"}),
        // Tagged colours, which the shading's page would write as device colours.
        json!({"output": {"profiles": "all"}}),
    ] {
        let pdf = export(&d, v.clone());
        assert!(!text(&pdf).contains("/ShadingType 6"), "{v}: no shading");
        assert!(quads(&pdf) >= 4 * 64, "{v}: 8×8 quads per patch, got {}", quads(&pdf));
    }
}

#[test]
fn the_meshes_of_a_blend_are_shadings_too() {
    let (a, mut b) = (mesh(), mesh());
    b.transform(splinx_geom::Affine::scale(0.5));
    let mut d = Document::new(200.0, 100.0);
    let l = d.default_layer().unwrap();
    let key = |m: GradientMesh| Arc::new(Node::new(splinx_doc::NodeId(0), NodeKind::Mesh(m)));
    let spec = BlendSpec { spacing: BlendSpacing::Steps(1), ..Default::default() };
    let blend = Node::new(d.alloc_id(), NodeKind::Blend { children: vec![key(a), key(b)], spec });
    d.insert(Some(l), 0, blend).unwrap();
    // The two keys and the step between them.
    assert_eq!(text(&export(&d, json!({}))).matches("/ShadingType 6").count(), 3);
}

#[test]
fn other_art_is_unchanged_beside_a_mesh() {
    let mut d = doc_with(mesh());
    let l = d.default_layer().unwrap();
    let r = Node::path(
        d.alloc_id(),
        shapes::rectangle(Rect::new(5.0, 5.0, 15.0, 15.0)),
        Appearance::basic(Paint::solid(Color::rgb(1.0, 0.0, 0.0)), Paint::None, 0.0),
    );
    d.insert(Some(l), 1, r).unwrap();
    let pdf = export(&d, json!({}));
    assert_eq!(text(&pdf).matches("/ShadingType 6").count(), 1);
    assert_eq!(crate::info(&pdf, None).unwrap().pages.len(), 1);
}
