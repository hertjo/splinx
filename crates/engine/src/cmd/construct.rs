//! Geometric constructions on paths: Tangent Circle (`path.tangentCircle`), Common Tangents
//! (`path.commonTangents`), Trim at Crossings (`path.trimAtCrossings`) and the crossing points
//! they rest on (`path.crossings`, a query). The geometry lives in
//! `splinx_pathops` ([`tangent_circles`](splinx_pathops::tangent_circles),
//! [`common_tangents`](splinx_pathops::common_tangents), [`crossings_on`](splinx_pathops::crossings_on));
//! what Trim at Crossings removes is planned by [`splinx_tools::trim::plan`], which the tool also
//! uses for its hover highlight, so the two always agree.

use std::collections::HashSet;

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::{AppearanceItem, LiveShape, Node, NodeId, NodeKind};
use splinx_geom::{Affine, FillRule, PathData, Point, Rect, SubPath};
use splinx_pathops as pt;
use splinx_tools::tangent as tg;
use splinx_tools::trim::plan::{self, Limits, Pick, Stretches};

use super::draw2::replace_with_pieces;
use super::edit::selected_roots;
use super::*;

const TANGENT_CIRCLE: &str = "path.tangentCircle";
const COMMON_TANGENTS: &str = "path.commonTangents";
const TRIM: &str = "path.trimAtCrossings";
const CROSSINGS: &str = "path.crossings";
/// How near `at` a path counts as under it by default (pt), and the most.
const TOLERANCE: f64 = 3.0;
const MAX_TOLERANCE: f64 = 100.0;
/// Most points of a trim line.
const MAX_POINTS: usize = 100_000;
/// The farthest coordinate the commands take.
const MAX_COORD: f64 = 1e7;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "path.tangentCircle",
            "Tangent Circle",
            [],
            None,
            "{ids?: [id…] (two or three paths or compound paths, in order; default: the selection), radius?: pt 0.01..1000000 (needed with two shapes; three shapes set the radius themselves and take none), circle?: 0..64 (0: every circle found; n: only the nth, the circles listed by radius, then top to bottom, then left to right)} draw the circles of the radius that touch two shapes, or the circles that touch three (the problem of Apollonius, on any outlines). A circle touches a shape when it meets its outline without crossing it, the whole outline lying outside the circle or inside it: tangent at a smooth point, through a corner or an open end; a compound path's members count as one outline. With three shapes, circles up to 64 times the diagonal of the shapes' box are found. Each circle is a new live ellipse with the current paint, on top of the current layer (or the isolated group); the circles are selected; one undo step. No circle is an error, and so are more than 64 (shapes touched along a whole curve, such as two concentric circles), an object named twice and more than 2000 segments in all → {ids, found (how many circles touch the shapes), circles: [[cx, cy, r]…] (the ones drawn)}",
            has_doc,
            tangent_circle
        ),
        cmd!(
            "path.commonTangents",
            "Common Tangents",
            [],
            None,
            "{ids?: [id, id] (two convex closed paths; default: the selection, lower one first), tangents?: \"all\" | \"external\" (both paths on one side of the line) | \"internal\" (the line runs between them) (\"all\"), centerline?: bool (false: true also draws the line joining the two centres, an ellipse's centre or a path's centre of area)} draw the straight lines touching both paths without entering either, each from where it touches the first path to where it touches the second (the whole stretch where a straight side lies along it), as open paths stroked with the current stroke colour and weight (black when the stroke is None) and unfilled, directly above the second path; the lines are selected; one undo step. A live ellipse, turned or scaled, is measured as an exact ellipse; any other path must be closed, have one outline, bend one way all around and have at most 10000 segments. Separate paths have two external and two internal tangents, overlapping ones only external ones, one inside the other none; paths that touch share one line there, centred on the touching point and as long as the narrower path is wide. With no line of the kind asked for, nothing changes and the result has a `warning` → {ids, external, internal, centerline (its id or null), lines: [[x1, y1, x2, y2]…], warning?}",
            has_doc,
            common_tangents
        ),
        cmd!(
            "path.trimAtCrossings",
            "Trim at Crossings",
            [],
            None,
            "{at: [x, y], tolerance?: pt 0..100 (3; how near `at` a path counts as under it)} or {rect: [x, y, width, height]} or {points: [[x, y]…] (2 to 100000 points)} remove stretches of paths, a stretch running between two neighbouring places where the path is crossed by another path or by itself, or from such a place to an open end: `at` removes the stretch of the nearest path at that point, `rect` every stretch the rectangle touches, `points` every stretch the line through the points crosses. Give exactly one. Every editable path takes part, selected or not, compound path members included; hidden and locked paths, guides and clipping paths are neither trimmed nor counted as crossing; in isolation mode only paths inside the isolated group are trimmed. A path that ends on another, or within 0.001 pt of it, marks a place on the other; paths lying along each other don't cross. A closed path that loses a stretch opens, an open path that loses a middle stretch becomes two paths with its appearance, a path nothing crosses goes whole; a live shape becomes a plain path. One undo step, none when nothing is removed → {ids (the paths left of those trimmed), removed (stretches)}",
            has_doc,
            trim
        ),
        cmd!(
            "path.crossings",
            "Path Crossings",
            [],
            None,
            "{ids?: [id…] (paths or compound paths; default: the selection), self?: bool (true: also where a path crosses itself)} the places where the paths cross one another, found on the exact curves (a path ending within 0.001 pt of another meets it there; paths lying along each other don't cross); changes nothing → {points: [[x, y]…] (each crossing once), places: [[{subpath, segment, t, point: [x, y]}…]…] (per object, in path order)}",
            has_doc,
            crossings
        ),
    ]
}

