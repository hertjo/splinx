//! The camera as rays: the inverse of [`Projector`](crate::Projector). Where the vector drawing puts a point of
//! the solid at (x, y) in the art plane, the ray for (x, y) passes through that point.
//!
//! With an aperture, the camera is a thin lens (depth of field): each ray starts at a point of a lens disc of that
//! radius instead of the eye, aimed through the point its pinhole ray meets on the focal plane. That plane stays
//! sharp; a point nearer or farther is spread over a disc that grows with its distance from it.

use super::Ray;
use crate::{Camera, V3, unit};

/// Rays for points of the art plane, for a solid (or scene) centred at `center` of size `size`, seen through
/// a camera.
#[derive(Clone, Copy, Debug)]
pub struct TraceView {
    center: V3,
    /// The camera's turn: space → view (rows), so its transpose takes view directions back.
    m: [[f64; 3]; 3],
    eye: Option<f64>,
    /// How far in front of the centre an orthographic ray starts (beyond the scene).
    front: f64,
    /// How much the lens blurs (0: a pinhole, everything sharp): a point one scene size off the focal plane is
    /// spread over a disc this many points across (whatever the camera's distance), and the depth of the focal plane
    /// (points from the centre, towards the viewer).
    pub aperture: f64,
    pub focus: f64,
}

impl TraceView {
    /// The view of the vector drawing about the same `center` and `size` (see [`Camera::projector`]).
    pub fn new(camera: &Camera, center: V3, size: f64) -> TraceView {
        let pr = camera.projector(center, size);
        let size = if size.is_finite() && size > 0.0 { size } else { 1.0 };
        TraceView { center: pr.center, m: pr.m, eye: pr.eye, front: 2.0 * size, aperture: 0.0, focus: 0.0 }
    }

    /// A direction in view space (x right, y down, z towards the viewer) in the scene's space.
    pub(crate) fn view_to_scene(self, v: V3) -> V3 {
        let m = &self.m;
        [
            m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
            m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
            m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
        ]
    }

    /// A direction in the scene's space in view space.
    pub(crate) fn scene_to_view(self, v: V3) -> V3 {
        let m = &self.m;
        [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
    }

    /// The ray that shows the art-plane point (`x`, `y`), through the lens's centre.
    #[cfg(test)]
    pub(crate) fn ray(&self, x: f64, y: f64) -> Ray {
        self.ray_through_lens(x, y, (0.5, 0.0))
    }

    /// The ray that shows the art-plane point (`x`, `y`) through the point of the lens chosen by (`u`, `v`)
    /// (uniform over its disc): from there, through where the pinhole ray meets the focal plane.
    pub(crate) fn ray_through_lens(&self, x: f64, y: f64, (u, v): (f64, f64)) -> Ray {
        let c = self.center;
        let (mut q, mut d) = match self.eye {
            Some(e) => ([0.0, 0.0, e], unit([x - c[0], y - c[1], -e]).unwrap_or([0.0, 0.0, -1.0])),
            None => ([x - c[0], y - c[1], self.front], [0.0, 0.0, -1.0]),
        };
        if self.aperture > 0.0 && d[2] < -1e-9 {
            let t = (self.focus - q[2]) / d[2];
            let f = [q[0] + d[0] * t, q[1] + d[1] * t, q[2] + d[2] * t];
            // a lens of radius R, D from the focal plane, spreads a point Δ off it over a disc R Δ / D wide: R is set
            // so a point one scene size off spreads over the aperture
            let lens = 0.5 * self.aperture * (q[2] - self.focus).abs() / (0.5 * self.front).max(1e-9);
            let (r, phi) = (lens * u.sqrt(), 2.0 * std::f64::consts::PI * v);
            q = [q[0] + r * phi.cos(), q[1] + r * phi.sin(), q[2]];
            d = unit([f[0] - q[0], f[1] - q[1], f[2] - q[2]]).unwrap_or(d);
        }
        let o = self.view_to_scene(q);
        Ray { o: [c[0] + o[0], c[1] + o[1], c[2] + o[2]], d: self.view_to_scene(d) }
    }
}
