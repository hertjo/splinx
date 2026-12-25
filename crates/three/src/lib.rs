//! Splinx 3D: flat art turned into solids and drawn back as vector art (Effect › 3D and Materials).
//!
//! - **Solids** ([`Mesh`]): [`extrude`] pushes closed contours back into depth (front and back caps,
//!   side walls), [`revolve`] sweeps a profile around a vertical axis.
//! - **View** ([`Camera`]): a rotation (X, Y, Z in degrees, about the solid's centre) and an
//!   optional perspective (field of view).
//! - **Light** ([`Lighting`]): ambient light plus directional lights with a diffuse term and a
//!   highlight, applied to the object's colour ([`shade`]).
//! - **Drawing** ([`draw`]): every visible face projected to the art plane and shaded, in paint
//!   order (back to front), as polygons the caller turns into filled paths. A cap keeps its holes:
//!   it is one face with several contours, filled even-odd.
//! - **Wireframes** ([`wireframe`]): the edges of the faces as lines, their hidden parts found exactly.
//! - **Shadows** ([`cast_shadow_on`]): the solid cast along a light onto the wall behind or the floor below.
//!
//! Coordinates follow the document: x to the right, y down, z towards the viewer. The art lies in
//! the plane z = 0 before the camera turns it. Everything is plain `f64` maths with no
//! dependencies, so the renderer, every exporter, Expand Appearance and the web build draw the
//! same faces. Input is untrusted: non-finite points are dropped and counts are capped.
#![forbid(unsafe_code)]

pub mod ao;
pub mod csg;
mod detail;
pub mod dof;
mod export;
pub mod gltf;
mod liquid;
mod map;
mod material;
mod mesh;
mod model;
pub mod raster;
mod shadow;
pub mod trace;
mod unwrap;
mod view;
mod wire;

pub use detail::{Detail, Pattern};
pub use export::{ExportOptions, ExportSolid, METRES_PER_POINT, to_glb, to_gltf, to_obj};
pub use liquid::{fill_volume, liquid_surface};
pub use map::{MapArt, MapPieces, MapShape, map_pieces};
pub use material::{Material, MaterialKind, shade_material};
pub use mesh::{Bevel, Face, Island, MAX_FACES, Mesh, Part, cast_shadow, extrude, extrude_bevelled, flat, inflate, inside, newell, revolve};
pub use model::{MAX_READ, Model, UV_SPAN};
pub use shadow::{ShadowPlane, cast_shadow_on};
pub use unwrap::Unwrap;
pub use view::{
    Camera, DrawnFace, FaceGradient, FaceTriangle, Light, Lighting, Projector, Window, draw, draw_about, draw_mapped, draw_mapped_with,
    draw_triangles, draw_window, draw_with, shade,
};
pub use wire::{MAX_WIRE_EDGES, Wire, WireEdges, WireOptions, wireframe};

/// A point in the art plane.
pub type P2 = [f64; 2];
/// A point or direction in space.
pub type V3 = [f64; 3];

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a` scaled to length 1, or `None` for a (nearly) zero or non-finite vector.
pub(crate) fn unit(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| [a[0] / l, a[1] / l, a[2] / l])
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_wire;

/// How many threads the ray tracer, its denoiser, its photon map and the liquid simulation work on: the
/// `RAYON_NUM_THREADS` environment variable when it holds a positive number (the cap the rest of Splinx's parallel work
/// keeps), else one fewer than the machine's cores; one on the web.
pub fn worker_threads() -> usize {
    if cfg!(target_arch = "wasm32") {
        return 1;
    }
    threads_for(std::env::var("RAYON_NUM_THREADS").ok().as_deref(), std::thread::available_parallelism().map_or(1, |n| n.get()))
}

/// [`worker_threads`] for a given `RAYON_NUM_THREADS` value and core count.
fn threads_for(setting: Option<&str>, cores: usize) -> usize {
    setting.and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| *n > 0).unwrap_or(cores.saturating_sub(1).max(1))
}

/// `f` of each stretch of `0..n`, in order: on several threads when there are more than `few` things to do.
pub fn in_stretches<R: Send>(n: usize, few: usize, f: &(dyn Fn(std::ops::Range<usize>) -> R + Sync)) -> Vec<R> {
    let threads = if n <= few { 1 } else { worker_threads().min(16).min(n.div_ceil(few.max(1)).max(2)) };
    if threads <= 1 {
        return vec![f(0..n)];
    }
    let size = n.div_ceil(threads);
    let ranges: Vec<_> = (0..threads).map(|k| (k * size).min(n)..((k + 1) * size).min(n)).collect();
    let mut out: Vec<Option<R>> = ranges.iter().map(|_| None).collect();
    std::thread::scope(|s| {
        let mut work = out.iter_mut().zip(&ranges);
        let first = work.next();
        for (slot, range) in work {
            s.spawn(move || *slot = Some(f(range.clone())));
        }
        if let Some((slot, range)) = first {
            *slot = Some(f(range.clone()));
        }
    });
    out.into_iter().flatten().collect()
}
