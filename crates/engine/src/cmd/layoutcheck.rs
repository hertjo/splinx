//! View › Check Layout (`document.checkLayout`): the usual layout faults of a figure, found from the document's
//! own objects, whoever drew them (by hand, by commands, by a script or by the agent).
//!
//! The kinds are those of the Python checker (`splinx.check`):
//!
//! * `overlap`: two labels overlap (glyph against glyph, not box against box);
//! * `off-canvas`: a label or an image runs past its artboard;
//! * `crossed`: a stroked path runs through a label's glyphs;
//! * `covered`: a label lies partly over a filled shape or an image (wholly inside one is on purpose: a box and its
//!   label, a backdrop);
//! * `tiny`: a label is set smaller than `minPt` at the document's size;
//! * `empty`: nothing is drawn.
//!
//! **Labels.** Text objects, live equations and outlined text (a path tagged with the text it draws, as scripts
//! draw `sx.text` and `sx.tex`). A label's glyph area is the union of its glyphs' ink boxes: for text, from the
//! text layout (each glyph's outline, placed); for an equation or outlined text, from its outlines (one box per
//! contour). Its box is their union, so a label is measured by its ink, never by its frame or line height.
//!
//! **Geometry.** Strokes are the paths' real curves, flattened to within 0.1 pt and widened by half their stroke
//! weight; filled regions are the paths themselves under their fill rule, and how much of a label lies on one is
//! the area of their intersection (a Pathfinder intersection, `splinx_pathops`), not of two bounding boxes.
//!
//! **Order.** What a label stands on matters: the last filled shape drawn before it that holds it whole (a backdrop,
//! the box it is written in) hides everything drawn before that shape, so neither a line nor a shape under it
//! counts. Shapes and lines drawn by the same script line as the label (a label's own backing) are part of it.
//!
//! **Opting out.** An object whose name or Attributes note contains `lint-ok` is left out, with everything in it
//! (a group marked so leaves out all its members).
//!
//! **Cost.** Every pair test goes through a uniform grid of the items' boxes, so a document of 10,000 objects
//! checks in a fraction of a second.

use std::collections::HashSet;

use serde_json::{Value, json};
use splinx_color::Paint;
use splinx_doc::{Document, Node, NodeId, NodeKind};
use splinx_geom::{FillRule, PathData, Point, Rect, SubPath};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "document.checkLayout",
        "Check Layout",
        ["View"],
        None,
        "{ids?: [id] (only issues that involve these objects or their members; every object still counts as an obstacle), artboard?: 0-based index (only objects on it, checked against its edges; default: each object against the artboard it lies on), minPt?: smallest label size in pt at the document's size (4.5), tol?: pt below which overlaps and overruns are ignored (0.3), maxIssues?: (500)} find layout faults from the objects themselves: overlap (two labels' glyphs overlap), off-canvas (text or an image runs past the artboard), crossed (a stroked path runs through a label's glyphs), covered (a label lies partly over a filled shape or image; wholly inside is fine), tiny (text below minPt), empty (nothing drawn). Labels are text objects, live equations and text drawn as outlines (paths made with path.create's `label`). An object whose name or note contains `lint-ok` is left out. → {issues: [{kind, message, ids (the label first), bounds: [x0, y0, x1, y1], lines?: [the script line that drew each id, 0: none]}], checked: objects looked at, truncated: issues past maxIssues}",
        has_doc,
        run
    )]
}

/// What [`check`] looks for.
#[derive(Clone, Debug)]
pub struct CheckOptions {
    /// Only issues involving these objects (or their members); `None`: all.
    pub ids: Option<Vec<NodeId>>,
    /// Only objects on this artboard, checked against its edges.
    pub artboard: Option<usize>,
    /// Labels smaller than this (pt, at the document's size) are `tiny`.
    pub min_pt: f64,
    /// Overlaps and overruns smaller than this (pt) are ignored.
    pub tol: f64,
    /// Issues listed at most.
    pub max_issues: usize,
}

