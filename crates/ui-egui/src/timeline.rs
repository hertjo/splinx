//! The Timeline (Window › Timeline): the document's keyframe animation ([`splinx_doc::animation`]) at a playhead.
//!
//! A strip under the canvas: play / pause, back to the start, the time, loop, the length and frame rate, and + Key
//! (a key at the playhead on the selected objects, with the value each has there now). Below, a ruler to scrub on and
//! a row per animated object (the selected ones, else all of them), its properties beneath it, each key a diamond:
//! click to select it (and move the playhead there), drag it to another time, right-click for its ease or to delete
//! it, Delete removes the selected key. While the Timeline is open, the canvas shows the document at the playhead.
//!
//! **Posed.** While the Timeline is open and paused, the document is shown and edited at the playhead: its animated
//! objects are swapped for how they are then (no undo step), so handles, hover and clicks match what is drawn. Each
//! frame starts by putting the rest pose back ([`unpose`]): commands, saving and recovery never see the posed copy. An
//! edit made while posed is turned back: with **Record** on it becomes keys at the playhead ([`Animation::record`]: a
//! move, turn or scale, opacity, colours, stroke width, effect numbers) and the rest pose stays; with Record off it
//! reaches the rest pose through the inverse of the object's transform there. Its undo step restores the rest pose.
//!
//! **Sound.** The document's narration, sound effects and music show in lanes under the rows and play with the
//! Timeline, the audio's position driving the playhead; dragging the playhead plays a snippet
//! ([`crate::timeline_sound`]).
//!
//! `timeline.show`, `timeline.seek`, `timeline.play`, `timeline.record` and `timeline.status` drive it from scripts and
//! agents; the keys themselves are `anim.*` commands (one undo step each).

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use splinx_doc::animation::{Animation, Ease, Prop};
use splinx_doc::{Document, NodeId};

use crate::SplinxApp;
use crate::theme::Tokens;

/// The Timeline's state (not saved with the document).
#[derive(Default)]
pub struct Timeline {
    /// The strip is shown.
    pub open: bool,
    /// The playhead, in seconds.
    pub t: f64,
    /// Playing since (wall-clock ms, the playhead then).
    playing: Option<(f64, f64)>,
    /// The key last clicked: (object, property, time).
    selected: Option<(NodeId, Prop, f64)>,
    /// A key being dragged: (object, property, its time, the time it is dragged to).
    dragging: Option<(NodeId, Prop, f64, f64)>,
    /// The last frame made: (document uid, revision, time) and it.
    cache: Option<((u64, u64, u64), Arc<Document>)>,
    /// Record: edits at the playhead set keys.
    pub record: bool,
    /// The document while posed at the playhead.
    posed: Option<Posed>,
    /// The ease curve's handles while one is dragged (x1, y1, x2, y2).
    ease_drag: Option<[f64; 4]>,
    /// A motion path's key dot being dragged: (object, its time, where it is dragged to on the page).
    path_drag: Option<(NodeId, f64, splinx_geom::Point)>,
    /// An anchor being dragged on the canvas: (object, where it is dragged to on the page).
    anchor_drag: Option<(NodeId, splinx_geom::Point)>,
    /// The expression being edited, in its window.
    expr_edit: Option<ExprEdit>,
    /// A marker being dragged along the ruler: (its name, the time it is dragged to).
    marker_drag: Option<(String, f64)>,
    /// A marker being renamed: (its name, the new name).
    marker_rename: Option<(String, String)>,
    /// The graph editor, shown instead of the key rows ([`crate::graph_editor`]).
    pub graph: crate::graph_editor::GraphState,
}

/// An expression open for editing: the objects it goes on, the property, the text, and what the last Apply said.
struct ExprEdit {
    ids: Vec<NodeId>,
    prop: Prop,
    text: String,
    error: Option<String>,
    /// The field takes the keyboard on the first frame, with the text selected.
    focus: bool,
}

/// A document posed at the playhead: the rest pose, the posed copy, the time, and the undo depth then.
struct Posed {
    uid: u64,
    base: Arc<Document>,
    posed: Arc<Document>,
    t: f64,
    undo: usize,
}

/// Row height, label column width, ruler height.
const ROW: f32 = 20.0;
const LABELS: f32 = 170.0;
const RULER: f32 = 20.0;
/// At most this many rows show (the strip's height follows its rows).
const MAX_ROWS: usize = 12;

impl Timeline {
    pub fn playing(&self) -> bool {
        self.playing.is_some()
    }
}

/// The document as the canvas should show it: at the playhead while the Timeline is open and it has keys.
pub fn frame(app: &mut SplinxApp, doc: &Arc<Document>, uid: u64, revision: u64) -> Option<Arc<Document>> {
    let tl = &mut app.timeline;
    // posed: the document is already at the playhead
    if !tl.open || tl.posed.is_some() {
        return None;
    }
    let a = doc.animation.as_deref().filter(|a| !a.tracks.is_empty() || !doc.clips.is_empty())?;
    let t = a.time(tl.t);
    // a key being dragged shows where it goes
    let preview;
    let anim = if let Some((node, prop, from, to)) = &tl.dragging {
        let mut moved = a.clone();
        if let Some(tr) = moved.tracks.iter_mut().find(|tr| tr.node == *node && tr.prop == *prop)
            && let Some(i) = tr.keys.iter().position(|k| (k.t - from).abs() < 1e-4)
        {
            let k = tr.keys.remove(i);
            tr.set(*to, k.value, Some(k.ease));
        }
        preview = moved;
        &preview
    } else {
        a
    };
    let key = (uid, revision, t.to_bits() ^ u64::from(tl.dragging.is_some()));
    if let Some((k, f)) = &tl.cache
        && *k == key
        && tl.dragging.is_none()
    {
        return Some(f.clone());
    }
    let f = Arc::new(app.poses.pose(anim, doc, t).doc);
    app.timeline.cache = Some((key, f.clone()));
    Some(f)
}

/// Each frame: move the playhead while playing.
pub fn tick(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some((since, from)) = app.timeline.playing else { return };
    let (duration, looping) = app.session.active().and_then(|s| s.doc.animation.as_deref().map(|a| (a.duration, a.looping))).unwrap_or((5.0, false));
    let now = crate::now_ms();
    // with sound the audio is the clock (the sample heard); after it, the wall clock from the last place heard
    let t = match crate::timeline_sound::position(app, now) {
        Some(heard) => {
            app.timeline.playing = Some((now, heard));
            heard
        }
        None => from + (now - since) / 1000.0,
    };
    if t >= duration && !looping {
        app.timeline.t = duration;
        app.timeline.playing = None;
        crate::timeline_sound::stop(app);
    } else {
        let wrapped = if looping { t.rem_euclid(duration.max(1e-3)) } else { t };
        if wrapped + 1e-6 < t {
            // looped round: the sound starts over with the picture
            app.timeline.playing = Some((now, wrapped));
            crate::timeline_sound::stop(app);
            crate::timeline_sound::start(app, wrapped);
        }
        app.timeline.t = wrapped;
        ctx.request_repaint();
    }
}

/// Show and edit the document at the playhead (when the Timeline is open and paused, and it has keys or Record is
/// on).
pub fn pose(app: &mut SplinxApp) {
    let tl = &app.timeline;
    if tl.posed.is_some() || !tl.open || tl.playing.is_some() {
        return;
    }
    let (record, t) = (tl.record, tl.t);
    let Some(st) = app.session.active_mut() else { return };
    if st.interaction.is_some() {
        return;
    }
    let base = st.doc.clone();
    let anim = base.animation.as_deref().cloned().unwrap_or_default();
    if anim.tracks.is_empty() && !record {
        return;
    }
    // paused: the playhead's own time (the end of a looping timeline is its end, not its start again)
    let t = t.clamp(0.0, anim.duration);
    let mut posed = anim.frame(&base, t);
    posed.animation = base.animation.clone();
    let posed = Arc::new(posed);
    st.doc = posed.clone();
    st.revision += 1;
    app.timeline.posed = Some(Posed { uid: st.uid, base, posed, t, undo: st.history.undo.len() });
}

/// Put the rest pose back (each frame starts with it): an edit made while posed becomes keys (Record) or reaches the
/// rest pose, its undo step restoring the rest pose.
pub fn unpose(app: &mut SplinxApp) {
    let record = app.timeline.record;
    let Some(p) = app.timeline.posed.take() else { return };
    let Some(st) = app.session.active_mut().filter(|st| st.uid == p.uid) else { return };
    if st.interaction.is_some() {
        // mid-drag: stays posed until the drag ends
        app.timeline.posed = Some(p);
        return;
    }
    let edited = st.history.undo.len() > p.undo && !Arc::ptr_eq(&st.doc, &p.posed);
    if !edited {
        st.doc = p.base;
        st.revision += 1;
        return;
    }
    let after = st.doc.clone();
    let mut out: Document = (*after).clone();
    // a command that edited the animation itself while posed (a key set by a script or the agent): its animation
    let animated = after.animation != p.posed.animation;
    let mut anim = if animated { &after } else { &p.base }.animation.as_deref().cloned().unwrap_or_default();
    let mut ids: Vec<NodeId> = anim.nodes();
    // the objects the edit changed (or made): compare with the posed copy
    after.walk(|n| {
        if p.posed.node(n.id).is_none_or(|was| was != n) && !ids.contains(&n.id) && p.base.node(n.id).is_some() && !n.is_layer() {
            ids.push(n.id);
        }
    });
    let mut keys = 0;
    for id in ids {
        let (Some(rest), Some(now), Some(was)) = (p.base.node(id), after.node(id), p.posed.node(id)) else { continue };
        let changed = now != was;
        let restored = if !changed {
            rest.clone()
        } else if record && anim.track(id, &Prop::Path).is_some() {
            // a shape-keyed object: whatever the edit did to its outline becomes a shape key
            keys += anim.record_shape(&p.base, &after, id, p.t);
            rest.clone()
        } else if record {
            keys += anim.record(&p.posed, &after, id, p.t);
            rest.clone()
        } else {
            // the edit reaches the rest pose: its move, turn and scale applied to the rest pose (so the object is where
            // it was left at the playhead), else (a reshape) through the inverse of its transform there; what has keys
            // keeps its rest value
            let mut r = rest_edit(&anim, &p.base, &p.posed, &after, id, p.t).unwrap_or_else(|| {
                let mut r = now.clone();
                let a = anim.transform_at(&p.base, id, p.t);
                if a != splinx_geom::Affine::IDENTITY {
                    r.transform(a.inverse(), true);
                }
                r
            });
            let has = |prop: Prop| anim.track(id, &prop).is_some();
            if has(Prop::Path) || has(Prop::MaskPath) {
                // a keyed outline keeps its rest shape (as keyed values do): reshape with Record on to key it
                r.kind = rest.kind.clone();
                r.mask = rest.mask.clone();
            }
            if has(Prop::Opacity) {
                r.opacity = rest.opacity;
            }
            if has(Prop::Fill)
                && let (Some(f), Some(rf)) = (r.appearance.fill_mut(), rest.appearance.fill())
            {
                f.paint = rf.paint.clone();
            }
            if (has(Prop::Stroke) || has(Prop::StrokeWidth))
                && let (Some(sk), Some(rs)) = (r.appearance.stroke_mut(), rest.appearance.stroke())
            {
                if has(Prop::Stroke) {
                    sk.paint = rs.paint.clone();
                }
                if has(Prop::StrokeWidth) {
                    sk.width = rs.width;
                }
            }
            r
        };
        if let Some(n) = out.node_mut(id) {
            *n = restored;
        }
    }
    if record && keys > 0 {
        anim.duration = anim.duration.max(p.t);
    }
    out.animation = if animated && keys == 0 {
        after.animation.clone()
    } else {
        (!anim.tracks.is_empty() || record).then(|| Box::new(anim)).filter(|a| !a.tracks.is_empty()).or(p.base.animation.clone())
    };
    if let Some(last) = st.history.undo.last_mut() {
        // undoing it goes back to the rest pose, not the posed copy
        last.doc = p.base.clone();
        if record && keys > 0 {
            last.label = "Record Keyframes".into();
        }
    }
    st.doc = Arc::new(out);
    st.revision += 1;
}

