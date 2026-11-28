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
use splinx_doc::animation::Label;
use splinx_doc::animation::{Animation, Ease, Prop};
use splinx_doc::{Document, NodeId};

use crate::SplinxApp;
use crate::theme::Tokens;

/// The Timeline's state (not saved with the document).
#[derive(Default)]
pub struct Timeline {
    /// The strip is shown.
    pub open: bool,
    /// Hidden with `keep`: the canvas still shows the document at the playhead (a view only, not edited there).
    pub keep_frame: bool,
    /// The playhead, in seconds.
    pub t: f64,
    /// Playing since (wall-clock ms, the playhead then).
    playing: Option<(f64, f64)>,
    /// The key last clicked: (object, property, time); its ease shows in Ease ▾.
    selected: Option<(NodeId, Prop, f64)>,
    /// The selected keys (box select, Shift-click), the one last clicked among them.
    pub keys: Vec<(NodeId, Prop, f64)>,
    /// A key being dragged: (object, property, its time, the time it is dragged to); the other selected keys move
    /// with it.
    dragging: Option<(NodeId, Prop, f64, f64)>,
    /// A box being dragged over the rows to select keys: where it started (time, y from the first row's top).
    marquee: Option<(f64, f32)>,
    /// The pointer is over the strip: Copy and Paste act on keys.
    pub hovered: bool,
    /// An object's bar being dragged: (object, what: 0 its in point, 1 its out point, 2 the whole bar; the time the
    /// end is dragged to, or how far the bar has moved).
    bar_drag: Option<(NodeId, u8, f64)>,
    /// Where a bar's slide started: the in point then, and the time under the pointer.
    bar_grab: (f64, f64),
    /// Save as Preset: the object and the name being typed.
    preset_save: Option<(NodeId, String)>,
    /// While playing, the canvas shows the page through the document camera, as rendered frames do.
    pub through_camera: bool,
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
    /// A motion path handle being dragged: (object, its key's time, the out handle (else the in one), where it is
    /// dragged to on the page).
    handle_drag: Option<(NodeId, f64, bool, splinx_geom::Point)>,
    /// An anchor being dragged on the canvas: (object, where it is dragged to on the page).
    anchor_drag: Option<(NodeId, splinx_geom::Point)>,
    /// The expression being edited, in its window.
    expr_edit: Option<ExprEdit>,
    /// A marker being dragged along the ruler: (its name, the time it is dragged to).
    marker_drag: Option<(String, f64)>,
    /// A narration word's tick being dragged along the ruler: (its index among the markers, the time it is dragged to).
    word_drag: Option<(usize, f64)>,
    /// A marker being renamed: (its name, the new name).
    marker_rename: Option<(String, String)>,
    /// The graph editor, shown instead of the key rows ([`crate::graph_editor`]).
    pub graph: crate::graph_editor::GraphState,
    /// The stretch of time shown across the rows: (first second, seconds across); `None` fits the whole timeline.
    view: Option<(f64, f64)>,
    /// How far the rows are scrolled down, in points (whole rows are shown).
    row_scroll: f32,
    /// Snapping is off: a dragged key, marker or playhead goes to the nearest frame only.
    pub no_snap: bool,
    /// An end of the work area being dragged on the ruler: (0 its start, 1 its end; the time it is dragged to).
    work_drag: Option<(usize, f64)>,
    /// Motion Sketch armed for an object: a drag on the canvas records its path while the Timeline plays.
    pub sketch: Option<Sketch>,
    /// Onion skin is on: paused, the canvas shows ghosts of the animated objects before and after the playhead.
    pub onion_on: bool,
    /// Its settings (kept while it is off).
    pub onion: splinx_doc::animation::Onion,
    /// The last picture with ghosts: (document uid, revision, time, settings) and it.
    onion_cache: Option<(OnionKey, Arc<Document>)>,
    /// The rows' search: only objects (or properties) whose name holds this text show; `None`: the field is closed.
    pub search: Option<String>,
    /// The last solo preview: (the picture it was made from, its layers' identity) and it.
    solo_cache: Option<(u64, Vec<Arc<splinx_doc::Node>>, Arc<Document>)>,
    /// Rendered frames over the work area, drawn ahead of the playhead ([`crate::frame_cache`]).
    pub frames: crate::frame_cache::FrameCache,
    /// How far ahead of the sound to pose while playing, from how long frames take to reach the screen.
    pub clock: crate::play_clock::PlayClock,
    /// While playing, the clock's own time (the sound heard): the playhead is this plus the lead.
    heard: f64,
    /// The last picture with track mattes applied: (the layers of the picture it came from) and it.
    matte_cache: Option<(Vec<Arc<splinx_doc::Node>>, Arc<Document>)>,
    /// The still view with clip instances' control values ([`controls`]): (the layers it came from, the rest pose
    /// whose values it shows, the time) and it.
    controls_cache: Option<ControlsView>,
    /// The paused view with particles ([`particles`]): (the layers it came from, the rest pose, the time) and it.
    particles_cache: Option<ControlsView>,
}

/// A still view with clip controls: the layers it came from, the rest pose whose values it shows, the time's bits,
/// and the view.
type ControlsView = (Vec<Arc<splinx_doc::Node>>, Arc<Document>, u64, Arc<Document>);

/// What a picture with onion-skin ghosts was made for: (document uid, revision, time bits, settings).
type OnionKey = (u64, u64, u64, u64);

/// How closely Motion Sketch's keys follow a drag drawn by hand, in points: a hand shakes by about this much.
const SKETCH_TOLERANCE: f64 = 3.0;

/// Motion Sketch: the object, and the drag so far (time, page x, page y of where its centre should be).
pub struct Sketch {
    id: NodeId,
    points: Vec<[f64; 3]>,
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
/// Where a row's name starts, after the eye, lock and solo switches.
const NAME_X: f32 = 60.0;
/// The shy switch's column at the label column's right end.
const SHY_W: f32 = 18.0;
const RULER: f32 = 20.0;
/// At most this many rows show at once (the strip's height follows its rows); more scroll.
const MAX_ROWS: usize = 12;
/// A dragged time snaps to a key, marker or the playhead this close, in points on screen.
const SNAP_REACH: f32 = 7.0;

/// The time axis of the rows: `span` seconds from `start` across `width` points from `left`.
#[derive(Clone, Copy, Debug)]
struct Axis {
    left: f32,
    width: f32,
    start: f64,
    span: f64,
    duration: f64,
}

impl Axis {
    /// The axis over `left..left + width` for `view` (`None`: the whole timeline), kept inside the timeline.
    fn new(left: f32, width: f32, view: Option<(f64, f64)>, duration: f64, fps: f64) -> Self {
        let duration = duration.max(1e-3);
        let (start, span) = clamp_view(view.unwrap_or((0.0, duration)), duration, fps);
        Self { left, width: width.max(1.0), start, span, duration }
    }
    fn x(&self, s: f64) -> f32 {
        self.left + ((s - self.start) / self.span) as f32 * self.width
    }
    fn t(&self, x: f32) -> f64 {
        (self.start + f64::from((x - self.left) / self.width) * self.span).clamp(0.0, self.duration)
    }
    /// Seconds per point on screen.
    fn per_point(&self) -> f64 {
        self.span / f64::from(self.width)
    }
}

/// The shortest stretch the rows zoom in to: four frames.
fn min_span(duration: f64, fps: f64) -> f64 {
    (4.0 / fps.max(1.0)).min(duration)
}

/// A view (start, span) kept inside a timeline of `duration`: at most the whole of it, at least four frames.
fn clamp_view((start, span): (f64, f64), duration: f64, fps: f64) -> (f64, f64) {
    let span = span.clamp(min_span(duration, fps), duration);
    (start.clamp(0.0, (duration - span).max(0.0)), span)
}

/// `t` pulled to the nearest of `targets` within `reach` seconds; else to the nearest frame. Returns the time and
/// the target it snapped to.
pub fn snap_to(t: f64, targets: &[f64], reach: f64, fps: f64) -> (f64, Option<f64>) {
    match pull(t, targets, reach) {
        Some(g) => (g, Some(g)),
        None => (snap(t, fps), None),
    }
}

/// The keys a drag moves: the selection when the grabbed key is in it, else the grabbed key alone.
fn moving_keys(tl: &Timeline) -> Vec<(NodeId, Prop, f64)> {
    let Some((n, p, from, _)) = &tl.dragging else { return vec![] };
    if tl.keys.iter().any(|(n2, p2, t2)| n2 == n && p2 == p && (t2 - from).abs() < 1e-4) { tl.keys.clone() } else { vec![(*n, p.clone(), *from)] }
}

fn in_keys(keys: &[(NodeId, Prop, f64)], n: NodeId, p: &Prop, t: f64) -> bool {
    keys.iter().any(|(n2, p2, t2)| *n2 == n && p2 == p && (t2 - t).abs() < 1e-4)
}

/// Keys as `[{id, prop, t}]` for the anim.* commands.
fn keys_json(keys: &[(NodeId, Prop, f64)]) -> Value {
    json!(keys.iter().map(|(n, p, t)| json!({"id": n.0, "prop": p.name(), "t": t})).collect::<Vec<_>>())
}

/// Move the selected keys by `by` seconds (one undo step); the selection follows them.
fn move_selected(app: &mut SplinxApp, by: f64) {
    let keys = app.timeline.keys.clone();
    if keys.is_empty() || keys.iter().any(|k| k.2 + by < -1e-9) {
        return;
    }
    crate::menus::invoke(app, "anim.moveKeys", json!({"keys": keys_json(&keys), "by": by}));
    app.timeline.keys = keys.into_iter().map(|(n, p, t)| (n, p, (t + by).max(0.0))).collect();
    if let Some(sel) = app.timeline.selected.as_mut() {
        sel.2 = (sel.2 + by).max(0.0);
    }
}

/// The keys the Timeline takes while the pointer is over it, before the app's shortcuts (a tool's letter, Delete
/// for the selected objects): B and N put the work area's start and end at the playhead; with keys selected,
/// Delete removes them and , and . nudge them a frame (Shift: ten). → whether it took one.
pub fn keyboard(app: &mut SplinxApp, ctx: &egui::Context) -> bool {
    if !app.timeline.open || !app.timeline.hovered || ctx.egui_wants_keyboard_input() {
        return false;
    }
    let Some(anim) = rest_doc(app).map(|d| d.animation.as_deref().cloned().unwrap_or_default()) else { return false };
    let take = |key: egui::Key, m: egui::Modifiers, text: &[&str]| {
        ctx.input_mut(|i| {
            let hit = i.consume_key(m, key);
            if hit {
                // the key's text too: no single-key tool shortcut sees it
                i.events.retain(|e| !matches!(e, egui::Event::Text(t) if text.contains(&t.as_str())));
            }
            hit
        })
    };
    let none = egui::Modifiers::NONE;
    let now = anim.time(app.timeline.t);
    let (a, b) = anim.work_area.map_or((0.0, anim.duration), |[a, b]| (a, b));
    if take(egui::Key::B, none, &["b", "B"]) {
        set_work(app, now, if b > now + 1e-3 { b } else { anim.duration });
        return true;
    }
    if take(egui::Key::N, none, &["n", "N"]) {
        set_work(app, if a < now - 1e-3 { a } else { 0.0 }, now);
        return true;
    }
    // Alt+[ and Alt+]: the selected objects' in and out points at the playhead
    let selected: Vec<u64> = app.session.active().map(|st| st.selection.objects.iter().map(|n| n.0).collect()).unwrap_or_default();
    if !selected.is_empty() {
        for (key, which) in [(egui::Key::OpenBracket, "in"), (egui::Key::CloseBracket, "out")] {
            if take(key, egui::Modifiers::ALT, &["[", "]", "“", "‘"]) {
                crate::menus::invoke(app, "anim.span", json!({"ids": selected, which: now}));
                return true;
            }
        }
    }
    if app.timeline.keys.is_empty() {
        return false;
    }
    if take(egui::Key::Delete, none, &[]) || take(egui::Key::Backspace, none, &[]) {
        delete_selected(app);
        return true;
    }
    let frame = 1.0 / anim.fps.max(1.0);
    for (key, dir, text) in [(egui::Key::Comma, -1.0, [",", "<"]), (egui::Key::Period, 1.0, [".", ">"])] {
        for (m, n) in [(none, 1.0), (egui::Modifiers::SHIFT, 10.0)] {
            if take(key, m, &text) {
                move_selected(app, dir * n * frame);
                return true;
            }
        }
    }
    false
}

/// The presets to give `ids` at `now` (built-ins, then saved ones), and Save as Preset for one object with motion.
fn preset_menu(app: &mut SplinxApp, ui: &mut Ui, ids: &[NodeId], now: f64) {
    let list = app.run("anim.preset.list", json!({})).ok();
    let presets = list.as_ref().and_then(|l| l["presets"].as_array().cloned()).unwrap_or_default();
    let mut saved = false;
    for p in &presets {
        let builtin = p["builtin"].as_bool().unwrap_or(true);
        if !builtin && !saved {
            ui.separator();
            saved = true;
        }
        let name = p["name"].as_str().unwrap_or_default().to_string();
        let label = if builtin { preset_label(&name).to_string() } else { name.clone() };
        if ui.add_enabled(!ids.is_empty(), egui::Button::new(label)).on_hover_text(p["about"].as_str().unwrap_or_default()).clicked() {
            let ids: Vec<u64> = ids.iter().map(|n| n.0).collect();
            unpose(app);
            crate::menus::invoke(app, "anim.preset.apply", json!({"ids": ids, "name": name, "t": now}));
            ui.close();
        }
    }
    ui.separator();
    let animated =
        rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| ids.len() == 1 && a.tracks.iter().any(|tr| tr.node == ids[0]))).unwrap_or(false);
    if ui
        .add_enabled(animated, egui::Button::new(tl!("Save as Preset…")))
        .on_hover_text(tl!("Keep this object's keys, expressions and the effects they drive as a preset for other objects and documents"))
        .clicked()
    {
        app.timeline.preset_save = Some((ids[0], String::new()));
        ui.close();
    }
}

/// The document camera: frame the selection or key the camera at the playhead, place the selection behind or in
/// front of the page or attach it, view through the camera while playing, remove it.
fn camera_menu(app: &mut SplinxApp, ui: &mut Ui, ids: &[NodeId], now: f64) {
    let ids: Vec<u64> = ids.iter().map(|n| n.0).collect();
    let has = rest_doc(app).is_some_and(|d| d.animation.as_deref().is_some_and(|a| a.camera.is_some()));
    if ui
        .add_enabled(!ids.is_empty(), egui::Button::new(tl!("Frame Selection with Camera")))
        .on_hover_text(tl!("Key the camera at the playhead so the selected objects fill its frame"))
        .clicked()
    {
        unpose(app);
        crate::menus::invoke(app, "anim.camera.fit", json!({"ids": ids, "t": now}));
        ui.close();
    }
    if ui
        .button(tl!("Key Camera at Playhead"))
        .on_hover_text(tl!("Key where the camera is now: move its frame, then key again for a camera move"))
        .clicked()
    {
        unpose(app);
        crate::menus::invoke(app, "anim.camera.key", json!({"t": now}));
        ui.close();
    }
    ui.separator();
    for (label, depth) in
        [("Selection Behind the Page", 500.0), ("Selection Far Behind", 2000.0), ("Selection in Front", -300.0), ("Selection on the Page", 0.0)]
    {
        if ui
            .add_enabled(!ids.is_empty(), egui::Button::new(tl!(label)))
            .on_hover_text(tl!("Behind the page an object moves less as the camera moves (parallax), in front more"))
            .clicked()
        {
            crate::menus::invoke(app, "anim.camera.depth", json!({"ids": ids, "depth": depth}));
            ui.close();
        }
    }
    for (label, on) in [("Attach Selection to Camera", true), ("Detach from Camera", false)] {
        if ui.add_enabled(!ids.is_empty(), egui::Button::new(tl!(label))).clicked() {
            crate::menus::invoke(app, "anim.camera.depth", json!({"ids": ids, "attached": on}));
            ui.close();
        }
    }
    ui.separator();
    let mut through = app.timeline.through_camera;
    if ui.add_enabled(has, egui::Checkbox::new(&mut through, tl!("View Through Camera While Playing"))).changed() {
        app.timeline.through_camera = through;
    }
    if ui.add_enabled(has, egui::Button::new(tl!("Remove Camera"))).clicked() {
        crate::menus::invoke(app, "anim.camera.remove", json!({}));
        ui.close();
    }
}

/// A built-in preset's name in menus.
fn preset_label(name: &str) -> &str {
    match name {
        "popIn" => tl!("Pop In"),
        "fadeIn" => tl!("Fade In"),
        "slideIn" => tl!("Slide In"),
        "drawOn" => tl!("Draw On"),
        "wipeOn" => tl!("Wipe On"),
        "typewriter" => tl!("Typewriter"),
        "countUp" => tl!("Count Up"),
        other => other,
    }
}

/// Save as Preset…: the name, then the preset is written (anim.preset.save).
fn preset_window(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some((id, mut name)) = app.timeline.preset_save.take() else { return };
    let (mut open, mut done) = (true, false);
    egui::Window::new(tl!("Save as Preset")).id(egui::Id::new("timeline-preset-save")).collapsible(false).resizable(false).open(&mut open).show(
        ctx,
        |ui| {
            ui.label(tl!("Name"));
            let r = ui.add(egui::TextEdit::singleline(&mut name).id_salt("timeline-preset-name").desired_width(220.0));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if (ui.button(tl!("Save")).clicked() || enter) && !name.trim().is_empty() {
                    match app.run("anim.preset.save", json!({"id": id.0, "name": name.trim()})) {
                        Ok(_) => done = true,
                        Err(e) => app.status(e),
                    }
                }
                if ui.button(tl!("Cancel")).clicked() {
                    done = true;
                }
            });
        },
    );
    if open && !done {
        app.timeline.preset_save = Some((id, name));
    }
}