impl Default for CheckOptions {
    fn default() -> Self {
        Self { ids: None, artboard: None, min_pt: 4.5, tol: 0.3, max_issues: 500 }
    }
}

/// One layout fault.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// `overlap`, `off-canvas`, `crossed`, `covered`, `tiny` or `empty`.
    pub kind: &'static str,
    pub message: String,
    /// The objects involved, the label first.
    pub ids: Vec<NodeId>,
    /// Where it is (document points).
    pub bounds: Rect,
    /// The script line that drew each of `ids` (0: none known).
    pub lines: Vec<u32>,
}

impl Issue {
    pub fn to_json(&self) -> Value {
        let b = self.bounds;
        let mut v = json!({
            "kind": self.kind,
            "message": self.message,
            "ids": self.ids.iter().map(|i| i.0).collect::<Vec<_>>(),
            "bounds": [b.x0, b.y0, b.x1, b.y1],
        });
        if self.lines.iter().any(|l| *l > 0) {
            v["lines"] = json!(self.lines);
        }
        v
    }
}

/// The result of [`check`].
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub issues: Vec<Issue>,
    /// Objects looked at (lint-ok ones not counted).
    pub checked: usize,
    /// Issues found past `max_issues`.
    pub truncated: usize,
}

impl Report {
    pub fn to_json(&self) -> Value {
        json!({
            "issues": self.issues.iter().map(Issue::to_json).collect::<Vec<_>>(),
            "checked": self.checked,
            "truncated": self.truncated,
        })
    }
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "document.checkLayout";
    let st = s.doc()?;
    let artboard = match p.get("artboard") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let i = v.as_u64().ok_or_else(|| bad(C, "`artboard` is a 0-based index"))? as usize;
            if i >= st.doc.artboards.len() {
                return Err(bad(C, format!("no artboard {i} (the document has {})", st.doc.artboards.len())));
            }
            Some(i)
        }
    };
    let d = CheckOptions::default();
    let opts = CheckOptions {
        ids: ids_param(p, "ids").filter(|v| !v.is_empty()),
        artboard,
        min_pt: f64_or(p, "minPt", d.min_pt).max(0.0),
        tol: f64_or(p, "tol", d.tol).max(0.0),
        max_issues: p.get("maxIssues").and_then(Value::as_u64).map_or(d.max_issues, |n| n as usize),
    };
    Ok(check(&st.doc, &opts).to_json())
}

// ---------- items ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    /// A stroke (a path may give a stroke and a fill).
    Line,
    /// A filled region.
    Fill,
    Image,
}

/// A filled region: an axis-aligned rectangle (most backdrops and boxes, unrotated images) or a path.
#[derive(Clone, Debug)]
enum Region {
    Rect(Rect),
    Path(PathData, FillRule),
}

#[derive(Clone, Debug)]
struct Item {
    kind: Kind,
    id: NodeId,
    /// Paint order (bottom first).
    order: usize,
    /// Ink box (text: of its glyphs; a line: of its widened polylines; a fill or image: of its region).
    bbox: Rect,
    /// Text: its glyphs' ink boxes.
    glyphs: Vec<Rect>,
    label: String,
    /// Text: its smallest size, as the document sets it.
    size: f64,
    /// Outlined text: pieces of one label (one path per colour) share a nonzero group.
    group: u64,
    /// Line: polylines and half the stroke weight.
    polys: Vec<Vec<Point>>,
    half: f64,
    /// Fill and image.
    region: Option<Region>,
    line: u32,
}

struct Walk<'a> {
    items: Vec<Item>,
    order: usize,
    db: &'a splinx_text::FontDb,
}

/// Is the object marked `lint-ok` (in its name or its Attributes note)?
pub fn lint_ok(n: &Node) -> bool {
    n.name.as_deref().is_some_and(|s| s.contains("lint-ok")) || n.attrs.as_deref().is_some_and(|a| a.note.contains("lint-ok"))
}

