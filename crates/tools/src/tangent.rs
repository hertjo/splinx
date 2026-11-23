//! Tangent Circle and Common Tangents tools, and the shape reading the matching commands share.
//!
//! - Tangent Circle (`tangentCircle`): click two or three shapes. With two, the circles of the
//!   tool's radius that touch both are previewed; with three, every circle that touches all three
//!   (the problem of Apollonius, on any outlines). Click a previewed circle to draw it, or press
//!   Enter to draw them all; Escape (or a click on empty canvas) starts over. Each runs
//!   `path.tangentCircle` as one undo step.
//! - Common Tangents (`commonTangents`): click a convex closed path, then hover another to preview
//!   the lines touching both, and click it to draw them (`path.commonTangents`). The `tangents`
//!   option keeps the outer lines, the inner ones or all; `centerline` adds the line joining the
//!   two centres.
//!
//! Previews are worked out once per pick (and per document revision), never per frame.

use serde_json::{Value, json};
use splinx_doc::{Document, LiveShape, NodeId, NodeKind};
use splinx_geom::{Affine, BezPath, PathData, Point, Shape as _, Vec2};
use splinx_pathops as pt;

use crate::draw2::FEEDBACK;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey, json_ids};

/// The Tangent Circle tool's id and command.
pub const TANGENT_CIRCLE: &str = "tangentCircle";
const TANGENT_CIRCLE_CMD: &str = "path.tangentCircle";
/// The Common Tangents tool's id and command.
pub const COMMON_TANGENTS: &str = "commonTangents";
const COMMON_TANGENTS_CMD: &str = "path.commonTangents";
/// The radius the Tangent Circle tool starts with (pt), and the radii it takes.
pub const DEFAULT_RADIUS: f64 = 36.0;
pub const RADII: std::ops::RangeInclusive<f64> = 0.01..=1e6;
/// How near the pointer a shape or a previewed circle counts as under it (screen pixels).
const REACH_PX: f64 = 4.0;
/// The kinds of tangent the Common Tangents tool and command keep.
pub const TANGENT_KINDS: [&str; 3] = ["all", "external", "internal"];

/// Create a tangent tool by id (None = not one of ours).
pub fn create(id: &str) -> Option<Box<dyn Tool>> {
    match id {
        TANGENT_CIRCLE => Some(Box::new(TangentCircleTool::default())),
        COMMON_TANGENTS => Some(Box::new(CommonTangentsTool::default())),
        _ => None,
    }
}

/// The outline of path or compound path `id` as one path (a compound's members together); none
/// for any other object.
pub fn shape_outline(d: &Document, id: NodeId) -> Option<PathData> {
    match &d.node(id)?.kind {
        NodeKind::Path { path, .. } => Some(path.clone()),
        NodeKind::Compound { children, .. } => {
            Some(PathData::new(children.iter().filter_map(|c| c.path_data()).flat_map(|p| p.subpaths.iter().cloned()).collect()))
        }
        _ => None,
    }
}

/// The segments of path or compound path `id`, counted before its outline is copied.
pub fn shape_segments(d: &Document, id: NodeId) -> usize {
    match d.node(id).map(|n| &n.kind) {
        Some(NodeKind::Path { path, .. }) => pt::tangent_circle_segments(path),
        Some(NodeKind::Compound { children, .. }) => children.iter().filter_map(|c| c.path_data()).map(pt::tangent_circle_segments).sum(),
        _ => 0,
    }
}

/// Why a shape can't take part in common tangents, in words.
pub fn outline_refusal(e: pt::OutlineError) -> &'static str {
    match e {
        pt::OutlineError::Open => "the path is open",
        pt::OutlineError::NotConvex => "the path is not convex",
        pt::OutlineError::Empty => "the path has no area",
        pt::OutlineError::TooComplex => "the path has more than 10000 segments",
    }
}

/// The outline of path `id` for common tangents: an exact ellipse for a whole live ellipse (turned
/// or scaled), else the path's one closed convex subpath.
pub fn convex_outline(d: &Document, id: NodeId) -> Result<pt::Outline, &'static str> {
    let Some(NodeKind::Path { path, live, .. }) = d.node(id).map(|n| &n.kind) else { return Err("the object is not a path") };
    let [sp] = path.subpaths.as_slice() else { return Err("the path has more than one outline") };
    if let Some(LiveShape::Ellipse { w, h, pie, xf }) = live.as_ref() {
        let span = (pie.1 - pie.0).rem_euclid(360.0);
        if span < 1e-9 || 360.0 - span < 1e-9 {
            let unit = *xf * Affine::new([w / 2.0, 0.0, 0.0, h / 2.0, w / 2.0, h / 2.0]);
            return pt::Outline::ellipse(unit).map_err(outline_refusal);
        }
    }
    pt::Outline::convex(sp).map_err(outline_refusal)
}

