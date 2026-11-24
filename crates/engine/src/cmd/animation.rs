//! Keyframe animation commands (`anim.*`): keys on objects' properties, expressions, the timeline's length, frame
//! rate and loop, and the values at a time. The animation itself is [`splinx_doc::animation`] (expressions:
//! [`splinx_doc::expr`]); each change is one undo step.

use serde_json::{Value, json};
use splinx_color::Color;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop};
use splinx_doc::expr::{self, Program};
use splinx_doc::shapekeys;
use splinx_doc::{Document, NodeId, NodeKind};
use splinx_geom::MorphOptions;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.setKey",
            "Set Keyframe",
            [],
            None,
            "{ids?: [id] (the selection), prop: \"x\"|\"y\"|\"rotation\"|\"scale\"|\"scaleX\"|\"scaleY\"|\"opacity\"|\"fill\"|\"stroke\"|\"strokeWidth\"|\"z\"|\"anchorX\"|\"anchorY\" (where it turns and scales: pt from its centre, object.anchor)|\"dashOffset\"|\"dash:<i>\" (a dashed stroke's shift along the path and its i-th length, pt)|\"gradientAngle\" (°)|\"gradientStop:<i>\" (%)|\"gradientColor:<i>\" (#rrggbb) (the fill gradient's direction and its i-th stop)|\"effectColor:<effect id>:<param>\" (an effect's #rrggbb colour)|\"pathStart\" (type on a path: % of the path; Objects on Path: pt to the first object)|\"along\" (% of the followed path, after anim.followPath)|\"path\" (a path's or compound path's outline: a shape key; on a clip group, its clipping path)|\"maskPath\" (the path of its opacity mask)|\"text\" (a text object's text: hold keys, value the text)|\"latex\" (an equation step: value the LaTeX the equation rewrites itself into before t; equation.steps sets a whole derivation)|\"repeat:<name>\" (a Repeat object's number: offset, copies, instances, radius, dx, dy, rotate, scale (per step), startOpacity, endOpacity (%)…)|\"effect:<effect id>:<param path>\" (e.g. effect:threeD.extrude:fog.smokeTime), t: s, value?: number (x/y pt from the rest pose, rotation °, scale ×, opacity % 0–100 as everywhere else (0–1 still read: deprecated), strokeWidth pt, effect param) | \"#rrggbb\" (fill, stroke) | SVG path data \"M… C… Z\" in document coordinates (path, maskPath); without: the value the object has there now, from?: id (path, maskPath: the outline of that path object instead, where it is drawn), ease?: \"linear\"|\"smooth\"|\"in\"|\"out\"|\"hold\"|\"cubic-bezier(x1,y1,x2,y2)\"|\"back\"|\"elastic\"|\"bounce\"|\"spring\"|\"expoIn\"|\"expoOut\"|\"expo\" (back(overshoot), elastic(amplitude, period), spring(stiffness, damping): past the value and back, a plucked string, a dropped ball, a damped spring; expo: exponential, slow then fast, fast then slow, or both) (how it moves on to the next key; smooth)} set a keyframe on each object (one undo step) → {keys}",
            has_doc,
            set_key
        ),
        cmd!(
            "anim.removeKey",
            "Remove Keyframe",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every property), t: s} remove the keyframes at that time (within a frame) → {removed}",
            has_doc,
            remove_key
        ),
        cmd!(
            "anim.moveKey",
            "Move Keyframe",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every property), from: s, to: s} move the keyframes at one time to another → {moved}",
            has_doc,
            move_key
        ),
        cmd!(
            "anim.setEase",
            "Set Keyframe Ease",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every property), t: s, ease: \"linear\"|\"smooth\"|\"in\"|\"out\"|\"hold\"|\"cubic-bezier(x1,y1,x2,y2)\"|\"back\"|\"elastic\"|\"bounce\"|\"spring\"|\"expoIn\"|\"expoOut\"|\"expo\" (or back(overshoot), elastic(amplitude, period), spring(stiffness, damping))} how the value moves on from the keyframes at t → {changed}",
            has_doc,
            set_ease
        ),
        cmd!(
            "anim.settings",
            "Animation Settings",
            [],
            None,
            "{duration?: s (0.1–600), fps?: 1–120, loop?: bool, workArea?: [from, to] (s) | null (the whole timeline), hideShy?: bool (shy objects' rows left out of the Timeline, anim.switches)} the timeline's length, frame rate and looping, and its work area: the stretch that plays and loops on the Timeline and that anim.export, anim.renderFrames, anim.exportLottie and anim.soundtrack take when given no from/to (one undo step); no params → the settings",
            has_doc,
            settings
        ),
        cmd!(
            "anim.clear",
            "Clear Animation",
            [],
            None,
            "{ids?: [id] (every object), prop?: name (every property)} remove those objects' tracks (all of them: the animation)",
            has_doc,
            clear
        ),
        cmd!(
            "anim.followPath",
            "Follow Path",
            [],
            None,
            "{ids?: [id] (the selection, but not the path), path?: id (a path object: the route; default: one of the selected paths: the key object if it is one, else one without x/y keys, a drawn path before a live shape, the most recently selected), from?: s (0), to?: s (the timeline's end), orient?: false (turn to face the way the path goes: the object's right, as drawn, forward; draw arrows facing right), bake?: false, keys?: number of keys (baking only; one per 4 frames, 4–240), stop?: true (the objects stop following their paths)} the objects travel along the path between the two times, evenly fast along it. Live by default: the objects stay bound to the path (editing or animating the path moves them) and their property `along` (percent of the path's length, 0 at from, 100 at to, linear) can be eased, re-keyed past 100 (a loop goes round again) or given an expression; bake (or keys) writes x and y keys, and rotation keys with orient, instead → {live, keys}",
            has_doc,
            follow_path
        ),
        cmd!(
            "anim.setExpression",
            "Set Expression",
            [],
            None,
            "{ids?: [id] (the selection), prop: a number property (x, y, rotation, scale, scaleX, scaleY, opacity (%), strokeWidth, z, along (% of a followed path), repeat:<name>, effect:<effect id>:<param path>), text (a text object's words) or a colour (fill, stroke, gradientColor:<i>, effectColor:<effect>:<param>), expr: text | null or \"\" (remove it)} give the property an expression: a formula for its value at each moment, e.g. \"value + 8 * sin(tau * t)\" (bob around the keys), \"wiggle(3, 5)\", \"loop('cycle')\" (repeat the keys), \"prop(12, 'x') / 2\" (follow object 12); names t, value (the keyed value), frame, fps, duration; maths, linear/ease remaps, noise, random, wiggle, loop, valueAt, velocity, prop, propAt (anim.checkExpression lists them); a property with an expression and no keys starts from its value as drawn. On prop text the expression is a template, numbers in braces with an optional format: \"{linear(t, 0, 2, 0, 1250):,.0f} users\" counts up to \"1,250 users\" (`,` thousands, `.N` decimals; {{ }} for braces; value = the number the keyed text starts with). On a colour it is a colour: \"#rrggbb\", value (the keyed colour, or as drawn), mix(a, b, u) (a to b a share u of the way in OKLab, u held to 0..1), rgb(r, g, b) (0..255), the numbers being expressions: \"mix('#3B5BDB', '#E8590C', ease(since('wrap'), 0, 0.4, 0, 1))\" turns orange as the word is said; one undo step → {set} or {removed}",
            has_doc,
            set_expression
        ),
        cmd!(
            query "anim.checkExpression",
            "Check Expression",
            [],
            None,
            "{expr?: text, id?, prop?, t?: s} compile an expression without setting it → {ok: true, constant, reads: [{id?, prop}], value? (with id and prop: what it gives at t, default 0)} or {ok: false, error, line, column}; without expr → the language: {names: [{name, about}], functions: [{name, args, about}]}",
            has_doc,
            check_expression
        ),
        cmd!(
            "anim.morphOptions",
            "Shape Key Options",
            [],
            None,
            "{ids?: [id] (the selection), prop?: \"path\"|\"maskPath\" (path), linear?: bool (anchors on straight lines; default false: shapes that turn as they change turn instead of collapsing), bend?: 0–100 (bending resistance: how much the turning counts, 50), firstVertex?: bool (the first anchors match, as drawn; default false: the best match is searched), quality?: 0–100 (weight of the shape-context term in the matching, 0: positions only, fastest), spacing?: pt between anchors after anchors are added (15; 0: none added), polyline?: bool (resample both outlines at even spacing as polygons), reset?: true (the defaults)} how the shape keys morph from one to the next (one undo step); without options → the current ones",
            has_doc,
            morph_options
        ),
        cmd!(
            query "anim.morph",
            "Morph Shapes",
            [],
            None,
            "{from: id | SVG path data, to: id | SVG path data, at?: number | [numbers] (shares of the way, 0–1), linear?, bend?, firstVertex?, quality?, spacing?, polyline? (as anim.morphOptions)} put two outlines in correspondence as shape keys do, without changing the document → {from, to: the outlines with matching anchors (SVG path data), anchors, crossings (pairs of anchor paths that cross: 0 is a clean match), shapes?: [the in-betweens at each share, SVG path data]}",
            has_doc,
            morph_query
        ),
        cmd!(
            "anim.bake",
            "Bake to Keys",
            [],
            None,
            "{ids?: [id] (the selection), prop?: a number property (every keyed or expression number property of each object), from?: s (0), to?: s (the duration), fps?: samples a second (the document's), tolerance?: in the property's units as anim.setKey takes them (0.25 pt for x, y, z and stroke width, 0.25° for rotation, 0.5 % for scale and opacity, 0.5 % of the path for along, 0.25 for other numbers), samples?: [[t, value], …] (one object and prop: these values, e.g. a script's timeline, instead of the property's own)} sample a property over time and write it back as linear keys, as few as keep every sample within the tolerance (expressions are removed; one undo step) → {tracks: [{id, prop, samples, keys, maxError}]}",
            has_doc,
            bake
        ),
        cmd!(
            query "anim.list",
            "List Animation",
            [],
            None,
            "{ids?: [id] (every animated object)} → {duration, fps, loop, tracks: [{id, prop, keys: [{t, value (shape keys: SVG path data), ease}], expr?, morph? (shape-key options)}], parents?: [{id, parent}], follows?: [{id, path, orient}]}",
            has_doc,
            list
        ),
        cmd!(
            query "anim.valueAt",
            "Animated Value",
            [],
            None,
            "{id, prop, t: s} → the property's value at that time, after its keys and expression (its value as drawn when it has neither); path and maskPath as SVG path data",
            has_doc,
            value_at
        ),
    ]
}

/// The objects a command acts on: `ids`, else the selection.
pub(super) fn targets(s: &Session, c: &str, p: &Value) -> Result<Vec<NodeId>> {
    let st = s.doc()?;
    let ids: Vec<NodeId> = match p.get("ids") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
        Some(Value::Number(n)) => n.as_u64().map(NodeId).into_iter().collect(),
        _ => st.selection.objects.to_vec(),
    };
    if ids.is_empty() {
        return Err(bad(c, "select objects or pass ids"));
    }
    if let Some(missing) = ids.iter().find(|id| st.doc.node(**id).is_none()) {
        return Err(bad(c, format!("no object {}", missing.0)));
    }
    Ok(ids)
}

