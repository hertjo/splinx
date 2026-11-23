//! Select → Start Global Edit: the selected object and every object with the same shape (moved,
//! rotated or scaled copies of it, optionally only those of the same size or appearance) are edited
//! together, like instances of a symbol that was never made one.
//!
//! Matching compares the anchor points and handles of two objects (a path, or a group or compound
//! path of them, part by part): the structure must agree (subpaths, anchor counts, closed or open)
//! and a similarity transform — a move, a rotation and a uniform scale, optionally a reflection —
//! must carry one point set onto the other ([`fit`]). A closed path also matches when it starts at
//! another anchor or runs the other way round.
//!
//! While Global Edit is on, every edit of the source is passed on inside the same edit (so as one
//! undo step, and live while dragging): each match becomes the source again, carried by the
//! transform that maps the source onto it before the edit ([`propagate`]). Moving, rotating or
//! scaling the source as a whole moves only the source. Matched on shape alone, a match keeps its
//! own appearance; matched on appearance too, it takes the source's.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::{Document, Node, NodeId, NodeKind};
use splinx_geom::{Affine, Anchor, PathData, Point, SubPath};

use super::*;

/// Relative misfit (RMS distance of the points over the source's size) under which two shapes are
/// the same by default.
pub const DEFAULT_TOLERANCE: f64 = 1e-3;
/// Most anchors a single closed path is tried at every start point for.
const MAX_CYCLIC: usize = 256;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "select.globalEdit",
            "Start Global Edit",
            ["Select"],
            None,
            "{on?: bool (default: toggles), id?: the source (default: the selected object), appearance?: false (only objects with the same appearance too; they also take the source's appearance), size?: \"any\"|\"same\" (\"any\"), rotation?: true (rotated copies match), reflection?: false (mirrored copies match), tolerance?: 0.001 (relative misfit), scope?: \"document\"|\"artboard\" (the source's artboard)} edit the selected object together with every object of the same shape: while on, each edit of the source is passed on to them in the same undo step; moving, rotating or scaling the source as a whole moves only it → {on, source, matches: [{id, scale, rotation, reflected}]}",
            has_doc,
            toggle
        ),
        cmd!(
            query "select.globalEdit.status",
            "Global Edit Status",
            [],
            None,
            "{} → {on, source?, matches: [ids], appearance}",
            always,
            status
        ),
        cmd!(
            query "select.sameShape",
            "Same Shape",
            [],
            None,
            "{id?, appearance?, size?, rotation?, reflection?, tolerance?, scope?, select?: false (select them with the source)} the objects with the selected object's shape, as Global Edit finds them → {source, matches: [{id, scale, rotation, reflected, misfit}]}",
            has_doc,
            same_shape
        ),
    ]
}

/// The objects Global Edit edits together (per document; not saved).
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalEdit {
    pub source: NodeId,
    pub matches: Vec<NodeId>,
    /// Matched on appearance too: matches take the source's whole look.
    pub appearance: bool,
    pub opts: MatchOptions,
}

/// Which copies count as the same shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchOptions {
    pub appearance: bool,
    pub same_size: bool,
    pub rotation: bool,
    pub reflection: bool,
    pub tolerance: f64,
}

impl Default for MatchOptions {
    fn default() -> Self {
        Self { appearance: false, same_size: false, rotation: true, reflection: false, tolerance: DEFAULT_TOLERANCE }
    }
}

/// A similarity transform found between two point sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub xf: Affine,
    pub scale: f64,
    /// Degrees, counter-clockwise on the page.
    pub rotation: f64,
    pub reflected: bool,
    /// RMS distance of the mapped points over the target's size.
    pub misfit: f64,
}