/// What [`pt::tangent_circles`] says, in words.
pub fn tangent_circle_refusal(e: pt::TangentCircleError) -> &'static str {
    match e {
        pt::TangentCircleError::BadInput => "these shapes are too small to measure",
        pt::TangentCircleError::TooComplex => "these shapes take too long to search",
        pt::TangentCircleError::TooMany => "more than 64 circles touch these shapes: they may touch along a whole curve",
    }
}

/// Does tangent `t` belong to the kinds `kinds` keeps ("all", "external" or "internal")?
pub fn keeps(kinds: &str, t: &pt::Tangent) -> bool {
    match kinds {
        "external" => t.kind == pt::TangentKind::External,
        "internal" => t.kind == pt::TangentKind::Internal,
        _ => true,
    }
}

/// The path or compound path under `p` that the tools can pick: the topmost editable one, a
/// compound path's member standing for the compound.
fn shape_at(cx: &ToolContext, p: Point) -> Option<NodeId> {
    let opt = splinx_doc::hit::HitOptions { tol: cx.tol(REACH_PX), ..cx.hit_options() };
    let hit = splinx_doc::hit::hit_test(cx.doc, p, opt)?;
    let parent = hit.ancestry.len().checked_sub(2).and_then(|i| hit.ancestry.get(i)).copied();
    if let Some(c) = parent.filter(|c| matches!(cx.doc.node(*c).map(|n| &n.kind), Some(NodeKind::Compound { .. }))) {
        return Some(c);
    }
    match cx.doc.node(hit.leaf).map(|n| &n.kind) {
        Some(NodeKind::Path { guide: false, .. }) => Some(hit.leaf),
        _ => None,
    }
}

/// An outline overlay of shape `id`.
fn outline_overlay(d: &Document, id: NodeId, width: f32, dashed: bool) -> Option<Overlay> {
    let path = shape_outline(d, id)?.to_bezpath();
    Some(Overlay::Path { path, color: FEEDBACK, width, dashed })
}

fn circle_path(c: &pt::Circle) -> BezPath {
    splinx_geom::kurbo::Circle::new(c.center, c.radius).to_path(0.05)
}

/// How far `p` lies from circle `c`'s outline.
fn off_circle(c: &pt::Circle, p: Point) -> f64 {
    ((p - c.center).hypot() - c.radius).abs()
}

/// The status label's place: down and right of the pointer.
fn label_at(cx: &ToolContext, p: Point) -> Point {
    p + Vec2::new(cx.tol(14.0), cx.tol(14.0))
}

// ---------- Tangent Circle ----------

/// The Tangent Circle tool. See the module docs.
pub struct TangentCircleTool {
    /// The radius of the circles that touch two shapes (pt).
    pub radius: f64,
    /// The shapes picked so far, in order (two or three make circles).
    picks: Vec<NodeId>,
    /// The shape under the pointer that a click would pick or drop.
    hover: Option<NodeId>,
    pointer: Point,
    /// The circles the picks make; the revision, picks and radius they were found for; and why
    /// there are none when the search failed.
    circles: Vec<pt::Circle>,
    found_for: Option<(u64, Vec<NodeId>, u64)>,
    note: Option<&'static str>,
}

impl Default for TangentCircleTool {
    fn default() -> Self {
        Self { radius: DEFAULT_RADIUS, picks: vec![], hover: None, pointer: Point::ZERO, circles: vec![], found_for: None, note: None }
    }
}

impl TangentCircleTool {
    fn clear(&mut self) {
        self.picks.clear();
        self.circles.clear();
        self.found_for = None;
        self.note = None;
    }

