//! Splinx art as Lottie shape items: paths (`sh`), fills (`fl`, `gf`), strokes (`st`), trim paths (`tm`) and
//! repeaters (`rp`), each object a group (`gr`) whose transform (`tr`) carries its opacity. Lists are bottom first;
//! the caller reverses them, since Lottie draws a group's first item on top.

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::animation::Prop;
use splinx_doc::{AppearanceItem, Document, FillLayer, Node, NodeId, NodeKind, RepeatKind, RepeatSpec, StrokeLayer};
use splinx_geom::{Affine, FillRule, PathData, Point, Vec2};

use super::Keyed;

pub(super) struct Ctx<'a> {
    pub origin: Vec2,
    pub doc: &'a Document,
}

fn r3(v: f64) -> f64 {
    super::keys::r3(v)
}

/// Subpath `i` of `path` as a Lottie path value, in stage coordinates.
pub(super) fn path_value(path: &PathData, origin: Vec2, i: usize) -> Value {
    let Some(sp) = path.subpaths.get(i) else { return json!({"c": false, "v": [], "i": [], "o": []}) };
    let pt = |p: Point| json!([r3(p.x - origin.x), r3(p.y - origin.y)]);
    let off = |h: Point, p: Point| json!([r3(h.x - p.x), r3(h.y - p.y)]);
    json!({
        "c": sp.closed,
        "v": sp.anchors.iter().map(|a| pt(a.p)).collect::<Vec<_>>(),
        "i": sp.anchors.iter().map(|a| off(a.h_in, a.p)).collect::<Vec<_>>(),
        "o": sp.anchors.iter().map(|a| off(a.h_out, a.p)).collect::<Vec<_>>(),
    })
}

fn rgba(c: Color) -> Value {
    let [r, g, b] = c.to_rgb();
    json!([r3(f64::from(r)), r3(f64::from(g)), r3(f64::from(b)), 1])
}

fn fixed(v: Value) -> Value {
    json!({"a": 0, "k": v})
}

/// A group's transform item: identity, with this opacity (percent).
fn tr(opacity: f64) -> Value {
    json!({
        "ty": "tr",
        "p": fixed(json!([0, 0])), "a": fixed(json!([0, 0])), "s": fixed(json!([100, 100])),
        "r": fixed(json!(0)), "o": fixed(json!(r3(opacity))), "sk": fixed(json!(0)), "sa": fixed(json!(0)),
    })
}

fn group(name: &str, mut items: Vec<Value>, opacity: f64) -> Value {
    items.push(tr(opacity));
    json!({"ty": "gr", "nm": name, "it": items})
}

/// The art of `n` (not frame by frame: as drawn, or as posed when the caller passes a posed node), bottom first.
/// `keyed` keys the colours, stroke width, trim and opacity of an animated object.
pub(super) fn art(ctx: &Ctx, n: &Node, keyed: Option<&dyn Keyed>) -> Vec<Value> {
    if !n.visible {
        return vec![];
    }
    // an animated object's opacity is its layer's
    let opacity = if keyed.is_some_and(|k| k.animates(n.id, &Prop::Opacity)) { 100.0 } else { f64::from(n.opacity) * 100.0 };
    let wrap = |items: Vec<Value>| if items.is_empty() { vec![] } else { vec![group(&super::name_of(n), reversed(items), opacity)] };
    match &n.kind {
        NodeKind::Layer { children, .. } | NodeKind::Group { children, .. } => {
            let items: Vec<Value> =
                children.iter().filter(|c| !matches!(c.kind, NodeKind::Path { clipping: true, .. })).flat_map(|c| art(ctx, c, None)).collect();
            wrap(items)
        }
        NodeKind::Path { guide: true, .. } | NodeKind::Path { clipping: true, .. } | NodeKind::Image(_) => vec![],
        NodeKind::Path { path, rule, .. } => leaf(ctx, n, path, *rule, keyed, opacity),
        NodeKind::Compound { children, rule } => {
            let mut all = PathData::default();
            for c in children {
                if let NodeKind::Path { path, .. } = &c.kind {
                    all.subpaths.extend(path.subpaths.iter().cloned());
                }
            }
            leaf(ctx, n, &all, *rule, keyed, opacity)
        }
        NodeKind::SymbolInstance { symbol, xf } => {
            let Some(sym) = ctx.doc.symbols.iter().find(|s| s.name == *symbol) else { return vec![] };
            let mut a = (*sym.art).clone();
            a.transform(*xf, true);
            wrap(art(ctx, &a, None))
        }
        _ => {
            // type, repeats, blends, envelopes, meshes: their outlines or evaluated art
            let flat = splinx_render::effects::reshape(n, None)
                .or_else(|| splinx_render::effects::outline_text(n))
                .unwrap_or_else(|| splinx_render::effects::expand_live_deep(Some(ctx.doc), n));
            if matches!(flat.kind, NodeKind::Text(_)) {
                return vec![];
            }
            let mut flat = flat;
            flat.opacity = 1.0;
            wrap(art(ctx, &flat, None))
        }
    }
}

