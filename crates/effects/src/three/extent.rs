//! What a solid's drawing needs to know of its whole mesh (its bounds, centre and size, how far its faces reach, a
//! fingerprint), worked out once per mesh. A solid turned or lit is the same mesh, held by the same `Arc`, so a drag
//! looks these up instead of walking tens of thousands of faces several times a frame.

use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use splinx_three::Mesh;

#[derive(Debug)]
pub(super) struct Extent {
    /// The lowest and highest corner (infinite the wrong way round for an empty mesh).
    pub bounds: ([f64; 3], [f64; 3]),
    /// The centre and size the camera turns the solid about ([`Mesh::center`], [`Mesh::size`]).
    pub center: [f64; 3],
    pub size: f64,
    /// The farthest any corner of a face lies from that face's first corner.
    pub reach: f64,
    /// A fingerprint of the corners.
    pub print: u64,
}

impl Extent {
    fn new(mesh: &Mesh) -> Extent {
        let (mut lo, mut hi, mut reach) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], 0.0f64);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for f in &mesh.faces {
            let first = f.contours.first().and_then(|c| c.first()).copied();
            for q in f.contours.iter().flatten() {
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                }
                if let Some(a) = first {
                    reach = reach.max((0..3).map(|k| (q[k] - a[k]).powi(2)).sum());
                }
                q.map(f64::to_bits).hash(&mut h);
            }
        }
        let center = if lo[0] > hi[0] { [0.0; 3] } else { [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0) };
        let far = mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|q| (0..3).map(|k| (q[k] - center[k]).powi(2)).sum());
        Extent { bounds: (lo, hi), center, size: 2.0 * far.fold(0.0f64, f64::max).sqrt(), reach: reach.sqrt(), print: h.finish() }
    }

    pub fn pivot(&self) -> ([f64; 3], f64) {
        (self.center, self.size)
    }
}

/// Meshes of fewer faces than this are walked again rather than looked up.
const SMALL: usize = 256;
/// Meshes remembered (their extents alone: the meshes are not kept alive).
const KEEP: usize = 32;

type Kept = Vec<(Weak<Mesh>, Arc<Extent>)>;

/// The extent of `mesh`.
pub(super) fn of(mesh: &Arc<Mesh>) -> Arc<Extent> {
    if mesh.faces.len() < SMALL {
        return Arc::new(Extent::new(mesh));
    }
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    // a weak hold keeps the allocation (not the mesh), so an address can't come to mean another mesh
    let same = |w: &Weak<Mesh>| std::ptr::eq(w.as_ptr(), Arc::as_ptr(mesh));
    if let Some(hit) = kept.lock().ok().and_then(|k| k.iter().find(|(w, _)| same(w)).map(|(_, e)| e.clone())) {
        return hit;
    }
    let made = Arc::new(Extent::new(mesh));
    if let Ok(mut k) = kept.lock() {
        k.retain(|(w, _)| w.strong_count() > 0 && !same(w));
        k.insert(0, (Arc::downgrade(mesh), made.clone()));
        k.truncate(KEEP);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extent_is_the_meshs_own_and_is_looked_up_the_second_time() {
        let ring: Vec<[f64; 2]> = (0..200).map(|k| f64::from(k) * std::f64::consts::TAU / 200.0).map(|a| [40.0 * a.cos(), 25.0 * a.sin()]).collect();
        let mesh = Arc::new(splinx_three::inflate(&[ring], 20.0, true, 30));
        assert!(mesh.faces.len() >= SMALL);
        let e = of(&mesh);
        assert_eq!(e.pivot(), (mesh.center(), mesh.size()));
        assert!(Arc::ptr_eq(&e, &of(&mesh)), "worked out once");
        let mut moved = mesh.clone();
        Arc::make_mut(&mut moved).translate([5.0, 0.0, 0.0]);
        let m = of(&moved);
        assert!((m.center[0] - e.center[0] - 5.0).abs() < 1e-9 && m.print != e.print, "another mesh, its own extent");
    }
}
