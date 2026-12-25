//! Looking at a solid: the camera ([`Camera`]), the lights ([`Lighting`], [`shade`]) and the
//! visible faces in paint order ([`draw`]).

use crate::material::{Material, shade_material};
use crate::{MapArt, Mesh, P2, Part, V3, dot, sub, unit};

/// How the solid is turned and projected. Angles are degrees about the solid's centre, applied
/// X, then Y, then Z. `perspective` is the field of view in degrees (0 draws without perspective;
/// at most 160).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub perspective: f64,
}

impl Default for Camera {
    /// A slightly turned front view: the face, its top and one side show.
    fn default() -> Self {
        Camera { x: -18.0, y: -26.0, z: 8.0, perspective: 0.0 }
    }
}

impl Camera {
    pub(crate) fn matrix(&self) -> [[f64; 3]; 3] {
        let f = |a: f64| if a.is_finite() { a.to_radians() } else { 0.0 };
        let (sx, cx) = f(self.x).sin_cos();
        let (sy, cy) = f(self.y).sin_cos();
        let (sz, cz) = f(self.z).sin_cos();
        let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
        let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        mul(rz, mul(ry, rx))
    }

    /// This camera with the solid first spun `degrees` about its own vertical axis (before the camera's turn: a
    /// turntable, the tilt staying put as it goes round), as the same three angles: the rotation Rz·Ry·Rx·Rspin read
    /// back as Rz·Ry·Rx (y = asin(−m₂₀), x = atan2(m₂₁, m₂₂), z = atan2(m₁₀, m₀₀)).
    pub fn spun(self, degrees: f64) -> Camera {
        self.spun_about(degrees, false)
    }

    /// [`Self::spun`] about the solid's vertical axis (y), or with `page` about the page's normal (z): solids
    /// resting on the page turn on it, their shadows on the page turning with them.
    pub fn spun_about(self, degrees: f64, page: bool) -> Camera {
        if !degrees.is_finite() || degrees == 0.0 {
            return self;
        }
        let (s, c) = degrees.to_radians().sin_cos();
        let spin = if page { [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]] } else { [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]] };
        let m = mul(self.matrix(), spin);
        let y = (-m[2][0]).clamp(-1.0, 1.0).asin();
        let (x, z) = if m[2][0].abs() < 1.0 - 1e-9 {
            (m[2][1].atan2(m[2][2]), m[1][0].atan2(m[0][0]))
        } else {
            // looking straight along the spin axis: x and z turn about the same axis; all of it in x
            ((-m[1][2]).atan2(m[1][1]), 0.0)
        };
        Camera { x: x.to_degrees(), y: y.to_degrees(), z: z.to_degrees(), perspective: self.perspective }
    }
}

/// A camera fixed on a centre: turns points about it and projects them to the art plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projector {
    pub(crate) center: V3,
    pub(crate) m: [[f64; 3]; 3],
    /// The eye's distance from the centre (perspective), or `None`.
    pub(crate) eye: Option<f64>,
}

impl Projector {
    /// `p` turned and projected: its place in the art plane and its depth (larger is nearer).
    pub fn project(&self, p: V3) -> (P2, f64) {
        let c = self.center;
        let q = apply(&self.m, sub(p, c));
        let s = match self.eye {
            Some(d) => d / (d - q[2]).max(1e-6),
            None => 1.0,
        };
        ([c[0] + q[0] * s, c[1] + q[1] * s], q[2])
    }

    /// `p` turned about the centre, relative to it (view space: x right, y down, z towards the viewer).
    pub(crate) fn in_view(&self, p: V3) -> V3 {
        apply(&self.m, sub(p, self.center))
    }

    /// A direction in the solid's space turned into view space.
    pub(crate) fn turn(&self, v: V3) -> V3 {
        apply(&self.m, v)
    }

    /// How much a view-space point at depth `z` is enlarged on the page (1 without perspective).
    pub fn scale_at(&self, z: f64) -> f64 {
        match self.eye {
            Some(d) => d / (d - z).max(1e-6),
            None => 1.0,
        }
    }

    /// The page point of view-space point `q`.
    pub(crate) fn page(&self, q: V3) -> P2 {
        let s = self.scale_at(q[2]);
        [self.center[0] + q[0] * s, self.center[1] + q[1] * s]
    }
}

impl Camera {
    /// A direction fixed to the viewer (a light's) in the solid's own space: the camera's turn undone.
    pub fn to_object(&self, v: V3) -> V3 {
        let m = self.matrix();
        [
            m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
            m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
            m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
        ]
    }

    /// The projection of a solid centred at `center` whose bounding sphere has diameter `size`:
    /// with perspective, the eye stands far enough that the solid fills the field of view.
    pub fn projector(&self, center: V3, size: f64) -> Projector {
        let fov = if self.perspective.is_finite() { self.perspective.clamp(0.0, 160.0) } else { 0.0 };
        let size = if size.is_finite() { size.max(1e-6) } else { 1.0 };
        let eye = (fov > 0.0).then(|| (size / 2.0) / (fov.to_radians() / 2.0).tan() + size / 2.0);
        Projector { center, m: self.matrix(), eye }
    }
}

fn mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

fn apply(m: &[[f64; 3]; 3], p: V3) -> V3 {
    [dot(m[0], p), dot(m[1], p), dot(m[2], p)]
}

