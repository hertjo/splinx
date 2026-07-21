//! What changed between two runs of a script: the Script panel compares a document before and
//! after a run and the canvas shows the difference ([`crate::script`] keeps the snapshots and
//! draws the overlay).
//!
//! A run redraws a figure from scratch (live mode deletes everything and draws it again), so its
//! objects get new ids every time: objects are matched by what they look like. Each object of the
//! layers (a group, compound path or text counts as one) gets fingerprints:
//! - `full`: its geometry (anchor points quantized to 0.01 pt) and appearance (paint, stroke,
//!   opacity, blending, effects; text content and style);
//! - `geometry`: the geometry alone, in place (a recoloured object keeps it);
//! - `shape`: its structure (kinds, subpaths, anchor counts, text) and size to 0.5 pt, with its
//!   appearance: a moved object keeps it, even when the script wrote its coordinates rounded;
//! - `style`: the appearance alone (a reshaped object keeps it);
//! - `content`: a text object's characters.
//!
//! Matching is a multiset match on `full` (identical objects, duplicates counted: unchanged), then
//! the objects left are paired as changed by `geometry`, `content`, `shape`, then `style` among
//! objects that overlap or are close, then by kind among mostly overlapping ones while few are
//! left. What is still left was added (after) or removed (before). Buckets are hashed, so large documents cost
//! a pass over their objects; pairing inside one bucket looks at every pair only while the bucket
//! is small.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use jonzier_doc::{Node, NodeKind};
use jonzier_geom::{Point, Rect};

/// Objects read from one snapshot at most (the rest are left out of the comparison).
pub const MAX_OBJECTS: usize = 500_000;
/// Pairs looked at inside one bucket (beyond: paired in reading order, or not at all).
const MAX_PAIRS: usize = 4096;
/// Objects left at most, before and after, for the last pairing by kind and closeness.
const MAX_LEFT: usize = 256;

/// One object of a snapshot and its fingerprints.
#[derive(Clone, Debug)]
pub struct Item {
    pub node: Arc<Node>,
    pub kind: u8,
    pub full: u64,
    pub geometry: u64,
    pub shape: u64,
    pub style: u64,
    /// A text object's characters (0: not text).
    pub content: u64,
    pub bounds: Option<Rect>,
}

/// The objects of `layers`, in paint order (hidden ones aren't drawn: left out). Sublayers are
/// walked into; anything else counts as one object.
pub fn objects(layers: &[Arc<Node>]) -> Vec<Item> {
    let mut out = vec![];
    for l in layers {
        collect(l, &mut out);
    }
    out
}

fn collect(n: &Arc<Node>, out: &mut Vec<Item>) {
    if !n.visible || out.len() >= MAX_OBJECTS {
        return;
    }
    if let NodeKind::Layer { children, .. } = &n.kind {
        for c in children {
            collect(c, out);
        }
        return;
    }
    out.push(item(n));
}

/// The fingerprints of one object.
pub fn item(n: &Arc<Node>) -> Item {
    let bounds = n.geometric_bounds();
    let mut f = Fp::default();
    feed(n, &mut f, 0);
    let full = {
        let mut h = DefaultHasher::new();
        (f.geometry.finish(), f.style.finish()).hash(&mut h);
        h.finish()
    };
    let style = f.style.finish();
    let shape = {
        let mut h = DefaultHasher::new();
        let size = bounds.map_or((0, 0), |b| (coarse(b.width()), coarse(b.height())));
        (f.shape.finish(), style, size).hash(&mut h);
        h.finish()
    };
    Item { node: n.clone(), kind: kind_of(n), full, geometry: f.geometry.finish(), shape, style, content: f.content, bounds }
}

fn kind_of(n: &Node) -> u8 {
    match n.kind {
        NodeKind::Layer { .. } => 0,
        NodeKind::Group { .. } => 1,
        NodeKind::Path { .. } => 2,
        NodeKind::Compound { .. } => 3,
        NodeKind::Text(_) => 4,
        NodeKind::Image(_) => 5,
        NodeKind::SymbolInstance { .. } => 6,
        NodeKind::Blend { .. } => 7,
        NodeKind::Envelope { .. } => 8,
        NodeKind::Mesh(_) => 9,
        NodeKind::Repeat(_) => 10,
    }
}

#[derive(Default)]
struct Fp {
    geometry: DefaultHasher,
    shape: DefaultHasher,
    style: DefaultHasher,
    content: u64,
}