/// Text drawn as glyph outlines (a path or compound path a script tagged with its text): a label.
fn outlined(n: &Node) -> Option<&splinx_doc::OutlinedLabel> {
    matches!(n.kind, NodeKind::Path { clipping: false, guide: false, .. } | NodeKind::Compound { .. })
        .then(|| n.attrs.as_deref()?.label.as_ref())
        .flatten()
}

fn source_line(n: &Node) -> u32 {
    n.source.get().map_or(0, |s| s.line())
}

fn clip_rect(r: Rect, clip: Option<Rect>) -> Option<Rect> {
    let r = match clip {
        Some(c) => r.intersect(c),
        None => r,
    };
    (r.width() >= 0.0 && r.height() >= 0.0 && r.x0.is_finite() && r.y1.is_finite()).then_some(r)
}

fn union_all(rs: &[Rect]) -> Option<Rect> {
    rs.iter().copied().reduce(|a, b| a.union(b))
}

fn paints(p: &Paint) -> bool {
    !p.is_none()
}

/// The ink boxes of a path's contours (an equation's outlines: one box per glyph contour).
fn contour_boxes(path: &PathData, out: &mut Vec<Rect>) {
    let mut bp = splinx_geom::BezPath::new();
    for sp in &path.subpaths {
        bp.truncate(0);
        sp.to_bezpath_into(&mut bp);
        if !bp.elements().is_empty() {
            out.push(kurbo::Shape::bounding_box(&bp));
        }
    }
}

fn collect_paths<'n>(n: &'n Node, out: &mut Vec<&'n PathData>) {
    match &n.kind {
        NodeKind::Path { path, clipping: false, guide: false, .. } => out.push(path),
        _ => {
            for c in n.children().into_iter().flatten() {
                if c.visible {
                    collect_paths(c, out);
                }
            }
        }
    }
}

/// An axis-aligned rectangle path (4 corners, straight sides)?
fn as_rect(path: &PathData) -> Option<Rect> {
    let [sp] = path.subpaths.as_slice() else { return None };
    if sp.anchors.len() != 4 || sp.anchors.iter().any(|a| a.has_in() || a.has_out()) {
        return None;
    }
    let p: Vec<Point> = sp.anchors.iter().map(|a| a.p).collect();
    let eq = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let sides = |o: usize| (0..4).all(|i| if (i + o).is_multiple_of(2) { eq(p[i].y, p[(i + 1) % 4].y) } else { eq(p[i].x, p[(i + 1) % 4].x) });
    (sides(0) || sides(1)).then(|| Rect::from_points(p[0], p[2]))
}

/// A path's subpaths as polylines within 0.1 pt of its curves.
fn flatten(path: &PathData, out: &mut Vec<Vec<Point>>) {
    let mut bp = splinx_geom::BezPath::new();
    for sp in &path.subpaths {
        if sp.anchors.len() < 2 {
            continue;
        }
        bp.truncate(0);
        sp.to_bezpath_into(&mut bp);
        let mut cur: Vec<Point> = vec![];
        kurbo::flatten(bp.elements().iter().copied(), 0.1, |el| match el {
            kurbo::PathEl::MoveTo(p) => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur = vec![p];
            }
            kurbo::PathEl::LineTo(p) => cur.push(p),
            kurbo::PathEl::ClosePath => {
                if let Some(&f) = cur.first() {
                    cur.push(f);
                }
            }
            _ => {}
        });
        if cur.len() > 1 {
            out.push(cur);
        }
    }
}