    /// Work out the circles for the picks unless they are known for this revision.
    fn refresh(&mut self, cx: &ToolContext) {
        self.picks.retain(|id| shape_outline(cx.doc, *id).is_some());
        let key = (cx.revision, self.picks.clone(), self.radius.to_bits());
        if self.found_for.as_ref() == Some(&key) {
            return;
        }
        self.found_for = Some(key);
        self.circles.clear();
        self.note = None;
        if self.picks.len() < 2 {
            return;
        }
        let segments: usize = self.picks.iter().map(|id| shape_segments(cx.doc, *id)).sum();
        if segments > pt::MAX_TANGENT_CIRCLE_SEGMENTS {
            self.note = Some("the shapes are too complex: at most 2000 segments in all");
            return;
        }
        let outlines: Vec<PathData> = self.picks.iter().filter_map(|id| shape_outline(cx.doc, *id)).collect();
        let refs: Vec<&PathData> = outlines.iter().collect();
        let radius = (refs.len() == 2).then_some(self.radius);
        match pt::tangent_circles(&refs, radius) {
            Ok(c) if c.is_empty() => self.note = Some("no circle touches these shapes"),
            Ok(c) => self.circles = c,
            Err(e) => self.note = Some(tangent_circle_refusal(e)),
        }
    }

    /// The previewed circle whose outline is nearest `p`, within reach.
    fn circle_at(&self, cx: &ToolContext, p: Point) -> Option<usize> {
        let reach = cx.tol(REACH_PX);
        self.circles
            .iter()
            .enumerate()
            .map(|(i, c)| (i, off_circle(c, p)))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Draw circle `pick` (1-based; 0 draws them all) and start over.
    fn commit(&mut self, pick: usize) -> Vec<Action> {
        let mut p = json!({ "ids": json_ids(&self.picks), "circle": pick });
        if self.picks.len() == 2 {
            p["radius"] = json!(self.radius);
        }
        self.clear();
        vec![Action::Exec(TANGENT_CIRCLE_CMD.into(), p)]
    }

    /// What the tool says next to the pointer.
    fn status(&self) -> String {
        if let Some(n) = self.note {
            return n.to_string();
        }
        match (self.picks.len(), self.circles.len()) {
            (0, _) => "click a shape".into(),
            (1, _) => "click a second shape".into(),
            (_, 1) => "1 circle: click it, or Enter".into(),
            (_, n) => format!("{n} circles: click one, or Enter for all"),
        }
    }
}

impl Tool for TangentCircleTool {
    fn id(&self) -> &'static str {
        TANGENT_CIRCLE
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        self.pointer = ev.pos;
        match ev.kind {
            PointerKind::Move => {
                self.refresh(cx);
                self.hover = shape_at(cx, ev.pos);
                vec![]
            }
            PointerKind::Down => {
                self.refresh(cx);
                if self.picks.len() >= 2
                    && let Some(i) = self.circle_at(cx, ev.pos)
                {
                    return self.commit(i + 1);
                }
                match shape_at(cx, ev.pos) {
                    Some(id) if self.picks.contains(&id) => self.picks.retain(|p| *p != id),
                    Some(id) if self.picks.len() < 3 => self.picks.push(id),
                    Some(_) => {}
                    None => self.clear(),
                }
                self.refresh(cx);
                vec![]
            }
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Escape => self.clear(),
            ToolKey::Enter => {
                self.refresh(cx);
                if !self.circles.is_empty() {
                    return self.commit(0);
                }
            }
            _ => {}
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        !self.picks.is_empty() && matches!(key, ToolKey::Escape | ToolKey::Enter)
    }