/// `id`'s rest pose with the move, turn and scale the posed edit (`before` → `after`) made, if that reproduces the
/// edit at `t` (a move, turn or scale, not a reshape).
fn rest_edit(anim: &Animation, rest: &Document, before: &Document, after: &Document, id: NodeId, t: f64) -> Option<splinx_doc::Node> {
    use splinx_geom::Affine;
    let (ob, oa) = (before.oriented_bounds(&[id], false)?, after.oriented_bounds(&[id], false)?);
    let (r0, b, a) = (rest.node(id)?, before.node(id)?, after.node(id)?);
    let turn = splinx_geom::normalize_deg(a.bbox_angle - b.bbox_angle);
    let ratio = |n: f64, o: f64| if o.abs() > 1e-9 { n / o } else { 1.0 };
    let (rx, ry) = (ratio(oa.rect.width(), ob.rect.width()), ratio(oa.rect.height(), ob.rect.height()));
    let moved = (oa.to_doc() * oa.rect.center()) - (ob.to_doc() * ob.rect.center());
    let c = r0.geometric_bounds()?.center().to_vec2();
    let axes = Affine::rotate(-r0.bbox_angle.to_radians());
    let edit = Affine::translate(moved)
        * Affine::translate(c)
        * Affine::rotate(-turn.to_radians())
        * axes
        * Affine::scale_non_uniform(rx, ry)
        * axes.inverse()
        * Affine::translate(-c);
    let mut r = r0.clone();
    r.transform(edit, true);
    // check: posed at t, it is where the edit left it
    let mut probe = rest.clone();
    *probe.node_mut(id)? = r.clone();
    let mut shown = r.clone();
    let at = anim.transform_at(&probe, id, t);
    if at != Affine::IDENTITY {
        shown.transform(at, true);
    }
    let (got, want) = (shown.geometric_bounds()?, a.geometric_bounds()?);
    let close = |p: f64, q: f64| (p - q).abs() < 1e-3 * (1.0 + q.abs());
    (close(got.x0, want.x0) && close(got.y0, want.y0) && close(got.x1, want.x1) && close(got.y1, want.y1)).then_some(r)
}

/// The commands Record turns into keys: those that move, turn, scale, fade or recolour objects or change their effects.
const RECORDED: &[&str] = &["object.", "paint.", "transparency.", "stroke.", "effect.setParams", "appearance.", "align."];

/// Does command `id`, run now, set keys (Record on, the Timeline open and paused, not already posed)?
pub fn records(app: &SplinxApp, id: &str) -> bool {
    let tl = &app.timeline;
    tl.record && tl.open && tl.playing.is_none() && tl.posed.is_none() && RECORDED.iter().any(|p| id.starts_with(p))
}

fn play(app: &mut SplinxApp, on: bool) {
    unpose(app);
    let duration = app.session.active().and_then(|s| s.doc.animation.as_deref().map(|a| a.duration)).unwrap_or(5.0);
    if on {
        // from the start again when at the end
        if app.timeline.t >= duration - 1e-6 {
            app.timeline.t = 0.0;
        }
        app.timeline.open = true;
        app.timeline.playing = Some((crate::now_ms(), app.timeline.t));
        crate::timeline_sound::start(app, app.timeline.t);
    } else {
        app.timeline.playing = None;
        crate::timeline_sound::stop(app);
    }
}

fn seek(app: &mut SplinxApp, t: f64) {
    unpose(app);
    app.timeline.t = t.max(0.0);
    if app.timeline.playing.is_some() {
        app.timeline.playing = Some((crate::now_ms(), app.timeline.t));
    }
    crate::timeline_sound::seek(app, app.timeline.t, false);
}

/// The playhead dragged along the ruler: the frame there, and a snippet of the sound there while paused.
fn scrub(app: &mut SplinxApp, t: f64) {
    seek(app, t);
    if app.timeline.playing.is_none() {
        crate::timeline_sound::seek(app, app.timeline.t, true);
    }
}

/// The `timeline.*` commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let flag = |cur: bool| p.get("on").and_then(Value::as_bool).unwrap_or(!cur);
    Some(match id {
        "timeline.show" => {
            app.timeline.open = flag(app.timeline.open);
            if !app.timeline.open {
                unpose(app);
                app.timeline.playing = None;
                crate::timeline_sound::stop(app);
            }
            Ok(json!(app.timeline.open))
        }
        "timeline.seek" => match p.get("t").and_then(Value::as_f64) {
            Some(t) if t.is_finite() => {
                app.timeline.open = true;
                seek(app, t);
                Ok(json!(app.timeline.t))
            }
            _ => Err("t must be a time in seconds".into()),
        },
        "timeline.play" => {
            let on = flag(app.timeline.playing.is_some());
            play(app, on);
            Ok(json!(on))
        }
        "timeline.record" => {
            app.timeline.record = flag(app.timeline.record);
            if app.timeline.record {
                app.timeline.open = true;
            }
            Ok(json!(app.timeline.record))
        }
        "timeline.status" => {
            let sound: Vec<&str> = crate::timeline_sound::lanes(app).iter().map(|tr| tr.id()).collect();
            Ok(json!({
                "open": app.timeline.open,
                "t": app.timeline.t,
                "playing": app.timeline.playing.is_some(),
                "record": app.timeline.record,
                "sound": sound,
                "audioClock": app.narration.audio.keyframes && app.narration.audio.driving,
            }))
        }
        _ => return None,
    })
}

/// The built-in sounds a marker's menu offers: (id, label).
const SOUNDS: &[(&str, &str)] =
    &[("whoosh", "Whoosh"), ("impact", "Soft Impact"), ("chime", "Chime"), ("riser", "Riser"), ("click", "Click"), ("tick", "Tick")];

/// The properties + Key offers: (name, label).
const PROPS: &[(&str, &str)] = &[
    ("x", "Position X"),
    ("y", "Position Y"),
    ("rotation", "Rotation"),
    ("scale", "Scale"),
    ("opacity", "Opacity"),
    ("fill", "Fill colour"),
    ("stroke", "Stroke colour"),
    ("strokeWidth", "Stroke width"),
    ("z", "Depth (z)"),
];

/// A property's label in the rows.
fn label(p: &Prop) -> String {
    match p {
        Prop::Effect { effect, param } => {
            format!("{} {}", effect.rsplit('.').next().unwrap_or(effect), param.trim_start_matches('/').replace('/', "."))
        }
        Prop::Repeat { param } => format!("Repeat {param}"),
        Prop::Along => "Along path (%)".into(),
        Prop::Path => tl!("Shape").to_string(),
        Prop::MaskPath => tl!("Mask shape").to_string(),
        Prop::Text => tl!("Text").to_string(),
        Prop::DashOffset => tl!("Dash offset").to_string(),
        Prop::Dash { index } => format!("{} {}", if index % 2 == 0 { tl!("Dash") } else { tl!("Gap") }, index / 2 + 1),
        Prop::GradientAngle => tl!("Gradient angle").to_string(),
        Prop::GradientStop { index } => format!("{} {} {}", tl!("Gradient stop"), index + 1, tl!("position")),
        Prop::GradientColor { index } => format!("{} {} {}", tl!("Gradient stop"), index + 1, tl!("colour")),
        Prop::EffectColor { effect, param } => format!("{} {}", effect.rsplit('.').next().unwrap_or(effect), param.trim_start_matches('/')),
        Prop::PathStart => tl!("Start on path").to_string(),
        other => PROPS.iter().find(|(n, _)| *n == other.name()).map_or(other.name(), |(_, l)| (*l).to_string()),
    }
}

/// What the Timeline says when it has no rows: how to start, or, when all the motion is inside clips, where it is.
fn empty_hint(doc: &Document) -> String {
    if doc.clips.is_empty() {
        return tl!("No keyframes yet: select an object, move the playhead, and press + Key").to_string();
    }
    let names: Vec<&str> = doc.clips.iter().map(|c| c.symbol.as_str()).collect();
    format!(
        "{} {}. {}",
        tl!("The motion is inside clips:"),
        names.join(", "),
        tl!("Each instance plays its clip on its own clock (Object › Clip Clock…); + Key adds motion outside them")
    )
}

/// Can every selected object take a shape key (a path, compound path or clip group), and a mask-shape key (an
/// opacity mask with a path)?
fn shape_props(doc: &Document, ids: &[NodeId]) -> (bool, bool) {
    use splinx_doc::shapekeys::{mask_shape_of, shape_of};
    let nodes: Vec<&splinx_doc::Node> = ids.iter().filter_map(|id| doc.node(*id)).collect();
    if nodes.is_empty() {
        return (false, false);
    }
    let outline = nodes.iter().all(|n| match &n.kind {
        splinx_doc::NodeKind::Group { children, clip: true } => children.first().is_some_and(|c| shape_of(c).is_some()),
        _ => shape_of(n).is_some(),
    });
    (outline, nodes.iter().all(|n| mask_shape_of(n).is_some()))
}

