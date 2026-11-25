//! What an import stores and how a glTF material looks in Splinx:
//!
//! - [`ply`]: a primitive as a binary PLY (the format Splinx's model registry reads): positions, texture coordinates
//!   (v turned up, as model files store them) and sRGB vertex colours.
//! - [`watertight`]: whether a surface closes (every edge, with vertices welded by position, shared by two
//!   triangles): a two-sided material on an open surface draws both of its sides.
//! - [`texture_colors`]: a texture averaged into vertex colours (a box filter over each vertex's share of the image,
//!   from a summed-area table), for surfaces that can't show the image itself.
//! - [`Look`]: a metallic-roughness material as a Splinx material and colour.

use std::collections::HashMap;

use super::space::srgb;
use super::{AlphaMode, Material, Wrap};
use crate::material::MaterialKind;
use crate::{P2, V3};

/// A binary little-endian PLY of the triangles, with per-vertex texture coordinates (`uvs`, glTF's: v down; stored
/// v up) and colours (sRGB 0–1) when given (each as long as `positions`, else left out).
pub fn ply(positions: &[V3], triangles: &[[usize; 3]], uvs: Option<&[P2]>, colors: Option<&[[f64; 3]]>) -> Vec<u8> {
    let n = positions.len();
    let uvs = uvs.filter(|u| u.len() == n);
    let colors = colors.filter(|c| c.len() == n);
    let mut h = format!(
        "ply\nformat binary_little_endian 1.0\ncomment splinx gltf import\nelement vertex {n}\nproperty float x\nproperty float y\nproperty float z\n"
    );
    if uvs.is_some() {
        h.push_str("property float u\nproperty float v\n");
    }
    if colors.is_some() {
        h.push_str("property float red\nproperty float green\nproperty float blue\n");
    }
    h.push_str(&format!("element face {}\nproperty list uchar uint vertex_indices\nend_header\n", triangles.len()));
    let per = 12 + if uvs.is_some() { 8 } else { 0 } + if colors.is_some() { 12 } else { 0 };
    let mut out = Vec::with_capacity(h.len() + n * per + triangles.len() * 13);
    out.extend_from_slice(h.as_bytes());
    let f = |out: &mut Vec<u8>, v: f64| out.extend_from_slice(&(if v.is_finite() { v as f32 } else { 0.0 }).to_le_bytes());
    for (i, p) in positions.iter().enumerate() {
        p.iter().for_each(|v| f(&mut out, *v));
        if let Some(uv) = uvs.and_then(|u| u.get(i)) {
            f(&mut out, uv[0]);
            f(&mut out, 1.0 - uv[1]);
        }
        if let Some(c) = colors.and_then(|c| c.get(i)) {
            c.iter().for_each(|v| f(&mut out, v.clamp(0.0, 1.0)));
        }
    }
    for t in triangles {
        out.push(3);
        for i in t {
            out.extend_from_slice(&u32::try_from(*i).unwrap_or(0).to_le_bytes());
        }
    }
    out
}

/// Does the surface close: with vertices at the same place welded, is every edge shared by exactly two triangles?
pub fn watertight(positions: &[V3], triangles: &[[usize; 3]]) -> bool {
    let mut weld: HashMap<[u64; 3], usize> = HashMap::new();
    let id: Vec<usize> = positions
        .iter()
        .map(|p| {
            let k = p.map(|v| (if v == 0.0 { 0.0 } else { v }).to_bits());
            let next = weld.len();
            *weld.entry(k).or_insert(next)
        })
        .collect();
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    for t in triangles {
        let v = t.map(|i| id.get(i).copied().unwrap_or(usize::MAX));
        for (a, b) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|n| *n == 2)
}

/// An image's pixels (RGBA, 8 bits, rows top to bottom) decoded by the caller.
pub struct Pixels<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