/// A coordinate to 0.01 pt (non-finite values hash alike).
fn q(x: f64) -> i64 {
    if x.is_finite() { (x * 100.0).round() as i64 } else { i64::MIN }
}

/// Hash `value`'s debug text (appearance, text styles: everything their look depends on).
fn debug_hash(h: &mut impl Hasher, value: &impl std::fmt::Debug) {
    struct W<'a, H: Hasher>(&'a mut H);
    impl<H: Hasher> std::fmt::Write for W<'_, H> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.write(s.as_bytes());
            Ok(())
        }
    }
    // Writing into a hasher can't fail.
    let _ = std::fmt::write(&mut W(h), format_args!("{value:?}"));
}

/// A size to 0.5 pt.
fn coarse(x: f64) -> i64 {
    if x.is_finite() { (x * 2.0).round() as i64 } else { i64::MIN }
}

fn point(f: &mut Fp, p: Point) {
    (q(p.x), q(p.y)).hash(&mut f.geometry);
}

/// A transform: all of it is geometry, its linear part (not where it puts things) shape.
fn affine(f: &mut Fp, a: &jonzier_geom::Affine) {
    let c = a.as_coeffs();
    for k in c.iter().take(4) {
        q(*k * 100.0).hash(&mut f.geometry);
        coarse(*k * 100.0).hash(&mut f.shape);
    }
    point(f, Point::new(c[4], c[5]));
}

/// Feed `n` (and what it holds) into the fingerprints. `depth` caps how deep groups are read.
fn feed(n: &Node, f: &mut Fp, depth: usize) {
    kind_of(n).hash(&mut f.geometry);
    kind_of(n).hash(&mut f.shape);
    kind_of(n).hash(&mut f.style);
    // What the object looks like as a whole.
    (n.visible, n.opacity.to_bits(), n.mask.is_some(), n.isolate, n.knockout_shape).hash(&mut f.style);
    debug_hash(&mut f.style, &n.blend);
    debug_hash(&mut f.style, &n.knockout);
    debug_hash(&mut f.style, &n.appearance);
    if depth > 64 {
        return;
    }
    match &n.kind {
        NodeKind::Path { path, rule, clipping, guide, .. } => {
            (*clipping, *guide).hash(&mut f.style);
            debug_hash(&mut f.style, rule);
            path.subpaths.len().hash(&mut f.geometry);
            path.subpaths.len().hash(&mut f.shape);
            for sp in &path.subpaths {
                (sp.closed, sp.anchors.len()).hash(&mut f.geometry);
                (sp.closed, sp.anchors.len()).hash(&mut f.shape);
                for a in &sp.anchors {
                    point(f, a.p);
                    point(f, a.h_in);
                    point(f, a.h_out);
                }
            }
        }
        NodeKind::Text(t) => {
            let text = t.plain_text();
            let mut h = DefaultHasher::new();
            text.hash(&mut h);
            f.content = h.finish() | 1;
            text.hash(&mut f.geometry);
            text.hash(&mut f.shape);
            affine(f, &t.xf);
            // Its style, wherever it is.
            let mut styled = (**t).clone();
            styled.xf = jonzier_geom::Affine::IDENTITY;
            styled.cached_bounds = None;
            styled.wrap.clear();
            debug_hash(&mut f.style, &styled);
        }
        NodeKind::SymbolInstance { symbol, xf } => {
            symbol.hash(&mut f.style);
            affine(f, xf);
        }
        NodeKind::Image(img) => {
            // Rare in figures: anything about it counts as geometry and look.
            debug_hash(&mut f.geometry, img);
            debug_hash(&mut f.shape, img);
        }
        NodeKind::Mesh(m) => {
            debug_hash(&mut f.geometry, m);
            debug_hash(&mut f.shape, m);
        }
        NodeKind::Layer { children, clip, .. } | NodeKind::Group { children, clip } => {
            clip.hash(&mut f.style);
            children.len().hash(&mut f.geometry);
            for c in children {
                feed(c, f, depth + 1);
            }
        }
        NodeKind::Compound { children, rule } => {
            debug_hash(&mut f.style, rule);
            for c in children {
                feed(c, f, depth + 1);
            }
        }
        NodeKind::Blend { children, spec } => {
            debug_hash(&mut f.style, spec);
            for c in children {
                feed(c, f, depth + 1);
            }
        }
        NodeKind::Envelope { content, kind, fidelity, options, frame, .. } => {
            debug_hash(&mut f.geometry, kind);
            debug_hash(&mut f.shape, kind);
            (q(*fidelity)).hash(&mut f.style);
            debug_hash(&mut f.style, options);
            affine(f, frame);
            for c in content {
                feed(c, f, depth + 1);
            }
        }
        NodeKind::Repeat(spec) => {
            debug_hash(&mut f.geometry, &spec.kind);
            debug_hash(&mut f.shape, &spec.kind);
            for c in &spec.source {
                feed(c, f, depth + 1);
            }
        }
    }
}

