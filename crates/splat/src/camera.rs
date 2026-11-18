//! An orbit camera around a target, perspective or orthographic.
//!
//! Camera space follows the 3DGS/COLMAP (OpenCV) convention: x right, y down, z forward, so
//! screen y grows downwards like document y. The orbit is defined relative to the scene's `up`
//! direction (default `−y`, the COLMAP convention): azimuth 0 and elevation 0 look along the
//! horizontal direction closest to `+z` — for a COLMAP scene, the first training camera's view.
//! Positive azimuth turns the camera to the right around the target; positive elevation raises it
//! (looking down).

use crate::Bounds;
use crate::linalg::{M3, V3, cross, dot, normalize, sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: [f64; 3],
    /// Degrees around `up`.
    pub azimuth: f64,
    /// Degrees above the horizon.
    pub elevation: f64,
    /// From the target to the eye (scene units, > 0).
    pub distance: f64,
    /// Vertical field of view (degrees); for an orthographic camera it sets the visible height at
    /// `distance` (`2 · distance · tan(fov_y / 2)`).
    pub fov_y: f64,
    pub orthographic: bool,
    /// The scene's up direction.
    pub up: [f64; 3],
}

impl Default for Camera {
    fn default() -> Self {
        Self { target: [0.0; 3], azimuth: 0.0, elevation: 0.0, distance: 5.0, fov_y: 50.0, orthographic: false, up: [0.0, -1.0, 0.0] }
    }
}

/// A camera set up for an image of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// World → camera rotation (rows: camera x, y, z axes in world coordinates).
    pub rot: M3,
    /// The eye.
    pub eye: V3,
    pub width: f64,
    pub height: f64,
    /// Focal lengths (px) for perspective; px per scene unit for orthographic.
    pub fx: f64,
    pub fy: f64,
    pub cx: f64,
    pub cy: f64,
    pub orthographic: bool,
    /// tan of half the horizontal and vertical fields of view (perspective).
    pub tan_half: [f64; 2],
    /// Points nearer than this (camera z) are culled.
    pub near: f64,
}

impl Camera {
    /// The eye's frame: (eye, rotation rows x, y, z).
    fn frame(&self) -> (V3, M3) {
        let up = normalize(self.up).unwrap_or([0.0, -1.0, 0.0]);
        // The horizontal reference direction: +z, else +x, made perpendicular to up.
        let flat = |v: V3| normalize(sub(v, up.map(|c| c * dot(v, up))));
        let f0 = flat([0.0, 0.0, 1.0]).or_else(|| flat([1.0, 0.0, 0.0])).unwrap_or([0.0, 0.0, 1.0]);
        let down = up.map(|c| -c);
        let s0 = cross(down, f0);
        let (az, el) = (self.azimuth.to_radians(), self.elevation.clamp(-89.9, 89.9).to_radians());
        let h: V3 = [0, 1, 2].map(|i| az.cos() * f0[i] + az.sin() * s0[i]);
        let z: V3 = [0, 1, 2].map(|i| el.cos() * h[i] - el.sin() * up[i]);
        let x = normalize(cross(down, z)).unwrap_or(s0);
        let y = cross(z, x);
        let dist = if self.distance.is_finite() && self.distance > 0.0 { self.distance } else { 1.0 };
        let eye = [0, 1, 2].map(|i| self.target[i] - dist * z[i]);
        (eye, [x, y, z])
    }