/// Per vertex, the texture's mean colour (linear RGBA) over the part of the image around it: a box a third of the
/// mean UV size of its triangles across (at least a texel), averaged in linear light from a summed-area table, so a
/// vertex of a large triangle takes the colours its third of the triangle shows instead of one texel's.
pub fn texture_colors(uvs: &[P2], triangles: &[[usize; 3]], px: &Pixels, wrap: [Wrap; 2]) -> Option<Vec<[f64; 4]>> {
    let (w, h) = (px.width, px.height);
    if w == 0 || h == 0 || px.rgba.len() < w * h * 4 {
        return None;
    }
    // the summed-area table of linear colour (and alpha), (w + 1) × (h + 1)
    let lut: Vec<f64> = (0..256).map(|v| super::space::linear_of(f64::from(v as u8) / 255.0)).collect();
    let mut sat = vec![[0.0f64; 4]; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = [0.0; 4];
        for x in 0..w {
            let i = (y * w + x) * 4;
            let c = |k: usize| px.rgba.get(i + k).copied().unwrap_or(0) as usize;
            let v = [
                lut.get(c(0)).copied().unwrap_or(0.0),
                lut.get(c(1)).copied().unwrap_or(0.0),
                lut.get(c(2)).copied().unwrap_or(0.0),
                c(3) as f64 / 255.0,
            ];
            for k in 0..4 {
                row[k] += v[k];
            }
            let above = sat[y * (w + 1) + x + 1];
            sat[(y + 1) * (w + 1) + x + 1] = [0, 1, 2, 3].map(|k| above[k] + row[k]);
        }
    }
    let area = |x0: usize, y0: usize, x1: usize, y1: usize| -> [f64; 4] {
        let s = |x: usize, y: usize| sat.get(y * (w + 1) + x).copied().unwrap_or([0.0; 4]);
        let n = ((x1 - x0) * (y1 - y0)).max(1) as f64;
        let (a, b, c, d) = (s(x1, y1), s(x0, y1), s(x1, y0), s(x0, y0));
        [0, 1, 2, 3].map(|k| (a[k] - b[k] - c[k] + d[k]) / n)
    };
    // each vertex's footprint: the mean UV extent of its triangles
    let mut reach = vec![(0.0f64, 0u32); uvs.len()];
    for t in triangles {
        let q = t.map(|i| uvs.get(i).copied().unwrap_or([0.0; 2]));
        let size = (0..3).map(|k| ((q[(k + 1) % 3][0] - q[k][0]) * w as f64).hypot((q[(k + 1) % 3][1] - q[k][1]) * h as f64)).fold(0.0, f64::max);
        for i in t {
            if let Some(r) = reach.get_mut(*i) {
                r.0 += size;
                r.1 += 1;
            }
        }
    }
    let out = uvs
        .iter()
        .zip(&reach)
        .map(|(uv, (sum, n))| {
            let half = (if *n > 0 { sum / f64::from(*n) } else { 1.0 } / 6.0).clamp(0.5, (w.max(h) as f64) / 4.0);
            let (cx, cy) = (wrap[0].apply(uv[0]) * w as f64, wrap[1].apply(uv[1]) * h as f64);
            let clampi = |v: f64, n: usize| (v.max(0.0) as usize).min(n);
            let (x0, x1) = (clampi(cx - half, w - 1), clampi(cx + half, w).max(clampi(cx - half, w - 1) + 1));
            let (y0, y1) = (clampi(cy - half, h - 1), clampi(cy + half, h).max(clampi(cy - half, h - 1) + 1));
            area(x0, y0, x1.min(w), y1.min(h))
        })
        .collect();
    Some(out)
}