/// How close objects must be to pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Near {
    Any,
    /// Overlapping or close ([`near`]).
    Close,
    /// Mostly overlapping: their bounds' intersection over union at least 0.6.
    Overlap,
}

impl Near {
    fn allows(self, a: Option<Rect>, b: Option<Rect>) -> bool {
        match self {
            Near::Any => true,
            Near::Close => near(a, b),
            Near::Overlap => {
                let (Some(a), Some(b)) = (a, b) else { return false };
                let i = a.intersect(b);
                let inter = i.width().max(0.0) * i.height().max(0.0);
                let union = a.area() + b.area() - inter;
                union > 0.0 && inter / union >= 0.6
            }
        }
    }
}

/// A fingerprint objects are paired by.
type Key = fn(&Item) -> u64;

/// How two snapshots differ: indices into the `before` and `after` objects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    pub unchanged: usize,
    /// (before, after) pairs: the same object, changed (moved, recoloured, reshaped).
    pub changed: Vec<(usize, usize)>,
    pub added: Vec<usize>,
    pub removed: Vec<usize>,
}

impl Diff {
    /// No difference anyone could see.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.added.is_empty() && self.removed.is_empty()
    }
}

fn center(r: Option<Rect>) -> Option<Point> {
    r.map(|r| r.center())
}

/// How far apart two objects are (centre to centre; unknown bounds: far).
fn distance(a: Option<Rect>, b: Option<Rect>) -> f64 {
    match (center(a), center(b)) {
        (Some(p), Some(q)) => {
            let d = p.distance(q);
            if d.is_finite() { d } else { f64::MAX }
        }
        _ => f64::MAX,
    }
}

/// Whether two objects overlap or are close (within half the larger one's diagonal, 1 pt at least).
fn near(a: Option<Rect>, b: Option<Rect>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let overlap = a.intersect(b);
    if overlap.width() > 0.0 && overlap.height() > 0.0 {
        return true;
    }
    let diag = |r: Rect| r.width().hypot(r.height());
    distance(Some(a), Some(b)) <= (0.5 * diag(a).max(diag(b))).max(1.0)
}

/// Compare `before` and `after`.
pub fn diff(before: &[Item], after: &[Item]) -> Diff {
    let mut d = Diff::default();
    // Identical objects (duplicates counted).
    let mut by_full: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, it) in before.iter().enumerate().rev() {
        by_full.entry(it.full).or_default().push(i);
    }
    let mut old_taken = vec![false; before.len()];
    let mut new_left = vec![];
    for (j, it) in after.iter().enumerate() {
        match by_full.get_mut(&it.full).and_then(Vec::pop) {
            Some(i) => {
                old_taken[i] = true;
                d.unchanged += 1;
            }
            None => new_left.push(j),
        }
    }
    let mut old_left: Vec<usize> = (0..before.len()).filter(|i| !old_taken[*i]).collect();
    // The rest: the same object, changed.
    let passes: [(Key, Near); 4] = [(|i| i.geometry, Near::Any), (|i| i.content, Near::Any), (|i| i.shape, Near::Any), (|i| i.style, Near::Close)];
    for (key, close) in passes {
        if old_left.is_empty() || new_left.is_empty() {
            break;
        }
        pair_by(before, after, &mut old_left, &mut new_left, key, close, &mut d.changed);
    }
    if !old_left.is_empty() && !new_left.is_empty() && old_left.len() <= MAX_LEFT && new_left.len() <= MAX_LEFT {
        pair_by(before, after, &mut old_left, &mut new_left, |i| u64::from(i.kind) + 1, Near::Overlap, &mut d.changed);
    }
    d.changed.sort_unstable();
    d.removed = old_left;
    d.added = new_left;
    d
}