fn prop_of(c: &str, p: &Value) -> Result<Option<Prop>> {
    match p.get("prop") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Prop::parse(s).map(Some).ok_or_else(|| {
            bad(c, format!("prop `{s}`: x, y, rotation, scale, scaleX, scaleY, opacity, fill, stroke, strokeWidth, z (depth in a 3D scene), along (% of a followed path), path, maskPath (outlines), text (a text object's text), repeat:<name> (a Repeat object's offset, copies, radius…) or effect:<id>:<param>"))
        }),
        Some(_) => Err(bad(c, "prop must be a name")),
    }
}

fn time(c: &str, p: &Value, key: &str) -> Result<f64> {
    p.get(key).and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(c, format!("{key} must be a time in seconds (≥ 0)")))
}

pub(crate) fn ease_of(c: &str, p: &Value) -> Result<Option<Ease>> {
    match p.get("ease").and_then(Value::as_str) {
        None => Ok(None),
        Some(e) => Ease::parse(e).map(Some).ok_or_else(|| bad(c, format!("ease `{e}`: linear, smooth, in, out, hold, cubic-bezier(x1,y1,x2,y2), back, elastic, bounce, spring, expoIn, expoOut, expo (or back(overshoot), elastic(amplitude, period), spring(stiffness, damping))"))),
    }
}

/// A key's value as JSON (numbers, colours as #rrggbb), in the units the commands speak: opacity in percent, as
/// everywhere else (it is kept as 0–1 in the document).
fn value_json(prop: &Prop, v: &AnimValue) -> Value {
    match v {
        AnimValue::Number(n) if *prop == Prop::Opacity => json!(n * 100.0),
        AnimValue::Number(n) => json!(n),
        AnimValue::Color(c) => json!(c.to_hex()),
        AnimValue::Path(p) => json!(p.to_bezpath().to_svg()),
        AnimValue::Text(t) => json!(t),
    }
}

/// An outline given as SVG path data.
fn parse_d(c: &str, d: &str) -> Result<splinx_geom::PathData> {
    let bp = splinx_geom::BezPath::from_svg(d).map_err(|e| bad(c, format!("bad path data: {e}")))?;
    let p = splinx_geom::PathData::from_bezpath(&bp);
    if p.is_empty() {
        return Err(bad(c, "the path data draws nothing"));
    }
    Ok(p)
}

/// The outline of object `id` (a path or compound path), or an error saying it has none.
fn outline_of(c: &str, doc: &Document, id: NodeId) -> Result<splinx_geom::PathData> {
    let n = doc.node(id).ok_or_else(|| bad(c, format!("no object {}", id.0)))?;
    shapekeys::shape_of(n).ok_or_else(|| bad(c, format!("object {} isn't a path or compound path", id.0)))
}

/// A shape-key target: a clip group stands for its clipping path.
fn shape_target(doc: &Document, id: NodeId) -> NodeId {
    match doc.node(id).map(|n| &n.kind) {
        Some(splinx_doc::NodeKind::Group { children, clip: true }) => children.first().map_or(id, |c| c.id),
        _ => id,
    }
}

/// Shape-key options from the params, on top of `base`.
fn morph_params(c: &str, p: &Value, base: MorphOptions) -> Result<MorphOptions> {
    let mut o = if p.get("reset").and_then(Value::as_bool) == Some(true) { MorphOptions::default() } else { base };
    let flag = |k: &str, v: &mut bool| -> Result<()> {
        if let Some(x) = p.get(k) {
            *v = x.as_bool().ok_or_else(|| bad(c, format!("{k} must be true or false")))?;
        }
        Ok(())
    };
    flag("linear", &mut o.linear)?;
    flag("firstVertex", &mut o.first_vertex)?;
    flag("polyline", &mut o.polyline)?;
    let num = |k: &str, lo: f64, hi: f64, v: &mut f64| -> Result<()> {
        if let Some(x) = p.get(k) {
            *v = x.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(c, format!("{k}: {lo}–{hi}")))?;
        }
        Ok(())
    };
    num("bend", 0.0, 100.0, &mut o.bend)?;
    num("quality", 0.0, 100.0, &mut o.quality)?;
    num("spacing", 0.0, 1000.0, &mut o.spacing)?;
    Ok(o)
}

fn morph_json(o: &MorphOptions) -> Value {
    json!({"linear": o.linear, "bend": o.bend, "firstVertex": o.first_vertex, "quality": o.quality, "spacing": o.spacing, "polyline": o.polyline})
}

/// What `anim.setKey` says when it reads opacity as 0–1.
const OPACITY_FRACTION: &str =
    "opacity is 0–100 (%), as in every other command; a value of 0–1 is read as a fraction for now, but that form is deprecated";

/// An opacity `value` given to `anim.setKey` → the document's 0–1, and whether it came in the deprecated 0–1 form.
/// Percent (0–100) is the unit; a value in (0, 1] is still read as the old fraction.
fn opacity_value(v: f64) -> (f64, bool) {
    if v > 0.0 && v <= 1.0 { (v, true) } else { ((v / 100.0).clamp(0.0, 1.0), false) }
}

fn ease_name(e: Ease) -> String {
    e.name()
}

/// What `id`'s `prop` is at `t` in `doc`: its key-framed value, else what the object has as drawn (transform offsets
/// at rest, its opacity, fill, stroke, stroke width, effect parameter).
pub fn current(doc: &Document, id: NodeId, prop: &Prop, t: f64) -> Option<AnimValue> {
    if let Some(v) = doc.animation.as_ref().and_then(|a| a.track(id, prop)).and_then(|tr| tr.at(t)) {
        return Some(v);
    }
    splinx_doc::animation::rest_value(doc, id, prop)
}

/// A text key: the text object shows `value` (or its text now) from `t` until the next key; text keys always hold.
fn set_text_key(s: &mut Session, p: &Value, ids: &[NodeId], t: f64) -> Result<Value> {
    const C: &str = "anim.setKey";
    let given = match p.get("value") {
        None | Some(Value::Null) => None,
        Some(Value::String(v)) => Some(v.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(_) => return Err(bad(C, "a text key's value is the text")),
    };
    let values: Vec<(NodeId, String)> = {
        let st = s.doc()?;
        let mut out = vec![];
        for id in ids {
            match st.doc.node(*id).map(|n| &n.kind) {
                Some(splinx_doc::NodeKind::Text(tx)) => out.push((*id, given.clone().unwrap_or_else(|| tx.plain_text()))),
                _ => return Err(bad(C, format!("object {} isn't text: only text objects take text keys", id.0))),
            }
        }
        out
    };
    let n = values.len();
    s.edit("Set Keyframe", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, v) in values {
            a.track_mut(id, &Prop::Text).set(t, AnimValue::Text(v), Some(Ease::Hold));
        }
        a.duration = a.duration.max(t);
        Ok(())
    })?;
    Ok(json!({"keys": n}))
}

/// An equation step key: the equation shows `value` (LaTeX; its own source when missing) from `t`, rewriting itself
/// into it from the step before ([`splinx_doc::eqmorph::steps`]).
fn set_latex_key(s: &mut Session, p: &Value, ids: &[NodeId], t: f64) -> Result<Value> {
    const C: &str = "anim.setKey";
    let ease = ease_of(C, p)?;
    let given = match p.get("value") {
        None | Some(Value::Null) => None,
        Some(Value::String(v)) if !v.trim().is_empty() && v.len() <= splinx_doc::equation::MAX_LATEX => Some(v.clone()),
        Some(_) => return Err(bad(C, "an equation step's value is its LaTeX source")),
    };
    let mut values = vec![];
    for id in ids {
        let eq = s.doc()?.doc.node(*id).and_then(|n| n.equation.as_deref().cloned());
        match eq {
            Some(e) => values.push((*id, given.clone().unwrap_or(e.latex))),
            None => return Err(bad(C, format!("object {} isn't an equation: only equations take latex keys", id.0))),
        }
    }
    let n = values.len();
    s.edit("Set Keyframe", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, v) in values {
            a.track_mut(id, &Prop::Latex).set(t, AnimValue::Text(v), ease);
        }
        a.duration = a.duration.max(t);
        Ok(())
    })?;
    let waiting = s.sync_steps();
    Ok(json!({"keys": n, "waiting": waiting}))
}

/// A key on clip instances' control `name` ([`super::anim_clips`]): its value checked against the control's kind;
/// text and checkbox keys hold.
fn set_control_key(s: &mut Session, p: &Value, ids: &[NodeId], t: f64, name: &str) -> Result<Value> {
    const C: &str = "anim.setKey";
    let ease = ease_of(C, p)?;
    let prop = Prop::Control { name: name.to_string() };
    let mut values = vec![];
    for id in ids {
        let v = super::anim_clips::control_key_value(s, C, *id, name, p.get("value"), t)?;
        let hold = matches!(v, AnimValue::Text(_))
            || s.doc()?.doc.node(*id).and_then(|n| s.doc().ok()?.doc.clip_of(n)?.control(name)).is_some_and(|c| c.prop.is_none());
        values.push((*id, v, if hold { Some(Ease::Hold) } else { ease }));
    }
    let n = values.len();
    s.edit("Set Keyframe", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, v, e) in values {
            a.track_mut(id, &prop).set(t, v, e);
        }
        a.duration = a.duration.max(t);
        Ok(())
    })?;
    Ok(json!({"keys": n}))
}

fn set_key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.setKey";
    let mut ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?.ok_or_else(|| bad(C, "prop is required"))?;
    if prop.is_shape() {
        return set_shape_key(s, p, &mut ids, &prop);
    }
    let t = time(C, p, "t")?;
    if prop == Prop::Text {
        return set_text_key(s, p, &ids, t);
    }
    if prop == Prop::Latex {
        return set_latex_key(s, p, &ids, t);
    }
    if let Prop::Control { name } = &prop {
        return set_control_key(s, p, &ids, t, name);
    }
    let ease = ease_of(C, p)?;
    let mut fraction = false;
    let given = match p.get("value") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) if prop == Prop::Opacity => match n.as_f64().map(opacity_value) {
            Some((v, old)) => {
                fraction |= old;
                Some(AnimValue::Number(v))
            }
            None => None,
        },
        Some(Value::Number(n)) if !prop.is_color() => n.as_f64().map(AnimValue::Number),
        Some(Value::String(h)) if prop.is_color() => {
            Some(AnimValue::Color(Color::from_hex(h).ok_or_else(|| bad(C, format!("colour `{h}`: #rrggbb")))?))
        }
        Some(_) if prop.is_color() => return Err(bad(C, "a fill or stroke key's value is a colour, #rrggbb")),
        Some(_) => return Err(bad(C, "value must be a number")),
    };
    has_effect(s, C, &ids, &prop)?;
    // each object's value: the one given, else its own now
    let values: Vec<(NodeId, AnimValue)> = {
        let st = s.doc()?;
        ids.iter().filter_map(|id| given.clone().or_else(|| current(&st.doc, *id, &prop, t)).map(|v| (*id, v))).collect()
    };
    let n = values.len();
    s.edit("Set Keyframe", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, v) in values {
            a.track_mut(id, &prop).set(t, v, ease);
        }
        // a key past the end lengthens the timeline
        a.duration = a.duration.max(t);
        Ok(())
    })?;
    let mut out = json!({"keys": n});
    if fraction {
        out["deprecated"] = json!(OPACITY_FRACTION);
    }
    Ok(out)
}

