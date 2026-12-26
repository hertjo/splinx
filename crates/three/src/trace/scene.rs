//! The scene: solids as triangles, each with its colour, material, shading normals and texture coordinates.

use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use super::bvh::{Bvh, Hit};
use super::media::{Media, priority};
use super::texture::{SurfaceImage, SurfaceMaps, Texture};
use super::{Ray, cross, linear};
use crate::mesh::inside;
use crate::{Island, MapArt, Material, Mesh, P2, V3, dot, newell, sub, unit};

/// One solid in a scene: its mesh (already where it stands in the scene), its colour (sRGB, 0–1), material, and
/// the art mapped onto it through its UVs (painted into textures once, when the scene is made).
#[derive(Clone, Debug)]
pub struct TraceSolid {
    pub mesh: std::sync::Arc<Mesh>,
    pub color: [f64; 3],
    pub material: Material,
    pub maps: Vec<MapArt>,
    /// An image on its surface through its UVs, multiplying its colour (an imported model's texture).
    pub image: Option<SurfaceImage>,
    /// Its material's other maps through its UVs (an imported model's normal and occlusion maps…).
    pub surface: Option<std::sync::Arc<SurfaceMaps>>,
}

/// How a solid looks: its colour (linear), material, how its body absorbs (see-through ones), and its maps.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub base: [f64; 3],
    pub material: Material,
    pub absorb: [f64; 3],
    pub textures: Vec<Texture>,
    pub image: Option<SurfaceImage>,
    pub surface: Option<std::sync::Arc<SurfaceMaps>>,
}

impl Look {
    /// The colour at UV point `uv` of a face on `island`: the maps over the solid's colour, in order.
    /// The light it gives (linear RGB radiance, the same from both sides): its colour × its glow.
    pub fn emit(&self) -> [f64; 3] {
        let g = self.material.glow();
        self.base.map(|c| c * g)
    }

    /// The light it gives at UV point `uv`: [`Self::emit`], times its emissive map there.
    pub fn emit_at(&self, uv: P2) -> [f64; 3] {
        let e = self.emit();
        match self.surface.as_ref().and_then(|m| m.emission_at(uv)) {
            Some(k) if e.iter().any(|c| *c > 0.0) => [0, 1, 2].map(|i| e[i] * k[i]),
            _ => e,
        }
    }

    pub fn color_at(&self, island: Island, uv: P2) -> [f64; 3] {
        self.surface_at(None, island, uv)
    }

    /// The colour at UV point `uv`, starting from `own` (a vertex colour, linear) instead of the solid's colour when
    /// given: times the surface image, then the maps over it.
    pub fn surface_at(&self, own: Option<[f64; 3]>, island: Island, uv: P2) -> [f64; 3] {
        let mut c = own.unwrap_or(self.base);
        if let Some(t) = self.image.as_ref().and_then(|i| i.sample(uv)) {
            c = [0, 1, 2].map(|k| c[k] * t[k]);
        }
        for t in self.textures.iter().filter(|t| t.island.is_none_or(|i| i == island)) {
            let s = t.sample(uv);
            if s[3] > 0.0 {
                c = [0, 1, 2].map(|k| s[k] + c[k] * (1.0 - s[3]));
            }
        }
        c
    }
}

/// What a triangle carries for shading.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tri {
    /// Its corners' shading normals (smooth), and its geometric normal.
    pub normals: [V3; 3],
    pub geometric: V3,
    pub uv: [P2; 3],
    pub solid: u32,
    pub island: Island,
    /// Its corners' own colours (linear), when its solid's model has vertex colours.
    pub rgb: Option<[[f32; 3]; 3]>,
    /// Its corners' tangents in [`TraceScene::tangents`] (when its solid has a normal map), else `u32::MAX`.
    pub tangent: u32,
}

/// Solids ready to be traced: their triangles in a bounding volume hierarchy.
pub struct TraceScene {
    pub(crate) bvh: Bvh,
    pub(crate) tris: Vec<Tri>,
    /// Per solid: how it looks.
    pub(crate) solids: Vec<Look>,
    /// The scene's bounds (lowest and highest corner), to place rays and the eye.
    pub(crate) bounds: (V3, V3),
    /// Each solid's bounds.
    pub(crate) solid_bounds: Vec<(V3, V3)>,
    /// The glowing solids' triangles, to send shadow rays to.
    pub(crate) emitters: Emitters,
    /// Per corner of a triangle of a normal-mapped solid: its tangent (x, y, z) and the bitangent's handedness (w).
    pub(crate) tangents: Vec<[[f32; 4]; 3]>,
}

