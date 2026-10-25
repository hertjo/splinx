//! Splinx simulations, independent of how they are drawn or what drives them.
//!
//! - [`Fluid`]: a 2D liquid simulated with Position Based Fluids (an incompressible, slightly viscous
//!   liquid with swirls kept), poured into a box, onto a shelf or into any closed outline, carrying
//!   dye that blends where colours meet; [`water`] draws its surface as shaded, translucent shapes.
//! - [`Liquid`]: a 3D liquid (Position Based Fluids in space) poured from a nozzle ([`Pour`]) and kept out of
//!   solids by a [`Collider`]: water filling a glass, for the ray tracer to draw.
//! - [`jelly_state`]: a dropped jelly as a small mass–spring model: it falls, bounces, squashes and
//!   wobbles as it settles.
//!
//! Units are points and seconds, y down. Plain `f64` maths, deterministic, with no dependencies, so the
//! 3D effects, 2D art and scripts can all use it. Input is untrusted: sizes and counts are capped.
#![forbid(unsafe_code)]

mod fluid;
mod fluid3d;
mod jelly;

pub use fluid::{CLEAR, Fluid, MAX_PARTICLES, SurfaceLight, WaterShape, dye, dye_colour, water};
pub use fluid3d::{Collider, Liquid, MAX_PARTICLES as MAX_LIQUID_PARTICLES, Nothing, Pour, TICK as LIQUID_TICK};
pub use jelly::{JellyState, jelly_state};

/// A point in the plane.
pub type P2 = [f64; 2];
/// A point or direction in space.
pub type V3 = [f64; 3];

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
