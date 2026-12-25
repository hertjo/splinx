//! Ray tracing: the solids drawn as a photograph would show them, as pixels.
//!
//! The vector drawing ([`crate::draw`]) shades each face once. Here every pixel follows light through the scene:
//! shadows from lights with a size (soft), light bouncing between surfaces, and (with the materials) reflection
//! and refraction. It reads the same [`Camera`](crate::Camera), [`Lighting`](crate::Lighting) and
//! [`Material`](crate::Material) as the vector drawing, so switching between them changes the realism, not the
//! picture.
//!
//! - [`TraceScene`]: solids ([`Mesh`](crate::Mesh)es with a colour and a material) as triangles in a bounding
//!   volume hierarchy.
//! - [`TraceView`]: the camera as rays, the exact inverse of the vector drawing's projection: a pixel's ray meets
//!   the surface the vector drawing paints there.
//! - [`Film`]: what has been rendered so far. [`render`] adds samples to it; more samples, less noise. Show it
//!   at any point (progressive rendering) with [`Film::rgba8`].
//!
//! Rendering is deterministic: the same scene, view and sample count give the same pixels on every machine and
//! run, whatever the number of threads.

mod accel;
mod bsdf;
mod bvh;
mod denoise;
mod environment;
mod film;
pub mod flat;
mod fog;
mod integrator;
mod light;
mod media;
mod photons;
mod sampler;
mod scene;
mod subsurface;
mod texture;
mod view;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_maps;

pub use accel::{Accelerator, accelerator, gpu_exports, set_accelerator, set_gpu_exports};
pub use environment::Environment;
pub use film::{Film, Region};
pub use fog::{Fog, Smoke, SmokeShape};
pub use integrator::{Catcher, TraceOptions, probe, render};
pub use light::TraceLights;
pub use photons::PhotonMap;
pub(crate) use scene::triangles as face_triangles;
pub use scene::{TraceScene, TraceSolid};
pub use texture::{SurfaceImage, SurfaceMaps};
pub use view::TraceView;

use crate::V3;

/// A ray: from `o` in (unit) direction `d`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ray {
    pub o: V3,
    pub d: V3,
}

impl Ray {
    pub fn at(&self, t: f64) -> V3 {
        add(self.o, scale(self.d, t))
    }
}

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn mul(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn neg(a: V3) -> V3 {
    [-a[0], -a[1], -a[2]]
}

/// An orthonormal basis around unit `n` (Duff et al., "Building an orthonormal basis, revisited").
pub(crate) fn basis(n: V3) -> (V3, V3) {
    let s = if n[2] >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (s + n[2]);
    let b = n[0] * n[1] * a;
    ([1.0 + s * n[0] * n[0] * a, s * b, -s * n[0]], [b, s + n[1] * n[1] * a, -n[1]])
}

/// `local` (z along `n`) in the frame around `n`.
pub(crate) fn to_world(local: V3, n: V3) -> V3 {
    let (t, b) = basis(n);
    add(add(scale(t, local[0]), scale(b, local[1])), scale(n, local[2]))
}

/// The sRGB colour `c` (0–1) as linear light.
pub(crate) fn linear(c: [f64; 3]) -> [f64; 3] {
    c.map(|v| {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}
