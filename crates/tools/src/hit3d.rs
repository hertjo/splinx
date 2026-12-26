//! Clicking objects drawn by a 3D effect (Effect › 3D and Materials): they hit where their solid
//! is drawn, not where their flat outline lies. [`hit_test`] is [`splinx_doc::hit::hit_test`] with
//! that rule, for the Selection and Direct Selection tools.

use splinx_doc::hit::{Hit, HitKind, HitOptions};
use splinx_doc::{Document, Node, NodeKind};
use splinx_geom::Point;
use splinx_geom::hit::fill_contains;

/// What the 3D effect of a node draws, for hit testing: its bounds and its faces.
type Faces = Option<(splinx_geom::Rect, Vec<(kurbo::BezPath, splinx_geom::FillRule)>)>;

/// A fingerprint of everything that shapes `n`'s 3D art: the ids, effect settings, geometry and bounds of it and
/// all it holds (cheap: no drawing).
fn fingerprint(n: &Node) -> u64 {
    use std::hash::{Hash, Hasher};
    fn walk(n: &Node, h: &mut std::collections::hash_map::DefaultHasher) {
        n.id.0.hash(h);
        n.visible.hash(h);
        for e in &n.appearance.effects {
            e.id.hash(h);
            e.visible.hash(h);
            e.params.to_string().hash(h);
        }
        if let Some(b) = n.geometric_bounds() {
            [b.x0, b.y0, b.x1, b.y1].map(f64::to_bits).hash(h);
        }
        if let NodeKind::Path { path, .. } = &n.kind {
            path.subpaths.len().hash(h);
        }
        for c in n.children().into_iter().flatten() {
            walk(c, h);
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    walk(n, &mut h);
    h.finish()
}

/// The faces `n`'s 3D effect draws, worked out once per shape: hovering asks for them on every pointer move, and
/// building a scene of many solids takes tens of milliseconds.
fn faces(n: &Node) -> std::sync::Arc<Faces> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<u64, Arc<Faces>>>> = OnceLock::new();
    let key = fingerprint(n);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let made: Faces = splinx_effects::three_d_art(n).and_then(|art| {
        let bounds = art.visual_bounds()?;
        let paths = art
            .children()
            .into_iter()
            .flatten()
            .filter_map(|f| match &f.kind {
                NodeKind::Path { path, rule, .. } => Some((path.to_bezpath(), *rule)),
                _ => None,
            })
            .collect();
        Some((bounds, paths))
    });
    let made = Arc::new(made);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 64 {
            c.clear();
        }
        c.insert(key, made.clone());
    }
    made
}

/// Is `p` on the faces `n`'s 3D effect draws (within `tol`)?
fn on_solid(n: &Node, p: Point, tol: f64) -> bool {
    // a detail view is its frame: the outline it draws on its source must not take the source's clicks
    if splinx_effects::is_detail(n) {
        let tol = tol + n.appearance.outset();
        return match &n.kind {
            NodeKind::Path { path, rule, .. } => {
                n.geometric_bounds().is_some_and(|b| b.inflate(tol, tol).contains(p)) && {
                    let bez = path.to_bezpath();
                    fill_contains(&bez, *rule, p) || splinx_geom::hit::stroke_contains(&bez, 0.0, tol, p)
                }
            }
            _ => false,
        };
    }
    let f = faces(n);
    let Some((bounds, paths)) = f.as_ref() else { return false };
    if !bounds.inflate(tol, tol).contains(p) {
        return false;
    }
    paths.iter().any(|(path, rule)| fill_contains(path, *rule, p))
}

fn any_three_d(n: &Node) -> bool {
    splinx_effects::has_three_d(n) || n.children().is_some_and(|c| c.iter().any(|c| any_three_d(c)))
}

/// The topmost object under `p`, as [`splinx_doc::hit::hit_test`], except that an object with a
/// 3D effect is hit on its drawn solid (as a whole: its group or path is the leaf).
pub fn hit_test(doc: &Document, p: Point, opt: HitOptions) -> Option<Hit> {
    let flat = splinx_doc::hit::hit_test(doc, p, opt);
    if opt.outline || !doc.layers.iter().any(|l| any_three_d(l)) {
        return flat;
    }
    // Walk the tree top-down in paint order: the first 3D solid under `p`, or the flat hit if its
    // leaf comes first.
    fn walk(n: &Node, p: Point, opt: HitOptions, flat: Option<&Hit>, chain: &mut Vec<splinx_doc::NodeId>, layers: usize) -> Option<Option<Hit>> {
        if !n.visible || n.locked || n.is_template() {
            return None;
        }
        chain.push(n.id);
        let found = if splinx_effects::has_three_d(n) {
            on_solid(n, p, opt.tol).then(|| Some(Hit { leaf: n.id, ancestry: chain.clone(), kind: HitKind::Fill, contents_of: None, layers }))
        } else if flat.is_some_and(|h| h.leaf == n.id) {
            Some(flat.cloned())
        } else {
            let layers = layers + usize::from(n.is_layer());
            n.children().and_then(|ch| ch.iter().rev().find_map(|c| walk(c, p, opt, flat, chain, layers)))
        };
        chain.pop();
        found
    }
    let mut chain = Vec::new();
    for layer in doc.layers.iter().rev() {
        if let Some(found) = walk(layer, p, opt, flat.as_ref(), &mut chain, 0) {
            return found;
        }
    }
    flat
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::color::{Color, Paint};
    use splinx_doc::{Appearance, Effect, NodeId};
    use splinx_geom::{PathData, SubPath};

    use super::*;

    #[test]
    fn a_solid_is_hit_where_it_is_drawn() {
        let mut doc = Document::new(500.0, 500.0);
        let sq = PathData::single(SubPath::polyline(
            &[Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 100.0), Point::new(0.0, 100.0)],
            true,
        ));
        let mut n = Node::path(NodeId(900), sq, Appearance::basic(Paint::solid(Color::rgb(0.2, 0.4, 0.9)), Paint::None, 0.0));
        n.appearance.effects.push(Effect {
            id: "threeD.extrude".into(),
            params: json!({"depth": 80, "rotateX": 0, "rotateY": 60, "rotateZ": 0}),
            visible: true,
        });
        let art = splinx_effects::three_d_art(&n).unwrap();
        let b = art.visual_bounds().unwrap();
        let layer = doc.layers.first().map(|l| l.id).unwrap();
        doc.node_mut(layer).unwrap().children_mut().unwrap().push(std::sync::Arc::new(n));
        // a point on the solid outside the flat square
        let inside_art_only = (0..400)
            .map(|i| Point::new(b.x0 + (b.x1 - b.x0) * (i % 20) as f64 / 20.0, b.y0 + (b.y1 - b.y0) * (i / 20) as f64 / 20.0))
            .find(|q| on_solid(doc.node(NodeId(900)).unwrap(), *q, 0.0) && !(0.0..=100.0).contains(&q.x));
        let q = inside_art_only.expect("the turned solid reaches outside the square");
        assert_eq!(hit_test(&doc, q, HitOptions::default()).map(|h| h.leaf), Some(NodeId(900)));
        assert!(splinx_doc::hit::hit_test(&doc, q, HitOptions::default()).is_none(), "the flat test misses it");
    }
}
