//! The maths between glTF's space and a Splinx scene's: 4×4 matrices (column-major, as glTF stores them), node
//! transforms (translation, rotation quaternion, scale), the axis map onto a scene, Euler angles for members' turns
//! and the stage camera, a glTF camera as a stage camera and a light as the key light.
//!
//! glTF: metres, right-handed, +Y up, +Z to the front, cameras looking down −Z. A Splinx scene: x right, y down the
//! page, z towards the viewer; on a stage the page is the floor and z is up. Both maps are reflections (det −1): the
//! page's axes are left-handed.

use crate::V3;

/// A 4×4 matrix, column-major (`m[c * 4 + r]`), as glTF stores `matrix`.
pub type M4 = [f64; 16];
/// A 3×3 matrix, row-major (`m[r][c]`), as [`crate::Camera`] builds its rotation.
pub type M3 = [[f64; 3]; 3];

pub const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// A node's transform: translation, rotation (unit quaternion x, y, z, w) and scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trs {
    pub t: V3,
    pub r: [f64; 4],
    pub s: V3,
}

impl Default for Trs {
    fn default() -> Self {
        Trs { t: [0.0; 3], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] }
    }
}

impl Trs {
    /// T · R · S as a matrix.
    pub fn matrix(&self) -> M4 {
        let r = quat_m3(self.r);
        let mut m = IDENTITY;
        for (c, s) in self.s.iter().enumerate() {
            for (row, rr) in r.iter().enumerate() {
                m[c * 4 + row] = rr[c] * s;
            }
        }
        m[12] = self.t[0];
        m[13] = self.t[1];
        m[14] = self.t[2];
        m
    }
}

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            m[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    m
}

pub fn point(m: &M4, p: V3) -> V3 {
    [0, 1, 2].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}

pub fn direction(m: &M4, v: V3) -> V3 {
    [0, 1, 2].map(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2])
}

/// The upper-left 3×3 block, row-major.
pub fn linear(m: &M4) -> M3 {
    [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]]
}

pub fn det3(m: &M3) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

pub fn mul3(a: &M3, b: &M3) -> M3 {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

pub fn transpose3(a: &M3) -> M3 {
    [[a[0][0], a[1][0], a[2][0]], [a[0][1], a[1][1], a[2][1]], [a[0][2], a[1][2], a[2][2]]]
}

pub fn apply3(m: &M3, v: V3) -> V3 {
    [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

/// The inverse of `m`, or `None` when it is (nearly) singular.
pub fn inverse3(m: &M3) -> Option<M3> {
    let d = det3(m);
    if !d.is_finite() || d.abs() < 1e-300 {
        return None;
    }
    let c = |r0: usize, c0: usize, r1: usize, c1: usize| m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
    Some([
        [c(1, 1, 2, 2) / d, -c(0, 1, 2, 2) / d, c(0, 1, 1, 2) / d],
        [-c(1, 0, 2, 2) / d, c(0, 0, 2, 2) / d, -c(0, 0, 1, 2) / d],
        [c(1, 0, 2, 1) / d, -c(0, 0, 2, 1) / d, c(0, 0, 1, 1) / d],
    ])
}

/// A unit quaternion (x, y, z, w) as a rotation matrix (row-major).
pub fn quat_m3(q: [f64; 4]) -> M3 {
    let [x, y, z, w] = quat_unit(q);
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// `q` scaled to length 1 (the identity for a zero or non-finite one).
pub fn quat_unit(q: [f64; 4]) -> [f64; 4] {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l.is_finite() && l > 1e-12 { q.map(|v| v / l) } else { [0.0, 0.0, 0.0, 1.0] }
}

/// A rotation matrix as a unit quaternion (Shepperd's method: the largest diagonal term picks the stable formula).
pub fn m3_quat(m: &M3) -> [f64; 4] {
    let tr = m[0][0] + m[1][1] + m[2][2];
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, 0.25 * s]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).max(1e-30).sqrt() * 2.0;
        [0.25 * s, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s, (m[2][1] - m[1][2]) / s]
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).max(1e-30).sqrt() * 2.0;
        [(m[0][1] + m[1][0]) / s, 0.25 * s, (m[1][2] + m[2][1]) / s, (m[0][2] - m[2][0]) / s]
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).max(1e-30).sqrt() * 2.0;
        [(m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, 0.25 * s, (m[1][0] - m[0][1]) / s]
    };
    quat_unit(q)
}