impl Walk<'_> {
    fn push(&mut self, mut it: Item, clip: Option<Rect>) {
        let Some(b) = clip_rect(it.bbox, clip) else { return };
        if clip.is_some() {
            it.glyphs.retain_mut(|g| clip_rect(*g, clip).map(|c| *g = c).is_some());
            if it.kind == Kind::Text && it.glyphs.is_empty() {
                return;
            }
        }
        it.bbox = b;
        self.items.push(it);
    }

    fn base(&self, kind: Kind, n: &Node, bbox: Rect) -> Item {
        Item {
            kind,
            id: n.id,
            order: self.order,
            bbox,
            glyphs: vec![],
            label: String::new(),
            size: 0.0,
            group: 0,
            polys: vec![],
            half: 0.0,
            region: None,
            line: source_line(n),
        }
    }

    /// A label from its glyph boxes.
    fn label(&mut self, n: &Node, glyphs: Vec<Rect>, label: String, size: f64, clip: Option<Rect>) {
        let Some(bbox) = union_all(&glyphs) else { return };
        let mut it = self.base(Kind::Text, n, bbox);
        it.glyphs = glyphs;
        it.label = label;
        it.size = size;
        self.push(it, clip);
    }

    /// A path's (or compound path's) fill and stroke.
    fn shape(&mut self, n: &Node, path: &PathData, rule: FillRule, clip: Option<Rect>) {
        let Some(geo) = path.bounds() else { return };
        let fill = n.appearance.fill().is_some_and(|f| f.visible && paints(&f.paint));
        if fill && path.subpaths.iter().any(|s| s.anchors.len() > 2 || (s.anchors.len() > 1 && s.anchors.iter().any(|a| a.has_in() || a.has_out()))) {
            let mut it = self.base(Kind::Fill, n, geo);
            it.region = Some(match as_rect(path) {
                Some(r) => Region::Rect(r),
                None => Region::Path(path.clone(), rule),
            });
            self.push(it, clip);
        }
        if let Some(st) = n.appearance.stroke().filter(|s| s.visible && paints(&s.paint) && s.width > 0.0) {
            let mut polys = vec![];
            flatten(path, &mut polys);
            if !polys.is_empty() {
                let half = st.width / 2.0;
                let mut it = self.base(Kind::Line, n, geo.inflate(half, half));
                it.polys = polys;
                it.half = half;
                self.push(it, clip);
            }
        }
    }

    fn visit(&mut self, n: &Node, clip: Option<Rect>) {
        if !n.visible || n.opacity <= 0.0 || lint_ok(n) {
            return;
        }
        self.order += 1;
        if let Some(eq) = &n.equation {
            let mut paths = vec![];
            collect_paths(n, &mut paths);
            let mut glyphs = vec![];
            for p in paths {
                contour_boxes(p, &mut glyphs);
            }
            self.label(n, glyphs, eq.latex.clone(), eq.shown_size(), clip);
            return;
        }
        if let Some(lab) = outlined(n) {
            let mut paths = vec![];
            collect_paths(n, &mut paths);
            let mut glyphs = vec![];
            for p in paths {
                contour_boxes(p, &mut glyphs);
            }
            self.label(n, glyphs, lab.text.clone(), lab.size, clip);
            if let Some(it) = self.items.last_mut().filter(|it| it.id == n.id) {
                it.group = lab.group;
            }
            return;
        }
        match &n.kind {
            NodeKind::Layer { children, clip: c, .. } | NodeKind::Group { children, clip: c } => self.container(n, children, *c, clip),
            NodeKind::Path { path, rule, clipping, guide, .. } => {
                if !*clipping && !*guide {
                    self.shape(n, path, *rule, clip);
                }
            }
            NodeKind::Compound { children, rule } => {
                let mut all = PathData::default();
                for ch in children.iter().filter(|c| c.visible) {
                    if let NodeKind::Path { path, .. } = &ch.kind {
                        all.subpaths.extend(path.subpaths.iter().cloned());
                    }
                }
                self.shape(n, &all, *rule, clip);
            }
            NodeKind::Text(t) => {
                let lay = splinx_text::layout(self.db, t);
                let glyphs: Vec<Rect> = lay
                    .glyphs
                    .iter()
                    .filter(|g| !g.outline.elements().is_empty())
                    .map(|g| t.xf.transform_rect_bbox(kurbo::Shape::bounding_box(&g.outline)))
                    .collect();
                let k = t.xf.determinant().abs().sqrt();
                let k = if k.is_finite() && k > 1e-12 { k } else { 1.0 };
                let size = t
                    .runs
                    .iter()
                    .filter(|r| r.text.chars().any(|c| !c.is_whitespace()))
                    .map(|r| r.style.size)
                    .fold(f64::INFINITY, f64::min);
                let size = if size.is_finite() { size * k } else { t.first_style().size * k };
                self.label(n, glyphs, t.plain_text(), size, clip);
            }
            NodeKind::Image(im) => {
                let r = Rect::new(0.0, 0.0, im.width as f64, im.height as f64);
                let bbox = im.xf.transform_rect_bbox(r);
                let c = im.xf.as_coeffs();
                let region = if (c[1].abs() < 1e-12 && c[2].abs() < 1e-12) || (c[0].abs() < 1e-12 && c[3].abs() < 1e-12) {
                    Region::Rect(bbox)
                } else {
                    let q = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].map(|p| im.xf * p);
                    Region::Path(PathData::single(SubPath::polyline(&q, true)), FillRule::NonZero)
                };
                let mut it = self.base(Kind::Image, n, bbox);
                it.region = Some(region);
                self.push(it, clip);
            }
            NodeKind::Mesh(m) => {
                if let Some(b) = m.bounds() {
                    let mut it = self.base(Kind::Fill, n, b);
                    it.region = Some(Region::Rect(b));
                    self.push(it, clip);
                }
            }
            // Live blends, envelopes, repeats and symbol instances: their art is generated; left out.
            _ => {}
        }
    }

    fn container(&mut self, n: &Node, children: &[std::sync::Arc<Node>], clipped: bool, clip: Option<Rect>) {
        if n.is_template() {
            return;
        }
        let mut clip = clip;
        let mut rest = children;
        if clipped && let Some((first, others)) = children.split_first() {
            clip = match (clip, first.geometric_bounds()) {
                (Some(a), Some(b)) => Some(a.intersect(b)),
                (a, b) => a.or(b),
            };
            rest = others;
        }
        for ch in rest {
            self.visit(ch, clip);
        }
    }
}

