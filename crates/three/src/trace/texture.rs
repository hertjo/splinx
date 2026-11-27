//! Map art as textures: each [`MapArt`]'s shapes painted once into an image over its UV extent (even–odd,
//! anti-aliased with sub-scanlines and fractional span ends), then looked up at a hit's UV with bilinear
//! filtering. A checker of tens of thousands of squares paints in milliseconds: edges are bucketed by row, so a
//! row only meets the edges crossing it.

use super::linear;
use crate::{Island, MapArt, P2};

/// The longest side of a texture, in texels.
const MAX_SIDE: f64 = 2048.0;
/// The finest texel, in points of UV space.
const MIN_TEXEL: f64 = 0.2;
/// Sub-scanlines per texel row (vertical anti-aliasing).
const SUB: usize = 4;

/// A painted map: linear, premultiplied RGBA texels over the UV rectangle from (`x0`, `y0`), `texel` points wide.
#[derive(Clone, Debug)]
pub(crate) struct Texture {
    pub island: Option<Island>,
    x0: f64,
    y0: f64,
    texel: f64,
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Texture {
    /// `map` painted over its shapes' extent; `None` when it has nothing to paint.
    pub fn paint(map: &MapArt) -> Option<Texture> {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for q in map.shapes.iter().flat_map(|s| s.contours.iter().flatten()) {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        if !(lo[0] < hi[0] && lo[1] < hi[1]) {
            return None;
        }
        let texel = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / MAX_SIDE).max(MIN_TEXEL);
        let (w, h) = (((hi[0] - lo[0]) / texel).ceil() as usize + 1, ((hi[1] - lo[1]) / texel).ceil() as usize + 1);
        let mut t = Texture { island: map.island, x0: lo[0], y0: lo[1], texel, w, h, px: vec![[0.0; 4]; w * h] };
        for shape in &map.shapes {
            let c = linear(shape.rgb);
            let a = shape.alpha.clamp(0.0, 1.0) as f32;
            let cover = t.coverage(&shape.contours);
            for (p, k) in t.px.iter_mut().zip(cover) {
                // the shape over what is painted already (premultiplied "over")
                let s = k * a;
                if s > 0.0 {
                    for ch in 0..3 {
                        p[ch] = c[ch] as f32 * s + p[ch] * (1.0 - s);
                    }
                    p[3] = s + p[3] * (1.0 - s);
                }
            }
        }
        Some(t)
    }

    /// How much of each texel the contours cover (even–odd), 0–1.
    fn coverage(&self, contours: &[Vec<P2>]) -> Vec<f32> {
        let (w, h) = (self.w, self.h);
        let mut out = vec![0.0f32; w * h];
        let rows = h * SUB;
        // edges (in texel units), each listed under the first sub-scanline it crosses
        let mut start: Vec<Vec<(f64, f64, f64, f64)>> = vec![Vec::new(); rows + 1];
        let to = |q: &P2| ((q[0] - self.x0) / self.texel, (q[1] - self.y0) / self.texel);
        for c in contours {
            for k in 0..c.len() {
                let (a, b) = (to(&c[k]), to(&c[(k + 1) % c.len()]));
                let ((x0, y0), (x1, y1)) = if a.1 <= b.1 { (a, b) } else { (b, a) };
                if y1 <= y0 || y1.is_nan() || y0.is_nan() || !x0.is_finite() || !x1.is_finite() {
                    continue;
                }
                // sub-scanline j samples y = (j + 0.5) / SUB
                let first = ((y0 * SUB as f64 - 0.5).ceil().max(0.0)) as usize;
                if first < rows {
                    start[first].push((x0, y0, (x1 - x0) / (y1 - y0), y1));
                }
            }
        }
        let mut active: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut xs: Vec<f64> = Vec::new();
        let weight = 1.0 / SUB as f32;
        for (j, starting) in start.iter().enumerate().take(rows) {
            let y = (j as f64 + 0.5) / SUB as f64;
            active.extend(starting.iter().copied());
            active.retain(|e| e.3 > y);
            if active.is_empty() {
                continue;
            }
            xs.clear();
            xs.extend(active.iter().filter(|e| e.1 <= y).map(|e| e.0 + (y - e.1) * e.2));
            xs.sort_by(f64::total_cmp);
            let row = &mut out[(j / SUB) * w..(j / SUB + 1) * w];
            for &[a, b] in xs.as_chunks::<2>().0 {
                let (a, b) = (a.max(0.0), b.min(w as f64));
                if b <= a {
                    continue;
                }
                let (ia, ib) = (a.floor() as usize, (b.ceil() as usize).min(w));
                for (i, cell) in row.iter_mut().enumerate().take(ib).skip(ia) {
                    // the part of texel i the span covers
                    let part = (b.min(i as f64 + 1.0) - a.max(i as f64)).clamp(0.0, 1.0) as f32;
                    *cell += part * weight;
                }
            }
        }
        out.iter_mut().for_each(|v| *v = v.min(1.0));
        out
    }

    /// The texture at UV point `uv` (bilinear), premultiplied linear RGBA; clear outside it.
    pub fn sample(&self, uv: P2) -> [f64; 4] {
        let (fx, fy) = ((uv[0] - self.x0) / self.texel - 0.5, (uv[1] - self.y0) / self.texel - 0.5);
        if !(fx > -1.0 && fy > -1.0 && fx < self.w as f64 && fy < self.h as f64) {
            return [0.0; 4];
        }
        let (ix, iy) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - ix, fy - iy);
        let at = |x: f64, y: f64| -> [f32; 4] {
            if x < 0.0 || y < 0.0 || x >= self.w as f64 || y >= self.h as f64 {
                return [0.0; 4];
            }
            self.px[y as usize * self.w + x as usize]
        };
        let (a, b, c, d) = (at(ix, iy), at(ix + 1.0, iy), at(ix, iy + 1.0), at(ix + 1.0, iy + 1.0));
        [0, 1, 2, 3].map(|k| {
            let top = f64::from(a[k]) * (1.0 - tx) + f64::from(b[k]) * tx;
            let bottom = f64::from(c[k]) * (1.0 - tx) + f64::from(d[k]) * tx;
            top * (1.0 - ty) + bottom * ty
        })
    }
}

