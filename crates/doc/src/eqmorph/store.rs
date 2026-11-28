//! The typeset steps posing reads, and the correspondences between them, kept process-wide.
//!
//! An animation frame is computed in this crate, which never runs LaTeX: the engine typesets every step's source
//! (in the background in the app, first thing in exports) and puts the result here ([`put`]). A frame then looks
//! both ends of a transition up ([`get`]) and their correspondence ([`correspondence`]), computed once per pair and
//! options. A step whose source isn't here yet holds the last pose it has.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use super::Spanned;
use super::correspond::{Correspondence, Hint, MatchOptions, correspond};

/// How many typeset sources are kept.
pub const SOURCES: usize = 1024;
/// How many correspondences are kept.
pub const PAIRS: usize = 256;

/// A kept correspondence: its two ends, options, result and when it was last used.
type PairEntry = (Arc<Spanned>, Arc<Spanned>, PairKey, Arc<Correspondence>, u64);

/// A recoloured copy: the source, its colours, the copy and when it was last used.
type RecolouredEntry = (Arc<Spanned>, Vec<u32>, Arc<Spanned>, u64);

#[derive(Default)]
struct Store {
    sources: HashMap<(String, String), (Arc<Spanned>, u64)>,
    pairs: HashMap<u64, PairEntry>,
    /// Typeset steps with glyph colours carried into them ([`recoloured`]): (source, fills) → the copy, last used.
    recoloured: HashMap<u64, RecolouredEntry>,
    tick: u64,
}

/// What a correspondence depends on besides its two ends.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PairKey {
    pub hints: Vec<Hint>,
    pub cancel: Vec<String>,
    pub copies: bool,
    pub force: bool,
    pub replace: bool,
}

fn store() -> &'static Mutex<Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Store::default()))
}

fn lock() -> std::sync::MutexGuard<'static, Store> {
    // a thread that panicked while holding the lock left consistent maps
    store().lock().unwrap_or_else(|e| e.into_inner())
}

/// Keep `s` (typeset with preamble `head`) for posing.
pub fn put(head: &str, s: Arc<Spanned>) {
    let mut st = lock();
    st.tick += 1;
    let tick = st.tick;
    if st.sources.len() >= SOURCES
        && let Some(old) = st.sources.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone())
    {
        st.sources.remove(&old);
    }
    st.sources.insert((head.to_string(), s.latex.clone()), (s, tick));
}

/// The typeset step `latex` with preamble `head`, if it has been put here.
pub fn get(head: &str, latex: &str) -> Option<Arc<Spanned>> {
    let mut st = lock();
    st.tick += 1;
    let tick = st.tick;
    let e = st.sources.get_mut(&(head.to_string(), latex.to_string()))?;
    e.1 = tick;
    Some(e.0.clone())
}

/// Is the step there (without marking it used)?
pub fn has(head: &str, latex: &str) -> bool {
    lock().sources.contains_key(&(head.to_string(), latex.to_string()))
}

/// `s` with its glyphs in colours `fills` (one per glyph, 0: the equation's), made once per source and colours, so
/// the same copy (and its correspondences) serves every frame.
pub fn recoloured(s: &Arc<Spanned>, fills: &[u32]) -> Arc<Spanned> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (Arc::as_ptr(s) as usize, fills).hash(&mut h);
    let fp = h.finish();
    let mut st = lock();
    st.tick += 1;
    let tick = st.tick;
    if let Some(e) = st.recoloured.get_mut(&fp)
        && Arc::ptr_eq(&e.0, s)
        && e.1 == fills
    {
        e.3 = tick;
        return e.2.clone();
    }
    let mut copy = (**s).clone();
    for (g, f) in copy.glyphs.iter_mut().zip(fills) {
        g.fill = *f;
    }
    let copy = Arc::new(copy);
    if st.recoloured.len() >= PAIRS
        && let Some(old) = st.recoloured.iter().min_by_key(|(_, e)| e.3).map(|(k, _)| *k)
    {
        st.recoloured.remove(&old);
    }
    st.recoloured.insert(fp, (s.clone(), fills.to_vec(), copy.clone(), tick));
    copy
}

/// The correspondence of `a` and `b` under `key`, computed once (outside the lock) and kept.
pub fn correspondence(a: &Arc<Spanned>, b: &Arc<Spanned>, key: &PairKey) -> Arc<Correspondence> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (Arc::as_ptr(a) as usize, Arc::as_ptr(b) as usize, key).hash(&mut h);
    let fp = h.finish();
    {
        let mut st = lock();
        st.tick += 1;
        let tick = st.tick;
        if let Some(e) = st.pairs.get_mut(&fp)
            && Arc::ptr_eq(&e.0, a)
            && Arc::ptr_eq(&e.1, b)
            && e.2 == *key
        {
            e.4 = tick;
            return e.3.clone();
        }
    }
    let c = Arc::new(correspond(
        a,
        b,
        &MatchOptions { hints: &key.hints, cancel: &key.cancel, copies: key.copies, force: key.force, replace: key.replace },
    ));
    let mut st = lock();
    if st.pairs.len() >= PAIRS
        && let Some(old) = st.pairs.iter().min_by_key(|(_, e)| e.4).map(|(k, _)| *k)
    {
        st.pairs.remove(&old);
    }
    let tick = st.tick;
    st.pairs.insert(fp, (a.clone(), b.clone(), key.clone(), c.clone(), tick));
    c
}