/// The objects a command acts on: `ids` as given (each checked), else the selected objects.
fn given_or_selected(s: &Session, p: &Value, cmd: &str) -> Result<Vec<NodeId>> {
    match p.get("ids").filter(|v| !v.is_null()) {
        Some(v) => {
            let list = v.as_array().ok_or_else(|| bad(cmd, "`ids` must be a list of object ids"))?;
            let d = &s.doc()?.doc;
            let mut seen = HashSet::new();
            let mut out = vec![];
            for v in list {
                let id = v.as_u64().map(NodeId).ok_or_else(|| bad(cmd, format!("bad id {v}")))?;
                if d.node(id).is_none() {
                    return Err(bad(cmd, format!("no such object id {}", id.0)));
                }
                if !seen.insert(id) {
                    return Err(bad(cmd, "`ids` names an object twice"));
                }
                out.push(id);
            }
            Ok(out)
        }
        None => selected_roots(s),
    }
}

// ---------- Tangent Circle ----------

fn tangent_circle(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = TANGENT_CIRCLE;
    let ids = given_or_selected(s, p, C)?;
    if !(2..=3).contains(&ids.len()) {
        return Err(bad(C, "select two or three paths or compound paths"));
    }
    let d = &s.doc()?.doc;
    if ids.iter().any(|id| tg::shape_outline(d, *id).is_none()) {
        return Err(bad(C, "select two or three paths or compound paths"));
    }
    if ids.iter().map(|id| tg::shape_segments(d, *id)).sum::<usize>() > pt::MAX_TANGENT_CIRCLE_SEGMENTS {
        return Err(bad(C, "the shapes are too complex: at most 2000 segments in all"));
    }
    let outlines: Vec<PathData> = ids.iter().filter_map(|id| tg::shape_outline(d, *id)).collect();
    if outlines.iter().any(|o| o.subpaths.iter().all(|sp| sp.anchors.is_empty())) {
        return Err(bad(C, "a shape has no outline"));
    }
    let radius = match (ids.len(), p.get("radius").filter(|v| !v.is_null())) {
        (2, Some(v)) => match v.as_f64() {
            Some(r) if tg::RADII.contains(&r) => Some(r),
            _ => return Err(bad(C, "`radius` must be from 0.01 to 1000000 pt")),
        },
        (2, None) => return Err(bad(C, "two shapes need a `radius`")),
        (_, Some(_)) => return Err(bad(C, "three shapes set the radius themselves: leave `radius` out")),
        (_, None) => None,
    };
    let pick = match p.get("circle").filter(|v| !v.is_null()) {
        None => 0,
        Some(v) => match v.as_u64() {
            Some(n) if n <= pt::MAX_TANGENT_CIRCLES as u64 => n as usize,
            _ => return Err(bad(C, "`circle` must be from 0 to 64")),
        },
    };
    let refs: Vec<&PathData> = outlines.iter().collect();
    let found = pt::tangent_circles(&refs, radius).map_err(|e| bad(C, tg::tangent_circle_refusal(e)))?;
    if found.is_empty() {
        return Err(bad(C, "no circle touches these shapes"));
    }
    let chosen: Vec<pt::Circle> = match pick {
        0 => found.clone(),
        n => match found.get(n - 1) {
            Some(c) => vec![*c],
            None => return Err(bad(C, format!("`circle` is past the last circle found ({})", found.len()))),
        },
    };
    let parent = s.doc()?.insertion_parent();
    let look = s.new_art_look(s.paint.fill.clone(), s.paint.stroke.clone(), s.paint.stroke_width);
    let made = s.edit("Tangent Circle", |d, sel| {
        let mut ids = vec![];
        for c in &chosen {
            let (r, at) = (c.radius, c.center);
            let live = LiveShape::Ellipse { w: 2.0 * r, h: 2.0 * r, pie: (0.0, 360.0), xf: Affine::translate((at.x - r, at.y - r)) };
            let kind = NodeKind::Path { path: live.to_path(), rule: FillRule::NonZero, live: Some(live), clipping: false, guide: false };
            let mut n = Node::new(d.alloc_id(), kind);
            look.apply(d, &mut n);
            ids.push(n.id);
            d.insert(parent, usize::MAX, n)?;
        }
        sel.set(ids.iter().copied());
        Ok(ids)
    })?;
    Ok(json!({
        "ids": made.iter().map(|i| i.0).collect::<Vec<_>>(),
        "found": found.len(),
        "circles": chosen.iter().map(|c| [c.center.x, c.center.y, c.radius]).collect::<Vec<_>>(),
    }))
}