/// sRGB-encoded bytes as linear light, by byte.
fn srgb_table() -> &'static [f32; 256] {
    static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|v| crate::gltf::space::linear_of(v as f64 / 255.0) as f32))
}

/// An image on a solid's surface through its UVs (an imported model's texture): 8-bit RGBA texels, rows top to
/// bottom, the image spanning `span` UV points each way and repeated past them by `wrap`. A colour image (`srgb`) is
/// read as linear light; a data image (a normal, occlusion or metallic-roughness map) as its values 0–1. `transform`
/// takes the surface's texture coordinates (0–1 across the image) to this image's, for a map laid with another
/// `KHR_texture_transform` than the coordinates the mesh keeps.
#[derive(Clone, Debug)]
pub struct SurfaceImage {
    pub width: usize,
    pub height: usize,
    pub texels: std::sync::Arc<Vec<[u8; 4]>>,
    pub srgb: bool,
    pub span: f64,
    pub wrap: [crate::gltf::Wrap; 2],
    pub transform: Option<[f64; 6]>,
}

impl SurfaceImage {
    /// The image at UV point `uv` (bilinear; linear RGB for a colour image, values for a data image); `None` for an
    /// empty image.
    pub fn sample(&self, uv: P2) -> Option<[f64; 3]> {
        let (w, h) = (self.width, self.height);
        if w == 0 || h == 0 || self.texels.len() < w * h || self.span.is_nan() || self.span <= 0.0 {
            return None;
        }
        let (mut u, mut v) = (uv[0] / self.span, uv[1] / self.span);
        if let Some([a, b, c, d, e, f]) = self.transform {
            (u, v) = (a * u + c * v + e, b * u + d * v + f);
        }
        let u = self.wrap[0].apply(u) * w as f64 - 0.5;
        let v = self.wrap[1].apply(v) * h as f64 - 0.5;
        let (x0, y0) = (u.floor(), v.floor());
        let (tx, ty) = (u - x0, v - y0);
        let wrap_i = |i: f64, n: usize, mode: crate::gltf::Wrap| -> usize {
            let n_i = n as i64;
            let i = i as i64;
            let k = match mode {
                crate::gltf::Wrap::Repeat => i.rem_euclid(n_i),
                _ => i.clamp(0, n_i - 1),
            };
            k as usize
        };
        let lut = srgb_table();
        let at = |x: f64, y: f64| -> [f32; 3] {
            let (x, y) = (wrap_i(x, w, self.wrap[0]), wrap_i(y, h, self.wrap[1]));
            let p = self.texels.get(y * w + x).copied().unwrap_or([0; 4]);
            if self.srgb {
                [lut[usize::from(p[0])], lut[usize::from(p[1])], lut[usize::from(p[2])]]
            } else {
                [0, 1, 2].map(|k| f32::from(p[k]) / 255.0)
            }
        };
        let (a, b, c, d) = (at(x0, y0), at(x0 + 1.0, y0), at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
        Some([0, 1, 2].map(|k| {
            let top = f64::from(a[k]) * (1.0 - tx) + f64::from(b[k]) * tx;
            let bottom = f64::from(c[k]) * (1.0 - tx) + f64::from(d[k]) * tx;
            top * (1.0 - ty) + bottom * ty
        }))
    }
}

/// The maps of an imported material beyond its base colour, per texel, for the ray tracer: a tangent-space normal map,
/// ambient occlusion, metalness and roughness, and emission. Each is optional; the factors come with them.
#[derive(Clone, Debug, Default)]
pub struct SurfaceMaps {
    /// The normal map (data: x, y, z in 0–1 for −1…1) and the scale on its x and y.
    pub normal: Option<SurfaceImage>,
    pub normal_scale: f64,
    /// The occlusion map (data: red) and its strength (0–1): it dims the light arriving from all round (the
    /// surroundings and light bounced off other surfaces), not the lights' direct light.
    pub occlusion: Option<SurfaceImage>,
    pub occlusion_strength: f64,
    /// The metallic-roughness map (data: blue metalness, green roughness), the material's metallic and roughness
    /// factors, and the map's mean roughness over the surface (the member's roughness is that mean × the factor; the
    /// map varies it about it, so a roughness changed on the member still applies).
    pub metal_rough: Option<SurfaceImage>,
    pub metallic: f64,
    pub roughness: f64,
    pub roughness_mean: f64,
    /// The emissive map (colour) and its mean over the surface (linear): the member glows with its own emission
    /// times the map's colour over that mean.
    pub emissive: Option<SurfaceImage>,
    pub emissive_mean: [f64; 3],
}

impl SurfaceMaps {
    /// Whether any map is set.
    pub fn any(&self) -> bool {
        self.normal.is_some() || self.occlusion.is_some() || self.metal_rough.is_some() || self.emissive.is_some()
    }