/// The numbers of the selected objects' live effects and repeats a key can animate: (property name, label).
fn effect_props(doc: &Document, ids: &[NodeId]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    // a text object's text, as hold keys
    if ids.iter().any(|id| doc.node(*id).is_some_and(|n| matches!(n.kind, splinx_doc::NodeKind::Text(_)))) {
        out.push(("text".into(), "Text".into()));
    }
    // how far along its path an object that follows one is
    if ids.iter().any(|id| doc.animation.as_deref().is_some_and(|a| a.follow(*id).is_some())) {
        out.push(("along".into(), "Along path (%)".into()));
    }
    for id in ids {
        let Some(n) = doc.node(*id) else { continue };
        let mut add = |name: String, lab: String| {
            if !out.iter().any(|(n2, _)| *n2 == name) {
                out.push((name, lab));
            }
        };
        // a dashed stroke's offset and lengths
        if let Some(d) = n.appearance.stroke().and_then(|s| s.dash.as_ref()) {
            add("dashOffset".into(), tl!("Dash offset").to_string());
            for i in 0..d.pattern.len() {
                add(format!("dash:{i}"), format!("{} {}", if i % 2 == 0 { tl!("Dash") } else { tl!("Gap") }, i / 2 + 1));
            }
        }
        // a gradient fill's direction and stops
        if let Some(splinx_color::Paint::Gradient(g)) = n.appearance.fill().map(|f| &f.paint) {
            add("gradientAngle".into(), tl!("Gradient angle").to_string());
            for i in 0..g.gradient.stops.len() {
                add(format!("gradientStop:{i}"), format!("{} {} {}", tl!("Gradient stop"), i + 1, tl!("position")));
                add(format!("gradientColor:{i}"), format!("{} {} {}", tl!("Gradient stop"), i + 1, tl!("colour")));
            }
        }
        // where type on a path, or objects on a path, start
        let on_path = matches!(&n.kind, splinx_doc::NodeKind::Text(t) if matches!(t.kind, splinx_doc::text::TextKind::OnPath { .. }));
        if on_path || n.on_path.is_some() {
            add("pathStart".into(), tl!("Start on path").to_string());
        }
        // an effect's colours
        for e in n.appearance.effects.iter().filter(|e| e.visible) {
            if let Some(o) = e.params.as_object() {
                for (k, v) in o {
                    if v.as_str().is_some_and(|c| c.starts_with('#') && c.len() == 7) {
                        add(format!("effectColor:{}:/{k}", e.id), format!("{} › {k}", e.id.rsplit('.').next().unwrap_or(&e.id)));
                    }
                }
            }
        }
        if let splinx_doc::NodeKind::Repeat(spec) = &n.kind {
            for name in spec.kind.params().iter().copied().chain(["startOpacity", "endOpacity"]) {
                let prop = format!("repeat:{name}");
                if !out.iter().any(|(n, _)| *n == prop) {
                    out.push((prop, format!("Repeat › {name}")));
                }
            }
        }
        for e in n.appearance.effects.iter().filter(|e| e.visible) {
            let mut push = |path: &str| {
                let name = format!("effect:{}:{path}", e.id);
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, format!("{} › {}", e.id.rsplit('.').next().unwrap_or(&e.id), path.trim_start_matches('/').replace('/', "."))));
                }
            };
            if let Some(o) = e.params.as_object() {
                for (k, v) in o {
                    if v.is_number() {
                        push(&format!("/{k}"));
                    } else if let Some(inner) = v.as_object() {
                        for (k2, v2) in inner {
                            if v2.is_number() {
                                push(&format!("/{k}/{k2}"));
                            }
                        }
                    }
                }
            }
            // a 3D object's turn, and a fog's drift, even when not set yet
            if e.id.starts_with("threeD.") {
                for p in ["/rotateX", "/rotateY", "/rotateZ", "/spin"] {
                    push(p);
                }
                if e.params.get("fog").is_some_and(Value::is_object) {
                    push("/fog/smokeTime");
                }
            }
        }
    }
    out.truncate(24);
    out
}

/// The strip under the canvas, when it is open.
pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    if !app.timeline.open {
        return;
    }
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let anim: Animation = doc.animation.as_deref().cloned().unwrap_or_default();
    let selected: Vec<NodeId> = st.selection.objects.to_vec();
    // the rows: the selected objects (animated or about to be), else every animated one
    let animated = anim.nodes();
    let shown: Vec<NodeId> = if selected.is_empty() { animated } else { selected.clone() };
    let mut rows: Vec<(NodeId, Option<Prop>)> = vec![];
    for n in &shown {
        rows.push((*n, None));
        for tr in anim.tracks.iter().filter(|tr| tr.node == *n) {
            rows.push((*n, Some(tr.prop.clone())));
        }
    }
    let extra = rows.len().saturating_sub(MAX_ROWS);
    rows.truncate(MAX_ROWS);
    let t = Tokens::get(ui.ctx());
    let sound = crate::timeline_sound::lanes(app).len() as f32 * crate::timeline_sound::LANE;
    let more = if extra > 0 { 16.0 } else { 0.0 };
    let mut height = 34.0 + RULER + ROW * rows.len().max(1) as f32 + more + sound + 8.0;
    if app.timeline.graph.on {
        height = height.max(230.0);
    }
    egui::Panel::bottom("timeline").exact_size(height).frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border))).show(ui, |ui| {
        header(app, ui, &anim, &doc, &selected);
        if app.timeline.graph.on {
            let rest = rest_doc(app).unwrap_or_else(|| doc.clone());
            crate::graph_editor::show(app, ui, &anim, &rest, &rows, LABELS);
        } else {
            body(app, ui, &anim, &doc, &rows, extra);
        }
    });
    expression_window(app, ui.ctx(), height);
    rename_window(app, ui.ctx());
}

/// Rename Marker…: the marker's new name, applied as one step (expressions that named it keep the old name).
fn rename_window(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some((old, mut new)) = app.timeline.marker_rename.take() else { return };
    let (mut open, mut done) = (true, false);
    egui::Window::new(tl!("Rename Marker")).id(egui::Id::new("timeline-marker-rename")).collapsible(false).resizable(false).open(&mut open).show(
        ctx,
        |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut new).id_salt("timeline-marker-name").desired_width(220.0));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if (ui.button(tl!("OK")).clicked() || enter) && !new.trim().is_empty() {
                    // the rest pose has the animation (the document on show may be posed at the playhead)
                    let at = rest_doc(app).and_then(|d| d.animation.as_deref().and_then(|a| a.marker(&old, 1).map(|m| (m.t, m.duration))));
                    if let Some((t, d)) = at
                        && new.trim() != old
                    {
                        let cmds = json!([
                            {"command": "anim.marker.remove", "params": {"name": old}},
                            {"command": "anim.marker.set", "params": {"name": new.trim(), "t": t, "duration": d}},
                        ]);
                        crate::menus::invoke(app, "command.batch", json!({"commands": cmds}));
                    }
                    done = true;
                }
                if ui.button(tl!("Cancel")).clicked() {
                    done = true;
                }
            });
        },
    );
    if open && !done {
        app.timeline.marker_rename = Some((old, new));
    }
}

/// Open the expression editor for `ids`' `prop`, with the expression the first of them has (else `value`).
fn open_expression(app: &mut SplinxApp, anim: &Animation, ids: Vec<NodeId>, prop: Prop) {
    let text = ids.first().and_then(|n| anim.track(*n, &prop)).and_then(|tr| tr.expr.clone()).unwrap_or_else(|| "value".into());
    app.timeline.expr_edit = Some(ExprEdit { ids, prop, text, error: None, focus: true });
}

/// The expression editor: the formula, checked as it is typed, and Apply, Remove and Cancel.
fn expression_window(app: &mut SplinxApp, ctx: &egui::Context, strip: f32) {
    let Some(mut ed) = app.timeline.expr_edit.take() else { return };
    let t = Tokens::get(ctx);
    let (mut open, mut done) = (true, false);
    let has = rest_doc(app)
        .and_then(|d| d.animation.as_deref().and_then(|a| ed.ids.first().and_then(|n| a.track(*n, &ed.prop))).map(|tr| tr.expr.is_some()))
        .unwrap_or(false);
    egui::Window::new(tl!("Expression"))
        .id(egui::Id::new("timeline-expression"))
        .collapsible(false)
        .default_width(440.0)
        // just above the strip, at the left of the canvas: the art and the property's row stay in view
        .pivot(Align2::LEFT_BOTTOM)
        .default_pos(pos2(ctx.content_rect().left() + 64.0, ctx.content_rect().bottom() - strip - 12.0))
        .open(&mut open)
        .show(ctx, |ui| {
            let whom = match ed.ids.as_slice() {
                [one] => format!("{} · {}", label(&ed.prop), app.session.active().and_then(|st| st.doc.node(*one)).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", one.0))),
                many => format!("{} · {} objects", label(&ed.prop), many.len()),
            };
            ui.label(egui::RichText::new(whom).color(t.text_strong));
            let mut out = egui::TextEdit::multiline(&mut ed.text)
                .id_salt("timeline-expression-text")
                .code_editor()
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .show(ui);
            if std::mem::take(&mut ed.focus) {
                out.response.request_focus();
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(ed.text.chars().count()));
                out.state.cursor.set_char_range(Some(all));
                out.state.store(ui.ctx(), out.response.id);
            }
            match splinx_doc::expr::Program::compile(&ed.text) {
                Ok(p) => {
                    let reads: Vec<String> = p.refs.iter().map(|r| r.node.map_or(r.prop.clone(), |n| format!("{} of {n}", r.prop))).collect();
                    let note = if reads.is_empty() { tl!("✓ valid").to_string() } else { format!("✓ {} {}", tl!("valid; reads"), reads.join(", ")) };
                    ui.label(egui::RichText::new(note).size(11.0).color(t.text_dim));
                }
                Err(e) => {
                    ui.label(egui::RichText::new(e.describe(&ed.text)).size(11.0).color(t.error));
                }
            }
            if let Some(e) = &ed.error {
                ui.label(egui::RichText::new(e).size(11.0).color(t.error));
            }
            ui.label(
                egui::RichText::new(tl!(
                    "t, value (the keyed value), frame, fps, duration · sin, cos, linear(t, t0, t1, a, b), ease(…), wiggle(freq, amp), noise(x), random(seed), loop('cycle'), valueAt(t), prop(id, 'x')"
                ))
                .size(10.5)
                .color(t.text_dim),
            );
            ui.horizontal(|ui| {
                let ids: Vec<u64> = ed.ids.iter().map(|n| n.0).collect();
                if ui.button(tl!("Apply")).clicked() {
                    match app.run("anim.setExpression", json!({"ids": ids, "prop": ed.prop.name(), "expr": ed.text})) {
                        Ok(_) => done = true,
                        Err(e) => ed.error = Some(e),
                    }
                }
                if has && ui.button(tl!("Remove Expression")).clicked() {
                    let _ = app.run("anim.setExpression", json!({"ids": ids, "prop": ed.prop.name(), "expr": null}));
                    done = true;
                }
                if ui.button(tl!("Cancel")).clicked() {
                    done = true;
                }
            });
        });
    if open && !done {
        app.timeline.expr_edit = Some(ed);
    }
}