fn reversed(mut v: Vec<Value>) -> Vec<Value> {
    v.reverse();
    v
}

/// Does the path's look need baking into plain fills (effects Lottie lacks, brushes, width profiles, arrowheads,
/// strokes aligned inside or outside)?
fn needs_bake(n: &Node) -> bool {
    n.appearance.effects.iter().any(|e| e.visible && e.id != "path.trim" && splinx_render::effects::is_geometry(&e.id))
        || n.appearance.items.iter().any(|i| match i {
            AppearanceItem::Fill(f) => splinx_render::effects::has_geometry(&f.effects),
            AppearanceItem::Stroke(s) => {
                splinx_render::effects::has_geometry(&s.effects)
                    || s.brush.is_some()
                    || s.profile.is_some()
                    || s.start_arrow.is_some()
                    || s.end_arrow.is_some()
                    || s.align != splinx_doc::StrokeAlign::Center
            }
        })
}

fn leaf(ctx: &Ctx, n: &Node, path: &PathData, rule: FillRule, keyed: Option<&dyn Keyed>, opacity: f64) -> Vec<Value> {
    if needs_bake(n)
        && let Some(baked) = splinx_render::effects::bake_appearance(n)
    {
        let mut b = baked;
        b.opacity = (opacity / 100.0) as f32;
        return art(ctx, &b, None);
    }
    let mut items: Vec<Value> =
        (0..path.subpaths.len()).map(|i| json!({"ty": "sh", "nm": "Path", "ks": fixed(path_value(path, ctx.origin, i))})).collect();
    if items.is_empty() {
        return vec![];
    }
    if let Some(trim) = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == "path.trim") {
        let p = &trim.params;
        let num = |k: &str, d: f64| p.get(k).and_then(Value::as_f64).unwrap_or(d);
        let key = |k: &str, d: f64| {
            keyed
                .and_then(|kc| kc.number_prop(n.id, &Prop::Effect { effect: "path.trim".into(), param: format!("/{k}") }, 1.0, 0.01))
                .unwrap_or_else(|| fixed(json!(r3(num(k, d)))))
        };
        let mode = if p.get("mode").and_then(Value::as_str) == Some("sequence") { 2 } else { 1 };
        items.push(json!({"ty": "tm", "nm": "Trim Path", "s": key("start", 0.0), "e": key("end", 100.0), "o": key("offset", 0.0), "m": mode}));
    }
    // paints, top first: the last fill and stroke are the ones keys animate
    let last_fill = n.appearance.items.iter().rposition(|i| matches!(i, AppearanceItem::Fill(_)));
    let last_stroke = n.appearance.items.iter().rposition(|i| matches!(i, AppearanceItem::Stroke(_)));
    let bounds = n.geometric_bounds();
    for (k, item) in n.appearance.items.iter().enumerate().rev() {
        match item {
            AppearanceItem::Fill(f) if f.visible => {
                let key = if Some(k) == last_fill { keyed } else { None };
                items.extend(fill(ctx, n.id, f, rule, bounds, key));
            }
            AppearanceItem::Stroke(s) if s.visible => {
                let key = if Some(k) == last_stroke { keyed } else { None };
                items.extend(stroke(ctx, n.id, s, bounds, key));
            }
            _ => {}
        }
    }
    vec![group(&super::name_of(n), items, opacity)]
}

fn fill(ctx: &Ctx, id: NodeId, f: &FillLayer, rule: FillRule, bounds: Option<splinx_geom::Rect>, keyed: Option<&dyn Keyed>) -> Option<Value> {
    let r = if rule == FillRule::EvenOdd { 2 } else { 1 };
    let o = fixed(json!(r3(f64::from(f.opacity) * 100.0)));
    match &f.paint {
        Paint::None => None,
        Paint::Gradient(g) if g.gradient.kind == splinx_color::GradientKind::Linear || g.gradient.kind == splinx_color::GradientKind::Radial => {
            Some(gradient(ctx, "gf", g, bounds, r, o, None))
        }
        paint => {
            let c = keyed.and_then(|k| k.colour(id, &Prop::Fill)).unwrap_or_else(|| fixed(rgba(solid(paint))));
            Some(json!({"ty": "fl", "nm": "Fill", "c": c, "o": o, "r": r}))
        }
    }
}