/// An object row's menu: in and out points at the playhead, and the selected objects one after another.
fn span_menu(app: &mut SplinxApp, ui: &mut Ui, node: NodeId) {
    let anim = rest_doc(app).and_then(|d| d.animation.as_deref().cloned()).unwrap_or_default();
    let now = anim.time(app.timeline.t);
    let selected: Vec<u64> = app.session.active().map(|st| st.selection.objects.iter().map(|n| n.0).collect()).unwrap_or_default();
    let ids: Vec<u64> = if selected.contains(&node.0) { selected.clone() } else { vec![node.0] };
    if ui.add(egui::Button::new(tl!("In Point at Playhead")).shortcut_text("⌥[")).clicked() {
        crate::menus::invoke(app, "anim.span", json!({"ids": ids, "in": now}));
        ui.close();
    }
    if ui.add(egui::Button::new(tl!("Out Point at Playhead")).shortcut_text("⌥]")).clicked() {
        crate::menus::invoke(app, "anim.span", json!({"ids": ids, "out": now}));
        ui.close();
    }
    if ui.add_enabled(anim.span(node).is_some(), egui::Button::new(tl!("Remove In and Out Points"))).clicked() {
        crate::menus::invoke(app, "anim.span", json!({"ids": ids, "remove": true}));
        ui.close();
    }
    ui.separator();
    let sw = anim.switches(node);
    if ui
        .add(egui::Button::new(tl!("Solo")).selected(sw.solo))
        .on_hover_text(tl!("Show only the soloed objects on the canvas while the Timeline is open"))
        .clicked()
    {
        crate::menus::invoke(app, "anim.switches", json!({"ids": ids, "solo": !sw.solo}));
        ui.close();
    }
    if ui
        .add(egui::Button::new(tl!("Shy")).selected(sw.shy))
        .on_hover_text(tl!("Leave this row out of the Timeline while Hide Shy Objects is on"))
        .clicked()
    {
        crate::menus::invoke(app, "anim.switches", json!({"ids": ids, "shy": !sw.shy}));
        ui.close();
    }
    ui.menu_button(tl!("Label"), |ui| label_menu(app, ui, &ids, sw.label));
    ui.menu_button(tl!("Track Matte"), |ui| matte_menu(app, ui, node, &ids, &anim));
    ui.separator();
    let targets: Vec<NodeId> = ids.iter().map(|i| NodeId(*i)).collect();
    ui.menu_button(tl!("Animation Preset"), |ui| preset_menu(app, ui, &targets, now));
    ui.separator();
    let many = selected.len() >= 2;
    for (label, overlap) in [("Sequence Selected Objects", 0.0), ("Sequence, Overlapping 0.25 s", 0.25)] {
        if ui
            .add_enabled(many, egui::Button::new(tl!(label)))
            .on_hover_text(tl!("One after another in the order selected: each starts as the one before ends, its keys moving with it"))
            .clicked()
        {
            crate::menus::invoke(app, "anim.sequence", json!({"ids": selected, "overlap": overlap}));
            ui.close();
        }
    }
}

/// Track Matte ▸: the mode, then the object to be shown through (any other top-level object), or None.
fn matte_menu(app: &mut SplinxApp, ui: &mut Ui, node: NodeId, ids: &[u64], anim: &Animation) {
    use splinx_doc::animation::MatteMode;
    let now = anim.matte(node).cloned();
    let mode = now.as_ref().map_or(MatteMode::Alpha, |m| m.mode);
    for (m, lab) in [
        (MatteMode::Alpha, tl!("Alpha Matte")),
        (MatteMode::AlphaInverted, tl!("Alpha Inverted Matte")),
        (MatteMode::Luma, tl!("Luma Matte")),
        (MatteMode::LumaInverted, tl!("Luma Inverted Matte")),
    ] {
        if ui.add_enabled(now.is_some(), egui::Button::new(lab).selected(now.is_some() && mode == m)).clicked()
            && let Some(cur) = &now
        {
            crate::menus::invoke(app, "anim.matte", json!({"ids": ids, "matte": cur.matte.0, "mode": m.name()}));
            ui.close();
        }
    }
    ui.separator();
    let Some(doc) = rest_doc(app) else { return };
    let candidates: Vec<(NodeId, String)> = doc
        .layers
        .iter()
        .flat_map(|l| l.children().into_iter().flatten())
        .filter(|c| c.id != node && !ids.contains(&c.id.0))
        .map(|c| (c.id, c.name.clone().unwrap_or_else(|| format!("Object {}", c.id.0))))
        .collect();
    for (id, name) in candidates {
        if ui.add(egui::Button::new(name).selected(now.as_ref().is_some_and(|m| m.matte == id))).clicked() {
            crate::menus::invoke(app, "anim.matte", json!({"ids": ids, "matte": id.0, "mode": mode.name()}));
            ui.close();
        }
    }
    ui.separator();
    if ui.add_enabled(now.is_some(), egui::Button::new(tl!("None"))).clicked() {
        crate::menus::invoke(app, "anim.matte", json!({"ids": ids, "remove": true}));
        ui.close();
    }
}

/// The canvas picture with track mattes applied, for a document not posed by the pose cache (at rest, or paused
/// and editable): a view copy, never edited. `shown` itself when nothing is matted.
pub fn mattes(app: &mut SplinxApp, shown: Option<Arc<Document>>, posed_by_cache: bool) -> Option<Arc<Document>> {
    if posed_by_cache {
        return shown;
    }
    let base = shown.clone().or_else(|| app.session.active().map(|s| s.doc.clone()))?;
    let Some(anim) = base
        .animation
        .as_deref()
        .filter(|a| !a.mattes.is_empty())
        .cloned()
        .or_else(|| rest_doc(app).and_then(|d| d.animation.as_deref().filter(|a| !a.mattes.is_empty()).cloned()))
    else {
        return shown;
    };
    // the layers it was made from are kept with it (compared by address: kept, their addresses can't be taken by
    // other layers)
    if let Some((l, d)) = &app.timeline.matte_cache
        && same_layers(l, &base.layers)
    {
        return Some(d.clone());
    }
    let mut out = (*base).clone();
    anim.apply_mattes(&mut out);
    let out = Arc::new(out);
    app.timeline.matte_cache = Some((base.layers.clone(), out.clone()));
    Some(out)
}

/// The canvas picture with the particles of emitters at the playhead's time, while paused with the Timeline open or
/// with it closed (the pose cache adds them to played frames): a view copy, never edited. With the Timeline closed
/// the emitters stay drawn too, as they are the art being edited. `shown` itself without emitters.
pub fn particles(app: &mut SplinxApp, shown: Option<Arc<Document>>, posed_by_cache: bool) -> Option<Arc<Document>> {
    if posed_by_cache {
        return shown;
    }
    let Some(rest) = rest_doc(app) else { return shown };
    let emitters = {
        let mut ids = vec![];
        for l in &rest.layers {
            l.walk(&mut |n| {
                if n.appearance.effects.iter().any(|e| e.visible && e.id == splinx_doc::animation::PARTICLES) {
                    ids.push(n.id);
                }
            });
        }
        ids
    };
    if emitters.is_empty() {
        return shown;
    }
    let base = shown.clone().or_else(|| app.session.active().map(|s| s.doc.clone()))?;
    let still = Animation::default();
    let anim = rest.animation.as_deref().unwrap_or(&still);
    let t = anim.time(app.timeline.t);
    let open = app.timeline.open;
    // (closed: the key's bits flipped, so the two views don't share a cached picture)
    let key = if open { t.to_bits() } else { !t.to_bits() };
    if let Some((l, r, k, d)) = &app.timeline.particles_cache
        && same_layers(l, &base.layers)
        && Arc::ptr_eq(r, &rest)
        && *k == key
    {
        return Some(d.clone());
    }
    let mut out = (*base).clone();
    anim.add_particles(&rest, &mut out, t);
    if !open {
        for id in emitters {
            if let (Some(n), Some(r)) = (out.node_mut(id), rest.node(id)) {
                n.visible = r.visible;
            }
        }
    }
    let out = Arc::new(out);
    app.timeline.particles_cache = Some((base.layers.clone(), rest, key, out.clone()));
    Some(out)
}

/// Are `a` and `b` the same layers (the same nodes, not equal copies)?
fn same_layers(a: &[Arc<splinx_doc::Node>], b: &[Arc<splinx_doc::Node>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| Arc::ptr_eq(x, y))
}

/// The canvas picture with clip instances' control values, for a document not posed by the pose cache (at rest, or
/// paused): each instance of a clip with controls drawn with its own values, its clip not played (a view copy).
/// `shown` itself when no clip has controls.
pub fn controls(app: &mut SplinxApp, shown: Option<Arc<Document>>, posed_by_cache: bool) -> Option<Arc<Document>> {
    if posed_by_cache {
        return shown;
    }
    let Some(rest) = rest_doc(app).filter(|d| splinx_doc::clips::has_controls(d)) else { return shown };
    let base = shown.clone().or_else(|| app.session.active().map(|s| s.doc.clone()))?;
    let t = if app.timeline.open { app.timeline.t } else { 0.0 };
    if let Some((l, r, k, d)) = &app.timeline.controls_cache
        && same_layers(l, &base.layers)
        && Arc::ptr_eq(r, &rest)
        && *k == t.to_bits()
    {
        return Some(d.clone());
    }
    let mut out = (*base).clone();
    splinx_doc::clips::show_controls(&mut out, &rest, t);
    let out = Arc::new(out);
    app.timeline.controls_cache = Some((base.layers.clone(), rest, t.to_bits(), out.clone()));
    Some(out)
}

/// The label colours, a swatch each, and None.
fn label_menu(app: &mut SplinxApp, ui: &mut Ui, ids: &[u64], now: Option<Label>) {
    for l in Label::ALL {
        let [r, g, b] = l.rgb();
        let text = egui::RichText::new(format!("■  {}", label_name(l))).color(Color32::from_rgb(r, g, b));
        if ui.add(egui::Button::new(text).selected(now == Some(l))).clicked() {
            crate::menus::invoke(app, "anim.switches", json!({"ids": ids, "label": l.name()}));
            ui.close();
        }
    }
    ui.separator();
    if ui.add_enabled(now.is_some(), egui::Button::new(tl!("None"))).clicked() {
        crate::menus::invoke(app, "anim.switches", json!({"ids": ids, "label": null}));
        ui.close();
    }
}

fn label_name(l: Label) -> &'static str {
    match l {
        Label::Red => tl!("Red"),
        Label::Orange => tl!("Orange"),
        Label::Yellow => tl!("Yellow"),
        Label::Green => tl!("Green"),
        Label::Teal => tl!("Teal"),
        Label::Blue => tl!("Blue"),
        Label::Purple => tl!("Purple"),
        Label::Pink => tl!("Pink"),
    }
}

fn label_color(l: Label) -> Color32 {
    let [r, g, b] = l.rgb();
    Color32::from_rgb(r, g, b)
}

fn cache_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if let Some(v) = p.get("on") {
        app.timeline.frames.on = v.as_bool().ok_or("on must be true or false")?;
        if !app.timeline.frames.on {
            app.timeline.frames.clear();
        }
    }
    if let Some(v) = p.get("budget") {
        let mb = v.as_f64().filter(|m| (16.0..=16384.0).contains(m)).ok_or("budget: 16–16384 MB")?;
        app.timeline.frames.budget = (mb * 1048576.0) as usize;
    }
    if p.get("clear").and_then(Value::as_bool) == Some(true) {
        app.timeline.frames.clear();
    }
    Ok(cache_status(app))
}

/// The frame cache's state for `timeline.cache` and `timeline.status`: on, the frames held (as stretches of
/// seconds), how many, the memory they take and the budget.
fn cache_status(app: &SplinxApp) -> Value {
    let fps = rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| a.fps)).unwrap_or(30.0);
    let (n, bytes) = app.timeline.frames.size();
    let runs: Vec<[f64; 2]> = cached_runs(app.timeline.frames.cached()).into_iter().map(|(a, b)| [a as f64 / fps, b as f64 / fps]).collect();
    json!({"on": app.timeline.frames.on, "frames": n, "ranges": runs, "mb": (bytes as f64 / 1048576.0 * 10.0).round() / 10.0, "budget": app.timeline.frames.budget / 1048576})
}

/// Consecutive frame numbers as (first, last) stretches.
fn cached_runs(frames: impl Iterator<Item = i64>) -> Vec<(i64, i64)> {
    let mut runs: Vec<(i64, i64)> = vec![];
    for k in frames {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == k => r.1 = k,
            _ => runs.push((k, k)),
        }
    }
    runs
}

/// What the frame cache draws for: the document at rest, the canvas's view and settings, the frame rate. `None`
/// when the canvas doesn't show plain frames (closed, nothing moves, solo, through the camera).
pub fn cache_source(app: &SplinxApp, key: &crate::CacheKey) -> Option<(crate::frame_cache::Source, Arc<Document>)> {
    let tl = &app.timeline;
    if !tl.open || !tl.frames.on || tl.through_camera || key.compare {
        return None;
    }
    let rest = rest_doc(app)?;
    let anim = rest.animation.as_deref().filter(|a| a.moves() && a.switches.iter().all(|s| !s.solo))?;
    let view = crate::CacheKey { revision: 0, anim: 0, refine: 0, ..key.clone() };
    Some((crate::frame_cache::Source { rest: Arc::as_ptr(&rest) as usize, view, fps_bits: anim.fps.to_bits() }, rest.clone()))
}

/// The cached picture of the frame at the playhead, if there is one (while the Timeline shows plain frames).
pub fn cached_frame(app: &mut SplinxApp, key: &crate::CacheKey) -> Option<Arc<splinx_render::Rendered>> {
    app.timeline.frames.poll();
    let (src, rest) = cache_source(app, key)?;
    let a = rest.animation.as_deref()?;
    let k = (a.time(app.timeline.t) * a.fps).round() as i64;
    app.timeline.frames.get(&src, k)
}

/// Keep the frame cache drawing ahead of the playhead over the work area, for the canvas's view.
pub fn fill_cache(
    app: &mut SplinxApp,
    ctx: &egui::Context,
    key: &crate::CacheKey,
    view: splinx_geom::Affine,
    opts: splinx_render::RenderOptions,
    size: (u32, u32),
) {
    let Some((src, rest)) = cache_source(app, key) else { return };
    let Some(a) = rest.animation.as_deref() else { return };
    let (range, fps, now) = (a.range(), a.fps, a.time(app.timeline.t));
    app.timeline.frames.fill(ctx, src, rest.clone(), fps, range, now, size, view, opts);
}

/// The rows the Timeline shows for objects `shown`: each object, then its tracks; shy objects left out while Hide
/// Shy Objects is on; with a search, the objects whose name holds it (all their rows) and the properties whose
/// name does (under their object).
fn rows_for(anim: &Animation, doc: &Document, shown: &[NodeId], search: Option<&str>) -> Vec<(NodeId, Option<Prop>)> {
    let needle = search.map(str::trim).filter(|q| !q.is_empty()).map(str::to_lowercase);
    let mut rows: Vec<(NodeId, Option<Prop>)> = vec![];
    for n in shown {
        if anim.hide_shy && anim.switches(*n).shy {
            continue;
        }
        let props = anim.tracks.iter().filter(|tr| tr.node == *n).map(|tr| tr.prop.clone());
        match &needle {
            None => {
                rows.push((*n, None));
                rows.extend(props.map(|p| (*n, Some(p))));
            }
            Some(q) => {
                let name = doc.node(*n).and_then(|nd| nd.name.clone()).unwrap_or_else(|| format!("Object {}", n.0));
                let all = name.to_lowercase().contains(q.as_str());
                let hits: Vec<Prop> = props.filter(|p| all || label(p).to_lowercase().contains(q.as_str())).collect();
                if all || !hits.is_empty() {
                    rows.push((*n, None));
                    rows.extend(hits.into_iter().map(|p| (*n, Some(p))));
                }
            }
        }
    }
    rows
}

/// The canvas picture with objects soloed (a view only): every object neither soloed nor holding one hidden.
/// `None` when the Timeline is closed or nothing is soloed.
pub fn solo(app: &mut SplinxApp, shown: Option<Arc<Document>>) -> Option<Arc<Document>> {
    if !app.timeline.open {
        return shown;
    }
    let base = shown.clone().or_else(|| app.session.active().map(|s| s.doc.clone()))?;
    let anim = rest_doc(app).and_then(|d| d.animation.as_deref().cloned());
    let Some(anim) = anim.filter(|a| a.switches.iter().any(|s| s.solo)) else { return shown };
    // the picture's layers (kept with it) and the solo set name it: a still frame keeps its preview
    let key = anim.soloed().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, n| (h ^ n.0).wrapping_mul(0x100_0000_01b3));
    if let Some((k, l, d)) = &app.timeline.solo_cache
        && *k == key
        && same_layers(l, &base.layers)
    {
        return Some(d.clone());
    }
    let mut out = (*base).clone();
    anim.solo_view(&mut out);
    let out = Arc::new(out);
    app.timeline.solo_cache = Some((key, base.layers.clone(), out.clone()));
    Some(out)
}

/// Remove the selected keys (one undo step).
fn delete_selected(app: &mut SplinxApp) {
    let cmds: Vec<Value> =
        app.timeline.keys.iter().map(|(n, p, t)| json!({"command": "anim.removeKey", "params": {"ids": [n.0], "prop": p.name(), "t": t}})).collect();
    if !cmds.is_empty() {
        crate::menus::invoke(app, "command.batch", json!({"commands": cmds}));
    }
    app.timeline.keys.clear();
    app.timeline.selected = None;
}

/// A key's menu below its eases: copy and paste, the keyframe assistants and delete, on the selected keys.
fn key_menu(app: &mut SplinxApp, ui: &mut Ui) {
    let sel = app.timeline.keys.clone();
    let n = sel.len();
    if ui.add(egui::Button::new(tl!("Copy Keyframes")).shortcut_text("⌘C")).clicked() {
        crate::menus::invoke(app, "timeline.copyKeys", json!({}));
        ui.close();
    }
    if ui.add_enabled(app.session.key_clip.is_some(), egui::Button::new(tl!("Paste Keyframes at Playhead")).shortcut_text("⌘V")).clicked() {
        crate::menus::invoke(app, "timeline.pasteKeys", json!({}));
        ui.close();
    }
    ui.separator();
    // two keys of one property at least
    let reversible = sel.iter().any(|(a, b, _)| sel.iter().filter(|(c, d, _)| c == a && d == b).count() >= 2);
    if ui
        .add_enabled(reversible, egui::Button::new(tl!("Time-Reverse Keyframes")))
        .on_hover_text(tl!("Play the selected keys backwards: their times mirrored within their span, each stretch's ease turned round"))
        .clicked()
    {
        crate::menus::invoke(app, "anim.timeReverse", json!({"keys": keys_json(&sel)}));
        ui.close();
    }
    let scales: Vec<&(NodeId, Prop, f64)> = sel.iter().filter(|(_, p, _)| matches!(p, Prop::Scale | Prop::ScaleX | Prop::ScaleY)).collect();
    if let [(id, p, a), (id2, p2, b), ..] = scales.as_slice()
        && id == id2
        && p == p2
        && ui
            .button(tl!("Exponential Scale"))
            .on_hover_text(tl!("Scale between the two keys by equal ratios in equal times: a steady zoom instead of one that slows down"))
            .clicked()
    {
        let (from, to) = (a.min(*b), a.max(*b));
        crate::menus::invoke(app, "anim.exponentialScale", json!({"ids": [id.0], "prop": p.name(), "from": from, "to": to}));
        ui.close();
    }
    // speed through the keys: auto-Bézier, or typed in the graph editor
    let numeric = |p: &Prop| !(p.is_color() || p.is_shape() || *p == Prop::Text);
    if ui
        .add_enabled(sel.iter().any(|(_, p, _)| numeric(p)), egui::Button::new(tl!("Auto Bézier")))
        .on_hover_text(tl!("The motion passes through the selected keys without stopping: each gets the speed from the key before to the key after"))
        .clicked()
    {
        let steps: Vec<serde_json::Value> = sel
            .iter()
            .filter(|(_, p, _)| numeric(p))
            .map(|(id, p, t)| json!({"command": "anim.autoBezier", "params": {"ids": [id.0], "prop": p.name(), "t": t}}))
            .collect();
        crate::menus::invoke(app, "command.batch", json!({"commands": steps}));
        ui.close();
    }
    if let [(id, p, t)] = sel.as_slice()
        && numeric(p)
        && ui
            .button(tl!("Keyframe Velocity…"))
            .on_hover_text(tl!("Type the speed and influence on each side of the key, in the graph editor"))
            .clicked()
    {
        app.timeline.graph.on = true;
        app.timeline.graph.focus = Some((*id, p.clone()));
        app.timeline.graph.selected = Some(*t);
        ui.close();
    }
    ui.separator();
    let label = if n > 1 { format!("{} ({n})", tl!("Delete Keyframes")) } else { tl!("Delete Keyframe").to_string() };
    if ui.button(label).clicked() {
        delete_selected(app);
        ui.close();
    }
}

