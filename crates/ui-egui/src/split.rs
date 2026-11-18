//! Split view: two canvases on the same document in one window, side by side or stacked
//! (Window › Split View, `view.split`).
//!
//! Each pane has its own view state: zoom, centre and rotation per document, Preview or Outline, the
//! canvas rect and the last rendered frame with its render worker. Both panes share the document, the
//! selection, undo and the tools. The app keeps the state of one pane *live* in its usual fields
//! ([`SplinxApp::views`], [`SplinxApp::canvas_rect`], the Outline flag, the raster in
//! [`SplinxApp::canvas`]); the other pane's state is parked here. Focusing a pane swaps the two (a
//! handful of pointer-sized moves), so every view command, tool and overlay works on the focused pane
//! without knowing panes exist. Outside the canvas the active pane is live; while the canvas draws, the
//! pane being drawn is.
//!
//! Both panes render through the one [`splinx_render::Renderer`] the app keeps for synchronous frames,
//! so geometry, stroke outlines, type and images cached for one pane serve the other. Heavy documents
//! render on a worker per pane: a worker keeps only the newest job, so two panes would starve each
//! other on one.

use egui::{CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::state::View;
use crate::theme::Tokens;
use crate::{CacheKey, SplinxApp};

/// The space between the panes, in points: the divider's line sits in it.
pub const GUTTER: f32 = 5.0;
/// The smallest share either pane keeps when the divider is dragged.
pub const MIN_RATIO: f32 = 0.15;

/// How the canvas is split.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// One canvas.
    #[default]
    Off,
    /// Two panes next to each other (a vertical divider).
    Horizontal,
    /// Two panes one above the other (a horizontal divider).
    Vertical,
}

impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Horizontal => "horizontal",
            Mode::Vertical => "vertical",
        }
    }

    /// `off`, `horizontal`, `vertical`, and the menu's words for them (single, side by side, stacked).
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().replace([' ', '-', '_'], "").as_str() {
            "off" | "single" | "none" => Mode::Off,
            "horizontal" | "sidebyside" | "columns" => Mode::Horizontal,
            "vertical" | "stacked" | "rows" => Mode::Vertical,
            _ => return None,
        })
    }
}

/// The view state of the pane that isn't live (see the module docs).
#[derive(Default)]
struct Pane {
    views: Vec<View>,
    outline: bool,
    rect: Option<Rect>,
    texture: Option<egui::TextureHandle>,
    key: Option<CacheKey>,
    last_ms: f64,
    refine: u64,
    worker: Option<crate::render_worker::Worker>,
    worker_started: bool,
}

pub struct Split {
    pub mode: Mode,
    /// The first pane's share of the canvas (left or top), in [`MIN_RATIO`]..`1 - MIN_RATIO`.
    pub ratio: f32,
    /// The pane zoom, the view commands and the status bar act on (0: left or top, 1: right or bottom).
    pub active: usize,
    /// The pane whose state is in the app's fields.
    live: usize,
    parked: Pane,
    /// Zoom the second pane to the selection when it is next drawn (the detail view a split opens with).
    detail: bool,
    /// Each pane's area on screen in the last frame (rulers included).
    pub rects: [Option<Rect>; 2],
    /// Both panes and the divider: the canvas area the floating tool dock and panels place themselves in.
    area: Option<Rect>,
}

impl Default for Split {
    fn default() -> Self {
        Self { mode: Mode::Off, ratio: 0.5, active: 0, live: 0, parked: Pane::default(), detail: false, rects: [None; 2], area: None }
    }
}

impl Split {
    pub fn on(&self) -> bool {
        self.mode != Mode::Off
    }

    /// The pane whose state is live: the one drawing while the canvas draws, else the active one.
    pub fn live(&self) -> usize {
        self.live
    }

    /// The live pane is the active one (always, without a split): it alone draws the floating
    /// controls (task bar, 3D gizmo, the IME's text), which exist once.
    pub fn live_is_active(&self) -> bool {
        self.live == self.active
    }

    /// Keep the parked pane's views aligned with the documents, as [`SplinxApp::sync_views`] does the live ones.
    pub(crate) fn sync(&mut self, docs: &[splinx_engine::DocState]) {
        if !self.on() {
            return;
        }
        let views = &mut self.parked.views;
        views.truncate(docs.len());
        views.extend(docs.iter().skip(views.len()).map(View::of));
    }

    /// Document `i` closed: drop its parked view too.
    pub(crate) fn remove_doc(&mut self, i: usize) {
        if i < self.parked.views.len() {
            self.parked.views.remove(i);
        }
    }