/// `anim.setKey` of an outline: SVG path data, another object's outline (`from`) or the object's own at `t`.
fn set_shape_key(s: &mut Session, p: &Value, ids: &mut [NodeId], prop: &Prop) -> Result<Value> {
    const C: &str = "anim.setKey";
    let t = time(C, p, "t")?;
    let ease = ease_of(C, p)?;
    let values: Vec<(NodeId, AnimValue)> = {
        let doc = &s.doc()?.doc;
        if *prop == Prop::Path {
            for id in ids.iter_mut() {
                *id = shape_target(doc, *id);
            }
        }
        let has = |n: &splinx_doc::Node| if *prop == Prop::Path { shapekeys::shape_of(n).is_some() } else { shapekeys::mask_shape_of(n).is_some() };
        if let Some(id) = ids.iter().find(|id| !doc.node(**id).is_some_and(has)) {
            return Err(bad(
                C,
                if *prop == Prop::Path {
                    format!("object {} isn't a path, compound path or clip group: only outlines take shape keys", id.0)
                } else {
                    format!("object {} has no opacity mask with a path in it", id.0)
                },
            ));
        }
        let given = match (p.get("value"), p.get("from").and_then(Value::as_u64)) {
            (Some(Value::String(d)), _) => Some(parse_d(C, d)?),
            (Some(Value::Null) | None, Some(from)) => Some(outline_of(C, doc, NodeId(from))?),
            (Some(Value::Null) | None, None) => None,
            (Some(_), _) => return Err(bad(C, "a shape key's value is SVG path data (or pass from: an object id)")),
        };
        ids.iter().filter_map(|id| given.clone().map(AnimValue::Path).or_else(|| current(doc, *id, prop, t)).map(|v| (*id, v))).collect()
    };
    let n = values.len();
    s.edit("Set Shape Key", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, v) in values {
            a.track_mut(id, prop).set(t, v, ease);
        }
        a.duration = a.duration.max(t);
        Ok(())
    })?;
    Ok(json!({"keys": n, "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

fn morph_options(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.morphOptions";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?.unwrap_or(Prop::Path);
    if !prop.is_shape() {
        return Err(bad(C, "prop: path or maskPath"));
    }
    let ids: Vec<NodeId> = {
        let doc = &s.doc()?.doc;
        ids.iter().map(|id| if prop == Prop::Path { shape_target(doc, *id) } else { *id }).collect()
    };
    let anim = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let base = ids.iter().find_map(|id| anim.track(*id, &prop).and_then(|tr| tr.morph)).unwrap_or_default();
    let given = ["linear", "bend", "firstVertex", "quality", "spacing", "polyline", "reset"].iter().any(|k| p.get(*k).is_some());
    if !given {
        return Ok(morph_json(&base));
    }
    let o = morph_params(C, p, base)?;
    if let Some(id) = ids.iter().find(|id| anim.track(**id, &prop).is_none_or(|tr| tr.keys.is_empty())) {
        return Err(bad(C, format!("object {} has no {} keys yet: set them with anim.setKey first", id.0, prop.name())));
    }
    s.edit("Shape Key Options", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for id in &ids {
            a.track_mut(*id, &prop).morph = (o != MorphOptions::default()).then_some(o);
        }
        Ok(())
    })?;
    Ok(morph_json(&o))
}

fn morph_query(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.morph";
    let doc = &s.doc()?.doc;
    let shape = |k: &str| -> Result<splinx_geom::PathData> {
        match p.get(k) {
            Some(Value::String(d)) => parse_d(C, d),
            Some(v) => match v.as_u64() {
                Some(id) => outline_of(C, doc, NodeId(id)),
                None => Err(bad(C, format!("{k}: an object id or SVG path data"))),
            },
            None => Err(bad(C, format!("{k} is required: an object id or SVG path data"))),
        }
    };
    let (a, b) = (shape("from")?, shape("to")?);
    let o = morph_params(C, p, MorphOptions::default())?;
    let m = shapekeys::morph(&a, &b, &o);
    let (ea, eb) = m.ends();
    let mut out = json!({"from": ea.to_bezpath().to_svg(), "to": eb.to_bezpath().to_svg(), "anchors": m.anchor_count(), "crossings": m.crossings()});
    let at: Vec<f64> = match p.get("at") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(v)) => v.iter().filter_map(Value::as_f64).collect(),
        Some(v) => v.as_f64().into_iter().collect(),
    };
    if !at.is_empty() {
        out["shapes"] = json!(at.iter().map(|u| m.at(*u).to_bezpath().to_svg()).collect::<Vec<_>>());
    }
    Ok(out)
}

/// For an effect property: does every object have that effect? For a repeat's: is every object a Repeat with
/// that number?
fn has_effect(s: &Session, c: &str, ids: &[NodeId], prop: &Prop) -> Result<()> {
    if let Prop::Repeat { param } = prop {
        let st = s.doc()?;
        for id in ids {
            match st.doc.node(*id).map(|n| &n.kind) {
                Some(splinx_doc::NodeKind::Repeat(spec)) if spec.param(param).is_none() => {
                    let names: Vec<&str> = spec.kind.params().iter().copied().chain(["startOpacity", "endOpacity"]).collect();
                    return Err(bad(c, format!("object {}'s {} has no `{param}`: {}", id.0, spec.kind.label(), names.join(", "))));
                }
                Some(splinx_doc::NodeKind::Repeat(_)) | None => {}
                Some(_) => return Err(bad(c, format!("object {} isn't a repeat (Object › Repeat)", id.0))),
            }
        }
    }
    // dashes, gradient stops, effect colours and path starts: only on objects that have them
    let needs = match prop {
        Prop::DashOffset | Prop::Dash { .. } => Some("a dashed stroke (Stroke › Dashed Line) with that many lengths"),
        Prop::GradientAngle | Prop::GradientStop { .. } | Prop::GradientColor { .. } => Some("a gradient fill with that stop"),
        Prop::EffectColor { .. } => Some("that effect with a #rrggbb colour at that parameter"),
        Prop::PathStart => Some("type on a path or Objects on Path"),
        _ => None,
    };
    if let Some(what) = needs {
        let st = s.doc()?;
        if let Some(id) = ids.iter().find(|id| splinx_doc::animation::rest_value(&st.doc, **id, prop).is_none()) {
            return Err(bad(c, format!("object {} has no {what}", id.0)));
        }
    }
    if let Prop::Effect { effect, .. } = prop {
        let st = s.doc()?;
        if let Some(id) = ids.iter().find(|id| st.doc.node(**id).is_some_and(|n| !n.appearance.effects.iter().any(|e| e.visible && e.id == *effect)))
        {
            return Err(bad(c, format!("object {} has no `{effect}` effect", id.0)));
        }
    }
    Ok(())
}

/// `src` compiled, or the error with its line and column.
fn compile(c: &str, src: &str) -> Result<Program> {
    Program::compile(src).map_err(|e| bad(c, format!("expression, {}", e.describe(src))))
}

/// A text expression (a template with numbers in braces, [`splinx_doc::textexpr`]) on text objects.
fn set_text_expression(s: &mut Session, ids: &[NodeId], src: &str) -> Result<Value> {
    const C: &str = "anim.setExpression";
    let template = splinx_doc::textexpr::Template::compile(src).map_err(|e| bad(C, e))?;
    if !template.has_fields() {
        return Err(bad(C, "a text expression computes numbers in braces, as \"{t:.1f} s\"; for fixed text, key it"));
    }
    {
        let st = s.doc()?;
        if let Some(id) = ids.iter().find(|id| !matches!(st.doc.node(**id).map(|n| &n.kind), Some(NodeKind::Text(_)))) {
            return Err(bad(C, format!("object {} is not text: a text expression goes on text objects", id.0)));
        }
        for r in template.programs().flat_map(|p| p.refs.iter()) {
            if let Some(n) = r.node.filter(|n| st.doc.node(NodeId(*n)).is_none()) {
                return Err(bad(C, format!("the expression reads object {n}, which doesn't exist")));
            }
        }
    }
    let n = ids.len();
    s.edit("Set Expression", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for id in ids {
            a.track_mut(*id, &Prop::Text).expr = Some(src.to_string());
        }
        Ok(())
    })?;
    Ok(json!({"set": n}))
}

/// A colour expression ([`splinx_doc::colorexpr`]) on a colour property: fill, stroke, a gradient stop or an
/// effect's colour.
fn set_color_expression(s: &mut Session, ids: &[NodeId], prop: &Prop, src: &str) -> Result<Value> {
    const C: &str = "anim.setExpression";
    let ex = splinx_doc::colorexpr::ColorExpr::compile(src).map_err(|e| bad(C, format!("colour expression, {}", e.describe(src))))?;
    has_effect(s, C, ids, prop)?;
    {
        let st = s.doc()?;
        for r in ex.programs().into_iter().flat_map(|p| p.refs.iter()) {
            if let Some(n) = r.node.filter(|n| st.doc.node(NodeId(*n)).is_none()) {
                return Err(bad(C, format!("the expression reads object {n}, which doesn't exist")));
            }
        }
    }
    let n = ids.len();
    s.edit("Set Expression", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for id in ids {
            a.track_mut(*id, prop).expr = Some(src.to_string());
        }
        Ok(())
    })?;
    Ok(json!({"set": n}))
}

fn set_expression(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.setExpression";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?.ok_or_else(|| bad(C, "prop is required"))?;
    if prop.is_shape() {
        return Err(bad(C, "expressions compute numbers, text and colours: shapes take keys only"));
    }
    let src = match p.get("expr") {
        None => return Err(bad(C, "expr is required (null or \"\" removes the expression)")),
        Some(Value::Null) => None,
        Some(Value::String(e)) if e.trim().is_empty() => None,
        Some(Value::String(e)) => Some(e.clone()),
        Some(_) => return Err(bad(C, "expr must be text")),
    };
    let Some(src) = src else {
        let n = s.edit("Remove Expression", |d, _| Ok(on_tracks(d, &ids, Some(&prop), |tr| usize::from(tr.expr.take().is_some()))))?;
        return Ok(json!({"removed": n}));
    };
    if prop == Prop::Text {
        return set_text_expression(s, &ids, &src);
    }
    if prop.is_color() {
        return set_color_expression(s, &ids, &prop, &src);
    }
    let program = compile(C, &src)?;
    has_effect(s, C, &ids, &prop)?;
    {
        let st = s.doc()?;
        for r in &program.refs {
            if let Some(n) = r.node.filter(|n| st.doc.node(NodeId(*n)).is_none()) {
                return Err(bad(C, format!("the expression reads object {n}, which doesn't exist")));
            }
        }
        // set one object after the other on a copy, so expressions among the objects themselves are checked too
        let mut probe = st.doc.animation.as_deref().cloned().unwrap_or_default();
        for id in &ids {
            if let Some(cycle) = probe.expression_cycle(*id, &prop, &program) {
                return Err(bad(C, format!("expressions would read each other in a circle: {cycle}")));
            }
            probe.track_mut(*id, &prop).expr = Some(src.clone());
        }
    }
    let n = ids.len();
    s.edit("Set Expression", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for id in &ids {
            a.track_mut(*id, &prop).expr = Some(src.clone());
        }
        Ok(())
    })?;
    Ok(json!({"set": n}))
}