/// Where Copy and Paste go while the Timeline is under the pointer: its keys.
pub fn redirect(app: &SplinxApp, id: &str) -> Option<&'static str> {
    let tl = &app.timeline;
    if !tl.open || !tl.hovered {
        return None;
    }
    match id {
        "edit.copy" if !tl.keys.is_empty() => Some("timeline.copyKeys"),
        "edit.paste" if app.session.key_clip.is_some() => Some("timeline.pasteKeys"),
        _ => None,
    }
}

/// What a dragged time snaps to: every key (but those dragged: `skip` says which), every marker
/// and spoken word, the playhead (unless it is what is dragged), the work area's ends, the start and the end.
fn snap_targets(anim: &Animation, playhead: Option<f64>, skip: &dyn Fn(NodeId, &Prop, f64) -> bool) -> Vec<f64> {
    let mut out: Vec<f64> = vec![0.0, anim.duration];
    for tr in &anim.tracks {
        for k in &tr.keys {
            if skip(tr.node, &tr.prop, k.t) {
                continue;
            }
            out.push(k.t);
        }
    }
    out.extend(anim.markers.iter().map(|m| m.t));
    out.extend(playhead);
    if let Some([a, b]) = anim.work_area {
        out.extend([a, b]);
    }
    out
}

impl Timeline {
    pub fn playing(&self) -> bool {
        self.playing.is_some()
    }
}

/// The document as the canvas should show it: at the playhead while the Timeline is open and it has keys.
pub fn frame(app: &mut SplinxApp, doc: &Arc<Document>, uid: u64, revision: u64) -> Option<Arc<Document>> {
    let tl = &mut app.timeline;
    // shown again: closing it (by its ✕ too) puts the rest pose back
    if tl.open {
        tl.keep_frame = false;
    }
    // posed: the document is already at the playhead
    if !(tl.open || tl.keep_frame) || tl.posed.is_some() {
        return None;
    }
    let a = doc.animation.as_deref().filter(|a| a.moves() || !doc.clips.is_empty())?;
    let t = a.time(tl.t);
    // a key being dragged shows where it goes
    let preview;
    let anim = if let Some((_, _, from, to)) = &tl.dragging {
        let mut moved = a.clone();
        let refs: Vec<splinx_engine::cmd::anim_keys::KeyRef> =
            moving_keys(tl).into_iter().map(|(id, prop, t)| splinx_engine::cmd::anim_keys::KeyRef { id, prop, t }).collect();
        splinx_engine::cmd::anim_keys::shift(&mut moved, &refs, to - from);
        preview = moved;
        &preview
    } else {
        a
    };
    let key = (uid, revision, t.to_bits() ^ u64::from(tl.dragging.is_some()) ^ (u64::from(tl.through_camera) << 1));
    if let Some((k, f)) = &tl.cache
        && *k == key
        && tl.dragging.is_none()
    {
        return Some(f.clone());
    }
    // playing while the render thread is still drawing the last frame, and drawing is the slower step: posing another
    // now would be thrown away (only the newest job is drawn) and would hold up this frame; the next one is posed
    // when the thread is free
    if tl.playing.is_some()
        && tl.clock.skip_pose(app.canvas.last_ms)
        && app.canvas.worker.as_ref().is_some_and(|w| w.pending.is_some())
        && let Some(((u, r, _), f)) = &tl.cache
        && (*u, *r) == (uid, revision)
    {
        return Some(f.clone());
    }
    let camera = app.timeline.through_camera && anim.camera.is_some();
    app.poses.camera = camera;
    let t0 = crate::now_ms();
    let mut posed = app.poses.pose(anim, doc, t).doc;
    if app.timeline.playing.is_some() {
        app.timeline.clock.posed(crate::now_ms() - t0);
    }
    if camera {
        clip_to_artboard(&mut posed, anim);
    }
    let f = Arc::new(posed);
    app.timeline.cache = Some((key, f.clone()));
    Some(f)
}

/// Through the camera the canvas shows what a rendered frame does: each layer's art clipped to the camera's
/// artboard (display only: the frame is never edited).
fn clip_to_artboard(doc: &mut Document, anim: &Animation) {
    let Some(rig) = anim.camera.as_ref() else { return };
    let r = splinx_geom::Rect::new(rig.rest[0], rig.rest[1], rig.rest[2], rig.rest[3]);
    for (k, layer) in doc.layers.iter_mut().enumerate() {
        let layer = Arc::make_mut(layer);
        let Some(children) = layer.children_mut() else { continue };
        let art = std::mem::take(children);
        // ids no document uses: these two nodes live only in this frame
        let base = u64::MAX - 2 * k as u64;
        let mut mask = splinx_doc::Node::path(
            NodeId(base),
            splinx_geom::shapes::rectangle(r),
            splinx_doc::Appearance::basic(splinx_color::Paint::None, splinx_color::Paint::None, 0.0),
        );
        if let splinx_doc::NodeKind::Path { clipping, .. } = &mut mask.kind {
            *clipping = true;
        }
        let mut kids = vec![Arc::new(mask)];
        kids.extend(art);
        children.push(Arc::new(splinx_doc::Node::new(NodeId(base - 1), splinx_doc::NodeKind::Group { children: kids, clip: true })));
    }
}

/// Is a timeline playing on the play clock ([`crate::play_clock`]): the Timeline's, or the Script panel's frames?
/// The canvas then tells the clock when each picture reaches the screen.
pub fn clocked(app: &SplinxApp) -> bool {
    app.timeline.playing() || app.script.timeline.playing.is_some()
}

