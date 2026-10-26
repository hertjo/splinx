//! The camera as rays: the inverse of [`Projector`](crate::Projector). Where the vector drawing puts a point of
//! the solid at (x, y) in the art plane, the ray for (x, y) passes through that point.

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
}

impl TraceView {
    /// The view of the vector drawing about the same `center` and `size` (see [`Camera::projector`]).
    pub fn new(camera: &Camera, center: V3, size: f64) -> TraceView {
        let pr = camera.projector(center, size);
        let size = if size.is_finite() && size > 0.0 { size } else { 1.0 };
        TraceView { center: pr.center, m: pr.m, eye: pr.eye, front: 2.0 * size }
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

    /// The ray that shows the art-plane point (`x`, `y`).
    pub(crate) fn ray(&self, x: f64, y: f64) -> Ray {
        let c = self.center;
        let (q, d) = match self.eye {
            Some(e) => ([0.0, 0.0, e], unit([x - c[0], y - c[1], -e]).unwrap_or([0.0, 0.0, -1.0])),
            None => ([x - c[0], y - c[1], self.front], [0.0, 0.0, -1.0]),
        };
        let o = self.view_to_scene(q);
        Ray { o: [c[0] + o[0], c[1] + o[1], c[2] + o[2]], d: self.view_to_scene(d) }
    }
}