fn header(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, doc: &Document, selected: &[NodeId]) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.set_height(32.0);
        if ui.button("⏮").on_hover_text(tl!("Back to the start")).clicked() {
            seek(app, 0.0);
        }
        let playing = app.timeline.playing();
        if ui.button(if playing { "⏸" } else { "▶" }).on_hover_text(if playing { tl!("Pause") } else { tl!("Play") }).clicked() {
            play(app, !playing);
        }
        // Record: edits on the canvas at the playhead set keys
        let rec = app.timeline.record;
        let label =
            egui::RichText::new(if rec { "● Record" } else { "○ Record" }).color(if rec { Color32::from_rgb(232, 70, 60) } else { t.text_dim });
        if ui
            .add(egui::Button::new(label).selected(rec))
            .on_hover_text(tl!("Record: moving, turning, scaling, fading or recolouring an object sets keys at the playhead"))
            .clicked()
        {
            app.timeline.record = !rec;
        }
        let now = anim.time(app.timeline.t);
        ui.label(egui::RichText::new(format!("{:>5.2} / {:.2} s", now, anim.duration)).monospace().size(12.0).color(t.text_strong));
        ui.separator();
        let mut looping = anim.looping;
        if crate::widgets::check(ui, tl!("Loop"), looping, true) {
            looping = !looping;
            crate::menus::invoke(app, "anim.settings", json!({"loop": looping}));
        }
        ui.label(egui::RichText::new(tl!("Length")).color(t.text_dim));
        let mut d = anim.duration;
        if ui.add(egui::DragValue::new(&mut d).range(0.1..=600.0).speed(0.1).suffix(" s").max_decimals(2)).changed() {
            crate::menus::invoke(app, "anim.settings", json!({"duration": d}));
        }
        let mut fps = anim.fps;
        if ui.add(egui::DragValue::new(&mut fps).range(1.0..=120.0).speed(1.0).suffix(" fps").max_decimals(0)).changed() {
            crate::menus::invoke(app, "anim.settings", json!({"fps": fps}));
        }
        ui.separator();
        // + Key: a key at the playhead on the selected objects, with the value each has there now
        let enabled = !selected.is_empty();
        let resp =
            ui.add_enabled(enabled, egui::Button::new(tl!("+ Key ▾"))).on_hover_text(tl!("Set a keyframe at the playhead on the selected objects"));
        egui::Popup::menu(&resp).show(|ui| {
            for (name, lab) in PROPS {
                if ui.button(tl!(lab)).clicked() {
                    crate::menus::invoke(app, "anim.setKey", json!({"prop": name, "t": now}));
                    ui.close();
                }
            }
            // a path among the selection: the others travel along it (which one: the engine's rule)
            let key = app.session.active().and_then(|st| st.selection.key);
            if let Some(path) = splinx_engine::cmd::animation::follow_route(doc, selected, key) {
                ui.separator();
                for (lab, orient) in [("Follow the selected path", false), ("Follow it, turning with it", true)] {
                    if ui
                        .button(tl!(lab))
                        .on_hover_text(tl!(
                            "The other selected objects travel along the path from the playhead to the end, and stay on it when it changes"
                        ))
                        .clicked()
                    {
                        let others: Vec<u64> = selected.iter().filter(|i| **i != path).map(|i| i.0).collect();
                        crate::menus::invoke(app, "anim.followPath", json!({"ids": others, "path": path.0, "from": now, "orient": orient}));
                        ui.close();
                    }
                }
            }
            let fx = effect_props(doc, selected);
            if !fx.is_empty() {
                ui.separator();
                for (name, lab) in fx {
                    if ui.button(&lab).clicked() {
                        crate::menus::invoke(app, "anim.setKey", json!({"prop": name, "t": now}));
                        ui.close();
                    }
                }
            }
            // shape keys: the outline of a path, compound path or clip group, or of an opacity mask's path
            let (outline, mask) = shape_props(doc, selected);
            if outline || mask {
                ui.separator();
            }
            if outline
                && ui
                    .button(tl!("Shape"))
                    .on_hover_text(tl!("Key the outline as it is now: between two shape keys it morphs from one to the other"))
                    .clicked()
            {
                crate::menus::invoke(app, "anim.setKey", json!({"prop": "path", "t": now}));
                ui.close();
            }
            if mask && ui.button(tl!("Mask shape")).on_hover_text(tl!("Key the outline of the opacity mask's path")).clicked() {
                crate::menus::invoke(app, "anim.setKey", json!({"prop": "maskPath", "t": now}));
                ui.close();
            }
        });
        // Expression: a formula for a property of the selected objects
        let resp = ui
            .add_enabled(enabled, egui::Button::new(tl!("Expression ▾")))
            .on_hover_text(tl!("Give a property of the selected objects an expression: a formula for its value at each moment"));
        egui::Popup::menu(&resp).show(|ui| {
            for (name, lab) in PROPS.iter().filter(|(n, _)| !matches!(*n, "fill" | "stroke")) {
                if ui.button(tl!(lab)).clicked()
                    && let Some(p) = Prop::parse(name)
                {
                    open_expression(app, anim, selected.to_vec(), p);
                    ui.close();
                }
            }
            // text takes keys only
            let fx: Vec<(String, String)> = effect_props(doc, selected).into_iter().filter(|(n, _)| n != "text").collect();
            if !fx.is_empty() {
                ui.separator();
                for (name, lab) in fx {
                    if ui.button(&lab).clicked()
                        && let Some(p) = Prop::parse(&name)
                    {
                        open_expression(app, anim, selected.to_vec(), p);
                        ui.close();
                    }
                }
            }
        });
        // Parent: the selected objects follow another object's animation, or a new null object at their centre
        let resp = ui
            .add_enabled(enabled, egui::Button::new(tl!("Parent ▾")))
            .on_hover_text(tl!("The selected objects follow another object: they move, turn and scale with its animation"));
        egui::Popup::menu(&resp).show(|ui| {
            if ui
                .button(tl!("New Null Object"))
                .on_hover_text(tl!("An invisible point at their centre for them to follow: turn it to swing them about it"))
                .clicked()
            {
                crate::menus::invoke(app, "anim.null", json!({"parentSelection": true}));
                ui.close();
            }
            // named objects not selected, nulls first
            let mut named: Vec<(NodeId, String, bool)> = vec![];
            doc.walk(|n| {
                if let Some(name) = n.name.as_deref()
                    && !selected.contains(&n.id)
                    && !matches!(n.kind, splinx_doc::NodeKind::Layer { .. })
                {
                    let null = matches!(n.kind, splinx_doc::NodeKind::Path { guide: true, .. });
                    named.push((n.id, name.to_string(), null));
                }
            });
            named.sort_by_key(|x| !x.2);
            named.truncate(16);
            if !named.is_empty() {
                ui.separator();
            }
            for (id, name, _) in named {
                if ui.button(&name).clicked() {
                    crate::menus::invoke(app, "anim.parent", json!({"parent": id.0}));
                    ui.close();
                }
            }
            if selected.iter().any(|n| anim.parent(*n).is_some()) {
                ui.separator();
                if ui.button(tl!("No Parent")).clicked() {
                    crate::menus::invoke(app, "anim.parent", json!({"parent": null}));
                    ui.close();
                }
            }
        });
        // Markers: named moments for expressions to read (marker, since), by hand or from the narration's words
        let resp = ui.button(tl!("Markers ▾")).on_hover_text(tl!("Named moments that expressions read with marker(\"name\") and since(\"name\")"));
        let narrated = doc.narration.as_ref().is_some_and(|n| !n.lines.is_empty());
        let words = anim.markers.iter().any(|m| m.word);
        egui::Popup::menu(&resp).show(|ui| {
            if ui.button(tl!("Add Marker at Playhead")).clicked() {
                let n = (1..).find(|k| anim.marker(&format!("Marker {k}"), 1).is_none()).unwrap_or(1);
                crate::menus::invoke(app, "anim.marker.set", json!({"name": format!("Marker {n}"), "t": now}));
                ui.close();
            }
            if ui
                .add_enabled(narrated, egui::Button::new(tl!("Markers from Narration")))
                .on_hover_text(tl!("A marker on every spoken word: since('agent') starts a motion as the word is said"))
                .clicked()
            {
                crate::menus::invoke(app, "anim.marker.fromNarration", json!({}));
                ui.close();
            }
            if ui.add_enabled(words, egui::Button::new(tl!("Remove Word Markers"))).clicked() {
                crate::menus::invoke(app, "anim.marker.remove", json!({"words": true}));
                ui.close();
            }
        });
        if !enabled {
            ui.label(egui::RichText::new(tl!("Select an object to key it")).size(11.0).color(t.text_dim));
        }
        // the selected key's ease: a curve to shape
        if let Some((node, prop, kt)) = app.timeline.selected.clone()
            && let Some(key) = anim.track(node, &prop).and_then(|tr| tr.keys.iter().find(|k| (k.t - kt).abs() < 1e-4))
        {
            let ease = key.ease;
            let resp = ui.button(tl!("Ease ▾")).on_hover_text(tl!("How the value moves on from the selected keyframe"));
            egui::Popup::menu(&resp)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| ease_editor(app, ui, node, &prop, kt, ease));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            let close = ui.small_button("✕").on_hover_text(tl!("Close the Timeline"));
            if !anim.tracks.is_empty() {
                let label = if app.timeline.graph.on { tl!("Keys") } else { tl!("Graph") };
                if ui
                    .button(label)
                    .on_hover_text(tl!("Show the selected property's value over time as a curve, its keys and ease handles to drag"))
                    .clicked()
                {
                    app.timeline.graph.on = !app.timeline.graph.on;
                }
            }
            if !anim.tracks.is_empty()
                && ui
                    .button(tl!("Export…"))
                    .on_hover_text(tl!("The animation as an MP4, GIF or WebP (and in the Timeline of Script playback)"))
                    .clicked()
            {
                crate::menus::invoke(app, "ui.renderVideoDialog", json!({}));
            }
            if close.clicked() {
                unpose(app);
                app.timeline.open = false;
                app.timeline.playing = None;
            }
        });
    });
}