/// Each frame: move the playhead while playing.
///
/// The playhead is where the picture should be when it reaches the screen: the clock (the sound heard, else the
/// wall clock) plus the lead the frames take to get there ([`crate::play_clock`]). Stopping at the end or at a
/// line's end follows the clock, so the sound isn't cut short.
pub fn tick(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some((since, from)) = app.timeline.playing else { return };
    let ((wa, wb), looping) =
        app.session.active().and_then(|s| s.doc.animation.as_deref().map(|a| (a.range(), a.looping))).unwrap_or(((0.0, 5.0), false));
    let now = crate::now_ms();
    app.timeline.clock.tick(now);
    // with sound the audio is the clock (the sample heard); after it, the wall clock from the last place heard
    let t = match crate::timeline_sound::position(app, now) {
        Some(heard) => {
            app.timeline.playing = Some((now, heard));
            heard
        }
        None => from + (now - since) / 1000.0,
    };
    // a narration line played on its own: up to its end
    if let Some(stop) = app.narration.audio.stop_at.filter(|s| t >= *s) {
        app.timeline.t = stop.min(wb);
        app.timeline.playing = None;
        app.narration.audio.stop_at = None;
        crate::timeline_sound::stop(app);
        return;
    }
    // within the work area (the whole timeline without one)
    if t >= wb && !looping {
        app.timeline.t = wb;
        app.timeline.playing = None;
        crate::timeline_sound::stop(app);
    } else {
        let wrapped = if looping { wa + (t - wa).rem_euclid((wb - wa).max(1e-3)) } else { t };
        if wrapped + 1e-6 < t {
            // looped round: the sound starts over with the picture
            app.timeline.playing = Some((now, wrapped));
            crate::timeline_sound::stop(app);
            crate::timeline_sound::start(app, wrapped);
        }
        app.timeline.heard = wrapped;
        let ahead = wrapped + app.timeline.clock.lead();
        app.timeline.t = if looping && ahead >= wb { wa + (ahead - wa).rem_euclid((wb - wa).max(1e-3)) } else { ahead.min(wb) };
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
    if !anim.moves() && !record {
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
    // effects added, removed or changed while posed (Effect menu, Appearance panel) reach the rest pose too
    if a.appearance.effects != b.appearance.effects {
        r.appearance.effects = a.appearance.effects.clone();
    }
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
    // a narration line played on its own stops at its end; any other play or pause forgets that end
    app.narration.audio.stop_at = None;
    let (from, to) = app.session.active().and_then(|s| s.doc.animation.as_deref().map(Animation::range)).unwrap_or((0.0, 5.0));
    if on {
        // from the start (of the work area) again when at its end or outside it
        if app.timeline.t >= to - 1e-6 || app.timeline.t < from - 1e-6 {
            app.timeline.t = from;
        }
        app.timeline.open = true;
        app.timeline.playing = Some((crate::now_ms(), app.timeline.t));
        app.timeline.clock.start(crate::now_ms());
        app.timeline.heard = app.timeline.t;
        crate::timeline_sound::start(app, app.timeline.t);
    } else {
        // paused where the sound stopped, not where the picture was heading
        if app.timeline.playing.take().is_some() {
            app.timeline.t = app.timeline.heard.clamp(from.min(app.timeline.t), app.timeline.t);
        }
        crate::timeline_sound::stop(app);
    }
}

fn seek(app: &mut SplinxApp, t: f64) {
    unpose(app);
    app.timeline.t = t.max(0.0);
    app.timeline.heard = app.timeline.t;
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

/// The playhead moved to `t` from elsewhere (the narration tracks' ruler): dragged (`scrub`) as on the ruler, else a
/// plain seek.
pub(crate) fn scrub_to(app: &mut SplinxApp, t: f64, scrub_it: bool) {
    if scrub_it { scrub(app, t) } else { seek(app, t) }
}

/// Onion skin's settings (right-click its switch): ghosts before and after, frames apart, tint, fade.
fn onion_menu(app: &mut SplinxApp, ui: &mut Ui) {
    let mut o = app.timeline.onion;
    let mut changed = false;
    for (label, v, hi) in [(tl!("Before"), &mut o.before, 10), (tl!("After"), &mut o.after, 10), (tl!("Frames apart"), &mut o.step, 60)] {
        ui.horizontal(|ui| {
            ui.label(label);
            changed |= ui.add(egui::DragValue::new(v).range(if hi == 60 { 1 } else { 0 }..=hi).speed(0.1)).changed();
        });
    }
    changed |= ui.checkbox(&mut o.tint, tl!("Tint: past blue, future green")).changed();
    changed |= ui.checkbox(&mut o.fade, tl!("Fainter with distance")).changed();
    if changed {
        crate::menus::invoke(
            app,
            "timeline.onion",
            json!({"on": true, "before": o.before, "after": o.after, "step": o.step, "tint": o.tint, "fade": o.fade}),
        );
    }
}

/// `timeline.onion`: onion skin on or off, and its settings.
fn onion_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let o = &mut app.timeline.onion;
    let num = |k: &str, lo: u64, hi: u64| -> Result<Option<u32>, String> {
        p.get(k).map(|v| v.as_u64().filter(|n| (lo..=hi).contains(n)).map(|n| n as u32).ok_or_else(|| format!("{k}: {lo}–{hi}"))).transpose()
    };
    if let Some(n) = num("before", 0, 10)? {
        o.before = n;
    }
    if let Some(n) = num("after", 0, 10)? {
        o.after = n;
    }
    if let Some(n) = num("step", 1, 60)? {
        o.step = n;
    }
    for (k, slot) in [("tint", &mut o.tint), ("fade", &mut o.fade)] {
        if let Some(b) = p.get(k).and_then(Value::as_bool) {
            *slot = b;
        }
    }
    let settings = ["before", "after", "step", "tint", "fade"].iter().any(|k| p.get(*k).is_some());
    // settings alone leave it as it is; on/off toggles when omitted
    app.timeline.onion_on = match p.get("on").and_then(Value::as_bool) {
        Some(b) => b,
        None if settings => app.timeline.onion_on,
        None => !app.timeline.onion_on,
    };
    let o = app.timeline.onion;
    Ok(json!({"on": app.timeline.onion_on, "before": o.before, "after": o.after, "step": o.step, "tint": o.tint, "fade": o.fade}))
}

/// The `timeline.*` commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let flag = |cur: bool| p.get("on").and_then(Value::as_bool).unwrap_or(!cur);
    Some(match id {
        "timeline.show" => {
            app.timeline.open = flag(app.timeline.open);
            // hidden with keep: the canvas goes on showing the playhead's frame (screenshots without the strip)
            app.timeline.keep_frame = !app.timeline.open && p.get("keep").and_then(Value::as_bool).unwrap_or(false);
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
        "timeline.view" => {
            let (duration, fps) = rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| (a.duration, a.fps))).unwrap_or((5.0, 30.0));
            let num = |k: &str| p.get(k).and_then(Value::as_f64);
            if p.get("fit").and_then(Value::as_bool) == Some(true) {
                app.timeline.view = None;
                app.timeline.row_scroll = 0.0;
            } else if num("from").is_some() || num("to").is_some() {
                let (s0, sp) = app.timeline.view.unwrap_or((0.0, duration));
                let (a, b) = (num("from").unwrap_or(s0), num("to").unwrap_or(s0 + sp));
                if !(a.is_finite() && b.is_finite() && b > a) {
                    return Some(Err("from and to are times in seconds, from < to".into()));
                }
                app.timeline.view = Some(clamp_view((a, b - a), duration, fps));
            }
            if let Some(r) = num("row") {
                app.timeline.row_scroll = (r.max(0.0) as f32).floor() * ROW;
            }
            app.timeline.open = true;
            let (a, sp) = clamp_view(app.timeline.view.unwrap_or((0.0, duration)), duration, fps);
            Ok(json!({"from": a, "to": a + sp, "fit": app.timeline.view.is_none(), "row": (app.timeline.row_scroll / ROW) as u64}))
        }
        "timeline.selectKeys" => {
            let anim = rest_doc(app).and_then(|d| d.animation.as_deref().cloned()).unwrap_or_default();
            let add = p.get("add").and_then(Value::as_bool).unwrap_or(false);
            let mut keys = if add { app.timeline.keys.clone() } else { vec![] };
            if p.get("all").and_then(Value::as_bool) == Some(true) {
                for tr in &anim.tracks {
                    keys.extend(tr.keys.iter().map(|k| (tr.node, tr.prop.clone(), k.t)));
                }
            }
            for k in p.get("keys").and_then(Value::as_array).into_iter().flatten() {
                let (Some(id), Some(prop), Some(t)) = (
                    k.get("id").and_then(Value::as_u64).map(NodeId),
                    k.get("prop").and_then(Value::as_str).and_then(Prop::parse),
                    k.get("t").and_then(Value::as_f64),
                ) else {
                    return Some(Err("keys: [{id, prop, t}]".into()));
                };
                let Some(kt) = anim.track(id, &prop).and_then(|tr| tr.keys.iter().find(|kk| (kk.t - t).abs() < 1e-4)).map(|kk| kk.t) else {
                    return Some(Err(format!("object {} has no {} key at {t} s", id.0, prop.name())));
                };
                if !in_keys(&keys, id, &prop, kt) {
                    keys.push((id, prop, kt));
                }
            }
            app.timeline.open = true;
            app.timeline.selected = keys.last().cloned();
            app.timeline.keys = keys;
            Ok(json!({"selected": app.timeline.keys.len(), "keys": keys_json(&app.timeline.keys)}))
        }
        "timeline.copyKeys" => {
            let keys = app.timeline.keys.clone();
            if keys.is_empty() {
                return Some(Err("no keys selected on the Timeline".into()));
            }
            app.run("anim.copyKeys", json!({"keys": keys_json(&keys)}))
        }
        "timeline.pasteKeys" => {
            let now = rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| a.time(app.timeline.t))).unwrap_or(app.timeline.t);
            unpose(app);
            let r = app.run("anim.pasteKeys", json!({"t": now}));
            if let Ok(v) = &r {
                // the pasted keys become the selection
                app.timeline.keys = v["keys"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| Some((NodeId(k["id"].as_u64()?), Prop::parse(k["prop"].as_str()?)?, k["t"].as_f64()?)))
                    .collect();
                app.timeline.selected = app.timeline.keys.last().cloned();
            }
            r
        }
        "timeline.camera" => {
            app.timeline.through_camera = flag(app.timeline.through_camera);
            Ok(json!(app.timeline.through_camera))
        }
        "timeline.onion" => onion_command(app, p),
        "timeline.sketch" => {
            let on = flag(app.timeline.sketch.is_some());
            app.timeline.sketch = None;
            if on {
                let sel: Vec<NodeId> = app.session.active().map(|s| s.selection.objects.to_vec()).unwrap_or_default();
                let [id] = sel.as_slice() else { return Some(Err("select one object to sketch its motion".into())) };
                app.timeline.open = true;
                app.timeline.sketch = Some(Sketch { id: *id, points: vec![] });
            }
            Ok(json!(on))
        }
        "timeline.snap" => {
            app.timeline.no_snap = !flag(!app.timeline.no_snap);
            Ok(json!(!app.timeline.no_snap))
        }
        "timeline.cache" => cache_command(app, p),
        "timeline.search" => match p.get("text") {
            Some(Value::String(q)) => {
                app.timeline.open = true;
                app.timeline.row_scroll = 0.0;
                app.timeline.search = Some(q.clone());
                Ok(json!({"text": q}))
            }
            Some(Value::Null) => {
                app.timeline.search = None;
                Ok(json!({"text": null}))
            }
            None => Ok(json!({"text": app.timeline.search})),
            Some(_) => Err("text: the words to look for, or null to close the search".into()),
        },
        "timeline.status" => {
            let sound: Vec<&str> = crate::timeline_sound::lanes(app).iter().map(|tr| tr.id()).collect();
            let anim = rest_doc(app).and_then(|d| d.animation.as_deref().cloned()).unwrap_or_default();
            let (a, sp) = clamp_view(app.timeline.view.unwrap_or((0.0, anim.duration)), anim.duration, anim.fps);
            Ok(json!({
                "view": [a, a + sp],
                "keys": keys_json(&app.timeline.keys),
                "snap": !app.timeline.no_snap,
                "workArea": anim.work_area,
                "open": app.timeline.open,
                "t": app.timeline.t,
                "playing": app.timeline.playing.is_some(),
                "record": app.timeline.record,
                "sound": sound,
                "audioClock": app.narration.audio.keyframes && app.narration.audio.driving,
                "leadMs": (app.timeline.clock.lead() * 1000.0).round(),
                "cached": app.timeline.frames.size().0,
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
        Prop::Control { name } => format!("{} {name}", tl!("Control:")),
        Prop::Along => "Along path (%)".into(),
        Prop::Path => tl!("Shape").to_string(),
        Prop::MaskPath => tl!("Mask shape").to_string(),
        Prop::Text => tl!("Text").to_string(),
        Prop::Latex => tl!("Equation steps").to_string(),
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
    let rows = rows_for(&anim, &doc, &shown, app.timeline.search.as_deref());
    // at most MAX_ROWS show; the rest scroll
    let visible = rows.len().clamp(1, MAX_ROWS);
    let max_scroll = ROW * rows.len().saturating_sub(MAX_ROWS) as f32;
    app.timeline.row_scroll = app.timeline.row_scroll.clamp(0.0, max_scroll);
    let t = Tokens::get(ui.ctx());
    let sound = crate::timeline_sound::lanes(app).len() as f32 * crate::timeline_sound::LANE;
    let mut height = 34.0 + RULER + ROW * visible as f32 + sound + 8.0;
    if app.timeline.graph.on {
        height = height.max(230.0);
    }
    app.timeline.hovered = false;
    egui::Panel::bottom("timeline").exact_size(height).frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border))).show(ui, |ui| {
        app.timeline.hovered = ui.ui_contains_pointer();
        header(app, ui, &anim, &doc, &selected);
        if app.timeline.graph.on {
            let rest = rest_doc(app).unwrap_or_else(|| doc.clone());
            crate::graph_editor::show(app, ui, &anim, &rest, &rows, LABELS);
        } else {
            body(app, ui, &anim, &doc, &rows);
        }
    });
    expression_window(app, ui.ctx(), height);
    rename_window(app, ui.ctx());
    preset_window(app, ui.ctx());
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
    let start = if prop == Prop::Text {
        "{value}"
    } else if prop.is_color() {
        "mix(value, \"#E8590C\", linear(t, 0, 1, 0, 1))"
    } else {
        "value"
    };
    let text = ids.first().and_then(|n| anim.track(*n, &prop)).and_then(|tr| tr.expr.clone()).unwrap_or_else(|| start.into());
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
            if ed.prop == Prop::Text {
                // a text template: numbers in braces
                match splinx_doc::textexpr::Template::compile(&ed.text) {
                    Ok(_) => ui.label(egui::RichText::new(tl!("✓ valid")).size(11.0).color(t.text_dim)),
                    Err(e) => ui.label(egui::RichText::new(e).size(11.0).color(t.error)),
                };
            } else if ed.prop.is_color() {
                // a colour: "#rrggbb", value, mix(a, b, u), rgb(r, g, b)
                match splinx_doc::colorexpr::ColorExpr::compile(&ed.text) {
                    Ok(_) => ui.label(egui::RichText::new(tl!("✓ valid")).size(11.0).color(t.text_dim)),
                    Err(e) => ui.label(egui::RichText::new(e.describe(&ed.text)).size(11.0).color(t.error)),
                };
            } else {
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
            }
            if let Some(e) = &ed.error {
                ui.label(egui::RichText::new(e).size(11.0).color(t.error));
            }
            if ed.prop.is_color() {
                ui.label(
                    egui::RichText::new(tl!(
                        "\"#rrggbb\", value (the keyed colour) · mix(a, b, u): a to b a share u of the way · rgb(r, g, b) · numbers as in any expression: since('word'), linear(…), easeExpoOut(…)"
                    ))
                    .size(10.5)
                    .color(t.text_dim),
                );
            }
            ui.label(
                egui::RichText::new(tl!(
                    "t, value (the keyed value), frame, fps, duration · sin, cos, linear(t, t0, t1, a, b), ease(…), wiggle(freq, amp), noise(x), random(seed), loop('cycle'), valueAt(t), prop(id, 'x'), amp('music', 0.1)"
                ))
                .size(10.5)
                .color(t.text_dim),
            );
            ui.horizontal(|ui| {
                let ids: Vec<u64> = ed.ids.iter().map(|n| n.0).collect();
                if ui.button(tl!("Apply")).clicked() {
                    // amp() reads the sound's levels: measured now when the animation has none yet
                    let measured = rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| !a.levels.is_empty())).unwrap_or(false);
                    if ed.text.contains("amp(") && !measured {
                        let _ = app.run("anim.audioEnvelope", json!({}));
                    }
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
            // a whole motion at once: a preset from the playhead on
            let ids: Vec<NodeId> = selected.to_vec();
            ui.menu_button(tl!("Animation Preset"), |ui| preset_menu(app, ui, &ids, now));
            ui.menu_button(tl!("Document Camera"), |ui| camera_menu(app, ui, &ids, now));
            if ui
                .add_enabled(ids.len() == 1, egui::Button::new(tl!("Motion Sketch")))
                .on_hover_text(tl!("Drag on the canvas to draw the object's path while the Timeline plays; it becomes position keys"))
                .clicked()
            {
                crate::menus::invoke(app, "timeline.sketch", json!({"on": true}));
                ui.close();
            }
            ui.separator();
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
            // a clip instance's controls (Object › Clip Controls…)
            let controls: Vec<String> = selected
                .first()
                .and_then(|id| doc.clip_of(doc.node(*id)?))
                .map(|c| c.controls.iter().map(|x| x.name.clone()).collect())
                .unwrap_or_default();
            if !controls.is_empty() {
                ui.separator();
                for name in controls {
                    if ui.button(format!("{} {name}", tl!("Control:"))).clicked() {
                        crate::menus::invoke(app, "anim.setKey", json!({"prop": format!("control:{name}"), "t": now}));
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
            for (name, lab) in PROPS.iter() {
                if ui.button(tl!(lab)).clicked()
                    && let Some(p) = Prop::parse(name)
                {
                    open_expression(app, anim, selected.to_vec(), p);
                    ui.close();
                }
            }
            // text: a template with numbers in braces (counters)
            let fx: Vec<(String, String)> = effect_props(doc, selected);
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
        // the hint only where it has room (the right-hand buttons come after)
        if !enabled && ui.available_width() > 420.0 {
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
            // Export… gives way when the strip is too narrow for it (File › Export has it too)
            if anim.moves()
                && ui.available_width() > 80.0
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

fn body(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, doc: &Document, rows: &[(NodeId, Option<Prop>)]) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    let area = Rect::from_min_max(pos2(full.left() + LABELS, full.top()), pos2(full.right() - 14.0, full.bottom() - 4.0));
    let duration = anim.duration.max(1e-3);
    // Cmd + scroll zooms the time axis about the pointer, scrolling moves the rows or pans
    navigate(app, ui, full, area, anim, rows.len());
    let ax = Axis::new(area.left(), area.width(), app.timeline.view, duration, anim.fps);
    let x_of = |s: f64| ax.x(s);
    let t_of = |x: f32| ax.t(x);
    // snapping (Shift held: the other way round)
    let snapping = app.timeline.no_snap == ui.input(|i| i.modifiers.shift);
    let reach = ax.per_point() * f64::from(SNAP_REACH);
    let fps = anim.fps;
    let snap_t = |time: f64, targets: &[f64]| if snapping { snap_to(time, targets, reach, fps) } else { (snap(time, fps), None) };
    // where a drag snapped this frame: a line is drawn there
    let mut guide: Option<f64> = None;
    let painter = ui.painter_at(full);
    // what lies on the time axis is clipped to it (a zoomed view has keys beyond its ends)
    let span_clip = Rect::from_min_max(pos2(area.left() - 7.0, full.top()), pos2(area.right() + 7.0, full.bottom()));
    let tp = painter.with_clip_rect(span_clip);
    let on_axis = |x: f32| x >= span_clip.left() && x <= span_clip.right();
    // the ruler: seconds, scrubbed by click and drag (pulled to a key or marker within reach)
    let ruler = Rect::from_min_size(pos2(area.left(), area.top()), vec2(area.width(), RULER));
    let rr = ui.interact(ruler, ui.id().with("timeline-ruler"), Sense::click_and_drag());
    if (rr.clicked() || rr.dragged())
        && let Some(p) = rr.interact_pointer_pos()
    {
        let raw = t_of(p.x);
        let pulled = if snapping && rr.dragged() { pull(raw, &snap_targets(anim, None, &|_, _, _| false), reach) } else { None };
        guide = pulled;
        let to = pulled.unwrap_or(raw);
        if rr.dragged() { scrub(app, to) } else { seek(app, to) }
    }
    let work = anim.work_area.map(|[a, b]| {
        let (a, b) = (a.min(duration), b.min(duration));
        match app.timeline.work_drag {
            Some((0, to)) => (to.min(b - 1e-3), b),
            Some((_, to)) => (a, to.max(a + 1e-3)),
            None => (a, b),
        }
    });
    rr.context_menu(|ui| {
        let now = anim.time(app.timeline.t);
        let (a, b) = work.unwrap_or((0.0, duration));
        if ui.add(egui::Button::new(tl!("Work Area Start at Playhead")).shortcut_text("B")).clicked() {
            set_work(app, now, if b > now + 1e-3 { b } else { duration });
            ui.close();
        }
        if ui.add(egui::Button::new(tl!("Work Area End at Playhead")).shortcut_text("N")).clicked() {
            set_work(app, if a < now - 1e-3 { a } else { 0.0 }, now);
            ui.close();
        }
        if ui.add_enabled(work.is_some(), egui::Button::new(tl!("Clear Work Area"))).clicked() {
            crate::menus::invoke(app, "anim.settings", json!({"workArea": null}));
            ui.close();
        }
        ui.separator();
        let on = app.timeline.frames.on;
        if ui
            .add(egui::Button::new(tl!("Draw Frames Ahead")).selected(on))
            .on_hover_text(tl!(
                "Render the frames of the work area in the background so they play at full speed; the green line on the ruler shows those ready"
            ))
            .clicked()
        {
            crate::menus::invoke(app, "timeline.cache", json!({"on": !on}));
            ui.close();
        }
        if ui.add_enabled(app.timeline.frames.size().0 > 0, egui::Button::new(tl!("Empty Frame Cache"))).clicked() {
            crate::menus::invoke(app, "timeline.cache", json!({"clear": true}));
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(app.timeline.view.is_some(), egui::Button::new(tl!("Show the Whole Timeline"))).clicked() {
            app.timeline.view = None;
            ui.close();
        }
    });
    painter.rect_filled(ruler, CornerRadius::ZERO, t.panel_darker);
    view_controls(app, ui, Rect::from_min_max(pos2(full.left() + 6.0, ruler.top()), pos2(area.left() - 6.0, ruler.bottom())), &ax, anim.hide_shy);
    // labels at least ~60 points apart, minor ticks between them (frames, when they are far enough apart)
    let pps = 1.0 / ax.per_point();
    let (major, minor) = ruler_step(pps, anim.fps);
    let first = (ax.start / minor).floor() as i64;
    let last = ((ax.start + ax.span) / minor).ceil() as i64;
    let per_major = (major / minor).round().max(1.0) as i64;
    for k in first..=last {
        let s = (k as f64 * minor * 1e6).round() / 1e6;
        if s > duration + 1e-9 || s < 0.0 {
            continue;
        }
        let x = x_of(s);
        if k % per_major == 0 {
            tp.line_segment([pos2(x, ruler.bottom() - 6.0), pos2(x, ruler.bottom())], Stroke::new(1.0, t.text_dim));
            tp.text(pos2(x + 3.0, ruler.top() + 2.0), Align2::LEFT_TOP, seconds_label(s, major), FontId::proportional(10.0), t.text_dim);
        } else {
            tp.line_segment([pos2(x, ruler.bottom() - 3.0), pos2(x, ruler.bottom())], Stroke::new(1.0, t.text_dim.gamma_multiply(0.6)));
        }
    }
    // the work area: a band along the ruler's top, its ends dragged (snapping), the time outside it dimmed below
    if let Some((a, b)) = work {
        let band = Rect::from_min_max(pos2(x_of(a), ruler.top()), pos2(x_of(b), ruler.top() + 4.0));
        tp.rect_filled(band, CornerRadius::same(1), t.accent.gamma_multiply(0.7));
        for (end, at) in [(0usize, a), (1, b)] {
            let x = x_of(at);
            if !on_axis(x) {
                continue;
            }
            let grip = Rect::from_center_size(pos2(x, ruler.top() + 6.0), vec2(9.0, 12.0));
            let resp = ui.interact(grip, ui.id().with(("work-area", end)), Sense::drag());
            let name = if end == 0 { "work area start" } else { "work area end" };
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, name));
            let hot = resp.hovered() || resp.dragged();
            tp.rect_filled(
                Rect::from_center_size(pos2(x, ruler.top() + 5.0), vec2(if hot { 5.0 } else { 3.0 }, 10.0)),
                CornerRadius::same(1),
                t.accent,
            );
            if resp.dragged()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let mut targets = snap_targets(anim, Some(app.timeline.t), &|_, _, _| false);
                targets.retain(|g| (g - at).abs() > 1e-6);
                let (to, hit) = snap_t(t_of(p.x), &targets);
                guide = hit;
                app.timeline.work_drag = Some((end, to));
            }
            if resp.drag_stopped()
                && let Some((e, to)) = app.timeline.work_drag.take()
            {
                let (na, nb) = if e == 0 { (to.min(b - 1e-3), b) } else { (a, to.max(a + 1e-3)) };
                set_work(app, na, nb);
            }
            let tip = if end == 0 {
                tl!("Work area start: drag it; B puts it at the playhead")
            } else {
                tl!("Work area end: drag it; N puts it at the playhead")
            };
            resp.on_hover_text(format!("{tip} · {at:.2} s"));
        }
    }
    // the cached frames: a green line along the ruler's foot
    if app.timeline.frames.on {
        let green = Color32::from_rgb(0x2B, 0x8A, 0x3E);
        for (a, b) in cached_runs(app.timeline.frames.cached()) {
            let (x0, x1) = (x_of(a as f64 / fps), x_of((b + 1) as f64 / fps).min(x_of(duration)));
            tp.line_segment([pos2(x0, ruler.bottom() - 1.5), pos2(x1.max(x0 + 1.0), ruler.bottom() - 1.5)], Stroke::new(3.0, green));
        }
    }
    // markers: a flag each, clicked to go there, dragged to move, right-clicked to rename or delete
    let mut marker_action: Option<Action> = None;
    // the narration's words: faint ticks along the ruler's foot, each dragged to where the recording says the word
    // (Alt: the rest of its line moves with it)
    let mut said: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    for (i, m) in anim.markers.iter().enumerate().filter(|(_, m)| m.word) {
        // which time the word is said, as since("word", n) counts
        let n = {
            let c = said.entry(m.name.to_lowercase()).or_insert(0);
            *c += 1;
            *c
        };
        let dragged = app.timeline.word_drag.filter(|(k, _)| *k == i).map(|d| d.1);
        let x = x_of(dragged.unwrap_or(m.t));
        if !on_axis(x) {
            continue;
        }
        let hit = Rect::from_min_max(pos2(x - 3.0, ruler.bottom() - 7.0), pos2(x + 3.0, ruler.bottom()));
        let resp = ui.interact(hit, ui.id().with(("word", i)), Sense::click_and_drag());
        let label = format!("word {} {n}", m.name);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone()));
        let (h, col) = if resp.hovered() || dragged.is_some() { (7.0, t.warning) } else { (3.0, t.text_dim.gamma_multiply(0.5)) };
        tp.line_segment([pos2(x, ruler.bottom() - h), pos2(x, ruler.bottom())], Stroke::new(1.0, col));
        if resp.clicked() {
            let mt = m.t;
            marker_action = Some(Box::new(move |app: &mut SplinxApp| seek(app, mt)));
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let mut targets = snap_targets(anim, Some(app.timeline.t), &|_, _, _| false);
            targets.retain(|g| (g - m.t).abs() > 1e-6);
            let (to, hit) = snap_t(t_of(p.x), &targets);
            guide = hit;
            app.timeline.word_drag = Some((i, to.max(0.0)));
        }
        if resp.drag_stopped()
            && let Some((_, to)) = app.timeline.word_drag.take()
        {
            let (name, ripple) = (m.name.clone(), ui.input(|inp| inp.modifiers.alt));
            marker_action = Some(Box::new(move |app: &mut SplinxApp| {
                crate::menus::invoke(app, "anim.marker.moveWord", json!({"name": name, "n": n, "t": to, "ripple": ripple}));
            }));
        }
        let shift = if m.shift != 0.0 { format!(" · moved {:+.2} s", m.shift) } else { String::new() };
        let name = m.name.clone();
        resp.on_hover_text(format!("{} · {:.2} s{shift}\n{}", m.name, m.t, tl!("Drag to move the word; with Alt the rest of its line moves too")))
            .context_menu(|ui| {
                if ui.add_enabled(m.shift != 0.0, egui::Button::new(tl!("Put Word Back"))).clicked() {
                    crate::menus::invoke(app, "anim.marker.moveWord", json!({"name": name, "n": n, "reset": true}));
                    ui.close();
                }
            });
    }
    for m in anim.markers.iter().filter(|m| !m.word) {
        let dragged = app.timeline.marker_drag.as_ref().filter(|(n, _)| *n == m.name).map(|d| d.1);
        let x = x_of(dragged.unwrap_or(m.t));
        if !on_axis(x) {
            continue;
        }
        let galley = painter.layout_no_wrap(m.name.clone(), FontId::proportional(10.0), t.text_strong);
        let flag = Rect::from_min_size(pos2(x, ruler.top() + 1.0), vec2(galley.size().x + 8.0, RULER - 6.0));
        let resp = ui.interact(flag.expand(2.0), ui.id().with(("marker", m.name.as_str())), Sense::click_and_drag());
        let label = m.name.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("marker {label}")));
        let fill = if resp.hovered() || dragged.is_some() { t.warning } else { t.warning.gamma_multiply(0.8) };
        // opaque, so the ruler's second labels never show through the name
        tp.rect_filled(flag, CornerRadius::same(2), t.panel_darker);
        tp.rect_filled(flag, CornerRadius::same(2), fill.gamma_multiply(0.25));
        tp.line_segment([pos2(x, ruler.top()), pos2(x, ruler.bottom())], Stroke::new(1.5, fill));
        tp.galley(pos2(x + 4.0, flag.center().y - galley.size().y / 2.0), galley, t.text_strong);
        let name = m.name.clone();
        if resp.clicked() {
            let mt = m.t;
            marker_action = Some(Box::new(move |app: &mut SplinxApp| seek(app, mt)));
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let mut targets = snap_targets(anim, Some(app.timeline.t), &|_, _, _| false);
            targets.retain(|g| (g - m.t).abs() > 1e-6);
            let (to, hit) = snap_t(t_of(p.x), &targets);
            guide = hit;
            app.timeline.marker_drag = Some((name.clone(), to));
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
    // the rows: at most MAX_ROWS, scrolled by whole rows
    let rows_rect = Rect::from_min_size(pos2(full.left(), ruler.bottom()), vec2(full.width(), ROW * rows.len().clamp(1, MAX_ROWS) as f32));
    let first_row = ((app.timeline.row_scroll / ROW).round() as usize).min(rows.len().saturating_sub(MAX_ROWS));
    let selected_key = app.timeline.selected.clone();
    // keys gone (undone, deleted elsewhere) leave the selection
    app.timeline.keys.retain(|(n, p, kt)| anim.track(*n, p).is_some_and(|tr| tr.keys.iter().any(|k| (k.t - kt).abs() < 1e-4)));
    let selected_keys = app.timeline.keys.clone();
    let moving = moving_keys(&app.timeline);
    let delta = app.timeline.dragging.as_ref().map_or(0.0, |d| d.3 - d.2);
    let mut action: Option<Action> = None;
    let modifiers = ui.input(|i| i.modifiers);
    let adding = modifiers.shift || modifiers.command;
    // a box dragged over the rows' empty space selects the keys in it (Shift or Cmd: adds to the selection); a click
    // there clears it
    let keys_area = Rect::from_min_max(pos2(area.left(), rows_rect.top()), pos2(area.right(), rows_rect.bottom()));
    let bg = ui.interact(keys_area, ui.id().with("timeline-marquee"), Sense::click_and_drag());
    bg.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "timeline keys area"));
    let scroll_y = ROW * first_row as f32;
    if bg.drag_started()
        && let Some(p) = ui.input(|i| i.pointer.press_origin())
    {
        app.timeline.marquee = Some((t_of(p.x), p.y - rows_rect.top() + scroll_y));
    }
    let mut boxed: Option<(f64, f64, f32, f32)> = None;
    if let (Some((t0, y0)), Some(p)) = (app.timeline.marquee, bg.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos())) {
        let (ta, tb) = (t0.min(t_of(p.x)), t0.max(t_of(p.x)));
        let y1 = p.y - rows_rect.top() + scroll_y;
        let (ya, yb) = (y0.min(y1), y0.max(y1));
        let shown = Rect::from_min_max(pos2(x_of(ta), rows_rect.top() + ya - scroll_y), pos2(x_of(tb), rows_rect.top() + yb - scroll_y));
        let mp = painter.with_clip_rect(keys_area.expand(6.0));
        mp.rect_filled(shown, CornerRadius::ZERO, t.accent.gamma_multiply(0.12));
        mp.rect_stroke(shown, CornerRadius::ZERO, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        boxed = Some((ta, tb, ya, yb));
    }
    if bg.drag_stopped()
        && let (Some(_), Some((ta, tb, ya, yb))) = (app.timeline.marquee.take(), boxed)
    {
        // every logical row, not only those on screen
        let mut picked: Vec<(NodeId, Prop, f64)> = if adding { selected_keys.clone() } else { vec![] };
        for (i, (node, prop)) in rows.iter().enumerate() {
            let cy = ROW * i as f32 + ROW / 2.0;
            if cy < ya || cy > yb {
                continue;
            }
            for tr in anim.tracks.iter().filter(|tr| tr.node == *node && prop.as_ref().is_none_or(|p| *p == tr.prop)) {
                for k in tr.keys.iter().filter(|k| k.t >= ta - 1e-9 && k.t <= tb + 1e-9) {
                    if !in_keys(&picked, tr.node, &tr.prop, k.t) {
                        picked.push((tr.node, tr.prop.clone(), k.t));
                    }
                }
            }
        }
        app.timeline.selected = picked.last().cloned();
        app.timeline.keys = picked;
    } else if bg.clicked() && !adding {
        app.timeline.keys.clear();
        app.timeline.selected = None;
    }
    for (i, (node, prop)) in rows.iter().enumerate().skip(first_row).take(MAX_ROWS) {
        let y = rows_rect.top() + ROW * (i - first_row) as f32;
        let row = Rect::from_min_size(pos2(full.left(), y), vec2(full.width(), ROW));
        if i % 2 == 1 {
            painter.rect_filled(row, CornerRadius::ZERO, t.panel_darker.gamma_multiply(0.5));
        }
        let name = match prop {
            None => doc.node(*node).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", node.0)),
            Some(p) => format!("   {}", label(p)),
        };
        let color = if prop.is_none() { t.text_strong } else { t.text_dim };
        let name_clip = Rect::from_min_max(pos2(full.left() + NAME_X, row.top()), pos2(full.left() + LABELS - SHY_W - 4.0, row.bottom()));
        let r = painter.with_clip_rect(name_clip).text(
            pos2(name_clip.left(), row.center().y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(11.5),
            color,
        );
        // an object's label: its in and out points, switches, label colour, and sequencing the selection
        if prop.is_none() {
            let lr = ui.interact(Rect::from_min_size(row.min, vec2(LABELS, ROW)), ui.id().with(("object-label", node.0)), Sense::click());
            let n = *node;
            lr.context_menu(|ui| span_menu(app, ui, n));
            if let Some(a) = row_switches(ui, &painter, doc, anim, *node, row) {
                action = Some(a);
            }
        }
        // the object it follows and the matte it is shown through, after its name
        if prop.is_none() {
            let name_of = |id: NodeId| doc.node(id).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", id.0));
            let mut tags: Vec<String> = vec![];
            if let Some(par) = anim.parent(*node) {
                tags.push(format!("↳ {}", name_of(par)));
            }
            if let Some(m) = anim.matte(*node) {
                tags.push(format!("matte {}", name_of(m.matte)));
            }
            if !tags.is_empty() {
                let clip = Rect::from_min_max(pos2(r.right() + 6.0, row.top()), pos2(full.left() + LABELS - SHY_W - 4.0, row.bottom()));
                painter.with_clip_rect(clip).text(
                    pos2(clip.left(), row.center().y),
                    Align2::LEFT_CENTER,
                    tags.join("  "),
                    FontId::proportional(10.5),
                    t.text_dim,
                );
            }
        }
        // a number property's label: double-click or right-click for its expression, shown dimmed along its row
        if let Some(p) = prop.as_ref().filter(|p| !p.is_color()) {
            let expr = anim.track(*node, p).and_then(|tr| tr.expr.clone());
            if let Some(e) = &expr {
                let one_line = e.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("; ");
                let text = format!("= {one_line}");
                let galley = painter.layout_no_wrap(text, FontId::monospace(10.5), t.text_dim);
                // after the row's last key, so the text never runs under a diamond
                let after =
                    anim.track(*node, p).and_then(|tr| tr.keys.last()).map_or(area.left() + 6.0, |k| (x_of(k.t) + 12.0).max(area.left() + 6.0));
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
                        .on_hover_text(tl!(
                            "Sample this property over the timeline and write it as linear keys, as few as stay within 0.25 pt, 0.25° or 0.5 %"
                        ))
                        .clicked()
                {
                    crate::menus::invoke(app, "anim.bake", json!({"ids": [n.0], "prop": p2.name()}));
                    ui.close();
                }
                // the sound's level as keys of this property
                if !p2.is_color() && !p2.is_shape() {
                    ui.menu_button(tl!("Keys from Sound"), |ui| {
                        for (track, lab) in [("all", "The Whole Mix"), ("voice", "Narration"), ("sound", "Sound Effects"), ("music", "Music")] {
                            if ui
                                .button(tl!(lab))
                                .on_hover_text(tl!(
                                    "Key this property by how loud that sound is at each frame: from its value when silent to more at the loudest"
                                ))
                                .clicked()
                            {
                                crate::menus::invoke(app, "anim.audioToKeys", json!({"ids": [n.0], "prop": p2.name(), "track": track}));
                                ui.close();
                            }
                        }
                    });
                }
            });
        }
        // an object's bar: from its in point to its out point (the whole timeline, faint, without them); its ends
        // drag to trim, its middle to slide it with its keys
        if prop.is_none() {
            let full_span = anim.span(*node).is_some();
            let (a0, b0) = anim.span(*node).map_or((0.0, duration), |sp| (sp.start, sp.end));
            let (a, b) = match app.timeline.bar_drag.filter(|d| d.0 == *node) {
                Some((_, 0, to)) => (to.min(b0 - 1e-3), b0),
                Some((_, 1, to)) => (a0, to.max(a0 + 1e-3)),
                Some((_, _, by)) => (a0 + by, b0 + by),
                None => (a0, b0),
            };
            let bar = Rect::from_min_max(pos2(x_of(a), row.center().y - 6.0), pos2(x_of(b), row.center().y + 6.0));
            let tint = anim.switches(*node).label.map_or(t.accent, label_color);
            if full_span {
                tp.rect_filled(bar, CornerRadius::same(3), tint.gamma_multiply(0.16));
                tp.rect_stroke(bar, CornerRadius::same(3), Stroke::new(1.0, tint.gamma_multiply(0.55)), egui::StrokeKind::Inside);
            }
            let name = doc.node(*node).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", node.0));
            // the middle: slide (an object with in and out points)
            if full_span && bar.width() > 16.0 {
                let body = bar.shrink2(vec2(6.0, 0.0));
                let br = ui.interact(body, ui.id().with(("bar", node.0)), Sense::drag());
                let nm = name.clone();
                br.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("bar {nm}")));
                if br.drag_started()
                    && let Some(p) = ui.input(|i| i.pointer.press_origin())
                {
                    app.timeline.bar_grab = (a0, t_of(p.x));
                }
                if br.dragged()
                    && let Some(p) = br.interact_pointer_pos()
                {
                    let (start, grab) = app.timeline.bar_grab;
                    let n = *node;
                    let targets = snap_targets(anim, Some(app.timeline.t), &|n2, _, _| n2 == n);
                    let (to, hit) = snap_t((start + t_of(p.x) - grab).max(0.0), &targets);
                    guide = hit;
                    app.timeline.bar_drag = Some((*node, 2, to - start));
                }
                if br.drag_stopped()
                    && let Some((n, _, by)) = app.timeline.bar_drag.take()
                    && by.abs() > 1e-4
                {
                    action = Some(Box::new(move |app: &mut SplinxApp| crate::menus::invoke(app, "anim.slide", json!({"ids": [n.0], "by": by}))));
                }
                br.on_hover_text(tl!("Drag to slide the object in time, with its keys"));
            }
            // the ends: trim
            for (end, at) in [(0u8, a), (1, b)] {
                let x = x_of(at);
                if !on_axis(x) {
                    continue;
                }
                let grip = Rect::from_center_size(pos2(x, row.center().y), vec2(8.0, 14.0));
                let gr = ui.interact(grip, ui.id().with(("bar-end", node.0, end)), Sense::drag());
                let nm = name.clone();
                gr.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("{} {nm}", if end == 0 { "in point" } else { "out point" }))
                });
                let hot = gr.hovered() || gr.dragged();
                if full_span || hot {
                    tp.rect_filled(
                        Rect::from_center_size(pos2(x, row.center().y), vec2(if hot { 4.0 } else { 3.0 }, 12.0)),
                        CornerRadius::same(1),
                        t.accent,
                    );
                }
                if gr.dragged()
                    && let Some(p) = gr.interact_pointer_pos()
                {
                    let targets = snap_targets(anim, Some(app.timeline.t), &|_, _, _| false);
                    let (to, hit) = snap_t(t_of(p.x), &targets);
                    guide = hit;
                    app.timeline.bar_drag = Some((*node, end, to));
                }
                if gr.drag_stopped()
                    && let Some((n, e, to)) = app.timeline.bar_drag.take()
                {
                    let key = if e == 0 { "in" } else { "out" };
                    action = Some(Box::new(move |app: &mut SplinxApp| crate::menus::invoke(app, "anim.span", json!({"ids": [n.0], key: to}))));
                }
                gr.on_hover_text(if end == 0 {
                    tl!("In point: drag to trim where the object appears (Alt+[ at the playhead)")
                } else {
                    tl!("Out point: drag to trim where it goes (Alt+] at the playhead)")
                });
            }
        }
        // an equation's steps: chips and transition bars under their keys
        if matches!(prop, Some(Prop::Latex))
            && let Some(a) = crate::eqsteps_ui::row(app, ui, &tp, anim, doc, *node, row, &x_of, &t_of)
        {
            action = Some(a);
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
            // a moving key shows where it goes; an object's summary diamond moves when all its keys there do
            let moves = match prop {
                Some(_) => in_keys(&moving, *node, &kp, kt),
                None => {
                    !moving.is_empty()
                        && anim
                            .tracks
                            .iter()
                            .filter(|tr| tr.node == *node)
                            .all(|tr| tr.keys.iter().all(|k| (k.t - kt).abs() >= 1e-4 || in_keys(&moving, *node, &tr.prop, kt)))
                }
            };
            let slid = match app.timeline.bar_drag {
                Some((n, 2, by)) if n == *node => by,
                _ => 0.0,
            };
            let shown_t = if moves { (kt + delta).max(0.0) } else { kt + slid };
            let c = pos2(x_of(shown_t), row.center().y);
            if !on_axis(c.x) {
                continue;
            }
            let r = if prop.is_none() { 4.0 } else { 5.0 };
            let id = ui.id().with(("key", node.0, kp.name(), (kt * 1e4) as i64, prop.is_none()));
            let resp =
                ui.interact(Rect::from_center_size(c, vec2(12.0, 14.0)), id, if prop.is_some() { Sense::click_and_drag() } else { Sense::click() });
            let is_sel = match prop {
                Some(_) => in_keys(&selected_keys, *node, &kp, kt),
                // an object's diamond: all its keys at that time selected
                None => anim
                    .tracks
                    .iter()
                    .filter(|tr| tr.node == *node && tr.keys.iter().any(|k| (k.t - kt).abs() < 1e-4))
                    .all(|tr| in_keys(&selected_keys, *node, &tr.prop, kt)),
            };
            let fill = if is_sel {
                t.accent
            } else if resp.hovered() {
                t.text_strong
            } else if prop.is_none() {
                t.text_dim
            } else {
                t.text
            };
            diamond(&tp, c, r, fill);
            // the keys this diamond stands for: its own, or (an object's row) all the object's keys at that time
            let mine: Vec<(NodeId, Prop, f64)> = match prop {
                Some(_) => vec![(*node, kp.clone(), kt)],
                None => anim
                    .tracks
                    .iter()
                    .filter(|tr| tr.node == *node && tr.keys.iter().any(|k| (k.t - kt).abs() < 1e-4))
                    .map(|tr| (*node, tr.prop.clone(), kt))
                    .collect(),
            };
            if resp.clicked() {
                let (n, kp2) = (*node, kp.clone());
                let mine = mine.clone();
                action = Some(Box::new(move |app: &mut SplinxApp| {
                    if adding {
                        // Shift or Cmd: in or out of the selection
                        let all_in = mine.iter().all(|(a, b, c)| in_keys(&app.timeline.keys, *a, b, *c));
                        if all_in {
                            app.timeline.keys.retain(|(a, b, c)| !in_keys(&mine, *a, b, *c));
                        } else {
                            for k in mine {
                                if !in_keys(&app.timeline.keys, k.0, &k.1, k.2) {
                                    app.timeline.keys.push(k);
                                }
                            }
                        }
                        app.timeline.selected = app.timeline.keys.last().cloned();
                    } else {
                        app.timeline.keys = mine;
                        app.timeline.selected = Some((n, kp2, kt));
                        seek(app, kt);
                    }
                }));
            }
            if resp.secondary_clicked() && !mine.iter().all(|(a, b, c)| in_keys(&selected_keys, *a, b, *c)) {
                app.timeline.keys = mine.clone();
                app.timeline.selected = mine.first().cloned();
            }
            if prop.is_some() {
                if resp.drag_started() && !in_keys(&app.timeline.keys, *node, &kp, kt) {
                    // a key not in the selection: it alone is selected and dragged
                    app.timeline.keys = vec![(*node, kp.clone(), kt)];
                    app.timeline.selected = Some((*node, kp.clone(), kt));
                }
                if resp.dragged()
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    let sel = app.timeline.keys.clone();
                    let targets = snap_targets(anim, Some(app.timeline.t), &|n2, p2, t2| in_keys(&sel, n2, p2, t2));
                    let (to, hit) = snap_t(t_of(p.x), &targets);
                    // none of the moving keys before 0
                    let earliest = sel.iter().map(|k| k.2).fold(kt, f64::min);
                    let to = to.max(kt - earliest);
                    guide = hit;
                    app.timeline.dragging = Some((*node, kp.clone(), kt, to));
                }
                if resp.drag_stopped()
                    && let Some((_, _, from, to)) = app.timeline.dragging.take()
                    && (to - from).abs() > 1e-4
                {
                    action = Some(Box::new(move |app: &mut SplinxApp| move_selected(app, to - from)));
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
                        ("expoIn", "Expo in"),
                        ("expoOut", "Expo out"),
                        ("expo", "Expo"),
                    ] {
                        if ui.button(tl!(lab)).clicked() {
                            // on every selected key
                            let sel = if in_keys(&app.timeline.keys, n, &kp2, kt) { app.timeline.keys.clone() } else { vec![(n, kp2.clone(), kt)] };
                            let cmds: Vec<Value> = sel
                                .iter()
                                .map(|(a, b, c)| json!({"command": "anim.setEase", "params": {"ids": [a.0], "prop": b.name(), "t": c, "ease": e}}))
                                .collect();
                            crate::menus::invoke(app, "command.batch", json!({"commands": cmds}));
                            ui.close();
                        }
                    }
                    ui.separator();
                    key_menu(app, ui);
                });
            }
        }
    }
    if rows.is_empty() {
        painter.text(pos2(area.left() + 8.0, rows_rect.center().y), Align2::LEFT_CENTER, empty_hint(doc), FontId::proportional(11.5), t.text_dim);
    }
    // more rows than fit: a scroll bar at the right, dragged or scrolled with the wheel
    if rows.len() > MAX_ROWS {
        let track = Rect::from_min_max(pos2(full.right() - 10.0, rows_rect.top() + 2.0), pos2(full.right() - 4.0, rows_rect.bottom() - 2.0));
        let share = MAX_ROWS as f32 / rows.len() as f32;
        let max_first = (rows.len() - MAX_ROWS) as f32;
        let h = (track.height() * share).max(14.0);
        let top = track.top() + (track.height() - h) * (first_row as f32 / max_first);
        let resp = ui.interact(track, ui.id().with("timeline-rows-scroll"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "rows scroll bar"));
        if (resp.dragged() || resp.clicked())
            && let Some(p) = resp.interact_pointer_pos()
        {
            let u = ((p.y - track.top() - h / 2.0) / (track.height() - h).max(1.0)).clamp(0.0, 1.0);
            app.timeline.row_scroll = (u * max_first).round() * ROW;
        }
        painter.rect_filled(track, CornerRadius::same(3), t.panel_darker);
        let fill = if resp.hovered() || resp.dragged() { t.text_dim } else { t.text_dim.gamma_multiply(0.6) };
        painter.rect_filled(Rect::from_min_size(pos2(track.left(), top), vec2(track.width(), h)), CornerRadius::same(3), fill);
    }
    // outside the work area: dimmed
    if let Some((a, b)) = work {
        let dim = t.panel_darker.gamma_multiply(0.55);
        let (xa, xb) = (x_of(a).max(area.left()), x_of(b).min(area.right()));
        let body_rect = Rect::from_min_max(pos2(area.left(), ruler.bottom()), pos2(area.right(), rows_rect.bottom()));
        if xa > area.left() {
            painter.rect_filled(Rect::from_min_max(body_rect.min, pos2(xa, body_rect.bottom())), CornerRadius::ZERO, dim);
        }
        if xb < area.right() {
            painter.rect_filled(Rect::from_min_max(pos2(xb, body_rect.top()), body_rect.max), CornerRadius::ZERO, dim);
        }
    }
    // the sound: narration, effects and music on the same time axis
    if let Some(at) = crate::timeline_sound::draw(app, ui, full, area, rows_rect.bottom(), &x_of, &t_of) {
        action = Some(Box::new(move |app: &mut SplinxApp| seek(app, at)));
    }
    // where a drag snapped: a line through the rows
    if let Some(g) = guide {
        let x = x_of(g);
        tp.line_segment([pos2(x, ruler.top()), pos2(x, area.bottom())], Stroke::new(1.0, t.warning));
    }
    // the playhead, over everything
    let px = x_of(anim.time(app.timeline.t));
    tp.line_segment([pos2(px, ruler.top()), pos2(px, area.bottom())], Stroke::new(1.5, t.accent));
    tp.add(egui::Shape::convex_polygon(
        vec![pos2(px - 5.0, ruler.top()), pos2(px + 5.0, ruler.top()), pos2(px, ruler.top() + 7.0)],
        t.accent,
        Stroke::NONE,
    ));
    let _ = selected_key;
    ui.allocate_rect(full, Sense::hover());
    if let Some(f) = action.or(marker_action) {
        f(app);
    }
}