    /// The parked pane's raster is stale (a preference changed how the canvas renders): it draws again,
    /// on a new worker.
    pub(crate) fn invalidate(&mut self) {
        self.parked.key = None;
        self.parked.worker = None;
        self.parked.worker_started = false;
    }
}

/// Swap the live and the parked pane.
fn swap(app: &mut SplinxApp) {
    let p = &mut app.split.parked;
    std::mem::swap(&mut app.views, &mut p.views);
    std::mem::swap(&mut app.ui.view.outline, &mut p.outline);
    std::mem::swap(&mut app.canvas_rect, &mut p.rect);
    let c = &mut app.canvas;
    std::mem::swap(&mut c.texture, &mut p.texture);
    std::mem::swap(&mut c.key, &mut p.key);
    std::mem::swap(&mut c.last_ms, &mut p.last_ms);
    std::mem::swap(&mut c.refine, &mut p.refine);
    std::mem::swap(&mut c.worker, &mut p.worker);
    std::mem::swap(&mut c.worker_started, &mut p.worker_started);
    app.split.live = 1 - app.split.live;
}

/// Make pane `k`'s state live (no-op without a split, or when it already is).
pub fn focus(app: &mut SplinxApp, k: usize) {
    if app.split.on() && k < 2 && app.split.live != k {
        swap(app);
        app.sync_views();
    }
}

/// Run `f` with pane `k` live, then give the active pane back.
pub fn with_pane<R>(app: &mut SplinxApp, k: usize, f: impl FnOnce(&mut SplinxApp) -> R) -> R {
    focus(app, k);
    let r = f(app);
    let active = app.split.active;
    focus(app, active);
    r
}

/// Make pane `k` the active one.
pub fn activate(app: &mut SplinxApp, k: usize) {
    if app.split.on() && k < 2 {
        app.split.active = k;
        focus(app, k);
    }
}

/// Split the canvas (`mode`), resize the panes (`ratio`) or go back to one canvas. A split opening keeps
/// the view in the first pane and shows the selection close up in the second (the same view when
/// nothing is selected); closing it keeps the active pane's view.
pub fn set(app: &mut SplinxApp, mode: Mode, ratio: Option<f32>) {
    if let Some(r) = ratio.filter(|r| r.is_finite()) {
        app.split.ratio = r.clamp(MIN_RATIO, 1.0 - MIN_RATIO);
    }
    let was = app.split.mode;
    if mode == was {
        return;
    }
    if mode == Mode::Off {
        let active = app.split.active;
        focus(app, active);
        // The kept pane becomes the only one: index 0, with nothing parked.
        app.split = Split { ratio: app.split.ratio, ..Default::default() };
        return;
    }
    app.split.mode = mode;
    if was == Mode::Off {
        app.sync_views();
        // The second pane renders as the first does: on a worker of its own, or synchronously where the
        // first has none (the web, SPLINX_SYNC_RENDER).
        let sync = app.canvas.worker_started && app.canvas.worker.is_none();
        app.split.parked = Pane { views: app.views.clone(), outline: app.ui.view.outline, worker_started: sync, ..Default::default() };
        app.split.active = 0;
        app.split.live = 0;
        app.split.detail = true;
    }
}

/// The two panes' rects and the gutter between them, for a canvas area `full`.
pub fn layout(full: Rect, mode: Mode, ratio: f32) -> ([Rect; 2], Rect) {
    let r = ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO);
    if mode == Mode::Vertical {
        let y = (full.top() + (full.height() - GUTTER) * r).round();
        let a = Rect::from_min_max(full.min, pos2(full.right(), y));
        let g = Rect::from_min_max(pos2(full.left(), y), pos2(full.right(), y + GUTTER));
        ([a, Rect::from_min_max(pos2(full.left(), y + GUTTER), full.max)], g)
    } else {
        let x = (full.left() + (full.width() - GUTTER) * r).round();
        let a = Rect::from_min_max(full.min, pos2(x, full.bottom()));
        let g = Rect::from_min_max(pos2(x, full.top()), pos2(x + GUTTER, full.bottom()));
        ([a, Rect::from_min_max(pos2(x + GUTTER, full.top()), full.max)], g)
    }
}

/// The whole canvas area: both panes of a split view, else the one canvas.
pub fn area(app: &SplinxApp) -> Option<Rect> {
    if app.split.on() { app.split.area.or(app.canvas_rect) } else { app.canvas_rect }
}