/// A directional light, fixed relative to the viewer. `dir` points from the solid towards the
/// light (y down, z towards the viewer). Intensities are 0–1; `highlight_size` 0–1 (larger is a
/// broader, softer highlight).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub dir: V3,
    pub intensity: f64,
    pub highlight: f64,
    pub highlight_size: f64,
    pub color: [f64; 3],
}

impl Default for Light {
    /// White, from the upper left in front.
    fn default() -> Self {
        Light { dir: [-0.45, -0.55, 0.7], intensity: 1.0, highlight: 0.6, highlight_size: 0.9, color: [1.0; 3] }
    }
}

/// The lights on a solid, and how much of its colour shows where no light reaches (`ambient`, 0–1).
#[derive(Clone, Debug, PartialEq)]
pub struct Lighting {
    pub ambient: f64,
    pub lights: Vec<Light>,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting { ambient: 0.5, lights: vec![Light::default()] }
    }
}

/// The colour (RGB, 0–1) of a surface of colour `base` with normal `n`, seen from direction `view`
/// (both towards the viewer side, unit length): ambient plus diffuse light scale the colour, and
/// each light adds its highlight on top.
pub fn shade(base: [f64; 3], n: V3, view: V3, lighting: &Lighting) -> [f64; 3] {
    let amb = clamp01(lighting.ambient);
    let mut diffuse = [0.0; 3];
    let mut spec = [0.0; 3];
    for l in &lighting.lights {
        let Some(dir) = unit(l.dir) else { continue };
        let ndl = dot(n, dir).max(0.0);
        let intensity = clamp01(l.intensity);
        // a broader highlight is a lower Blinn–Phong exponent
        let size = clamp01(l.highlight_size);
        let shininess = 4.0 + (1.0 - size).powi(2) * 400.0 + (1.0 - size) * 40.0;
        let h = unit([dir[0] + view[0], dir[1] + view[1], dir[2] + view[2]]).unwrap_or(view);
        let s = if ndl > 0.0 { clamp01(l.highlight) * dot(n, h).max(0.0).powf(shininess) } else { 0.0 };
        for k in 0..3 {
            let c = clamp01(l.color[k]);
            diffuse[k] += intensity * ndl * c;
            spec[k] += s * c;
        }
    }
    let mut out = [0.0; 3];
    for k in 0..3 {
        out[k] = clamp01(clamp01(base[k]) * (amb + (1.0 - amb) * diffuse[k].min(1.0)) + spec[k]);
    }
    out
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// A face as drawn: its contours projected to the art plane (fill them even-odd), its shaded
/// colour, its part and its depth (larger is nearer).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnFace {
    pub contours: Vec<Vec<P2>>,
    pub rgb: [f64; 3],
    pub part: Part,
    pub depth: f64,
    /// With smooth shading: the colour at each vertex (same shape as `contours`).
    pub vertex_rgb: Option<Vec<Vec<[f64; 3]>>>,
    /// The face's opacity (1 for opaque materials).
    pub alpha: f64,
    /// With smooth shading: the opacity at each vertex.
    pub vertex_alpha: Option<Vec<Vec<f64>>>,
    /// Map Art on the face before it (not a face of the solid): drawn without a seam hairline.
    pub mapped: bool,
    /// For mapped art on a face that isn't convex (a cap): the face's outline, which clips it (fill
    /// even-odd).
    pub clip: Option<Vec<Vec<P2>>>,
    /// The face of the mesh it draws (its index in [`crate::Mesh::faces`]); `None` for mapped art.
    pub face: Option<usize>,
}

/// A linear gradient across a face: from `start` (colour `from`) to `end` (colour `to`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceGradient {
    pub start: P2,
    pub end: P2,
    pub from: [f64; 3],
    pub to: [f64; 3],
    /// The opacity at `start` and at `end`.
    pub from_alpha: f64,
    pub to_alpha: f64,
}

