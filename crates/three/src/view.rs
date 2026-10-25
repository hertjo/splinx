//! Looking at a solid: the camera ([`Camera`]), the lights ([`Lighting`], [`shade`]) and the
//! visible faces in paint order ([`draw`]).

use crate::{Mesh, P2, Part, V3, dot, sub, unit};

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
    fn matrix(&self) -> [[f64; 3]; 3] {
        let f = |a: f64| if a.is_finite() { a.to_radians() } else { 0.0 };
        let (sx, cx) = f(self.x).sin_cos();
        let (sy, cy) = f(self.y).sin_cos();
        let (sz, cz) = f(self.z).sin_cos();
        let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
        let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        mul(rz, mul(ry, rx))
    }
}

/// A camera fixed on a centre: turns points about it and projects them to the art plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projector {
    center: V3,
    m: [[f64; 3]; 3],
    /// The eye's distance from the centre (perspective), or `None`.
    eye: Option<f64>,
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
}

impl Camera {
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
}

/// The visible faces of `mesh` seen through `camera`, lit by `lighting`, coloured `base`, in paint
/// order (back to front). A closed solid hides the faces turned away from the viewer; an open
/// surface shows its inside lit as its outside. The extrusion's caps are painted after its walls:
/// the walls lie behind the plane of the cap that faces the viewer, so they never cover it.
pub fn draw(mesh: &Mesh, camera: &Camera, lighting: &Lighting, base: [f64; 3]) -> Vec<DrawnFace> {
    let pr = camera.projector(mesh.center(), mesh.size());
    let (c, m, eye) = (pr.center, pr.m, pr.eye);
    let project = |p: V3| pr.project(p);
    let mut out: Vec<(u8, DrawnFace)> = Vec::with_capacity(mesh.faces.len());
    for f in &mesh.faces {
        let Some(first) = f.contours.first().and_then(|c| c.first()) else { continue };
        let n = apply(&m, f.normal);
        let p0 = apply(&m, sub(*first, c));
        let view = match eye {
            Some(d) => unit(sub([0.0, 0.0, d], p0)).unwrap_or([0.0, 0.0, 1.0]),
            None => [0.0, 0.0, 1.0],
        };
        let facing = dot(n, view);
        if mesh.closed && facing <= 1e-9 {
            continue;
        }
        let n = if facing < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
        let (mut sum, mut count) = (0.0, 0usize);
        let contours: Vec<Vec<P2>> = f
            .contours
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|p| {
                        let (q, z) = project(*p);
                        sum += z;
                        count += 1;
                        q
                    })
                    .collect()
            })
            .collect();
        let depth = sum / count.max(1) as f64;
        let rank = u8::from(mesh.closed && matches!(f.part, Part::Front | Part::Back));
        out.push((rank, DrawnFace { contours, rgb: shade(base, n, view, lighting), part: f.part, depth }));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.depth.total_cmp(&b.1.depth)));
    out.into_iter().map(|(_, f)| f).collect()
}