/// The least-squares similarity transform carrying the points `x` onto `y` (same length): with the
/// points as complex numbers about their centroids, $a = \sum \bar{x}_k y_k / \sum |x_k|^2$ (or
/// $\sum x_k y_k / \sum |x_k|^2$ for a reflection, $z \mapsto a\bar{z}$). `None` when `x` is a single
/// point or the lengths differ.
pub fn fit(x: &[Point], y: &[Point], reflection: bool) -> Option<Fit> {
    let n = x.len();
    if n == 0 || n != y.len() {
        return None;
    }
    let mean = |v: &[Point]| v.iter().fold((0.0, 0.0), |a, p| (a.0 + p.x, a.1 + p.y));
    let (sx, sy) = (mean(x), mean(y));
    let (mx, my) = ((sx.0 / n as f64, sx.1 / n as f64), (sy.0 / n as f64, sy.1 / n as f64));
    let (mut sxx, mut syy) = (0.0, 0.0);
    // Σ conj(x) y and Σ x y.
    let (mut c_re, mut c_im, mut r_re, mut r_im) = (0.0, 0.0, 0.0, 0.0);
    for (p, q) in x.iter().zip(y) {
        let (a, b) = (p.x - mx.0, p.y - mx.1);
        let (c, d) = (q.x - my.0, q.y - my.1);
        sxx += a * a + b * b;
        syy += c * c + d * d;
        c_re += a * c + b * d;
        c_im += a * d - b * c;
        r_re += a * c - b * d;
        r_im += a * d + b * c;
    }
    if !(sxx > 1e-18 && sxx.is_finite() && syy.is_finite()) {
        return None;
    }
    let candidates = [(false, c_re / sxx, c_im / sxx), (true, r_re / sxx, r_im / sxx)];
    let mut best: Option<Fit> = None;
    for (refl, p, q) in candidates {
        if refl && !reflection {
            continue;
        }
        // z ↦ a z (or a z̄) about the centroids, as an affine map.
        let lin = if refl { Affine::new([p, q, q, -p, 0.0, 0.0]) } else { Affine::new([p, q, -q, p, 0.0, 0.0]) };
        let t = Point::new(my.0, my.1) - lin * Point::new(mx.0, mx.1);
        let xf = Affine::translate(t) * lin;
        let res: f64 = x.iter().zip(y).map(|(p, q)| (xf * *p - *q).hypot2()).sum();
        let misfit = (res / syy.max(1e-18)).sqrt();
        let scale = p.hypot(q);
        // Counter-clockwise on the page (y grows down), as object.rotate counts.
        let rotation = -q.atan2(p).to_degrees();
        let f = Fit { xf, scale, rotation, reflected: refl, misfit };
        if best.is_none_or(|b| f.misfit < b.misfit) {
            best = Some(f);
        }
    }
    best
}

/// The structure (tags) and the points (anchors and handles) Global Edit compares, of a path or a
/// group or compound path of paths (in order). `None` for anything else.
pub fn signature(n: &Node) -> Option<(Vec<u32>, Vec<Point>)> {
    let mut tags = vec![];
    let mut pts = vec![];
    sig_into(n, &mut tags, &mut pts).then_some((tags, pts))
}

fn sig_into(n: &Node, tags: &mut Vec<u32>, pts: &mut Vec<Point>) -> bool {
    match &n.kind {
        NodeKind::Path { path, .. } if n.equation.is_none() => {
            tags.push(1);
            path_sig(path, tags, pts);
            true
        }
        NodeKind::Group { children, clip } => {
            tags.extend([2, u32::from(*clip), children.len() as u32]);
            children.iter().all(|c| sig_into(c, tags, pts))
        }
        NodeKind::Compound { children, .. } => {
            tags.extend([3, children.len() as u32]);
            children.iter().all(|c| sig_into(c, tags, pts))
        }
        _ => false,
    }
}

fn path_sig(path: &PathData, tags: &mut Vec<u32>, pts: &mut Vec<Point>) {
    tags.push(path.subpaths.len() as u32);
    for sp in &path.subpaths {
        tags.push(u32::from(sp.closed));
        tags.push(sp.anchors.len() as u32);
        for a in &sp.anchors {
            pts.extend([a.p, a.h_in, a.h_out]);
        }
    }
}

/// A closed path's anchors from another start and in either direction (a path drawn from another
/// corner is the same shape).
fn variants(path: &PathData) -> Vec<PathData> {
    let [sp] = path.subpaths.as_slice() else { return vec![path.clone()] };
    if !sp.closed || sp.anchors.len() > MAX_CYCLIC {
        return vec![path.clone()];
    }
    let n = sp.anchors.len();
    let rev: Vec<Anchor> = sp.anchors.iter().rev().map(|a| Anchor { p: a.p, h_in: a.h_out, h_out: a.h_in, kind: a.kind }).collect();
    let mut out = Vec::with_capacity(2 * n);
    for dir in [&sp.anchors, &rev] {
        for s in 0..n {
            let mut v = dir.clone();
            v.rotate_left(s);
            out.push(PathData::single(SubPath::new(v, true)));
        }
    }
    out
}