/// Left of the ruler: snapping on or off, and when zoomed in, how far and Fit (the whole timeline again).
/// An object row's switches: its label colour (a stripe at the left edge), eye, lock and solo before the name, shy
/// at the label column's end. Each is one click (anim.switches; the eye and lock are the object's own).
fn row_switches(ui: &mut Ui, painter: &egui::Painter, doc: &Document, anim: &Animation, node: NodeId, row: Rect) -> Option<Action> {
    let t = Tokens::get(ui.ctx());
    let n = doc.node(node)?;
    let sw = anim.switches(node);
    let name = n.name.clone().unwrap_or_else(|| format!("Object {}", node.0));
    if let Some(l) = sw.label {
        painter.rect_filled(Rect::from_min_size(row.min, vec2(3.0, row.height())), CornerRadius::ZERO, label_color(l));
    }
    let any_solo = anim.switches.iter().any(|s| s.solo);
    let x0 = row.left() + 6.0;
    let cells = [
        ("eye", n.visible, Rect::from_min_size(pos2(x0, row.top()), vec2(16.0, ROW))),
        ("lock", n.locked, Rect::from_min_size(pos2(x0 + 17.0, row.top()), vec2(16.0, ROW))),
        ("solo", sw.solo, Rect::from_min_size(pos2(x0 + 34.0, row.top()), vec2(16.0, ROW))),
        ("shy", sw.shy, Rect::from_min_size(pos2(row.left() + LABELS - SHY_W - 2.0, row.top()), vec2(SHY_W, ROW))),
    ];
    let mut action: Option<Action> = None;
    for (what, on, cell) in cells {
        let resp = ui.interact(cell, ui.id().with(("switch", what, node.0)), Sense::click());
        let label = format!("{what} {name}");
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label.clone()));
        let hot = resp.hovered();
        if hot {
            painter.rect_filled(cell.shrink2(vec2(0.0, 2.0)), CornerRadius::same(3), t.hover);
        }
        let icon = Rect::from_center_size(cell.center(), vec2(12.0, 12.0));
        let dim = if hot { t.text_dim } else { t.text_disabled };
        match what {
            "eye" => crate::icons::paint(ui, if on { "eye" } else { "eye-off" }, icon, if on { t.icon } else { dim }),
            "lock" if on || hot => crate::icons::paint(ui, "lock", icon, if on { t.icon } else { dim }),
            "solo" => {
                // a filled dot when soloed; hollow when another object is (this one is hidden then)
                if on {
                    painter.circle_filled(cell.center(), 4.0, t.accent);
                } else {
                    painter.circle_stroke(cell.center(), 3.5, Stroke::new(1.2, if any_solo { t.text_dim } else { dim }));
                }
            }
            "shy" => {
                // a small face looking down: two eyes and a mouth, half hidden behind a line when shy
                let c = cell.center();
                let col = if on { t.accent } else { dim };
                painter.circle_stroke(c, 5.0, Stroke::new(1.1, col));
                painter.circle_filled(c + vec2(-1.8, 0.8), 0.9, col);
                painter.circle_filled(c + vec2(1.8, 0.8), 0.9, col);
                if on {
                    painter.line_segment([c + vec2(-6.5, -1.0), c + vec2(6.5, -1.0)], Stroke::new(1.4, col));
                }
            }
            _ => {}
        }
        let tip = match what {
            "eye" => tl!("Show or hide the object"),
            "lock" => tl!("Lock the object so it can't be selected or changed"),
            "solo" => tl!("Solo: while any object is soloed the canvas shows only the soloed ones (a preview; exports show all)"),
            _ => tl!("Shy: this row is left out while Hide Shy Objects is on (the switch above the rows)"),
        };
        if resp.on_hover_text(tip).clicked() {
            let p = match what {
                "eye" => json!({"ids": [node.0], "visible": !on}),
                "lock" => json!({"ids": [node.0], "locked": !on}),
                "solo" => json!({"ids": [node.0], "solo": !on}),
                _ => json!({"ids": [node.0], "shy": !on}),
            };
            action = Some(Box::new(move |app: &mut SplinxApp| {
                crate::menus::invoke(app, "anim.switches", p);
            }));
        }
    }
    action
}