/// Pair objects left before and after that share `key` (0: no key), the closest first, as close
/// as `near_by` asks.
fn pair_by(
    before: &[Item],
    after: &[Item],
    old_left: &mut Vec<usize>,
    new_left: &mut Vec<usize>,
    key: Key,
    near_by: Near,
    out: &mut Vec<(usize, usize)>,
) {
    let mut old_by: HashMap<u64, Vec<usize>> = HashMap::new();
    for &i in old_left.iter() {
        let k = before.get(i).map_or(0, key);
        if k != 0 {
            old_by.entry(k).or_default().push(i);
        }
    }
    let mut new_by: HashMap<u64, Vec<usize>> = HashMap::new();
    for &j in new_left.iter() {
        let k = after.get(j).map_or(0, key);
        if k != 0 && old_by.contains_key(&k) {
            new_by.entry(k).or_default().push(j);
        }
    }
    let mut paired_old = std::collections::HashSet::new();
    let mut paired_new = std::collections::HashSet::new();
    for (k, news) in &new_by {
        let Some(olds) = old_by.get(k) else { continue };
        let bounds_old = |i: usize| before.get(i).and_then(|x| x.bounds);
        let bounds_new = |j: usize| after.get(j).and_then(|x| x.bounds);
        if olds.len().saturating_mul(news.len()) <= MAX_PAIRS {
            // Every pair, the closest first.
            let mut pairs: Vec<(f64, usize, usize)> = vec![];
            for &i in olds {
                for &j in news {
                    if !near_by.allows(bounds_old(i), bounds_new(j)) {
                        continue;
                    }
                    pairs.push((distance(bounds_old(i), bounds_new(j)), i, j));
                }
            }
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
            for (_, i, j) in pairs {
                if !paired_old.contains(&i) && !paired_new.contains(&j) {
                    paired_old.insert(i);
                    paired_new.insert(j);
                    out.push((i, j));
                }
            }
        } else if near_by == Near::Any {
            // Many alike (a grid of dots that all moved): in reading order.
            let order = |v: &[usize], items: &[Item]| {
                let mut v = v.to_vec();
                let at = |i: usize| center(items.get(i).and_then(|x| x.bounds)).unwrap_or(Point::ZERO);
                v.sort_by(|a, b| at(*a).y.total_cmp(&at(*b).y).then(at(*a).x.total_cmp(&at(*b).x)).then(a.cmp(b)));
                v
            };
            for (i, j) in order(olds, before).into_iter().zip(order(news, after)) {
                paired_old.insert(i);
                paired_new.insert(j);
                out.push((i, j));
            }
        }
    }
    old_left.retain(|i| !paired_old.contains(i));
    new_left.retain(|j| !paired_new.contains(j));
}

#[cfg(test)]
mod tests {
    use jonzier_doc::color::{Color, Paint};
    use jonzier_doc::{Appearance, NodeId};
    use jonzier_geom::shapes;

    use super::*;

    /// Ids differ on every redraw: every object gets a fresh one.
    fn next_id() -> NodeId {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(1000);
        NodeId(N.fetch_add(1, Ordering::Relaxed))
    }

    fn rect(x: f64, y: f64, w: f64, h: f64, color: Color) -> Arc<Node> {
        Arc::new(Node::path(next_id(), shapes::rectangle(Rect::new(x, y, x + w, y + h)), Appearance::basic(Paint::solid(color), Paint::None, 0.0)))
    }

    fn curve(dy: f64, color: Color) -> Arc<Node> {
        let mut bp = jonzier_geom::BezPath::new();
        bp.move_to((0.0, 50.0 + dy));
        bp.curve_to((30.0, 0.0 + dy), (60.0, 100.0 + dy), (100.0, 50.0 + dy));
        Arc::new(Node::path(next_id(), jonzier_geom::PathData::from_bezpath(&bp), Appearance::basic(Paint::None, Paint::solid(color), 1.5)))
    }

    fn label(text: &str, x: f64, y: f64) -> Arc<Node> {
        let t = jonzier_doc::text::TextObject::point(Point::new(x, y), text, Default::default());
        Arc::new(Node::new(next_id(), NodeKind::Text(Box::new(t))))
    }

    fn layer(children: Vec<Arc<Node>>) -> Vec<Arc<Node>> {
        let mut l = Node::layer(next_id(), "Layer 1", jonzier_doc::LayerColor::Preset(0));
        if let Some(c) = l.children_mut() {
            *c = children;
        }
        vec![Arc::new(l)]
    }