impl DrawnFace {
    /// The linear gradient that best fits the vertex colours and opacities (least squares over the
    /// face), or `None` without vertex colours or when neither changes visibly across the face (fill
    /// it with [`Self::rgb`] at [`Self::alpha`]).
    pub fn gradient(&self) -> Option<FaceGradient> {
        let cols = self.vertex_rgb.as_ref()?;
        let alphas: Vec<f64> = match &self.vertex_alpha {
            Some(v) => v.iter().flatten().copied().collect(),
            None => vec![self.alpha; cols.iter().map(Vec::len).sum()],
        };
        let pts: Vec<(P2, [f64; 4])> = self
            .contours
            .iter()
            .flatten()
            .copied()
            .zip(cols.iter().flatten().copied().zip(alphas))
            .map(|(p, (c, a))| (p, [c[0], c[1], c[2], a]))
            .collect();
        let n = pts.len() as f64;
        if pts.len() < 3 {
            return None;
        }
        let m = pts.iter().fold([0.0; 2], |a, (p, _)| [a[0] + p[0] / n, a[1] + p[1] / n]);
        let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
        for (p, _) in &pts {
            let (x, y) = (p[0] - m[0], p[1] - m[1]);
            sxx += x * x;
            sxy += x * y;
            syy += y * y;
        }
        let det = sxx * syy - sxy * sxy;
        if !det.is_finite() || det.abs() <= 1e-12 {
            return None;
        }
        // per channel (red, green, blue, opacity): c ≈ mean + gx·(x − mx) + gy·(y − my)
        let mut mean = [0.0; 4];
        let mut g = [[0.0; 2]; 4];
        for k in 0..4 {
            let (mut sxc, mut syc, mut mc) = (0.0, 0.0, 0.0);
            for (p, c) in &pts {
                let (x, y) = (p[0] - m[0], p[1] - m[1]);
                sxc += x * c[k];
                syc += y * c[k];
                mc += c[k] / n;
            }
            mean[k] = mc;
            g[k] = [(syy * sxc - sxy * syc) / det, (sxx * syc - sxy * sxc) / det];
        }
        // the direction in which brightness and opacity change most
        let w = [0.3, 0.59, 0.11, 0.6];
        let d = [(0..4).map(|k| w[k] * g[k][0]).sum::<f64>(), (0..4).map(|k| w[k] * g[k][1]).sum::<f64>()];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if !l.is_finite() || l <= 1e-12 {
            return None;
        }
        let d = [d[0] / l, d[1] / l];
        let ts = pts.iter().map(|(p, _)| (p[0] - m[0]) * d[0] + (p[1] - m[1]) * d[1]);
        let (t0, t1) = ts.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| (a.min(t), b.max(t)));
        let at = |t: f64| -> [f64; 4] {
            let mut c = [0.0; 4];
            for k in 0..4 {
                c[k] = (mean[k] + (g[k][0] * d[0] + g[k][1] * d[1]) * t).clamp(0.0, 1.0);
            }
            c
        };
        let (from, to) = (at(t0), at(t1));
        // under half a level of 8-bit colour and opacity across the face: a flat fill looks the same
        if (0..4).all(|k| (from[k] - to[k]).abs() < 0.5 / 255.0) {
            return None;
        }
        Some(FaceGradient {
            start: [m[0] + d[0] * t0, m[1] + d[1] * t0],
            end: [m[0] + d[0] * t1, m[1] + d[1] * t1],
            from: [from[0], from[1], from[2]],
            to: [to[0], to[1], to[2]],
            from_alpha: from[3],
            to_alpha: to[3],
        })
    }
}

/// The visible faces of `mesh` seen through `camera`, lit by `lighting`, coloured `base`, in paint
/// order (back to front). A closed solid hides the faces turned away from the viewer; an open
/// surface shows its inside lit as its outside. The extrusion's caps are painted after its walls:
/// the walls lie behind the plane of the cap that faces the viewer, so they never cover it.
pub fn draw(mesh: &Mesh, camera: &Camera, lighting: &Lighting, base: [f64; 3]) -> Vec<DrawnFace> {
    draw_about(mesh, camera, lighting, base, None)
}

/// [`draw`] about a given `pivot` (centre and size) instead of the solid's own: solids drawn
/// about the same pivot turn together, like one object (a logo's letters on its plate).
pub fn draw_about(mesh: &Mesh, camera: &Camera, lighting: &Lighting, base: [f64; 3], pivot: Option<(V3, f64)>) -> Vec<DrawnFace> {
    draw_with(mesh, camera, lighting, base, pivot, &Material::default())
}

/// [`draw_about`] for a solid made of `material`. A transparent material keeps the faces turned
/// away (its far side, seen through the near one, fainter) and paints everything back to front.
pub fn draw_with(mesh: &Mesh, camera: &Camera, lighting: &Lighting, base: [f64; 3], pivot: Option<(V3, f64)>, material: &Material) -> Vec<DrawnFace> {
    draw_mapped(mesh, camera, lighting, base, pivot, material, &[])
}

/// [`draw_with`] with art mapped onto the faces ([`MapArt`]): each face's pieces follow it in paint
/// order (in its depth slot), so whatever covers the face covers its art.
pub fn draw_mapped(
    mesh: &Mesh,
    camera: &Camera,
    lighting: &Lighting,
    base: [f64; 3],
    pivot: Option<(V3, f64)>,
    material: &Material,
    maps: &[MapArt],
) -> Vec<DrawnFace> {
    draw_mapped_with(mesh, camera, lighting, base, pivot, material, &crate::map::map_pieces(mesh, maps))
}

/// [`draw_mapped`] with the art already laid on the mesh ([`crate::map_pieces`]): keep the pieces while
/// only the camera moves, and each view just projects and shades them.
pub fn draw_mapped_with(
    mesh: &Mesh,
    camera: &Camera,
    lighting: &Lighting,
    base: [f64; 3],
    pivot: Option<(V3, f64)>,
    material: &Material,
    laid: &crate::map::MapPieces,
) -> Vec<DrawnFace> {
    draw_window(mesh, camera, lighting, base, pivot, material, laid, None)
}

/// A part of the page to draw: faces that don't reach it are left out before anything is worked out for them.
/// `reach` is the farthest any corner of a face of the mesh lies from the face's first corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub lo: P2,
    pub hi: P2,
    pub reach: f64,
}

impl Window {
    /// Could a face whose first corner is drawn at `q`, enlarged there by `scale`, reach the window?
    pub fn near(&self, q: P2, scale: f64) -> bool {
        // (perspective enlarges a nearer corner of the face more than its first: doubled to be sure)
        let r = 2.0 * self.reach * scale.max(1.0);
        (0..2).all(|k| q[k] + r >= self.lo[k] && q[k] - r <= self.hi[k])
    }
}

/// A triangle of a face as drawn: its corners on the page and their colours (sRGB, 0–1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceTriangle {
    pub at: [P2; 3],
    pub rgb: [[f32; 3]; 3],
}