    fn busy(&self) -> bool {
        !self.picks.is_empty()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let mut out: Vec<Overlay> = self.picks.iter().filter_map(|id| outline_overlay(cx.doc, *id, 2.0, false)).collect();
        if let Some(h) = self.hover.filter(|h| !self.picks.contains(h)) {
            out.extend(outline_overlay(cx.doc, h, 1.0, true));
        }
        // Circles found in another revision of the document are out of date.
        if self.found_for.as_ref().is_some_and(|k| k.0 == cx.revision) {
            let under = self.circle_at(cx, self.pointer);
            for (i, c) in self.circles.iter().enumerate() {
                let hot = under == Some(i);
                out.push(Overlay::Path { path: circle_path(c), color: FEEDBACK, width: if hot { 2.0 } else { 1.0 }, dashed: !hot });
            }
        }
        if !self.picks.is_empty() || self.hover.is_some() {
            out.push(Overlay::Label { p: label_at(cx, self.pointer), text: self.status(), color: FEEDBACK });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::TangentCircle
    }

    fn options(&self) -> Value {
        json!({ "radius": self.radius })
    }

    fn set_option(&mut self, key: &str, v: &Value) {
        if let ("radius", Some(r)) = (key, v.as_f64())
            && RADII.contains(&r)
        {
            self.radius = r;
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.clear();
        self.hover = None;
        vec![]
    }
}

// ---------- Common Tangents ----------

/// The Common Tangents tool. See the module docs.
pub struct CommonTangentsTool {
    /// Which lines to draw: "all", "external" or "internal".
    pub kinds: &'static str,
    /// Also draw the line joining the two centres.
    pub centerline: bool,
    /// The first path clicked, and its outline.
    first: Option<(NodeId, pt::Outline)>,
    /// The path under the pointer, and whether it can be used.
    hover: Option<(NodeId, bool)>,
    pointer: Point,
    /// The tangents of the first path and the hovered one, found for (revision, first, hovered),
    /// with the two outlines' centres.
    preview: Vec<pt::Tangent>,
    preview_for: Option<(u64, NodeId, NodeId)>,
    centers: Option<(Point, Point)>,
    note: Option<&'static str>,
}

impl Default for CommonTangentsTool {
    fn default() -> Self {
        Self {
            kinds: "all",
            centerline: false,
            first: None,
            hover: None,
            pointer: Point::ZERO,
            preview: vec![],
            preview_for: None,
            centers: None,
            note: None,
        }
    }
}

impl CommonTangentsTool {
    fn clear(&mut self) {
        self.first = None;
        self.preview.clear();
        self.preview_for = None;
        self.centers = None;
        self.note = None;
    }

    /// Look at the path under `p`: whether it can be used, and the tangents it shares with the
    /// first path (worked out once per pair and revision).
    fn look(&mut self, cx: &ToolContext, p: Point) {
        let Some(id) = shape_at(cx, p) else {
            self.hover = None;
            self.note = None;
            return;
        };
        let outline = convex_outline(cx.doc, id);
        self.note = outline.as_ref().err().copied();
        self.hover = Some((id, outline.is_ok()));
        let (Some((first, a)), Ok(b)) = (&self.first, outline) else { return };
        if *first == id {
            return;
        }
        let key = (cx.revision, *first, id);
        if self.preview_for == Some(key) {
            self.note = (!self.preview.iter().any(|t| keeps(self.kinds, t))).then_some("no tangent of this kind");
            return;
        }
        self.preview_for = Some(key);
        self.centers = Some((a.center(), b.center()));
        match pt::common_tangents(a, &b) {
            Ok(all) => {
                self.preview = all;
                if !self.preview.iter().any(|t| keeps(self.kinds, t)) {
                    self.note = Some("no tangent of this kind");
                }
            }
            Err(pt::Coincide) => {
                self.preview.clear();
                self.note = Some("the two paths have the same outline");
            }
        }
    }

    /// Is the preview for the path under the pointer, in this revision?
    fn previewing(&self, cx: &ToolContext) -> bool {
        match (self.preview_for, self.hover) {
            (Some((rev, _, b)), Some((h, true))) => rev == cx.revision && b == h,
            _ => false,
        }
    }
}

impl Tool for CommonTangentsTool {
    fn id(&self) -> &'static str {
        COMMON_TANGENTS
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        self.pointer = ev.pos;
        match ev.kind {
            PointerKind::Move => {
                self.look(cx, ev.pos);
                vec![]
            }
            PointerKind::Down => {
                self.look(cx, ev.pos);
                let Some((id, usable)) = self.hover else {
                    self.clear();
                    return vec![];
                };
                if !usable {
                    return vec![];
                }
                match self.first.as_ref().map(|f| f.0) {
                    None => {
                        if let Ok(o) = convex_outline(cx.doc, id) {
                            self.first = Some((id, o));
                        }
                        vec![]
                    }
                    Some(f) if f == id => {
                        self.clear();
                        vec![]
                    }
                    Some(f) => {
                        let p = json!({ "ids": [f.0, id.0], "tangents": self.kinds, "centerline": self.centerline });
                        self.clear();
                        vec![Action::Exec(COMMON_TANGENTS_CMD.into(), p)]
                    }
                }
            }
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape {
            self.clear();
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        self.first.is_some() && key == ToolKey::Escape
    }

    fn busy(&self) -> bool {
        self.first.is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let mut out: Vec<Overlay> = vec![];
        if let Some((f, _)) = &self.first {
            out.extend(outline_overlay(cx.doc, *f, 2.0, false));
        }
        if let Some((h, true)) = self.hover.filter(|(h, _)| self.first.as_ref().is_none_or(|f| f.0 != *h)) {
            out.extend(outline_overlay(cx.doc, h, 1.0, true));
        }
        if self.first.is_some() && self.previewing(cx) {
            for t in self.preview.iter().filter(|t| keeps(self.kinds, t)) {
                out.push(Overlay::Line { a: t.from, b: t.to, color: FEEDBACK, dashed: false });
                for p in [t.from, t.to] {
                    out.push(Overlay::Anchor { p, color: FEEDBACK, filled: true, size: 4.0 });
                }
            }
            if let Some((a, b)) = self.centers.filter(|_| self.centerline) {
                out.push(Overlay::Line { a, b, color: FEEDBACK, dashed: true });
            }
        }
        let text = match (self.note, &self.first) {
            (Some(n), _) if self.hover.is_some() => Some(n.to_string()),
            (_, None) if self.hover.is_some() => Some("click a convex closed path".to_string()),
            (_, Some(_)) => Some("click a second path".to_string()),
            _ => None,
        };
        if let Some(text) = text {
            out.push(Overlay::Label { p: label_at(cx, self.pointer), text, color: FEEDBACK });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some_and(|(_, ok)| !ok) { Cursor::NotAllowed } else { Cursor::Tangent }
    }

    fn options(&self) -> Value {
        json!({ "tangents": self.kinds, "centerline": self.centerline })
    }

    fn set_option(&mut self, key: &str, v: &Value) {
        match (key, v) {
            ("tangents", Value::String(s)) => {
                if let Some(k) = TANGENT_KINDS.iter().find(|k| **k == s.as_str()) {
                    self.kinds = k;
                }
            }
            ("centerline", Value::Bool(b)) => self.centerline = *b,
            _ => {}
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.clear();
        self.hover = None;
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use splinx_doc::{Appearance, Node, Selection};
    use splinx_geom::{Rect, shapes};

    fn ev(kind: PointerKind, x: f64, y: f64) -> PointerEvent {
        PointerEvent::new(kind, x, y)
    }

    /// A document holding `paths`, bottom to top.
    fn doc_of(paths: Vec<PathData>) -> (Document, Vec<NodeId>) {
        let mut d = Document::new(500.0, 500.0);
        let l = d.layers[0].id;
        let mut ids = vec![];
        for (i, p) in paths.into_iter().enumerate() {
            let id = d.alloc_id();
            d.insert(Some(l), i, Node::path(id, p, Appearance::default_art())).unwrap();
            ids.push(id);
        }
        (d, ids)
    }

    fn circle(x: f64, y: f64, r: f64) -> PathData {
        shapes::ellipse(Rect::new(x - r, y - r, x + r, y + r))
    }

    /// The previewed circles: the thin dashed outlines, and the one under the pointer drawn solid.
    fn circles_shown(t: &TangentCircleTool, cx: &ToolContext) -> usize {
        let picks = t.picks.len();
        t.overlays(cx).iter().filter(|o| matches!(o, Overlay::Path { .. })).count()
            - picks
            - usize::from(t.hover.is_some_and(|h| !t.picks.contains(&h)))
    }

    #[test]
    fn two_picks_preview_the_circles_of_the_radius_and_a_click_on_one_draws_it() {
        let (d, ids) = doc_of(vec![circle(100.0, 100.0, 30.0), circle(200.0, 100.0, 30.0)]);
        let (sel, p) = (Selection::default(), paint());
        let cx = cx(&d, &sel, &p);
        let mut t = TangentCircleTool { radius: 40.0, ..Default::default() };
        assert!(t.pointer(&cx, &ev(PointerKind::Down, 130.0, 100.0)).is_empty(), "the first pick draws nothing");
        assert!(t.pointer(&cx, &ev(PointerKind::Down, 170.0, 100.0)).is_empty());
        assert!(t.busy());
        // Circles of radius 40 outside both: centres 70 from each, at (150, 100 ± √(70² − 50²)).
        let h = (70.0f64 * 70.0 - 50.0 * 50.0).sqrt();
        let top = t.circles.iter().position(|c| (c.center - Point::new(150.0, 100.0 - h)).hypot() < 1e-2 && (c.radius - 40.0).abs() < 1e-9);
        let top = top.unwrap_or_else(|| panic!("{:?}", t.circles));
        assert_eq!(circles_shown(&t, &cx), t.circles.len());
        // A click on that circle's outline draws only it.
        let c = t.circles[top];
        let up = t.pointer(&cx, &ev(PointerKind::Down, c.center.x, c.center.y - c.radius));
        assert_eq!(up, vec![Action::Exec(TANGENT_CIRCLE_CMD.into(), json!({"ids": [ids[0].0, ids[1].0], "circle": top + 1, "radius": 40.0}))]);
        assert!(!t.busy(), "it starts over");
    }

    #[test]
    fn three_picks_make_the_apollonius_circles_enter_draws_all_and_escape_starts_over() {
        let (d, ids) = doc_of(vec![circle(100.0, 100.0, 20.0), circle(260.0, 100.0, 20.0), circle(100.0, 220.0, 20.0)]);
        let (sel, p) = (Selection::default(), paint());
        let cx = cx(&d, &sel, &p);
        let mut t = TangentCircleTool::default();
        for (x, y) in [(120.0, 100.0), (240.0, 100.0), (100.0, 200.0)] {
            t.pointer(&cx, &ev(PointerKind::Down, x, y));
        }
        assert_eq!(t.circles.len(), 8, "{:?}", t.circles);
        assert!(t.claims_key(&cx, ToolKey::Enter));
        let all = t.key(&cx, ToolKey::Enter, Mods::default());
        assert_eq!(all, vec![Action::Exec(TANGENT_CIRCLE_CMD.into(), json!({"ids": json_ids(&ids), "circle": 0}))]);
        // A pick clicked again is dropped; Escape and a click on empty canvas start over.
        t.pointer(&cx, &ev(PointerKind::Down, 120.0, 100.0));
        t.pointer(&cx, &ev(PointerKind::Down, 120.0, 100.0));
        assert!(!t.busy());
        t.pointer(&cx, &ev(PointerKind::Down, 120.0, 100.0));
        t.key(&cx, ToolKey::Escape, Mods::default());
        assert!(!t.busy());
        t.pointer(&cx, &ev(PointerKind::Down, 120.0, 100.0));
        t.pointer(&cx, &ev(PointerKind::Down, 450.0, 450.0));
        assert!(!t.busy());
        // The radius option takes 0.01 to 1000000 pt.
        t.set_option("radius", &json!(12.5));
        t.set_option("radius", &json!(-1));
        assert_eq!(t.options(), json!({"radius": 12.5}));
        assert_eq!(t.cursor(&cx, Point::ZERO, Mods::default()), Cursor::TangentCircle);
    }

    #[test]
    fn common_tangents_preview_on_hover_and_draw_on_the_second_click() {
        let star = shapes::star(Point::new(400.0, 400.0), 40.0, 15.0, 5, 0.0);
        let (d, ids) = doc_of(vec![circle(100.0, 100.0, 20.0), circle(250.0, 100.0, 40.0), star]);
        let (sel, p) = (Selection::default(), paint());
        let cx = cx(&d, &sel, &p);
        let mut t = CommonTangentsTool::default();
        t.pointer(&cx, &ev(PointerKind::Down, 120.0, 100.0));
        assert!(t.busy());
        t.pointer(&cx, &ev(PointerKind::Move, 290.0, 100.0));
        let lines = |t: &CommonTangentsTool| t.overlays(&cx).iter().filter(|o| matches!(o, Overlay::Line { dashed: false, .. })).count();
        assert_eq!(lines(&t), 4, "two outer and two inner tangents");
        t.set_option("tangents", &json!("external"));
        assert_eq!(lines(&t), 2);
        let up = t.pointer(&cx, &ev(PointerKind::Down, 290.0, 100.0));
        assert_eq!(
            up,
            vec![Action::Exec(COMMON_TANGENTS_CMD.into(), json!({"ids": [ids[0].0, ids[1].0], "tangents": "external", "centerline": false}))]
        );
        assert!(!t.busy());
        // A star is not convex: it can't be picked, and the cursor says so.
        let tip = shapes::star(Point::new(400.0, 400.0), 40.0, 15.0, 5, 0.0).subpaths[0].anchors[0].p;
        t.pointer(&cx, &ev(PointerKind::Move, tip.x, tip.y));
        assert_eq!(t.cursor(&cx, Point::ZERO, Mods::default()), Cursor::NotAllowed);
        assert!(t.pointer(&cx, &ev(PointerKind::Down, tip.x, tip.y)).is_empty() && !t.busy());
    }
}
