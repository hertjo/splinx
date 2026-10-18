//! Which script line drew which object ([`Node::source`]): lookups both ways, for the Script
//! panel's click-to-source (canvas → code, code → canvas).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Document, Node, NodeId, Source};

/// The source of `id`: its own, else that of the first object inside it that has one (a group of
/// drawn shapes), else that of the closest container around it that has one.
pub fn source_of(doc: &Document, id: NodeId) -> Option<&Source> {
    let n = doc.node(id)?;
    if let Some(s) = n.source.get().or_else(|| first_inside(n)) {
        return Some(s);
    }
    let chain = doc.ancestry(id)?;
    chain.iter().rev().skip(1).filter_map(|a| doc.node(*a)).find_map(|a| a.source.get())
}

fn first_inside(n: &Node) -> Option<&Source> {
    n.children()?.iter().find_map(|c| c.source.get().or_else(|| first_inside(c)))
}

/// Whether `s` was drawn in `run` (any run: `None`) by `file` (`None`: the script that ran).
fn in_run(s: &Source, run: Option<u64>, file: Option<&str>) -> bool {
    run.is_none_or(|r| s.run == r) && s.file.as_deref() == file
}

/// The objects whose source has `line` in its call chain (the line drew them, or called the code
/// that did), outermost first: an object that has a source stands for everything inside it.
pub fn objects_of(layers: &[Arc<Node>], line: u32, run: Option<u64>, file: Option<&str>) -> Vec<NodeId> {
    let mut out = vec![];
    visit(layers, &mut |n, s| {
        if in_run(s, run, file) && s.lines.contains(&line) {
            out.push(n.id);
        }
    });
    out
}

/// How many objects each line drew (an object counts once for each line of its call chain).
pub fn line_counts(layers: &[Arc<Node>], run: Option<u64>, file: Option<&str>) -> BTreeMap<u32, usize> {
    let mut out = BTreeMap::new();
    visit(layers, &mut |_, s| {
        if in_run(s, run, file) {
            for (i, l) in s.lines.iter().enumerate() {
                // A recursive helper names a line more than once: count it once.
                if !s.lines.get(..i).is_some_and(|before| before.contains(l)) {
                    *out.entry(*l).or_insert(0) += 1;
                }
            }
        }
    });
    out
}

/// Every object with a source, outermost first (what's inside one isn't visited).
fn visit<'a>(nodes: &'a [Arc<Node>], f: &mut impl FnMut(&'a Node, &'a Source)) {
    for n in nodes {
        match n.source.get() {
            Some(s) => f(n, s),
            None => {
                if let Some(ch) = n.children() {
                    visit(ch, f);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LayerColor, SourceTag};
    use splinx_geom::{Point, shapes};

    fn shape(d: &mut Document, lines: &[u32], run: u64) -> Node {
        let mut n = Node::path(d.alloc_id(), shapes::line(Point::ZERO, Point::new(1.0, 1.0)), Default::default());
        if !lines.is_empty() {
            n.source = SourceTag(Some(Arc::new(Source { run, file: None, lines: lines.to_vec() })));
        }
        n
    }

    #[test]
    fn lookups_both_ways() {
        let mut d = Document::new(100.0, 100.0);
        let layer = d.alloc_id();
        let a = shape(&mut d, &[5], 1);
        let b = shape(&mut d, &[9, 20], 1);
        let c = shape(&mut d, &[9, 21], 1);
        let old = shape(&mut d, &[5], 0);
        let plain = shape(&mut d, &[], 1);
        let (ia, ib, ic, iold, iplain) = (a.id, b.id, c.id, old.id, plain.id);
        let g = Node::group(d.alloc_id(), vec![Arc::new(b), Arc::new(c)]);
        let ig = g.id;
        let mut l = Node::layer(layer, "Layer 1", LayerColor::Preset(0));
        if let Some(ch) = l.children_mut() {
            ch.extend([a, g, old, plain].map(Arc::new));
        }
        d.layers = vec![Arc::new(l)];
        assert_eq!(source_of(&d, ia).map(Source::line), Some(5));
        // A group without a source: its first drawn object's.
        assert_eq!(source_of(&d, ig).map(|s| s.lines.clone()), Some(vec![9, 20]));
        assert_eq!(source_of(&d, iplain), None);
        assert_eq!(objects_of(&d.layers, 5, Some(1), None), vec![ia]);
        assert_eq!(objects_of(&d.layers, 5, None, None), vec![ia, iold]);
        assert_eq!(objects_of(&d.layers, 9, Some(1), None), vec![ib, ic]);
        assert_eq!(objects_of(&d.layers, 21, Some(1), None), vec![ic]);
        assert!(objects_of(&d.layers, 9, Some(1), Some("other.py")).is_empty());
        let counts = line_counts(&d.layers, Some(1), None);
        assert_eq!(counts.into_iter().collect::<Vec<_>>(), vec![(5, 1), (9, 2), (20, 1), (21, 1)]);
    }

    #[test]
    fn sources_are_never_saved_and_never_make_objects_unequal() {
        let mut d = Document::new(100.0, 100.0);
        let a = shape(&mut d, &[3], 1);
        let mut b = a.clone();
        b.source = SourceTag::default();
        assert_eq!(a, b);
        let json = serde_json::to_string(&a).unwrap();
        assert!(!json.contains("source"), "{json}");
    }
}