fn body(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, doc: &Document, rows: &[(NodeId, Option<Prop>)], extra: usize) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    let area = Rect::from_min_max(pos2(full.left() + LABELS, full.top()), pos2(full.right() - 14.0, full.bottom() - 4.0));
    let duration = anim.duration.max(1e-3);
    let x_of = |s: f64| area.left() + (s / duration).clamp(0.0, 1.0) as f32 * area.width();
    let t_of = |x: f32| ((x - area.left()) / area.width().max(1.0)).clamp(0.0, 1.0) as f64 * duration;
    let painter = ui.painter_at(full);
    // the ruler: whole seconds (or tenths, for a short timeline), scrubbed by click and drag
    let ruler = Rect::from_min_size(pos2(area.left(), area.top()), vec2(area.width(), RULER));
    let rr = ui.interact(ruler, ui.id().with("timeline-ruler"), Sense::click_and_drag());
    if (rr.clicked() || rr.dragged())
        && let Some(p) = rr.interact_pointer_pos()
    {
        if rr.dragged() { scrub(app, t_of(p.x)) } else { seek(app, t_of(p.x)) }
    }
    painter.rect_filled(ruler, CornerRadius::ZERO, t.panel_darker);
    let step = if duration <= 3.0 {
        0.25
    } else if duration <= 12.0 {
        1.0
    } else if duration <= 60.0 {
        5.0
    } else {
        15.0
    };
    let mut s = 0.0;
    while s <= duration + 1e-9 {
        let x = x_of(s);
        painter.line_segment([pos2(x, ruler.bottom() - 6.0), pos2(x, ruler.bottom())], Stroke::new(1.0, t.text_dim));
        painter.text(pos2(x + 3.0, ruler.top() + 2.0), Align2::LEFT_TOP, format!("{s}s"), FontId::proportional(10.0), t.text_dim);
        s += step;
    }
    // the narration's words: faint ticks along the ruler's foot
    for m in anim.markers.iter().filter(|m| m.word) {
        let x = x_of(m.t);
        painter.line_segment([pos2(x, ruler.bottom() - 3.0), pos2(x, ruler.bottom())], Stroke::new(1.0, t.text_dim.gamma_multiply(0.5)));
    }
    // markers: a flag each, clicked to go there, dragged to move, right-clicked to rename or delete
    let mut marker_action: Option<Action> = None;
    for m in anim.markers.iter().filter(|m| !m.word) {
        let dragged = app.timeline.marker_drag.as_ref().filter(|(n, _)| *n == m.name).map(|d| d.1);
        let x = x_of(dragged.unwrap_or(m.t));
        let galley = painter.layout_no_wrap(m.name.clone(), FontId::proportional(10.0), t.text_strong);
        let flag = Rect::from_min_size(pos2(x, ruler.top() + 1.0), vec2(galley.size().x + 8.0, RULER - 6.0));
        let resp = ui.interact(flag.expand(2.0), ui.id().with(("marker", m.name.as_str())), Sense::click_and_drag());
        let label = m.name.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("marker {label}")));
        let fill = if resp.hovered() || dragged.is_some() { t.warning } else { t.warning.gamma_multiply(0.8) };
        // opaque, so the ruler's second labels never show through the name
        painter.rect_filled(flag, CornerRadius::same(2), t.panel_darker);
        painter.rect_filled(flag, CornerRadius::same(2), fill.gamma_multiply(0.25));
        painter.line_segment([pos2(x, ruler.top()), pos2(x, ruler.bottom())], Stroke::new(1.5, fill));
        painter.galley(pos2(x + 4.0, flag.center().y - galley.size().y / 2.0), galley, t.text_strong);
        let name = m.name.clone();
        if resp.clicked() {
            let mt = m.t;
            marker_action = Some(Box::new(move |app: &mut SplinxApp| seek(app, mt)));
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            app.timeline.marker_drag = Some((name.clone(), snap(t_of(p.x), anim.fps)));
        }
        if resp.drag_stopped()
            && let Some((n, to)) = app.timeline.marker_drag.take()
        {
            let d = m.duration;
            marker_action = Some(Box::new(move |app: &mut SplinxApp| {
                crate::menus::invoke(app, "anim.marker.set", json!({"name": n, "t": to, "duration": d}));
            }));
        }
        resp.on_hover_text(format!("{} · {:.2} s", m.name, m.t)).context_menu(|ui| {
            if ui.button(tl!("Rename Marker…")).clicked() {
                app.timeline.marker_rename = Some((name.clone(), name.clone()));
                ui.close();
            }
            if ui.button(tl!("Delete Marker")).clicked() {
                crate::menus::invoke(app, "anim.marker.remove", json!({"name": name}));
                ui.close();
            }
            ui.separator();
            // a sound tied to the marker: it moves when the marker does
            ui.menu_button(tl!("Sound on This Marker"), |ui| {
                for (id, lab) in SOUNDS {
                    if ui.button(tl!(lab)).clicked() {
                        crate::menus::invoke(app, "anim.sound", json!({"sound": id, "at": name}));
                        ui.close();
                    }
                }
            });
        });
    }
    // the rows
    let mut y = ruler.bottom();
    let selected_key = app.timeline.selected.clone();
    let mut action: Option<Action> = None;
    for (i, (node, prop)) in rows.iter().enumerate() {
        let row = Rect::from_min_size(pos2(full.left(), y), vec2(full.width(), ROW));
        if i % 2 == 1 {
            painter.rect_filled(row, CornerRadius::ZERO, t.panel_darker.gamma_multiply(0.5));
        }
        let name = match prop {
            None => doc.node(*node).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", node.0)),
            Some(p) => format!("   {}", label(p)),
        };
        let color = if prop.is_none() { t.text_strong } else { t.text_dim };
        let r = painter.text(pos2(full.left() + 10.0, row.center().y), Align2::LEFT_CENTER, name, FontId::proportional(11.5), color);
        // the object it follows, after its name
        if prop.is_none()
            && let Some(par) = anim.parent(*node)
        {
            let pname = doc.node(par).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", par.0));
            let clip = Rect::from_min_max(pos2(r.right() + 6.0, row.top()), pos2(full.left() + LABELS - 4.0, row.bottom()));
            painter.with_clip_rect(clip).text(
                pos2(clip.left(), row.center().y),
                Align2::LEFT_CENTER,
                format!("↳ {pname}"),
                FontId::proportional(10.5),
                t.text_dim,
            );
        }
        // a number property's label: double-click or right-click for its expression, shown dimmed along its row
        if let Some(p) = prop.as_ref().filter(|p| !p.is_color()) {
            let expr = anim.track(*node, p).and_then(|tr| tr.expr.clone());
            if let Some(e) = &expr {
                let one_line = e.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("; ");
                let text = format!("= {one_line}");
                let galley = painter.layout_no_wrap(text, FontId::monospace(10.5), t.text_dim);
                // after the row's last key, so the text never runs under a diamond
                let after = anim.track(*node, p).and_then(|tr| tr.keys.last()).map_or(area.left() + 6.0, |k| x_of(k.t) + 12.0);
                let clip = Rect::from_min_max(pos2(after, row.top()), pos2(area.right(), row.bottom()));
                painter.with_clip_rect(clip).galley(pos2(clip.left(), row.center().y - galley.size().y / 2.0), galley, t.text_dim);
            }
            let lr = ui.interact(Rect::from_min_size(row.min, vec2(LABELS, ROW)), ui.id().with(("expr-label", node.0, p.name())), Sense::click());
            lr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("track {}", label(p))));
            let (n, p2) = (*node, p.clone());
            if lr.double_clicked() {
                let p3 = p2.clone();
                action = Some(Box::new(move |app: &mut SplinxApp| {
                    let anim = rest_doc(app).and_then(|d| d.animation.as_deref().cloned()).unwrap_or_default();
                    open_expression(app, &anim, vec![n], p3);
                }));
            }
            lr.on_hover_text(tl!("Double-click for this property's expression")).context_menu(|ui| {
                if ui.button(tl!("Expression…")).clicked() {
                    open_expression(app, anim, vec![n], p2.clone());
                    ui.close();
                }
                if expr.is_some() && ui.button(tl!("Remove Expression")).clicked() {
                    crate::menus::invoke(app, "anim.setExpression", json!({"ids": [n.0], "prop": p2.name(), "expr": null}));
                    ui.close();
                }
                if !p2.is_color()
                    && !p2.is_shape()
                    && ui
                        .button(tl!("Bake to Keys"))
                        .on_hover_text(tl!("Sample this property over the timeline and write it as linear keys, as few as stay within 0.25 pt, 0.25° or 0.5 %"))
                        .clicked()
                {
                    crate::menus::invoke(app, "anim.bake", json!({"ids": [n.0], "prop": p2.name()}));
                    ui.close();
                }
            });
        }
        // the keys: the object's row shows all its keys' times, a property's row its own
        let keys: Vec<(Prop, f64)> = match prop {
            Some(p) => anim.track(*node, p).map(|tr| tr.keys.iter().map(|k| (p.clone(), k.t)).collect()).unwrap_or_default(),
            None => {
                let mut ts: Vec<(Prop, f64)> = vec![];
                for tr in anim.tracks.iter().filter(|tr| tr.node == *node) {
                    for k in &tr.keys {
                        if !ts.iter().any(|(_, t0)| (t0 - k.t).abs() < 1e-4) {
                            ts.push((tr.prop.clone(), k.t));
                        }
                    }
                }
                ts
            }
        };
        for (kp, kt) in keys {
            let shown_t = match &app.timeline.dragging {
                Some((n, p, from, to)) if *n == *node && *p == kp && (from - kt).abs() < 1e-4 && prop.is_some() => *to,
                _ => kt,
            };
            let c = pos2(x_of(shown_t), row.center().y);
            let r = if prop.is_none() { 4.0 } else { 5.0 };
            let id = ui.id().with(("key", node.0, kp.name(), (kt * 1e4) as i64, prop.is_none()));
            let resp =
                ui.interact(Rect::from_center_size(c, vec2(12.0, 14.0)), id, if prop.is_some() { Sense::click_and_drag() } else { Sense::click() });
            let is_sel = prop.is_some() && selected_key.as_ref().is_some_and(|(n, p, st)| n == node && *p == kp && (st - kt).abs() < 1e-4);
            let fill = if is_sel {
                t.accent
            } else if resp.hovered() {
                t.text_strong
            } else if prop.is_none() {
                t.text_dim
            } else {
                t.text
            };
            diamond(&painter, c, r, fill);
            if resp.clicked() {
                let (n, kp2) = (*node, kp.clone());
                action = Some(Box::new(move |app: &mut SplinxApp| {
                    app.timeline.selected = Some((n, kp2, kt));
                    seek(app, kt);
                }));
            }
            if prop.is_some() {
                if resp.dragged()
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    app.timeline.dragging = Some((*node, kp.clone(), kt, snap(t_of(p.x), anim.fps)));
                }
                if resp.drag_stopped()
                    && let Some((n, p, from, to)) = app.timeline.dragging.take()
                    && (to - from).abs() > 1e-4
                {
                    action = Some(Box::new(move |app: &mut SplinxApp| {
                        crate::menus::invoke(app, "anim.moveKey", json!({"ids": [n.0], "prop": p.name(), "from": from, "to": to}));
                        app.timeline.selected = Some((n, p, to));
                    }));
                }
                let (n, kp2) = (*node, kp.clone());
                resp.context_menu(|ui| {
                    for (e, lab) in [
                        ("linear", "Linear"),
                        ("smooth", "Smooth"),
                        ("in", "Ease in"),
                        ("out", "Ease out"),
                        ("hold", "Hold"),
                        ("back", "Back"),
                        ("elastic", "Elastic"),
                        ("bounce", "Bounce"),
                        ("spring", "Spring"),
                    ] {
                        if ui.button(tl!(lab)).clicked() {
                            crate::menus::invoke(app, "anim.setEase", json!({"ids": [n.0], "prop": kp2.name(), "t": kt, "ease": e}));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(tl!("Delete Keyframe")).clicked() {
                        crate::menus::invoke(app, "anim.removeKey", json!({"ids": [n.0], "prop": kp2.name(), "t": kt}));
                        ui.close();
                    }
                });
            }
        }
        y += ROW;
    }
    if rows.is_empty() {
        painter.text(
            pos2(area.left() + 8.0, y + ROW / 2.0),
            Align2::LEFT_CENTER,
            empty_hint(doc),
            FontId::proportional(11.5),
            t.text_dim,
        );
    } else if extra > 0 {
        painter.text(
            pos2(full.left() + 10.0, y + 6.0),
            Align2::LEFT_TOP,
            format!("+{extra} more rows (select fewer objects)"),
            FontId::proportional(10.5),
            t.text_dim,
        );
    }
    // the sound: narration, effects and music on the same time axis
    let lanes_top = if rows.is_empty() { y + ROW } else { y } + if extra > 0 { 16.0 } else { 0.0 };
    if let Some(at) = crate::timeline_sound::draw(app, ui, full, area, lanes_top, &x_of, &t_of) {
        action = Some(Box::new(move |app: &mut SplinxApp| seek(app, at)));
    }
    // the playhead, over everything
    let px = x_of(anim.time(app.timeline.t));
    painter.line_segment([pos2(px, ruler.top()), pos2(px, area.bottom())], Stroke::new(1.5, t.accent));
    painter.add(egui::Shape::convex_polygon(
        vec![pos2(px - 5.0, ruler.top()), pos2(px + 5.0, ruler.top()), pos2(px, ruler.top() + 7.0)],
        t.accent,
        Stroke::NONE,
    ));
    // Delete removes the selected key
    if let Some((n, p, kt)) = selected_key.clone()
        && ui.rect_contains_pointer(full)
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
    {
        action = Some(Box::new(move |app: &mut SplinxApp| {
            crate::menus::invoke(app, "anim.removeKey", json!({"ids": [n.0], "prop": p.name(), "t": kt}));
            app.timeline.selected = None;
        }));
    }
    ui.allocate_rect(full, Sense::hover());
    if let Some(f) = action.or(marker_action) {
        f(app);
    }
}

/// What a click or drag in the rows does, run once the rows are drawn.
type Action = Box<dyn FnOnce(&mut SplinxApp)>;

/// The document as drawn (the rest pose), also while posed.
fn rest_doc(app: &SplinxApp) -> Option<Arc<Document>> {
    match &app.timeline.posed {
        Some(p) => Some(p.base.clone()),
        None => app.session.active().map(|s| s.doc.clone()),
    }
}