    /// The camera for an image of `width` × `height` px.
    pub fn view(&self, width: u32, height: u32) -> View {
        let (eye, rot) = self.frame();
        let (w, h) = (width.max(1) as f64, height.max(1) as f64);
        let fov = self.fov_y.clamp(1.0, 170.0).to_radians();
        let ty = (fov / 2.0).tan();
        let dist = if self.distance.is_finite() && self.distance > 0.0 { self.distance } else { 1.0 };
        let (fx, fy) = if self.orthographic {
            let s = h / (2.0 * dist * ty);
            (s, s)
        } else {
            let f = (h / 2.0) / ty;
            (f, f)
        };
        View {
            rot,
            eye,
            width: w,
            height: h,
            fx,
            fy,
            cx: w / 2.0,
            cy: h / 2.0,
            orthographic: self.orthographic,
            tan_half: [ty * w / h, ty],
            near: if self.orthographic { f64::NEG_INFINITY } else { dist * 1e-3 },
        }
    }

    /// The camera at the same angles looking at the centre of `b` from far enough away that the
    /// box fits an image of aspect `aspect` (width / height), with `margin` (e.g. 1.05) to spare.
    pub fn fit(&self, b: &Bounds, aspect: f64, margin: f64) -> Camera {
        let c = b.centre().map(f64::from);
        let mut cam = Camera { target: c, distance: 1.0, ..*self };
        let (_, rot) = cam.frame();
        let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 1.0 };
        let ty = (cam.fov_y.clamp(1.0, 170.0).to_radians() / 2.0).tan();
        let tx = ty * aspect;
        let margin = if margin.is_finite() && margin > 0.0 { margin } else { 1.0 };
        // Each corner, in camera axes around the target: it fits when z_eye ≥ |x| / tan_x etc.
        let mut dist: f64 = 1e-6;
        let mut half: [f64; 2] = [1e-9, 1e-9];
        for k in 0..8 {
            let p: V3 = [0, 1, 2].map(|i| if k >> i & 1 == 1 { b.max[i] as f64 } else { b.min[i] as f64 });
            let d = sub(p, c);
            let (x, y, z) = (dot(rot[0], d), dot(rot[1], d), dot(rot[2], d));
            half = [half[0].max(x.abs()), half[1].max(y.abs())];
            dist = dist.max(x.abs() * margin / tx - z).max(y.abs() * margin / ty - z);
        }
        cam.distance = if cam.orthographic { (half[0] * margin / tx).max(half[1] * margin / ty).max(1e-6) } else { dist };
        cam
    }
}

impl Camera {
    /// Like [`Camera::fit`] but on the splats themselves: the target moves (across the view) to
    /// the middle of the `1 − q`..`q` quantiles of the centres of splats ≥ 10% opaque, and the
    /// distance is the one at which the `q` quantile of them fits. Ignores stray splats that a
    /// box fit would make room for. Falls back to the box fit when there are too few splats.
    /// `q` = 1 fits every one of them (in the whole bounds, not only the 1st–99th percentile box): what a
    /// placement does by default, so a thin leg or an eye at the edge isn't cut off.
    pub fn fit_splats(&self, s: &crate::Splats, aspect: f64, margin: f64, q: f64) -> Camera {
        let whole = q >= 1.0;
        let Some(b) = (if whole { s.robust_bounds(0.0, 1.0) } else { s.robust_bounds(0.01, 0.99) }) else { return *self };
        let boxed = self.fit(&b, aspect, margin);
        let pts: Vec<V3> = s
            .means
            .iter()
            .zip(&s.opacities)
            .filter(|(p, o)| **o >= 0.1 && b.contains(**p))
            .map(|(p, _)| p.map(f64::from))
            .step_by((s.len() / 200_000).max(1))
            .collect();
        if pts.len() < 16 {
            return boxed;
        }
        let (_, rot) = boxed.frame();
        let q = if q.is_finite() { q.clamp(0.5, 1.0) } else { 0.98 };
        let quant = |mut v: Vec<f64>, t: f64| {
            v.sort_unstable_by(f64::total_cmp);
            v.get(((v.len() - 1) as f64 * t).round() as usize).copied().unwrap_or(0.0)
        };
        let rel = |p: &V3, c: V3| {
            let d = sub(*p, c);
            [dot(rot[0], d), dot(rot[1], d), dot(rot[2], d)]
        };
        let c0 = boxed.target;
        let xs: Vec<f64> = pts.iter().map(|p| rel(p, c0)[0]).collect();
        let ys: Vec<f64> = pts.iter().map(|p| rel(p, c0)[1]).collect();
        let (mx, my) = ((quant(xs.clone(), 1.0 - q) + quant(xs, q)) / 2.0, (quant(ys.clone(), 1.0 - q) + quant(ys, q)) / 2.0);
        let target: V3 = [0, 1, 2].map(|i| c0[i] + mx * rot[0][i] + my * rot[1][i]);
        let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 1.0 };
        let margin = if margin.is_finite() && margin > 0.0 { margin } else { 1.0 };
        let ty = (self.fov_y.clamp(1.0, 170.0).to_radians() / 2.0).tan();
        let tx = ty * aspect;
        let need: Vec<f64> = pts
            .iter()
            .map(|p| {
                let [x, y, z] = rel(p, target);
                if self.orthographic {
                    (x.abs() * margin / tx).max(y.abs() * margin / ty)
                } else {
                    (x.abs() * margin / tx - z).max(y.abs() * margin / ty - z)
                }
            })
            .collect();
        let distance = quant(need, q).clamp(1e-6, boxed.distance.max(1e-6));
        Camera { target, distance, ..boxed }
    }
}