/// The triangles of the glowing solids, to sample points of in proportion to the light each gives (area ×
/// brightness).
#[derive(Clone, Debug, Default)]
pub(crate) struct Emitters {
    /// Each triangle's corners and solid, and the running total of area × brightness up to and including it.
    tris: Vec<([V3; 3], u32)>,
    cdf: Vec<f64>,
    /// Each triangle's corners' texture points (for an emissive map).
    uvs: Vec<[P2; 3]>,
}

/// A point of a glowing surface chosen to send a shadow ray to: where, its normal, the light it gives (linear RGB
/// radiance) and the probability density of choosing it (per unit area).
pub(crate) struct LightPoint {
    pub p: V3,
    pub n: V3,
    pub radiance: [f64; 3],
    pub pdf_area: f64,
}

impl Emitters {
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    fn total(&self) -> f64 {
        self.cdf.last().copied().unwrap_or(0.0)
    }

    /// Each glowing triangle's corners and solid, and the running total of area × brightness (for the GPU).
    pub(crate) fn parts(&self) -> (&[([V3; 3], u32)], &[f64]) {
        (&self.tris, &self.cdf)
    }

    /// A point of a glowing triangle, chosen by (`s`, `u`, `v`).
    pub fn sample(&self, looks: &[Look], s: f64, u: f64, v: f64) -> Option<LightPoint> {
        let total = self.total();
        if total <= 0.0 {
            return None;
        }
        let i = self.cdf.partition_point(|c| *c < s * total).min(self.tris.len() - 1);
        let (c, solid) = self.tris[i];
        let t = self.uvs.get(i).copied().unwrap_or([[0.0; 2]; 3]);
        // uniform over the triangle
        let r = u.sqrt();
        let (a, b) = (1.0 - r, r * (1.0 - v));
        let p = [0, 1, 2].map(|k| a * c[0][k] + b * c[1][k] + (1.0 - a - b) * c[2][k]);
        let n = unit(cross(sub(c[1], c[0]), sub(c[2], c[0])))?;
        let look = &looks[solid as usize];
        let uv = [0, 1].map(|k| a * t[0][k] + b * t[1][k] + (1.0 - a - b) * t[2][k]);
        Some(LightPoint { p, n, radiance: look.emit_at(uv), pdf_area: lum(look.emit()) / total })
    }

    /// The density (per unit area) of [`Self::sample`] choosing a point of solid `solid`'s glowing surface.
    pub fn pdf_area(&self, looks: &[Look], solid: usize) -> f64 {
        let total = self.total();
        if total <= 0.0 { 0.0 } else { lum(looks[solid].emit()) / total }
    }
}

/// A colour's luminance (linear).
fn lum(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// A surface point a ray reached.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Surface {
    pub p: V3,
    /// The geometric normal and the shading normal, both on the side the ray came from.
    pub ng: V3,
    pub ns: V3,
    /// Did the ray arrive from the front (outside) of the surface? (Refraction reads it.)
    #[allow(dead_code)]
    pub front: bool,
    /// Where on the texture it is, and the island its face is on.
    pub uv: P2,
    pub island: Island,
    pub solid: usize,
    /// The colour here (linear) when the model has vertex colours: it replaces the solid's.
    pub rgb: Option<[f64; 3]>,
}