/// Fit the live pane's view on the selection, at half the pane so its surroundings show: a detail view.
/// False with nothing selected.
pub fn zoom_to_selection(app: &mut SplinxApp) -> bool {
    let Some(rect) = app.canvas_rect else { return false };
    let Some(st) = app.session.active() else { return false };
    let Some(b) = (!st.selection.objects.is_empty()).then(|| st.doc.bounds_of(&st.selection.objects, true)).flatten() else { return false };
    let Some(v) = app.view_mut() else { return false };
    let (w, h) = ((f64::from(rect.width()) * 0.5).max(20.0), (f64::from(rect.height()) * 0.5).max(20.0));
    v.center = b.center();
    v.zoom = (w / b.width().max(1.0)).min(h / b.height().max(1.0)).clamp(0.0313, 64.0);
    v.fitted = true;
    true
}

/// Draw the split canvas in `full`: both panes, the active pane's frame and the divider.
pub fn show(app: &mut SplinxApp, ui: &mut Ui, full: Rect) {
    let t = Tokens::get(ui.ctx());
    let (mode, ratio) = (app.split.mode, app.split.ratio);
    let (rects, gutter) = layout(full, mode, ratio);
    app.split.rects = rects.map(Some);
    app.split.area = Some(full);
    // A press in a pane makes it the active one before anything acts on it (only on the canvas itself: not
    // through a menu, a popup or the floating tool dock above it).
    let press = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()).flatten());
    if let Some(p) = press
        && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id())
        && let Some(k) = rects.iter().position(|r| r.contains(p))
        && k != app.split.active
    {
        activate(app, k);
    }
    // The pane under the pointer sets the position the status bar reads.
    app.hover_doc = None;
    for (k, rect) in rects.iter().enumerate() {
        focus(app, k);
        if k == 1 && std::mem::take(&mut app.split.detail) {
            let before = app.canvas_rect.replace(*rect);
            if !zoom_to_selection(app) {
                app.canvas_rect = before;
            }
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(*rect), |ui| {
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
            crate::canvas::pane(app, ui, *rect);
        });
    }
    let active = app.split.active;
    focus(app, active);
    divider(app, ui, gutter, mode, full, &t);
    // The active pane: a quiet accent frame inside its edge.
    if let Some(r) = rects.get(active) {
        ui.painter().rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.5, t.accent.gamma_multiply(0.8)), StrokeKind::Inside);
    }
}

/// The divider between the panes: drag it to share the canvas differently, double-click it for halves.
fn divider(app: &mut SplinxApp, ui: &mut Ui, gutter: Rect, mode: Mode, full: Rect, t: &Tokens) {
    let vertical = mode == Mode::Vertical;
    let hit = if vertical { gutter.expand2(vec2(0.0, 2.0)) } else { gutter.expand2(vec2(2.0, 0.0)) };
    let resp = ui.interact(hit, egui::Id::new("split-divider"), Sense::click_and_drag());
    if resp.dragged()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let r = if vertical {
            (p.y - full.top() - GUTTER / 2.0) / (full.height() - GUTTER)
        } else {
            (p.x - full.left() - GUTTER / 2.0) / (full.width() - GUTTER)
        };
        if r.is_finite() {
            app.split.ratio = r.clamp(MIN_RATIO, 1.0 - MIN_RATIO);
        }
    }
    if resp.double_clicked() {
        app.split.ratio = 0.5;
    }
    let hot = resp.hovered() || resp.dragged();
    if hot {
        ui.ctx().set_cursor_icon(if vertical { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal });
    }
    let p = ui.painter();
    p.rect_filled(gutter, 0.0, t.panel);
    let line = if hot { t.accent } else { t.border };
    let c = gutter.center();
    let ends = if vertical { [pos2(gutter.left(), c.y), pos2(gutter.right(), c.y)] } else { [pos2(c.x, gutter.top()), pos2(c.x, gutter.bottom())] };
    p.line_segment(ends, Stroke::new(1.0, line));
    // A grip in the middle, so the divider reads as something to drag.
    let grip = if vertical { vec2(24.0, 3.0) } else { vec2(3.0, 24.0) };
    p.rect_filled(Rect::from_center_size(c, grip), 1.5, if hot { t.accent } else { t.text_disabled });
}

/// The document revision each pane last rendered (pane 0, pane 1).
#[cfg(test)]
pub(crate) fn rendered_revisions(app: &mut SplinxApp) -> [Option<u64>; 2] {
    let live = app.canvas.key.as_ref().map(|k| k.revision);
    let parked = app.split.parked.key.as_ref().map(|k| k.revision);
    if app.split.live == 0 { [live, parked] } else { [parked, live] }
}