// ---------- spatial index ----------

/// A uniform grid over the items' boxes. Items covering many cells (backdrops, frames) sit in one list every query
/// returns.
struct Grid {
    x0: f64,
    y0: f64,
    cell: f64,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    big: Vec<u32>,
    seen: Vec<u32>,
    stamp: u32,
}

impl Grid {
    fn new(items: &[Item]) -> Self {
        let all = items.iter().map(|i| i.bbox).reduce(|a, b| a.union(b)).unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0));
        let n = items.len().max(1) as f64;
        let cell = ((all.width().max(1.0) * all.height().max(1.0) / n).sqrt() * 2.0).max(1.0);
        let cols = ((all.width() / cell).ceil() as usize).clamp(1, 1024);
        let rows = ((all.height() / cell).ceil() as usize).clamp(1, 1024);
        let cell = (all.width() / cols as f64).max(all.height() / rows as f64).max(1e-6);
        let mut g =
            Grid { x0: all.x0, y0: all.y0, cell, cols, rows, cells: vec![vec![]; cols * rows], big: vec![], seen: vec![0; items.len()], stamp: 0 };
        for (i, it) in items.iter().enumerate() {
            let (c0, r0, c1, r1) = g.span(it.bbox);
            if (c1 - c0 + 1) * (r1 - r0 + 1) > 64 {
                g.big.push(i as u32);
                continue;
            }
            for r in r0..=r1 {
                for c in c0..=c1 {
                    g.cells[r * g.cols + c].push(i as u32);
                }
            }
        }
        g
    }

    fn span(&self, b: Rect) -> (usize, usize, usize, usize) {
        let f = |v: f64, o: f64, n: usize| (((v - o) / self.cell).floor().max(0.0) as usize).min(n - 1);
        (f(b.x0, self.x0, self.cols), f(b.y0, self.y0, self.rows), f(b.x1, self.x0, self.cols), f(b.y1, self.y0, self.rows))
    }

    /// The items whose boxes may meet `b`, each once, in paint order.
    fn query(&mut self, b: Rect, out: &mut Vec<u32>) {
        out.clear();
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.iter_mut().for_each(|s| *s = 0);
            self.stamp = 1;
        }
        let (c0, r0, c1, r1) = self.span(b);
        for r in r0..=r1 {
            for c in c0..=c1 {
                for &i in &self.cells[r * self.cols + c] {
                    if self.seen[i as usize] != self.stamp {
                        self.seen[i as usize] = self.stamp;
                        out.push(i);
                    }
                }
            }
        }
        out.extend_from_slice(&self.big);
        // Items are collected in paint order: index order is paint order.
        out.sort_unstable();
    }
}