// ---------- Common Tangents ----------

fn common_tangents(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = COMMON_TANGENTS;
    let kinds = match p.get("tangents").filter(|v| !v.is_null()) {
        None => "all",
        Some(v) => match v.as_str().and_then(|k| tg::TANGENT_KINDS.iter().find(|t| **t == k)) {
            Some(k) => k,
            None => return Err(bad(C, "`tangents` must be \"all\", \"external\" or \"internal\"")),
        },
    };
    let centerline = match p.get("centerline").filter(|v| !v.is_null()) {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| bad(C, "`centerline` must be true or false"))?,
    };
    let given = p.get("ids").is_some_and(|v| !v.is_null());
    let ids = given_or_selected(s, p, C)?;
    let d = &s.doc()?.doc;
    // Named ids keep their order; a selection goes lower one first.
    let ordered = if given { ids } else { d.paint_order(ids) };
    let [first, second] = ordered.as_slice() else { return Err(bad(C, "select two convex closed paths")) };
    let outline = |id: NodeId| tg::convex_outline(d, id).map_err(|e| bad(C, format!("object {}: {e}", id.0)));
    let (a, b) = (outline(*first)?, outline(*second)?);
    let all = pt::common_tangents(&a, &b).map_err(|_| bad(C, "the two paths have the same outline"))?;
    let external = all.iter().filter(|t| t.kind == pt::TangentKind::External).count();
    let kept: Vec<&pt::Tangent> = all.iter().filter(|t| tg::keeps(kinds, t)).collect();
    let count = |kind: pt::TangentKind| kept.iter().filter(|t| t.kind == kind).count();
    let (external_kept, internal_kept) = (count(pt::TangentKind::External), count(pt::TangentKind::Internal));
    let lines: Vec<(Point, Point)> = kept.iter().map(|t| (t.from, t.to)).collect();
    if lines.is_empty() {
        // Exactly one external tangent means one path lies inside the other and touches it there;
        // paths that overlap without one inside the other have at least two.
        let warning = match external {
            0 => "one path lies inside the other, so they have no common tangents",
            1 => "one path lies inside the other, so they have no internal tangents",
            _ => "the paths overlap, so they have no internal tangents",
        };
        return Ok(json!({ "ids": [], "external": 0, "internal": 0, "centerline": null, "lines": [], "warning": warning }));
    }
    // Centres closer than a billionth of the larger path's size are one point: no line.
    let center = (centerline && (a.center() - b.center()).hypot() > 1e-9 * a.size().max(b.size())).then(|| (a.center(), b.center()));
    let stroke = if s.paint.stroke.is_none() { Paint::solid(Color::BLACK) } else { s.paint.stroke.clone() };
    let mut look = s.new_art_look(Paint::None, stroke, s.paint.stroke_width.max(0.1));
    // A template may carry more fills than the top one: lines take none.
    look.appearance.items.retain(|i| !matches!(i, AppearanceItem::Fill(_)));
    let top = *second;
    let (made, center_id) = s.edit("Common Tangents", |d, sel| {
        let (parent, idx, _) = d.position(top).ok_or(EngineError::NoNode(top))?;
        let mut ids = vec![];
        let mut center_id = None;
        for (k, (from, to)) in lines.iter().copied().chain(center).enumerate() {
            let id = d.alloc_id();
            let path = PathData::single(SubPath::polyline(&[from, to], false));
            let mut n = Node::new(id, NodeKind::Path { path, rule: FillRule::NonZero, live: None, clipping: false, guide: false });
            look.apply(d, &mut n);
            d.insert(parent, idx + 1 + k, n)?;
            if k == lines.len() {
                center_id = Some(id);
            }
            ids.push(id);
        }
        sel.set(ids.iter().copied());
        Ok((ids, center_id))
    })?;
    Ok(json!({
        "ids": made.iter().map(|i| i.0).collect::<Vec<_>>(),
        "external": external_kept,
        "internal": internal_kept,
        "centerline": center_id.map(|i| i.0),
        "lines": lines.iter().map(|(a, b)| [a.x, a.y, b.x, b.y]).collect::<Vec<_>>(),
    }))
}