fn view_controls(app: &mut SplinxApp, ui: &mut Ui, r: Rect, ax: &Axis, hide_shy: bool) {
    let t = Tokens::get(ui.ctx());
    // the search, while open, takes the whole cell
    if let Some(mut q) = app.timeline.search.clone() {
        let field = Rect::from_min_max(pos2(r.left(), r.center().y - 9.0), pos2(r.right() - 20.0, r.center().y + 9.0));
        let te = ui.put(
            field,
            egui::TextEdit::singleline(&mut q).hint_text(tl!("Search rows")).font(FontId::proportional(11.0)).desired_width(field.width()),
        );
        let opened = ui.memory(|m| m.data.get_temp::<bool>(ui.id().with("search-opened"))).unwrap_or(false);
        if !opened {
            te.request_focus();
            ui.memory_mut(|m| m.data.insert_temp(ui.id().with("search-opened"), true));
        }
        let close = Rect::from_min_max(pos2(r.right() - 18.0, r.center().y - 9.0), pos2(r.right(), r.center().y + 9.0));
        let cr = ui.interact(close, ui.id().with("timeline-search-close"), Sense::click());
        cr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Close Search")));
        crate::icons::paint(ui, "x", Rect::from_center_size(close.center(), vec2(11.0, 11.0)), if cr.hovered() { t.text } else { t.text_dim });
        let esc = te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
        if cr.on_hover_text(tl!("Close the search: every row again")).clicked() || esc {
            app.timeline.search = None;
            ui.memory_mut(|m| m.data.remove::<bool>(ui.id().with("search-opened")));
        } else if te.changed() {
            app.timeline.search = Some(q);
            app.timeline.row_scroll = 0.0;
        }
        return;
    }
    let snap_on = !app.timeline.no_snap;
    let sr_rect = Rect::from_min_size(pos2(r.left(), r.center().y - 9.0), vec2(22.0, 18.0));
    let sr = ui.interact(sr_rect, ui.id().with("timeline-snap"), Sense::click());
    sr.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, snap_on, tl!("Snap")));
    if snap_on || sr.hovered() {
        ui.painter().rect_filled(sr_rect, CornerRadius::same(4), if snap_on { t.accent.gamma_multiply(0.14) } else { t.hover });
    }
    crate::icons::paint(ui, "dt-snap", Rect::from_center_size(sr_rect.center(), vec2(13.0, 13.0)), if snap_on { t.accent } else { t.text_dim });
    let tip = if snap_on {
        tl!("Snapping on: dragged keys, markers and the playhead go to keys, markers, words and the playhead nearby (Shift: the other way)")
    } else {
        tl!("Snapping off (Shift while dragging: on)")
    };
    if sr.on_hover_text(tip).clicked() {
        app.timeline.no_snap = snap_on;
    }
    // onion skin: click to turn on or off, right-click for how many ghosts and how far apart
    let onion_on = app.timeline.onion_on;
    let or_rect = sr_rect.translate(vec2(26.0, 0.0));
    let or = ui.interact(or_rect, ui.id().with("timeline-onion"), Sense::click());
    or.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, onion_on, tl!("Onion Skin")));
    if onion_on || or.hovered() {
        ui.painter().rect_filled(or_rect, CornerRadius::same(4), if onion_on { t.accent.gamma_multiply(0.14) } else { t.hover });
    }
    let col = if onion_on { t.accent } else { t.text_dim };
    for (dx, a) in [(-4.0, 0.35), (0.0, 0.6), (4.0, 1.0)] {
        ui.painter().circle_stroke(or_rect.center() + vec2(dx, 0.0), 3.6, Stroke::new(1.3, col.gamma_multiply(a)));
    }
    let or = or.on_hover_text(tl!(
        "Onion skin: paused, ghosts of the moving objects before (blue) and after (green) the playhead; right-click for its settings"
    ));
    if or.clicked() {
        crate::menus::invoke(app, "timeline.onion", json!({"on": !onion_on}));
    }
    or.context_menu(|ui| onion_menu(app, ui));
    // Hide Shy Objects
    let hr_rect = or_rect.translate(vec2(26.0, 0.0));
    let hr = ui.interact(hr_rect, ui.id().with("timeline-hide-shy"), Sense::click());
    hr.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, hide_shy, tl!("Hide Shy Objects")));
    if hide_shy || hr.hovered() {
        ui.painter().rect_filled(hr_rect, CornerRadius::same(4), if hide_shy { t.accent.gamma_multiply(0.14) } else { t.hover });
    }
    let c = hr_rect.center();
    let col = if hide_shy { t.accent } else { t.text_dim };
    ui.painter().circle_stroke(c, 5.0, Stroke::new(1.1, col));
    ui.painter().circle_filled(c + vec2(-1.8, 0.8), 0.9, col);
    ui.painter().circle_filled(c + vec2(1.8, 0.8), 0.9, col);
    ui.painter().line_segment([c + vec2(-6.5, -1.0), c + vec2(6.5, -1.0)], Stroke::new(1.4, col));
    if hr.on_hover_text(tl!("Hide Shy Objects: leave the rows of objects marked shy out of the Timeline")).clicked() {
        crate::menus::invoke(app, "anim.settings", json!({"hideShy": !hide_shy}));
    }
    // search the rows
    let qr_rect = hr_rect.translate(vec2(26.0, 0.0));
    let qr = ui.interact(qr_rect, ui.id().with("timeline-search"), Sense::click());
    qr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Search Rows")));
    if qr.hovered() {
        ui.painter().rect_filled(qr_rect, CornerRadius::same(4), t.hover);
    }
    crate::icons::paint(ui, "search", Rect::from_center_size(qr_rect.center(), vec2(12.0, 12.0)), t.text_dim);
    if qr.on_hover_text(tl!("Search the rows by object or property name")).clicked() {
        app.timeline.search = Some(String::new());
    }
    if app.timeline.view.is_some() {
        let zoom = ax.duration / ax.span;
        ui.painter().text(
            pos2(qr_rect.right() + 6.0, r.center().y),
            Align2::LEFT_CENTER,
            format!("{zoom:.1}×"),
            FontId::proportional(10.5),
            t.text_dim,
        );
        let fit = Rect::from_min_max(pos2(r.right() - 30.0, r.center().y - 9.0), pos2(r.right(), r.center().y + 9.0));
        let fr = ui.interact(fit, ui.id().with("timeline-fit"), Sense::click());
        fr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Fit")));
        if fr.hovered() {
            ui.painter().rect_filled(fit, CornerRadius::same(4), t.hover);
        }
        ui.painter().text(fit.center(), Align2::CENTER_CENTER, tl!("Fit"), FontId::proportional(10.5), t.text);
        if fr.on_hover_text(tl!("Show the whole timeline again (Cmd + scroll over the rows zooms)")).clicked() {
            app.timeline.view = None;
        }
    }
}

/// Set the work area to `a`..`b` (one undo step); the whole timeline makes it none.
fn set_work(app: &mut SplinxApp, a: f64, b: f64) {
    let duration = rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| a.duration)).unwrap_or(5.0);
    let (a, b) = (a.min(b).max(0.0), a.max(b).min(duration));
    let whole = a <= 1e-6 && b >= duration - 1e-6;
    let v = if whole || b - a < 1e-3 { Value::Null } else { json!([a, b]) };
    crate::menus::invoke(app, "anim.settings", json!({"workArea": v}));
}

/// The nearest of `targets` within `reach` seconds of `t`.
fn pull(t: f64, targets: &[f64], reach: f64) -> Option<f64> {
    targets.iter().copied().filter(|g| (g - t).abs() <= reach).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()))
}

/// The ruler's (labelled, minor) steps in seconds for `pps` points a second: labels at least ~60 points apart, minor
/// ticks at frames when the labels are a frame or less apart.
fn ruler_step(pps: f64, fps: f64) -> (f64, f64) {
    const STEPS: [f64; 14] = [0.05, 0.1, 0.2, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0];
    let frame = 1.0 / fps.max(1.0);
    let major = STEPS.iter().copied().find(|s| s * pps >= 60.0).unwrap_or(600.0).max(frame);
    let minor = match major {
        m if m <= 0.1 + 1e-9 => frame.min(m),
        m if (m - 0.25).abs() < 1e-9 => 0.05,
        m if (m - 15.0).abs() < 1e-9 => 5.0,
        m if (m - 30.0).abs() < 1e-9 => 10.0,
        m => m / 5.0,
    };
    (major, minor)
}

/// A ruler label: as many decimals as the step needs.
fn seconds_label(s: f64, step: f64) -> String {
    let d = if step >= 1.0 {
        0
    } else if step >= 0.1 - 1e-9 && (step * 10.0).fract().abs() < 1e-6 {
        1
    } else {
        2
    };
    format!("{s:.d$}s")
}

/// Over the rows: Cmd/Ctrl + scroll (or a pinch) zooms the time axis about the pointer; scrolling moves the rows up
/// and down when there are more than fit, else (and with Shift, or a sideways swipe) pans in time.
fn navigate(app: &mut SplinxApp, ui: &Ui, full: Rect, area: Rect, anim: &Animation, rows: usize) {
    let Some(p) = ui.ctx().pointer_hover_pos().filter(|p| full.contains(*p)) else { return };
    let (scroll, zoom, cmd, shift) = ui.ctx().input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.command, i.modifiers.shift));
    let duration = anim.duration.max(1e-3);
    let ax = Axis::new(area.left(), area.width(), app.timeline.view, duration, anim.fps);
    let factor = if (zoom - 1.0).abs() > 1e-4 {
        f64::from(zoom)
    } else if cmd && scroll.y.abs() > 0.0 {
        (f64::from(scroll.y) * 0.01).exp()
    } else {
        1.0
    };
    if (factor - 1.0).abs() > 1e-6 {
        let x = p.x.clamp(area.left(), area.right());
        let at = ax.t(x);
        let span = ax.span / factor;
        let frac = f64::from((x - area.left()) / area.width().max(1.0));
        let v = clamp_view((at - span * frac, span), duration, anim.fps);
        app.timeline.view = (v.1 < duration - 1e-9).then_some(v);
        return;
    }
    let max_rows = ROW * rows.saturating_sub(MAX_ROWS) as f32;
    let vertical = scroll.y.abs() > scroll.x.abs() && !shift;
    if vertical && max_rows > 0.0 && !cmd {
        app.timeline.row_scroll = (app.timeline.row_scroll - scroll.y).clamp(0.0, max_rows);
        return;
    }
    let dx = if scroll.x.abs() > scroll.y.abs() { scroll.x } else { -scroll.y };
    if dx.abs() > 0.0 && !cmd && app.timeline.view.is_some() {
        let v = clamp_view((ax.start - f64::from(dx) * ax.per_point(), ax.span), duration, anim.fps);
        app.timeline.view = Some(v);
    }
}

/// What a click or drag in the rows does, run once the rows are drawn.
type Action = Box<dyn FnOnce(&mut SplinxApp)>;

/// The document as drawn (the rest pose), also while posed.
/// Paused with onion skin on: the document as the canvas shows it, with ghosts of the animated objects before and
/// after the playhead under them (a view only: the editable document is unchanged).
pub fn onion(app: &mut SplinxApp) -> Option<Arc<Document>> {
    let tl = &app.timeline;
    if !tl.open || !tl.onion_on || tl.playing.is_some() {
        return None;
    }
    let rest = rest_doc(app)?;
    let anim = rest.animation.as_deref().filter(|a| a.moves())?;
    let st = app.session.active()?;
    let t = tl.t.clamp(0.0, anim.duration);
    let o = tl.onion;
    let settings = u64::from(o.before) | u64::from(o.after) << 8 | u64::from(o.step) << 16 | u64::from(o.tint) << 40 | u64::from(o.fade) << 41;
    let key = (st.uid, st.revision, t.to_bits(), settings);
    if let Some((k, d)) = &tl.onion_cache
        && *k == key
    {
        return Some(d.clone());
    }
    let mut out = if tl.posed.is_some() { (*st.doc).clone() } else { anim.frame(&rest, t) };
    anim.add_onion(&rest, &mut out, t, &o);
    let out = Arc::new(out);
    app.timeline.onion_cache = Some((key, out.clone()));
    Some(out)
}

