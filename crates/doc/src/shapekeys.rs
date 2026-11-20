//! Shape keys: [`crate::animation::Prop::Path`] and [`crate::animation::Prop::MaskPath`] tracks, whose keys are
//! whole outlines.
//!
//! Between two shape keys the outline morphs ([`splinx_geom::morph`]). Putting two shapes in correspondence costs
//! far more than an in-between does, so each correspondence is computed once and kept in a small process-wide
//! cache keyed by the two shapes and the options: a frame then only blends the paired anchors. The cache holds the
//! most recently used [`CAPACITY`] pairs and checks the shapes themselves on a hit, so a hash collision can never
//! give the wrong morph.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use splinx_geom::{Morph, MorphOptions, PathData};

use crate::{Node, NodeKind};

/// How many correspondences are kept.
pub const CAPACITY: usize = 64;

struct Entry {
    a: PathData,
    b: PathData,
    options: MorphOptions,
    morph: Arc<Morph>,
    used: u64,
}

#[derive(Default)]
struct Cache {
    map: HashMap<u64, Entry>,
    tick: u64,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Cache::default()))
}

fn fingerprint(a: &PathData, b: &PathData, o: &MorphOptions) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in [a, b] {
        p.subpaths.len().hash(&mut h);
        for sp in &p.subpaths {
            (sp.closed, sp.anchors.len()).hash(&mut h);
            for an in &sp.anchors {
                for q in [an.p, an.h_in, an.h_out] {
                    (q.x.to_bits(), q.y.to_bits()).hash(&mut h);
                }
            }
        }
    }
    o.bits().hash(&mut h);
    h.finish()
}

/// The correspondence of `a` and `b`, from the cache when it has it.
pub fn morph(a: &PathData, b: &PathData, o: &MorphOptions) -> Arc<Morph> {
    let key = fingerprint(a, b, o);
    if let Ok(mut c) = cache().lock() {
        c.tick += 1;
        let tick = c.tick;
        if let Some(e) = c.map.get_mut(&key)
            && e.a == *a
            && e.b == *b
            && e.options == *o
        {
            e.used = tick;
            return e.morph.clone();
        }
    }
    // computed outside the lock: other threads keep drawing frames meanwhile
    let m = Arc::new(Morph::new(a, b, o));
    if let Ok(mut c) = cache().lock() {
        if c.map.len() >= CAPACITY
            && let Some(old) = c.map.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| *k)
        {
            c.map.remove(&old);
        }
        let used = c.tick;
        c.map.insert(key, Entry { a: a.clone(), b: b.clone(), options: *o, morph: m.clone(), used });
    }
    m
}

/// The outline a share `u` of the way from `a` to `b` (exactly `a` at 0 and `b` at 1).
pub fn between(a: &PathData, b: &PathData, o: &MorphOptions, u: f64) -> PathData {
    if u == 0.0 {
        return a.clone();
    }
    if u == 1.0 {
        return b.clone();
    }
    morph(a, b, o).at(u)
}

/// The outline of a path (its subpaths) or a compound path (all its paths' subpaths, in order).
pub fn shape_of(n: &Node) -> Option<PathData> {
    match &n.kind {
        NodeKind::Path { path, .. } => Some(path.clone()),
        NodeKind::Compound { children, .. } => {
            let subpaths: Vec<_> = children
                .iter()
                .filter_map(|c| match &c.kind {
                    NodeKind::Path { path, .. } => Some(path.subpaths.iter().cloned()),
                    _ => None,
                })
                .flatten()
                .collect();
            Some(PathData::new(subpaths))
        }
        _ => None,
    }
}

/// Give a path or compound path the outline `p` (a compound keeps one path holding every subpath, painted as
/// before). A live shape becomes a plain path. → whether it took it.
pub fn set_shape(n: &mut Node, p: PathData) -> bool {
    match &mut n.kind {
        NodeKind::Path { path, live, .. } => {
            *path = p;
            *live = None;
            true
        }
        NodeKind::Compound { children, .. } => {
            let Some(mut first) = children.iter().find(|c| matches!(c.kind, NodeKind::Path { .. })).cloned() else { return false };
            if let NodeKind::Path { path, live, .. } = &mut Arc::make_mut(&mut first).kind {
                *path = p;
                *live = None;
            }
            *children = vec![first];
            true
        }
        _ => false,
    }
}

/// The path in an object's opacity mask that a [`crate::animation::Prop::MaskPath`] track animates: the mask art
/// itself when it is a path or compound path, else its first one (paint order).
fn mask_target(art: &Node) -> Option<&Node> {
    if matches!(art.kind, NodeKind::Path { .. } | NodeKind::Compound { .. }) {
        return Some(art);
    }
    art.children()?.iter().find_map(|c| mask_target(c))
}

/// The outline of `n`'s opacity mask (see [`mask_target`]).
pub fn mask_shape_of(n: &Node) -> Option<PathData> {
    shape_of(mask_target(&n.mask.as_ref()?.art)?)
}

/// Give `n`'s opacity mask the outline `p`. → whether it has a mask path to take it.
pub fn set_mask_shape(n: &mut Node, p: PathData) -> bool {
    fn walk(art: &mut Node, p: PathData) -> bool {
        if matches!(art.kind, NodeKind::Path { .. } | NodeKind::Compound { .. }) {
            return set_shape(art, p);
        }
        let Some(children) = art.children_mut() else { return false };
        let Some(i) = children.iter().position(|c| mask_target(c).is_some()) else { return false };
        walk(Arc::make_mut(&mut children[i]), p)
    }
    match n.mask.as_mut() {
        Some(m) => walk(Arc::make_mut(&mut m.art), p),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_geom::{Point, SubPath};

    fn tri(dx: f64) -> PathData {
        PathData::single(SubPath::polyline(&[Point::new(dx, 0.0), Point::new(dx + 40.0, 0.0), Point::new(dx + 20.0, 30.0)], true))
    }

    #[test]
    fn a_correspondence_is_computed_once_and_the_ends_are_exact() {
        let (a, b) = (tri(0.0), tri(1000.0));
        let o = MorphOptions::default();
        let m1 = morph(&a, &b, &o);
        let m2 = morph(&a, &b, &o);
        assert!(Arc::ptr_eq(&m1, &m2), "the second lookup hits the cache");
        let other = morph(&a, &b, &MorphOptions { linear: true, ..o });
        assert!(!Arc::ptr_eq(&m1, &other), "other options, another correspondence");
        assert_eq!(between(&a, &b, &o, 0.0), a);
        assert_eq!(between(&a, &b, &o, 1.0), b);
        let mid = between(&a, &b, &o, 0.5);
        let x = mid.bounds().map(|r| r.center().x).unwrap_or_default();
        assert!((x - 520.0).abs() < 1e-6, "{x}");
        // many other shapes later the cache stays bounded
        for k in 0..(2 * CAPACITY) {
            let _ = morph(&a, &tri(k as f64), &o);
        }
        assert!(cache().lock().map(|c| c.map.len()).unwrap_or(0) <= CAPACITY);
    }
}