impl View {
    /// A world point in camera coordinates.
    pub fn to_camera(&self, p: V3) -> V3 {
        let d = sub(p, self.eye);
        [dot(self.rot[0], d), dot(self.rot[1], d), dot(self.rot[2], d)]
    }

    /// A camera-space point on screen (px), `None` behind the near plane.
    pub fn to_screen(&self, c: V3) -> Option<[f64; 2]> {
        if self.orthographic {
            return Some([self.fx * c[0] + self.cx, self.fy * c[1] + self.cy]);
        }
        (c[2] > self.near).then(|| [self.fx * c[0] / c[2] + self.cx, self.fy * c[1] / c[2] + self.cy])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_orbit_looks_along_z_with_y_down() {
        let v = Camera { distance: 10.0, ..Camera::default() }.view(100, 100);
        assert_eq!(v.eye, [0.0, 0.0, -10.0]);
        // +x right, +y down on screen.
        let s = v.to_screen(v.to_camera([1.0, 1.0, 0.0])).unwrap();
        assert!(s[0] > 50.0 && s[1] > 50.0, "{s:?}");
        // Elevation raises the eye (up is −y).
        let v = Camera { distance: 10.0, elevation: 30.0, ..Camera::default() }.view(100, 100);
        assert!(v.eye[1] < -4.9, "{:?}", v.eye);
        // Azimuth 90 moves the eye to −x… looking along +x.
        let v = Camera { distance: 10.0, azimuth: 90.0, ..Camera::default() }.view(100, 100);
        assert!((v.rot[2][0] - 1.0).abs() < 1e-9 || (v.rot[2][0] + 1.0).abs() < 1e-9, "{:?}", v.rot);
    }

    #[test]
    fn fit_keeps_the_box_in_view() {
        let b = Bounds { min: [-1.0, -2.0, -1.0], max: [3.0, 2.0, 1.0] };
        for cam in [Camera { azimuth: 30.0, elevation: 20.0, ..Camera::default() }, Camera { orthographic: true, ..Camera::default() }] {
            let cam = cam.fit(&b, 1.5, 1.0);
            let v = cam.view(150, 100);
            for k in 0..8 {
                let p = [0, 1, 2].map(|i| if k >> i & 1 == 1 { b.max[i] as f64 } else { b.min[i] as f64 });
                let s = v.to_screen(v.to_camera(p)).unwrap();
                assert!(s[0] > -1e-6 && s[0] < 150.0 + 1e-6 && s[1] > -1e-6 && s[1] < 100.0 + 1e-6, "{s:?}");
            }
        }
    }
}