/// The mean of `f` (a value per texel, from its RGBA bytes) over the surface `triangles` cover through `uvs`: each
/// triangle's texels at four points (its centroid and the midpoints between it and its corners), weighted by the
/// triangle's area in texture space, so the parts of an atlas the mesh doesn't use count for nothing. Without
/// coordinates (or with all of them degenerate), the whole image's mean. `None` for an empty image.
pub fn mean_over(uvs: Option<&[P2]>, triangles: &[[usize; 3]], px: &Pixels, wrap: [Wrap; 2], f: &dyn Fn([u8; 4]) -> [f64; 3]) -> Option<[f64; 3]> {
    let (w, h) = (px.width, px.height);
    if w == 0 || h == 0 || px.rgba.len() < w * h * 4 {
        return None;
    }
    let texel = |i: usize| [0, 1, 2, 3].map(|k| px.rgba.get(i * 4 + k).copied().unwrap_or(0));
    let at = |uv: P2| {
        let x = ((wrap[0].apply(uv[0]) * w as f64) as usize).min(w - 1);
        let y = ((wrap[1].apply(uv[1]) * h as f64) as usize).min(h - 1);
        f(texel(y * w + x))
    };
    // (sum, total weight)
    let mut acc = ([0.0; 3], 0.0);
    let add = |acc: &mut ([f64; 3], f64), v: [f64; 3], weight: f64| {
        for (a, x) in acc.0.iter_mut().zip(v) {
            *a += x * weight;
        }
        acc.1 += weight;
    };
    if let Some(uvs) = uvs {
        for t in triangles {
            let (Some(a), Some(b), Some(c)) = (uvs.get(t[0]), uvs.get(t[1]), uvs.get(t[2])) else { continue };
            let area = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
            if !(area.is_finite() && area > 0.0) {
                continue;
            }
            let g = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
            for q in [
                g,
                [(g[0] + a[0]) / 2.0, (g[1] + a[1]) / 2.0],
                [(g[0] + b[0]) / 2.0, (g[1] + b[1]) / 2.0],
                [(g[0] + c[0]) / 2.0, (g[1] + c[1]) / 2.0],
            ] {
                add(&mut acc, at(q), area);
            }
        }
    }
    if acc.1 <= 0.0 {
        for i in 0..w * h {
            add(&mut acc, f(texel(i)), 1.0);
        }
    }
    let (sum, total) = acc;
    (total > 0.0).then(|| sum.map(|v| v / total))
}

/// The mean metalness and roughness (0–1) of a metallic-roughness texture (blue: metallic, green: roughness; linear
/// data) over the surface the mesh covers ([`mean_over`]).
pub fn metal_rough(uvs: Option<&[P2]>, triangles: &[[usize; 3]], px: &Pixels, wrap: [Wrap; 2]) -> Option<(f64, f64)> {
    mean_over(uvs, triangles, px, wrap, &|p| [f64::from(p[2]) / 255.0, f64::from(p[1]) / 255.0, 0.0]).map(|v| (v[0], v[1]))
}

/// The mean colour (linear RGB) of an sRGB texture (an emissive one) over the surface the mesh covers ([`mean_over`]).
pub fn mean_color(uvs: Option<&[P2]>, triangles: &[[usize; 3]], px: &Pixels, wrap: [Wrap; 2]) -> Option<[f64; 3]> {
    mean_over(uvs, triangles, px, wrap, &|p| [0, 1, 2].map(|k| super::space::linear_of(f64::from(p[k]) / 255.0)))
}

/// A glTF material as a Splinx solid's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub kind: MaterialKind,
    /// The solid's colour (sRGB 0–1): the base colour, or the emissive colour where that outshines it.
    pub color: [f64; 3],
    /// 0–1 (1 opaque).
    pub opacity: f64,
    /// 0–1, or `None` for the kind's own.
    pub roughness: Option<f64>,
    /// 0 none, 1 as bright as white paper.
    pub emission: f64,
}

/// How `m` looks in Splinx (see the import guide's table): metallic → metal, transmission → glass (water near
/// n = 1.33), the base colour as the solid's colour (sRGB), BLEND alpha as opacity, emissive light as emission.
pub fn look(m: &Material) -> Look {
    let kind = if m.transmission >= 0.5 {
        if (m.ior - 1.333).abs() < 0.03 { MaterialKind::Water } else { MaterialKind::Glass }
    } else if m.metallic >= 0.5 {
        MaterialKind::Metal
    } else {
        MaterialKind::Plastic
    };
    let base = [m.base[0], m.base[1], m.base[2]];
    let glow: V3 = m.emissive.map(|e| e * m.emissive_strength);
    let emission = glow.iter().copied().fold(0.0, f64::max).min(1000.0);
    let lum = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    // a lamp: its glow sets its colour (the glow's hue at full strength)
    let color = if emission > 0.0 && lum(glow) > lum(base) { glow.map(|g| g / emission) } else { base };
    let opacity = match kind {
        MaterialKind::Glass | MaterialKind::Water => crate::Material::of(kind).opacity.max(1.0 - m.transmission),
        _ if m.alpha_mode == AlphaMode::Blend => m.base[3].clamp(0.0, 1.0),
        _ => 1.0,
    };
    Look { kind, color: color.map(srgb), opacity, roughness: Some(m.roughness.clamp(0.0, 1.0)), emission }
}