// ---------- Crossings ----------

fn crossings(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = CROSSINGS;
    let own = match p.get("self").filter(|v| !v.is_null()) {
        None => true,
        Some(v) => v.as_bool().ok_or_else(|| bad(C, "`self` must be true or false"))?,
    };
    let ids = given_or_selected(s, p, C)?;
    let d = &s.doc()?.doc;
    let paths =
        ids.iter().map(|id| tg::shape_outline(d, *id).ok_or_else(|| bad(C, format!("object {} is not a path", id.0)))).collect::<Result<Vec<_>>>()?;
    let refs: Vec<&PathData> = paths.iter().collect();
    let found = pt::crossings(&refs, own).ok_or_else(|| bad(C, "the paths are too many or too tangled to find where they cross"))?;
    let mut points: Vec<Point> = vec![];
    let mut places = vec![];
    for (path, list) in paths.iter().zip(&found) {
        let mut here = vec![];
        for &(si, seg, t) in list {
            let Some(sp) = path.subpaths.get(si) else { continue };
            let q = splinx_geom::ParamCurve::eval(&sp.segment(seg), t);
            if !points.iter().any(|o| o.distance(q) < 1e-3) {
                points.push(q);
            }
            here.push(json!({ "subpath": si, "segment": seg, "t": t, "point": [q.x, q.y] }));
        }
        places.push(Value::Array(here));
    }
    Ok(json!({ "points": points.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>(), "places": places }))
}

// ---------- Trim at Crossings ----------

/// `[x, y, …]` of exactly `N` finite numbers within [`MAX_COORD`].
fn numbers<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let a = v.as_array().filter(|a| a.len() == N)?;
    let mut out = [0.0; N];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x.as_f64().filter(|x| x.is_finite() && x.abs() <= MAX_COORD)?;
    }
    Some(out)
}