/// On the canvas: each selected moving object's path through time (dashed), a dot at each of its move keys (drag one
/// to move the object there at that time) and one where it is at the playhead.
pub fn motion_overlay(app: &mut SplinxApp, ui: &mut Ui, painter: &egui::Painter, xf: &crate::canvas::Xf) {
    if !app.timeline.open || app.timeline.playing() {
        return;
    }
    let Some(rest) = rest_doc(app) else { return };
    let Some(anim) = rest.animation.as_deref() else { return };
    let Some(st) = app.session.active() else { return };
    let selected: Vec<NodeId> = st.selection.objects.iter().copied().take(4).collect();
    let t = Tokens::get(ui.ctx());
    let mut commit: Option<(NodeId, f64, splinx_geom::Point)> = None;
    for id in selected {
        let (tx, ty) = (anim.track(id, &Prop::X), anim.track(id, &Prop::Y));
        if tx.is_none() && ty.is_none() {
            continue;
        }
        let Some(c) = rest.node(id).and_then(|n| n.geometric_bounds()).map(|b| b.center()) else { continue };
        // after keys and expressions: an expression's path shows too
        let num = |p: Prop, time: f64| anim.value(&rest, id, &p, time).and_then(|v| v.number()).unwrap_or(0.0);
        let at = |time: f64| splinx_geom::Point::new(c.x + num(Prop::X, time), c.y + num(Prop::Y, time));
        let n = 160;
        let pts: Vec<Pos2> = (0..=n).map(|k| xf.to_screen(at(anim.duration * f64::from(k) / f64::from(n)))).collect();
        painter.add(egui::Shape::dashed_line(&pts, Stroke::new(1.5, t.accent.gamma_multiply(0.85)), 6.0, 4.0));
        // the keys' times (of x or y)
        let mut times: Vec<f64> = tx.into_iter().chain(ty).flat_map(|tr| tr.keys.iter().map(|k| k.t)).collect();
        times.sort_by(f64::total_cmp);
        times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        // where it is at the playhead: a key dot there is left to the object, so a drag from its centre moves the object
        // (recorded as a key with Record on) instead of picking up the key under it
        let now = xf.to_screen(at(anim.time(app.timeline.t)));
        for kt in times {
            let dragged = app.timeline.path_drag.filter(|(n2, t2, _)| *n2 == id && (*t2 - kt).abs() < 1e-4).map(|d| d.2);
            let p = xf.to_screen(dragged.unwrap_or_else(|| at(kt)));
            let sense = if dragged.is_none() && key_dot_yields(p, now) { Sense::hover() } else { Sense::drag() };
            let resp = ui.interact(Rect::from_center_size(p, vec2(14.0, 14.0)), ui.id().with(("motion-key", id.0, (kt * 1e4) as i64)), sense);
            painter.circle(p, if resp.hovered() || resp.dragged() { 6.0 } else { 4.5 }, t.panel, Stroke::new(2.0, t.accent));
            if resp.hovered() {
                painter.text(p + vec2(9.0, -9.0), Align2::LEFT_BOTTOM, format!("{kt:.2} s"), FontId::proportional(10.5), t.text_strong);
            }
            if resp.dragged()
                && let Some(pp) = resp.interact_pointer_pos()
            {
                app.timeline.path_drag = Some((id, kt, xf.to_doc(pp)));
            }
            if resp.drag_stopped()
                && let Some(d) = app.timeline.path_drag.take()
            {
                commit = Some((d.0, d.1, splinx_geom::Point::new(d.2.x - c.x, d.2.y - c.y)));
            }
        }
        // where it is now
        painter.circle_filled(now, 3.5, t.accent);
    }
    if let Some((id, kt, off)) = commit {
        let step = |prop: &str, v: f64| json!({"command": "anim.setKey", "params": {"ids": [id.0], "prop": prop, "t": kt, "value": v}});
        crate::menus::invoke(app, "command.batch", json!({"commands": [step("x", off.x), step("y", off.y)]}));
    }
    anchor_handles(app, ui, painter, xf, &rest);
}

/// The anchor of each selected object that turns or scales (or has an anchor): a ring with a cross where it turns
/// about at the playhead, dragged to put the anchor elsewhere (Set Anchor Point, one undo step; the object stays).
fn anchor_handles(app: &mut SplinxApp, ui: &mut Ui, painter: &egui::Painter, xf: &crate::canvas::Xf, rest: &Document) {
    let Some(anim) = rest.animation.as_deref() else { return };
    let Some(st) = app.session.active() else { return };
    let selected: Vec<NodeId> = st.selection.objects.iter().copied().take(4).collect();
    let t = Tokens::get(ui.ctx());
    let time = anim.time(app.timeline.t);
    let mut commit: Option<(NodeId, splinx_geom::Point)> = None;
    for id in selected {
        let Some(n) = rest.node(id) else { continue };
        let turns = [Prop::Rotation, Prop::Scale, Prop::ScaleX, Prop::ScaleY, Prop::AnchorX, Prop::AnchorY].iter().any(|p| anim.track(id, p).is_some());
        if !turns && n.anchor.is_none() {
            continue;
        }
        let Some(c) = n.geometric_bounds().map(|b| b.center()) else { continue };
        let num = |p: Prop| anim.value(rest, id, &p, time).and_then(|v| v.number()).unwrap_or(0.0);
        let rest_anchor = splinx_geom::Point::new(c.x + num(Prop::AnchorX), c.y + num(Prop::AnchorY));
        // where it is drawn at the playhead: the anchor stays put under its own turn and scale
        let world = anim.world_transform_at(rest, id, time);
        let dragged = app.timeline.anchor_drag.filter(|(d, _)| *d == id).map(|d| d.1);
        let p = xf.to_screen(dragged.unwrap_or(world * rest_anchor));
        let resp = ui.interact(Rect::from_center_size(p, vec2(16.0, 16.0)), ui.id().with(("anchor", id.0)), Sense::drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("anchor {}", id.0)));
        let r = if resp.hovered() || resp.dragged() { 7.0 } else { 5.5 };
        painter.circle(p, r, Color32::TRANSPARENT, Stroke::new(1.6, t.warning));
        for (a, b) in [(vec2(-r - 3.0, 0.0), vec2(r + 3.0, 0.0)), (vec2(0.0, -r - 3.0), vec2(0.0, r + 3.0))] {
            painter.line_segment([p + a, p + b], Stroke::new(1.2, t.warning));
        }
        if resp.hovered() {
            painter.text(p + vec2(10.0, -10.0), Align2::LEFT_BOTTOM, tl!("anchor: drag to turn and scale about another point"), FontId::proportional(10.5), t.text_strong);
        }
        if resp.dragged()
            && let Some(pp) = resp.interact_pointer_pos()
        {
            app.timeline.anchor_drag = Some((id, xf.to_doc(pp)));
        }
        if resp.drag_stopped()
            && let Some((d, at)) = app.timeline.anchor_drag.take()
        {
            // back to the rest pose: the anchor is kept in the object's own (unanimated) place
            commit = Some((d, world.inverse() * at));
        }
    }
    if let Some((id, at)) = commit {
        set_anchor(app, id, at);
    }
}

/// Put `id`'s anchor at page point `at` (of its rest pose), on the rest pose: the canvas shows the posed copy, whose
/// edits are otherwise turned back into the rest pose's geometry.
fn set_anchor(app: &mut SplinxApp, id: NodeId, at: splinx_geom::Point) {
    unpose(app);
    crate::menus::invoke(app, "object.anchor", json!({"ids": [id.0], "x": at.x, "y": at.y}));
}

/// Whether a motion path's key dot at `dot` (screen) gives way to the object whose centre is at `now`: under the
/// object's own centre a press is meant for the object.
fn key_dot_yields(dot: Pos2, now: Pos2) -> bool {
    dot.distance(now) < 8.0
}

/// The ease presets: (name, label, the curve's handles).
const EASES: &[(&str, &str, [f64; 4])] = &[
    ("linear", "Linear", [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0]),
    ("smooth", "Smooth", [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0]),
    ("in", "Ease in", [1.0 / 3.0, 0.0, 2.0 / 3.0, 0.0]),
    ("out", "Ease out", [1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0]),
    ("cubic-bezier(0.34, 1.56, 0.64, 1)", "Overshoot", [0.34, 1.56, 0.64, 1.0]),
    ("cubic-bezier(0.36, 0, 0.66, -0.56)", "Anticipate", [0.36, 0.0, 0.66, -0.56]),
    ("hold", "Hold", [1.0 / 3.0, 0.0, 2.0 / 3.0, 0.0]),
];

/// An ease's curve handles: the built-in eases are exactly these cubic Béziers (with x linear in the curve's
/// parameter), so a preset can be shaped further.
fn handles(e: Ease) -> Option<[f64; 4]> {
    Some(match e {
        Ease::Bezier(h) => h,
        Ease::Linear => EASES[0].2,
        Ease::Smooth => EASES[1].2,
        Ease::In | Ease::Hold => EASES[2].2,
        Ease::Out => EASES[3].2,
        // the physical eases are no single cubic: their curve shows, with their numbers to set
        Ease::Back(_) | Ease::Elastic { .. } | Ease::Bounce | Ease::Spring { .. } => return None,
    })
}

