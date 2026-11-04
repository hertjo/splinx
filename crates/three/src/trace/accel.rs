//! Somewhere faster to render: an [`Accelerator`] (the GPU, from the `splinx-gpu` crate) the app registers once. The
//! canvas asks it first while refining a ray-traced solid; it renders what it can and says no to the rest, which the
//! CPU renders. Exports use it only when asked ([`set_gpu_exports`]): by default an export is the CPU's, the same
//! pixels on every machine.

use std::sync::atomic::{AtomicBool, Ordering};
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

static GPU_EXPORTS: AtomicBool = AtomicBool::new(false);

/// Let exports (and ray-traced video frames) render on the accelerator too: much faster, its pixels within noise of
/// the CPU's but not bit for bit the same on every machine. Off by default.
pub fn set_gpu_exports(on: bool) {
    GPU_EXPORTS.store(on, Ordering::Relaxed);
}

/// Whether exports may render on the accelerator.
pub fn gpu_exports() -> bool {
    GPU_EXPORTS.load(Ordering::Relaxed)
}