/// The faces [`draw_with`] gives, as triangles in the same order with the same colours, without a path for each: what the
/// canvas draws many times a second. `None` for a solid that needs more than that: a see-through one, one whose faces are
/// put in order one by one, or one with faces that aren't triangles or four-sided (an extrusion's caps).
pub fn draw_triangles(
    mesh: &Mesh,
    camera: &Camera,
    lighting: &Lighting,
    base: [f64; 3],
    pivot: Option<(V3, f64)>,
    material: &Material,
) -> Option<Vec<FaceTriangle>> {
    if material.see_through() || mesh.concave {
        return None;
    }
    let (center, size) = pivot.filter(|(c, s)| c.iter().all(|v| v.is_finite()) && s.is_finite() && *s > 0.0).unwrap_or((mesh.center(), mesh.size()));
    let pr = camera.projector(center, size);
    // (rank and depth to order by, the triangle, and a four-sided face's second one)
    type Placed = (u8, f64, FaceTriangle, Option<FaceTriangle>);
    let parts = crate::in_stretches(mesh.faces.len(), 1500, &|stretch: std::ops::Range<usize>| -> Option<Vec<Placed>> {
        let mut out = Vec::with_capacity(stretch.len() / 2);
        for (fi, f) in stretch.clone().zip(mesh.faces.get(stretch.clone())?) {
            let [ring] = f.contours.as_slice() else { return None };
            let sides = ring.len();
            if !(3..=4).contains(&sides) {
                return None;
            }
            let n = apply(&pr.m, f.normal);
            let view = match pr.eye {
                Some(d) => unit(sub([0.0, 0.0, d], apply(&pr.m, sub(ring[0], pr.center)))).unwrap_or([0.0, 0.0, 1.0]),
                None => [0.0, 0.0, 1.0],
            };
            let facing = dot(n, view);
            if mesh.closed && facing <= 1e-9 {
                continue;
            }
            let turned = |v: V3| if facing < 0.0 { [-v[0], -v[1], -v[2]] } else { v };
            let (mut at, mut depth) = ([[0.0; 2]; 4], 0.0);
            for (p, q) in at.iter_mut().zip(ring) {
                let (s, z) = pr.project(*q);
                *p = s;
                depth += z / sides as f64;
            }
            let colors = mesh.vertex_colors.get(fi).and_then(|r| r.first());
            let mean = || {
                colors.map_or(base, |c| {
                    let n = c.len().max(1) as f64;
                    [0, 1, 2].map(|k| c.iter().map(|c| c[k]).sum::<f64>() / n)
                })
            };
            let lit = |n: V3, b: [f64; 3]| shade_material(b, n, view, lighting, material).0.map(|v| v as f32);
            let mut rgb = [[0.0f32; 3]; 4];
            match mesh.vertex_normals.get(fi).and_then(|r| r.first()) {
                Some(normals) => {
                    for (k, (c, vn)) in rgb.iter_mut().zip(normals).enumerate() {
                        let b = colors.and_then(|c| c.get(k)).copied().unwrap_or_else(mean);
                        *c = lit(turned(apply(&pr.m, *vn)), b);
                    }
                }
                None => rgb = [lit(turned(n), mean()); 4],
            }
            let tri = |a: usize, b: usize, c: usize| FaceTriangle { at: [at[a], at[b], at[c]], rgb: [rgb[a], rgb[b], rgb[c]] };
            let rank = u8::from(mesh.closed && matches!(f.part, Part::Front | Part::Back));
            out.push((rank, depth, tri(0, 1, 2), (sides == 4).then(|| tri(0, 2, 3))));
        }
        Some(out)
    });
    let parts: Vec<Vec<Placed>> = parts.into_iter().collect::<Option<_>>()?;
    let placed: Vec<&Placed> = parts.iter().flatten().collect();
    let mut order: Vec<(u8, f64, u32)> = placed.iter().enumerate().map(|(i, p)| (p.0, p.1, i as u32)).collect();
    order.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    Some(order.iter().filter_map(|(_, _, i)| placed.get(*i as usize)).flat_map(|p| std::iter::once(p.2).chain(p.3)).collect())
}

/// What one stretch of a mesh's faces draws: the pieces with their rank, the face each belongs to, and (faces put in
/// order one by one) the faces' corners.
struct Stretch {
    out: Vec<(u8, DrawnFace)>,
    owner: Vec<usize>,
    corners: Vec<(usize, [[f64; 3]; 3])>,
}

