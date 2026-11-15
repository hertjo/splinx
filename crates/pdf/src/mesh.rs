//! Gradient meshes as smooth PDF shading: one Coons patch mesh shading (ShadingType 6) per mesh.
//!
//! Every patch of a [`GradientMesh`] is a Coons patch: the surface its four cubic boundary
//! curves span, with its corner colours interpolated bilinearly in (u, v), which is exactly how a
//! PDF reader paints a patch of a type 6 shading. The PDF writer can't write shadings of this
//! kind, so each mesh becomes a small one-page PDF painting the shading ([`shading_pdf`]), which
//! the exporter embeds where the mesh is.

use std::fmt::Write as _;
use std::io::Write as _;

use splinx_doc::GradientMesh;
use splinx_geom::{Point, Rect};

/// The colour space a mesh shading is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MeshSpace {
    Gray,
    Rgb,
    Cmyk,
}

impl MeshSpace {
    fn name(self) -> &'static str {
        match self {
            MeshSpace::Gray => "DeviceGray",
            MeshSpace::Rgb => "DeviceRGB",
            MeshSpace::Cmyk => "DeviceCMYK",
        }
    }

    pub(crate) fn components(self) -> usize {
        match self {
            MeshSpace::Gray => 1,
            MeshSpace::Rgb => 3,
            MeshSpace::Cmyk => 4,
        }
    }
}

/// The twelve control points of patch (`r`, `c`) in the order a type 6 shading lists them, and
/// the indices (into the mesh's points) of its four corners, whose colours follow the points.
///
/// In the PDF's terms the points are p00 p01 p02 p03 p13 p23 p33 p32 p31 p30 p20 p10, where the
/// first index runs along u (the mesh's columns) and the second along v (its rows), and the
/// colours are those of p00, p03, p33 and p30. So the boundary runs down the patch's left edge,
/// along its bottom edge (the next row), up its right edge and back along its top edge.
pub(crate) fn patch_points(m: &GradientMesh, r: usize, c: usize) -> ([Point; 12], [usize; 4]) {
    let (top, bottom) = (m.edge_u(r, c), m.edge_u(r + 1, c));
    let (left, right) = (m.edge_v(r, c), m.edge_v(r, c + 1));
    let pts = [left.p0, left.p1, left.p2, left.p3, bottom.p1, bottom.p2, bottom.p3, right.p2, right.p1, right.p0, top.p2, top.p1];
    (pts, [m.idx(r, c), m.idx(r + 1, c), m.idx(r + 1, c + 1), m.idx(r, c + 1)])
}

/// A box all of `m`'s patches lie in: its control points' bounds, grown generously (a Coons patch
/// can reach a little past its control points).
fn shading_box(m: &GradientMesh) -> Option<Rect> {
    let mut b: Option<Rect> = None;
    for r in 0..m.rows as usize {
        for c in 0..m.cols as usize {
            for p in patch_points(m, r, c).0 {
                b = Some(b.map_or(Rect::from_points(p, p), |b| b.union_pt(p)));
            }
        }
    }
    let b = b?;
    let grow = b.width().max(b.height()) * 0.25 + 1.0;
    let b = b.inflate(grow, grow);
    (b.is_finite() && b.width() > 1e-6 && b.height() > 1e-6).then_some(b)
}

/// The shading stream's data: per patch a flag (0, a free-standing patch), its twelve points as
/// 32-bit numbers over `bx` and its four corner colours as 16-bit numbers over 0…1.
fn patch_data(m: &GradientMesh, colors: &[Vec<f32>], bx: Rect) -> Vec<u8> {
    let quant = |v: f64, lo: f64, hi: f64| (((v - lo) / (hi - lo)).clamp(0.0, 1.0) * u32::MAX as f64).round() as u32;
    let mut out = vec![];
    for r in 0..m.rows as usize {
        for c in 0..m.cols as usize {
            let (pts, corners) = patch_points(m, r, c);
            out.push(0u8);
            for p in pts {
                out.extend_from_slice(&quant(p.x, bx.x0, bx.x1).to_be_bytes());
                out.extend_from_slice(&quant(p.y, bx.y0, bx.y1).to_be_bytes());
            }
            for i in corners {
                for v in &colors[i] {
                    let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
                    out.extend_from_slice(&((v * u16::MAX as f32).round() as u16).to_be_bytes());
                }
            }
        }
    }
    out
}