fn check_expression(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.checkExpression";
    let Some(src) = p.get("expr").and_then(Value::as_str) else {
        return Ok(json!({
            "colour": "a colour property's expression: \"#rrggbb\", value (the keyed colour), mix(a, b, u) (OKLab, u held to 0..1), rgb(r, g, b) (0..255), numbers as below",
            "names": expr::NAMES.iter().map(|(n, a)| json!({"name": n, "about": a})).collect::<Vec<_>>(),
            "functions": expr::FUNCTIONS.iter().map(|(n, lo, hi, a)| json!({"name": n, "args": if lo == hi { format!("{lo}") } else { format!("{lo}–{hi}") }, "about": a})).collect::<Vec<_>>(),
        }));
    };
    if let Some(prop) = prop_of(C, p)?.filter(|pr| pr.is_color()) {
        let ex = match splinx_doc::colorexpr::ColorExpr::compile(src) {
            Ok(e) => e,
            Err(e) => {
                let (line, column) = e.line_col(src);
                return Ok(json!({"ok": false, "error": e.message, "line": line, "column": column}));
            }
        };
        let reads: Vec<Value> = ex.programs().into_iter().flat_map(|p| p.refs.iter()).map(|r| json!({"id": r.node, "prop": r.prop})).collect();
        let mut out = json!({"ok": true, "reads": reads});
        if let Some(id) = p.get("id").and_then(Value::as_u64).map(NodeId) {
            let t = p.get("t").and_then(Value::as_f64).unwrap_or(0.0);
            let st = s.doc()?;
            if st.doc.node(id).is_none() {
                return Err(bad(C, format!("no object {}", id.0)));
            }
            let mut probe = st.doc.animation.as_deref().cloned().unwrap_or_default();
            probe.track_mut(id, &prop).expr = Some(src.to_string());
            if let Some(v) = probe.value(&st.doc, id, &prop, t) {
                out["value"] = value_json(&prop, &v);
            }
        }
        return Ok(out);
    }
    let program = match Program::compile(src) {
        Ok(p) => p,
        Err(e) => {
            let (line, column) = e.line_col(src);
            return Ok(json!({"ok": false, "error": e.message, "line": line, "column": column}));
        }
    };
    let reads: Vec<Value> = program.refs.iter().map(|r| json!({"id": r.node, "prop": r.prop})).collect();
    let mut out = json!({"ok": true, "constant": program.is_constant(), "reads": reads});
    let id = p.get("id").and_then(Value::as_u64).map(NodeId);
    if let (Some(id), Some(prop)) = (id, prop_of(C, p)?) {
        if prop.is_shape() {
            return Err(bad(C, "expressions compute numbers, text and colours: shapes take keys only"));
        }
        let t = p.get("t").and_then(Value::as_f64).unwrap_or(0.0);
        let st = s.doc()?;
        if st.doc.node(id).is_none() {
            return Err(bad(C, format!("no object {}", id.0)));
        }
        let mut probe = st.doc.animation.as_deref().cloned().unwrap_or_default();
        if let Some(cycle) = probe.expression_cycle(id, &prop, &program) {
            return Ok(json!({"ok": false, "error": format!("expressions would read each other in a circle: {cycle}"), "line": 1, "column": 1}));
        }
        probe.track_mut(id, &prop).expr = Some(src.to_string());
        if let Some(v) = probe.value(&st.doc, id, &prop, t) {
            out["value"] = value_json(&prop, &v);
        }
    }
    Ok(out)
}

/// Run `f` on each matching track; drop tracks left empty, and the animation when it has none.
/// For an edit of `prop` (x or y) on `ids`: the objects among them moving along a motion path (x and y keys
/// together), and the other dimension, whose keys must follow the same edit.
pub(super) fn path_partner(s: &Session, ids: &[NodeId], prop: &Prop) -> Option<(Vec<NodeId>, Prop)> {
    let other = match prop {
        Prop::X => Prop::Y,
        Prop::Y => Prop::X,
        _ => return None,
    };
    let a = s.doc().ok()?.doc.animation.as_deref()?;
    let with: Vec<NodeId> =
        ids.iter().copied().filter(|id| a.track(*id, &other).is_some() && splinx_doc::motionpath::keys(a, *id).is_some()).collect();
    (!with.is_empty()).then_some((with, other))
}

fn on_tracks(d: &mut Document, ids: &[NodeId], prop: Option<&Prop>, mut f: impl FnMut(&mut splinx_doc::animation::Track) -> usize) -> usize {
    let Some(a) = d.animation.as_mut() else { return 0 };
    let mut n = 0;
    for tr in a.tracks.iter_mut().filter(|tr| ids.contains(&tr.node) && prop.is_none_or(|p| tr.prop == *p)) {
        n += f(tr);
    }
    a.tracks.retain(|tr| !tr.keys.is_empty() || tr.expr.is_some());
    if a.tracks.is_empty() && *a.as_ref() == (Animation { tracks: vec![], ..Animation::default() }) {
        d.animation = None;
    }
    n
}

const NEAR: f64 = 1e-4;

fn remove_key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.removeKey";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    let t = time(C, p, "t")?;
    let n = s.edit("Remove Keyframe", |d, _| {
        Ok(on_tracks(d, &ids, prop.as_ref(), |tr| {
            let before = tr.keys.len();
            tr.keys.retain(|k| (k.t - t).abs() >= NEAR);
            before - tr.keys.len()
        }))
    })?;
    Ok(json!({"removed": n}))
}

fn move_key(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.moveKey";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    let (from, to) = (time(C, p, "from")?, time(C, p, "to")?);
    let n = s.edit("Move Keyframe", |d, _| {
        let n = on_tracks(d, &ids, prop.as_ref(), |tr| {
            let Some(i) = tr.keys.iter().position(|k| (k.t - from).abs() < NEAR) else { return 0 };
            let k = tr.keys.remove(i);
            tr.set(to, k.value, Some(k.ease));
            1
        });
        if let Some(a) = d.animation.as_mut() {
            a.duration = a.duration.max(to);
        }
        Ok(n)
    })?;
    Ok(json!({"moved": n}))
}

fn set_ease(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.setEase";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    let t = time(C, p, "t")?;
    let ease = ease_of(C, p)?.ok_or_else(|| bad(C, "ease is required"))?;
    // x or y of an object moving along a motion path: the other gets the same ease, so they keep moving together
    let together = prop.as_ref().and_then(|p| path_partner(s, &ids, p));
    let n = s.edit("Set Keyframe Ease", |d, _| {
        let mut set = |tr: &mut splinx_doc::animation::Track| tr.keys.iter_mut().filter(|k| (k.t - t).abs() < NEAR).map(|k| k.ease = ease).count();
        let n = on_tracks(d, &ids, prop.as_ref(), &mut set);
        if let Some((with, other)) = &together {
            on_tracks(d, with, Some(other), &mut set);
        }
        Ok(n)
    })?;
    Ok(json!({"changed": n}))
}

fn settings_json(a: &Animation) -> Value {
    let mut v = json!({"duration": a.duration, "fps": a.fps, "loop": a.looping});
    if let Some(w) = a.work_area {
        v["workArea"] = json!(w);
    }
    if a.hide_shy {
        v["hideShy"] = json!(true);
    }
    v
}

fn settings(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.settings";
    let cur = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let mut new = cur.clone();
    if let Some(v) = p.get("duration") {
        new.duration = v.as_f64().filter(|d| (0.1..=600.0).contains(d)).ok_or_else(|| bad(C, "duration: 0.1–600 s"))?;
    }
    if let Some(v) = p.get("fps") {
        new.fps = v.as_f64().filter(|f| (1.0..=120.0).contains(f)).ok_or_else(|| bad(C, "fps: 1–120"))?;
    }
    if let Some(v) = p.get("loop") {
        new.looping = v.as_bool().ok_or_else(|| bad(C, "loop must be true or false"))?;
    }
    if let Some(v) = p.get("workArea") {
        new.work_area = match v {
            Value::Null => None,
            v => {
                let pair: Option<Vec<f64>> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect());
                match pair.as_deref() {
                    Some(&[a, b]) if a.is_finite() && b.is_finite() && a >= 0.0 && b - a >= 1e-3 => Some([a, b.min(new.duration.max(a + 1e-3))]),
                    _ => return Err(bad(C, "workArea: [from, to] in seconds, from < to, or null")),
                }
            }
        };
    }
    if let Some(v) = p.get("hideShy") {
        new.hide_shy = v.as_bool().ok_or_else(|| bad(C, "hideShy must be true or false"))?;
    }
    if new != cur {
        let keep = new.clone();
        s.edit("Animation Settings", |d, _| {
            d.animation = Some(Box::new(keep));
            Ok(())
        })?;
    }
    Ok(settings_json(&new))
}

fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.clear";
    let prop = prop_of(C, p)?;
    let ids: Option<Vec<NodeId>> = p.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(NodeId).collect());
    if s.doc()?.doc.animation.is_none() {
        return Ok(json!({"removed": 0}));
    }
    let n = s.edit("Clear Animation", |d, _| {
        let Some(a) = d.animation.as_mut() else { return Ok(0) };
        let before = a.tracks.len();
        a.tracks.retain(|tr| !(ids.as_ref().is_none_or(|ids| ids.contains(&tr.node)) && prop.as_ref().is_none_or(|p| tr.prop == *p)));
        let n = before - a.tracks.len();
        // markers stay: they are the timeline's, not an object's
        if ids.is_none() && prop.is_none() {
            a.parents.clear();
        }
        // an object's in and out points go with all its animation
        if prop.is_none() {
            a.spans.retain(|sp| ids.as_ref().is_some_and(|ids| !ids.contains(&sp.node)));
        }
        // without its distance along, a follow has nothing to say
        if prop.as_ref().is_none_or(|p| *p == Prop::Along) {
            a.follows.retain(|f| ids.as_ref().is_some_and(|ids| !ids.contains(&f.node)));
        }
        if a.tracks.is_empty() && a.markers.is_empty() && ids.is_none() && prop.is_none() {
            d.animation = None;
        }
        Ok(n)
    })?;
    Ok(json!({"removed": n}))
}