/// How `target` is the source's shape: the transform carrying `src` onto it, when within the options.
pub fn match_of(src: &Node, target: &Node, o: &MatchOptions) -> Option<Fit> {
    let (tags, pts) = signature(src)?;
    if o.appearance && (src.appearance != target.appearance || src.opacity != target.opacity || src.blend != target.blend) {
        return None;
    }
    let candidates: Vec<(Vec<u32>, Vec<Point>)> = match (&src.kind, &target.kind) {
        (NodeKind::Path { .. }, NodeKind::Path { path, .. }) if target.equation.is_none() => variants(path)
            .into_iter()
            .map(|p| {
                let (mut t, mut q) = (vec![1], vec![]);
                path_sig(&p, &mut t, &mut q);
                (t, q)
            })
            .collect(),
        _ => signature(target).into_iter().collect(),
    };
    let size = pts_size(&pts);
    candidates
        .into_iter()
        .filter(|(t, _)| *t == tags)
        .filter_map(|(_, q)| fit(&pts, &q, o.reflection))
        .filter(|f| f.misfit <= o.tolerance)
        .filter(|f| !o.same_size || (f.scale - 1.0).abs() <= o.tolerance.max(1e-9) * 10.0)
        .filter(|f| o.rotation || f.rotation.abs() < 0.05 || (f.reflected && (f.rotation.abs() - 180.0).abs() < 0.05))
        .filter(|_| size > 0.0)
        .min_by(|a, b| a.misfit.total_cmp(&b.misfit))
}

fn pts_size(p: &[Point]) -> f64 {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for q in p {
        (x0, y0, x1, y1) = (x0.min(q.x), y0.min(q.y), x1.max(q.x), y1.max(q.y));
    }
    (x1 - x0).hypot(y1 - y0)
}

fn options(p: &Value, cmd: &str) -> Result<MatchOptions> {
    let size = str_param(p, "size").unwrap_or("any");
    if !["any", "same"].contains(&size) {
        return Err(bad(cmd, "size must be \"any\" or \"same\""));
    }
    let tolerance = f64_or(p, "tolerance", DEFAULT_TOLERANCE);
    if !(tolerance.is_finite() && (0.0..=0.5).contains(&tolerance)) {
        return Err(bad(cmd, "tolerance must be between 0 and 0.5"));
    }
    Ok(MatchOptions {
        appearance: bool_or(p, "appearance", false),
        same_size: size == "same",
        rotation: bool_or(p, "rotation", true),
        reflection: bool_or(p, "reflection", false),
        tolerance,
    })
}

/// The source: `id`, else the one selected object.
fn source(s: &Session, p: &Value, cmd: &str) -> Result<NodeId> {
    if let Some(id) = id_param(p, "id") {
        return Ok(id);
    }
    match s.doc()?.selection.objects.as_slice() {
        [id] => Ok(*id),
        [] => Err(bad(cmd, "select one object (a path, or a group of paths)")),
        _ => Err(bad(cmd, "select just one object: the one to edit with its copies")),
    }
}

/// Every object with the source's shape, in paint order, with its fit.
pub fn find(d: &Document, src: NodeId, o: &MatchOptions, artboard_only: bool) -> Result<Vec<(NodeId, Fit)>> {
    let n = d.node(src).ok_or(EngineError::NoNode(src))?;
    if signature(n).is_none() {
        return Err(bad("select.globalEdit", "Global Edit works on paths and groups of paths"));
    }
    let board = if artboard_only {
        let c = n.geometric_bounds().map(|b| b.center());
        c.and_then(|c| d.artboards.iter().find(|a| a.rect.contains(c)).map(|a| a.rect))
    } else {
        None
    };
    // The source's ancestors and descendants can't be its copies.
    let mut family = vec![src];
    let mut cur = d.parent_of(src);
    while let Some(p) = cur {
        family.push(p);
        cur = d.parent_of(p);
    }
    n.walk(&mut |c| family.push(c.id));
    let mut out = vec![];
    for l in d.layers.iter().filter(|l| l.visible && !l.locked) {
        let mut stack: Vec<&Arc<Node>> = l.children().map(|c| c.iter().rev().collect()).unwrap_or_default();
        while let Some(c) = stack.pop() {
            if !c.visible || c.locked {
                continue;
            }
            if !family.contains(&c.id) {
                let inside = board.is_none_or(|b| c.geometric_bounds().is_some_and(|r| b.contains(r.center())));
                if inside && let Some(f) = match_of(n, c, o) {
                    out.push((c.id, f));
                    // A matching group's parts are part of it.
                    continue;
                }
            }
            if let Some(ch) = c.children() {
                stack.extend(ch.iter().rev());
            }
        }
    }
    Ok(out)
}

fn matches_json(m: &[(NodeId, Fit)]) -> Value {
    json!(
        m.iter()
            .map(|(id, f)| json!({"id": id.0, "scale": f.scale, "rotation": f.rotation, "reflected": f.reflected, "misfit": f.misfit}))
            .collect::<Vec<_>>()
    )
}