/// The split's state: its mode, the first pane's share, the active pane and each pane's view of the
/// active document.
pub fn status(app: &SplinxApp) -> Value {
    let pane = |views: &[View], outline: bool, k: usize| {
        let v = app.session.active_index().and_then(|i| views.get(i));
        json!({
            "pane": k,
            "zoom": v.map(|v| v.zoom * 100.0),
            "center": v.map(|v| [v.center.x, v.center.y]),
            "rotation": v.map(|v| v.rotation),
            "outline": outline,
            "rect": app.split.rects.get(k).copied().flatten().filter(|_| app.split.on()).map(|r| [r.left(), r.top(), r.width(), r.height()]),
        })
    };
    let s = &app.split;
    let mut panes = vec![pane(&app.views, app.ui.view.outline, s.live)];
    if s.on() {
        let parked = pane(&s.parked.views, s.parked.outline, 1 - s.live);
        if s.live == 0 {
            panes.push(parked);
        } else {
            panes.insert(0, parked);
        }
    }
    json!({ "mode": s.mode.id(), "ratio": s.ratio, "active": s.active, "panes": panes })
}

/// The pane a command's `pane` parameter names: 0/1, `first`/`second`, `left`/`right`, `top`/`bottom`,
/// `overview`/`detail`, `active`, `other`. `Ok(None)`: no `pane` given.
pub fn pane_param(app: &SplinxApp, p: &Value) -> Result<Option<usize>, String> {
    let Some(v) = p.get("pane").filter(|v| !v.is_null()) else { return Ok(None) };
    let k = match v {
        Value::Number(n) => n.as_u64().filter(|k| *k < 2).map(|k| k as usize),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "0" | "first" | "left" | "top" | "overview" => Some(0),
            "1" | "second" | "right" | "bottom" | "detail" => Some(1),
            "active" => Some(app.split.active),
            "other" => Some(1 - app.split.active),
            _ => None,
        },
        _ => None,
    }
    .ok_or("pane must be 0 or 1 (or first|second, left|right, top|bottom, overview|detail, active, other)")?;
    if k != app.split.active && !app.split.on() {
        return Err("pane 1 needs a split view: view.split {mode: horizontal|vertical} first".into());
    }
    Ok(Some(k))
}

/// Commands that act on one pane's view, and so take a `pane` parameter.
pub fn targets_pane(id: &str) -> bool {
    matches!(
        id,
        "view.zoomIn"
            | "view.zoomOut"
            | "view.setZoom"
            | "view.fitArtboard"
            | "view.fitAll"
            | "view.actualSize"
            | "view.rotateReset"
            | "view.outline"
            | "view.goToArtboard"
            | "view.zoomSelection"
            | "view.saved.new"
    ) || id.starts_with("view.goto")
}

/// The split's commands (`view.split`, its menu items, `view.zoomSelection`), and the `pane` parameter
/// of the view commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if targets_pane(id) {
        match pane_param(app, p) {
            Err(e) => return Some(Err(e)),
            Ok(Some(k)) => {
                let mut rest = p.clone();
                if let Some(o) = rest.as_object_mut() {
                    o.remove("pane");
                }
                return Some(with_pane(app, k, |app| app.run(id, rest)));
            }
            Ok(None) => {}
        }
    }
    let toggle = |app: &mut SplinxApp, m: Mode| {
        let to = if app.split.mode == m { Mode::Off } else { m };
        set(app, to, None);
        Ok(status(app))
    };
    Some(match id {
        "view.split" => {
            let mode = match p.get("mode").and_then(Value::as_str) {
                Some(s) => match Mode::parse(s) {
                    Some(m) => m,
                    None => return Some(Err(format!("mode must be off, horizontal or vertical, not `{s}`"))),
                },
                None => app.split.mode,
            };
            let ratio = p.get("ratio").and_then(Value::as_f64).map(|r| r as f32);
            set(app, mode, ratio);
            if let Some(k) = p.get("active").filter(|v| !v.is_null()) {
                match pane_param(app, &json!({ "pane": k })) {
                    Ok(Some(k)) => activate(app, k),
                    Ok(None) => {}
                    Err(e) => return Some(Err(e)),
                }
            }
            if p.get("detail").and_then(Value::as_bool) == Some(true) && app.split.on() {
                app.split.detail = !with_pane(app, 1, zoom_to_selection);
            }
            Ok(status(app))
        }
        "view.split.sideBySide" => toggle(app, Mode::Horizontal),
        "view.split.stacked" => toggle(app, Mode::Vertical),
        "view.split.single" => {
            set(app, Mode::Off, None);
            Ok(status(app))
        }
        "view.split.nextPane" => {
            if !app.split.on() {
                return Some(Err("there is one canvas: Window › Split View splits it".into()));
            }
            let k = 1 - app.split.active;
            activate(app, k);
            Ok(status(app))
        }
        "view.zoomSelection" => {
            if zoom_to_selection(app) {
                Ok(app.view().map_or(Value::Null, |v| json!({ "zoom": v.zoom * 100.0 })))
            } else {
                Err("nothing is selected".into())
            }
        }
        _ => return None,
    })
}
