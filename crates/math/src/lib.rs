//! Splinx maths: the numerical kernels the live maths effects share.
//!
//! - [`C`] and its functions ([`complex`]): the elementary functions on their principal branches, Γ and ζ, the
//!   Möbius map.
//! - [`Program`] ([`expr`]): f(z) typed as text, compiled once, evaluated per point without allocating; the GPU
//!   kernel's code is written from the same operations.
//! - [`linalg`]: 2×2 and 3×3 matrices: eigenvalues and eigenlines, SVD, polar decomposition, exp and log, paths
//!   between matrices (linear, polar, exp and the `auto` rules) and the grid of a plane seen through a matrix.
//! - [`domain`]: domain colouring (phase as colour, modulus as rings), on the CPU or a registered accelerator.
//! - [`wgsl`]: a program written out as a GPU shader function, with the complex functions it calls.
//! - [`construct`]: dynamic geometry, a DAG of points, lines, circles, measures and loci built from free points.
//! - [`zeros_poles`]: the zeros and poles of f in a window, with their orders, by the argument principle.
//! - [`field`]: vector fields typed as text (`[y, -sin(x) - damping*y]`), and named systems (Lorenz, Rössler, …).
//! - [`ode`]: RK4 with a fixed step and adaptive Dormand–Prince 5(4); nearby trajectories separating, Lyapunov
//!   exponents.
//! - [`stream`]: evenly spaced stream lines (Jobard–Lefer). [`contour`]: marching squares.
//! - [`particles`]: particles carried by a field, seeded so frames reproduce, drawn with integer sums per pixel.
//! - [`phase`]: fixed points classified by their Jacobian, nullclines and separatrices.
//!
//! Plain `f64`, deterministic, no dependencies; input is untrusted, so sizes and counts are capped.
#![forbid(unsafe_code)]

pub mod complex;
pub mod construct;
pub mod contour;
pub mod domain;
pub mod expr;
pub mod field;
pub mod linalg;
pub mod ode;
pub mod particles;
pub mod phase;
pub mod stream;
pub mod wgsl;
mod zeros;

pub use complex::{C, c, mobius};
pub use expr::{ExprError, F1, FUNCTIONS, Op, Program};
pub use zeros::{MAX_CELLS, Root, zeros_poles};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_flows;