/// A one-page PDF painting `m` as a type 6 shading in `space`, each mesh point coloured by its
/// entry of `colors` (`space`'s components, 0…1), and the box (in the mesh's space) the page shows.
/// The page is that box, y up: drawn at the box's top-left corner at its size in a y-down space,
/// the shading lands where the mesh is. `None` for an invalid or degenerate mesh.
pub(crate) fn shading_pdf(m: &GradientMesh, space: MeshSpace, colors: &[Vec<f32>]) -> Option<(Vec<u8>, Rect)> {
    if !m.is_valid() || colors.len() != m.points.len() || colors.iter().any(|c| c.len() != space.components()) {
        return None;
    }
    let bx = shading_box(m)?;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&patch_data(m, colors, bx)).ok()?;
    let data = z.finish().ok()?;

    let (w, h) = (bx.width(), bx.height());
    // Mesh space (y down) → the page (y up): x − x0, y1 − y.
    let content = format!("q 1 0 0 -1 {} {} cm /Sh0 sh Q", num(-bx.x0), num(bx.y1));
    let mut decode = format!("{} {} {} {}", num(bx.x0), num(bx.x1), num(bx.y0), num(bx.y1));
    for _ in 0..space.components() {
        decode.push_str(" 0 1");
    }

    let mut pdf: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = vec![];
    let mut obj = |pdf: &mut Vec<u8>, body: &[u8]| {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut pdf, b"<</Type/Catalog/Pages 2 0 R>>");
    obj(&mut pdf, b"<</Type/Pages/Kids[3 0 R]/Count 1>>");
    let page = format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<</Shading<</Sh0 5 0 R>>>>/Contents 4 0 R>>", num(w), num(h));
    obj(&mut pdf, page.as_bytes());
    obj(&mut pdf, format!("<</Length {}>>\nstream\n{content}\nendstream", content.len() + 1).as_bytes());
    let mut shading = format!(
        "<</ShadingType 6/ColorSpace/{}/BitsPerCoordinate 32/BitsPerComponent 16/BitsPerFlag 8/Decode[{decode}]/Filter/FlateDecode/Length {}>>\nstream\n",
        space.name(),
        data.len()
    )
    .into_bytes();
    shading.extend_from_slice(&data);
    shading.extend_from_slice(b"\nendstream");
    obj(&mut pdf, &shading);

    let xref = pdf.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = writeln!(table, "{o:010} 00000 n ");
    }
    let _ = write!(table, "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1);
    pdf.extend_from_slice(table.as_bytes());
    Some((pdf, bx))
}