    /// The metalness (0–1) at `uv`, and the roughness there given the member's own `rough` (0–1), if there is a
    /// metallic-roughness map.
    pub fn metal_rough_at(&self, uv: P2, rough: f64) -> Option<(f64, f64)> {
        let t = self.metal_rough.as_ref()?.sample(uv)?;
        let metal = (self.metallic * t[2]).clamp(0.0, 1.0);
        let r = if self.roughness_mean > 0.02 { rough * t[1] / self.roughness_mean } else { self.roughness * t[1] };
        Some((metal, if r.is_finite() { r.clamp(0.0, 1.0) } else { rough }))
    }

    /// What the member's emission is multiplied by at `uv` (per channel), if there is an emissive map.
    pub fn emission_at(&self, uv: P2) -> Option<[f64; 3]> {
        let t = self.emissive.as_ref()?.sample(uv)?;
        Some([0, 1, 2].map(|k| {
            let m = self.emissive_mean[k];
            if m > 1e-4 { (t[k] / m).clamp(0.0, 1e3) } else { 0.0 }
        }))
    }

    /// The tangent-space normal at `uv` (unit, z out of the surface), if there is a normal map.
    pub fn normal_at(&self, uv: P2) -> Option<crate::V3> {
        let t = self.normal.as_ref()?.sample(uv)?;
        let k = if self.normal_scale.is_finite() { self.normal_scale } else { 1.0 };
        crate::unit([(2.0 * t[0] - 1.0) * k, (2.0 * t[1] - 1.0) * k, 2.0 * t[2] - 1.0])
    }

    /// The share of the light from all round that reaches the point at `uv` (1 without an occlusion map).
    pub fn occlusion_at(&self, uv: P2) -> f64 {
        let Some(t) = self.occlusion.as_ref().and_then(|o| o.sample(uv)) else { return 1.0 };
        let s = self.occlusion_strength.clamp(0.0, 1.0);
        (1.0 + s * (t[0].clamp(0.0, 1.0) - 1.0)).clamp(0.0, 1.0)
    }
}