    fn red() -> Color {
        Color::rgb8(200, 30, 30)
    }
    fn blue() -> Color {
        Color::rgb8(30, 60, 200)
    }

    fn compare(a: Vec<Arc<Node>>, b: Vec<Arc<Node>>) -> Diff {
        diff(&objects(&layer(a)), &objects(&layer(b)))
    }

    fn counts(d: &Diff) -> (usize, usize, usize, usize) {
        (d.unchanged, d.changed.len(), d.added.len(), d.removed.len())
    }

    #[test]
    fn a_redraw_of_the_same_figure_is_unchanged() {
        let draw = || vec![rect(0.0, 0.0, 10.0, 10.0, red()), curve(0.0, blue()), label("$x$", 5.0, 80.0)];
        let d = compare(draw(), draw());
        assert_eq!(counts(&d), (3, 0, 0, 0));
        assert!(d.is_empty());
        // Below 0.01 pt nothing changed.
        let d = compare(vec![rect(0.0, 0.0, 10.0, 10.0, red())], vec![rect(0.001, 0.0, 10.0, 10.0, red())]);
        assert_eq!(counts(&d), (1, 0, 0, 0));
    }

    #[test]
    fn moved_recoloured_and_reshaped_objects_changed() {
        // Moved far away: the same shape and look elsewhere.
        let d = compare(
            vec![rect(0.0, 0.0, 10.0, 10.0, red()), rect(50.0, 0.0, 5.0, 5.0, blue())],
            vec![rect(300.0, 200.0, 10.0, 10.0, red()), rect(50.0, 0.0, 5.0, 5.0, blue())],
        );
        assert_eq!(counts(&d), (1, 1, 0, 0));
        assert_eq!(d.changed, [(0, 0)]);
        // Recoloured in place.
        let d = compare(vec![curve(0.0, red())], vec![curve(0.0, blue())]);
        assert_eq!(counts(&d), (0, 1, 0, 0));
        // Reshaped (a parameter of the curve), the same colour, overlapping.
        let d = compare(vec![curve(0.0, red())], vec![curve(8.0, red())]);
        assert_eq!(counts(&d), (0, 1, 0, 0));
        // A label moved: the same text.
        let d = compare(vec![label("peak", 10.0, 10.0)], vec![label("peak", 200.0, 90.0)]);
        assert_eq!(counts(&d), (0, 1, 0, 0));
    }

    #[test]
    fn a_label_moved_with_rounded_coordinates_changed() {
        // The package writes coordinates to 0.001: a moved glyph's points don't move alike.
        let glyph = |dx: f64| {
            let r = |v: f64| (v * 1000.0).round() / 1000.0;
            let mut bp = jonzier_geom::BezPath::new();
            bp.move_to((r(10.123_4 + dx), r(20.456_7)));
            bp.curve_to((r(12.345_6 + dx), r(18.0)), (r(15.678_9 + dx), r(25.0)), (r(17.004_9 + dx), r(20.5)));
            bp.close_path();
            Arc::new(Node::path(next_id(), jonzier_geom::PathData::from_bezpath(&bp), Appearance::basic(Paint::solid(red()), Paint::None, 0.0)))
        };
        let d = compare(vec![glyph(0.0)], vec![glyph(37.004_6)]);
        assert_eq!(counts(&d), (0, 1, 0, 0));
    }

    #[test]
    fn another_curve_in_another_style_is_added_not_changed() {
        let wave = |amp: f64, color: Color| {
            let mut bp = jonzier_geom::BezPath::new();
            bp.move_to((0.0, 50.0));
            for k in 1..=20 {
                let x = f64::from(k) * 10.0;
                bp.line_to((x, 50.0 + amp * (x / 30.0).sin()));
            }
            Arc::new(Node::path(next_id(), jonzier_geom::PathData::from_bezpath(&bp), Appearance::basic(Paint::None, Paint::solid(color), 1.0)))
        };
        let d = compare(vec![wave(20.0, red())], vec![wave(-5.0, blue())]);
        assert_eq!(counts(&d), (0, 0, 1, 1));
    }