/// Points along `path` (flattened), and their distance along it.
fn route(path: &splinx_geom::PathData) -> Vec<(splinx_geom::Point, f64)> {
    let mut pts: Vec<splinx_geom::Point> = vec![];
    kurbo::flatten(path.to_bezpath(), 0.05, |el| match el {
        kurbo::PathEl::MoveTo(p) if pts.is_empty() => pts.push(p),
        kurbo::PathEl::LineTo(p) => pts.push(p),
        _ => {}
    });
    let mut out = Vec::with_capacity(pts.len());
    let mut d = 0.0;
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            d += (*p - pts[i - 1]).hypot();
        }
        out.push((*p, d));
    }
    out
}

/// The point at distance `d` along `r`, and the way it goes there (degrees, counter-clockwise on the page).
fn along(r: &[(splinx_geom::Point, f64)], d: f64) -> (splinx_geom::Point, f64) {
    let i = r.iter().position(|(_, s)| *s >= d).unwrap_or(r.len() - 1).max(1).min(r.len() - 1);
    let ((a, da), (b, db)) = (r[i - 1], r[i]);
    let f = if db > da { ((d - da) / (db - da)).clamp(0.0, 1.0) } else { 0.0 };
    let v = b - a;
    (a + v * f, (-v.y).atan2(v.x).to_degrees())
}

/// The route Follow Path takes among the selected objects `selected` (in selection order), chosen deliberately rather
/// than by stacking order. Of the selected paths (live rectangles, ellipses, polygons and stars are paths too), it
/// prefers, in turn: the key object (the one clicked again after selecting, as for Align); a path that doesn't move
/// yet (no x or y keys: the animated object isn't the route); a drawn path over a live shape; and the most recently
/// selected. `None` without a path, or when the path would be the only object selected.
pub fn follow_route(doc: &Document, selected: &[NodeId], key: Option<NodeId>) -> Option<NodeId> {
    if selected.len() < 2 {
        return None;
    }
    let anim = doc.animation.as_deref();
    let moves = |id: NodeId| anim.is_some_and(|a| a.track(id, &Prop::X).is_some() || a.track(id, &Prop::Y).is_some());
    selected
        .iter()
        .enumerate()
        .filter_map(|(i, id)| match doc.node(*id).map(|n| &n.kind) {
            Some(splinx_doc::NodeKind::Path { live, .. }) => Some(((key == Some(*id), !moves(*id), live.is_none(), i), *id)),
            _ => None,
        })
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, id)| id)
}

fn follow_path(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.followPath";
    if p.get("stop").and_then(Value::as_bool) == Some(true) {
        let ids = targets(s, C, p)?;
        let n = s.edit("Stop Following", |d, _| {
            let Some(a) = d.animation.as_deref_mut() else { return Ok(0) };
            let before = a.follows.len();
            for id in &ids {
                a.set_follow(*id, None, false);
            }
            a.tracks.retain(|tr| !(tr.prop == Prop::Along && ids.contains(&tr.node)));
            Ok(before - a.follows.len())
        })?;
        return Ok(json!({"stopped": n}));
    }
    let path_id = match p.get("path").and_then(Value::as_u64) {
        Some(id) => NodeId(id),
        None => {
            let st = s.doc()?;
            follow_route(&st.doc, &st.selection.objects, st.selection.key)
                .ok_or_else(|| bad(C, "path: the id of a path object (or select the route and the objects to move)"))?
        }
    };
    let ids: Vec<NodeId> = targets(s, C, p)?.into_iter().filter(|id| *id != path_id).collect();
    if ids.is_empty() {
        return Err(bad(C, "select the objects to move (besides the path) or pass ids"));
    }
    let st = s.doc()?;
    let doc = st.doc.clone();
    let route = match doc.node(path_id).map(|n| &n.kind) {
        Some(splinx_doc::NodeKind::Path { path, .. }) => route(path),
        _ => return Err(bad(C, format!("object {} isn't a path", path_id.0))),
    };
    let total = route.last().map_or(0.0, |r| r.1);
    if route.len() < 2 || total < 1e-6 {
        return Err(bad(C, "the path has no length"));
    }
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    let from = p.get("from").and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
    let to = p.get("to").and_then(Value::as_f64).unwrap_or(a.duration).max(from + 1e-3);
    let orient = p.get("orient").and_then(Value::as_bool).unwrap_or(false);
    let bake = p.get("bake").and_then(Value::as_bool).unwrap_or(false) || p.get("keys").is_some();
    if !bake {
        if let Some(id) = ids.iter().find(|id| a.depends_on(path_id, **id)) {
            return Err(bad(C, format!("object {} can't follow a path that moves with it", id.0)));
        }
        s.edit("Follow Path", |d, _| {
            let anim = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            for id in &ids {
                anim.set_follow(*id, Some(path_id), orient);
                let tr = anim.track_mut(*id, &Prop::Along);
                tr.keys.retain(|k| k.t < from - 1e-9 || k.t > to + 1e-9);
                tr.set(from, AnimValue::Number(0.0), Some(Ease::Linear));
                tr.set(to, AnimValue::Number(100.0), None);
            }
            anim.duration = anim.duration.max(to);
            Ok(())
        })?;
        return Ok(json!({"live": true, "keys": 2 * ids.len()}));
    }
    let n = p.get("keys").and_then(Value::as_u64).map(|k| k as usize).unwrap_or_else(|| ((to - from) * a.fps / 4.0).round() as usize).clamp(4, 240);
    let (start, _) = along(&route, 0.0);
    let mut keys = 0;
    let centers: Vec<(NodeId, splinx_geom::Point)> =
        ids.iter().filter_map(|id| doc.node(*id).and_then(|nd| nd.geometric_bounds()).map(|b| (*id, b.center()))).collect();
    s.edit("Follow Path", |d, _| {
        let anim = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, c) in &centers {
            // the object's centre goes to the path's start, then along it
            // rotation is unwrapped: each key within half a turn of the last, so a full orbit never blends the long way round
            let mut turn = 0.0;
            for k in 0..=n {
                let f = k as f64 / n as f64;
                let (pt, heading) = along(&route, f * total);
                let t = from + (to - from) * f;
                let off = pt - *c;
                anim.track_mut(*id, &Prop::X).set(t, AnimValue::Number(off.x), Some(Ease::Linear));
                anim.track_mut(*id, &Prop::Y).set(t, AnimValue::Number(off.y), Some(Ease::Linear));
                keys += 2;
                if orient {
                    turn += splinx_geom::normalize_deg(heading - turn);
                    anim.track_mut(*id, &Prop::Rotation).set(t, AnimValue::Number(turn), Some(Ease::Linear));
                    keys += 1;
                }
            }
        }
        anim.duration = anim.duration.max(to);
        let _ = start;
        Ok(())
    })?;
    Ok(json!({"keys": keys}))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let Some(a) = st.doc.animation.as_deref() else {
        return Ok(json!({"duration": Animation::default().duration, "fps": Animation::default().fps, "loop": false, "tracks": []}));
    };
    let only: Option<Vec<u64>> = p.get("ids").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_u64).collect());
    let tracks: Vec<Value> = a
        .tracks
        .iter()
        .filter(|tr| only.as_ref().is_none_or(|o| o.contains(&tr.node.0)))
        .map(|tr| {
            let mut v = json!({
                "id": tr.node.0,
                "prop": tr.prop.name(),
                "keys": tr.keys.iter().map(|k| json!({"t": k.t, "value": value_json(&tr.prop, &k.value), "ease": ease_name(k.ease)})).collect::<Vec<_>>(),
            });
            if let Some(e) = &tr.expr {
                v["expr"] = json!(e);
            }
            if let Some(o) = &tr.morph {
                v["morph"] = morph_json(o);
            }
            v
        })
        .collect();
    let mut out = settings_json(a);
    out["tracks"] = json!(tracks);
    if !a.follows.is_empty() {
        out["follows"] = json!(a.follows.iter().map(|f| json!({"id": f.node.0, "path": f.path.0, "orient": f.orient})).collect::<Vec<_>>());
    }
    if !a.parents.is_empty() {
        out["parents"] = json!(a.parents.iter().map(|p| json!({"id": p.child.0, "parent": p.parent.0})).collect::<Vec<_>>());
    }
    Ok(out)
}

/// A tolerance as `anim.setKey` takes the property (opacity and scale in %), in its stored units.
fn stored_tolerance(prop: &Prop, v: f64) -> f64 {
    match prop {
        Prop::Opacity | Prop::Scale | Prop::ScaleX | Prop::ScaleY => v / 100.0,
        _ => v,
    }
}

