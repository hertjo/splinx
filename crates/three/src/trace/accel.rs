//! Somewhere faster to render: an [`Accelerator`] (the GPU, from the `splinx-gpu` crate) the app registers once. The
//! canvas asks it first while refining a ray-traced solid; it renders what it can and says no to the rest, which the
//! CPU renders. Exports never use it: the CPU's pixels are the same on every machine.

use std::sync::{Arc, OnceLock};

use super::{Film, TraceLights, TraceOptions, TraceScene, TraceView};

/// A renderer that adds samples to a [`Film`] as [`super::render`] would.
pub trait Accelerator: Send + Sync {
    /// Add `samples` samples per pixel to `film`; false (nothing added) when it can't render this scene, so the CPU
    /// renders it.
    fn render(&self, scene: &Arc<TraceScene>, view: &TraceView, lights: &TraceLights, options: &TraceOptions, film: &mut Film, samples: u32) -> bool;
}

static ACCELERATOR: OnceLock<Box<dyn Accelerator>> = OnceLock::new();

/// Register the accelerator (once; later calls are ignored).
pub fn set_accelerator(a: Box<dyn Accelerator>) {
    let _ = ACCELERATOR.set(a);
}

/// The registered accelerator, if any.
pub fn accelerator() -> Option<&'static dyn Accelerator> {
    ACCELERATOR.get().map(|a| a.as_ref())
}