// ---------- geometry ----------

/// How far two boxes overlap across and down (negative: apart).
fn overlap(a: Rect, b: Rect) -> (f64, f64) {
    (a.x1.min(b.x1) - a.x0.max(b.x0), a.y1.min(b.y1) - a.y0.max(b.y0))
}

/// Does the segment p–q meet the rectangle (Liang–Barsky clipping)?
fn segment_hits(p: Point, q: Point, r: Rect) -> bool {
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (den, num) in [(-dx, p.x - r.x0), (dx, r.x1 - p.x), (-dy, p.y - r.y0), (dy, r.y1 - p.y)] {
        if den == 0.0 {
            if num < 0.0 {
                return false;
            }
        } else {
            let t = num / den;
            if den < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// The share of `r`'s area that lies in the region: the area of their intersection over `r`'s.
fn share(region: &Region, r: Rect) -> f64 {
    let a = r.area();
    if a <= 0.0 {
        return 0.0;
    }
    match region {
        Region::Rect(q) => {
            let (ix, iy) = overlap(*q, r);
            if ix <= 0.0 || iy <= 0.0 { 0.0 } else { ix * iy / a }
        }
        Region::Path(path, rule) => {
            let box_path = PathData::single(SubPath::polyline(
                &[Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)],
                true,
            ));
            let i = splinx_pathops::boolean(path, *rule, &box_path, FillRule::NonZero, splinx_pathops::BoolOp::Intersect);
            (splinx_pathops::area(&i, FillRule::NonZero) / a).clamp(0.0, 1.0)
        }
    }
}

fn short(s: &str) -> String {
    let s = s.replace('\n', " ");
    let n = 28;
    if s.chars().count() <= n { format!("'{s}'") } else { format!("'{}…'", s.chars().take(n - 1).collect::<String>()) }
}

/// The artboard an object is checked against: the one holding its centre, else the one it overlaps most.
fn artboard_for(doc: &Document, b: Rect) -> Option<Rect> {
    if let Some(i) = doc.artboard_at(b.center()) {
        return Some(doc.artboards[i].rect);
    }
    doc.artboards
        .iter()
        .map(|a| {
            let (ix, iy) = overlap(a.rect, b);
            (ix.max(0.0) * iy.max(0.0), a.rect)
        })
        .max_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, r)| r)
}

fn issue(kind: &'static str, message: String, its: &[&Item], bounds: Rect) -> Issue {
    Issue { kind, message, ids: its.iter().map(|i| i.id).collect(), bounds, lines: its.iter().map(|i| i.line).collect() }
}

// ---------- the check ----------