    #[test]
    fn added_and_removed_objects() {
        let d = compare(vec![rect(0.0, 0.0, 10.0, 10.0, red())], vec![rect(0.0, 0.0, 10.0, 10.0, red()), curve(0.0, blue())]);
        assert_eq!(counts(&d), (1, 0, 1, 0));
        assert_eq!(d.added, [1]);
        let d = compare(vec![rect(0.0, 0.0, 10.0, 10.0, red()), label("gone", 0.0, 50.0)], vec![rect(0.0, 0.0, 10.0, 10.0, red())]);
        assert_eq!(counts(&d), (1, 0, 0, 1));
        assert_eq!(d.removed, [1]);
        // Something else far away in another style: one removed, one added (not a change).
        let d = compare(vec![rect(0.0, 0.0, 10.0, 10.0, red())], vec![curve(300.0, blue())]);
        assert_eq!(counts(&d), (0, 0, 1, 1));
        // Hidden objects aren't drawn: left out.
        let mut hidden = (*rect(0.0, 0.0, 10.0, 10.0, red())).clone();
        hidden.visible = false;
        assert!(objects(&layer(vec![Arc::new(hidden)])).is_empty());
    }

    #[test]
    fn duplicates_are_counted() {
        let dots = |n: usize| (0..n).map(|_| rect(5.0, 5.0, 2.0, 2.0, red())).collect::<Vec<_>>();
        assert_eq!(counts(&compare(dots(3), dots(3))), (3, 0, 0, 0));
        assert_eq!(counts(&compare(dots(3), dots(5))), (3, 0, 2, 0));
        assert_eq!(counts(&compare(dots(4), dots(1))), (1, 0, 0, 3));
    }

    #[test]
    fn many_alike_objects_that_all_moved_pair_up() {
        // 100 × 100 dots shifted by 1 pt: one bucket too big to try every pair.
        let grid = |dx: f64| (0..10_000).map(|k| rect(f64::from(k % 100) * 4.0 + dx, f64::from(k / 100) * 4.0, 1.0, 1.0, red())).collect::<Vec<_>>();
        let t0 = std::time::Instant::now();
        let d = compare(grid(0.0), grid(1.0));
        assert_eq!(counts(&d), (0, 10_000, 0, 0));
        assert!(t0.elapsed() < std::time::Duration::from_secs(20), "{:?}", t0.elapsed());
    }

    #[test]
    fn groups_count_as_one_object() {
        let g = |dx: f64| Arc::new(Node::group(next_id(), vec![rect(dx, 0.0, 5.0, 5.0, red()), rect(dx + 10.0, 0.0, 5.0, 5.0, blue())]));
        assert_eq!(counts(&compare(vec![g(0.0)], vec![g(0.0)])), (1, 0, 0, 0));
        assert_eq!(counts(&compare(vec![g(0.0)], vec![g(40.0)])), (0, 1, 0, 0));
    }

    proptest::proptest! {
        /// Any two sets of objects: no panic, and the counts add up on both sides.
        #[test]
        fn matching_never_panics_and_counts_add_up(
            a in proptest::collection::vec((0u8..4, -50.0f64..50.0, -50.0f64..50.0, 0.0f64..20.0, 0u8..3), 0..40),
            b in proptest::collection::vec((0u8..4, -50.0f64..50.0, -50.0f64..50.0, 0.0f64..20.0, 0u8..3), 0..40),
        ) {
            let make = |v: &[(u8, f64, f64, f64, u8)]| v.iter().map(|&(kind, x, y, s, c)| {
                let color = [red(), blue(), Color::rgb8(0, 0, 0)][usize::from(c)];
                match kind {
                    0 => rect(x.round(), y.round(), s.round(), s.round(), color),
                    1 => curve(y.round(), color),
                    2 => label(if c == 0 { "a" } else { "b" }, x.round(), y.round()),
                    _ => Arc::new(Node::group(next_id(), vec![rect(x, y, s, s, color)])),
                }
            }).collect::<Vec<_>>();
            let (before, after) = (objects(&layer(make(&a))), objects(&layer(make(&b))));
            let d = diff(&before, &after);
            proptest::prop_assert_eq!(d.unchanged + d.changed.len() + d.removed.len(), before.len());
            proptest::prop_assert_eq!(d.unchanged + d.changed.len() + d.added.len(), after.len());
            let mut olds: Vec<usize> = d.changed.iter().map(|p| p.0).chain(d.removed.iter().copied()).collect();
            olds.sort_unstable();
            olds.dedup();
            proptest::prop_assert_eq!(olds.len(), d.changed.len() + d.removed.len(), "each object once");
        }
    }
}