/// The physical eases the editor offers: (name, label).
const PHYSICAL: &[(&str, &str)] = &[("back", "Back"), ("elastic", "Elastic"), ("bounce", "Bounce"), ("spring", "Spring")];

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// The selected key's ease: its curve (time across, value up), two handles to drag (a custom cubic Bézier), and the
/// presets.
fn ease_editor(app: &mut SplinxApp, ui: &mut Ui, node: NodeId, prop: &Prop, kt: f64, ease: Ease) {
    let t = Tokens::get(ui.ctx());
    let set = |app: &mut SplinxApp, name: &str| {
        crate::menus::invoke(app, "anim.setEase", json!({"ids": [node.0], "prop": prop.name(), "t": kt, "ease": name}));
    };
    let cubic = handles(ease);
    let h = app.timeline.ease_drag.or(cubic).unwrap_or(EASES[1].2);
    let shown = if app.timeline.ease_drag.is_some() { Ease::Bezier(h) } else { ease };
    // the graph: the unit square (with room above and below for overshoot)
    let (rect, _) = ui.allocate_exact_size(vec2(200.0, 170.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(6), t.panel_darker);
    let box_ = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top() + 34.0), pos2(rect.right() - 16.0, rect.bottom() - 34.0));
    let to = |x: f64, y: f64| pos2(box_.left() + x as f32 * box_.width(), box_.bottom() - y as f32 * box_.height());
    let from = |p: Pos2| (((p.x - box_.left()) / box_.width()) as f64, ((box_.bottom() - p.y) / box_.height()) as f64);
    painter.rect_stroke(box_, CornerRadius::ZERO, Stroke::new(1.0, t.divider), egui::StrokeKind::Inside);
    painter.line_segment([to(0.0, 0.0), to(1.0, 1.0)], Stroke::new(1.0, t.divider));
    let pts: Vec<Pos2> = (0..=64).map(|k| k as f64 / 64.0).map(|x| to(x, shown.at(x))).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.0, t.accent)));
    // the handles (draggable): from the ends to (x1, y1) and (x2, y2)
    let mut drag = app.timeline.ease_drag;
    let shown_handles = if cubic.is_some() || drag.is_some() { vec![(0.0, 0.0, h[0], h[1]), (1.0, 1.0, h[2], h[3])] } else { vec![] };
    for (k, (ax, ay, hx, hy)) in shown_handles.into_iter().enumerate() {
        let hp = to(hx, hy);
        painter.line_segment([to(ax, ay), hp], Stroke::new(1.0, t.text_dim));
        let resp = ui.interact(Rect::from_center_size(hp, vec2(16.0, 16.0)), ui.id().with(("ease-handle", k)), Sense::drag());
        painter.circle_filled(hp, if resp.hovered() || resp.dragged() { 6.0 } else { 5.0 }, t.text_strong);
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let (x, y) = from(p);
            let mut nh = drag.unwrap_or(h);
            nh[k * 2] = round3(x.clamp(0.0, 1.0));
            nh[k * 2 + 1] = round3(y.clamp(-1.0, 2.0));
            drag = Some(nh);
        }
        if resp.drag_stopped()
            && let Some(nh) = drag.take()
        {
            set(app, &format!("cubic-bezier({}, {}, {}, {})", nh[0], nh[1], nh[2], nh[3]));
        }
    }
    app.timeline.ease_drag = drag;
    painter.text(pos2(rect.left() + 8.0, rect.top() + 6.0), Align2::LEFT_TOP, tl!("value"), FontId::proportional(10.0), t.text_dim);
    painter.text(pos2(rect.right() - 8.0, rect.bottom() - 6.0), Align2::RIGHT_BOTTOM, tl!("time"), FontId::proportional(10.0), t.text_dim);
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(200.0);
        for (name, lab, _) in EASES {
            let current = match ease {
                Ease::Bezier(b) => *name == format!("cubic-bezier({}, {}, {}, {})", b[0], b[1], b[2], b[3]).replace(".0,", ",").replace(".0)", ")"),
                e => e == Ease::parse(name).unwrap_or(Ease::Linear) && !name.starts_with("cubic"),
            };
            if ui.add(egui::Button::new(tl!(lab)).selected(current)).clicked() {
                app.timeline.ease_drag = None;
                set(app, name);
            }
        }
    });
    // physical eases: past the value and back, a plucked string, a dropped ball, a spring
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(200.0);
        for (name, lab) in PHYSICAL {
            let current = std::mem::discriminant(&ease) == std::mem::discriminant(&Ease::parse(name).unwrap_or(Ease::Linear));
            if ui.add(egui::Button::new(tl!(lab)).selected(current)).clicked() {
                app.timeline.ease_drag = None;
                set(app, name);
            }
        }
    });
    // their numbers
    let num = |ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, speed: f64| {
        ui.label(egui::RichText::new(tl!(label)).color(t.text_dim));
        ui.add(egui::DragValue::new(v).range(range).speed(speed).max_decimals(2)).changed()
    };
    let changed = ui
        .horizontal(|ui| match ease {
            Ease::Back(mut c) => num(ui, "Overshoot", &mut c, 0.0..=10.0, 0.05).then_some(Ease::Back(c)),
            Ease::Elastic { mut amplitude, mut period } => {
                let a = num(ui, "Amplitude", &mut amplitude, 1.0..=10.0, 0.05);
                let p = num(ui, "Period", &mut period, 0.05..=2.0, 0.01);
                (a || p).then_some(Ease::Elastic { amplitude, period })
            }
            Ease::Spring { mut stiffness, mut damping } => {
                let k = num(ui, "Stiffness", &mut stiffness, 1.0..=10_000.0, 1.0);
                let d = num(ui, "Damping", &mut damping, 0.0..=1000.0, 0.2);
                (k || d).then_some(Ease::Spring { stiffness, damping })
            }
            _ => None,
        })
        .inner;
    if let Some(e) = changed {
        set(app, &e.name());
    }
}

/// `t` on the nearest frame.
/// A time snapped to the nearest frame.
pub fn snap_time(t: f64, fps: f64) -> f64 {
    snap(t, fps)
}

fn snap(t: f64, fps: f64) -> f64 {
    let fps = fps.max(1.0);
    (t * fps).round() / fps
}