/// Spherical interpolation from `a` to `b` (the shorter way round), as glTF's LINEAR rotation sampler.
pub fn slerp(a: [f64; 4], b: [f64; 4], t: f64) -> [f64; 4] {
    let mut d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let b = if d < 0.0 {
        d = -d;
        b.map(|v| -v)
    } else {
        b
    };
    if d > 0.9995 {
        return quat_unit([0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * t));
    }
    let th = d.clamp(-1.0, 1.0).acos();
    let s = th.sin();
    let (wa, wb) = (((1.0 - t) * th).sin() / s, (t * th).sin() / s);
    quat_unit([0, 1, 2, 3].map(|k| wa * a[k] + wb * b[k]))
}

/// A matrix split into translation, rotation and scale. A mirrored matrix (det < 0) gets a negative x scale. The
/// second value is how far T·R·S is from the matrix (0 unless it shears).
pub fn decompose(m: &M4) -> (Trs, f64) {
    let l = linear(m);
    let len = |c: usize| (l[0][c] * l[0][c] + l[1][c] * l[1][c] + l[2][c] * l[2][c]).sqrt();
    let mut s = [len(0), len(1), len(2)];
    if det3(&l) < 0.0 {
        s[0] = -s[0];
    }
    let mut r = [[0.0; 3]; 3];
    for (c, sc) in s.iter().enumerate() {
        let k = if sc.abs() > 1e-12 { 1.0 / sc } else { 0.0 };
        for (row, rr) in r.iter_mut().enumerate() {
            rr[c] = l[row][c] * k;
        }
    }
    let trs = Trs { t: [m[12], m[13], m[14]], r: m3_quat(&r), s };
    let back = trs.matrix();
    let err = (0..12).map(|k| (back[k] - m[k]).abs()).fold(0.0, f64::max);
    (trs, err)
}

/// The polar decomposition L = R·U of a linear map with det L > 0: R a rotation, U symmetric positive definite (a
/// stretch along three perpendicular axes, so it holds scale and shear). Found by averaging R with its inverse
/// transpose until it settles (Higham's iteration, quadratic near the answer). `None` for det L ≤ 0 or a map that
/// doesn't settle.
pub fn polar(l: &M3) -> Option<(M3, M3)> {
    let det = det3(l);
    if det.is_nan() || det <= 1e-18 || !l.iter().flatten().all(|v| v.is_finite()) {
        return None;
    }
    let mut r = *l;
    for _ in 0..64 {
        let inv_t = transpose3(&inverse3(&r)?);
        let next = [0, 1, 2].map(|i| [0, 1, 2].map(|j| 0.5 * (r[i][j] + inv_t[i][j])));
        let change = (0..3).flat_map(|i| (0..3).map(move |j| (i, j))).map(|(i, j)| (next[i][j] - r[i][j]).abs()).fold(0.0, f64::max);
        r = next;
        if change < 1e-13 {
            let u = mul3(&transpose3(&r), l);
            // symmetric up to rounding: made exactly so
            let u = [0, 1, 2].map(|i| [0, 1, 2].map(|j| 0.5 * (u[i][j] + u[j][i])));
            return Some((r, u));
        }
    }
    None
}

/// How a glTF scene's axes lie in a Splinx scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axes {
    /// A stage (the page is the floor, z up): (X, Y, Z) → (X, Z, Y).
    #[default]
    Stage,
    /// A scene seen face on (y down the page, z towards the viewer): (X, Y, Z) → (X, −Y, Z), as models are placed.
    Page,
}