/// [`draw_mapped_with`], only the faces that reach `window` (their colours, shading and order as in the whole picture).
#[allow(clippy::too_many_arguments)]
pub fn draw_window(
    mesh: &Mesh,
    camera: &Camera,
    lighting: &Lighting,
    base: [f64; 3],
    pivot: Option<(V3, f64)>,
    material: &Material,
    laid: &crate::map::MapPieces,
    window: Option<&Window>,
) -> Vec<DrawnFace> {
    let see_through = material.see_through();
    let (center, size) = pivot.filter(|(c, s)| c.iter().all(|v| v.is_finite()) && s.is_finite() && *s > 0.0).unwrap_or((mesh.center(), mesh.size()));
    let pr = camera.projector(center, size);
    let (c, m, eye) = (pr.center, pr.m, pr.eye);
    let project = |p: V3| pr.project(p);
    // a concave solid, or a small scene member ([`crate::model::ORDERED_FACES`]), open or closed: ordered face by face
    let ordered = mesh.concave && !see_through;
    // each face's corners on the page with their depths, for ordering triangles where their pictures overlap
    let mut corners: Vec<Option<[[f64; 3]; 3]>> = if ordered { vec![None; mesh.faces.len()] } else { vec![] };
    // the faces are worked out on several threads, each a stretch of them: a large solid turns in a few milliseconds
    let parts = crate::in_stretches(mesh.faces.len(), 1500, &|stretch: std::ops::Range<usize>| {
        let mut part = Stretch { out: Vec::with_capacity(if window.is_some() { 32 } else { stretch.len() }), owner: vec![], corners: vec![] };
        for (fi, f) in stretch.clone().zip(mesh.faces.get(stretch.clone()).unwrap_or_default()) {
            let Some(first) = f.contours.first().and_then(|c| c.first()) else { continue };
            if let Some(w) = window {
                let (q, z) = project(*first);
                if !w.near(q, pr.scale_at(z)) {
                    continue;
                }
            }
            let n = apply(&m, f.normal);
            let p0 = apply(&m, sub(*first, c));
            let view = match eye {
                Some(d) => unit(sub([0.0, 0.0, d], p0)).unwrap_or([0.0, 0.0, 1.0]),
                None => [0.0, 0.0, 1.0],
            };
            let facing = dot(n, view);
            if mesh.closed && facing <= 1e-9 && !see_through {
                continue;
            }
            // the far side of a transparent solid shows dimmer through the near side
            let far = see_through && mesh.closed && facing < 0.0;
            let n = if facing < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
            let (mut sum, mut count) = (0.0, 0usize);
            let mut at: Vec<[f64; 3]> = vec![];
            let contours: Vec<Vec<P2>> = f
                .contours
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|p| {
                            let (q, z) = project(*p);
                            sum += z;
                            count += 1;
                            at.push([q[0], q[1], z]);
                            q
                        })
                        .collect()
                })
                .collect();
            if let Some(w) = window {
                // exactly: its picture's box and the window
                let miss = |k: usize| at.iter().all(|q| q[k] < w.lo[k]) || at.iter().all(|q| q[k] > w.hi[k]);
                if miss(0) || miss(1) {
                    continue;
                }
            }
            if ordered && let [a, b, c] = at.as_slice() {
                part.corners.push((fi, [*a, *b, *c]));
            }
            let depth = sum / count.max(1) as f64;
            let rank = u8::from(!ordered && mesh.closed && !see_through && matches!(f.part, Part::Front | Part::Back));
            // a model with vertex colours: each face its own colour (its corners' mean), each vertex its own when smooth
            let colors = mesh.vertex_colors.get(fi);
            let face_base = colors.map_or(base, |rings| {
                let all: Vec<&[f64; 3]> = rings.iter().flatten().collect();
                let n = all.len().max(1) as f64;
                [0, 1, 2].map(|k| all.iter().map(|c| c[k]).sum::<f64>() / n)
            });
            let lit = |vn: V3, b: [f64; 3]| {
                let (c, a) = shade_material(b, vn, view, lighting, material);
                (c, if far { a * 0.55 } else { a })
            };
            // smooth shading: each vertex lit with its own normal, turned to the viewer's side like the face's
            let vertex_rgb = mesh.vertex_normals.get(fi).map(|rings| {
                rings
                    .iter()
                    .enumerate()
                    .map(|(ri, ring)| {
                        ring.iter()
                            .enumerate()
                            .map(|(vi, vn)| {
                                let vn = apply(&m, *vn);
                                let vn = if facing < 0.0 { [-vn[0], -vn[1], -vn[2]] } else { vn };
                                let b = colors.and_then(|c| c.get(ri)).and_then(|r| r.get(vi)).copied().unwrap_or(face_base);
                                lit(vn, b)
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            });
            let (rgb, alpha) = lit(n, face_base);
            let (vertex_rgb, vertex_alpha) = match vertex_rgb {
                Some(v) => (
                    Some(v.iter().map(|r| r.iter().map(|(c, _)| *c).collect()).collect()),
                    Some(v.iter().map(|r| r.iter().map(|(_, a)| *a).collect()).collect()),
                ),
                None => (None, None),
            };
            // the art mapped onto it: right after it (the sort below keeps equal keys in order)
            let pieces: &[crate::map::Piece] = laid.faces.get(fi).map_or(&[], Vec::as_slice);
            let host = (!pieces.is_empty()).then(|| contours.clone());
            // art covering all of the face, opaque, hides it: only the art is drawn
            let hidden = !see_through && pieces.first().is_some_and(|p| p.covers && p.alpha >= 1.0);
            if !hidden {
                part.out.push((
                    rank,
                    DrawnFace { contours, rgb, alpha, part: f.part, depth, vertex_rgb, vertex_alpha, mapped: false, clip: None, face: Some(fi) },
                ));
                part.owner.push(fi);
            }
            // art is lit like a printed (plastic) surface, opaque whatever the solid's material
            let ink = Material::default();
            let turn = |vn: V3| {
                let vn = apply(&m, vn);
                if facing < 0.0 { [-vn[0], -vn[1], -vn[2]] } else { vn }
            };
            for piece in pieces {
                let contours: Vec<Vec<P2>> = piece.contours.iter().map(|ring| ring.iter().map(|p| project(*p).0).collect()).collect();
                let alpha = if far { piece.alpha * 0.55 } else { piece.alpha };
                let (rgb, vertex_rgb) = if !piece.shade {
                    (piece.rgb, None)
                } else if let Some(normals) = &piece.normals {
                    let cols: Vec<Vec<[f64; 3]>> = normals
                        .iter()
                        .map(|ring| ring.iter().map(|vn| shade_material(piece.rgb, turn(*vn), view, lighting, &ink).0).collect())
                        .collect();
                    let n = cols.iter().map(Vec::len).sum::<usize>().max(1) as f64;
                    let mean = cols.iter().flatten().fold([0.0; 3], |a, c| [a[0] + c[0] / n, a[1] + c[1] / n, a[2] + c[2] / n]);
                    (mean, Some(cols))
                } else {
                    (shade_material(piece.rgb, n, view, lighting, &ink).0, None)
                };
                let vertex_alpha = vertex_rgb.as_ref().map(|v: &Vec<Vec<[f64; 3]>>| v.iter().map(|r| vec![alpha; r.len()]).collect());
                let clip = if piece.clipped { host.clone() } else { None };
                part.out
                    .push((rank, DrawnFace { contours, rgb, alpha, part: f.part, depth, vertex_rgb, vertex_alpha, mapped: true, clip, face: None }));
                part.owner.push(fi);
            }
        }
        part
    });
    let count = parts.iter().map(|p| p.out.len()).sum();
    let mut out: Vec<(u8, DrawnFace)> = Vec::with_capacity(count);
    // the face each drawn piece belongs to
    let mut owner: Vec<usize> = Vec::with_capacity(count);
    for mut p in parts {
        out.append(&mut p.out);
        owner.append(&mut p.owner);
        for (fi, c) in p.corners {
            if let Some(slot) = corners.get_mut(fi) {
                *slot = Some(c);
            }
        }
    }
    if ordered {
        let place = behind_first(mesh, &out, &owner, &corners);
        let mut keyed: Vec<(usize, usize, DrawnFace)> = out.into_iter().zip(owner).enumerate().map(|(i, ((_, f), o))| (place[&o], i, f)).collect();
        keyed.sort_by_key(|k| (k.0, k.1));
        return keyed.into_iter().map(|(_, _, f)| f).collect();
    }
    // (the order worked out on the keys alone: a drawn face is large to move about)
    let mut order: Vec<(u8, f64, usize)> = out.iter().enumerate().map(|(i, (rank, f))| (*rank, f.depth, i)).collect();
    order.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut faces: Vec<Option<DrawnFace>> = out.into_iter().map(|(_, f)| Some(f)).collect();
    order.into_iter().filter_map(|(_, _, i)| faces.get_mut(i).and_then(Option::take)).collect()
}

/// The order to paint a concave solid's visible faces in (their place by face index), farthest first. Where two faces'
/// pictures overlap, the farther is painted first: for two triangles, the one farther at a point of their overlap
/// (`corners`: each face's corners on the page with their depths); for other faces of a closed solid, one lying wholly
/// behind the other's plane (Newell, Newell and Sancha's test). The rest go by depth, which also breaks any cycle.
fn behind_first(
    mesh: &Mesh,
    drawn: &[(u8, DrawnFace)],
    owner: &[usize],
    corners: &[Option<[[f64; 3]; 3]>],
) -> std::collections::HashMap<usize, usize> {
    use std::collections::{BinaryHeap, HashMap};
    // each visible face once (by its place k among them): its depth and the box round its picture
    let mut faces: Vec<usize> = vec![];
    let mut depths: Vec<f64> = vec![];
    let mut boxes: Vec<[f64; 4]> = vec![];
    let mut at: HashMap<usize, usize> = HashMap::with_capacity(drawn.len());
    for ((_, d), &fi) in drawn.iter().zip(owner) {
        let b = d
            .contours
            .iter()
            .flatten()
            .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]);
        match at.get(&fi) {
            Some(&k) => boxes[k] = [boxes[k][0].min(b[0]), boxes[k][1].min(b[1]), boxes[k][2].max(b[2]), boxes[k][3].max(b[3])],
            None => {
                at.insert(fi, faces.len());
                faces.push(fi);
                depths.push(d.depth);
                boxes.push(b);
            }
        }
    }
    let n = faces.len();
    let tris: Vec<Option<[[f64; 3]; 3]>> = faces.iter().map(|fi| corners.get(*fi).copied().flatten()).collect();
    // all of `a`'s points on the far side of `b`'s plane (the viewer is on its normal's side)
    let behind = |a: usize, b: usize| {
        let (fa, fb) = (&mesh.faces[faces[a]], &mesh.faces[faces[b]]);
        let Some(p) = fb.contours.first().and_then(|c| c.first()) else { return false };
        let w = dot(fb.normal, *p);
        fa.contours.iter().flatten().all(|q| dot(fb.normal, *q) - w <= 1e-6)
    };
    let in_front = |a: usize, b: usize| {
        let (fa, fb) = (&mesh.faces[faces[a]], &mesh.faces[faces[b]]);
        let Some(p) = fb.contours.first().and_then(|c| c.first()) else { return false };
        let w = dot(fb.normal, *p);
        fa.contours.iter().flatten().all(|q| dot(fb.normal, *q) - w >= -1e-6)
    };
    // pairs whose pictures overlap, found by sweeping across x
    let mut by_x: Vec<usize> = (0..n).collect();
    by_x.sort_by(|a, b| boxes[*a][0].total_cmp(&boxes[*b][0]));
    let mut after: Vec<Vec<usize>> = vec![vec![]; n];
    let mut pending = vec![0usize; n];
    for (k, &a) in by_x.iter().enumerate() {
        let ba = boxes[a];
        for &b in &by_x[k + 1..] {
            let bb = boxes[b];
            if bb[0] >= ba[2] {
                break;
            }
            if bb[1] >= ba[3] || bb[3] <= ba[1] {
                continue;
            }
            // a before b, b before a, or neither (not overlapping, coplanar, or straddling: depth decides)
            let (a_first, b_first) = match (&tris[a], &tris[b]) {
                (Some(ta), Some(tb)) => match farther_where_overlapping(ta, tb) {
                    Some(true) => (true, false),
                    Some(false) => (false, true),
                    None => (false, false),
                },
                _ if mesh.closed => (behind(a, b) || in_front(b, a), behind(b, a) || in_front(a, b)),
                _ => (false, false),
            };
            match (a_first, b_first) {
                (true, false) => {
                    after[a].push(b);
                    pending[b] += 1;
                }
                (false, true) => {
                    after[b].push(a);
                    pending[a] += 1;
                }
                _ => {}
            }
        }
    }
    // farthest first among those with nothing left to wait for; when every one waits (a cycle), the farthest left
    #[derive(PartialEq)]
    struct Far(f64, usize);
    impl Eq for Far {}
    impl PartialOrd for Far {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Far {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
        }
    }
    let mut ready: BinaryHeap<Far> = (0..n).filter(|i| pending[*i] == 0).map(|i| Far(depths[i], i)).collect();
    let mut left: BinaryHeap<Far> = (0..n).map(|i| Far(depths[i], i)).collect();
    let mut done = vec![false; n];
    let mut place = HashMap::with_capacity(n);
    let mut next = 0usize;
    while next < n {
        let i = match ready.pop() {
            Some(Far(_, i)) if !done[i] => i,
            Some(_) => continue,
            None => loop {
                match left.pop() {
                    Some(Far(_, i)) if !done[i] => break Some(i),
                    Some(_) => {}
                    None => break None,
                }
            }
            .unwrap_or(n),
        };
        if i >= n {
            break;
        }
        done[i] = true;
        place.insert(faces[i], next);
        next += 1;
        for &j in &after[i] {
            pending[j] = pending[j].saturating_sub(1);
            if pending[j] == 0 && !done[j] {
                ready.push(Far(depths[j], j));
            }
        }
    }
    place
}