fn diamond(p: &egui::Painter, c: Pos2, r: f32, fill: Color32) {
    p.add(egui::Shape::convex_polygon(
        vec![pos2(c.x, c.y - r), pos2(c.x + r, c.y), pos2(c.x, c.y + r), pos2(c.x - r, c.y)],
        fill,
        Stroke::new(1.0, Color32::from_black_alpha(90)),
    ));
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    /// Dragging an anchor ring while the Timeline is posed at a playhead sets the anchor on the rest pose.
    #[test]
    fn an_anchor_dragged_while_posed_reaches_the_rest_pose() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 20, "height": 100})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.setKey", json!({"prop": "scaleY", "t": 0, "value": 0.5})).unwrap();
        app.run("timeline.seek", json!({"t": 0.5})).unwrap();
        super::pose(&mut app);
        super::set_anchor(&mut app, splinx_doc::NodeId(id), splinx_geom::Point::new(50.0, 140.0));
        super::unpose(&mut app);
        let anchor = app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().anchor;
        assert_eq!(anchor, Some([0.0, 50.0]), "at the bar's bottom, kept in the document");
    }

    #[test]
    fn the_canvas_shows_the_frame_at_the_playhead_while_the_timeline_is_open() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 2, "value": 100})).unwrap();
        let (doc, uid, rev) = {
            let st = app.session.active().unwrap();
            (st.doc.clone(), st.uid, st.revision)
        };
        assert!(super::frame(&mut app, &doc, uid, rev).is_none(), "closed: the rest pose");
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        let f = super::frame(&mut app, &doc, uid, rev).unwrap();
        let cx = f.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center().x;
        assert!((cx - 110.0).abs() < 1e-6, "{cx}");
        let s = app.run("timeline.status", json!({})).unwrap();
        assert_eq!((s["open"].as_bool(), s["t"].as_f64()), (Some(true), Some(1.0)));
        assert_eq!(app.run("timeline.play", json!({})).unwrap(), json!(true));
        assert!(app.timeline.playing());
        app.run("timeline.show", json!({"on": false})).unwrap();
        assert!(!app.timeline.playing(), "closing stops it");
    }

    #[test]
    fn the_expression_window_checks_the_formula_as_typed_and_applies_it() {
        use egui_kittest::kittest::Queryable;
        use splinx_doc::NodeId;
        use splinx_doc::animation::{Animation, Prop};
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        super::open_expression(&mut app, &Animation::default(), vec![NodeId(id)], Prop::Y);
        assert_eq!(app.timeline.expr_edit.as_ref().unwrap().text, "value", "a new expression starts from the keyed value");
        app.timeline.expr_edit.as_mut().unwrap().text = "value +".into();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        assert!(h.query_by_label_contains("ends too early").is_some(), "the error shows while typing");
        h.state_mut().timeline.expr_edit.as_mut().unwrap().text = "10 * t".into();
        h.run_steps(2);
        assert!(h.query_by_label_contains("valid").is_some());
        h.get_by_label("Apply").click();
        h.run_steps(3);
        assert!(h.state().timeline.expr_edit.is_none(), "applied and closed");
        let v = h.state_mut().run("anim.valueAt", json!({"id": id, "prop": "y", "t": 2})).unwrap();
        assert_eq!(v, json!(20.0));
        // opened again, it shows the expression the property has
        let anim = h.state().session.active().unwrap().doc.animation.as_deref().cloned().unwrap();
        super::open_expression(h.state_mut(), &anim, vec![NodeId(id)], Prop::Y);
        assert_eq!(h.state().timeline.expr_edit.as_ref().unwrap().text, "10 * t");
    }

    #[test]
    fn markers_are_added_at_the_playhead_and_rename_keeps_their_time() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 1.5})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        let add = |h: &mut egui_kittest::Harness<'_, SplinxApp>| {
            h.get_by_label("Markers ▾").click();
            h.run_steps(2);
            h.get_by_label("Add Marker at Playhead").click();
            h.run_steps(2);
        };
        add(&mut h);
        let list = h.state_mut().run("anim.marker.list", json!({})).unwrap();
        assert_eq!(list["markers"], json!([{"t": 1.5, "name": "Marker 1"}]));
        assert!(h.query_by_label("marker Marker 1").is_some(), "its flag is on the ruler");
        add(&mut h);
        let list = h.state_mut().run("anim.marker.list", json!({})).unwrap();
        assert_eq!(list["markers"][1]["name"], "Marker 2", "a free name");
        // Rename Marker… applies the new name at the same time, as one step
        h.state_mut().timeline.marker_rename = Some(("Marker 1".into(), "drop".into()));
        h.run_steps(2);
        h.get_by_label("OK").click();
        h.run_steps(2);
        let names = |h: &mut egui_kittest::Harness<'_, SplinxApp>| {
            let list = h.state_mut().run("anim.marker.list", json!({})).unwrap();
            let mut v: Vec<String> = list["markers"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap().to_string()).collect();
            v.sort();
            v
        };
        assert_eq!(names(&mut h), ["Marker 2", "drop"]);
        let list = h.state_mut().run("anim.marker.list", json!({})).unwrap();
        assert!(list["markers"].as_array().unwrap().iter().all(|m| m["t"] == 1.5), "renamed in place");
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(names(&mut h), ["Marker 1", "Marker 2"], "one undo step");
    }

    #[test]
    fn parent_menu_makes_a_null_for_the_selection_and_lets_go_again() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let a = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let b = app.run("shape.rectangle", json!({"x": 140, "y": 140, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("select.set", json!({"ids": [a, b]})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.get_by_label("Parent ▾").click();
        h.run_steps(2);
        h.get_by_label("New Null Object").click();
        h.run_steps(2);
        let l = h.state_mut().run("anim.list", json!({})).unwrap();
        let parents = l["parents"].as_array().unwrap().clone();
        assert_eq!(parents.len(), 2, "both follow the new null: {l}");
        let pivot = parents[0]["parent"].as_u64().unwrap();
        let c = h.state_mut().run("anim.boundsAt", json!({"id": pivot, "t": 0})).unwrap()["center"].clone();
        assert_eq!(c, json!([90.0, 90.0]), "at the selection's centre");
        // No Parent lets them go
        h.state_mut().run("select.set", json!({"ids": [a, b]})).unwrap();
        h.run_steps(2);
        h.get_by_label("Parent ▾").click();
        h.run_steps(2);
        h.get_by_label("No Parent").click();
        h.run_steps(2);
        let l = h.state_mut().run("anim.list", json!({})).unwrap();
        assert!(l.get("parents").is_none(), "{l}");
    }

    #[test]
    fn place_in_3d_opens_with_the_objects_depth_and_applies_it() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("object.place3d", json!({"ids": [id], "z": 12})).unwrap();
        app.run("select.set", json!({"ids": [id]})).unwrap();
        crate::menus::invoke(&mut app, "object.place3d", json!({}));
        let d = app.ui.dialog.as_ref().expect("the dialog");
        assert_eq!((d.str("__command"), d.fields["z"].as_f64(), d.fields["face"].as_bool()), ("object.place3d".to_string(), Some(12.0), Some(false)));
        // what the dialog's OK runs
        app.run("object.place3d", json!({"z": 30, "face": true})).unwrap();
        let n = app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().place3d.unwrap();
        assert_eq!((n.z, n.face), (30.0, true));
    }

    #[test]
    fn record_turns_an_edit_at_the_playhead_into_keys_and_keeps_the_rest_pose() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        let center = |app: &SplinxApp| app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center();
        app.run("timeline.record", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        // moved 50 right and turned 30° there, by command: Record poses around each
        app.run("object.move", json!({"dx": 50, "dy": 0})).unwrap();
        app.run("object.rotate", json!({"angle": 30})).unwrap();
        let l = app.run("anim.list", json!({})).unwrap();
        let props: Vec<&str> = l["tracks"].as_array().unwrap().iter().filter_map(|t| t["prop"].as_str()).collect();
        assert!(props.contains(&"x") && props.contains(&"rotation"), "{props:?}");
        assert_eq!(app.run("anim.valueAt", json!({"id": id, "prop": "x", "t": 1})).unwrap(), json!(50.0));
        assert!((app.run("anim.valueAt", json!({"id": id, "prop": "rotation", "t": 1})).unwrap().as_f64().unwrap() - 30.0).abs() < 1e-6);
        // the drawing at rest didn't move
        assert!((center(&app).x - 60.0).abs() < 1e-6, "{:?}", center(&app));
        // Record off: an edit at the playhead reaches the rest pose through the object's transform there
        app.run("timeline.record", json!({"on": false})).unwrap();
        super::pose(&mut app);
        app.run("object.move", json!({"dx": 0, "dy": 20})).unwrap();
        super::unpose(&mut app);
        let c = center(&app);
        assert!((c.x - 60.0).abs() < 1e-6 && (c.y - 80.0).abs() < 1e-6, "moved 20 down at rest: {c:?}");
        // undo goes back to the rest pose before it
        app.run("edit.undo", json!({})).unwrap();
        let c = center(&app);
        assert!((c.y - 60.0).abs() < 1e-6, "{c:?}");
    }

    /// One headless frame of the canvas on an 800 × 600 window.
    fn canvas_frame(app: &mut SplinxApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let raw =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(app, ui));
        out.textures_delta.clear();
    }

    /// A key dot under the object's own centre gives way to the object: dragging from the centre moves the object
    /// at the playhead instead of moving the key under it.
    #[test]
    fn dragging_from_the_objects_centre_moves_the_object_not_the_key_under_it() {
        use egui::{Event, PointerButton};
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 60, "height": 60})).unwrap()["id"].as_u64().unwrap();
        // still from 0 s to 2 s (two keys where it rests), then off to the right by 4 s
        for (t, v) in [(0.0, 0.0), (2.0, 0.0), (4.0, 120.0)] {
            app.run("anim.setKey", json!({"prop": "x", "t": t, "value": v, "ease": "linear"})).unwrap();
        }
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        app.run("timeline.record", json!({"on": true})).unwrap();
        app.select_tool("selection");
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        canvas_frame(&mut app, &ctx, vec![]);
        let xf = crate::canvas::Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let from = xf.to_screen(splinx_geom::Point::new(130.0, 130.0));
        let to = from + egui::vec2(60.0, 0.0);
        let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        canvas_frame(&mut app, &ctx, vec![Event::PointerMoved(from)]);
        canvas_frame(&mut app, &ctx, vec![press(from, true)]);
        for k in 1..=6 {
            canvas_frame(&mut app, &ctx, vec![Event::PointerMoved(from + egui::vec2(10.0 * k as f32, 0.0))]);
        }
        canvas_frame(&mut app, &ctx, vec![press(to, false)]);
        canvas_frame(&mut app, &ctx, vec![]);
        // the selection tool moved the object (Record turns that into a key in the app's frame), and the keys under
        // its centre are where they were: before, the drag picked up the key dot there and moved the key instead
        let last = app.session.active().unwrap().history.undo.last().map(|h| h.label.clone());
        assert_eq!(last.as_deref(), Some("Move"), "the object was moved");
        let x = |app: &mut SplinxApp, t: f64| app.run("anim.valueAt", json!({"id": id, "prop": "x", "t": t})).unwrap().as_f64().unwrap();
        assert!(x(&mut app, 0.0).abs() < 1e-6 && x(&mut app, 2.0).abs() < 1e-6, "the keys under the centre stay where they were");
        assert!(super::key_dot_yields(from, from + egui::vec2(3.0, 0.0)) && !super::key_dot_yields(from, to));
    }

    /// Follow Path's route is chosen by a rule, not by stacking order: the key object, else a path that doesn't move
    /// yet, else a drawn path before a live shape, else the most recently selected.
    #[test]
    fn follow_path_takes_the_route_by_the_rule() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let curve = app.run("path.create", json!({"d": "M20 200 C120 40 240 40 380 200"})).unwrap()["id"].as_u64().unwrap();
        // a polygon drawn after (in front of) the curve: frontmost, but a live shape
        let poly = app.run("shape.polygon", json!({"cx": 60, "cy": 60, "radius": 20, "sides": 6})).unwrap()["id"].as_u64().unwrap();
        let route = |app: &mut SplinxApp, ids: &[u64]| {
            app.run("select.set", json!({"ids": ids})).unwrap();
            let st = app.session.active().unwrap();
            splinx_engine::cmd::animation::follow_route(&st.doc, &st.selection.objects, st.selection.key).map(|n| n.0)
        };
        assert_eq!(route(&mut app, &[curve, poly]), Some(curve), "the drawn path, not the frontmost polygon");
        assert_eq!(route(&mut app, &[poly, curve]), Some(curve));
        assert_eq!(route(&mut app, &[curve]), None, "nothing else to move");
        // a moving object isn't the route, whatever its kind
        app.run("anim.setKey", json!({"ids": [curve], "prop": "x", "t": 1, "value": 5})).unwrap();
        assert_eq!(route(&mut app, &[curve, poly]), Some(poly));
        // the engine command takes the same route when none is named
        app.run("select.set", json!({"ids": [poly, curve]})).unwrap();
        app.run("anim.followPath", json!({"from": 0, "to": 2})).unwrap();
        let l = app.run("anim.list", json!({"ids": [curve]})).unwrap();
        assert_eq!(l["follows"][0]["path"], poly, "the curve travels along the polygon: {l}");
    }

    #[test]
    fn the_built_in_eases_are_the_bezier_curves_the_editor_starts_from() {
        use splinx_doc::animation::Ease;
        for e in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out] {
            let b = Ease::Bezier(super::handles(e).unwrap());
            for k in 0..=20 {
                let x = f64::from(k) / 20.0;
                assert!((b.at(x) - e.at(x)).abs() < 1e-5, "{e:?} at {x}: {} vs {}", b.at(x), e.at(x));
            }
        }
    }

    #[test]
    fn the_empty_timeline_says_when_the_motion_is_inside_clips() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let doc = app.session.active().unwrap().doc.clone();
        assert!(super::empty_hint(&doc).starts_with("No keyframes yet"));
        let id = app.run("shape.ellipse", json!({"x": 40, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "x", "t": 1, "value": 50})).unwrap();
        app.run("anim.clip.make", json!({"ids": [id], "name": "Pulse"})).unwrap();
        let doc = app.session.active().unwrap().doc.clone();
        assert!(doc.animation.as_ref().is_none_or(|a| a.tracks.is_empty()), "the keys moved into the clip");
        let hint = super::empty_hint(&doc);
        assert!(hint.contains("inside clips") && hint.contains("Pulse"), "{hint}");
    }

    #[test]
    fn a_shape_is_offered_as_a_key_and_record_keys_a_reshape_as_a_shape() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        let text = app.run("text.create", json!({"x": 10, "y": 10, "text": "a"})).unwrap()["id"].as_u64().unwrap();
        let doc = app.session.active().unwrap().doc.clone();
        assert_eq!(super::shape_props(&doc, &[splinx_doc::NodeId(id)]), (true, false));
        assert_eq!(super::shape_props(&doc, &[splinx_doc::NodeId(id), splinx_doc::NodeId(text)]), (false, false), "text has no outline to key");
        app.run("select.set", json!({"ids": [id]})).unwrap();
        app.run("anim.setKey", json!({"prop": "path", "t": 0})).unwrap();
        app.run("timeline.record", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        // stretched at 1 s with Record on: a shape key, not scale keys
        app.run("object.scale", json!({"sx": 200, "sy": 100})).unwrap();
        let l = app.run("anim.list", json!({})).unwrap();
        let props: Vec<&str> = l["tracks"].as_array().unwrap().iter().filter_map(|t| t["prop"].as_str()).collect();
        assert_eq!(props, ["path"]);
        assert_eq!(l["tracks"][0]["keys"].as_array().unwrap().len(), 2);
        let w = |t: f64, app: &mut SplinxApp| {
            let d = app.run("anim.valueAt", json!({"id": id, "prop": "path", "t": t})).unwrap();
            splinx_geom::Shape::bounding_box(&splinx_geom::BezPath::from_svg(d.as_str().unwrap()).unwrap()).width()
        };
        assert!((w(1.0, &mut app) - 80.0).abs() < 1e-6);
        assert!((w(0.0, &mut app) - 40.0).abs() < 1e-6);
    }

    #[test]
    fn effect_numbers_are_offered_as_keys() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("effect.apply", json!({"effect": "threeD.extrude", "params": {"depth": 20, "fog": {"density": 40, "smoke": "plume"}}})).unwrap();
        let st = app.session.active().unwrap();
        let props = super::effect_props(&st.doc, &[splinx_doc::NodeId(id)]);
        let names: Vec<&str> = props.iter().map(|(n, _)| n.as_str()).collect();
        assert!(
            names.contains(&"effect:threeD.extrude:/depth")
                && names.contains(&"effect:threeD.extrude:/rotateY")
                && names.contains(&"effect:threeD.extrude:/fog/smokeTime"),
            "{names:?}"
        );
    }

    /// A repeat's numbers are offered as keys, and keyed ones move its copies when the Timeline plays.
    #[test]
    fn repeat_numbers_are_offered_and_play() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 480, "height": 270})).unwrap();
        app.run("shape.rectangle", json!({"x": 141, "y": 126, "width": 18, "height": 18})).unwrap();
        let id = app.run("object.repeat.step", json!({"copies": 10, "dx": 30, "scale": 0.92})).unwrap()["id"].as_u64().unwrap();
        let st = app.session.active().unwrap();
        let names: Vec<String> = super::effect_props(&st.doc, &[splinx_doc::NodeId(id)]).into_iter().map(|(n, _)| n).collect();
        assert!(names.iter().any(|n| n == "repeat:rotate") && names.iter().any(|n| n == "repeat:endOpacity"), "{names:?}");
        app.run("anim.setKey", json!({"prop": "repeat:rotate", "t": 0})).unwrap();
        // the Timeline open and paused shows the document posed at the playhead; a key set by a command then (a
        // script's, the agent's) is kept when the rest pose comes back
        app.timeline.open = true;
        super::pose(&mut app);
        assert!(app.timeline.posed.is_some());
        app.run("anim.setKey", json!({"prop": "repeat:rotate", "t": 2, "value": 30})).unwrap();
        super::unpose(&mut app);
        let l = app.run("anim.list", json!({})).unwrap();
        assert_eq!(l["tracks"][0]["keys"].as_array().unwrap().len(), 2, "{l}");
        app.timeline.t = 2.0;
        let doc = std::sync::Arc::new(app.session.active().unwrap().doc.clone());
        let posed = super::frame(&mut app, &doc, 1, 1).expect("posed");
        let h = |d: &splinx_doc::Document| d.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().height();
        assert!(h(&posed) > 60.0, "the row curls up: {} → {}", h(&doc), h(&posed));
    }
}