fn stroke(ctx: &Ctx, id: NodeId, s: &StrokeLayer, bounds: Option<splinx_geom::Rect>, keyed: Option<&dyn Keyed>) -> Option<Value> {
    if matches!(s.paint, Paint::None) {
        return None;
    }
    let o = fixed(json!(r3(f64::from(s.opacity) * 100.0)));
    let w = keyed.and_then(|k| k.number_prop(id, &Prop::StrokeWidth, 1.0, 0.01)).unwrap_or_else(|| fixed(json!(r3(s.width))));
    let lc = match s.cap {
        splinx_doc::LineCap::Butt => 1,
        splinx_doc::LineCap::Round => 2,
        splinx_doc::LineCap::Square => 3,
    };
    let lj = match s.join {
        splinx_doc::LineJoin::Miter => 1,
        splinx_doc::LineJoin::Round => 2,
        splinx_doc::LineJoin::Bevel => 3,
    };
    let mut v = match &s.paint {
        Paint::Gradient(g) if g.gradient.kind == splinx_color::GradientKind::Linear || g.gradient.kind == splinx_color::GradientKind::Radial => {
            gradient(ctx, "gs", g, bounds, 1, o, Some(w))
        }
        paint => {
            let c = keyed.and_then(|k| k.colour(id, &Prop::Stroke)).unwrap_or_else(|| fixed(rgba(solid(paint))));
            json!({"ty": "st", "nm": "Stroke", "c": c, "o": o, "w": w})
        }
    };
    v["lc"] = json!(lc);
    v["lj"] = json!(lj);
    v["ml"] = json!(s.miter_limit);
    if let Some(d) = &s.dash
        && !d.pattern.is_empty()
    {
        let mut dashes: Vec<Value> = d
            .pattern
            .iter()
            .enumerate()
            .map(|(k, len)| json!({"n": if k % 2 == 0 { "d" } else { "g" }, "nm": if k % 2 == 0 { "dash" } else { "gap" }, "v": fixed(json!(r3(*len)))}))
            .collect();
        if d.pattern.len() % 2 == 1 {
            dashes.push(json!({"n": "g", "nm": "gap", "v": fixed(json!(r3(d.pattern[0])))}));
        }
        dashes.push(json!({"n": "o", "nm": "offset", "v": fixed(json!(r3(d.offset)))}));
        v["d"] = json!(dashes);
    }
    Some(v)
}

/// A paint Lottie can't draw as itself, as one colour: a solid's colour, a pattern's or a freeform or conic
/// gradient's first colour.
fn solid(p: &Paint) -> Color {
    match p {
        Paint::Solid { color, .. } => *color,
        Paint::Gradient(g) => g.gradient.stops.first().map_or(Color::rgb(0.0, 0.0, 0.0), |s| s.color),
        _ => Color::rgb(0.5, 0.5, 0.5),
    }
}

fn gradient(ctx: &Ctx, ty: &str, g: &splinx_color::GradientPaint, bounds: Option<splinx_geom::Rect>, rule: i64, o: Value, w: Option<Value>) -> Value {
    let geom = g.resolve(bounds.unwrap_or_default());
    let stops = &g.gradient.stops;
    let mut k: Vec<f64> = vec![];
    for s in stops {
        let [r, gg, b] = s.color.to_rgb();
        k.extend([f64::from(s.offset), f64::from(r), f64::from(gg), f64::from(b)].map(r3));
    }
    for s in stops {
        k.extend([r3(f64::from(s.offset)), r3(f64::from(s.opacity))]);
    }
    let pt = |p: Point| json!([r3(p.x - ctx.origin.x), r3(p.y - ctx.origin.y)]);
    let radial = g.gradient.kind == splinx_color::GradientKind::Radial;
    let mut v = json!({
        "ty": ty, "nm": "Gradient", "o": o, "r": rule,
        "t": if radial { 2 } else { 1 },
        "s": fixed(pt(geom.start)), "e": fixed(pt(geom.end)),
        "g": {"p": stops.len(), "k": fixed(json!(k))},
        "h": fixed(json!(0)), "a": fixed(json!(0)),
    });
    if let Some(w) = w {
        v["w"] = w;
    }
    v
}