pub(crate) fn rest_doc(app: &SplinxApp) -> Option<Arc<Document>> {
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
    let mut handle_commit: Option<serde_json::Value> = None;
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
        // the handles of a path through x and y keys that move together: dragged to bend it
        let path = splinx_doc::motionpath::keys(anim, id);
        for (i, k) in path.iter().flatten().enumerate() {
            if app.timeline.path_drag.is_some_and(|(n2, t2, _)| n2 == id && (t2 - k.t).abs() < 1e-4) {
                continue;
            }
            let key = at(k.t);
            let n_keys = path.as_ref().map_or(0, Vec::len);
            for (out, tan) in [(false, k.tin), (true, k.tout)] {
                // a first key's in handle and a last key's out handle shape nothing; corners have none
                if (!out && i == 0) || (out && i + 1 == n_keys) || tan.hypot() < 1e-9 {
                    continue;
                }
                let dragged = app.timeline.handle_drag.filter(|(n2, t2, o, _)| *n2 == id && (*t2 - k.t).abs() < 1e-4 && *o == out).map(|d| d.3);
                let hp = xf.to_screen(dragged.unwrap_or(key + tan));
                let kp = xf.to_screen(key);
                painter.line_segment([kp, hp], Stroke::new(1.0, t.accent.gamma_multiply(0.7)));
                let resp = ui.interact(
                    Rect::from_center_size(hp, vec2(12.0, 12.0)),
                    ui.id().with(("motion-handle", id.0, (k.t * 1e4) as i64, out)),
                    Sense::drag(),
                );
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Other,
                        true,
                        format!("path handle {} {} {}", id.0, k.t, if out { "out" } else { "in" }),
                    )
                });
                let r = if resp.hovered() || resp.dragged() { 4.5 } else { 3.5 };
                painter.rect(Rect::from_center_size(hp, vec2(2.0 * r, 2.0 * r)), 1.0, t.accent, Stroke::new(1.2, t.panel), egui::StrokeKind::Middle);
                if resp.hovered() && !resp.dragged() {
                    crate::canvas::canvas_tip(painter, hp + vec2(8.0, -8.0), tl!("drag to bend the path (Alt: this side only)"), &t);
                }
                if resp.dragged()
                    && let Some(pp) = resp.interact_pointer_pos()
                {
                    app.timeline.handle_drag = Some((id, k.t, out, xf.to_doc(pp)));
                }
                if resp.drag_stopped()
                    && let Some((n2, kt, o, to)) = app.timeline.handle_drag.take()
                {
                    let v = to - key;
                    let mut p = json!({"ids": [n2.0], "t": kt});
                    p[if o { "out" } else { "in" }] = json!([v.x, v.y]);
                    // Alt breaks the handles: the other side stays as it is
                    if ui.input(|i| i.modifiers.alt) {
                        let other = if o { k.tin } else { k.tout };
                        p[if o { "in" } else { "out" }] = json!([other.x, other.y]);
                    }
                    handle_commit = Some(p);
                }
            }
        }
        for kt in times {
            let dragged = app.timeline.path_drag.filter(|(n2, t2, _)| *n2 == id && (*t2 - kt).abs() < 1e-4).map(|d| d.2);
            let p = xf.to_screen(dragged.unwrap_or_else(|| at(kt)));
            let sense = if dragged.is_none() && key_dot_yields(p, now) { Sense::hover() } else { Sense::click_and_drag() };
            let resp = ui.interact(Rect::from_center_size(p, vec2(14.0, 14.0)), ui.id().with(("motion-key", id.0, (kt * 1e4) as i64)), sense);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("path key {} {kt}", id.0)));
            if path.is_some() {
                resp.context_menu(|ui| {
                    for (mode, label) in [("auto", tl!("Auto Curve")), ("corner", tl!("Corner"))] {
                        if ui.button(label).clicked() {
                            handle_commit = Some(json!({"ids": [id.0], "t": kt, "mode": mode}));
                            ui.close();
                        }
                    }
                });
            }
            painter.circle(p, if resp.hovered() || resp.dragged() { 6.0 } else { 4.5 }, t.panel, Stroke::new(2.0, t.accent));
            if resp.hovered() {
                crate::canvas::canvas_tip(painter, p + vec2(9.0, -9.0), format!("{kt:.2} s"), &t);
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
    if let Some(p) = handle_commit {
        crate::menus::invoke(app, "anim.motionPath", p);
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
        let turns =
            [Prop::Rotation, Prop::Scale, Prop::ScaleX, Prop::ScaleY, Prop::AnchorX, Prop::AnchorY].iter().any(|p| anim.track(id, p).is_some());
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
            crate::canvas::canvas_tip(painter, p + vec2(10.0, -10.0), tl!("anchor: drag to turn and scale about another point"), &t);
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
    // at the playhead: the object stays where it is drawn there
    let t = rest_doc(app).and_then(|d| d.animation.as_deref().map(|a| a.time(app.timeline.t))).unwrap_or(app.timeline.t);
    crate::menus::invoke(app, "object.anchor", json!({"ids": [id.0], "x": at.x, "y": at.y, "t": t}));
}

/// Motion Sketch on the canvas: armed, a drag anywhere plays the Timeline from the playhead and records where the
/// pointer is at each moment; let go, the drag becomes position keys for the object (`anim.sketch`, the fewest that
/// keep within [`SKETCH_TOLERANCE`] of it). Esc disarms.
pub fn sketch_overlay(app: &mut SplinxApp, ui: &mut Ui, painter: &egui::Painter, xf: &crate::canvas::Xf) {
    let Some(sk) = app.timeline.sketch.as_ref() else { return };
    let t = Tokens::get(ui.ctx());
    let area = painter.clip_rect();
    let resp = ui.interact(area, ui.id().with("motion-sketch"), Sense::drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "motion sketch area"));
    let recording = !sk.points.is_empty() || resp.dragged();
    if !recording {
        painter.text(
            area.center_top() + vec2(0.0, 14.0),
            Align2::CENTER_TOP,
            tl!("Motion Sketch: drag to draw the path while the Timeline plays (Esc: cancel)"),
            FontId::proportional(12.0),
            t.text_strong,
        );
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.timeline.sketch = None;
            return;
        }
    }
    if resp.drag_started() {
        play(app, true);
    }
    if resp.dragged()
        && let Some(pp) = resp.interact_pointer_pos()
    {
        let d = xf.to_doc(pp);
        let now = app.timeline.t;
        if let Some(sk) = app.timeline.sketch.as_mut() {
            // one point per moment: the playhead moves once a frame, the pointer may be read more often
            match sk.points.last_mut() {
                Some(last) if now - last[0] < 1e-4 => *last = [now, d.x, d.y],
                _ => sk.points.push([now, d.x, d.y]),
            }
        }
        ui.ctx().request_repaint();
    }
    if let Some(sk) = app.timeline.sketch.as_ref()
        && sk.points.len() > 1
    {
        let pts: Vec<Pos2> = sk.points.iter().map(|q| xf.to_screen(splinx_geom::Point::new(q[1], q[2]))).collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.0, t.warning)));
    }
    if resp.drag_stopped()
        && let Some(sk) = app.timeline.sketch.take()
    {
        play(app, false);
        if sk.points.len() > 1 {
            crate::menus::invoke(app, "anim.sketch", json!({"ids": [sk.id.0], "points": sk.points, "tolerance": SKETCH_TOLERANCE}));
        }
    }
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
        Ease::Back(_) | Ease::Elastic { .. } | Ease::Bounce | Ease::ExpoIn | Ease::ExpoOut | Ease::ExpoInOut | Ease::Spring { .. } => return None,
    })
}