fn bake(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.bake";
    let ids = targets(s, C, p)?;
    let prop = prop_of(C, p)?;
    if prop.as_ref().is_some_and(|pr| pr.is_color() || pr.is_shape()) {
        return Err(bad(C, "only number properties bake to keys"));
    }
    let given: Option<Vec<(f64, f64)>> = match p.get("samples") {
        None | Some(Value::Null) => None,
        Some(Value::Array(v)) => Some(
            v.iter()
                .map(|e| match e.as_array().map(Vec::as_slice) {
                    Some([t, x]) => t.as_f64().zip(x.as_f64()).filter(|(t, x)| t.is_finite() && x.is_finite()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad(C, "samples: [[t, value], …] with finite numbers"))?,
        ),
        Some(_) => return Err(bad(C, "samples: [[t, value], …]")),
    };
    let doc = s.doc()?.doc.clone();
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let from = p.get("from").and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
    let to = p.get("to").and_then(Value::as_f64).unwrap_or(anim.duration);
    let fps = p.get("fps").and_then(Value::as_f64).unwrap_or(anim.fps);
    if !(fps > 0.0 && fps <= 1000.0) {
        return Err(bad(C, "fps: 0–1000"));
    }
    let tolerance = p.get("tolerance").map(|v| v.as_f64().filter(|x| *x >= 0.0).ok_or_else(|| bad(C, "tolerance: a number ≥ 0"))).transpose()?;
    // (object, property, samples in stored units)
    type Job = (NodeId, Prop, Vec<(f64, f64)>);
    let mut jobs: Vec<Job> = vec![];
    if let Some(mut samples) = given {
        let (Some(prop), [id]) = (prop.clone(), ids.as_slice()) else {
            return Err(bad(C, "samples need one object (ids: [id]) and a prop"));
        };
        doc.node(*id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
        samples.sort_by(|a, b| a.0.total_cmp(&b.0));
        if prop == Prop::Opacity {
            samples.iter_mut().for_each(|s| s.1 /= 100.0);
        }
        jobs.push((*id, prop, samples));
    } else {
        if to <= from {
            return Err(bad(C, "to must be after from"));
        }
        let n = ((to - from) * fps).ceil().max(1.0) as usize;
        for id in &ids {
            let props: Vec<Prop> = match &prop {
                Some(pr) => vec![pr.clone()],
                None => anim
                    .tracks
                    .iter()
                    .filter(|tr| tr.node == *id && !tr.prop.is_color() && !tr.prop.is_shape() && (!tr.keys.is_empty() || tr.expr.is_some()))
                    .map(|tr| tr.prop.clone())
                    .collect(),
            };
            for pr in props {
                if splinx_doc::animation::rest_value(&doc, *id, &pr).is_none() {
                    return Err(bad(C, format!("object {} has no {}", id.0, pr.name())));
                }
                let samples: Vec<(f64, f64)> = (0..=n)
                    .filter_map(|k| {
                        let t = (from + k as f64 / fps).min(to);
                        anim.value(&doc, *id, &pr, t).and_then(|v| v.number()).map(|v| (t, v))
                    })
                    .collect();
                jobs.push((*id, pr, samples));
            }
        }
    }
    let mut report = vec![];
    let mut writes = vec![];
    for (id, pr, samples) in jobs {
        if samples.is_empty() {
            continue;
        }
        let tol = tolerance.map_or_else(|| splinx_doc::bake::default_tolerance(&pr), |v| stored_tolerance(&pr, v));
        let kept = splinx_doc::bake::reduce(&samples, tol);
        let err = splinx_doc::bake::max_error(&samples, &kept);
        let shown = if pr == Prop::Opacity || matches!(pr, Prop::Scale | Prop::ScaleX | Prop::ScaleY) { err * 100.0 } else { err };
        report.push(json!({"id": id.0, "prop": pr.name(), "samples": samples.len(), "keys": kept.len(), "maxError": (shown * 1e6).round() / 1e6}));
        let keys: Vec<(f64, f64)> = kept.iter().map(|&i| samples[i]).collect();
        writes.push((id, pr, keys));
    }
    if writes.is_empty() {
        return Err(bad(C, "nothing to bake: no keyed or expression number property on these objects"));
    }
    s.edit("Bake to Keys", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        for (id, pr, keys) in writes {
            let (t0, t1) = (keys[0].0, keys[keys.len() - 1].0);
            let tr = a.track_mut(id, &pr);
            tr.expr = None;
            tr.keys.retain(|k| k.t < t0 - NEAR || k.t > t1 + NEAR);
            for (t, v) in keys {
                tr.set(t, AnimValue::Number(v), Some(Ease::Linear));
            }
            a.duration = a.duration.max(t1);
        }
        Ok(())
    })?;
    Ok(json!({"tracks": report}))
}

fn value_at(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.valueAt";
    let id = p.get("id").and_then(Value::as_u64).map(NodeId).ok_or_else(|| bad(C, "id is required"))?;
    let prop = prop_of(C, p)?.ok_or_else(|| bad(C, "prop is required"))?;
    let t = time(C, p, "t")?;
    let st = s.doc()?;
    let v = match st.doc.animation.as_deref() {
        Some(a) if st.doc.node(id).is_some() && splinx_doc::animation::rest_value(&st.doc, id, &prop).is_some() => a.value(&st.doc, id, &prop, t),
        _ => current(&st.doc, id, &prop, t),
    };
    v.map(|v| value_json(&prop, &v)).ok_or_else(|| bad(C, format!("object {} has no {}", id.0, prop.name())))
}

#[cfg(test)]
mod tests {

    /// Dash offsets and lengths, a gradient's angle, stop and colour, an effect's colour and where type on a path
    /// starts take keys; each is set in the frame at its time; objects without them refuse the key.
    #[test]
    fn strokes_gradients_effect_colours_and_path_starts_take_keys() {
        use splinx_doc::NodeId;
        use splinx_doc::animation::Prop;
        let mut s = Session::new();
        s.execute("file.new", &serde_json::json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &serde_json::json!({"x": 20, "y": 20, "width": 100, "height": 60})).unwrap()["id"].as_u64().unwrap();
        s.execute("stroke.set", &serde_json::json!({"ids": [id], "weight": 2, "dash": [8, 4]})).unwrap();
        s.execute("paint.setFill", &serde_json::json!({"ids": [id], "gradient": {"kind": "linear", "stops": [{"offset": 0, "color": "#000000"}, {"offset": 1, "color": "#ffffff"}]}})).unwrap();
        s.execute("effect.apply", &serde_json::json!({"ids": [id], "effect": "stylize.dropShadow", "params": {"color": "#000000"}})).unwrap();
        let key = |s: &mut Session, prop: &str, t: f64, v: serde_json::Value| {
            s.execute("anim.setKey", &serde_json::json!({"ids": [id], "prop": prop, "t": t, "value": v, "ease": "linear"})).unwrap();
        };
        key(&mut s, "dashOffset", 0.0, serde_json::json!(0));
        key(&mut s, "dashOffset", 1.0, serde_json::json!(24));
        key(&mut s, "dash:0", 1.0, serde_json::json!(16));
        key(&mut s, "gradientAngle", 0.0, serde_json::json!(0));
        key(&mut s, "gradientAngle", 1.0, serde_json::json!(90));
        key(&mut s, "gradientStop:1", 1.0, serde_json::json!(50));
        key(&mut s, "gradientColor:0", 0.0, serde_json::json!("#000000"));
        key(&mut s, "gradientColor:0", 1.0, serde_json::json!("#ff0000"));
        key(&mut s, "effectColor:stylize.dropShadow:color", 0.0, serde_json::json!("#000000"));
        key(&mut s, "effectColor:stylize.dropShadow:color", 1.0, serde_json::json!("#3b5bdb"));
        let doc = s.doc().unwrap().doc.clone();
        let anim = doc.animation.as_deref().unwrap();
        let f = anim.frame(&doc, 0.5);
        let n = f.node(NodeId(id)).unwrap();
        let st = n.appearance.stroke().unwrap();
        let d = st.dash.as_ref().unwrap();
        assert_eq!((d.offset, d.pattern[0]), (12.0, 16.0), "the dash marches half way; a single key holds its length throughout");
        let splinx_color::Paint::Gradient(g) = &n.appearance.fill().unwrap().paint else { panic!("a gradient") };
        let angle = g.geom.map_or(g.angle, |geom| geom.angle_deg());
        assert!((angle - 45.0).abs() < 1e-6, "{angle}");
        let red = g.gradient.stops[0].color.to_rgb();
        assert!(red[0] > 0.3 && red[1] < 0.2, "half way from black to red: {red:?}");
        let shadow = n.appearance.effects.iter().find(|e| e.id == "stylize.dropShadow").unwrap();
        assert_ne!(shadow.params["color"], serde_json::json!("#000000"));
        let end = anim.frame(&doc, 1.0);
        let n = end.node(NodeId(id)).unwrap();
        assert_eq!(n.appearance.stroke().unwrap().dash.as_ref().unwrap().pattern[0], 16.0);
        let splinx_color::Paint::Gradient(g) = &n.appearance.fill().unwrap().paint else { panic!("a gradient") };
        assert_eq!(g.gradient.stops[1].offset, 0.5);
        assert_eq!(n.appearance.effects.iter().find(|e| e.id == "stylize.dropShadow").unwrap().params["color"], serde_json::json!("#3b5bdb"));
        assert!(anim.track(NodeId(id), &Prop::DashOffset).is_some());
        // a plain square has none of them
        let plain = s.execute("shape.rectangle", &serde_json::json!({"x": 200, "y": 20, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        // (paint.setFill above made the gradient the default for new art: this one is solid, without dashes)
        s.execute("paint.setFill", &serde_json::json!({"ids": [plain], "color": "#808080"})).unwrap();
        s.execute("stroke.set", &serde_json::json!({"ids": [plain], "dash": null})).unwrap();
        for prop in ["dashOffset", "gradientAngle", "gradientColor:0", "effectColor:stylize.dropShadow:color", "pathStart"] {
            assert!(s.execute("anim.setKey", &serde_json::json!({"ids": [plain], "prop": prop, "t": 0, "value": 1})).is_err(), "{prop}");
        }
        // type on a path starts further along
        let curve = s.execute("shape.line", &serde_json::json!({"x1": 20, "y1": 150, "x2": 280, "y2": 150})).unwrap()["id"].as_u64().unwrap();
        let tx =
            s.execute("text.createInPath", &serde_json::json!({"path": curve, "mode": "onPath", "text": "along"})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &serde_json::json!({"ids": [tx], "prop": "pathStart", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &serde_json::json!({"ids": [tx], "prop": "pathStart", "t": 1, "value": 50})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let f = doc.animation.as_deref().unwrap().frame(&doc, 0.5);
        let splinx_doc::NodeKind::Text(t) = &f.node(NodeId(tx)).unwrap().kind else { panic!("type") };
        let splinx_doc::text::TextKind::OnPath { start, .. } = t.kind else { panic!("on a path") };
        assert!((start - 0.25).abs() < 1e-9, "{start}");
    }
    use serde_json::json;

    use crate::Session;

    /// A text expression counts: numbers in braces computed at every moment and formatted.
    #[test]
    fn a_text_expression_counts_up_with_thousands() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 100})).unwrap();
        let id = s.execute("text.create", &json!({"x": 10, "y": 50, "text": "0 users", "size": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "text", "expr": "{linear(t, 0, 2, 0, 1250):,.0f} users"})).unwrap();
        let at = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": "text", "t": t})).unwrap();
        assert_eq!(at(&mut s, 1.0), json!("625 users"));
        assert_eq!(at(&mut s, 2.0), json!("1,250 users"));
        // keyed text gives `value`: the number it starts with
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "text", "t": 0, "value": "40 kg"})).unwrap();
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "text", "expr": "{value * 2.2:.1f} lb"})).unwrap();
        assert_eq!(at(&mut s, 0.5), json!("88.0 lb"));
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "text", "expr": "{t"})).is_err());
        let r = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap()["id"].as_u64().unwrap();
        assert!(s.execute("anim.setExpression", &json!({"ids": [r], "prop": "text", "expr": "{t}"})).is_err(), "not text");
    }

    /// A colour expression on a fill: blue to orange as a marker passes, mixed in OKLab; a stroke expression with no
    /// keys starts from the colour as drawn; checked and refused like number expressions.
    #[test]
    fn a_colour_expression_follows_a_marker() {
        let mut s = Session::new();
        let id = square(&mut s);
        s.execute("anim.marker.set", &json!({"name": "wrap", "t": 1})).unwrap();
        let src = "mix('#3B5BDB', '#E8590C', easeExpoOut(since('wrap'), 0, 0.5, 0, 1))";
        assert_eq!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "fill", "expr": src})).unwrap()["set"], 1);
        let at = |s: &mut Session, prop: &str, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": prop, "t": t})).unwrap();
        assert_eq!(at(&mut s, "fill", 0.5), json!("#3b5bdb"));
        assert_eq!(at(&mut s, "fill", 2.0), json!("#e8590c"));
        let mid = at(&mut s, "fill", 1.1);
        assert!(mid != json!("#3b5bdb") && mid != json!("#e8590c"), "{mid}");
        // value: the colour as drawn when there are no keys
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "stroke", "expr": "mix(value, '#ffffff', 1 if t > 1 else 0)"})).unwrap();
        assert_eq!(at(&mut s, "stroke", 2.0), json!("#ffffff"));
        let c = s.execute("anim.checkExpression", &json!({"expr": src, "id": id, "prop": "fill", "t": 2})).unwrap();
        assert_eq!((c["ok"].clone(), c["value"].clone()), (json!(true), json!("#e8590c")), "{c}");
        let bad = s.execute("anim.checkExpression", &json!({"expr": "mix('#fff', 1)", "id": id, "prop": "fill"})).unwrap();
        assert_eq!(bad["ok"], false);
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "fill", "expr": "t * 2"})).is_err());
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "fill", "expr": "mix('#fff', '#000', prop(999, 'x'))"})).is_err());
        // the expo eases on keys
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "expoIn"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 1023})).unwrap();
        let x = at(&mut s, "x", 0.5).as_f64().unwrap();
        assert!((x - 31.0).abs() < 1e-6, "2^5 - 1: {x}");
    }

    fn square(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap()
    }

    /// Text keys hold: a counter ticks from one text to the next, frames show it, and only text objects take them.
    #[test]
    fn text_keys_change_the_text_and_hold() {
        let mut s = Session::new();
        let other = square(&mut s);
        let id = s.execute("text.create", &json!({"x": 20, "y": 120, "text": "0 steps", "size": 18})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "text", "t": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "text", "t": 1, "value": "1 step"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "text", "t": 2, "value": 2})).unwrap();
        let v = |t: f64, s: &mut Session| s.execute("anim.valueAt", &json!({"id": id, "prop": "text", "t": t})).unwrap();
        assert_eq!((v(0.5, &mut s), v(1.0, &mut s), v(9.0, &mut s)), (json!("0 steps"), json!("1 step"), json!("2")));
        let l = s.execute("anim.list", &json!({"ids": [id]})).unwrap();
        assert!(l["tracks"][0]["keys"].as_array().unwrap().iter().all(|k| k["ease"] == "hold"), "{l}");
        // the frame shows it
        let st = s.doc().unwrap();
        let f = st.doc.animation.as_deref().unwrap().frame(&st.doc, 1.5);
        let splinx_doc::NodeKind::Text(t) = &f.node(splinx_doc::NodeId(id)).unwrap().kind else { panic!() };
        assert_eq!(t.plain_text(), "1 step");
        assert!(s.execute("anim.setKey", &json!({"ids": [other], "prop": "text", "t": 0, "value": "x"})).is_err(), "not text");
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "text", "expr": "t"})).is_err(), "no field: keys only");
    }

    #[test]
    fn bake_turns_an_expression_into_few_keys_within_the_tolerance() {
        let mut s = Session::new();
        let id = square(&mut s);
        s.execute("anim.settings", &json!({"duration": 4, "fps": 30})).unwrap();
        s.execute("anim.setExpression", &json!({"prop": "x", "expr": "40 * sin(tau * t / 4)"})).unwrap();
        let r = s.execute("anim.bake", &json!({})).unwrap();
        let tr = &r["tracks"][0];
        assert_eq!(tr["prop"], "x");
        assert_eq!(tr["samples"], 121);
        let keys = tr["keys"].as_u64().unwrap();
        assert!(keys > 8 && keys < 40, "{keys}");
        assert!(tr["maxError"].as_f64().unwrap() <= 0.25);
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert!(l["tracks"][0].get("expr").is_none(), "the expression is baked away");
        let v = s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": 1})).unwrap().as_f64().unwrap();
        assert!((v - 40.0).abs() <= 0.25, "{v}");
        // one undo step brings the expression back
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.execute("anim.list", &json!({})).unwrap()["tracks"][0].get("expr").is_some());
    }

    #[test]
    fn bake_writes_given_samples_and_reads_opacity_in_percent() {
        let mut s = Session::new();
        let id = square(&mut s);
        let samples: Vec<[f64; 2]> = (0..=30).map(|k| [k as f64 / 30.0, 100.0 * k as f64 / 30.0]).collect();
        let r = s.execute("anim.bake", &json!({"ids": [id], "prop": "opacity", "samples": samples})).unwrap();
        assert_eq!(r["tracks"][0]["keys"], 2, "a straight fade is two keys");
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "opacity", "t": 0.5})).unwrap(), json!(50.0));
        assert!(s.execute("anim.bake", &json!({"ids": [id], "samples": samples})).is_err(), "samples need a prop");
        assert!(s.execute("anim.bake", &json!({"ids": [id], "prop": "fill"})).is_err());
        assert!(s.execute("anim.bake", &json!({"ids": [id], "prop": "x", "samples": [[0, "a"]]})).is_err());
    }

    #[test]
    fn keys_set_list_and_undo_as_one_step() {
        let mut s = Session::new();
        let id = square(&mut s);
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 2, "value": 120, "ease": "linear"})).unwrap();
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert_eq!(l["tracks"][0]["id"], id);
        assert_eq!(l["tracks"][0]["keys"][0]["value"], 0.0, "the current value: at rest");
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": 1})).unwrap(), json!(60.0));
        s.execute("edit.undo", &json!({})).unwrap();
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert_eq!(l["tracks"][0]["keys"].as_array().unwrap().len(), 1, "the second key undone");
    }

    #[test]
    fn colours_effects_and_bad_input_are_checked() {
        let mut s = Session::new();
        let id = square(&mut s);
        assert!(s.execute("anim.setKey", &json!({"prop": "fill", "t": 1, "value": 3})).is_err());
        assert!(s.execute("anim.setKey", &json!({"prop": "wobble", "t": 1})).is_err());
        assert!(s.execute("anim.setKey", &json!({"prop": "effect:threeD.extrude:rotateY", "t": 1, "value": 30})).is_err(), "no such effect");
        s.execute("anim.setKey", &json!({"prop": "fill", "t": 1, "value": "#3366ff"})).unwrap();
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "fill", "t": 3})).unwrap(), json!("#3366ff"));
        s.execute("effect.apply", &json!({"effect": "threeD.extrude"})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "effect:threeD.extrude:rotateY", "t": 4, "value": 90})).unwrap();
        // the timeline grew to hold it
        assert_eq!(s.execute("anim.settings", &json!({})).unwrap()["duration"], 5.0);
        s.execute("anim.setKey", &json!({"prop": "opacity", "t": 8, "value": 0})).unwrap();
        assert_eq!(s.execute("anim.settings", &json!({})).unwrap()["duration"], 8.0);
    }

    /// Opacity keys speak percent, as `transparency.set` and the drawing commands do; the old 0–1 form still works
    /// and says it is deprecated.
    #[test]
    fn opacity_keys_are_percent_like_everywhere_else() {
        let mut s = Session::new();
        let id = square(&mut s);
        let r = s.execute("anim.setKey", &json!({"prop": "opacity", "t": 0, "value": 100})).unwrap();
        assert!(r.get("deprecated").is_none(), "{r}");
        s.execute("anim.setKey", &json!({"prop": "opacity", "t": 2, "value": 20, "ease": "linear"})).unwrap();
        s.execute("anim.setEase", &json!({"t": 0, "ease": "linear"})).unwrap();
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "opacity", "t": 1})).unwrap(), json!(60.0));
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert_eq!(l["tracks"][0]["keys"][1]["value"], json!(20.0));
        // drawn at 20 % at 2 s: the document keeps 0–1
        assert!(
            (s.doc().unwrap().doc.animation.as_ref().unwrap().number_at(splinx_doc::NodeId(id), &splinx_doc::animation::Prop::Opacity, 2.0) - 0.2)
                .abs()
                < 1e-9
        );
        // the old form: 0–1, read as a fraction, flagged
        let r = s.execute("anim.setKey", &json!({"prop": "opacity", "t": 3, "value": 0.5})).unwrap();
        assert!(r["deprecated"].as_str().unwrap().contains("0–100"), "{r}");
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "opacity", "t": 3})).unwrap(), json!(50.0));
        // without a value: the object's own opacity, in percent when read back
        s.execute("transparency.set", &json!({"opacity": 40})).unwrap();
        s.execute("anim.clear", &json!({})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "opacity", "t": 1})).unwrap();
        assert!((s.execute("anim.valueAt", &json!({"id": id, "prop": "opacity", "t": 1})).unwrap().as_f64().unwrap() - 40.0).abs() < 1e-3);
    }

    #[test]
    fn an_object_follows_a_path_evenly_and_can_turn_with_it() {
        let mut s = Session::new();
        let id = square(&mut s);
        // a straight path from (0, 100) to (200, 100), then straight down to (200, 200)
        let path = s.execute("path.create", &json!({"d": "M0 100 L200 100 L200 200"})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("anim.followPath", &json!({"ids": [id], "path": path, "from": 0, "to": 3, "orient": true, "keys": 6})).unwrap();
        assert_eq!(r["keys"], 21, "7 points × x, y, rotation");
        // the square's centre (60, 60) starts on the path's start and is half way along (150 of 300) at 1.5 s
        let x = |t: f64, s: &mut Session| s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": t})).unwrap().as_f64().unwrap();
        assert!((x(0.0, &mut s) + 60.0).abs() < 1e-6);
        assert!((x(1.5, &mut s) - 90.0).abs() < 1e-6, "{}", x(1.5, &mut s));
        // going down at the end: turned 90° clockwise (−90)
        let rot = s.execute("anim.valueAt", &json!({"id": id, "prop": "rotation", "t": 3})).unwrap().as_f64().unwrap();
        assert!((rot + 90.0).abs() < 1e-6, "{rot}");
        assert!(s.execute("anim.followPath", &json!({"ids": [id], "path": id})).is_err(), "not a path");
    }

    #[test]
    fn a_full_orbit_turns_smoothly_without_spinning() {
        let mut s = Session::new();
        let id = square(&mut s);
        // a closed circle around (100, 100): the heading turns a full 360°
        let path = s.execute("shape.ellipse", &json!({"x": 20, "y": 20, "width": 160, "height": 160})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.followPath", &json!({"ids": [id], "path": path, "from": 0, "to": 4, "orient": true, "keys": 48})).unwrap();
        let l = s.execute("anim.list", &json!({"ids": [id]})).unwrap();
        let rot = l["tracks"].as_array().unwrap().iter().find(|t| t["prop"] == "rotation").unwrap();
        let v: Vec<f64> = rot["keys"].as_array().unwrap().iter().map(|k| k["value"].as_f64().unwrap()).collect();
        for w in v.windows(2) {
            assert!((w[1] - w[0]).abs() < 180.0, "jump {} → {}", w[0], w[1]);
        }
        let span = v.last().unwrap() - v.first().unwrap();
        assert!((span.abs() - 360.0).abs() < 30.0, "a full turn in total: {span}");
    }

    #[test]
    fn expressions_set_check_list_and_go() {
        let mut s = Session::new();
        let id = square(&mut s);
        let other = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 2, "value": 100})).unwrap();
        let r = s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": "value + 10"})).unwrap();
        assert_eq!(r["set"], 1);
        let x = |s: &mut Session, id: u64, prop: &str, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": prop, "t": t})).unwrap();
        assert_eq!(x(&mut s, id, "x", 1.0), json!(60.0));
        // an expression without keys starts from the value as drawn; opacity speaks percent
        s.execute("anim.setExpression", &json!({"ids": [other], "prop": "opacity", "expr": "value / 2"})).unwrap();
        assert_eq!(x(&mut s, other, "opacity", 0.0), json!(50.0));
        s.execute("anim.setExpression", &json!({"ids": [other], "prop": "y", "expr": format!("prop({id}, 'x') / 2")})).unwrap();
        assert_eq!(x(&mut s, other, "y", 2.0), json!(55.0));
        let l = s.execute("anim.list", &json!({"ids": [other]})).unwrap();
        assert_eq!(l["tracks"][0]["expr"], "value / 2");
        assert_eq!(l["tracks"][0]["keys"], json!([]));
        // errors say where; circles and missing objects are refused
        let e = s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": "(value +\n foo)"})).unwrap_err().to_string();
        assert!(e.contains("line 2, column 2") && e.contains("unknown name `foo`"), "{e}");
        let e = s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": format!("prop({other}, 'y')")})).unwrap_err().to_string();
        assert!(e.contains("circle"), "{e}");
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": "prop(999, 'x')"})).is_err());
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "fill", "expr": "1"})).is_err());
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x"})).is_err(), "expr is required");
        // check without setting
        let c = s.execute("anim.checkExpression", &json!({"expr": "wiggle(2, 5) + prop(3, 'y')"})).unwrap();
        assert_eq!(c["ok"], true);
        assert_eq!(c["reads"], json!([{"id": 3, "prop": "y"}]));
        let c = s.execute("anim.checkExpression", &json!({"expr": "1 +"})).unwrap();
        assert_eq!((c["ok"].clone(), c["line"].clone()), (json!(false), json!(1)));
        let c = s.execute("anim.checkExpression", &json!({"expr": "t * 100", "id": id, "prop": "rotation", "t": 0.5})).unwrap();
        assert_eq!(c["value"], json!(50.0));
        let c = s.execute("anim.checkExpression", &json!({})).unwrap();
        assert!(c["functions"].as_array().unwrap().iter().any(|f| f["name"] == "wiggle"));
        // removing the expression leaves the keys; one undo brings it back
        assert_eq!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": null})).unwrap()["removed"], 1);
        assert_eq!(x(&mut s, id, "x", 1.0), json!(50.0));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(x(&mut s, id, "x", 1.0), json!(60.0));
        // an expression-only track goes with its expression
        s.execute("anim.setExpression", &json!({"ids": [other], "prop": "opacity", "expr": ""})).unwrap();
        let l = s.execute("anim.list", &json!({"ids": [other]})).unwrap();
        assert_eq!(l["tracks"].as_array().unwrap().len(), 1, "only y is left");
    }

    #[test]
    fn a_path_draws_on_with_a_keyed_trim() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 100})).unwrap();
        let id = s.execute("shape.line", &json!({"x1": 0, "y1": 50, "x2": 300, "y2": 50, "appearance": {"stroke": "#000000", "width": 4}})).unwrap()
            ["id"]
            .as_u64()
            .unwrap();
        s.execute("effect.apply", &json!({"effect": "path.trim", "ids": [id], "params": {"end": 0}})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "effect:path.trim:end", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "effect:path.trim:end", "t": 2, "value": 100})).unwrap();
        // half way through, the line is drawn half way: ink up to x = 150 and none beyond
        let doc = s.doc().unwrap().doc.clone();
        let posed = doc.animation.as_ref().unwrap().frame(&doc, 1.0);
        let img = splinx_render::Renderer::new().render_region(&posed, splinx_geom::Rect::new(0.0, 0.0, 300.0, 100.0), 1.0, true);
        let ink = |x: u32| img.pixels[((50 * img.width + x) * 4) as usize] < 128;
        assert!(ink(20) && ink(140), "drawn");
        assert!(!ink(160) && !ink(280), "not yet");
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "effect:path.trim:end", "t": 1.5})).unwrap(), json!(75.0));
    }

    #[test]
    fn keys_move_ease_and_go() {
        let mut s = Session::new();
        let id = square(&mut s);
        for (t, v) in [(0, 0), (1, 90)] {
            s.execute("anim.setKey", &json!({"prop": "rotation", "t": t, "value": v})).unwrap();
        }
        assert_eq!(s.execute("anim.moveKey", &json!({"from": 1, "to": 3})).unwrap()["moved"], 1);
        s.execute("anim.setEase", &json!({"t": 0, "ease": "linear"})).unwrap();
        assert_eq!(s.execute("anim.valueAt", &json!({"id": id, "prop": "rotation", "t": 1.5})).unwrap(), json!(45.0));
        assert_eq!(s.execute("anim.removeKey", &json!({"t": 3})).unwrap()["removed"], 1);
        s.execute("anim.clear", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.animation.is_none());
        let l = s.execute("anim.settings", &json!({"duration": 12, "fps": 60, "loop": true})).unwrap();
        assert_eq!(l, json!({"duration": 12.0, "fps": 60.0, "loop": true}));
        assert!(s.execute("anim.settings", &json!({"fps": 500})).is_err());
    }

    const STAR: &str = "M160 40 L171.8 63.8 L198 67.6 L179 86.2 L183.5 112.4 L160 100 L136.5 112.4 L141 86.2 L122 67.6 L148.2 63.8 Z";

    fn centre(d: &str) -> (f64, f64) {
        let b = kurbo::BezPath::from_svg(d).unwrap();
        let r = kurbo::Shape::bounding_box(&b);
        (r.center().x, r.center().y)
    }

    #[test]
    fn shape_keys_morph_a_path_and_report_outlines_as_path_data() {
        let mut s = Session::new();
        let id = square(&mut s);
        let r = s.execute("anim.setKey", &json!({"prop": "path", "t": 0, "ease": "linear"})).unwrap();
        assert_eq!(r["keys"], 1, "the square's own outline");
        s.execute("anim.setKey", &json!({"prop": "path", "t": 2, "value": STAR})).unwrap();
        let mid = s.execute("anim.valueAt", &json!({"id": id, "prop": "path", "t": 1})).unwrap();
        let d = mid.as_str().unwrap();
        let (x, _) = centre(d);
        assert!(x > 60.0 && x < 160.0, "half way between the square and the star: {d}");
        let l = s.execute("anim.list", &json!({})).unwrap();
        assert!(l["tracks"][0]["keys"][1]["value"].as_str().unwrap().starts_with('M'));
        // options: on the track, listed, and the in-between changes with them
        assert!(s.execute("anim.morphOptions", &json!({"bend": 150})).is_err());
        let o = s.execute("anim.morphOptions", &json!({"linear": true})).unwrap();
        assert_eq!(o["linear"], true);
        assert_eq!(s.execute("anim.list", &json!({})).unwrap()["tracks"][0]["morph"]["linear"], true);
        assert_eq!(s.execute("anim.morphOptions", &json!({})).unwrap()["linear"], true);
        let lin = s.execute("anim.valueAt", &json!({"id": id, "prop": "path", "t": 1})).unwrap();
        assert_ne!(lin, mid);
        s.execute("anim.morphOptions", &json!({"reset": true})).unwrap();
        assert!(s.execute("anim.list", &json!({})).unwrap()["tracks"][0].get("morph").is_none());
        // a key from another object's outline
        let other = s.execute("shape.ellipse", &json!({"x": 20, "y": 120, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "path", "t": 3, "from": other})).unwrap();
        let end = s.execute("anim.valueAt", &json!({"id": id, "prop": "path", "t": 3})).unwrap();
        let (cx, cy) = centre(end.as_str().unwrap());
        assert!((cx - 50.0).abs() < 1e-6 && (cy - 150.0).abs() < 1e-6, "{end}");
        // what can't take shape keys says so
        assert!(s.execute("anim.setKey", &json!({"ids": [id], "prop": "path", "t": 1, "value": 3})).is_err());
        assert!(s.execute("anim.setKey", &json!({"ids": [id], "prop": "path", "t": 1, "value": "nonsense"})).is_err());
        assert!(s.execute("anim.setKey", &json!({"ids": [id], "prop": "maskPath", "t": 1})).is_err(), "no opacity mask");
        assert!(s.execute("anim.setExpression", &json!({"ids": [id], "prop": "path", "expr": "t"})).is_err());
        // undo takes the last key back
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("anim.list", &json!({})).unwrap()["tracks"][0]["keys"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn clip_groups_and_opacity_masks_take_shape_keys() {
        let mut s = Session::new();
        let art = square(&mut s);
        let clip = s.execute("shape.ellipse", &json!({"x": 50, "y": 50, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [art, clip]})).unwrap();
        let g = s.execute("object.clippingMask.make", &json!({})).unwrap();
        let group = g["id"].as_u64().unwrap_or_else(|| s.doc().unwrap().selection.objects[0].0);
        // keyed on the clip group: the keys go to its clipping path
        let r = s.execute("anim.setKey", &json!({"ids": [group], "prop": "path", "t": 0})).unwrap();
        assert_eq!(r["ids"], json!([clip]));
        s.execute("anim.setKey", &json!({"ids": [group], "prop": "path", "t": 1, "value": "M0 0 H200 V200 H0 Z"})).unwrap();
        let f = s.doc().unwrap().doc.animation.as_ref().unwrap().frame(&s.doc().unwrap().doc, 1.0);
        assert_eq!(f.node(splinx_doc::NodeId(group)).unwrap().geometric_bounds().unwrap().width(), 200.0, "bounded by its grown clipping path");
        // an opacity mask's path
        let mut s = Session::new();
        let a = square(&mut s);
        let m = s.execute("shape.rectangle", &json!({"x": 40, "y": 40, "width": 10, "height": 40})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [a, m]})).unwrap();
        s.execute("transparency.makeOpacityMask", &json!({})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [a], "prop": "maskPath", "t": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [a], "prop": "maskPath", "t": 2, "value": "M40 40 H80 V80 H40 Z"})).unwrap();
        let w = s.execute("anim.valueAt", &json!({"id": a, "prop": "maskPath", "t": 1})).unwrap();
        let b = kurbo::Shape::bounding_box(&kurbo::BezPath::from_svg(w.as_str().unwrap()).unwrap());
        assert!((b.width() - 25.0).abs() < 1.0, "the mask half way to the whole square: {b:?}");
    }

    #[test]
    fn the_morph_query_matches_shapes_without_changing_the_document() {
        let mut s = Session::new();
        let id = square(&mut s);
        let r = s.execute("anim.morph", &json!({"from": id, "to": STAR, "at": [0.0, 0.5, 1.0], "spacing": 0})).unwrap();
        assert_eq!(r["anchors"], 10);
        assert_eq!(r["shapes"].as_array().unwrap().len(), 3);
        let first = s.execute("anim.morph", &json!({"from": id, "to": STAR, "firstVertex": true, "spacing": 0})).unwrap();
        assert!(r["crossings"].as_u64().unwrap() <= first["crossings"].as_u64().unwrap());
        assert!(s.doc().unwrap().doc.animation.is_none());
        assert!(s.execute("anim.morph", &json!({"from": id})).is_err());
    }
}