/// A step or radial repeat as Lottie's repeater: the source art, then `rp` (one fixed transform per copy), keyed
/// where its numbers move.
pub(super) fn repeat(ctx: &Ctx, n: &Node, spec: &RepeatSpec, keyed: Option<&dyn Keyed>) -> Vec<Value> {
    let Some(b) = spec.source_bounds() else { return vec![] };
    let c = b.center();
    let stage = |p: Point| [r3(p.x - ctx.origin.x), r3(p.y - ctx.origin.y)];
    // the source as the first copy draws it (a radial repeat's is moved out to its radius and start angle)
    let pre = match &spec.kind {
        RepeatKind::Radial { radius, center, start_angle, .. } => {
            let mut d = c - *center;
            if d.hypot() < 1e-9 {
                d = Vec2::new(0.0, -1.0);
            }
            let out = Affine::translate(*center + d.normalize() * radius.max(0.0) - c);
            Affine::translate(center.to_vec2()) * Affine::rotate(start_angle.to_radians()) * Affine::translate(-center.to_vec2()) * out
        }
        _ => Affine::IDENTITY,
    };
    let mut source: Vec<Value> = vec![];
    for s in &spec.source {
        let mut s = (**s).clone();
        s.transform(pre, true);
        source.extend(art(ctx, &s, None));
    }
    let count = |s: &RepeatSpec| match &s.kind {
        RepeatKind::Step { copies, .. } => copies.clamp(0.0, 1000.0),
        RepeatKind::Radial { instances, .. } => f64::from(*instances),
        _ => 1.0,
    };
    let offset = |s: &RepeatSpec| s.param("offset").unwrap_or(0.0);
    let step_r = |s: &RepeatSpec| match &s.kind {
        RepeatKind::Step { rotate, .. } => -rotate,
        RepeatKind::Radial { instances, start_angle, end_angle, .. } => {
            let n = f64::from((*instances).max(1));
            let sweep = end_angle - start_angle;
            if (sweep.abs() - 360.0).abs() < 1e-9 || n <= 1.0 { sweep / n } else { sweep / (n - 1.0) }
        }
        _ => 0.0,
    };
    let anchor = |s: &RepeatSpec| match &s.kind {
        RepeatKind::Radial { center, .. } => *center,
        _ => c,
    };
    // the repeater's position is a move per copy, applied after the turn and scale about the anchor
    let position = |s: &RepeatSpec| match &s.kind {
        RepeatKind::Step { dx, dy, .. } => Vec2::new(*dx, *dy),
        _ => Vec2::ZERO,
    };
    let scale = |s: &RepeatSpec| match &s.kind {
        RepeatKind::Step { scale, .. } => scale * 100.0,
        _ => 100.0,
    };
    let prop = |f: &dyn Fn(&RepeatSpec) -> Vec<f64>, tol: f64, scalar: bool| {
        keyed.and_then(|k| k.repeat_series(n.id, f, tol, scalar)).unwrap_or_else(|| {
            let v = f(spec);
            fixed(if scalar && v.len() == 1 { json!(r3(v[0])) } else { json!(v.iter().map(|x| r3(*x)).collect::<Vec<_>>()) })
        })
    };
    let rp = json!({
        "ty": "rp", "nm": "Repeater", "m": 1,
        "c": prop(&|s| vec![count(s)], 1e-3, true),
        "o": prop(&|s| vec![offset(s)], 1e-3, true),
        "tr": {
            "ty": "tr",
            "a": fixed(json!(stage(anchor(spec)))),
            "p": prop(&|s| { let p = position(s); vec![p.x, p.y] }, 0.01, false),
            "r": prop(&|s| vec![step_r(s)], 0.01, true),
            "s": prop(&|s| vec![scale(s), scale(s)], 0.02, false),
            "so": prop(&|s| vec![s.start_opacity], 0.02, true),
            "eo": prop(&|s| vec![s.end_opacity], 0.02, true),
        },
    });
    let opacity = if keyed.is_some_and(|k| k.animates(n.id, &Prop::Opacity)) { 100.0 } else { f64::from(n.opacity) * 100.0 };
    // the repeater copies the items before it in its group
    vec![group(&super::name_of(n), vec![group("Copy", reversed(source), 100.0), rp], opacity)]
}