/// A number as PDF syntax: up to four decimals, no exponent.
fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_color::Color;
    use splinx_geom::{CubicBez, ParamCurve, Vec2};

    /// A 2×3 mesh over a wavy surface, with a different colour at every point.
    fn mesh() -> GradientMesh {
        let s = |u: f64, v: f64| Point::new(200.0 * u + 30.0 * (v * 3.0).sin(), 120.0 * v + 25.0 * (u * 4.0).cos());
        let col = |u: f64, v: f64| Color::rgb(u as f32, v as f32, (1.0 - u * v) as f32);
        GradientMesh::from_surface(2, 3, &s, &col)
    }

    /// Point (u, v) of a type 6 patch with control points `p` (in the shading's order), as the
    /// PDF specification defines it.
    fn spec_point(p: &[Point; 12], u: f64, v: f64) -> Point {
        let curve = |a: usize, b: usize, c: usize, d: usize| CubicBez::new(p[a], p[b], p[c], p[d]);
        // C1: p00 → p30 (v = 0), C2: p03 → p33 (v = 1), D1: p00 → p03 (u = 0), D2: p30 → p33 (u = 1).
        let (c1, c2) = (curve(0, 11, 10, 9), curve(3, 4, 5, 6));
        let (d1, d2) = (curve(0, 1, 2, 3), curve(9, 8, 7, 6));
        let (p00, p03, p33, p30) = (p[0].to_vec2(), p[3].to_vec2(), p[6].to_vec2(), p[9].to_vec2());
        let ruled_v = (1.0 - v) * c1.eval(u).to_vec2() + v * c2.eval(u).to_vec2();
        let ruled_u = (1.0 - u) * d1.eval(v).to_vec2() + u * d2.eval(v).to_vec2();
        let bilinear = (1.0 - v) * ((1.0 - u) * p00 + u * p30) + v * ((1.0 - u) * p03 + u * p33);
        (ruled_v + ruled_u - bilinear).to_point()
    }

    #[test]
    fn patches_map_onto_type_6_control_points_and_corner_colours() {
        let mut m = mesh();
        // Handles that aren't a smooth surface's, so the test sees each one land in its place.
        for (i, p) in m.points.iter_mut().enumerate() {
            p.handles[i % 4] += Vec2::new(7.0, -5.0);
        }
        for r in 0..2 {
            for c in 0..3 {
                let (pts, corners) = patch_points(&m, r, c);
                assert_eq!(corners, [m.idx(r, c), m.idx(r + 1, c), m.idx(r + 1, c + 1), m.idx(r, c + 1)]);
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.3, 0.7), (0.8, 0.15), (0.5, 0.5)] {
                    let (want, got) = (m.eval(r, c, u, v), spec_point(&pts, u, v));
                    assert!(want.distance(got) < 1e-9, "patch ({r}, {c}) at ({u}, {v}): {want:?} vs {got:?}");
                    // Type 6 colours: bilinear in (u, v) between c00 (p00), c03 (p03), c33 (p33), c30 (p30).
                    let rgb = |k: usize| m.points[corners[k]].color.to_rgb();
                    let w = [(1.0 - u) * (1.0 - v), (1.0 - u) * v, u * v, u * (1.0 - v)];
                    let want = m.color_at(r, c, u, v).0.to_rgb();
                    for (ch, want) in want.into_iter().enumerate() {
                        let got: f64 = (0..4).map(|k| w[k] * rgb(k)[ch] as f64).sum();
                        assert!((want as f64 - got).abs() < 1e-5, "patch ({r}, {c}) colour at ({u}, {v})");
                    }
                }
            }
        }
    }

    #[test]
    fn the_shading_pdf_reads_back_with_its_page_around_the_mesh() {
        let m = mesh();
        let colors: Vec<Vec<f32>> = m.points.iter().map(|p| p.color.to_rgb().to_vec()).collect();
        let (bytes, bx) = shading_pdf(&m, MeshSpace::Rgb, &colors).unwrap();
        let mb = m.bounds().unwrap();
        assert!(bx.contains(Point::new(mb.x0, mb.y0)) && bx.contains(Point::new(mb.x1, mb.y1)), "{bx:?} around {mb:?}");
        let pdf = hayro_syntax::Pdf::new(bytes.clone()).expect("parse");
        assert_eq!(pdf.pages().len(), 1);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/ShadingType 6") && text.contains("/ColorSpace/DeviceRGB"), "{text}");
        // Colours of the wrong number of components are refused.
        assert!(shading_pdf(&m, MeshSpace::Cmyk, &colors).is_none(), "three components aren't CMYK");
    }

    #[test]
    fn numbers_are_plain() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(-0.00001), "0");
        assert_eq!(num(12.345678), "12.3457");
        assert_eq!(num(-3.5), "-3.5");
    }
}