impl TraceScene {
    pub fn new(solids: &[TraceSolid]) -> TraceScene {
        let mut corners: Vec<[V3; 3]> = Vec::new();
        let mut solid_bounds = vec![([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); solids.len()];
        let mut tris: Vec<Tri> = Vec::new();
        let mut tangents: Vec<[[f32; 4]; 3]> = Vec::new();
        for (si, s) in solids.iter().enumerate() {
            let first = tris.len();
            for (fi, f) in s.mesh.faces.iter().enumerate() {
                let smooth = s.mesh.vertex_normals.get(fi);
                // a triangle's vertex colours (models' faces are triangles), made linear once here
                let rgb = s
                    .mesh
                    .vertex_colors
                    .get(fi)
                    .and_then(|r| r.first())
                    .filter(|r| r.len() == 3 && f.contours.len() == 1 && f.contours[0].len() == 3);
                let rgb = rgb.map(|r| [0, 1, 2].map(|k| linear(r[k]).map(|v| v as f32)));
                for (c, t) in triangles(f, smooth) {
                    let g = unit(cross(sub(c[1], c[0]), sub(c[2], c[0])));
                    let Some(g) = g else { continue };
                    // the face's normal says which side is outside
                    let (c, t, g, rgb) = if dot(g, f.normal) < 0.0 {
                        (
                            [c[0], c[2], c[1]],
                            ([t.0[0], t.0[2], t.0[1]], [t.1[0], t.1[2], t.1[1]]),
                            [-g[0], -g[1], -g[2]],
                            rgb.map(|r| [r[0], r[2], r[1]]),
                        )
                    } else {
                        (c, t, g, rgb)
                    };
                    let b = &mut solid_bounds[si];
                    for p in &c {
                        for (k, v) in p.iter().enumerate() {
                            b.0[k] = b.0[k].min(*v);
                            b.1[k] = b.1[k].max(*v);
                        }
                    }
                    corners.push(c);
                    tris.push(Tri { normals: t.0, geometric: g, uv: t.1, solid: si as u32, island: f.island, rgb, tangent: u32::MAX });
                }
            }
            // Outside must be outside: a refracting body needs to know whether a ray goes in or out. A profile
            // turned the other way round (or a model wound inside out) gives faces facing in; the solid's signed
            // volume (Σ v₀ · (v₁ × v₂) / 6) is then negative, and every triangle of it turns round.
            let volume: f64 = corners[first..].iter().map(|c| dot(c[0], cross(c[1], c[2]))).sum::<f64>() / 6.0;
            let b = solid_bounds[si];
            let boxed = (0..3).map(|k| (b.1[k] - b.0[k]).max(0.0)).product::<f64>();
            if volume < -0.01 * boxed {
                for (c, t) in corners[first..].iter_mut().zip(&mut tris[first..]) {
                    c.swap(1, 2);
                    t.normals.swap(1, 2);
                    t.uv.swap(1, 2);
                    if let Some(r) = t.rgb.as_mut() {
                        r.swap(1, 2);
                    }
                    t.normals = t.normals.map(|n| [-n[0], -n[1], -n[2]]);
                    t.geometric = [-t.geometric[0], -t.geometric[1], -t.geometric[2]];
                }
            }
            if s.surface.as_ref().is_some_and(|m| m.normal.is_some()) {
                let at = tangents.len();
                tangents.extend(tangent_frames(&corners[first..], &tris[first..]));
                for (k, t) in tris[first..].iter_mut().enumerate() {
                    t.tangent = u32::try_from(at + k).unwrap_or(u32::MAX);
                }
            }
        }
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in corners.iter().flatten() {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if lo[0] > hi[0] {
            (lo, hi) = ([0.0; 3], [0.0; 3]);
        }
        // A see-through body takes on its colour over a quarter of the scene's size (more for an opaque-ish
        // material: jelly is denser than glass).
        let reach = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-9) * 0.25;
        let absorb = |s: &TraceSolid| {
            if !s.material.transparent() {
                return [0.0; 3];
            }
            let density = 0.5 + 4.0 * s.material.opacity.clamp(0.0, 1.0);
            linear(s.color).map(|c| -c.clamp(0.02, 1.0).ln() * density / reach)
        };
        let solids: Vec<Look> = solids
            .iter()
            .map(|s| Look {
                base: linear(s.color),
                material: s.material,
                absorb: absorb(s),
                textures: s.maps.iter().filter_map(Texture::paint).collect(),
                image: s.image.clone(),
                surface: s.surface.clone(),
            })
            .collect();
        // the glowing triangles, each weighted by its area × its brightness
        let mut emitters = Emitters::default();
        let mut run = 0.0;
        for (c, t) in corners.iter().zip(&tris) {
            let look: &Look = &solids[t.solid as usize];
            let power = lum(look.emit());
            if power <= 0.0 {
                continue;
            }
            let x = cross(sub(c[1], c[0]), sub(c[2], c[0]));
            run += 0.5 * dot(x, x).sqrt() * power;
            emitters.tris.push((*c, t.solid));
            emitters.uvs.push(t.uv);
            emitters.cdf.push(run);
        }
        TraceScene { bvh: Bvh::build(&corners), tris, solids, bounds: (lo, hi), solid_bounds, emitters, tangents }
    }

    /// How many triangles.
    pub fn len(&self) -> usize {
        self.tris.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Where a move from `from` to `to` first meets a surface, and the surface's normal facing the side the move
    /// came from (for a simulated liquid to stay out of the solids).
    pub fn sweep(&self, from: V3, to: V3) -> Option<(V3, V3)> {
        let d = sub(to, from);
        let len = dot(d, d).sqrt();
        if !(len > 1e-12 && len.is_finite()) {
            return None;
        }
        let ray = Ray { o: from, d: [d[0] / len, d[1] / len, d[2] / len] };
        let (_, s) = self.hit(&ray, 1e-9, len)?;
        Some((s.p, s.ng))
    }

    /// How many solids.
    pub fn solids(&self) -> usize {
        self.solids.len()
    }

    /// The nearest surface `ray` reaches beyond `tmin`.
    pub(crate) fn hit(&self, ray: &Ray, tmin: f64, tmax: f64) -> Option<(f64, Surface)> {
        let h = self.bvh.closest(ray, tmin, tmax)?;
        Some((h.t, self.surface(ray, &h)))
    }

    /// How much light gets along `ray` from `tmin` to `tmax`: nothing past an opaque surface; through see-through
    /// solids, what their bodies let pass (their surfaces' reflection aside, a shadow's usual approximation).
    pub(crate) fn transmittance(&self, ray: &Ray, tmin: f64, tmax: f64) -> [f64; 3] {
        if !self.solids.iter().any(|s| s.material.transparent()) {
            return if self.bvh.occluded(ray, tmin, tmax) { [0.0; 3] } else { [1.0; 3] };
        }
        // through each stretch, the body filling it absorbs (nested bodies as the eye's rays see them)
        let mut pass = [1.0; 3];
        let mut media = Media::default();
        let mut t0 = tmin;
        let mut last = tmin;
        for _ in 0..24 {
            let Some(h) = self.bvh.closest(ray, t0, tmax) else { break };
            let solid = self.tris[h.tri].solid as usize;
            let look = &self.solids[solid];
            if !look.material.transparent() {
                return [0.0; 3];
            }
            if let Some(m) = media.top() {
                let a = self.solids[m].absorb;
                pass = [0, 1, 2].map(|k| pass[k] * (-a[k] * (h.t - last)).exp());
            }
            if dot(ray.d, self.tris[h.tri].geometric) < 0.0 {
                media.enter(solid, priority(&look.material));
            } else {
                media.leave(solid);
            }
            last = h.t;
            t0 = h.t + (h.t.abs() + 1.0) * 1e-9;
        }
        pass
    }

    fn surface(&self, ray: &Ray, h: &Hit) -> Surface {
        let t = &self.tris[h.tri];
        let w = [1.0 - h.u - h.v, h.u, h.v];
        let ns = unit([0, 1, 2].map(|k| w[0] * t.normals[0][k] + w[1] * t.normals[1][k] + w[2] * t.normals[2][k])).unwrap_or(t.geometric);
        let uv = [0, 1].map(|k| w[0] * t.uv[0][k] + w[1] * t.uv[1][k] + w[2] * t.uv[2][k]);
        // a normal map tilts the shading normal in the frame of the surface's tangent, bitangent and normal
        let ns = match (self.tangents.get(t.tangent as usize), self.solids[t.solid as usize].surface.as_ref().and_then(|m| m.normal_at(uv))) {
            (Some(frame), Some(m)) => mapped_normal(ns, frame, w, m).unwrap_or(ns),
            _ => ns,
        };
        let front = dot(ray.d, t.geometric) < 0.0;
        let flip = |v: V3| if front { v } else { [-v[0], -v[1], -v[2]] };
        let ng = flip(t.geometric);
        // a shading normal turned away from the ray's side (smoothing across a sharp silhouette) is pulled back
        let ns = flip(ns);
        let ns = if dot(ns, ng) <= 0.0 { ng } else { ns };
        let rgb = t.rgb.map(|c| [0, 1, 2].map(|k| w[0] * f64::from(c[0][k]) + w[1] * f64::from(c[1][k]) + w[2] * f64::from(c[2][k])));
        Surface { p: ray.at(h.t), ng, ns, front, uv, island: t.island, solid: t.solid as usize, rgb }
    }
}

/// The shading normal `n` (unit) tilted by the tangent-space normal `m` in the frame interpolated from a triangle's
/// corner `frame`s at barycentric weights `w`: the tangent made square to `n` (Gram–Schmidt), the bitangent
/// w·(n × t), the result t·mₓ + b·m_y + n·m_z.
fn mapped_normal(n: V3, frame: &[[f32; 4]; 3], w: [f64; 3], m: V3) -> Option<V3> {
    let t = [0, 1, 2].map(|k| w[0] * f64::from(frame[0][k]) + w[1] * f64::from(frame[1][k]) + w[2] * f64::from(frame[2][k]));
    let t = unit(sub(t, [n[0] * dot(n, t), n[1] * dot(n, t), n[2] * dot(n, t)]))?;
    let hand = if frame[0][3] < 0.0 { -1.0 } else { 1.0 };
    let b = cross(n, t).map(|v| v * hand);
    unit([0, 1, 2].map(|k| t[k] * m[0] + b[k] * m[1] + n[k] * m[2]))
}

/// Per corner of each triangle (`corners`, with their shading normals and texture coordinates in `tris`), the
/// tangent along increasing u and the handedness of the bitangent along the image's up, as MikkTSpace builds them:
/// each triangle's (∂p/∂u, ∂p/∂v) from its corners and texture coordinates, normalised, summed with the angle at each
/// corner over the corners that share a place, texture point, normal and handedness, then made square to the
/// corner's normal.
fn tangent_frames(corners: &[[V3; 3]], tris: &[Tri]) -> Vec<[[f32; 4]; 3]> {
    use std::collections::HashMap;
    // each triangle's tangent and bitangent (the image's up is −v: texture rows run down)
    let face: Vec<Option<(V3, V3)>> = corners
        .iter()
        .zip(tris)
        .map(|(c, t)| {
            let (e1, e2) = (sub(c[1], c[0]), sub(c[2], c[0]));
            let (du1, dv1) = (t.uv[1][0] - t.uv[0][0], -(t.uv[1][1] - t.uv[0][1]));
            let (du2, dv2) = (t.uv[2][0] - t.uv[0][0], -(t.uv[2][1] - t.uv[0][1]));
            let r = du1 * dv2 - du2 * dv1;
            if r.abs() <= 1e-12 || r.is_nan() {
                return None;
            }
            let tu = [0, 1, 2].map(|k| (e1[k] * dv2 - e2[k] * dv1) / r);
            let tv = [0, 1, 2].map(|k| (e2[k] * du1 - e1[k] * du2) / r);
            Some((unit(tu)?, unit(tv)?))
        })
        .collect();
    let key = |p: V3, uv: P2, n: V3, hand: bool| -> [u64; 9] {
        let b = |v: f64| (if v == 0.0 { 0.0 } else { v }).to_bits();
        // normals to about 1e-5, so the same normal computed twice still matches
        let q = |v: f64| (v * 1e5).round().to_bits();
        [b(p[0]), b(p[1]), b(p[2]), b(uv[0]), b(uv[1]), q(n[0]), q(n[1]), q(n[2]), u64::from(hand)]
    };
    let hand_of = |n: V3, f: (V3, V3)| dot(cross(n, f.0), f.1) >= 0.0;
    let mut sums: HashMap<[u64; 9], (V3, V3)> = HashMap::new();
    for ((c, t), f) in corners.iter().zip(tris).zip(&face) {
        let Some(f) = f else { continue };
        for k in 0..3 {
            let (a, b) = (sub(c[(k + 1) % 3], c[k]), sub(c[(k + 2) % 3], c[k]));
            let angle = match (unit(a), unit(b)) {
                (Some(a), Some(b)) => dot(a, b).clamp(-1.0, 1.0).acos(),
                _ => 0.0,
            };
            let e = sums.entry(key(c[k], t.uv[k], t.normals[k], hand_of(t.normals[k], *f))).or_insert(([0.0; 3], [0.0; 3]));
            for j in 0..3 {
                e.0[j] += f.0[j] * angle;
                e.1[j] += f.1[j] * angle;
            }
        }
    }
    corners
        .iter()
        .zip(tris)
        .zip(&face)
        .map(|((c, t), f)| {
            std::array::from_fn(|k| {
                let n = t.normals[k];
                let Some(f) = f else { return [0.0; 4] };
                let (tu, tv) = sums.get(&key(c[k], t.uv[k], n, hand_of(n, *f))).copied().unwrap_or(*f);
                let tu = unit(sub(tu, n.map(|v| v * dot(n, tu)))).or_else(|| unit(sub(f.0, n.map(|v| v * dot(n, f.0))))).unwrap_or(super::basis(n).0);
                let hand = if dot(cross(n, tu), tv) < 0.0 { -1.0 } else { 1.0 };
                [tu[0] as f32, tu[1] as f32, tu[2] as f32, hand]
            })
        })
        .collect()
}

/// A triangle's corners, and per corner its shading normal and UV.
pub(crate) type Corners = ([V3; 3], ([V3; 3], [P2; 3]));

/// The triangles of face `f`: corners, and per corner its shading normal and UV. A convex face with one
/// contour is a fan; anything else (holes, concave outlines) is triangulated in its plane.
pub(crate) fn triangles(f: &crate::Face, smooth: Option<&Vec<Vec<V3>>>) -> Vec<Corners> {
    let normal_of = |ri: usize, vi: usize| smooth.and_then(|s| s.get(ri)).and_then(|r| r.get(vi)).copied().unwrap_or(f.normal);
    let uv_of = |ri: usize, vi: usize| f.uv.get(ri).and_then(|r| r.get(vi)).copied().unwrap_or([0.0, 0.0]);
    let mut out = Vec::new();
    let Some(first) = f.contours.first() else { return out };
    if first.len() < 3 {
        return out;
    }
    let n = unit(newell(first)).unwrap_or(f.normal);
    let (ax, ay) = super::basis(n);
    let flat = |p: &V3| -> P2 { [dot(*p, ax), dot(*p, ay)] };
    let convex = |c: &[V3]| {
        let q: Vec<P2> = c.iter().map(flat).collect();
        let m = q.len();
        let mut sign = 0.0;
        (0..m).all(|i| {
            let (a, b, c) = (q[i], q[(i + 1) % m], q[(i + 2) % m]);
            let z = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            if z.abs() < 1e-12 {
                return true;
            }
            if sign == 0.0 {
                sign = z.signum();
            }
            z.signum() == sign
        })
    };
    if f.contours.len() == 1 && convex(first) {
        for k in 1..first.len() - 1 {
            out.push((
                [first[0], first[k], first[k + 1]],
                ([normal_of(0, 0), normal_of(0, k), normal_of(0, k + 1)], [uv_of(0, 0), uv_of(0, k), uv_of(0, k + 1)]),
            ));
        }
        return out;
    }
    // in the face's plane: a constrained triangulation of its outlines, the triangles inside kept (even-odd)
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    let mut at: Vec<Option<(usize, usize)>> = Vec::new();
    let rings: Vec<Vec<P2>> = f.contours.iter().map(|c| c.iter().map(flat).collect()).collect();
    for (ri, ring) in rings.iter().enumerate() {
        let mut handles = Vec::new();
        for (vi, q) in ring.iter().enumerate() {
            let Ok(h) = cdt.insert(Point2::new(q[0], q[1])) else { continue };
            if h.index() >= at.len() {
                at.resize(h.index() + 1, None);
            }
            at[h.index()].get_or_insert((ri, vi));
            handles.push(h);
        }
        for k in 0..handles.len() {
            let (a, b) = (handles[k], handles[(k + 1) % handles.len()]);
            if a != b {
                cdt.add_constraint_and_split(a, b, |p| p);
            }
        }
    }
    let plane = dot(first[0], n);
    let filled = |q: P2| rings.iter().filter(|r| inside(q, r)).count() % 2 == 1;
    for face in cdt.inner_faces() {
        let vs = face.vertices();
        let q = vs.map(|v| [v.position().x, v.position().y]);
        if !filled([(q[0][0] + q[1][0] + q[2][0]) / 3.0, (q[0][1] + q[1][1] + q[2][1]) / 3.0]) {
            continue;
        }
        let corner = |i: usize| -> (V3, V3, P2) {
            let p = [0, 1, 2].map(|k| ax[k] * q[i][0] + ay[k] * q[i][1] + n[k] * plane);
            match at.get(vs[i].fix().index()).copied().flatten() {
                Some((ri, vi)) => (f.contours[ri][vi], normal_of(ri, vi), uv_of(ri, vi)),
                // a point where crossing outlines were split: on the plane, the face's normal
                None => (p, f.normal, [0.0, 0.0]),
            }
        };
        let (a, b, c) = (corner(0), corner(1), corner(2));
        out.push(([a.0, b.0, c.0], ([a.1, b.1, c.1], [a.2, b.2, c.2])));
    }
    out
}