fn pick(p: &Value) -> Result<Pick> {
    const C: &str = TRIM;
    let given = |key: &str| p.get(key).filter(|v| !v.is_null());
    match (given("at"), given("rect"), given("points")) {
        (Some(at), None, None) => {
            let [x, y] = numbers::<2>(at).ok_or_else(|| bad(C, "`at` must be a point [x, y]"))?;
            let tolerance = match given("tolerance") {
                None => TOLERANCE,
                Some(v) => v.as_f64().filter(|t| (0.0..=MAX_TOLERANCE).contains(t)).ok_or_else(|| bad(C, "`tolerance` must be from 0 to 100 pt"))?,
            };
            Ok(Pick::At(Point::new(x, y), tolerance))
        }
        (None, Some(rect), None) => {
            let [x, y, w, h] = numbers::<4>(rect).ok_or_else(|| bad(C, "`rect` must be [x, y, width, height]"))?;
            Ok(Pick::Rect(Rect::new(x, y, x + w, y + h).abs()))
        }
        (None, None, Some(points)) => {
            let list = points.as_array().ok_or_else(|| bad(C, "`points` must be a list of [x, y] points"))?;
            if !(2..=MAX_POINTS).contains(&list.len()) {
                return Err(bad(C, "`points` must hold from 2 to 100000 points"));
            }
            let pts = list
                .iter()
                .map(|v| numbers::<2>(v).map(|[x, y]| Point::new(x, y)).ok_or_else(|| bad(C, format!("bad point {v}: expected [x, y]"))))
                .collect::<Result<Vec<Point>>>()?;
            let bounds = pts.iter().fold(None, |r: Option<Rect>, q| Some(r.map_or(Rect::from_points(*q, *q), |r| r.union_pt(*q))));
            Ok(Pick::Line(pts, bounds.unwrap_or_default()))
        }
        _ => Err(bad(C, "give exactly one of `at`, `rect` and `points`")),
    }
}

fn trim(s: &mut Session, p: &Value) -> Result<Value> {
    let pick = pick(p)?;
    let st = s.doc()?;
    // In isolation mode only the isolated group's paths are trimmed; paths outside it still cross them.
    let root = st.isolation.filter(|id| st.doc.node(*id).is_some_and(|n| matches!(n.kind, NodeKind::Group { .. } | NodeKind::Layer { .. })));
    let trimmed = plan::plan(&st.doc, root, &pick, Limits::COMMAND, &mut Stretches::default()).map_err(|e| bad(TRIM, e.message()))?;
    let removed: usize = trimmed.iter().map(|t| t.count).sum();
    let work: Vec<(NodeId, Vec<PathData>)> = trimmed.into_iter().map(|t| (t.id, t.pieces)).collect();
    if work.is_empty() {
        return Ok(json!({ "ids": [], "removed": 0 }));
    }
    let ids = s.edit("Trim at Crossings", |d, sel| {
        // The compound paths that may lose their last member.
        let mut compounds: Vec<NodeId> = work
            .iter()
            .filter_map(|(id, _)| d.parent_of(*id))
            .filter(|c| matches!(d.node(*c).map(|n| &n.kind), Some(NodeKind::Compound { .. })))
            .collect();
        compounds.sort();
        compounds.dedup();
        let selected: HashSet<NodeId> = sel.objects.iter().copied().collect();
        let mut all = vec![];
        let (mut gone, mut joining) = (vec![], vec![]);
        for (id, pieces) in work {
            sel.anchors.remove(&id);
            let made = replace_with_pieces(d, id, pieces)?;
            // The pieces of a selected path are selected; what was not selected stays so.
            if made.is_empty() {
                gone.push(id);
            } else if selected.contains(&id) {
                joining.extend(made.iter().copied().filter(|n| !selected.contains(n)));
            }
            all.extend(made);
        }
        for c in compounds {
            if d.node(c).is_some_and(|n| n.children().is_some_and(|ch| ch.is_empty())) {
                d.remove(c)?;
                gone.push(c);
            }
        }
        for g in gone {
            sel.remove(g);
        }
        sel.objects.extend(joining);
        Ok(all)
    })?;
    Ok(json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "removed": removed }))
}

#[cfg(test)]
#[path = "tests_construct.rs"]
mod tests;