fn toggle(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "select.globalEdit";
    let on = p.get("on").and_then(Value::as_bool).unwrap_or(s.doc()?.global_edit.is_none());
    if !on {
        s.doc_mut()?.global_edit = None;
        return Ok(json!({"on": false}));
    }
    let src = source(s, p, C)?;
    let o = options(p, C)?;
    let artboard_only = match str_param(p, "scope").unwrap_or("document") {
        "document" => false,
        "artboard" => true,
        _ => return Err(bad(C, "scope must be \"document\" or \"artboard\"")),
    };
    let found = find(&s.doc()?.doc, src, &o, artboard_only)?;
    if found.is_empty() {
        s.doc_mut()?.global_edit = None;
        return Err(bad(C, "no other object has this shape (try a larger tolerance, or allow rotated, scaled or mirrored copies)"));
    }
    s.doc_mut()?.global_edit = Some(GlobalEdit { source: src, matches: found.iter().map(|m| m.0).collect(), appearance: o.appearance, opts: o });
    Ok(json!({"on": true, "source": src.0, "matches": matches_json(&found)}))
}

fn status(s: &mut Session, _: &Value) -> Result<Value> {
    Ok(match s.active().and_then(|d| d.global_edit.as_ref()) {
        Some(g) => {
            json!({"on": true, "source": g.source.0, "matches": g.matches.iter().map(|i| i.0).collect::<Vec<_>>(), "appearance": g.appearance})
        }
        None => json!({"on": false, "matches": []}),
    })
}

fn same_shape(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "select.sameShape";
    let src = source(s, p, C)?;
    let o = options(p, C)?;
    let found = find(&s.doc()?.doc, src, &o, str_param(p, "scope") == Some("artboard"))?;
    if bool_or(p, "select", false) {
        let ids: Vec<NodeId> = std::iter::once(src).chain(found.iter().map(|m| m.0)).collect();
        s.select(|_, sel| sel.set(ids))?;
    }
    Ok(json!({"source": src.0, "matches": matches_json(&found)}))
}

/// Pass an edit of the source on to its matches (`before`: the document the edit started from,
/// where every match is a transformed copy of the source). Called by every document edit while
/// Global Edit is on; ends it when the source is gone.
pub(crate) fn propagate(before: &Document, doc: &mut Document, ge: &mut GlobalEdit) {
    let Some(new) = doc.node(ge.source).cloned() else {
        // The source was deleted (or ungrouped away): nothing to edit together any more.
        ge.matches.clear();
        return;
    };
    let Some(old) = before.node(ge.source) else { return };
    if *old == new {
        return;
    }
    // Moved, rotated or scaled as a whole (same points up to a similarity): only the source moves.
    if let (Some((t0, p0)), Some((t1, p1))) = (signature(old), signature(&new))
        && t0 == t1
        && fit(&p0, &p1, true).is_some_and(|f| f.misfit < 1e-9)
        && old.appearance == new.appearance
    {
        return;
    }
    let exact = MatchOptions { appearance: false, same_size: false, rotation: true, reflection: true, tolerance: ge.opts.tolerance.max(1e-6) };
    let scaling = splinx_doc::Scaling::from(true);
    ge.matches.retain(|id| doc.node(*id).is_some());
    for id in ge.matches.clone() {
        let (Some(was), Some(now)) = (before.node(id), doc.node(id)) else { continue };
        // Edited by itself in the same edit (it was selected too): leave it.
        if was != now {
            continue;
        }
        let Some(f) = match_of(old, was, &exact) else { continue };
        let mut copy = doc.reid(&new);
        copy.transform(f.xf, scaling);
        copy.id = id;
        if !ge.appearance {
            keep_look(&mut copy, was);
        }
        // Keep what isn't the shape: name, visibility, lock, attributes.
        copy.name = was.name.clone();
        copy.visible = was.visible;
        copy.locked = was.locked;
        if let Some(slot) = doc.node_mut(id) {
            *slot = copy;
        }
    }
}

/// Matched on shape alone: a match keeps its own appearance (part by part for groups).
fn keep_look(copy: &mut Node, was: &Node) {
    copy.appearance = was.appearance.clone();
    copy.opacity = was.opacity;
    copy.blend = was.blend;
    if let (Some(cs), Some(ws)) = (copy.children_mut(), was.children())
        && cs.len() == ws.len()
    {
        for (c, w) in cs.iter_mut().zip(ws) {
            keep_look(Arc::make_mut(c), w);
        }
    }
}

#[cfg(test)]
#[path = "tests_globaledit.rs"]
mod tests;