impl Axes {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stage" => Some(Self::Stage),
            "page" => Some(Self::Page),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Page => "page",
        }
    }

    /// The map as a matrix A (orthogonal, det −1).
    pub fn matrix(self) -> M3 {
        match self {
            Self::Stage => [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
            Self::Page => [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn map(self, v: V3) -> V3 {
        match self {
            Self::Stage => [v[0], v[2], v[1]],
            Self::Page => [v[0], -v[1], v[2]],
        }
    }

    /// A rotation of glTF space as the same rotation of the scene's: A·R·Aᵀ (a proper rotation again).
    pub fn rotation(self, r: &M3) -> M3 {
        let a = self.matrix();
        mul3(&mul3(&a, r), &transpose3(&a))
    }

    /// A scale along glTF's axes as one along the scene's.
    pub fn scale(self, s: V3) -> V3 {
        match self {
            Self::Stage => [s[0], s[2], s[1]],
            Self::Page => s,
        }
    }
}

fn rx(a: f64) -> M3 {
    let (s, c) = a.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
fn ry(a: f64) -> M3 {
    let (s, c) = a.to_radians().sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(a: f64) -> M3 {
    let (s, c) = a.to_radians().sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// A member's turn (degrees about the scene's x, y and z): R = Rz · Ry · Rx (x first).
pub fn turn_matrix(t: V3) -> M3 {
    let t = t.map(|v| if v.is_finite() { v } else { 0.0 });
    mul3(&rz(t[2]), &mul3(&ry(t[1]), &rx(t[0])))
}

/// A rotation as a member's turn ([`turn_matrix`] read back): y = asin(−m₂₀), x = atan2(m₂₁, m₂₂), z = atan2(m₁₀, m₀₀).
pub fn turn_of(m: &M3) -> V3 {
    let y = (-m[2][0]).clamp(-1.0, 1.0).asin();
    let (x, z) = if m[2][0].abs() < 1.0 - 1e-9 { (m[2][1].atan2(m[2][2]), m[1][0].atan2(m[0][0])) } else { ((-m[1][2]).atan2(m[1][1]), 0.0) };
    [x.to_degrees(), y.to_degrees(), z.to_degrees()]
}

/// A stage camera's view rotation from its numbers: Ry(rotateY) · Rx(rotateX) · Rz(rotateZ) (the floor turned by
/// rotateZ about its vertical, then the camera's tilt), as the scene effect builds it.
pub fn stage_matrix(x: f64, y: f64, z: f64) -> M3 {
    mul3(&ry(y), &mul3(&rx(x), &rz(z)))
}

/// [`stage_matrix`] read back: rotateX = asin(−m₁₂), rotateY = atan2(m₀₂, m₂₂), rotateZ = atan2(m₁₀, m₁₁).
pub fn stage_angles(m: &M3) -> V3 {
    let x = (-m[1][2]).clamp(-1.0, 1.0).asin();
    let (y, z) = if m[1][2].abs() < 1.0 - 1e-9 { (m[0][2].atan2(m[2][2]), m[1][0].atan2(m[1][1])) } else { ((-m[2][0]).atan2(m[0][0]), 0.0) };
    [x.to_degrees(), y.to_degrees(), z.to_degrees()]
}

/// `a` moved by whole turns to lie within 180° of `prev` (keys then interpolate the short way).
pub fn unwrap_angle(a: f64, prev: f64) -> f64 {
    a - 360.0 * ((a - prev) / 360.0).round()
}

/// A glTF camera seen as a Splinx stage camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageCamera {
    /// rotateX, rotateY, rotateZ (degrees).
    pub turn: V3,
    /// The point it looks at, in the scene (points).
    pub target: V3,
    /// The eye's distance from the target (points).
    pub distance: f64,
}

/// The camera whose world matrix is `world` (glTF) as a stage camera in a scene placed by `axes`, scaled by `unit`
/// (points per metre) and moved by `origin` (where glTF's origin lands), looking at the point `depth` metres down its
/// view axis. The view rotation is M = F · Rcᵀ · Aᵀ (F = diag(1, −1, 1): the camera's y is up, the view's y down).
pub fn stage_camera(world: &M4, axes: Axes, unit: f64, origin: V3, depth: f64) -> StageCamera {
    let (trs, _) = decompose(world);
    let rc = quat_m3(trs.r);
    let m = view_matrix(&rc, axes);
    let fwd = axes.map(apply3(&rc, [0.0, 0.0, -1.0]));
    let c = axes.map(trs.t);
    let eye = [0, 1, 2].map(|k| origin[k] + c[k] * unit);
    let d = depth * unit;
    StageCamera { turn: stage_angles(&m), target: [0, 1, 2].map(|k| eye[k] + fwd[k] * d), distance: d }
}

/// The view rotation of a camera turned by `rc` (glTF): M = F · Rcᵀ · Aᵀ.
pub fn view_matrix(rc: &M3, axes: Axes) -> M3 {
    let f: M3 = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
    mul3(&mul3(&f, &transpose3(rc)), &transpose3(&axes.matrix()))
}

/// A direction in the scene (towards a light) seen through view rotation `view`: the key light's angle round the
/// view (degrees, 0 from the right, counter-clockwise) and its height (degrees, 90 straight from the viewer).
pub fn light_angles(view: &M3, towards: V3) -> (f64, f64) {
    let v = apply3(view, towards);
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    let v = v.map(|x| x / l);
    let h = v[2].clamp(-1.0, 1.0).asin().to_degrees();
    let a = (-v[1]).atan2(v[0]).to_degrees();
    (a, h)
}

/// Linear light to sRGB-encoded, 0–1.
pub fn srgb(c: f64) -> f64 {
    let c = if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 };
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// sRGB-encoded to linear light, 0–1.
pub fn linear_of(c: f64) -> f64 {
    let c = if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 };
    if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