/// Whether triangle `a` is farther than `b` where their pictures overlap (corners: page x, y and depth, larger nearer),
/// read at the middle of the overlap; `None` where they don't overlap (or only along an edge) or are level there.
fn farther_where_overlapping(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> Option<bool> {
    let (overlap, len) = clip_triangle(a.map(|p| [p[0], p[1]]), &b.map(|p| [p[0], p[1]]));
    let overlap = &overlap[..len];
    if len < 3 {
        return None;
    }
    let area = (0..len)
        .map(|i| {
            let (p, q) = (overlap[i], overlap[(i + 1) % len]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0;
    if area < 1e-6 {
        return None;
    }
    let n = len as f64;
    let mid = [overlap.iter().map(|p| p[0]).sum::<f64>() / n, overlap.iter().map(|p| p[1]).sum::<f64>() / n];
    let (za, zb) = (depth_in(a, mid)?, depth_in(b, mid)?);
    if (za - zb).abs() < 1e-9 {
        return None;
    }
    Some(za < zb)
}

/// The depth of triangle `t` (corners: x, y, depth) over page point `p`, by its barycentric coordinates there.
fn depth_in(t: &[[f64; 3]; 3], p: P2) -> Option<f64> {
    let [a, b, c] = t;
    let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if d.abs() < 1e-12 {
        return None;
    }
    let l1 = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d;
    let l2 = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d;
    Some(l1 * a[2] + l2 * b[2] + (1.0 - l1 - l2) * c[2])
}

/// The triangle `poly` clipped to the triangle `tri` (Sutherland and Hodgman), either winding: at most 9 corners, in
/// a fixed buffer with their count (no allocation: it runs for every overlapping pair of faces).
fn clip_triangle(poly: [P2; 3], tri: &[P2; 3]) -> ([P2; 9], usize) {
    let cross = |a: P2, b: P2, p: P2| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let sign = if cross(tri[0], tri[1], tri[2]) < 0.0 { -1.0 } else { 1.0 };
    let mut cur = [[0.0; 2]; 9];
    cur[..3].copy_from_slice(&poly);
    let mut len = 3;
    for i in 0..3 {
        if len == 0 {
            break;
        }
        let (a, b) = (tri[i], tri[(i + 1) % 3]);
        let inside = |p: P2| sign * cross(a, b, p) >= 0.0;
        let cut = |p: P2, q: P2| {
            let (cp, cq) = (cross(a, b, p), cross(a, b, q));
            let t = cp / (cp - cq);
            [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
        };
        let mut out = [[0.0; 2]; 9];
        let mut m = 0;
        let mut push = |p: P2| {
            if m < 9 {
                out[m] = p;
                m += 1;
            }
        };
        let mut s = cur[len - 1];
        for &e in &cur[..len] {
            if inside(e) {
                if !inside(s) {
                    push(cut(s, e));
                }
                push(e);
            } else if inside(s) {
                push(cut(s, e));
            }
            s = e;
        }
        cur = out;
        len = m;
    }
    (cur, len)
}

#[cfg(test)]
mod spin_tests {
    use super::*;

    #[test]
    fn a_spun_camera_turns_the_solid_about_its_own_axis_and_keeps_the_tilt() {
        let tilted = Camera { x: -14.0, y: 20.0, z: 5.0, perspective: 24.0 };
        for deg in [0.0, 37.0, 135.0, 180.0, 290.0] {
            let spun = tilted.spun(deg);
            let (s, c) = f64::to_radians(deg).sin_cos();
            let expect = mul(tilted.matrix(), [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]);
            let got = spun.matrix();
            for i in 0..3 {
                for j in 0..3 {
                    assert!((got[i][j] - expect[i][j]).abs() < 1e-9, "{deg}°: {got:?} vs {expect:?}");
                }
            }
            // the solid's up axis keeps its tilt towards the viewer all the way round
            assert!((got[1][1] - tilted.matrix()[1][1]).abs() < 1e-9 && (got[2][1] - tilted.matrix()[2][1]).abs() < 1e-9);
            // spun about the page's normal, that normal keeps its direction (the page stays where it is)
            let on_page = tilted.spun_about(deg, true).matrix();
            let (sz, cz) = f64::to_radians(deg).sin_cos();
            let expect = mul(tilted.matrix(), [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]]);
            for i in 0..3 {
                for j in 0..3 {
                    assert!((on_page[i][j] - expect[i][j]).abs() < 1e-9, "page {deg}°");
                }
                assert!((on_page[i][2] - tilted.matrix()[i][2]).abs() < 1e-9);
            }
        }
    }
}

#[cfg(test)]
mod drawing_tests {
    use super::*;
    use crate::{Bevel, extrude_bevelled, inflate, revolve};

    fn solids() -> Vec<(Mesh, bool)> {
        let ring =
            |n: usize, r: f64| (0..n).map(|k| k as f64 * std::f64::consts::TAU / n as f64).map(|a| [r * a.cos(), r * a.sin()]).collect::<Vec<P2>>();
        let mut torus = revolve(&ring(24, 10.0), true, -30.0, 360.0, 90);
        torus.smooth(40.0);
        let cushion = inflate(&[ring(80, 60.0)], 30.0, true, 60);
        // (its caps have more than four sides)
        let coin = extrude_bevelled(&[ring(40, 50.0)], 12.0, true, Some(&Bevel::classic(3.0, 3.0)));
        vec![(torus, true), (cushion, true), (coin, false)]
    }

    #[test]
    fn triangles_are_the_drawn_faces_in_the_same_order_and_colours() {
        let lighting = Lighting::default();
        for (mesh, can) in solids() {
            for perspective in [0.0, 40.0] {
                let camera = Camera { x: -24.0, y: 31.0, z: 6.0, perspective };
                let tris = draw_triangles(&mesh, &camera, &lighting, [0.2, 0.5, 0.8], None, &Material::default());
                assert_eq!(tris.is_some(), can);
                let Some(tris) = tris else { continue };
                let faces = draw(&mesh, &camera, &lighting, [0.2, 0.5, 0.8]);
                let want: Vec<FaceTriangle> = faces
                    .iter()
                    .flat_map(|f| {
                        let (p, n) = (&f.contours[0], f.contours[0].len());
                        let rgb = |k: usize| f.vertex_rgb.as_ref().map_or(f.rgb, |c| c[0][k]).map(|v| v as f32);
                        (1..n - 1).map(|k| FaceTriangle { at: [p[0], p[k], p[k + 1]], rgb: [rgb(0), rgb(k), rgb(k + 1)] }).collect::<Vec<_>>()
                    })
                    .collect();
                assert_eq!(tris, want);
            }
        }
    }

    #[test]
    fn a_window_draws_the_faces_that_reach_it_as_the_whole_picture_does() {
        for (mesh, _) in solids() {
            let camera = Camera { x: -24.0, y: 31.0, z: 6.0, perspective: 30.0 };
            let all = draw(&mesh, &camera, &Lighting::default(), [0.2, 0.5, 0.8]);
            let c = mesh.center();
            let reach = mesh.faces.iter().map(|f| {
                let a = f.contours[0][0];
                f.contours.iter().flatten().map(|q| dot(sub(*q, a), sub(*q, a)).sqrt()).fold(0.0, f64::max)
            });
            let w = Window { lo: [c[0] + 5.0, c[1] - 20.0], hi: [c[0] + 30.0, c[1] + 4.0], reach: reach.fold(0.0, f64::max) };
            let seen = draw_window(
                &mesh,
                &camera,
                &Lighting::default(),
                [0.2, 0.5, 0.8],
                None,
                &Material::default(),
                &crate::map_pieces(&mesh, &[]),
                Some(&w),
            );
            let meets = |f: &&DrawnFace| {
                let pts = || f.contours.iter().flatten();
                (0..2).all(|k| pts().any(|q| q[k] >= w.lo[k]) && pts().any(|q| q[k] <= w.hi[k]))
            };
            assert_eq!(seen, all.iter().filter(meets).cloned().collect::<Vec<_>>());
            assert!(!seen.is_empty() && seen.len() < all.len());
        }
    }
}