/// Check the document's layout.
pub fn check(doc: &Document, opts: &CheckOptions) -> Report {
    let mut w = Walk { items: vec![], order: 0, db: splinx_text::FontDb::global() };
    for l in &doc.layers {
        w.visit(l, None);
    }
    let board = opts.artboard.and_then(|i| doc.artboards.get(i)).map(|a| a.rect);
    let mut items = w.items;
    if let Some(ab) = board {
        items.retain(|it| {
            let (ix, iy) = overlap(ab, it.bbox);
            ix >= 0.0 && iy >= 0.0
        });
    }
    let checked = items.iter().map(|i| i.id).collect::<HashSet<_>>().len();
    let tol = opts.tol;
    if items.is_empty() {
        let b = board.or_else(|| doc.artboards.first().map(|a| a.rect)).unwrap_or_default();
        let empty = Issue { kind: "empty", message: "nothing is drawn".into(), ids: vec![], bounds: b, lines: vec![] };
        return Report { issues: if opts.ids.is_some() { vec![] } else { vec![empty] }, checked, truncated: 0 };
    }
    let mut out: Vec<Issue> = vec![];
    let mut grid = Grid::new(&items);
    let mut cand = vec![];
    let texts: Vec<usize> = (0..items.len()).filter(|&i| items[i].kind == Kind::Text).collect();

    // overlap: glyph boxes of two labels meet by more than tol both ways.
    for &a in &texts {
        grid.query(items[a].bbox, &mut cand);
        for &b in &cand {
            let b = b as usize;
            if b <= a || items[b].kind != Kind::Text || items[b].id == items[a].id || (items[a].group != 0 && items[a].group == items[b].group) {
                continue;
            }
            let (ta, tb) = (&items[a], &items[b]);
            let (ix, iy) = overlap(ta.bbox, tb.bbox);
            if ix <= tol || iy <= tol {
                continue;
            }
            let mut by = 0.0f64;
            let mut region: Option<Rect> = None;
            for ga in &ta.glyphs {
                for gb in &tb.glyphs {
                    let (x, y) = overlap(*ga, *gb);
                    if x > tol && y > tol {
                        by = by.max(x.min(y));
                        let r = ga.intersect(*gb);
                        region = Some(region.map_or(r, |q| q.union(r)));
                    }
                }
            }
            if let Some(r) = region {
                out.push(issue("overlap", format!("text {} and {} overlap by {by:.1} pt", short(&ta.label), short(&tb.label)), &[ta, tb], r));
            }
        }
    }

    // off-canvas: labels and images past their artboard.
    if !doc.artboards.is_empty() {
        for it in items.iter().filter(|i| matches!(i.kind, Kind::Text | Kind::Image)) {
            let Some(ab) = board.or_else(|| artboard_for(doc, it.bbox)) else { continue };
            let b = it.bbox;
            let past: Vec<String> = [("left", ab.x0 - b.x0), ("top", ab.y0 - b.y0), ("right", b.x1 - ab.x1), ("bottom", b.y1 - ab.y1)]
                .iter()
                .filter(|(_, d)| *d > tol)
                .map(|(e, d)| format!("the {e} edge by {d:.1} pt"))
                .collect();
            if !past.is_empty() {
                let what = if it.kind == Kind::Text { format!("text {}", short(&it.label)) } else { "an image".into() };
                out.push(issue("off-canvas", format!("{what} runs past {}", past.join(" and ")), &[it], b));
            }
        }
    }

    // What each label stands on: the last filled shape drawn before it that holds it whole (0: none).
    let mut plate = Vec::with_capacity(texts.len());
    for &t in &texts {
        let tb = items[t].bbox;
        grid.query(tb, &mut cand);
        let found = cand.iter().rev().map(|&i| &items[i as usize]).find(|s| {
            matches!(s.kind, Kind::Fill | Kind::Image)
                && s.order < items[t].order
                && s.bbox.x0 <= tb.x0 + tol
                && s.bbox.y0 <= tb.y0 + tol
                && s.bbox.x1 >= tb.x1 - tol
                && s.bbox.y1 >= tb.y1 - tol
                && s.region.as_ref().is_some_and(|r| share(r, tb) >= 0.92)
        });
        plate.push(found.map_or(0, |s| s.order));
    }

    // crossed: a stroke through the glyphs.
    for (k, &t) in texts.iter().enumerate() {
        let ti = &items[t];
        grid.query(ti.bbox, &mut cand);
        let mut hits: Vec<&Item> = vec![];
        for &l in &cand {
            let ln = &items[l as usize];
            if ln.kind != Kind::Line || ln.id == ti.id || ln.order < plate[k] || (ln.line > 0 && ln.line == ti.line) {
                continue;
            }
            let grow = ln.half - tol;
            let boxes: Vec<Rect> = ti
                .glyphs
                .iter()
                .map(|g| g.inflate(grow, grow))
                .filter(|g| {
                    let (x, y) = overlap(*g, ln.bbox);
                    g.width() > 0.0 && g.height() > 0.0 && x >= 0.0 && y >= 0.0
                })
                .collect();
            if boxes.is_empty() {
                continue;
            }
            let hit = ln.polys.iter().any(|poly| {
                poly.windows(2).any(|s| {
                    let sb = Rect::from_points(s[0], s[1]);
                    boxes.iter().any(|g| {
                        let (x, y) = overlap(sb, *g);
                        x >= 0.0 && y >= 0.0 && segment_hits(s[0], s[1], *g)
                    })
                })
            });
            if hit {
                hits.push(ln);
            }
        }
        if !hits.is_empty() {
            let msg = match hits.len() {
                1 => format!("text {} is crossed by a line", short(&ti.label)),
                n => format!("text {} is crossed by {n} lines", short(&ti.label)),
            };
            let mut its = vec![ti];
            its.extend(hits);
            out.push(issue("crossed", msg, &its, ti.bbox));
        }
    }

    // covered: partly over a filled shape or an image.
    for (k, &t) in texts.iter().enumerate() {
        let ti = &items[t];
        grid.query(ti.bbox, &mut cand);
        for &s in &cand {
            let sh = &items[s as usize];
            if !matches!(sh.kind, Kind::Fill | Kind::Image) || sh.id == ti.id || sh.order < plate[k] || (sh.line > 0 && sh.line == ti.line) {
                continue;
            }
            let (ix, iy) = overlap(ti.bbox, sh.bbox);
            if ix <= tol || iy <= tol || ix * iy / ti.bbox.area().max(1e-12) <= 0.08 {
                continue;
            }
            let Some(region) = &sh.region else { continue };
            let f = share(region, ti.bbox);
            if 0.08 < f && f < 0.92 {
                let what = if sh.kind == Kind::Image { "an image" } else { "a shape" };
                out.push(issue("covered", format!("text {} lies partly over {what} ({:.0} % of it)", short(&ti.label), f * 100.0), &[ti, sh], ti.bbox));
                break;
            }
        }
    }

    // tiny: below minPt.
    for &t in &texts {
        let ti = &items[t];
        if ti.size < opts.min_pt {
            out.push(issue("tiny", format!("text {} is {:.1} pt (min {})", short(&ti.label), ti.size, opts.min_pt), &[ti], ti.bbox));
        }
    }

    // Only the issues about the objects asked for (a group's members count as it).
    if let Some(ids) = &opts.ids {
        let mut wanted = HashSet::new();
        for id in ids {
            if let Some(n) = doc.node(*id) {
                n.walk(&mut |m: &Node| {
                    wanted.insert(m.id);
                });
            }
        }
        out.retain(|i| i.ids.iter().any(|id| wanted.contains(id)));
    }
    let truncated = out.len().saturating_sub(opts.max_issues);
    out.truncate(opts.max_issues);
    Report { issues: out, checked, truncated }
}