/// The physical eases the editor offers: (name, label).
const PHYSICAL: &[(&str, &str)] = &[
    ("back", "Back"),
    ("elastic", "Elastic"),
    ("bounce", "Bounce"),
    ("spring", "Spring"),
    ("expoIn", "Expo in"),
    ("expoOut", "Expo out"),
    ("expo", "Expo"),
];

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

    /// A dragged time goes to the nearest key, marker or playhead within reach, else to the nearest frame.
    #[test]
    fn snapping_pulls_to_the_nearest_target_within_reach() {
        let targets = [0.0, 1.0, 1.2, 3.0];
        assert_eq!(super::snap_to(1.07, &targets, 0.1, 30.0), (1.0, Some(1.0)));
        assert_eq!(super::snap_to(1.13, &targets, 0.1, 30.0), (1.2, Some(1.2)), "the nearer of two");
        let (t, hit) = super::snap_to(2.0, &targets, 0.1, 30.0);
        assert_eq!(hit, None);
        assert!((t - 2.0).abs() < 1e-9, "on a frame already");
        assert!((super::snap_to(2.01, &targets, 0.001, 30.0).0 - 2.0).abs() < 1e-9, "the nearest frame");
        // the dragged key is not a target of itself; the playhead and markers are
        let mut a = splinx_doc::animation::Animation::default();
        let n = splinx_doc::NodeId(3);
        a.tracks.push(splinx_doc::animation::Track { node: n, prop: splinx_doc::animation::Prop::X, keys: vec![], expr: None, morph: None });
        a.tracks[0].set(0.5, splinx_doc::animation::AnimValue::Number(1.0), None);
        a.tracks[0].set(2.5, splinx_doc::animation::AnimValue::Number(2.0), None);
        a.markers.push(splinx_doc::animation::Marker { t: 1.5, name: "drop".into(), ..Default::default() });
        let g = super::snap_targets(&a, Some(4.0), &|n2, p, t| n2 == n && *p == splinx_doc::animation::Prop::X && (t - 0.5).abs() < 1e-4);
        assert!(!g.contains(&0.5) && g.contains(&2.5) && g.contains(&1.5) && g.contains(&4.0), "{g:?}");
        let (major, minor) = super::ruler_step(600.0, 30.0);
        assert!(major * 600.0 >= 60.0 && (minor - 1.0 / 30.0).abs() < 1e-9, "zoomed in: frame ticks, {major} {minor}");
    }

    /// Cmd + scroll over the rows zooms about the pointer; the view stays inside the timeline; Fit goes back.
    #[test]
    fn cmd_scroll_zooms_the_rows_and_more_than_twelve_rows_scroll() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 200})).unwrap();
        app.run("anim.settings", json!({"duration": 10})).unwrap();
        for k in 0..8 {
            app.run("shape.rectangle", json!({"x": 10 + 40 * k, "y": 40, "width": 20, "height": 20, "name": format!("Box {k}")})).unwrap();
            app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
            app.run("anim.setKey", json!({"prop": "y", "t": 2, "value": 10})).unwrap();
        }
        app.run("select.none", json!({})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        // 24 rows: 12 show, the rest scroll
        assert!(h.query_by_label("rows scroll bar").is_some());
        let ruler = h.get_by_label("rows scroll bar").rect();
        let over = egui::pos2(700.0, ruler.center().y);
        h.event(egui::Event::PointerMoved(over));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(3);
        let s = h.state_mut().run("timeline.view", json!({})).unwrap();
        assert_eq!(s["row"], json!(12), "scrolled to the last rows: {s}");
        assert_eq!(s["fit"], json!(true), "no zoom from a plain scroll");
        h.event(egui::Event::Zoom(4.0));
        h.run_steps(3);
        let s = h.state_mut().run("timeline.status", json!({})).unwrap();
        let v: Vec<f64> = s["view"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!((v[1] - v[0] - 2.5).abs() < 1e-6 && v[0] > 0.0 && v[1] < 10.0, "a quarter of the timeline about the pointer: {v:?}");
        let r = h.state_mut().run("timeline.view", json!({"from": -3, "to": 40})).unwrap();
        assert_eq!((r["from"].as_f64(), r["to"].as_f64(), r["fit"].as_bool()), (Some(0.0), Some(10.0), Some(false)), "kept inside");
        h.state_mut().run("timeline.view", json!({"fit": true})).unwrap();
        assert_eq!(h.state_mut().run("timeline.view", json!({})).unwrap()["fit"], json!(true));
    }

    /// Hiding the Timeline puts the rest pose back on the canvas; hidden with keep, the canvas still shows the frame at
    /// the playhead (expression values too) until the Timeline shows again and is closed.
    #[test]
    fn hiding_the_timeline_with_keep_keeps_the_frame() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        app.run("anim.setExpression", json!({"prop": "x", "expr": "10 * t"})).unwrap();
        app.run("timeline.seek", json!({"t": 3})).unwrap();
        let x = |app: &mut SplinxApp| {
            let (d, u, r) = app.session.active().map(|s| (s.doc.clone(), s.uid, s.revision)).unwrap();
            let shown = super::frame(app, &d, u, r).unwrap_or(d);
            let n = shown.layers[0].children().unwrap()[0].clone();
            n.geometric_bounds().unwrap().x0
        };
        assert!((x(&mut app) - 40.0).abs() < 1e-6, "at the playhead");
        app.run("timeline.show", json!({"on": false})).unwrap();
        assert!((x(&mut app) - 10.0).abs() < 1e-6, "hidden: at rest");
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.show", json!({"on": false, "keep": true})).unwrap();
        assert!((x(&mut app) - 40.0).abs() < 1e-6, "hidden with keep: still the frame at 3 s");
        app.run("timeline.show", json!({"on": true})).unwrap();
        assert!((x(&mut app) - 40.0).abs() < 1e-6);
        app.run("timeline.show", json!({"on": false})).unwrap();
        assert!((x(&mut app) - 10.0).abs() < 1e-6, "hidden again without keep: at rest");
    }

    /// A work area plays from its start and is what export renders; B and N set it at the playhead.
    #[test]
    fn the_work_area_bounds_playback() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 20, "height": 20})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("timeline.seek", json!({"t": 2.0})).unwrap();
        super::set_work(&mut app, 2.0, 5.0);
        app.run("timeline.seek", json!({"t": 3.5})).unwrap();
        super::set_work(&mut app, 2.0, 3.5);
        let s = app.run("timeline.status", json!({})).unwrap();
        assert_eq!(s["workArea"], json!([2.0, 3.5]));
        app.run("timeline.seek", json!({"t": 0.5})).unwrap();
        app.run("timeline.play", json!({"on": true})).unwrap();
        assert_eq!(app.timeline.t, 2.0, "outside the work area: plays from its start");
        app.run("timeline.play", json!({"on": false})).unwrap();
        super::set_work(&mut app, 0.0, 5.0);
        assert!(app.run("timeline.status", json!({})).unwrap()["workArea"].is_null(), "the whole timeline: none");
    }

    /// Box select over the rows, nudge with "." and ",", ⌘C and ⌘V over the Timeline copy keys to another object,
    /// Delete removes the selection.
    #[test]
    fn keys_are_box_selected_nudged_copied_and_deleted_together() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        let a = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        for (t, v) in [(0.0, 0.0), (1.0, 100.0), (2.0, 50.0)] {
            app.run("anim.setKey", json!({"prop": "x", "t": t, "value": v, "ease": "linear"})).unwrap();
        }
        let b = app.run("shape.rectangle", json!({"x": 20, "y": 120, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("select.none", json!({})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        // a box from 0.5 s to 2.5 s over the rows picks the keys at 1 and 2 s
        let r = h.get_by_label("timeline keys area").rect();
        let x = |t: f32| r.left() + r.width() * t / 4.0;
        let (p0, p1) = (egui::pos2(x(0.5), r.top() + 2.0), egui::pos2(x(2.5), r.bottom() - 2.0));
        h.event(egui::Event::PointerMoved(p0));
        h.event(egui::Event::PointerButton { pos: p0, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        for k in 1..=8 {
            h.event(egui::Event::PointerMoved(p0 + (p1 - p0) * (k as f32 / 8.0)));
            h.run_steps(1);
        }
        h.event(egui::Event::PointerButton { pos: p1, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        let keys = h.state_mut().run("timeline.status", json!({})).unwrap()["keys"].clone();
        assert_eq!(keys.as_array().map(Vec::len), Some(2), "{keys}");
        // "." nudges them a frame later
        h.event(egui::Event::Key { key: egui::Key::Period, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        let v = |h: &mut egui_kittest::Harness<'_, SplinxApp>, id: u64, t: f64| {
            h.state_mut().run("anim.valueAt", json!({"id": id, "prop": "x", "t": t})).unwrap().as_f64().unwrap()
        };
        assert!((v(&mut h, a, 1.0 + 1.0 / 30.0) - 100.0).abs() < 1e-6, "moved one frame");
        // ⌘C over the Timeline copies the keys; ⌘V pastes them at the playhead onto the selected object
        crate::menus::invoke(h.state_mut(), "edit.copy", json!({}));
        h.state_mut().run("select.set", json!({"ids": [b]})).unwrap();
        h.state_mut().run("timeline.seek", json!({"t": 2.5})).unwrap();
        h.run_steps(2);
        h.event(egui::Event::PointerMoved(egui::pos2(x(3.5), r.center().y)));
        h.run_steps(2);
        crate::menus::invoke(h.state_mut(), "edit.paste", json!({}));
        h.run_steps(2);
        assert_eq!((v(&mut h, b, 2.5), v(&mut h, b, 3.5)), (100.0, 50.0), "pasted relative to the playhead");
        // the pasted keys are the selection: Delete removes both
        h.event(egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        let list = h.state_mut().run("anim.list", json!({"ids": [b]})).unwrap();
        assert!(list["tracks"].as_array().is_none_or(Vec::is_empty), "{list}");
    }

    /// A row's switches: a click on solo solos the object (the canvas then hides the other one), shy hides its row
    /// once Hide Shy Objects is on, and the search keeps only matching rows.
    #[test]
    fn row_switches_solo_shy_and_search() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let a = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("object.setProps", json!({"name": "Title"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1, "value": 50})).unwrap();
        let b = app.run("shape.rectangle", json!({"x": 20, "y": 120, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("object.setProps", json!({"name": "Chart"})).unwrap();
        app.run("anim.setKey", json!({"prop": "rotation", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "rotation", "t": 1, "value": 90})).unwrap();
        app.run("select.none", json!({})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("solo Title").click();
        h.run_steps(3);
        let r = h.state_mut().run("anim.switches", json!({"ids": [a]})).unwrap();
        assert_eq!(r["objects"][0]["solo"], true, "{r}");
        let shown = super::solo(h.state_mut(), None).expect("a solo view");
        assert!(shown.node(splinx_doc::NodeId(a)).unwrap().visible && !shown.node(splinx_doc::NodeId(b)).unwrap().visible);
        // the document itself is untouched
        assert!(h.state_mut().session.active().unwrap().doc.node(splinx_doc::NodeId(b)).unwrap().visible);
        // shy + Hide Shy Objects: Chart's row goes
        h.get_by_label("shy Chart").click();
        h.run_steps(2);
        h.get_by_label("Hide Shy Objects").click();
        h.run_steps(3);
        assert!(h.query_by_label("solo Chart").is_none(), "a shy row is hidden");
        assert!(h.query_by_label("solo Title").is_some());
        h.state_mut().run("anim.settings", json!({"hideShy": false})).unwrap();
        // the search keeps the matching object
        h.state_mut().run("timeline.search", json!({"text": "char"})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("solo Title").is_none() && h.query_by_label("solo Chart").is_some());
        h.state_mut().run("timeline.search", json!({"text": null})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("solo Title").is_some() && h.query_by_label("solo Chart").is_some());
    }

    /// With the Timeline open the frame cache fills over the work area in the background, shows on timeline.status
    /// and the ruler, and empties when turned off.
    #[test]
    fn the_frame_cache_fills_ahead_of_the_playhead() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 40, "width": 20, "height": 20})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1, "value": 150})).unwrap();
        app.run("anim.settings", json!({"duration": 1, "fps": 12})).unwrap();
        app.run("select.none", json!({})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(900.0, 600.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        let t0 = std::time::Instant::now();
        let mut cached = 0;
        while t0.elapsed().as_secs() < 30 {
            h.run_steps(1);
            cached = h.state_mut().run("timeline.status", json!({})).unwrap()["cached"].as_u64().unwrap_or(0);
            if cached >= 13 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(cached, 13, "frames 0..=12 of a one-second timeline at 12 fps");
        let st = h.state_mut().run("timeline.cache", json!({})).unwrap();
        assert_eq!(st["ranges"], json!([[0.0, 1.0]]), "{st}");
        // an edit empties it
        h.state_mut().run("anim.setKey", json!({"ids": [2], "prop": "y", "t": 0.5, "value": 10})).unwrap();
        h.run_steps(1);
        let st = h.state_mut().run("timeline.cache", json!({"on": false})).unwrap();
        assert_eq!(st["frames"], 0, "{st}");
    }

    /// A track matte shows on the canvas at rest too, as a view copy: the matte hidden, the object masked by it,
    /// the document itself untouched.
    #[test]
    fn mattes_show_at_rest_as_a_view() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        let disc = app.run("shape.ellipse", json!({"x": 50, "y": 0, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap();
        let title = app.run("shape.rectangle", json!({"x": 0, "y": 30, "width": 200, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.matte", json!({"ids": [title], "matte": disc, "mode": "luma"})).unwrap();
        let shown = super::mattes(&mut app, None, false).expect("a matted view");
        assert!(!shown.node(splinx_doc::NodeId(disc)).unwrap().visible);
        let m = shown.node(splinx_doc::NodeId(title)).unwrap().mask.as_ref().expect("masked");
        assert!(!m.alpha && !m.invert);
        let doc = app.session.active().unwrap().doc.clone();
        assert!(doc.node(splinx_doc::NodeId(disc)).unwrap().visible && doc.node(splinx_doc::NodeId(title)).unwrap().mask.is_none());
        // the matte moved step by step (as a drag does): every view masks with the matte where it is now
        app.run("select.set", json!({"ids": [disc]})).unwrap();
        for k in 0..24 {
            app.run("object.move", json!({"dx": 3, "dy": 0})).unwrap();
            let shown = super::mattes(&mut app, None, false).unwrap();
            let doc = app.session.active().unwrap().doc.clone();
            let at = doc.node(splinx_doc::NodeId(disc)).unwrap().geometric_bounds().unwrap();
            let m = shown.node(splinx_doc::NodeId(title)).unwrap().mask.as_ref().unwrap().art.geometric_bounds().unwrap();
            assert!((m.x0 - at.x0).abs() < 1e-9, "step {k}: the mask at {} but the matte at {}", m.x0, at.x0);
        }
    }

    /// An object's bar: its out point dragged trims it, its middle dragged slides it with its keys.
    #[test]
    fn object_bars_trim_and_slide() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("object.setProps", json!({"name": "Box"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1.5, "value": 50})).unwrap();
        app.run("anim.span", json!({"in": 0.5, "out": 2})).unwrap();
        app.run("select.none", json!({})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let area = h.get_by_label("timeline keys area").rect();
        let x = |t: f32| area.left() + area.width() * t / 4.0;
        let drag = |h: &mut egui_kittest::Harness<'_, SplinxApp>, from: egui::Pos2, to: egui::Pos2| {
            h.event(egui::Event::PointerMoved(from));
            h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
            for k in 1..=6 {
                h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
                h.run_steps(1);
            }
            h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        };
        let out = h.get_by_label("out point Box").rect().center();
        drag(&mut h, out, egui::pos2(x(3.0), out.y));
        let spans = |h: &mut egui_kittest::Harness<'_, SplinxApp>| {
            let d = h.state().session.active().unwrap().doc.clone();
            let sp = *d.animation.as_deref().unwrap().span(splinx_doc::NodeId(id)).unwrap();
            (sp.start, sp.end)
        };
        let (a, b) = spans(&mut h);
        assert!((a - 0.5).abs() < 1e-9 && (b - 3.0).abs() < 0.04, "trimmed out to 3 s: {a} {b}");
        // the middle, between the keys, slides it half a second
        let p = egui::pos2(x(2.5), out.y);
        drag(&mut h, p, egui::pos2(x(3.0), out.y));
        let (a2, _) = spans(&mut h);
        assert!((a2 - 1.0).abs() < 0.04, "slid: {a2}");
        let v = h.state_mut().run("anim.valueAt", json!({"id": id, "prop": "x", "t": a2 + 1.0})).unwrap().as_f64().unwrap();
        assert!((v - 50.0).abs() < 1e-6, "the keys moved with it");
    }

    /// + Key ▾ › Animation Preset gives the selection a built-in at the playhead; Save as Preset… keeps a motion.
    #[test]
    fn presets_are_applied_from_the_key_menu_and_saved() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        let dir = std::env::temp_dir().join(format!("splinx-ui-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        app.session.preset_dir = Some(dir.clone());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.get_by_label("+ Key ▾").click();
        h.run_steps(2);
        h.get_by_label("Animation Preset ⏵").click();
        h.run_steps(2);
        h.get_by_label("Pop In").click();
        h.run_steps(2);
        let v = |h: &mut egui_kittest::Harness<'_, SplinxApp>, t: f64| {
            h.state_mut().run("anim.valueAt", json!({"id": id, "prop": "scale", "t": t})).unwrap()
        };
        assert_eq!(v(&mut h, 1.0), json!(0.0), "from the playhead");
        assert_eq!(v(&mut h, 1.45), json!(1.0));
        h.state_mut().timeline.preset_save = Some((splinx_doc::NodeId(id), "Pop twice".into()));
        h.run_steps(2);
        h.get_by_label("Save").click();
        h.run_steps(2);
        let list = h.state_mut().run("anim.preset.list", json!({})).unwrap();
        assert!(list["presets"].as_array().unwrap().iter().any(|p| p["name"] == "Pop twice"), "{list}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A number property's menu offers Keys from Sound for each track.
    #[test]
    fn a_property_menu_offers_keys_from_sound() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("shape.ellipse", json!({"x": 80, "y": 80, "width": 40, "height": 40})).unwrap();
        app.run("anim.setKey", json!({"prop": "scale", "t": 0, "value": 1})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.get_by_label("track Scale").click_secondary();
        h.run_steps(2);
        h.get_by_label("Keys from Sound ⏵").click();
        h.run_steps(2);
        for lab in ["The Whole Mix", "Narration", "Sound Effects", "Music"] {
            assert!(h.query_by_label(lab).is_some(), "{lab}");
        }
    }

    /// + Key ▾ › Document Camera › Frame Selection with Camera keys the camera; playing through it moves the art.
    #[test]
    fn the_camera_frames_the_selection_and_playback_can_look_through_it() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 300, "y": 100, "width": 50, "height": 50})).unwrap()["id"].as_u64().unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.get_by_label("+ Key ▾").click();
        h.run_steps(2);
        h.get_by_label("Document Camera ⏵").click();
        h.run_steps(2);
        h.get_by_label("Frame Selection with Camera").click();
        h.run_steps(2);
        let at = h.state_mut().run("anim.camera.at", json!({"t": 1})).unwrap();
        assert_eq!(at["center"], json!([325.0, 125.0]), "{at}");
        // through the camera, the box is at the artboard's middle
        h.state_mut().run("timeline.camera", json!({"on": true})).unwrap();
        let app = h.state_mut();
        super::unpose(app);
        let (doc, uid, rev) = {
            let st = app.session.active().unwrap();
            (st.doc.clone(), st.uid, st.revision)
        };
        let f = super::frame(app, &doc, uid, rev).unwrap();
        let c = f.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center();
        assert!((c.x - 200.0).abs() < 1e-6 && (c.y - 100.0).abs() < 1e-6, "{c:?}");
    }

    /// A motion path's handle dragged on the canvas bends the path: the key's handles stop being auto.
    #[test]
    fn a_path_handle_dragged_on_the_canvas_bends_the_motion_path() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        for (t, x, y) in [(0.0, 0.0, 0.0), (1.0, 200.0, 0.0), (2.0, 200.0, 150.0)] {
            app.run("anim.setKey", json!({"prop": "x", "t": t, "value": x, "ease": "linear"})).unwrap();
            app.run("anim.setKey", json!({"prop": "y", "t": t, "value": y, "ease": "linear"})).unwrap();
        }
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 0})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let from = h.get_by_label(&format!("path handle {id} 1 out")).rect().center();
        let to = from + egui::vec2(0.0, 60.0);
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        for k in 1..=6 {
            h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
            h.run_steps(1);
        }
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        let r = h.state_mut().run("anim.motionPath", json!({"ids": [id]})).unwrap();
        let k = &r["paths"][0]["keys"][1];
        assert_eq!(k["auto"], false, "{r}");
        let out = k["out"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
        assert!(out[1] > 30.0, "dragged down: {out:?}");
    }

    /// An echo shows in the frames the Timeline plays: the object and its copies behind it.
    #[test]
    fn playing_shows_the_echo_copies() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 100})).unwrap();
        app.run("shape.rectangle", json!({"x": 0, "y": 40, "width": 10, "height": 10})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1, "value": 200})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 0.5})).unwrap();
        // applied while paused (posed at the playhead), as Effect › Motion › Echo… does
        super::pose(&mut app);
        app.run("effect.apply", json!({"effect": "motion.echo", "params": {"copies": 3, "interval": 0.1}})).unwrap();
        super::unpose(&mut app);
        let fx = app.session.active().unwrap().doc.layers[0].children().unwrap()[0].appearance.effects.clone();
        assert_eq!(fx.len(), 1, "the effect reaches the rest pose");
        let (doc, uid, rev) = {
            let st = app.session.active().unwrap();
            (st.doc.clone(), st.uid, st.revision)
        };
        let f = super::frame(&mut app, &doc, uid, rev).unwrap();
        assert_eq!(f.layers[0].children().unwrap().len(), 4, "the object and three copies");
    }

    /// Onion skin, paused: the canvas's picture has ghosts before and after the object, the document none.
    #[test]
    fn onion_skin_shows_ghosts_on_the_canvas_only() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 100})).unwrap();
        app.run("shape.rectangle", json!({"x": 0, "y": 40, "width": 10, "height": 10})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 2, "value": 200})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        assert!(super::onion(&mut app).is_none(), "off by default");
        let r = app.run("timeline.onion", json!({"before": 3, "after": 1})).unwrap();
        assert_eq!(r["on"], false, "settings alone leave it off");
        assert_eq!(app.run("timeline.onion", json!({})).unwrap()["on"], true);
        super::pose(&mut app);
        let shown = super::onion(&mut app).unwrap();
        assert_eq!(shown.layers[0].children().unwrap().len(), 5, "three ghosts before, one after, the object");
        assert_eq!(app.session.active().unwrap().doc.layers[0].children().unwrap().len(), 1, "the document has none");
        assert!(app.run("timeline.onion", json!({"step": 0})).is_err());
    }

    /// Motion Sketch: armed, a drag across the canvas while it plays becomes position keys for the object.
    #[test]
    fn a_motion_sketch_drag_becomes_position_keys() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let id = app.run("shape.ellipse", json!({"x": 40, "y": 140, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.settings", json!({"duration": 30})).unwrap();
        assert!(app.run("timeline.sketch", json!({"on": true})).unwrap().as_bool().unwrap());
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let r = h.get_by_label("motion sketch area").rect();
        let (from, to) = (r.center() - egui::vec2(150.0, 0.0), r.center() + egui::vec2(150.0, -60.0));
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        for k in 1..=12 {
            h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 12.0)));
            std::thread::sleep(std::time::Duration::from_millis(8));
            h.run_steps(1);
        }
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        assert!(h.state().timeline.sketch.is_none(), "done");
        assert!(!h.state().timeline.playing(), "stopped");
        let d = h.state().session.active().unwrap().doc.clone();
        let a = d.animation.as_deref().unwrap();
        let (tx, ty) = (
            a.track(splinx_doc::NodeId(id), &splinx_doc::animation::Prop::X).unwrap(),
            a.track(splinx_doc::NodeId(id), &splinx_doc::animation::Prop::Y).unwrap(),
        );
        assert!(tx.keys.len() >= 2 && ty.keys.len() == tx.keys.len(), "{} {}", tx.keys.len(), ty.keys.len());
        assert!(tx.keys.last().unwrap().value.number().unwrap() > tx.keys[0].value.number().unwrap() + 100.0, "it moved right");
    }

    /// Expression ▾ › Text opens a text template, and applied, the label counts.
    #[test]
    fn a_text_expression_opens_as_a_template_and_counts() {
        use splinx_doc::NodeId;
        use splinx_doc::animation::{Animation, Prop};
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 100})).unwrap();
        let id = app.run("text.create", json!({"x": 10, "y": 50, "text": "0", "size": 20})).unwrap()["id"].as_u64().unwrap();
        super::open_expression(&mut app, &Animation::default(), vec![NodeId(id)], Prop::Text);
        assert_eq!(app.timeline.expr_edit.as_ref().unwrap().text, "{value}");
        app.run("anim.setExpression", json!({"ids": [id], "prop": "text", "expr": "{t * 10:.0f} %"})).unwrap();
        assert_eq!(app.run("anim.valueAt", json!({"id": id, "prop": "text", "t": 1.5})).unwrap(), json!("15 %"));
    }

    /// Expression ▾ › Fill opens a colour expression, checked as a colour, and applied, the fill follows it.
    #[test]
    fn a_colour_expression_opens_for_the_fill_and_applies() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("select.set", json!({"ids": [id]})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(2);
        h.get_by_label("Expression ▾").click();
        h.run_steps(2);
        h.get_by_label("Fill colour").click();
        h.run_steps(2);
        assert!(h.state().timeline.expr_edit.as_ref().unwrap().text.starts_with("mix(value"), "a colour to start from");
        h.state_mut().timeline.expr_edit.as_mut().unwrap().text = "mix('#3B5BDB', '#E8590C', step(1, t))".into();
        h.run_steps(2);
        assert!(h.query_by_label("✓ valid").is_some(), "checked as a colour");
        h.get_by_label("Apply").click();
        h.run_steps(2);
        let v = h.state_mut().run("anim.valueAt", json!({"id": id, "prop": "fill", "t": 2})).unwrap();
        assert_eq!(v, json!("#e8590c"));
    }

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

    /// A narration word's tick on the ruler is dragged to a new time: the word marker moves (expressions on it
    /// follow), and with Alt held the rest of its line moves with it.
    #[test]
    fn a_word_tick_is_dragged_to_move_the_word() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        app.run("narration.add", json!({"text": "The agent calls a tool."})).unwrap();
        let line = app.run("narration.list", json!({})).unwrap()["lines"][0]["id"].as_u64().unwrap();
        app.run("anim.marker.fromNarration", json!({"lengths": {line.to_string(): 2.3}})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let words = |h: &mut egui_kittest::Harness<'_, SplinxApp>| -> Vec<f64> {
            let l = h.state_mut().run("anim.marker.list", json!({"words": true})).unwrap();
            l["markers"].as_array().unwrap().iter().map(|m| m["t"].as_f64().unwrap()).collect()
        };
        let before = words(&mut h);
        let area = h.get_by_label("timeline keys area").rect();
        let per_s = area.width() / 4.0;
        let drag = |h: &mut egui_kittest::Harness<'_, SplinxApp>, label: &str, dt: f32, modifiers: egui::Modifiers| {
            let from = h.get_by_label(label).rect().center();
            let to = from + egui::vec2(dt * per_s, 0.0);
            h.event(egui::Event::ModifiersChanged(modifiers));
            h.event(egui::Event::PointerMoved(from));
            h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers });
            h.run_steps(2);
            for k in 1..=6 {
                h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
                h.run_steps(1);
            }
            h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers });
            h.run_steps(2);
            h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
            h.run_steps(1);
        };
        // "agent" alone, about 0.4 s later
        drag(&mut h, "word agent 1", 0.4, egui::Modifiers::NONE);
        let after = words(&mut h);
        assert!((after[1] - before[1] - 0.4).abs() < 0.06, "{before:?} → {after:?}");
        assert_eq!((after[0], after[2]), (before[0], before[2]), "the others stay");
        // "calls" with Alt: "a" and "tool" follow
        drag(&mut h, "word calls 1", 0.3, egui::Modifiers::ALT);
        let rippled = words(&mut h);
        for k in 2..5 {
            assert!((rippled[k] - after[k] - 0.3).abs() < 0.06, "{after:?} → {rippled:?}");
        }
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(words(&mut h), after, "one undo step");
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

    /// Paused with the Timeline open, the canvas shows the particles at the playhead as a view: the document keeps
    /// only the emitter.
    #[test]
    fn paused_canvas_shows_the_particles_as_a_view() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
        let id = app.run("shape.ellipse", json!({"x": 145, "y": 245, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.particles", json!({"ids": [id], "rate": 10, "life": 1, "lifeVar": 0})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 0.55})).unwrap();
        let view = super::particles(&mut app, None, false).expect("a view");
        let groups: usize = view.layers[0]
            .children()
            .unwrap()
            .iter()
            .filter(|n| n.name.as_deref() == Some("Particles"))
            .map(|n| n.children().map_or(0, |c| c.len()))
            .sum();
        assert_eq!(groups, 6);
        let doc = app.session.active().unwrap().doc.clone();
        assert_eq!(doc.layers[0].children().unwrap().len(), 1, "the document keeps the emitter alone");
    }

    /// With the Timeline closed the canvas still shows the particles (at the playhead's time; a prewarmed emitter a
    /// full stream at 0 s), over the emitter, which stays drawn; the document keeps the emitter alone.
    #[test]
    fn the_canvas_shows_particles_with_the_timeline_closed() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
        let id = app.run("shape.ellipse", json!({"x": 145, "y": 245, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.particles", json!({"ids": [id], "rate": 10, "life": 1, "lifeVar": 0, "prewarm": 2})).unwrap();
        assert!(!app.timeline.open);
        let view = super::particles(&mut app, None, false).expect("a view");
        let kids = view.layers[0].children().unwrap();
        let dots: usize = kids.iter().filter(|n| n.name.as_deref() == Some("Particles")).map(|n| n.children().map_or(0, |c| c.len())).sum();
        assert_eq!(dots, 10, "a second's worth of particles, prewarmed");
        assert!(kids.iter().find(|n| n.id.0 == id).unwrap().visible, "the emitter stays drawn");
        let doc = app.session.active().unwrap().doc.clone();
        assert_eq!(doc.layers[0].children().unwrap().len(), 1, "the document keeps the emitter alone");
    }
}
