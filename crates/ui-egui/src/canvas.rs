//! The document canvas: rendering, rulers, navigation, pointer routing to tools and on-canvas
//! selection visuals (bounding box, anchors, handles, smart-guide style labels).

use egui::{Color32, CornerRadius, Pos2, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};
use splinx_doc::{Node, NodeKind, Unit};
use splinx_geom::{Affine, BezPath, PathEl, Point, Rect};
use splinx_tools::{Cursor, Mods, Overlay, PointerEvent, PointerKind};

use crate::state::View;
use crate::theme::Tokens;
use crate::{CacheKey, SplinxApp, now_ms, widgets};

const RULER: f32 = 16.0;

/// Screen ↔ document mapping for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub rect: egui::Rect,
    pub zoom: f64,
    pub center: Point,
    /// View rotation in radians (Rotate View), clockwise on screen.
    pub rot: f64,
}

impl Xf {
    pub fn new(rect: egui::Rect, v: &View) -> Self {
        Self { rect, zoom: v.zoom, center: v.center, rot: v.rotation.to_radians() }
    }
    pub fn to_screen(&self, p: Point) -> Pos2 {
        let c = self.rect.center();
        let (dx, dy) = ((p.x - self.center.x) * self.zoom, (p.y - self.center.y) * self.zoom);
        let (sn, cs) = self.rot.sin_cos();
        pos2(c.x + (dx * cs - dy * sn) as f32, c.y + (dx * sn + dy * cs) as f32)
    }
    pub fn to_doc(&self, p: Pos2) -> Point {
        let c = self.rect.center();
        let (dx, dy) = ((p.x - c.x) as f64, (p.y - c.y) as f64);
        let (sn, cs) = self.rot.sin_cos();
        let (ux, uy) = (dx * cs + dy * sn, -dx * sn + dy * cs);
        Point::new(self.center.x + ux / self.zoom, self.center.y + uy / self.zoom)
    }
    /// Screen-space corners of a document rect (a rotated quad when the view is rotated).
    pub fn quad(&self, r: Rect) -> Vec<Pos2> {
        [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].iter().map(|p| self.to_screen(*p)).collect()
    }
    /// Convert a screen-space delta to a document delta.
    pub fn delta_to_doc(&self, d: egui::Vec2) -> splinx_geom::Vec2 {
        let (sn, cs) = self.rot.sin_cos();
        let (dx, dy) = (d.x as f64, d.y as f64);
        splinx_geom::Vec2::new((dx * cs + dy * sn) / self.zoom, (-dx * sn + dy * cs) / self.zoom)
    }
    pub fn rect_to_screen(&self, r: Rect) -> egui::Rect {
        egui::Rect::from_two_pos(self.to_screen(Point::new(r.x0, r.y0)), self.to_screen(Point::new(r.x1, r.y1)))
    }
    /// Affine mapping document points to screen points.
    pub fn affine(&self) -> Affine {
        let c = self.rect.center();
        Affine::translate((c.x as f64, c.y as f64)) * Affine::rotate(self.rot) * Affine::scale(self.zoom) * Affine::translate(-self.center.to_vec2())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Tool,
    /// Hand tool / Space drag, or a middle-button drag with any tool (`middle`).
    Pan {
        start: Pos2,
        center: Point,
        middle: bool,
    },
    ZoomBox {
        start: Pos2,
    },
    RotateView {
        start_angle: f64,
        start_rot: f64,
    },
    /// Cmd held: temporary selection tool; restore this tool on release.
    TempSelect,
    /// A press a canvas overlay took (a puppet pin added on the art): nothing happens until release.
    Taken,
    /// A Selection tool move dragged off the canvas: the panels get the art
    /// ([`widgets::PanelDrag::Art`]); `temp` restores the tool Cmd switched from on release.
    Art {
        temp: bool,
    },
}

/// The drag in progress on pane `pane`'s canvas (see [`crate::split`]).
fn drag_id(pane: usize) -> egui::Id {
    pane_id("canvas-drag", pane)
}

/// The id of something each canvas pane has its own of: the first pane keeps the plain id.
fn pane_id(name: &str, pane: usize) -> egui::Id {
    let id = egui::Id::new(name);
    if pane == 0 { id } else { id.with(pane) }
}
fn temp_tool_id() -> egui::Id {
    egui::Id::new("canvas-temp-tool")
}

/// Selection, Direct Selection and Group Selection: the tools Cmd switches to for a drag.
pub(crate) fn is_selection_tool(id: &str) -> bool {
    matches!(id, "selection" | "directSelection" | "groupSelection")
}

/// The pen pressure (0..1) of the press in progress: the force of this frame's pen or touch
/// input, else the last one seen since the press (`pressed`: a new press, whose mouse has none
/// until a pen reports it). A mouse presses fully (1).
fn pen_pressure(ui: &Ui, pressed: bool) -> f32 {
    let id = egui::Id::new("canvas-pressure");
    let force = ui.input(|i| {
        i.events.iter().rev().find_map(|e| match e {
            egui::Event::Touch { force: Some(f), .. } if f.is_finite() => Some(f.clamp(0.0, 1.0)),
            _ => None,
        })
    });
    let p = force.or_else(|| if pressed { None } else { ui.data(|d| d.get_temp::<f32>(id)) }).unwrap_or(1.0);
    ui.data_mut(|d| d.insert_temp(id, p));
    p
}

pub fn mods(m: egui::Modifiers, space: bool) -> Mods {
    Mods { shift: m.shift, alt: m.alt, cmd: m.command, ctrl: m.ctrl, space }
}

/// Fit the view (View → Fit Artboard / Fit All / Actual Size).
pub fn fit(app: &mut SplinxApp, how: &str) {
    let Some(rect) = app.canvas_rect else {
        if let Some(v) = app.view_mut() {
            v.fitted = false;
        }
        return;
    };
    let current = app.view().map_or(0, |v| v.artboard);
    let Some(st) = app.session.active() else { return };
    let target = match how {
        "view.fitAll" => {
            st.doc.art_bounds().map(|a| st.doc.artboards.iter().fold(a, |r, ab| r.union(ab.rect))).or(st.doc.artboards.first().map(|a| a.rect))
        }
        // The navigator's artboard (the first if it has gone).
        _ => st.doc.artboards.get(current).or(st.doc.artboards.first()).map(|a| a.rect),
    };
    let Some(target) = target else { return };
    // The tool dock floats over the canvas's bottom: fit and centre above it.
    let reserve = f64::from(crate::toolbar::dock_reserve(app));
    let Some(v) = app.view_mut() else { return };
    v.center = target.center();
    v.fitted = true;
    if how == "view.actualSize" {
        v.zoom = 1.0;
    } else {
        let zx = (rect.width() as f64 - 60.0) / target.width().max(1.0);
        let zy = (rect.height() as f64 - reserve - 60.0) / target.height().max(1.0);
        v.zoom = zx.min(zy).clamp(0.0313, 640.0);
    }
    if reserve > 0.0 && v.rotation == 0.0 {
        v.center.y += reserve / 2.0 / v.zoom;
    }
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    // A document that opened, closed or became active since Home was chosen replaces it.
    if app.ui.home.is_some_and(|k| k != crate::menus::home_key(app)) {
        app.ui.home = None;
    }
    if crate::deck::shown(app) && app.ui.home.is_none() {
        crate::deck::show(app, ui, full);
        return;
    }
    if app.ui.home.is_some() || (app.session.active().is_none() && app.session.prefs.show_home_screen) {
        crate::home::show(app, ui, full);
        return;
    }
    // No document and General › Show The Home Screen… off: the empty workspace.
    if app.session.active().is_none() {
        empty_workspace(ui, full, &t);
        return;
    }
    if app.split.on() && !crate::present::active(app) {
        crate::split::show(app, ui, full);
    } else {
        pane(app, ui, full);
    }
}

/// One canvas in `full`: the live pane's view of the active document ([`crate::split`]), with its rulers,
/// overlays and input.
pub(crate) fn pane(app: &mut SplinxApp, ui: &mut Ui, full: egui::Rect) {
    let t = Tokens::get(ui.ctx());
    let me = app.split.live();
    // The floating controls exist once: the active pane draws them.
    let lead = app.split.live_is_active();
    let rect = if app.ui.view.rulers && app.ui.screen_mode < 3 { egui::Rect::from_min_max(full.min + vec2(RULER, RULER), full.max) } else { full };
    app.canvas_rect = Some(rect);
    // Present mode: the artboard fills the window, a click plays on (crate::present).
    let presenting = crate::present::active(app);
    let fitted = app.view().is_some_and(|v| v.fitted);
    if presenting {
        crate::present::fit(app, rect);
    } else if !fitted {
        fit(app, "view.fitArtboard");
    }
    let resp = ui.interact(rect, pane_id("canvas", me), Sense::click_and_drag());
    if presenting {
        if resp.clicked() {
            crate::present::next(app);
        } else if resp.secondary_clicked() {
            crate::present::back(app);
        }
    } else if resp.context_menu_opened() && resp.hovered() && ui.input(|i| i.pointer.any_pressed()) {
        // A press on the canvas while the context menu is open only closes it (a drag too, which egui
        // alone would leave open); the tool doesn't get it.
        egui::Popup::close_all(ui.ctx());
    } else {
        handle_input(app, ui, &resp, rect, me);
    }
    let v = *app.view().unwrap_or(&View::default());
    let xf = Xf::new(rect, &v);
    if !presenting {
        panel_drop(app, ui, &resp, &xf);
        context_menu(app, &resp, &xf);
    }
    let painter = ui.painter_at(rect);
    // the Timeline: the document at its playhead (the document is its rest pose)
    let animated = app.session.active().map(|s| (s.doc.clone(), s.uid, s.revision)).and_then(|(d, u, r)| crate::timeline::frame(app, &d, u, r));
    // a plain frame of the Timeline: the frame cache may hold its picture
    let plain_frame = animated.is_some() && !app.timeline.onion_on;
    // paused with onion skin on: the frame with its ghosts (a view only)
    let animated = animated.or_else(|| crate::timeline::onion(app));
    // objects soloed on the Timeline: only they show (a view only)
    let animated = crate::timeline::solo(app, animated);
    // particles of emitters while paused (played frames have them from the pose cache): a view copy
    let animated = crate::timeline::particles(app, animated, plain_frame);
    // track mattes on a picture the pose cache didn't make (at rest, or paused): a view copy
    let animated = crate::timeline::mattes(app, animated, plain_frame);
    // clip instances with controls, at rest or paused: each with its own values (a view copy)
    let animated = crate::timeline::controls(app, animated, plain_frame);
    let Some(st) = app.session.active() else { return };
    // Script panel › Previous: the art as the previous run left it (the document is untouched).
    let compare = crate::script_changes::compare_doc(&mut app.script.changes, &st.doc, st.uid, st.revision);
    let comparing = compare.is_some();
    // the posed frame's layers: frames in which nothing changed share them (PoseCache), so a still stretch of the
    // animation draws once and plays from the cached picture
    let anim_key = animated.as_ref().map_or(0, |d| {
        d.layers.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, l| (h ^ std::sync::Arc::as_ptr(l) as usize as u64).wrapping_mul(0x100_0000_01b3)).max(1)
    });
    let doc = compare.or(animated).unwrap_or_else(|| st.doc.clone());
    let mask_view = st.shown_mask();

    // Pasteboard, artboard shadows and paper (Document Setup: the transparency grid's look, the
    // simulated paper colour; a white Background Contents hides the grid).
    painter.rect_filled(rect, 0.0, if presenting { Color32::BLACK } else { t.pasteboard });
    if presenting {
        // The slide's paper: white (or the simulated paper), no shadow, no transparency grid.
        let setup = &doc.setup;
        let paper = if setup.simulate_paper { crate::panels::c32(&setup.paper()) } else { Color32::WHITE };
        if let Some(ab) = doc.artboards.first() {
            painter.add(Shape::convex_polygon(xf.quad(ab.rect), paper, Stroke::NONE));
        }
    } else if app.ui.view.artboards && !app.ui.view.outline {
        let setup = &doc.setup;
        let grid = (st.transparency_grid && setup.background == splinx_doc::Background::Transparent).then(|| checker_texture(ui.ctx(), setup));
        let paper = if setup.simulate_paper { crate::panels::c32(&setup.paper()) } else { Color32::WHITE };
        for ab in &doc.artboards {
            let q = xf.quad(ab.rect);
            // Hard 2 pt drop shadow, right and bottom (measured: #4d4d4d then #565656 on #606060).
            let shift = |d: f32| q.iter().map(|p| *p + vec2(d, d)).collect::<Vec<_>>();
            painter.add(Shape::convex_polygon(shift(2.0), Color32::from_black_alpha(26), Stroke::NONE));
            painter.add(Shape::convex_polygon(shift(1.0), Color32::from_black_alpha(52), Stroke::NONE));
            match &grid {
                Some((tex, cell)) => checker(&painter, &q, ab.rect, xf.zoom, tex.id(), *cell),
                None => {
                    painter.add(Shape::convex_polygon(q, paper, Stroke::NONE));
                }
            }
        }
    } else if app.ui.view.outline {
        for ab in &doc.artboards {
            painter.add(Shape::convex_polygon(xf.quad(ab.rect), Color32::WHITE, Stroke::NONE));
        }
    }
    let grid_look = GridLook::of(&app.session.prefs);
    // Guides & Grid › Grids In Back: the grid under the art (else over it, below).
    if app.ui.view.grid && grid_look.in_back {
        grid(&painter, &xf, doc.grid.spacing, doc.grid.subdivisions, &grid_look);
    }

    // Artwork raster.
    let ppp = ui.ctx().pixels_per_point();
    let pixel = pixel_area(app, &xf, ppp);
    let (w, h) = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
    let key = CacheKey {
        doc: st.uid as usize,
        revision: st.revision,
        zoom: v.zoom,
        cx: v.center.x,
        cy: v.center.y,
        w,
        h,
        outline: app.ui.view.outline,
        trim: app.ui.view.trim_view,
        ppp,
        hidden: vec![],
        rot: v.rotation,
        compare: comparing,
        refine: app.canvas.refine,
        anim: anim_key,
        pixel,
    };
    if !app.canvas.worker_started {
        app.canvas.worker_started = true;
        if std::env::var_os("SPLINX_SYNC_RENDER").is_none() {
            app.canvas.worker = crate::render_worker::Worker::spawn(ui.ctx().clone());
        }
    }
    // Upload finished background renders.
    if let Some(done) = app.canvas.worker.as_mut().and_then(|w| w.poll())
        && done.key.doc == key.doc
    {
        upload(app, ui.ctx(), &enlarged(done.img, &done.key));
        app.canvas.key = Some(done.key);
        if crate::timeline::clocked(app) {
            app.timeline.clock.shown(done.stamp);
        }
        app.perf.render_ms = done.ms;
        app.canvas.last_ms = done.ms;
        if done.refining {
            app.canvas.refine += 1;
            ui.ctx().request_repaint();
        }
    }
    // Performance › Real-time Drawing and Editing off: while a tool drags, the art isn't drawn again
    // (the selection's outlines show the edit); it is when the drag ends.
    let frozen = !app.session.prefs.real_time_drawing && app.session.tool_busy() && app.canvas.key.as_ref().is_some_and(|k| same_view(k, &key));
    // Pixel Preview: the page at one pixel per point, on its whole-point grid (enlarged after).
    let (view, (rw, rh)) = match pixel {
        Some([x0, y0, x1, y1]) => (Affine::translate((-x0 as f64, -y0 as f64)), ((x1 - x0) as u32, (y1 - y0) as u32)),
        None => (
            Affine::translate((w as f64 / 2.0, h as f64 / 2.0))
                * Affine::rotate(v.rotation.to_radians())
                * Affine::scale(v.zoom * ppp as f64)
                * Affine::translate(-v.center.to_vec2()),
            (w, h),
        ),
    };
    let opts =
        splinx_render::RenderOptions { outline: app.ui.view.outline, background: None, artboards: false, progressive: true, ..Default::default() };
    let (gpu, smooth_images) = canvas_render_flags(&app.session.prefs, pixel.is_some());
    let opts = splinx_render::RenderOptions {
        proof: splinx_render::proof::active_proof(),
        overprint_preview: splinx_render::proof::overprint_preview_on(),
        trim: app.ui.view.trim_view,
        tile_edge: splinx_color::Color::from_hex(&app.session.prefs.pattern_tile_edge_color).map_or(opts.tile_edge, |c| {
            let [r, g, b, _] = c.to_rgba8(1.0);
            [r, g, b]
        }),
        mask_view,
        highlight_substitutions: true,
        anti_alias: canvas_anti_alias(&app.session.prefs),
        progressive_gpu: gpu,
        smooth_images,
        ..opts
    };
    // the Timeline playing (or paused) on a frame the cache holds: its picture, drawn ahead
    let cached = if plain_frame { crate::timeline::cached_frame(app, &key) } else { None };
    if let Some(img) = &cached {
        if app.canvas.key.as_ref() != Some(&key) || app.canvas.texture.is_none() {
            if key.pixel.is_some() {
                upload(app, ui.ctx(), &enlarged(splinx_render::Rendered { width: img.width, height: img.height, pixels: img.pixels.clone() }, &key));
            } else {
                upload(app, ui.ctx(), img);
            }
            app.canvas.key = Some(key.clone());
            if crate::timeline::clocked(app) {
                app.timeline.clock.shown(app.timeline.clock.tick_ms);
            }
        }
    } else if (app.canvas.key.as_ref() != Some(&key) || app.canvas.texture.is_none()) && !(frozen && app.canvas.texture.is_some()) {
        let (w, h, opts) = (rw, rh, opts.clone());
        // Light documents render synchronously (no lag vs overlays); heavy ones go to the worker.
        // A document switch renders synchronously so another document's frame is never shown.
        let same_doc = app.canvas.key.as_ref().is_some_and(|k| k.doc == key.doc);
        let heavy = app.canvas.last_ms > 8.0 && app.canvas.texture.is_some() && same_doc;
        // the tick that posed it, while a timeline plays on the play clock
        let stamp = if crate::timeline::clocked(app) { app.timeline.clock.tick_ms } else { 0.0 };
        match (&mut app.canvas.worker, heavy) {
            (Some(worker), true) => worker.submit(crate::render_worker::Job { key: key.clone(), doc: doc.clone(), w, h, view, opts, stamp }),
            _ => {
                let t0 = now_ms();
                let img = app.canvas.renderer.render(&doc, w, h, view, &opts);
                upload(app, ui.ctx(), &enlarged(img, &key));
                app.canvas.key = Some(key.clone());
                if crate::timeline::clocked(app) {
                    app.timeline.clock.shown(app.timeline.clock.tick_ms);
                }
                app.perf.render_ms = now_ms() - t0;
                app.canvas.last_ms = app.perf.render_ms;
                if app.canvas.renderer.stats.refining {
                    app.canvas.refine += 1;
                    ui.ctx().request_repaint();
                }
            }
        }
    }
    // keep drawing frames ahead of the playhead in the background
    if app.timeline.open {
        crate::timeline::fill_cache(app, ui.ctx(), &key, view, opts, (rw, rh));
    }
    if let (Some(tex), Some(k)) = (&app.canvas.texture, &app.canvas.key)
        && k.doc == key.doc
        && (k.rot - v.rotation).abs() < 1e-9
    {
        // Reproject the last frame if it was rendered for a different view.
        let old = Xf { rect, zoom: k.zoom, center: Point::new(k.cx, k.cy), rot: xf.rot };
        let _ = k.rot;
        let a = xf.to_screen(old.to_doc(rect.min));
        let b = xf.to_screen(old.to_doc(rect.max));
        painter.image(tex.id(), egui::Rect::from_min_max(a, b), egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if !presenting {
        // the captions at the playhead, as the export burns them in
        crate::narration::overlay::captions(app, &painter, &xf);
    }
    if presenting {
        // Only the slide: no artboard edges, guides, selection or tool overlays, no tool cursor.
        crate::present::paint_over(app, ui, rect);
        return;
    }
    if app.ui.view.grid && !grid_look.in_back {
        grid(&painter, &xf, doc.grid.spacing, doc.grid.subdivisions, &grid_look);
    }
    // Guides & Grid › Show Pixel Grid (Above 600% Zoom), in Pixel Preview.
    if app.ui.view.pixel_preview && app.session.prefs.show_pixel_grid && xf.zoom > 6.0 && xf.rot.abs() < 1e-9 {
        pixel_grid(&painter, &xf);
    }
    // Artboard edges and names.
    let active_ab = 0;
    let tool_names = artboard_tool_names(app);
    for (i, ab) in doc.artboards.iter().enumerate() {
        let r = xf.rect_to_screen(ab.rect);
        let c = if i == active_ab { Color32::from_gray(0) } else { Color32::from_gray(120) };
        painter.add(Shape::closed_line(xf.quad(ab.rect), Stroke::new(if i == active_ab { 1.0 } else { 0.6 }, c)));
        // The bleed (Document Setup) as a red outline around the artboard.
        if doc.setup.has_bleed() {
            painter.add(Shape::closed_line(xf.quad(doc.setup.bleed_rect(ab.rect)), Stroke::new(1.0, t.bleed)));
        }
        let label = format!("{:02} - {}", i + 1, ab.name);
        // The Artboard tool names the board it works on itself (in its colour): not twice.
        if (app.session.tool_id() == "artboard" || doc.artboards.len() > 1) && !tool_names.contains(&label) {
            painter.text(r.left_top() - vec2(0.0, 4.0), egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(11.0), t.text_dim);
        }
    }
    if app.ui.view.video_rulers {
        video_safe_overlay(&painter, &xf, &doc.artboards, &t);
    }
    if app.ui.view.guides {
        // Guides & Grid › Guides: their colour and style (lines or dots).
        let prefs = &app.session.prefs;
        let guide = splinx_color::Color::from_hex(&prefs.guide_color).map_or(t.guide, |c| {
            let [r, g, b, _] = c.to_rgba8(1.0);
            Color32::from_rgb(r, g, b)
        });
        let dots = prefs.guide_style == "dots";
        for g in &doc.guides {
            let (a, b) = if g.vertical {
                let x = xf.to_screen(Point::new(g.pos, 0.0)).x;
                (pos2(x, rect.top()), pos2(x, rect.bottom()))
            } else {
                let y = xf.to_screen(Point::new(0.0, g.pos)).y;
                (pos2(rect.left(), y), pos2(rect.right(), y))
            };
            if dots {
                painter.extend(Shape::dashed_line(&[a, b], Stroke::new(1.0, guide), 1.0, 3.0));
            } else {
                painter.line_segment([a, b], Stroke::new(1.0, guide));
            }
        }
    }

    if !app.session.slices_hidden() {
        slice_overlay(app, &painter, &xf);
    }
    if app.session.active().is_some_and(|d| d.print_tiling) || app.session.tool_id() == "printTiling" {
        print_tiling_overlay(app, &painter, &xf);
    }

    // Selection visuals and tool overlays.
    // (while the Timeline plays, the objects aren't where their handles would be: none are drawn)
    if app.ui.view.edges && !app.timeline.playing() {
        hover_highlight(app, &painter, &xf);
        selection_overlay(app, &painter, &xf);
        // the selected objects' motion paths (the Timeline's)
        crate::timeline::motion_overlay(app, ui, &painter, &xf);
        // live puppet pins of the selected objects
        crate::puppet_pins::overlay(app, ui, &painter, &xf);
        // the points of selected constructions, dragged live
        crate::construction_points::overlay(app, ui, &painter, &xf);
        if app.ui.view.text_threads {
            thread_overlay(app, &painter, &xf);
        }
        if app.ui.view.hidden_chars {
            hidden_chars_overlay(app, &painter, &xf);
        }
    }
    // track mattes aren't drawn: their outlines, so they can be found and clicked
    if !presenting && !app.timeline.playing() {
        matte_outlines(app, &painter, &xf);
    }
    // Motion Sketch: a drag records the selected object's path while the Timeline plays
    crate::timeline::sketch_overlay(app, ui, &painter, &xf);
    let view_info = app.view_info();
    // View → Hide Gradient Annotator hides the Gradient tool's annotator.
    if app.session.tool_id() != "gradient" || app.ui.view.gradient_annotator {
        let overlays = app.session.overlays(view_info);
        draw_overlays(&painter, &xf, &overlays, &t);
    }
    // What the last script run changed.
    crate::script_changes::paint(app, ui, &painter, &xf);
    // View › Check Layout: the problems it found.
    crate::layout_check::paint(app, &painter, &xf);
    crate::script_source::paint_glow(app, ui, &painter, &xf);
    crate::script_source::paint_hover(app, ui, &painter, &xf);
    if lead {
        ime_output(app, ui.ctx(), &xf);
    }
    crate::place::paint_drop_highlight(app, ui.ctx(), &painter, rect);

    if app.ui.view.rulers && app.ui.screen_mode < 3 {
        let hover = app.hover_doc.filter(|_| ui.rect_contains_pointer(full));
        rulers(ui, full, &xf, hover, app.session.general_unit(), ruler_origin(app), &t);
        ruler_guides(app, ui, full, rect, &xf, &t, me);
    }
    // The equation editor takes the task bar's place under the selection.
    if lead && app.ui.task_bar && !app.session.tool_busy() && app.ui.screen_mode < 3 && app.equations.editor.is_none() {
        task_bar(app, ui, &xf);
    }
    if lead && !app.session.tool_busy() && app.ui.screen_mode < 3 {
        three_d_gizmo(app, ui, &xf);
        detail_handles(app, ui, &xf);
        uv_highlight(app, ui, &xf);
    }
    // Cursor.
    if resp.hovered() {
        let m = ui.input(|i| i.modifiers);
        let space = ui.input(|i| i.key_down(egui::Key::Space));
        let panning = matches!(ui.data(|d| d.get_temp::<Drag>(drag_id(me))), Some(Drag::Pan { .. }));
        let zooming = if space { m.command } else { app.session.tool_id() == "zoom" };
        let cur = if panning {
            egui::CursorIcon::Grabbing
        } else if zooming {
            if m.alt { egui::CursorIcon::ZoomOut } else { egui::CursorIcon::ZoomIn }
        } else if space || app.session.tool_id() == "hand" {
            egui::CursorIcon::Grab
        } else if let Some(p) = app.hover_doc {
            let c = precise(app.session.cursor(p, mods(m, space), view_info), app.session.prefs.use_precise_cursors);
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tool-cursor")));
            // The loaded place cursor carries the file's thumbnail.
            if app.session.tool_id() == "place"
                && let Some(hp) = ui.input(|i| i.pointer.hover_pos())
            {
                crate::place::paint_cursor(app, ui.ctx(), &painter, hp);
            }
            // Caps Lock gives precise (crosshair) cursors, like Illustrator; env opt-out for system cursors.
            // The painted cursor stands in for the system one, which is only hidden while the window has
            // focus, and only where the user's mouse is: in a window in the background, or at a position
            // an agent moved the pointer to, painting it would show two cursors. There the system cursor of
            // the same kind is shown instead.
            let focused = ui.input(|i| i.focused);
            let custom = std::env::var_os("SPLINX_SYSTEM_CURSORS").is_none() && focused && !app.pointer_synthetic && !app.filming;
            match ui.input(|i| i.pointer.hover_pos()) {
                Some(hp) if custom && crate::cursors::paint(&painter, c, hp) => {
                    // User Interface › Scale Cursor Proportional to UI off: the painted cursor keeps
                    // its size whatever the UI scaling.
                    let s = if app.session.prefs.scale_cursor_with_ui { 1.0 } else { 1.0 / ui.ctx().zoom_factor().max(0.1) };
                    let xf = egui::emath::TSTransform::new(hp.to_vec2() * (1.0 - s), s);
                    ui.ctx().set_transform_layer(painter.layer_id(), xf);
                    egui::CursorIcon::None
                }
                _ => cursor_icon(c),
            }
        } else {
            egui::CursorIcon::Default
        };
        ui.ctx().set_cursor_icon(cur);
    }
}

/// General › Use Precise Cursors: the drawing and painting tools show the crosshair instead of
/// their icon (the selection, type, hand and zoom cursors stay).
pub(crate) fn precise(c: Cursor, on: bool) -> Cursor {
    let drawing = matches!(
        c,
        Cursor::Pen
            | Cursor::PenAdd
            | Cursor::PenDelete
            | Cursor::PenClose
            | Cursor::PenContinue
            | Cursor::PenConvert
            | Cursor::Eyedropper
            | Cursor::Slice
            | Cursor::Width
            | Cursor::WidthAdd
            | Cursor::Blend
            | Cursor::BlendObject
            | Cursor::BlendAnchor
            | Cursor::Trim
            | Cursor::TangentCircle
            | Cursor::Tangent
    );
    if on && drawing { Cursor::Crosshair } else { c }
}

fn cursor_icon(c: Cursor) -> egui::CursorIcon {
    use egui::CursorIcon as C;
    match c {
        Cursor::Arrow | Cursor::ArrowHollow | Cursor::CornerRadius => C::Default,
        Cursor::Move => C::Move,
        Cursor::Crosshair => C::Crosshair,
        Cursor::ResizeH => C::ResizeHorizontal,
        Cursor::ResizeV => C::ResizeVertical,
        Cursor::ResizeNwSe => C::ResizeNwSe,
        Cursor::ResizeNeSw => C::ResizeNeSw,
        Cursor::Rotate => C::Alias,
        Cursor::Pen | Cursor::PenAdd | Cursor::PenDelete | Cursor::PenClose | Cursor::PenContinue | Cursor::PenConvert => C::Crosshair,
        Cursor::Text => C::Text,
        Cursor::Hand => C::Grab,
        Cursor::HandGrab => C::Grabbing,
        Cursor::ZoomIn => C::ZoomIn,
        Cursor::ZoomOut => C::ZoomOut,
        Cursor::Eyedropper => C::Crosshair,
        Cursor::NotAllowed => C::NotAllowed,
        Cursor::AddStop => C::Copy,
        Cursor::RemoveStop => C::NotAllowed,
        Cursor::Slice => C::Crosshair,
        Cursor::SliceSelect => C::Default,
        Cursor::Width | Cursor::WidthAdd => C::Crosshair,
        Cursor::WidthPoint => C::Move,
        Cursor::Blend | Cursor::BlendObject | Cursor::BlendAnchor => C::Crosshair,
        Cursor::Trim | Cursor::TangentCircle | Cursor::Tangent => C::Crosshair,
    }
}

fn handle_input(app: &mut SplinxApp, ui: &Ui, resp: &egui::Response, rect: egui::Rect, me: usize) {
    // A drag that began in the other pane of a split view belongs to that pane until it ends.
    if app.split.on() && ui.data(|d| d.get_temp::<Drag>(drag_id(1 - me))).is_some() {
        return;
    }
    let (pointer, m, space, scroll, zoom_delta, gesture) = ui.input(|i| {
        // The part of the zoom a pinch made (trackpad or touch screen), not a Cmd-scroll.
        let pinch = match i.multi_touch() {
            Some(t) => t.zoom_delta,
            None => i.events.iter().map(|e| if let egui::Event::Zoom(f) = e { *f } else { 1.0 }).product(),
        };
        (i.pointer.clone(), i.modifiers, i.key_down(egui::Key::Space), i.smooth_scroll_delta, i.zoom_delta(), pinch)
    });
    // Devices › Enable Touch Gestures off: pinches don't zoom.
    let zoom_delta = if app.session.prefs.touch_gestures || gesture <= 0.0 { zoom_delta } else { zoom_delta / gesture };
    let v = *app.view().unwrap_or(&View::default());
    let xf = Xf::new(rect, &v);
    let hover = pointer.hover_pos().filter(|p| rect.contains(*p));
    // In a split view each pane sets the position only while the pointer is over it.
    if hover.is_some() || !app.split.on() {
        app.hover_doc = hover.map(|p| xf.to_doc(p));
    }
    let view = app.view_info();
    let drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id(me)));

    // Zoom around the pointer, or pan ([`zoom_or_pan`]).
    let wheel_zooms = app.session.prefs.zoom_with_mouse_wheel;
    if resp.hovered() {
        let (factor, pan) = zoom_or_pan(zoom_delta as f64, scroll, m, wheel_zooms);
        if (factor - 1.0).abs() > 1e-6 {
            if let (Some(p), Some(vm)) = (hover, app.view_mut()) {
                let before = xf.to_doc(p);
                vm.zoom = (vm.zoom * factor).clamp(0.0313, 640.0);
                let nx = Xf { rect, zoom: vm.zoom, center: vm.center, rot: vm.rotation.to_radians() };
                let after = nx.to_doc(p);
                vm.center += before - after;
            }
        } else if pan != egui::Vec2::ZERO
            && let Some(vm) = app.view_mut()
        {
            let d = Xf { rect, zoom: vm.zoom, center: vm.center, rot: vm.rotation.to_radians() }.delta_to_doc(pan);
            vm.center -= d;
        }
    }

    let tool = app.session.tool_id();
    // Held, Space is the Hand tool for the moment, and Cmd+Space the Zoom tool (with Alt, zooming
    // out), whatever the tool.
    let zoom_mode = if space { m.command } else { tool == "zoom" };
    let pan_mode = if space { !m.command } else { tool == "hand" };
    let middle_pan = matches!(drag, Some(Drag::Pan { middle: true, .. }));
    // egui counts a press a few pixels outside the canvas as on it (its interaction radius): only a
    // press on the canvas itself reaches the tools, else it would land at the canvas's centre.
    if pointer.primary_pressed()
        && resp.hovered()
        && !middle_pan
        && let Some(p) = hover
    {
        ui.ctx().memory_mut(|mem| mem.stop_text_input());
        app.ui.flyout = None;
        let d = if zoom_mode {
            Drag::ZoomBox { start: p }
        } else if pan_mode {
            Drag::Pan { start: p, center: v.center, middle: false }
        } else if tool == "rotateView" {
            let c = rect.center();
            Drag::RotateView { start_angle: (p.y - c.y).atan2(p.x - c.x) as f64, start_rot: v.rotation }
        } else if !m.command && crate::puppet_pins::press(app, ui.ctx(), xf.to_doc(p)) {
            // a pin added on the art (Puppet Pins selected in the Appearance panel): the tool doesn't get the press
            Drag::Taken
        } else {
            let mut kind = Drag::Tool;
            // Cmd with another tool: drag with the selection tool used last.
            if m.command && !is_selection_tool(tool) {
                ui.data_mut(|d| d.insert_temp(temp_tool_id(), tool.to_string()));
                let last = app.ui.last_selection_tool.clone();
                app.select_tool(if is_selection_tool(&last) { &last } else { "selection" });
                kind = Drag::TempSelect;
            }
            let ev = PointerEvent { kind: PointerKind::Down, pos: xf.to_doc(p), mods: mods(m, space), pressure: pen_pressure(ui, true) };
            dispatch(app, &ev, view);
            kind
        };
        ui.data_mut(|dd| dd.insert_temp(drag_id(me), d));
    } else if drag.is_none()
        && resp.hovered()
        && pointer.button_pressed(egui::PointerButton::Middle)
        && let Some(start) = hover
    {
        // Middle-button drag pans the view whatever the tool.
        ui.data_mut(|dd| dd.insert_temp(drag_id(me), Drag::Pan { start, center: v.center, middle: true }));
    } else if let Some(d) = drag {
        let p = pointer.interact_pos().unwrap_or(rect.center());
        let held = if middle_pan { pointer.button_down(egui::PointerButton::Middle) } else { pointer.primary_down() };
        if held {
            match d {
                Drag::Pan { start, center, .. } => {
                    let d = xf.delta_to_doc(p - start);
                    if let Some(vm) = app.view_mut() {
                        vm.center = center - d;
                    }
                }
                Drag::RotateView { start_angle, start_rot } => {
                    let c = rect.center();
                    let a = (p.y - c.y).atan2(p.x - c.x) as f64;
                    let mut deg = start_rot + (a - start_angle).to_degrees();
                    if m.shift {
                        deg = (deg / 15.0).round() * 15.0;
                    }
                    if let Some(vm) = app.view_mut() {
                        vm.rotation = splinx_geom::normalize_deg(deg);
                    }
                }
                Drag::ZoomBox { .. } | Drag::Art { .. } | Drag::Taken => {}
                Drag::Tool | Drag::TempSelect if drag_art_out(app, ui, resp, p, view) => {
                    ui.data_mut(|dd| dd.insert_temp(drag_id(me), Drag::Art { temp: d == Drag::TempSelect }));
                }
                Drag::Tool | Drag::TempSelect => {
                    if pointer.delta() != egui::Vec2::ZERO {
                        let ev = PointerEvent { kind: PointerKind::Drag, pos: xf.to_doc(p), mods: mods(m, space), pressure: pen_pressure(ui, false) };
                        dispatch(app, &ev, view);
                    }
                    // Time held (Twirl, Pucker and Bloat keep applying); a stalled frame counts
                    // a quarter second at most.
                    if app.session.tool_wants_ticks() {
                        let dt = f64::from(ui.input(|i| i.unstable_dt).min(0.25));
                        let r = app.session.tool_tick(dt, view);
                        apply_requests(app, r);
                    }
                }
            }
        } else {
            ui.data_mut(|dd| dd.remove::<Drag>(drag_id(me)));
            match d {
                Drag::ZoomBox { start } => {
                    let r = egui::Rect::from_two_pos(start, p);
                    if let Some(vm) = app.view_mut() {
                        if r.width() > 8.0 && r.height() > 8.0 {
                            let a = xf.to_doc(r.min);
                            let b = xf.to_doc(r.max);
                            vm.center = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                            vm.zoom = (rect.width() as f64 / (b.x - a.x)).min(rect.height() as f64 / (b.y - a.y)).clamp(0.0313, 640.0);
                        } else {
                            let before = xf.to_doc(p);
                            vm.zoom = crate::state::next_zoom(vm.zoom, !m.alt);
                            let nx = Xf { rect, zoom: vm.zoom, center: vm.center, rot: vm.rotation.to_radians() };
                            vm.center += before - nx.to_doc(p);
                        }
                    }
                }
                Drag::Tool | Drag::TempSelect | Drag::Art { .. } => {
                    if !matches!(d, Drag::Art { .. }) {
                        let ev = PointerEvent { kind: PointerKind::Up, pos: xf.to_doc(p), mods: mods(m, space), pressure: pen_pressure(ui, false) };
                        dispatch(app, &ev, view);
                    }
                    if matches!(d, Drag::TempSelect | Drag::Art { temp: true })
                        && let Some(prev) = ui.data(|dd| dd.get_temp::<String>(temp_tool_id()))
                    {
                        app.restore_tool(&prev);
                    }
                }
                Drag::Pan { .. } | Drag::RotateView { .. } | Drag::Taken => {}
            }
        }
    } else if let Some(p) = hover
        && pointer.is_moving()
    {
        let ev = PointerEvent { kind: PointerKind::Move, pos: xf.to_doc(p), mods: mods(m, space), pressure: 1.0 };
        dispatch(app, &ev, view);
    }
    if resp.double_clicked()
        && let Some(p) = hover
    {
        let ev = PointerEvent { kind: PointerKind::DoubleClick, pos: xf.to_doc(p), mods: mods(m, space), pressure: 1.0 };
        let before = app.session.tool_id().to_string();
        dispatch(app, &ev, view);
        // A double-click on type switched a selection tool to the Type tool: the caret goes where
        // the type was clicked, so typing edits it at once.
        if before != "type" && app.session.tool_id() == "type" {
            for kind in [PointerKind::Down, PointerKind::Up] {
                dispatch(app, &PointerEvent { kind, ..ev }, view);
            }
        }
    }
    if drag.is_some() || pointer.is_moving() {
        ui.ctx().request_repaint();
    }
}

/// A Selection tool move dragged off the canvas (to `p`, over a panel) turns into a panel drag of
/// the selected art ([`widgets::PanelDrag::Art`]): the move is dropped, so the art stays where it
/// was, and the panel it is released on takes it (the Graphic Styles panel makes a style of it).
fn drag_art_out(app: &mut SplinxApp, ui: &Ui, resp: &egui::Response, p: Pos2, view: splinx_engine::ViewInfo) -> bool {
    let off = !ui.clip_rect().contains(p) || ui.ctx().layer_id_at(p).is_some_and(|l| l != resp.layer_id);
    let Some(st) = app.session.active().filter(|_| off && app.session.tool_id() == "selection") else { return false };
    // The Selection tool's interaction while it moves (or Alt-copies) the selection.
    if !st.interaction.as_ref().is_some_and(|i| i.label == "Move" || i.label == "Copy") {
        return false;
    }
    let ids = st.selection.objects.clone();
    if app.session.cancel_interaction().is_err() {
        return false;
    }
    // With nothing left to commit, the tool's mouse-up just returns it to rest.
    dispatch(app, &PointerEvent { kind: PointerKind::Up, pos: Point::ZERO, mods: Mods::default(), pressure: 1.0 }, view);
    egui::DragAndDrop::set_payload(ui.ctx(), widgets::PanelDrag::Art(ids));
    true
}

/// Send a pointer event to the active tool and act on UI requests (dialogs, tool switches).
/// What a frame's wheel and pinch input do to the view: (zoom factor, scroll to pan by). Pinches and
/// Cmd-scrolls zoom (egui reports both as `zoom_delta`), Alt-scrolls zoom, plain scrolls pan. With
/// General › Zoom with Mouse Wheel (`wheel_zooms`) plain scrolls zoom and Cmd-scrolls pan instead.
fn zoom_or_pan(zoom_delta: f64, scroll: egui::Vec2, m: egui::Modifiers, wheel_zooms: bool) -> (f64, egui::Vec2) {
    let mut factor = zoom_delta;
    if wheel_zooms && m.command {
        // egui made the Cmd-scroll a zoom by exp(dy / 200): give it back as the scroll it was.
        let dy = if factor > 0.0 { (factor.ln() * 200.0) as f32 } else { 0.0 };
        return (1.0, egui::vec2(scroll.x, scroll.y + dy));
    }
    if m.alt || wheel_zooms {
        if scroll.y != 0.0 {
            factor *= (f64::from(scroll.y) * 0.01).exp();
        }
        return (factor, egui::Vec2::ZERO);
    }
    if (factor - 1.0).abs() > 1e-6 { (factor, egui::Vec2::ZERO) } else { (factor, scroll) }
}

pub fn dispatch(app: &mut SplinxApp, ev: &PointerEvent, view: splinx_engine::ViewInfo) {
    let r = app.session.pointer(ev, view);
    // The artboard the Artboard tool makes active is the active one (the navigator's, the
    // Artboards panel's).
    if app.session.tool_id() == "artboard"
        && let Some(i) = app.session.tool_options()["active"].as_u64().and_then(|i| usize::try_from(i).ok())
        && let Some(v) = app.view_mut()
    {
        v.artboard = i;
    }
    apply_requests(app, r);
}

/// Act on what a tool event asked the UI for (dialogs, tool switches), or show its error.
pub fn apply_requests(app: &mut SplinxApp, r: splinx_engine::Result<Vec<splinx_engine::UiRequest>>) {
    match r {
        Ok(reqs) => {
            for r in reqs {
                match r {
                    splinx_engine::UiRequest::Dialog(kind, p) => crate::dialogs::open_tool_dialog(app, &kind, p),
                    splinx_engine::UiRequest::SwitchTool(t) => app.select_tool(&t),
                    splinx_engine::UiRequest::Status(msg) => app.status(msg),
                }
            }
        }
        Err(e) => app.status(e.to_string()),
    }
}

/// The transparency grid's 2 × 2-cell tile in the document's colours (Document Setup), cached per
/// look, and its cell size in screen points.
pub(crate) fn checker_texture(ctx: &egui::Context, setup: &splinx_doc::DocSetup) -> (egui::TextureHandle, f32) {
    let colors = setup.grid_colors.map(|c| crate::panels::c32(&c));
    let id = egui::Id::new("transparency-grid-tile");
    let cached = ctx.data(|d| d.get_temp::<([Color32; 2], egui::TextureHandle)>(id)).filter(|(c, _)| *c == colors);
    let tex = cached.map(|(_, t)| t).unwrap_or_else(|| {
        let [a, b] = colors;
        let img = egui::ColorImage::new([2, 2], vec![a, b, b, a]);
        let opts = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::NEAREST };
        let t = ctx.load_texture(TRANSPARENCY_GRID, img, opts);
        ctx.data_mut(|d| d.insert_temp(id, (colors, t.clone())));
        t
    });
    (tex, setup.grid_size.cell())
}

/// (GPU ray tracing, smooth images) for the canvas render: Performance › GPU Performance, and
/// File Handling › Display Bitmaps as Anti-aliased Images in Pixel Preview (`pixel`: Pixel
/// Preview's 1 pixel per point render).
pub(crate) fn canvas_render_flags(p: &splinx_engine::Prefs, pixel: bool) -> (bool, bool) {
    (p.gpu_performance, !pixel || p.anti_aliased_bitmaps)
}

/// Do `a` and `b` show the same view of the same document (the art may differ)?
fn same_view(a: &CacheKey, b: &CacheKey) -> bool {
    CacheKey { revision: b.revision, ..a.clone() } == *b
}

/// General › Anti-aliased Artwork: smooth edges on screen, or hard ones.
pub(crate) fn canvas_anti_alias(p: &splinx_engine::Prefs) -> splinx_render::AntiAlias {
    if p.anti_aliased_artwork { splinx_render::AntiAlias::Art } else { splinx_render::AntiAlias::None }
}

/// The canvas with no document open when the Home screen is off: the pasteboard and a hint.
fn empty_workspace(ui: &mut Ui, rect: egui::Rect, t: &Tokens) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, t.pasteboard);
    let hint = tl!("No document open: File › New (⌘N) or File › Open (⌘O)");
    p.text(rect.center(), egui::Align2::CENTER_CENTER, hint, egui::FontId::proportional(13.0), t.text_dim);
}

/// Name of the transparency grid's texture.
pub(crate) const TRANSPARENCY_GRID: &str = "transparency grid";

/// The transparency grid over the artboard `ab` (screen corners `quad`): one textured quad whose
/// cells stay `cell` screen points at every zoom and turn with a rotated view.
fn checker(p: &egui::Painter, quad: &[Pos2], ab: Rect, zoom: f64, tex: egui::TextureId, cell: f32) {
    let mut mesh = egui::Mesh::with_texture(tex);
    // Two cells per texture repeat.
    let per = (2.0 * cell as f64 / zoom).max(1e-9);
    let (u, v) = ((ab.width() / per) as f32, (ab.height() / per) as f32);
    for (pos, uv) in quad.iter().zip([pos2(0.0, 0.0), pos2(u, 0.0), pos2(u, v), pos2(0.0, v)]) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *pos, uv, color: Color32::WHITE });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(Shape::mesh(mesh));
}

/// How the document grid is drawn (Preferences › Guides & Grid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridLook {
    /// Gridlines; subdivisions are drawn fainter.
    pub color: Color32,
    /// Dots where the lines cross, instead of lines.
    pub dots: bool,
    /// Under the art (Grids In Back), else over it.
    pub in_back: bool,
}

impl GridLook {
    pub(crate) fn of(p: &splinx_engine::Prefs) -> Self {
        let color = splinx_color::Color::from_hex(&p.grid_color).map_or(Color32::from_gray(200), |c| {
            let [r, g, b, _] = c.to_rgba8(1.0);
            Color32::from_rgb(r, g, b)
        });
        Self { color, dots: p.grid_style == "dots", in_back: p.grids_in_back }
    }
}

fn grid(p: &egui::Painter, xf: &Xf, spacing: f64, subdiv: u32, look: &GridLook) {
    let r = xf.rect;
    let a = xf.to_doc(r.min);
    let b = xf.to_doc(r.max);
    let sub = spacing / subdiv.max(1) as f64;
    let step = if sub * xf.zoom >= 6.0 { sub } else { spacing };
    if step * xf.zoom < 4.0 {
        return;
    }
    let is_major = |v: f64| (v / spacing - (v / spacing).round()).abs() < 1e-6;
    let minor = look.color.gamma_multiply(0.45);
    let first = |v: f64| (v / step).floor() * step;
    let (mut xs, mut ys) = (vec![], vec![]);
    let mut x = first(a.x);
    while x <= b.x && xs.len() < 4096 {
        xs.push((xf.to_screen(Point::new(x, 0.0)).x, is_major(x)));
        x += step;
    }
    let mut y = first(a.y);
    while y <= b.y && ys.len() < 4096 {
        ys.push((xf.to_screen(Point::new(0.0, y)).y, is_major(y)));
        y += step;
    }
    if look.dots {
        // A dot where gridlines cross: the subdivisions' too when there aren't too many.
        let all = xs.len() * ys.len() <= 40_000;
        for (sx, mx) in &xs {
            for (sy, my) in &ys {
                let major = *mx && *my;
                if major || all {
                    let d = if major { 2.0 } else { 1.0 };
                    p.rect_filled(egui::Rect::from_center_size(pos2(*sx, *sy), vec2(d, d)), 0.0, if major { look.color } else { minor });
                }
            }
        }
        return;
    }
    for (sx, major) in xs {
        p.line_segment([pos2(sx, r.top()), pos2(sx, r.bottom())], Stroke::new(1.0, if major { look.color } else { minor }));
    }
    for (sy, major) in ys {
        p.line_segment([pos2(r.left(), sy), pos2(r.right(), sy)], Stroke::new(1.0, if major { look.color } else { minor }));
    }
}

/// The pixel grid (Pixel Preview zoomed in past 600%): a hairline between whole points.
fn pixel_grid(p: &egui::Painter, xf: &Xf) {
    let r = xf.rect;
    let (a, b) = (xf.to_doc(r.min), xf.to_doc(r.max));
    let c = Color32::from_black_alpha(28);
    let mut x = a.x.floor();
    while x <= b.x {
        let sx = xf.to_screen(Point::new(x, 0.0)).x;
        p.line_segment([pos2(sx, r.top()), pos2(sx, r.bottom())], Stroke::new(1.0, c));
        x += 1.0;
    }
    let mut y = a.y.floor();
    while y <= b.y {
        let sy = xf.to_screen(Point::new(0.0, y)).y;
        p.line_segment([pos2(r.left(), sy), pos2(r.right(), sy)], Stroke::new(1.0, c));
        y += 1.0;
    }
}

/// A ruler label for `v` (in the ruler's unit) on a ruler whose labels are `step` apart: whole
/// numbers, or as many decimals as the step has.
pub(crate) fn ruler_label(v: f64, step: f64) -> String {
    let decimals = if step >= 1.0 { 0 } else { (-step.log10()).ceil() as usize };
    let s = format!("{v:.decimals$}");
    if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') { "0".into() } else { s }
}

/// The rulers, numbered in `unit` (the General unit).
/// The top ruler, the left ruler and the box where they meet.
fn ruler_rects(full: egui::Rect) -> [egui::Rect; 3] {
    let top = egui::Rect::from_min_max(pos2(full.left() + RULER, full.top()), pos2(full.right(), full.top() + RULER));
    let left = egui::Rect::from_min_max(pos2(full.left(), full.top() + RULER), pos2(full.left() + RULER, full.bottom()));
    [top, left, egui::Rect::from_min_size(full.min, vec2(RULER, RULER))]
}

/// A drag from a ruler onto the canvas makes a guide where the button is released: a horizontal
/// one from the top ruler, a vertical one from the left ruler. Released anywhere else, it makes
/// none.
fn ruler_guides(app: &mut SplinxApp, ui: &Ui, full: egui::Rect, canvas: egui::Rect, xf: &Xf, t: &Tokens, pane: usize) {
    let [top, left, _] = ruler_rects(full);
    for (r, vertical, id) in [(top, false, "ruler-top"), (left, true, "ruler-left")] {
        let resp = ui.interact(r, pane_id(id, pane), Sense::drag());
        let Some(p) = resp.interact_pointer_pos().filter(|p| canvas.contains(*p)) else { continue };
        if resp.drag_stopped() {
            let d = xf.to_doc(p);
            // The new guide shows even if guides were hidden.
            app.ui.view.guides = true;
            if let Err(e) = app.run("guide.add", json!({ "vertical": vertical, "pos": if vertical { d.x } else { d.y } })) {
                app.status(e);
            }
        } else if resp.dragged() {
            let line =
                if vertical { [pos2(p.x, canvas.top()), pos2(p.x, canvas.bottom())] } else { [pos2(canvas.left(), p.y), pos2(canvas.right(), p.y)] };
            ui.painter_at(canvas).line_segment(line, Stroke::new(1.0, t.guide));
        }
    }
}

/// Where the rulers count from: the active artboard's top-left corner (artboard rulers), or the canvas origin
/// (View › Rulers › Change to Global Rulers).
pub(crate) fn ruler_origin(app: &SplinxApp) -> Point {
    if app.ui.view.global_rulers {
        return Point::ZERO;
    }
    let Some(d) = app.session.active() else { return Point::ZERO };
    let i = app.view().map_or(0, |v| v.artboard).min(d.doc.artboards.len().saturating_sub(1));
    d.doc.artboards.get(i).map_or(Point::ZERO, |a| Point::new(a.rect.x0, a.rect.y0))
}

/// The rulers, numbered in `unit` (the General unit) from `origin` (document points).
fn rulers(ui: &Ui, full: egui::Rect, xf: &Xf, hover: Option<Point>, unit: Unit, origin: Point, t: &Tokens) {
    let p = ui.painter();
    let [top, left, corner] = ruler_rects(full);
    for r in [top, left, corner] {
        p.rect_filled(r, 0.0, t.ruler);
    }
    p.line_segment([top.left_bottom(), top.right_bottom()], Stroke::new(1.0, t.border));
    p.line_segment([left.right_top(), left.right_bottom()], Stroke::new(1.0, t.border));
    // Crosshair in the origin box.
    p.line_segment([corner.center() - vec2(4.0, 0.0), corner.center() + vec2(4.0, 0.0)], Stroke::new(1.0, t.ruler_tick));
    p.line_segment([corner.center() - vec2(0.0, 4.0), corner.center() + vec2(0.0, 4.0)], Stroke::new(1.0, t.ruler_tick));
    // Pick a label step (in `unit`) that gives ≥ 50 px between labels; positions below are in `unit`
    // (`per` points each).
    let per = unit.points();
    let steps = [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0];
    let step = steps.iter().copied().find(|s| s * per * xf.zoom >= 50.0).unwrap_or(10000.0);
    let minor = step / 10.0;
    let font = egui::FontId::proportional(9.5);
    // ruler values: document points less the origin, in `unit`
    let a = xf.to_doc(top.left_top()) - origin.to_vec2();
    let b = xf.to_doc(top.right_top()) - origin.to_vec2();
    let clip_top = p.with_clip_rect(top);
    let mut x = (a.x / per / minor).floor() * minor;
    while x * per <= b.x {
        let sx = xf.to_screen(Point::new(x * per + origin.x, 0.0)).x;
        let is_major = ((x / step).round() * step - x).abs() < minor * 0.01;
        let is_mid = ((x / (step / 2.0)).round() * (step / 2.0) - x).abs() < minor * 0.01;
        let len = if is_major {
            RULER
        } else if is_mid {
            7.0
        } else {
            4.0
        };
        clip_top.line_segment([pos2(sx, top.bottom() - len), pos2(sx, top.bottom())], Stroke::new(1.0, t.ruler_tick));
        if is_major {
            clip_top.text(pos2(sx + 2.0, top.top() + 1.0), egui::Align2::LEFT_TOP, ruler_label(x, step), font.clone(), t.ruler_tick);
        }
        x += minor;
    }
    let a = xf.to_doc(left.left_top()) - origin.to_vec2();
    let b = xf.to_doc(left.left_bottom()) - origin.to_vec2();
    let clip_left = p.with_clip_rect(left);
    let mut y = (a.y / per / minor).floor() * minor;
    while y * per <= b.y {
        let sy = xf.to_screen(Point::new(0.0, y * per + origin.y)).y;
        let is_major = ((y / step).round() * step - y).abs() < minor * 0.01;
        let is_mid = ((y / (step / 2.0)).round() * (step / 2.0) - y).abs() < minor * 0.01;
        let len = if is_major {
            RULER
        } else if is_mid {
            7.0
        } else {
            4.0
        };
        clip_left.line_segment([pos2(left.right() - len, sy), pos2(left.right(), sy)], Stroke::new(1.0, t.ruler_tick));
        if is_major {
            // Vertical labels read top-to-bottom, one digit per line like Illustrator.
            let s = ruler_label(y, step);
            for (k, ch) in s.chars().enumerate() {
                clip_left.text(
                    pos2(left.left() + 4.0, sy + 2.0 + k as f32 * 8.5),
                    egui::Align2::LEFT_TOP,
                    ch.to_string(),
                    font.clone(),
                    t.ruler_tick,
                );
            }
        }
        y += minor;
    }
    if let Some(h) = hover {
        let s = xf.to_screen(h);
        clip_top.line_segment([pos2(s.x, top.top()), pos2(s.x, top.bottom())], Stroke::new(1.0, t.text));
        clip_left.line_segment([pos2(left.left(), s.y), pos2(left.right(), s.y)], Stroke::new(1.0, t.text));
    }
}

pub(crate) fn to_screen_path(bp: &BezPath, xf: &Xf) -> Vec<Vec<Pos2>> {
    // Flatten for drawing: a polyline per subpath (tolerance ~0.25 screen px).
    let mut out: Vec<Vec<Pos2>> = vec![];
    let a = xf.affine();
    let mut t = bp.clone();
    t.apply_affine(a);
    let mut cur: Vec<Pos2> = vec![];
    kurbo_flatten(&t, 0.25, &mut |el| match el {
        PathEl::MoveTo(p) => {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            cur.push(pos2(p.x as f32, p.y as f32));
        }
        PathEl::LineTo(p) => cur.push(pos2(p.x as f32, p.y as f32)),
        PathEl::ClosePath => {
            if let Some(f) = cur.first().copied() {
                cur.push(f);
            }
        }
        _ => {}
    });
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

fn stroke_path(p: &egui::Painter, bp: &BezPath, xf: &Xf, s: Stroke) {
    for line in to_screen_path(bp, xf) {
        p.add(Shape::line(line, s));
    }
}

fn c32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Outline of a node for highlighting (paths, compound children, area type frames, other
/// text/image bounds).
pub(crate) fn node_outline(n: &Node) -> BezPath {
    node_outline_in(n, None)
}

/// [`node_outline`] with the document, so symbol instances show their symbol's art's box (an instance alone only
/// knows a placeholder box: a clip's art keeps its own size).
pub(crate) fn node_outline_in(n: &Node, doc: Option<&splinx_doc::Document>) -> BezPath {
    let mut bp = BezPath::new();
    walk_drawn(n, &mut |c| match &c.kind {
        NodeKind::Path { path, .. } => bp.extend(path.to_bezpath()),
        // Area type shows its frame: the type area Direct Selection reshapes.
        NodeKind::Text(t) if c.perspective.is_none() && matches!(t.kind, splinx_doc::TextKind::Area { .. }) => {
            if let Some(frame) = t.area_frame() {
                bp.extend(frame.to_bezpath());
            }
        }
        NodeKind::Text(_) | NodeKind::Image(_) | NodeKind::SymbolInstance { .. } => {
            if let Some(b) = doc.and_then(|d| d.instance_bounds(c, false)).or_else(|| c.geometric_bounds()) {
                bp.extend(splinx_geom::shapes::rectangle(b).to_bezpath());
            }
        }
        // An envelope shows its mesh (or top object), not its content.
        NodeKind::Envelope { .. } => {
            if let Some((lines, _)) = splinx_doc::live::envelope_overlay(c) {
                bp.extend(lines.to_bezpath());
            }
        }
        _ => {}
    });
    bp
}

/// [`Node::walk`] over what a selection highlight shows: an envelope's content is left out (the
/// envelope shows its mesh instead).
fn walk_drawn<'a>(n: &'a Node, f: &mut impl FnMut(&'a Node)) {
    f(n);
    if matches!(n.kind, NodeKind::Envelope { .. }) {
        return;
    }
    for c in n.children().into_iter().flatten() {
        walk_drawn(c, f);
    }
}

/// The topmost editable object under document point `p` at `zoom` (the Selection Tolerance and
/// Object Selection by Path Only preferences, as the selection tools hit).
pub(crate) fn hit_at(app: &SplinxApp, p: Point, zoom: f64) -> Option<splinx_doc::hit::Hit> {
    let prefs = &app.session.prefs;
    let opt = splinx_doc::hit::HitOptions {
        tol: prefs.selection_tolerance / zoom.max(1e-9),
        outline: app.ui.view.outline,
        path_only: prefs.object_selection_by_path_only,
        type_path_only: prefs.type_selection_by_path_only,
    };
    splinx_doc::hit::hit_test(&app.session.active()?.doc, p, opt)
}

/// Right-click: the object under the pointer is selected first unless it already is, then the
/// context menu lists what applies to the selection ([`crate::menus::context_items`]).
fn context_menu(app: &mut SplinxApp, resp: &egui::Response, xf: &Xf) {
    if resp.secondary_clicked()
        && let Some(p) = resp.interact_pointer_pos()
        && let Some(st) = app.session.active()
        && let Some(top) = hit_at(app, xf.to_doc(p), xf.zoom).map(|h| h.top_object(st.isolation))
        && !st.selection.contains(top)
    {
        // A locked or hidden object can't be selected; the menu is then for the selection as is.
        let _ = app.run("select.set", json!({ "ids": [top.0] }));
    }
    let mut clicked = None;
    resp.context_menu(|ui| crate::menus::context_menu_body(app, ui, &mut clicked));
    if let Some((id, p)) = clicked {
        crate::menus::invoke(app, &id, p);
    }
}

/// A panel drag ([`widgets::PanelDrag`]) dropped on art acts on the object under the pointer,
/// selected or not: a paint (swatches, a Fill/Stroke proxy, the Gradient panel's thumbnail) goes
/// to its active proxy (`paint.setFill`/`paint.setStroke` with its `ids`; a gradient fits it), the
/// Appearance panel's thumbnail gives the object (the topmost one hit) the appearance it carries
/// (`appearance.copyFrom`), a graphic style is applied to it (`graphicStyle.apply`; with Alt, on
/// top of its appearance). A chip follows the pointer meanwhile.
fn panel_drop(app: &mut SplinxApp, ui: &Ui, resp: &egui::Response, xf: &Xf) {
    crate::panels::swatches::drag_preview(app, ui.ctx());
    let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else { return };
    // Not through a floating panel over the canvas.
    if ui.ctx().layer_id_at(pos).is_some_and(|l| l != resp.layer_id) {
        return;
    }
    let Some(d) = resp.dnd_release_payload::<widgets::PanelDrag>() else { return };
    // A symbol from the Symbols panel: an instance centred where it is dropped, on art or not.
    if let widgets::PanelDrag::Symbol(name) = &*d {
        let at = xf.to_doc(pos);
        if let Err(e) = app.run("symbol.place", json!({"name": name, "x": at.x, "y": at.y})) {
            app.status(e);
        }
        return;
    }
    let Some(hit) = hit_at(app, xf.to_doc(pos), xf.zoom) else { return };
    let Some(st) = app.session.active() else { return };
    let (cmd, params) = match &*d {
        widgets::PanelDrag::Paint { params, .. } => {
            // Colour groups paint nothing.
            if params.is_null() {
                return;
            }
            let mut params = params.clone();
            params["ids"] = json!([splinx_tools::xform::paint_owner(&st.doc, hit.leaf).0]);
            params["focus"] = json!(false);
            (crate::panels::proxy_cmd(app, false), params)
        }
        widgets::PanelDrag::Appearance(source) => {
            let target = hit.top_object(st.isolation);
            if target == *source {
                return;
            }
            ("appearance.copyFrom", json!({"source": source.0, "ids": [target.0]}))
        }
        widgets::PanelDrag::GraphicStyle(name) => {
            let add = ui.input(|i| i.modifiers.alt);
            ("graphicStyle.apply", json!({"name": name, "ids": [hit.top_object(st.isolation).0], "add": add}))
        }
        // A brush from the Brushes panel: the path it lands on takes it (a compound path as a whole).
        widgets::PanelDrag::Brush { name, .. } => {
            ("brush.apply", json!({"name": name, "ids": [splinx_tools::xform::paint_owner(&st.doc, hit.leaf).0]}))
        }
        // Art dragged back onto the canvas: its move was already dropped. (A symbol was placed
        // above.)
        widgets::PanelDrag::Art(_) | widgets::PanelDrag::Symbol(_) => return,
    };
    if let Err(e) = app.run(cmd, params) {
        app.status(e);
    }
}

/// Track mattes, which the canvas doesn't draw, as dashed outlines in their layer's colour: all of them with the
/// Timeline closed, the selected ones with it open. A view only; a matte is clicked on its outline.
fn matte_outlines(app: &SplinxApp, p: &egui::Painter, xf: &Xf) {
    let Some(st) = app.session.active() else { return };
    let Some(anim) = st.doc.animation.as_deref().filter(|a| !a.mattes.is_empty()) else { return };
    let mut seen = Vec::new();
    for m in &anim.mattes {
        if seen.contains(&m.matte) || (app.timeline.open && !st.selection.contains(m.matte)) {
            continue;
        }
        seen.push(m.matte);
        let Some(n) = st.doc.node(m.matte).filter(|n| n.visible) else { continue };
        let s = Stroke::new(1.0, c32(st.doc.layer_color(m.matte)));
        for line in to_screen_path(&node_outline(n), xf) {
            p.extend(Shape::dashed_line(&line, s, 4.0, 3.0));
        }
    }
}

fn hover_highlight(app: &SplinxApp, p: &egui::Painter, xf: &Xf) {
    // Smart Guides › Object Highlighting (with Smart Guides on).
    if !(app.ui.view.smart_guides && app.session.prefs.object_highlighting) {
        return;
    }
    let Some(h) = app.hover_doc else { return };
    if app.session.tool_busy() || !matches!(app.session.tool_id(), "selection" | "directSelection" | "groupSelection") {
        return;
    }
    let Some(st) = app.session.active() else { return };
    let Some(hit) = hit_at(app, h, xf.zoom) else { return };
    let id = if app.session.tool_id() == "selection" { hit.top_object(st.isolation) } else { hit.leaf };
    if st.selection.contains(id) {
        return;
    }
    if let Some(n) = st.doc.node(id) {
        let color = c32(st.doc.layer_color(id));
        stroke_path(p, &node_outline_in(n, Some(&st.doc)), xf, Stroke::new(1.5, color));
    }
}

/// Selected anchors are drawn slightly deeper than the layer colour (#4f80ff → #3d82ff for Layer 1).
fn selected_anchor(c: Color32) -> Color32 {
    if c == Color32::from_rgb(0x4f, 0x80, 0xff) { Color32::from_rgb(0x3d, 0x82, 0xff) } else { c }
}

/// How anchors and handles look (Selection & Anchor Display › Anchor Points, Handle, and Bounding
/// Box Display).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AnchorLook {
    /// The anchor square's side with the Direct Selection family (one less otherwise).
    pub size: f32,
    /// The handle dot's radius.
    pub handle: f32,
    /// Handles drawn as rings (Hollow) rather than dots.
    pub hollow: bool,
    /// Enlarge the anchor under the pointer.
    pub hover: bool,
    /// Show handles when more than one anchor is selected.
    pub many_handles: bool,
}

impl AnchorLook {
    pub(crate) fn of(p: &splinx_engine::Prefs) -> Self {
        // Size 3 (the default) is the 5-point square and 2.75-point dot drawn before.
        let k = (p.anchor_size.clamp(1, 7) as f32 + 2.0) / 5.0;
        let large = p.handle_style == "large";
        Self {
            size: 5.0 * k,
            handle: 2.75 * k * if large { 1.6 } else { 1.0 },
            hollow: p.handle_style == "hollow",
            hover: p.highlight_anchors_on_hover,
            many_handles: p.show_handles_multiple_anchors,
        }
    }

    /// A handle at `c` in `color`.
    fn paint_handle(&self, p: &egui::Painter, c: Pos2, color: Color32) {
        if self.hollow {
            p.circle_filled(c, self.handle, Color32::WHITE);
            p.circle_stroke(c, self.handle, Stroke::new(1.0, color));
        } else {
            p.circle_filled(c, self.handle, color);
        }
    }
}

fn anchor_square(p: &egui::Painter, c: Pos2, color: Color32, filled: bool, size: f32) {
    let r = egui::Rect::from_center_size(c, vec2(size, size));
    if filled {
        p.rect_filled(r, 0.0, color);
    } else {
        p.rect_filled(r, 0.0, Color32::WHITE);
        p.rect_stroke(r, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
    }
}

/// Type → Show Hidden Characters: spaces as dots, ¶ at paragraph ends, # at the end of a story.
fn hidden_chars_overlay(app: &SplinxApp, p: &egui::Painter, xf: &Xf) {
    let Some(st) = app.session.active() else { return };
    let clip = p.clip_rect();
    let color = Color32::from_rgb(0x4f, 0x9d, 0xff);
    let font = egui::FontId::proportional(((10.0 * xf.zoom) as f32).clamp(7.0, 18.0));
    st.doc.walk(|n| {
        let NodeKind::Text(tx) = &n.kind else { return };
        if !n.visible || n.geometric_bounds().is_none_or(|b| !xf.rect_to_screen(b).intersects(clip)) {
            return;
        }
        let lay = splinx_text::layout(splinx_text::FontDb::global(), tx);
        if lay.on_path {
            return;
        }
        let text = tx.plain_text();
        let to = |q: Point| xf.to_screen(tx.xf * q);
        for g in &lay.glyphs {
            if text.get(g.byte..).is_some_and(|s| s.starts_with(' ')) {
                p.circle_filled(to(Point::new(g.origin.x + g.advance / 2.0, g.origin.y - 3.0)), 1.2, color);
            }
        }
        for (i, line) in lay.lines.iter().enumerate() {
            let last = i + 1 == lay.lines.len();
            let breaks = text.get(line.end..).is_some_and(|s| s.starts_with('\n'));
            let (glyph, at) = if last && line.end >= text.len() {
                ("#", true)
            } else if breaks {
                ("¶", true)
            } else {
                ("", false)
            };
            if at {
                p.text(to(Point::new(line.x1 + 1.0, line.baseline)), egui::Align2::LEFT_BOTTOM, glyph, font.clone(), color);
            }
        }
    });
}

/// Text threads of the selected frames: a line from each frame's out port (bottom right) to the
/// next frame's in port (top left), like Illustrator's thread indicators.
fn thread_overlay(app: &SplinxApp, p: &egui::Painter, xf: &Xf) {
    let Some(st) = app.session.active() else { return };
    for thread in &st.doc.text_threads {
        if !thread.iter().any(|id| st.selection.objects.contains(id)) {
            continue;
        }
        let color = c32(st.doc.layer_color(thread[0]));
        let frames: Vec<splinx_geom::Rect> = thread.iter().filter_map(|id| st.doc.node(*id).and_then(|n| n.geometric_bounds())).collect();
        for w in frames.windows(2) {
            let (out, inp) = (xf.to_screen(Point::new(w[0].x1, w[0].y1)), xf.to_screen(Point::new(w[1].x0, w[1].y0)));
            p.line_segment([out, inp], Stroke::new(1.0, color));
            for port in [out, inp] {
                p.rect_filled(egui::Rect::from_center_size(port, egui::vec2(7.0, 7.0)), 0.0, Color32::WHITE);
                p.rect_stroke(egui::Rect::from_center_size(port, egui::vec2(7.0, 7.0)), 0.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
                p.line_segment([port - egui::vec2(2.0, 0.0), port + egui::vec2(2.0, 0.0)], Stroke::new(1.0, color));
            }
        }
    }
}

/// The slices (unless View → Hide Slices): user and object slices outlined in the Slices
/// preferences' line colour, auto slices dashed and dimmer, each numbered at its top left (Show
/// Slice Numbers); selected slices have a bolder outline. The layout is cached per revision.
fn slice_overlay(app: &mut SplinxApp, p: &egui::Painter, xf: &Xf) {
    let Some(st) = app.session.active() else { return };
    let key = (st.uid, st.revision);
    let slices = match &app.canvas.slices {
        Some((k, s)) if *k == key => s.clone(),
        _ => {
            let s = std::sync::Arc::new(st.doc.slice_layout());
            app.canvas.slices = Some((key, s.clone()));
            s
        }
    };
    if slices.is_empty() {
        return;
    }
    let prefs = &app.session.prefs;
    let line = splinx_color::Color::from_hex(&prefs.slice_line_color).map_or(Color32::from_rgb(0xff, 0x3f, 0x3f), |c| {
        let [r, g, b, _] = c.to_rgba8(1.0);
        Color32::from_rgb(r, g, b)
    });
    let dim = line.gamma_multiply(0.55);
    let selected = &st.selection.slices;
    let objects = &st.selection.objects;
    for a in slices.iter() {
        let auto = a.source == splinx_doc::SliceSource::Auto;
        let on = a.id.is_some_and(|id| selected.contains(&id) || objects.contains(&id));
        let q = xf.quad(a.rect);
        let ring: Vec<Pos2> = q.iter().chain(q.first()).copied().collect();
        if auto {
            p.extend(Shape::dashed_line(&ring, Stroke::new(1.0, dim), 3.0, 3.0));
        } else {
            p.add(Shape::line(ring, Stroke::new(if on { 2.0 } else { 1.0 }, line)));
        }
        if prefs.show_slice_numbers
            && let Some(tl) = q.first()
        {
            let font = egui::FontId::proportional(9.0);
            let galley = p.layout_no_wrap(format!("{:02}", a.number), font, Color32::WHITE);
            let badge = egui::Rect::from_min_size(*tl + vec2(1.0, 1.0), galley.size() + vec2(6.0, 2.0));
            p.rect_filled(badge, CornerRadius::ZERO, if auto { dim } else { line });
            p.galley(badge.min + vec2(3.0, 1.0), galley, Color32::WHITE);
        }
    }
}

/// The print tiling (View → Show Print Tiling, or the Print Tiling tool): each page of the
/// document's print settings as `print.preview` lays it out, its paper edge and its imageable
/// area dashed, numbered at its top left; tiles outside the tile range dimmer. Cached per revision.
/// View › Rulers › Show Video Rulers: each artboard's action-safe area (dashed), title-safe area (solid) and centre
/// marks (a cross at the centre and a tick at the middle of each edge), from [`splinx_engine::cmd::safe_areas`].
fn video_safe_overlay(p: &egui::Painter, xf: &Xf, artboards: &[splinx_doc::Artboard], t: &Tokens) {
    use splinx_engine::cmd::safe_areas::{ACTION_SAFE, TITLE_SAFE, safe_areas};
    let color = t.text_dim;
    let font = egui::FontId::proportional(9.5);
    for ab in artboards {
        let a = safe_areas(ab.rect, ACTION_SAFE, TITLE_SAFE);
        let ring = |r: Rect| {
            let q = xf.quad(r);
            q.iter().chain(q.first()).copied().collect::<Vec<Pos2>>()
        };
        p.extend(Shape::dashed_line(&ring(a.action), Stroke::new(1.0, color), 5.0, 3.0));
        p.add(Shape::closed_line(xf.quad(a.title), Stroke::new(1.0, color)));
        // the labels inside each area's top-left corner, where nothing else is drawn
        let label = |r: Rect, s: &str| {
            p.text(xf.to_screen(Point::new(r.x0, r.y0)) + vec2(3.0, 2.0), egui::Align2::LEFT_TOP, s, font.clone(), color);
        };
        if xf.rect_to_screen(ab.rect).width() > 160.0 {
            label(a.action, "Action safe");
            label(a.title, "Title safe");
        }
        // centre cross, 6 % of the shorter side across, and ticks at the edges' midpoints
        let c = a.center;
        let arm = ab.rect.width().min(ab.rect.height()) * 0.03;
        let seg = |u: Point, v: Point| p.line_segment([xf.to_screen(u), xf.to_screen(v)], Stroke::new(1.0, color));
        seg(Point::new(c.x - arm, c.y), Point::new(c.x + arm, c.y));
        seg(Point::new(c.x, c.y - arm), Point::new(c.x, c.y + arm));
        let r = ab.rect;
        seg(Point::new(c.x, r.y0), Point::new(c.x, r.y0 + arm));
        seg(Point::new(c.x, r.y1), Point::new(c.x, r.y1 - arm));
        seg(Point::new(r.x0, c.y), Point::new(r.x0 + arm, c.y));
        seg(Point::new(r.x1, c.y), Point::new(r.x1 - arm, c.y));
    }
}

fn print_tiling_overlay(app: &mut SplinxApp, p: &egui::Painter, xf: &Xf) {
    let Some(st) = app.session.active() else { return };
    let key = (st.uid, st.revision);
    let pages = match &app.canvas.print_tiling {
        Some((k, pages)) if *k == key => pages.clone(),
        _ => {
            // Settings that can't print have no pages to show.
            let pages = std::sync::Arc::new(splinx_engine::cmd::printtiling::pages(&st.doc).unwrap_or_default());
            app.canvas.print_tiling = Some((key, pages.clone()));
            pages
        }
    };
    let font = egui::FontId::proportional(10.0);
    let ring = |r: [f64; 4]| {
        let q = xf.quad(Rect::new(r[0], r[1], r[2], r[3]));
        q.iter().chain(q.first()).copied().collect::<Vec<Pos2>>()
    };
    for page in pages.iter() {
        let color = if page.printed { PRINT_TILING } else { PRINT_TILING.gamma_multiply(0.45) };
        p.add(Shape::line(ring(page.page), Stroke::new(0.75, color)));
        let inner = ring(page.imageable);
        p.extend(Shape::dashed_line(&inner, Stroke::new(1.0, color), 4.0, 3.0));
        if let Some(corner) = inner.iter().copied().reduce(|a, b| pos2(a.x.min(b.x), a.y.min(b.y))) {
            p.text(corner + vec2(3.0, 2.0), egui::Align2::LEFT_TOP, page.number.to_string(), font.clone(), color);
        }
    }
}

/// The print tiling's lines: a neutral grey that reads on the paper and on the pasteboard.
const PRINT_TILING: Color32 = Color32::from_gray(96);

fn selection_overlay(app: &mut SplinxApp, p: &egui::Painter, xf: &Xf) {
    // The Selection tool's bounding box (rotated with the objects after a rotation).
    let show_box = app.session.tool_id() == "selection"
        && app.ui.view.bounding_box
        && app.session.active().is_some_and(|st| !st.selection.is_empty() && st.selection.anchors.is_empty());
    let bbox = if show_box { app.selection_box() } else { None };
    let app = &*app;
    let Some(st) = app.session.active() else { return };
    let tool = app.session.tool_id();
    let direct = matches!(tool, "directSelection" | "pen" | "addAnchor" | "deleteAnchor" | "anchorPoint" | "curvature");
    let look = AnchorLook::of(&app.session.prefs);
    let (big, small) = (look.size, look.size - 1.0);
    // Show handles when multiple anchors are selected (off: handles only with one anchor selected).
    let anchors_selected: usize = st
        .selection
        .objects
        .iter()
        .map(|id| match st.selection.partial(*id) {
            Some(set) => set.len(),
            None if direct => st.doc.node(*id).and_then(|n| n.path_data()).map_or(0, |pd| pd.anchor_count()),
            None => 0,
        })
        .sum();
    let handles = look.many_handles || anchors_selected <= 1;
    // Highlight anchors on mouse over: the anchor under the pointer, within the selection tolerance.
    let hover_tol = app.session.prefs.selection_tolerance + 1.0;
    let hovered = |sp: Pos2| look.hover && direct && app.hover_doc.is_some_and(|h| xf.to_screen(h).distance(sp) <= hover_tol as f32);
    for id in &st.selection.objects {
        let Some(n) = st.doc.node(*id) else { continue };
        let color = c32(st.doc.layer_color(*id));
        let partial = st.selection.partial(*id);
        // A live equation reads as one object, like type: its bounding box only (glyph anchors
        // show with the Direct Selection tool).
        if n.equation.is_some() && !direct && partial.is_none() {
            continue;
        }
        // Path outlines.
        stroke_path(p, &node_outline_in(n, Some(&st.doc)), xf, Stroke::new(1.0, color));
        // Anchors (and handles for selected anchors in direct mode); a mesh envelope's points.
        walk_drawn(n, &mut |c| {
            if let Some((_, Some(grid))) = splinx_doc::live::envelope_overlay(c) {
                for q in &grid.points {
                    anchor_square(p, xf.to_screen(q.p), color, false, if direct { big } else { small });
                }
                return;
            }
            let NodeKind::Path { path, .. } = &c.kind else { return };
            for (si, ai, a) in path.anchors() {
                let sel = match partial {
                    Some(set) => set.contains(&(si, ai)),
                    None => !direct || c.id == *id,
                };
                let sp = xf.to_screen(a.p);
                if sel && handles && (direct || partial.is_some()) {
                    for h in [a.h_in, a.h_out] {
                        if h.distance(a.p) > 1e-6 {
                            let hp = xf.to_screen(h);
                            p.line_segment([sp, hp], Stroke::new(1.0, color));
                            look.paint_handle(p, hp, color);
                        }
                    }
                }
                let size = if partial.is_some() || direct { big } else { small };
                anchor_square(
                    p,
                    sp,
                    if sel && partial.is_some() { selected_anchor(color) } else { color },
                    sel,
                    if hovered(sp) { size + 3.0 } else { size },
                );
            }
        });
        // Centre point (Attributes panel → Show Center).
        if n.shows_center()
            && let Some(b) = n.geometric_bounds()
        {
            anchor_square(p, xf.to_screen(b.center()), color, true, 4.0);
        }
        // Text: baseline marker (area type shows its frame instead, which may not be a rectangle).
        if let NodeKind::Text(tx) = &n.kind
            && !matches!(tx.kind, splinx_doc::TextKind::Area { .. })
        {
            let o = xf.to_screen(tx.xf * Point::ZERO);
            let b = n.geometric_bounds().unwrap_or_default();
            let e = xf.to_screen(Point::new(b.x1, (tx.xf * Point::ZERO).y));
            p.line_segment([o, e], Stroke::new(1.0, color));
            p.circle_filled(o, 2.5, color);
        }
    }
    // The spine of each selected blend (or of the blend a selected key object belongs to).
    let mut spines = vec![];
    for id in &st.selection.objects {
        let is_blend = |b: &splinx_doc::NodeId| st.doc.node(*b).is_some_and(|n| matches!(n.kind, NodeKind::Blend { .. }));
        let Some(b) = [Some(*id), st.doc.parent_of(*id)].into_iter().flatten().find(is_blend).filter(|b| !spines.contains(b)) else { continue };
        spines.push(b);
        let Some(NodeKind::Blend { children, spec }) = st.doc.node(b).map(|n| &n.kind) else { continue };
        let Some((path, _)) = splinx_doc::live::blend_spine(children, spec) else { continue };
        let color = c32(st.doc.layer_color(b));
        stroke_path(p, &path.to_bezpath(), xf, Stroke::new(1.0, color));
        for (_, _, a) in path.anchors() {
            anchor_square(p, xf.to_screen(a.p), color, false, if direct { big } else { small });
        }
    }
    // Live Corners widgets (Selection / Direct Selection on a single live rectangle).
    if matches!(tool, "selection" | "directSelection")
        && app.ui.view.corner_widgets
        && let Some(w) = splinx_tools::corners::CornerWidgets::of(&st.doc, &st.selection, xf.zoom, app.session.prefs.hide_corner_widget_above)
    {
        let color = c32(st.doc.layer_color(w.id));
        for sp in w.points.iter().zip(w.shown).filter(|(_, shown)| *shown).map(|(q, _)| xf.to_screen(*q)) {
            p.circle_filled(sp, 3.0, Color32::WHITE);
            p.circle_stroke(sp, 3.0, Stroke::new(1.0, color));
            p.circle_filled(sp, 1.0, color);
        }
    }
    // Objects on Path widgets (Selection tool on one Objects on Path group): a ring on the point
    // each object sits on, and the Move All diamond beside the first one.
    if tool == "selection"
        && let Some(w) = splinx_tools::onpath::OnPathWidgets::of(&st.doc, &st.selection, xf.zoom)
    {
        let color = c32(st.doc.layer_color(w.group));
        for (_, q) in &w.members {
            let sp = xf.to_screen(*q);
            p.circle_filled(sp, 3.5, Color32::WHITE);
            p.circle_stroke(sp, 3.5, Stroke::new(1.2, color));
        }
        let c = xf.to_screen(w.move_all);
        let r = 4.5;
        let diamond = vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)];
        p.add(Shape::convex_polygon(diamond, color, Stroke::new(1.0, Color32::WHITE)));
    }
    // Blend widgets (Selection tool on one blend): colour shift above the spine's middle, easing
    // below, each joined to the spine by a short line; a filled dot once the value is not 0.
    if tool == "selection" {
        let up = xf.delta_to_doc(egui::vec2(0.0, -1.0));
        for w in splinx_tools::blendwidget::BlendWidget::of(&st.doc, &st.selection, xf.zoom, up) {
            let color = c32(st.doc.layer_color(w.id));
            let (on, at) = (xf.to_screen(w.on), xf.to_screen(w.at));
            p.line_segment([on, at], Stroke::new(1.0, color));
            let r = splinx_tools::blendwidget::RADIUS_PX;
            p.circle_filled(at, r, if w.value != 0.0 { color } else { Color32::WHITE });
            p.circle_stroke(at, r, Stroke::new(1.0, color));
        }
    }
    // Bounding box with handles (Selection tool).
    if let Some(b) = bbox {
        let color = c32(st.doc.layer_color(st.selection.objects[0]));
        p.add(Shape::closed_line(b.corners().iter().map(|q| xf.to_screen(*q)).collect(), Stroke::new(1.0, color)));
        for h in splinx_tools::bbox::Handle::ALL {
            let c = xf.to_screen(b.to_doc() * h.pos(b.rect));
            let hr = egui::Rect::from_center_size(c, vec2(6.0, 6.0));
            p.rect_filled(hr, 0.0, Color32::WHITE);
            p.rect_stroke(hr, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
        }
    }
}

/// While the Type tool edits, let the system IME compose (egui-winit allows it only in frames that
/// set `ime`) and keep its candidate window under the caret.
fn ime_output(app: &mut SplinxApp, ctx: &egui::Context, xf: &Xf) {
    let ours = app.session.tool_wants_text() && !ctx.egui_wants_keyboard_input() && app.ui.dialog.is_none() && !app.ui.palette_open;
    let caret = if ours { app.session.tool_ime_caret(app.view_info()) } else { None };
    let Some((a, b)) = caret else {
        // The IME goes away with its marked text: keep that text as typed, like a click away.
        crate::shortcuts::keep_marked_text(app);
        return;
    };
    let r = egui::Rect::from_two_pos(xf.to_screen(a), xf.to_screen(b)).expand2(vec2(1.0, 0.0));
    // The tool ended the composition itself: the IME must drop what it still has marked.
    let interrupt = app.ime_marked.is_some() && !app.session.tool_composing();
    if interrupt {
        app.ime_marked = None;
        app.ime_discard = true;
    }
    ctx.output_mut(|o| {
        o.ime = Some(egui::output::IMEOutput { purpose: egui::IMEPurpose::Normal, rect: r, cursor_rect: r, should_interrupt_composition: interrupt });
    });
}

/// The artboard names the Artboard tool's overlays show (none for the other tools).
fn artboard_tool_names(app: &mut SplinxApp) -> Vec<String> {
    if app.session.tool_id() != "artboard" {
        return vec![];
    }
    let view = app.view_info();
    app.session
        .overlays(view)
        .into_iter()
        .filter_map(|o| match o {
            Overlay::Label { text, .. } if names_an_artboard(&text) => Some(text),
            _ => None,
        })
        .collect()
}

/// Is overlay label `text` the Artboard tool's "01 - <artboard name>"? It holds a name, so it is
/// shown as it is; the tools' other labels ("anchor", "path", Puppet Warp's warning) are ours.
fn names_an_artboard(text: &str) -> bool {
    text.split_once(" - ").is_some_and(|(n, _)| n.len() >= 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

fn draw_overlays(p: &egui::Painter, xf: &Xf, overlays: &[Overlay], t: &Tokens) {
    for o in overlays {
        match o {
            Overlay::Marquee(r) => {
                let sr = xf.rect_to_screen(*r);
                let pts = [sr.left_top(), sr.right_top(), sr.right_bottom(), sr.left_bottom(), sr.left_top()];
                for w in pts.windows(2) {
                    p.extend(Shape::dashed_line(&[w[0], w[1]], Stroke::new(1.0, Color32::from_gray(90)), 3.0, 3.0));
                }
            }
            Overlay::Path { path, color, width, dashed } => {
                let s = Stroke::new(*width, c32(*color));
                if *dashed {
                    for line in to_screen_path(path, xf) {
                        p.extend(Shape::dashed_line(&line, s, 4.0, 3.0));
                    }
                } else {
                    stroke_path(p, path, xf, s);
                }
            }
            Overlay::Line { a, b, color, dashed } => {
                let s = Stroke::new(1.0, c32(*color));
                let (a, b) = (xf.to_screen(*a), xf.to_screen(*b));
                if *dashed {
                    p.extend(Shape::dashed_line(&[a, b], s, 4.0, 3.0));
                } else {
                    p.line_segment([a, b], s);
                }
            }
            Overlay::Anchor { p: pt, color, filled, size } => anchor_square(p, xf.to_screen(*pt), c32(*color), *filled, *size),
            Overlay::Handle { p: pt, color } => {
                p.circle_filled(xf.to_screen(*pt), 2.8, c32(*color));
            }
            Overlay::Label { p: pt, text, color } => {
                let sp = xf.to_screen(*pt) + vec2(8.0, -14.0);
                p.text(
                    sp,
                    egui::Align2::LEFT_TOP,
                    crate::panels::label_or_name(text, !names_an_artboard(text)),
                    egui::FontId::proportional(11.0),
                    c32(*color),
                );
            }
            Overlay::Highlight { quad, color } => {
                let c = Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
                p.add(Shape::convex_polygon(quad.iter().map(|q| xf.to_screen(*q)).collect(), c, Stroke::NONE));
            }
            Overlay::Measure { p: pt, text } => {
                let sp = xf.to_screen(*pt) + vec2(14.0, 14.0);
                let galley = p.layout(text.clone(), egui::FontId::proportional(11.0), Color32::WHITE, 200.0);
                let r = egui::Rect::from_min_size(sp, galley.size() + vec2(12.0, 8.0));
                p.rect_filled(r, CornerRadius::same(3), t.measure_bg);
                p.galley(sp + vec2(6.0, 4.0), galley, Color32::WHITE);
            }
            Overlay::GridLine { a, b, color } => {
                let c = Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
                p.line_segment([xf.to_screen(*a), xf.to_screen(*b)], Stroke::new(1.0, c));
            }
            Overlay::Swatch { p: pt, color, selected } => {
                // A white disc under the colour shows its opacity; a dark rim keeps it readable on
                // any art, and the accent ring marks the selected stop.
                let c = xf.to_screen(*pt);
                p.circle_filled(c, 6.0, Color32::WHITE);
                p.circle_filled(c, 5.0, Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]));
                p.circle_stroke(c, 6.0, Stroke::new(1.0, Color32::from_gray(32)));
                if *selected {
                    p.circle_stroke(c, 8.0, Stroke::new(2.0, t.accent));
                }
            }
        }
    }
}

/// A hint on the canvas next to a handle (`at`: its corner nearest the handle, the hint above and to the right): white
/// type on the dark chip measurements use, so it reads over any artwork in either theme.
pub(crate) fn canvas_tip(p: &egui::Painter, at: Pos2, text: impl Into<String>, t: &Tokens) {
    let galley = p.layout_no_wrap(text.into(), egui::FontId::proportional(10.5), Color32::WHITE);
    let r = egui::Rect::from_min_size(at - vec2(0.0, galley.size().y + 6.0), galley.size() + vec2(10.0, 6.0));
    p.rect_filled(r, CornerRadius::same(3), t.measure_bg);
    p.galley(r.min + vec2(5.0, 3.0), galley, Color32::WHITE);
}

fn kurbo_flatten(p: &BezPath, tol: f64, f: &mut impl FnMut(PathEl)) {
    splinx_geom::kurbo::flatten(p.elements().iter().copied(), tol, f);
}

/// The page area View › Pixel Preview renders at 1 pixel per point: the visible part, on whole
/// points. Only when its pixels are larger than the screen's (zoomed in), and not rotated or in
/// Outline.
pub(crate) fn pixel_area(app: &SplinxApp, xf: &Xf, ppp: f32) -> Option<[i64; 4]> {
    if !app.ui.view.pixel_preview || app.ui.view.outline || xf.rot.abs() > 1e-9 || xf.zoom * ppp as f64 <= 1.0 {
        return None;
    }
    let (a, b) = (xf.to_doc(xf.rect.min), xf.to_doc(xf.rect.max));
    let [x0, y0] = [a.x.min(b.x).floor() as i64, a.y.min(b.y).floor() as i64];
    let [x1, y1] = [a.x.max(b.x).ceil() as i64, a.y.max(b.y).ceil() as i64];
    Some([x0, y0, x1.max(x0 + 1), y1.max(y0 + 1)])
}

/// A Pixel Preview render (1 pixel per point over `key.pixel`) enlarged to the screen frame `key`
/// describes, each page pixel a square block (nearest neighbour, done here so it doesn't depend on
/// the GPU's texture filtering); other renders as they are.
pub(crate) fn enlarged(img: splinx_render::Rendered, key: &CacheKey) -> splinx_render::Rendered {
    let Some([x0, y0, ..]) = key.pixel else { return img };
    let (w, h, s) = (key.w as usize, key.h as usize, key.zoom * key.ppp as f64);
    // The page pixel each screen column and row shows.
    let at = |i: usize, n: usize, c: f64, o: i64, len: u32| {
        let doc = c + (i as f64 + 0.5 - n as f64 / 2.0) / s;
        (doc.floor() as i64 - o).clamp(0, len as i64 - 1) as usize
    };
    let cols: Vec<usize> = (0..w).map(|x| at(x, w, key.cx, x0, img.width)).collect();
    let mut pixels = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let row = at(y, h, key.cy, y0, img.height) * img.width as usize;
        for &c in &cols {
            let i = (row + c) * 4;
            pixels.extend_from_slice(&img.pixels[i..i + 4]);
        }
    }
    splinx_render::Rendered { width: w as u32, height: h as u32, pixels }
}

fn upload(app: &mut SplinxApp, ctx: &egui::Context, img: &splinx_render::Rendered) {
    let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
    match &mut app.canvas.texture {
        Some(tex) => tex.set(color, egui::TextureOptions::LINEAR),
        None => app.canvas.texture = Some(ctx.load_texture("canvas", color, egui::TextureOptions::LINEAR)),
    }
}

/// The part of a solid picked in the UV Map panel, drawn over the solid where it shows (its faces turned
/// away from the viewer left out), while the solid or the scene it is in is selected.
fn uv_highlight(app: &SplinxApp, ui: &Ui, xf: &Xf) {
    use std::cell::RefCell;
    type Outlines = std::rc::Rc<Vec<Vec<[f64; 2]>>>;
    // (document, revision, selected object, solid, faces) → outlines on the page
    type Cached = Option<((u64, u64, u64, u64, u64), Outlines)>;
    thread_local! {
        static CACHE: RefCell<Cached> = const { RefCell::new(None) };
    }
    let Some(h) = app.canvas.uv_highlight.as_ref() else { return };
    let Some(st) = app.session.active().filter(|st| st.uid == h.doc) else { return };
    let Some(root) = st.selection.objects.first().and_then(|id| st.doc.node(*id)) else { return };
    let faces_key = {
        use std::hash::{Hash, Hasher};
        let mut k = std::collections::hash_map::DefaultHasher::new();
        h.faces.hash(&mut k);
        k.finish()
    };
    let key = (st.uid, st.revision, root.id.0, h.solid.0, faces_key);
    let outlines = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        match c.as_ref() {
            Some((k, o)) if *k == key => o.clone(),
            _ => {
                let o = std::rc::Rc::new(splinx_effects::faces_on_page(root, h.solid, &h.faces));
                *c = Some((key, o.clone()));
                o
            }
        }
    });
    if outlines.is_empty() {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let painter = ui.painter_at(xf.rect);
    let fill = egui::Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 80);
    let edge = egui::Stroke::new(1.0, t.accent);
    let mut rings = vec![];
    for ring in outlines.iter() {
        let pts: Vec<Pos2> = ring.iter().map(|q| xf.to_screen(Point::new(q[0], q[1]))).collect();
        if pts.len() >= 3 {
            rings.push(pts);
        }
    }
    crate::panels::uv_map::fill_faces(&painter, &rings, fill);
    // the part's border only, edge by edge (strokes along many tiny faces would spike at their sharp corners)
    for [a, b] in crate::panels::uv_map::boundary(&rings) {
        painter.line_segment([a, b], edge);
    }
}

/// The Contextual Task Bar: a floating pill under the selection with the most likely next actions.
/// On-canvas 3D controls for one selected object with a 3D effect (or a 3D scene): a light bulb on a
/// faint ring round the object, dragged round the ring to move the light (towards the centre to raise
/// it, Alt to put it behind), and an orbit puck at the object's top right, dragged to turn the object
/// (Shift: about the view axis). Each drag previews live and is one undo step, like the 3D panel.
fn three_d_gizmo(app: &mut SplinxApp, ui: &mut Ui, xf: &Xf) {
    use crate::panels::live_run;
    use crate::widgets::Live;
    let t = Tokens::get(ui.ctx());
    let Some(st) = app.session.active() else { return };
    if st.selection.len() != 1 || !matches!(app.session.tool_id(), "selection" | "directSelection" | "groupSelection") {
        return;
    }
    let Some(n) = st.selection.objects.first().and_then(|id| st.doc.node(*id)) else { return };
    let Some((index, e)) = n.appearance.effects.iter().enumerate().rev().find(|(_, e)| e.visible && splinx_effects::is_three_d(&e.id)) else {
        return;
    };
    // a detail view has no camera or light of its own: its source's handles turn and light both
    if e.id == splinx_effects::THREE_D_DETAIL {
        return;
    }
    let p = splinx_effects::merged_params(&e.id, &e.params);
    let flat = e.id == splinx_effects::THREE_D_ROTATE;
    // a splat scene has no lights: its camera alone turns
    let splats = e.id == splinx_effects::THREE_D_SPLATS;
    let Some(b) = st.doc.bounds_of(&st.selection.objects, true) else { return };
    let num = |k: &str, d: f64| p.get(k).and_then(serde_json::Value::as_f64).unwrap_or(d);
    let (w, h) = (b.width() * xf.zoom, b.height() * xf.zoom);
    let (c, ring) = gizmo_frame(xf.to_screen(b.center()), (w.max(h) as f32) * 0.62 + 28.0, ui.clip_rect());
    let set = |app: &mut SplinxApp, label: &str, params: serde_json::Value, phase: Live| {
        live_run(app, label, "effect.setParams", json!({"index": index, "item": null, "params": params}), phase);
    };
    // the orbit puck: a little cube turned like the object
    let (rx, ry, rz) = (num("rotateX", -18.0), num("rotateY", -26.0), num("rotateZ", 8.0));
    let puck_c = pos2(c.x + ring * 0.72, c.y - ring * 0.72);
    let pr = splinx_three::Camera { x: rx, y: ry, z: rz, perspective: 0.0 }.projector([0.0; 3], 2.0);
    egui::Area::new(egui::Id::new("three-d-orbit")).order(egui::Order::Middle).fixed_pos(puck_c - vec2(20.0, 20.0)).show(ui.ctx(), |ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::drag());
        let pt = ui.painter();
        let hot = resp.hovered() || resp.dragged();
        pt.circle_filled(r.center(), 19.0, t.panel);
        pt.circle_stroke(r.center(), 19.0, Stroke::new(1.0, if hot { t.accent } else { t.divider }));
        let corner = |i: usize| [if i & 1 == 0 { -0.5 } else { 0.5 }, if i & 2 == 0 { -0.5 } else { 0.5 }, if i & 4 == 0 { -0.5 } else { 0.5 }];
        let at = |v: [f64; 3]| {
            let (q, d) = pr.project(v);
            (pos2(r.center().x + q[0] as f32 * 15.0, r.center().y + q[1] as f32 * 15.0), d)
        };
        for (a, bb) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
            let ((pa, da), (pb, db)) = (at(corner(a)), at(corner(bb)));
            let front = da + db > 0.0;
            pt.line_segment([pa, pb], Stroke::new(if front { 1.4 } else { 0.7 }, if front { t.accent } else { t.text_disabled }));
        }
        if resp.dragged() || resp.drag_stopped() {
            let d = resp.drag_delta();
            let phase = if resp.drag_stopped() { Live::Released } else { Live::Dragging };
            let params = if ui.input(|i| i.modifiers.shift) {
                json!({"rotateZ": ((rz + f64::from(d.x) * 0.4) * 10.0).round() / 10.0})
            } else {
                json!({"rotateX": ((rx - f64::from(d.y) * 0.4) * 10.0).round() / 10.0, "rotateY": ((ry + f64::from(d.x) * 0.4) * 10.0).round() / 10.0})
            };
            set(app, "3D Rotation", params, phase);
        }
        resp.on_hover_text(tl!("Drag to turn it in 3D; Shift-drag about the view axis"));
    });
    // no light to move: a Rotate effect, or a render lit by its environment alone (the lights are off)
    if flat || splats || splinx_effects::three_d_lights_replaced(&p) {
        return;
    }
    // the light: a bulb on the ring, its angle round the object and its height (nearer the centre is higher)
    let (a, hgt) = (num("lightAngle", 130.0).to_radians(), num("lightHeight", 45.0).to_radians());
    let reach = ring * hgt.cos().abs() as f32;
    let bulb = pos2(c.x + reach * a.cos() as f32, c.y - reach * a.sin() as f32);
    let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("three-d-light-ring")));
    let dash = egui::Shape::dashed_line(
        &(0..=96)
            .map(|k| {
                let u = k as f32 / 96.0 * std::f32::consts::TAU;
                pos2(c.x + ring * u.cos(), c.y + ring * u.sin())
            })
            .collect::<Vec<_>>(),
        Stroke::new(1.0, t.accent.gamma_multiply(0.45)),
        4.0,
        4.0,
    );
    fg.extend(dash);
    fg.line_segment([c, bulb], Stroke::new(1.0, t.accent.gamma_multiply(0.55)));
    egui::Area::new(egui::Id::new("three-d-light")).order(egui::Order::Middle).fixed_pos(bulb - vec2(13.0, 13.0)).show(ui.ctx(), |ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::drag());
        let pt = ui.painter();
        let hot = resp.hovered() || resp.dragged();
        if hot {
            pt.circle_filled(r.center(), 12.0, Color32::from_rgba_unmultiplied(255, 244, 200, 60));
        }
        let behind = hgt < 0.0;
        if behind {
            pt.circle_stroke(r.center(), 7.0, Stroke::new(1.6, t.text));
        } else {
            pt.circle_filled(r.center(), 7.0, Color32::from_rgb(255, 244, 200));
            pt.circle_stroke(r.center(), 7.0, Stroke::new(1.4, Color32::from_rgb(40, 36, 80)));
        }
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.drag_stopped()) {
            let (dx, dy) = (f64::from((pos.x - c.x) / ring), f64::from((pos.y - c.y) / ring));
            let d = (dx * dx + dy * dy).sqrt().min(1.0);
            let angle = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
            let height = d.acos().to_degrees() * if ui.input(|i| i.modifiers.alt) { -1.0 } else { 1.0 };
            let phase = if resp.drag_stopped() { Live::Released } else { Live::Dragging };
            set(app, "3D Light", json!({"lightAngle": (angle * 10.0).round() / 10.0, "lightHeight": (height * 10.0).round() / 10.0}), phase);
        }
        resp.on_hover_text(tl!("Drag the light round the object; towards the centre raises it; Alt puts it behind"));
    });
}

/// The detail views to show a region handle for: the selected one, or those looking at the selected 3D object, each with
/// the region it shows now. Worked out once per state of the document.
fn shown_regions(app: &SplinxApp) -> std::rc::Rc<Vec<(u64, splinx_effects::DetailRegion)>> {
    use std::cell::RefCell;
    type Kept = Option<((u64, u64, u64), std::rc::Rc<Vec<(u64, splinx_effects::DetailRegion)>>)>;
    thread_local! {
        static KEPT: RefCell<Kept> = const { RefCell::new(None) };
    }
    let Some(st) = app.session.active().filter(|st| st.selection.len() == 1) else { return Default::default() };
    let Some(chosen) = st.selection.objects.first().copied() else { return Default::default() };
    let key = (st.uid, st.revision, chosen.0);
    KEPT.with(|k| {
        if let Some((held, regions)) = k.borrow().as_ref()
            && *held == key
        {
            return regions.clone();
        }
        let solid = st.doc.node(chosen).is_some_and(splinx_effects::has_three_d);
        let mut found = vec![];
        if solid {
            st.doc.walk(|n| {
                let source = splinx_doc::three_link::source_of(n);
                if source.is_some()
                    && n.visible
                    && (n.id == chosen || source == Some(chosen))
                    && let Some(r) = splinx_effects::detail_region(n)
                {
                    found.push((n.id.0, r));
                }
            });
        }
        let regions = std::rc::Rc::new(found);
        *k.borrow_mut() = Some((key, regions.clone()));
        regions
    })
}

/// A handle in the middle of each region a detail view shows of its source, dragged over the source to look at another
/// part of it: a region pinned to the surface is pinned again under the pointer, live, one undo step a drag.
fn detail_handles(app: &mut SplinxApp, ui: &mut Ui, xf: &Xf) {
    use crate::panels::live_run;
    use crate::widgets::Live;
    if !matches!(app.session.tool_id(), "selection" | "directSelection" | "groupSelection") {
        return;
    }
    let t = Tokens::get(ui.ctx());
    for (id, region) in shown_regions(app).iter() {
        let c = xf.to_screen(region.center);
        egui::Area::new(egui::Id::new(("detail-region", *id))).order(egui::Order::Middle).fixed_pos(c - vec2(11.0, 11.0)).show(ui.ctx(), |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::drag());
            let pt = ui.painter();
            let hot = resp.hovered() || resp.dragged();
            pt.circle_filled(r.center(), 6.0, if hot { t.accent } else { t.panel });
            pt.circle_stroke(r.center(), 6.0, Stroke::new(1.6, if hot { t.panel } else { t.accent }));
            if region.anchored {
                // pinned to the surface
                pt.circle_filled(r.center(), 2.0, if hot { t.panel } else { t.accent });
            }
            if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.drag_stopped()) {
                let at = xf.to_doc(pos);
                let phase = if resp.drag_stopped() { Live::Released } else { Live::Dragging };
                live_run(app, "Move Detail Region", "threeD.detailRegion", json!({"id": id, "at": [at.x, at.y]}), phase);
            }
            resp.on_hover_text(tl!("Drag to look at another part of the object"));
        });
    }
}

/// Where the 3D gizmo goes: its centre and ring radius, from the object's centre on screen and the ring it would
/// like, kept inside the canvas `view` with room for the puck and the bulb. A solid larger than the view (a
/// scene's table, a far zoom) still gets a ring the pointer can reach: at most about half the view's smaller side,
/// its centre pulled in so the whole ring shows.
fn gizmo_frame(centre: egui::Pos2, wanted: f32, view: egui::Rect) -> (egui::Pos2, f32) {
    let room = view.shrink(30.0);
    let ring = wanted.min(0.46 * room.width().min(room.height())).max(40.0);
    let fit = |v: f32, lo: f32, hi: f32| if lo <= hi { v.clamp(lo, hi) } else { (lo + hi) / 2.0 };
    let c = pos2(fit(centre.x, room.left() + ring, room.right() - ring), fit(centre.y, room.top() + ring, room.bottom() - ring));
    (c, ring)
}

/// The task bar's inner margin (pt).
const TASK_BAR_MARGIN: f32 = 5.0;

/// The size of the task bar's fill and stroke chips.
const TASK_CHIP: f32 = 22.0;

fn task_bar(app: &mut SplinxApp, ui: &mut Ui, xf: &Xf) {
    let t = Tokens::get(ui.ctx());
    if crate::timeline::clocked(app) {
        return;
    }
    let Some(st) = app.session.active() else { return };
    if st.selection.is_empty() || !matches!(app.session.tool_id(), "selection" | "directSelection" | "groupSelection") {
        return;
    }
    let Some(b) = st.doc.bounds_of(&st.selection.objects, true) else { return };
    let items = task_items(&st.doc, &st.selection);
    let anchor = xf.to_screen(Point::new(b.center().x, b.y1));
    // Its width, measured as it is drawn: labelled buttons, or icons alone when those don't fit the canvas.
    let font = egui::FontId::proportional(12.5);
    let label_w = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), t.text).size().x;
    let fixed = 2.0 * TASK_BAR_MARGIN + 9.0 + 2.0 * TASK_CHIP + 30.0 + 30.0 + 2.0 * (items.len() + 5) as f32;
    let full = fixed + items.iter().map(|it| label_w(tl!(it.label)) + 40.0).sum::<f32>() + label_w(tl!("Ask")) + 40.0;
    let room = xf.rect.width() - 16.0;
    let compact = full > room;
    let width = if compact { fixed + 36.0 * (items.len() + 1) as f32 } else { full };
    let x = (anchor.x - width / 2.0).clamp(xf.rect.left() + 8.0, (xf.rect.right() - width - 8.0).max(xf.rect.left() + 8.0));
    // Under the selection, but above the tool dock when it floats at the canvas's bottom.
    let y = (anchor.y + 28.0).min(xf.rect.bottom() - 56.0 - crate::toolbar::dock_reserve(app));
    let mut run: Option<(String, Value)> = None;
    let mut ask = false;
    egui::Area::new(egui::Id::new("task-bar")).order(egui::Order::Middle).fixed_pos(pos2(x, y)).show(ui.ctx(), |ui| {
        egui::Frame::NONE
            .fill(t.panel)
            .stroke(Stroke::new(1.0, t.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(TASK_BAR_MARGIN as i8))
            .shadow(egui::epaint::Shadow {
                offset: [0, 6],
                blur: 20,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(5, 0, 181, if t.dark { 70 } else { 22 }),
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for it in &items {
                        let galley = ui.painter().layout_no_wrap(tl!(it.label).to_string(), font.clone(), t.text_strong);
                        let w = if compact { 36.0 } else { galley.size().x + 40.0 };
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                        if it.on {
                            ui.painter().rect_filled(r, CornerRadius::same(8), t.tool_active);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(8), t.hover);
                        }
                        let ink = if it.on { t.accent_strong } else { t.icon };
                        crate::icons::paint(ui, it.icon, egui::Rect::from_min_size(r.min + vec2(10.0, 7.0), vec2(16.0, 16.0)), ink);
                        if !compact {
                            ui.painter().galley(
                                pos2(r.left() + 32.0, r.center().y - galley.size().y / 2.0),
                                galley,
                                if it.on { t.accent_strong } else { t.text_strong },
                            );
                        }
                        let hint = if compact { format!("{}: {}", tl!(it.label), it.hint) } else { it.hint.to_string() };
                        if resp.on_hover_text(hint).clicked() {
                            run = Some((it.command.to_string(), it.params.clone()));
                        }
                    }
                    // Ask: the selection goes to the assistant, ready for a question
                    let galley = ui.painter().layout_no_wrap(tl!("Ask").to_string(), font.clone(), t.accent_strong);
                    let w = if compact { 36.0 } else { galley.size().x + 40.0 };
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                    ui.painter().rect_filled(r, CornerRadius::same(8), if resp.hovered() { t.tool_active } else { t.hover });
                    crate::icons::paint(ui, "dt-assistant", egui::Rect::from_min_size(r.min + vec2(10.0, 7.0), vec2(16.0, 16.0)), t.accent_strong);
                    if !compact {
                        ui.painter().galley(pos2(r.left() + 32.0, r.center().y - galley.size().y / 2.0), galley, t.accent_strong);
                    }
                    if resp.on_hover_text(tl!("Ask the assistant about the selection")).clicked() {
                        ask = true;
                    }
                    let (sep, _) = ui.allocate_exact_size(vec2(9.0, 30.0), Sense::hover());
                    ui.painter()
                        .line_segment([pos2(sep.center().x, sep.top() + 7.0), pos2(sep.center().x, sep.bottom() - 7.0)], Stroke::new(1.0, t.divider));
                    // Fill and stroke: their editors (swatches, or the mixer with Shift), as in the Properties panel
                    crate::panels::paint_chip(app, ui, false, TASK_CHIP, false);
                    crate::panels::paint_chip(app, ui, true, TASK_CHIP, false);
                    if widgets::icon_button(ui, "lock", tl!("Lock (⌘2)"), false, 30.0).clicked() {
                        run = Some(("object.lock".into(), json!({})));
                    }
                    if widgets::icon_button(ui, "ellipsis", tl!("Hide Contextual Task Bar"), false, 30.0).clicked() {
                        run = Some(("window.taskBar".into(), json!({})));
                    }
                });
            });
    });
    if let Some((c, p)) = run {
        crate::menus::invoke(app, &c, p);
    }
    if ask {
        crate::menus::invoke(app, "agent.panel", json!({ "on": true }));
        crate::menus::invoke(app, "agent.attach", json!({ "what": "selection", "on": true }));
    }
}

/// One action of the contextual task bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TaskItem {
    pub label: &'static str,
    pub icon: &'static str,
    pub command: &'static str,
    pub params: Value,
    /// Shown as on (the connector's current route).
    pub on: bool,
    pub hint: &'static str,
}

fn task(label: &'static str, icon: &'static str, command: &'static str, params: Value, hint: &'static str) -> TaskItem {
    TaskItem { label, icon, command, params, on: false, hint }
}

/// The task bar's actions for what is selected: the next steps that kind of object usually takes (an equation's
/// source, a connector's route and label, an open path's arrow, two objects' connector, several objects' layout),
/// then Duplicate.
pub(crate) fn task_items(doc: &splinx_doc::Document, sel: &splinx_doc::selection::Selection) -> Vec<TaskItem> {
    let n = sel.objects.len();
    let first = sel.objects.first().and_then(|id| doc.node(*id));
    let label = doc.label_size();
    let mut v = vec![];
    if !sel.anchors.is_empty() {
        v.push(task(tl!("Remove Anchor Points"), "sx-pen-delete", "path.removeAnchors", json!({}), tl!("Remove the selected anchor points")));
    }
    if n == 2 {
        v.push(task(tl!("Connect"), "dt-connector", "connector.create", json!({}), tl!("Join the two with a connector that stays attached")));
        v.push(task(tl!("Group"), "group", "object.group", json!({}), tl!("Group them (⌘G)")));
        v.push(task(tl!("Align"), "sx-al-hcenter", "window.panel", json!({"panel": "align"}), tl!("Align and distribute them")));
        v.push(task(tl!("Unite"), "squares-unite", "object.pathfinder.unite", json!({}), tl!("Merge them into one shape")));
    } else if n > 2 {
        v.push(task(tl!("Auto-layout"), "dt-layout", "diagram.layout", json!({}), tl!("Lay them out by their connectors (layered)")));
        v.push(task(tl!("Group"), "group", "object.group", json!({}), tl!("Group them (⌘G)")));
        v.push(task(tl!("Align"), "sx-al-hcenter", "window.panel", json!({"panel": "align"}), tl!("Align and distribute them")));
        v.push(task(tl!("Unite"), "squares-unite", "object.pathfinder.unite", json!({}), tl!("Merge them into one shape")));
    } else if let Some(f) = first {
        if let Some(c) = &f.connector {
            use splinx_doc::connector::Route;
            for (name, icon, route) in [
                (tl!("Straight"), "dt-line", Route::Straight),
                (tl!("Elbow"), "dt-connector", Route::Elbow),
                (tl!("Curved"), "dt-curvature", Route::Curved),
            ] {
                let id = format!("{route:?}").to_lowercase();
                let mut it = task(name, icon, "connector.set", json!({"route": id}), tl!("How the connector runs"));
                it.on = c.route == route;
                v.push(it);
            }
            if c.label.is_none() {
                v.push(task(tl!("Add Label"), "dt-type", "connector.set", json!({"label": "label"}), tl!("Text that rides along the connector")));
            }
        } else if let Some(source) = splinx_doc::three_link::source_of(f) {
            v.push(task(tl!("Select Source"), "dt-connector", "select.set", json!({"ids": [source.0]}), tl!("Its handles turn and light both")));
            v.push(task(tl!("Unlink"), "ungroup", "threeD.unlink", json!({}), tl!("Keep it as it looks now")));
        } else if splinx_effects::has_three_d(f) && !splinx_effects::is_splats(f) && !splinx_effects::is_detail(f) {
            v.push(task(
                tl!("Add Detail View"),
                "zoom-in",
                "threeD.detail",
                json!({}),
                tl!("A frame showing part of it enlarged, turned and lit with it"),
            ));
        } else if f.equation.is_some() {
            v.push(task(tl!("Edit Equation"), "dt-equation", "equation.editor", json!({}), tl!("Edit its LaTeX")));
            v.push(task(tl!("Label Size"), "dt-type", "equation.edit", json!({"size": label}), tl!("The document's label size")));
        } else if f.tikz.is_some() {
            v.push(task(tl!("Edit TikZ"), "dt-equation", "object.editTikz", json!({}), tl!("Edit its TikZ code and update it in place")));
            v.push(task(tl!("Isolate"), "square-dashed", "object.isolate", json!({}), tl!("Edit inside the figure")));
        } else if f.graph.is_some() {
            v.push(task(tl!("Data…"), "dt-chart", "graph.setData", json!({}), tl!("The values the chart shows")));
            v.push(task(tl!("Type…"), "dt-chart", "graph.setType", json!({}), tl!("Column, bar, line, scatter, pie, …")));
        } else {
            match &f.kind {
                NodeKind::Group { .. } => {
                    v.push(task(tl!("Ungroup"), "ungroup", "object.ungroup", json!({}), tl!("Ungroup (⇧⌘G)")));
                    v.push(task(tl!("Isolate"), "square-dashed", "object.isolate", json!({}), tl!("Edit inside the group")));
                }
                NodeKind::Text(_) => {
                    v.push(task(tl!("Label Size"), "dt-type", "text.setStyle", json!({"size": label}), tl!("The document's label size")));
                    v.push(task(tl!("Create Outlines"), "type", "type.createOutlines", json!({}), tl!("Turn the text into shapes")));
                }
                NodeKind::Image(_) => {
                    v.push(task(tl!("Crop"), "slice", "object.cropImage", json!({}), tl!("Crop the image")));
                    v.push(task(tl!("Image Trace"), "dt-image", "window.panel", json!({"panel": "imageTrace"}), tl!("Turn it into vector shapes")));
                }
                NodeKind::Path { path, .. } if !path.is_closed() => {
                    let arrowed = f.appearance.stroke().is_some_and(|s| s.end_arrow.is_some());
                    if arrowed {
                        v.push(task(tl!("No Arrow"), "dt-line", "stroke.set", json!({"endArrow": null}), tl!("Remove the arrowhead")));
                    } else {
                        v.push(task(
                            tl!("Add Arrow"),
                            "sx-arrow-tip",
                            "stroke.set",
                            json!({"endArrow": "Triangle", "arrowAlign": "tip"}),
                            tl!("An arrowhead at its end"),
                        ));
                    }
                    v.push(task(tl!("Simplify"), "spline", "object.path.simplify", json!({}), tl!("Fewer anchor points, same shape")));
                }
                _ => {
                    v.push(task(
                        tl!("Offset Path"),
                        "square-dashed",
                        "object.path.offsetPath",
                        json!({}),
                        tl!("A copy grown or shrunk by a distance"),
                    ));
                    v.push(task(tl!("Simplify"), "spline", "object.path.simplify", json!({}), tl!("Fewer anchor points, same shape")));
                }
            }
        }
    }
    v.push(task(tl!("Duplicate"), "copy", "edit.duplicate", json!({}), tl!("Duplicate (⌘D)")));
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_still_stretch_of_the_timeline_is_the_same_frame_and_the_same_picture() {
        use serde_json::json;
        let mut app = crate::SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("shape.ellipse", json!({"x": 120, "y": 120, "width": 30, "height": 30})).unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "x", "t": 1, "value": 100})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let at = |app: &mut crate::SplinxApp, t: f64| {
            app.run("timeline.seek", json!({"t": t})).unwrap();
            let (d, u, r) = app.session.active().map(|s| (s.doc.clone(), s.uid, s.revision)).unwrap();
            crate::timeline::frame(app, &d, u, r).unwrap()
        };
        let (a, b) = (at(&mut app, 2.0), at(&mut app, 3.5));
        assert!(std::sync::Arc::ptr_eq(&a.layers[0], &b.layers[0]), "past the last key the frame is the one before, so the canvas keeps its picture");
        let c = at(&mut app, 0.5);
        assert!(!std::sync::Arc::ptr_eq(&b.layers[0], &c.layers[0]));
        assert_eq!(c.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().x0, 70.0, "and still right");
    }

    #[test]
    fn the_task_bar_offers_what_the_selection_needs_next() {
        use serde_json::json;
        let mut s = splinx_engine::Session::new();
        s.execute("file.new", &json!({"preset": "ACM Column"})).unwrap();
        let labels = |s: &splinx_engine::Session| {
            let st = s.doc().unwrap();
            super::task_items(&st.doc, &st.selection).into_iter().map(|i| i.label).collect::<Vec<_>>()
        };
        let a = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 40, "height": 20})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(labels(&s), ["Offset Path", "Simplify", "Duplicate"]);
        let b = s.execute("shape.rectangle", &json!({"x": 150, "y": 100, "width": 40, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [a, b]})).unwrap();
        assert_eq!(labels(&s)[0], "Connect", "two objects: join them");
        let c = s.execute("connector.create", &json!({})).unwrap()["id"].as_u64().unwrap();
        let st = s.doc().unwrap();
        let items = super::task_items(&st.doc, &st.selection);
        assert_eq!(items.iter().map(|i| i.label).collect::<Vec<_>>(), ["Straight", "Elbow", "Curved", "Add Label", "Duplicate"]);
        assert!(items[0].on && !items[1].on, "the current route is on");
        s.execute("select.set", &json!({"ids": [a, b, c]})).unwrap();
        assert_eq!(labels(&s)[0], "Auto-layout");
        // an open line: its arrow, one click away
        let l = s.execute("shape.line", &json!({"x1": 10, "y1": 150, "x2": 90, "y2": 150})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [l]})).unwrap();
        let st = s.doc().unwrap();
        let add = super::task_items(&st.doc, &st.selection).into_iter().find(|i| i.label == "Add Arrow").unwrap();
        s.execute(add.command, &add.params).unwrap();
        assert_eq!(labels(&s)[0], "No Arrow");
        // text: the document's label size
        s.execute("text.create", &json!({"x": 20, "y": 60, "text": "label", "size": 24})).unwrap();
        let st = s.doc().unwrap();
        let size = super::task_items(&st.doc, &st.selection).into_iter().find(|i| i.label == "Label Size").unwrap();
        assert_eq!(size.params["size"], 8.0);
    }

    #[test]
    fn the_3d_gizmo_stays_inside_the_canvas_for_a_solid_larger_than_the_view() {
        let view = egui::Rect::from_min_size(pos2(0.0, 40.0), vec2(1474.0, 844.0));
        // a scene's table 2800 pt wide at 120 %: the ring it would like is far wider than the window
        let (c, ring) = super::gizmo_frame(pos2(700.0, 500.0), 0.62 * 3400.0 + 28.0, view);
        let room = view.shrink(30.0);
        assert!(ring <= 0.46 * room.width().min(room.height()) + 1e-3, "{ring}");
        // the whole ring, the orbit puck on it and the light bulb anywhere on it are inside the canvas
        assert!(room.contains(pos2(c.x - ring, c.y - ring)) && room.contains(pos2(c.x + ring, c.y + ring)), "{c:?} {ring}");
        // a small solid keeps its own ring, round its own centre
        let (c2, r2) = super::gizmo_frame(pos2(700.0, 450.0), 150.0, view);
        assert_eq!((c2, r2), (pos2(700.0, 450.0), 150.0));
        // a solid near the edge: the ring moves in instead of leaving the window
        let (c3, r3) = super::gizmo_frame(pos2(20.0, 60.0), 150.0, view);
        assert!(room.contains(pos2(c3.x - r3, c3.y - r3)));
    }

    use super::*;
    use splinx_engine::Session;

    /// One headless canvas frame on an 800 × 600 window.
    fn frame(app: &mut SplinxApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| show(app, ui));
        out.textures_delta.clear();
    }

    /// View › Pixel Preview renders the page at 1 pixel per point and shows each pixel enlarged
    /// (zoomed in); off, the canvas renders at screen resolution.
    #[test]
    fn pixel_preview_shows_the_page_at_one_pixel_per_point() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 100, "height": 100})).unwrap();
        app.session.execute("shape.ellipse", &json!({"x": 10.5, "y": 10.5, "width": 30, "height": 30})).unwrap();
        app.run("view.setZoom", json!({"zoom": 800, "center": [25, 25]})).unwrap();
        // Render in the frame, however long it takes (a busy machine would hand it to the worker).
        app.canvas.worker_started = true;
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let size = |app: &SplinxApp| app.canvas.texture.as_ref().unwrap().size();
        let screen = size(&app);
        assert!(app.canvas.key.as_ref().unwrap().pixel.is_none());
        app.run("view.pixelPreview", json!({})).unwrap();
        frame(&mut app, &ctx, vec![]);
        let k = app.canvas.key.clone().unwrap();
        let [x0, _, x1, _] = k.pixel.expect("rendered at 1 pixel per point");
        // the visible page at 8×: an eighth of the screen's pixels across, shown at screen size
        assert!(((x1 - x0) as f64 - screen[0] as f64 / 8.0).abs() <= 2.0, "{:?} vs {screen:?}", [x0, x1]);
        assert_eq!(size(&app), screen);
        // each page pixel a block of 8 × 8 screen pixels: a 1-pixel render of a 2 × 1 page
        // area enlarges to two flat halves
        let img = splinx_render::Rendered { width: 2, height: 1, pixels: vec![0, 0, 0, 255, 255, 255, 255, 255] };
        let key = crate::CacheKey { w: 16, h: 8, zoom: 8.0, ppp: 1.0, cx: 1.0, cy: 0.5, pixel: Some([0, 0, 2, 1]), ..k };
        let big = enlarged(img, &key);
        assert_eq!((big.width, big.height), (16, 8));
        let px = |x: usize, y: usize| big.pixels[(y * 16 + x) * 4];
        assert!((0..8).all(|y| (0..8).all(|x| px(x, y) == 0) && (8..16).all(|x| px(x, y) == 255)));
        // zoomed out (a page pixel smaller than a screen pixel) it renders as usual
        app.run("view.setZoom", json!({"zoom": 50, "center": [25, 25]})).unwrap();
        frame(&mut app, &ctx, vec![]);
        assert!(app.canvas.key.as_ref().unwrap().pixel.is_none());
    }

    /// The Artboard tool's label holds the artboard's name (never translated); the tools' own
    /// labels are interface text.
    #[test]
    fn artboard_labels_name_the_artboard() {
        assert!(names_an_artboard("01 - Layers") && names_an_artboard("12 - Artboard 12 - copy"));
        assert!(!names_an_artboard("anchor") && !names_an_artboard("1 - x") && !names_an_artboard("Off the mesh - move closer"));
    }

    /// With the Artboard tool, the board it works on is named once (the tool's blue label), the
    /// other boards by the canvas.
    #[test]
    fn the_artboard_tool_names_each_board_once() {
        fn texts(s: &Shape, out: &mut Vec<String>) {
            match s {
                Shape::Text(t) => out.push(t.galley.text().to_string()),
                Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        app.run("tool.select", json!({"tool": "artboard"})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut shown = vec![];
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show(&mut app, ui));
            out.textures_delta.clear();
            shown.clear();
            out.shapes.iter().for_each(|c| texts(&c.shape, &mut shown));
        }
        let name = format!("01 - {}", app.session.doc().unwrap().doc.artboards[0].name);
        assert_eq!(shown.iter().filter(|t| **t == name).count(), 1, "{shown:?}");
    }

    fn middle(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: Default::default() }
    }

    /// One headless frame with the canvas under a 40-point bar, as it is under the document tabs.
    fn frame_under_bar(app: &mut SplinxApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            ui.add_space(40.0);
            show(app, ui);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn a_click_just_outside_the_canvas_does_not_reach_the_tool() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        // The tool column: the view fits the whole canvas (the tool dock keeps a strip free).
        app.ui.tool_dock = false;
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        // A square in the middle of the artboard, where the view is centred.
        let id = app.session.execute("shape.rectangle", &json!({"x": 180, "y": 130, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.session.execute("select.none", &json!({})).unwrap();
        let ctx = egui::Context::default();
        frame_under_bar(&mut app, &ctx, vec![]);
        let rect = app.canvas_rect.unwrap();
        let click = |app: &mut SplinxApp, p: Pos2| {
            let button =
                |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame_under_bar(app, &ctx, vec![egui::Event::PointerMoved(p)]);
            frame_under_bar(app, &ctx, vec![button(true)]);
            frame_under_bar(app, &ctx, vec![button(false)]);
        };
        let selected = |app: &SplinxApp| app.session.active().unwrap().selection.objects.clone();
        // Two pixels above the canvas, within egui's interaction radius: nothing happens.
        click(&mut app, pos2(rect.center().x, rect.top() - 2.0));
        assert!(selected(&app).is_empty(), "a click above the canvas selected {:?}", selected(&app));
        // At the canvas's centre: the square.
        click(&mut app, rect.center());
        assert_eq!(selected(&app), vec![splinx_doc::NodeId(id)]);
    }

    /// View › Rulers: artboard rulers count from the active artboard's corner, global ones from the canvas origin;
    /// Show Video Rulers draws each artboard's safe areas. The menu items name what they switch to.
    #[test]
    fn rulers_count_from_the_active_artboard_or_the_canvas_and_video_rulers_show_safe_areas() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 640, "height": 360})).unwrap();
        app.session.execute("artboard.new", &json!({"x": 700, "y": 40, "width": 640, "height": 360})).unwrap();
        assert_eq!(ruler_origin(&app), Point::ZERO, "the first artboard is active");
        if let Some(v) = app.view_mut() {
            v.artboard = 1;
        }
        assert_eq!(ruler_origin(&app), Point::new(700.0, 40.0));
        let label = |app: &SplinxApp, id: &str| crate::menus::dynamic_label(app, id, "");
        assert_eq!(label(&app, "view.globalRulers"), "Change to Global Rulers");
        app.run("view.globalRulers", json!({})).unwrap();
        assert_eq!((ruler_origin(&app), label(&app, "view.globalRulers").as_str()), (Point::ZERO, "Change to Artboard Rulers"));
        // the video rulers: drawn over each artboard, named in the menu by what the item does
        let texts = |app: &mut SplinxApp| {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 800.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show(app, ui));
            out.textures_delta.clear();
            let mut n = 0;
            fn count(s: &Shape, n: &mut usize) {
                match s {
                    Shape::Text(t) if t.galley.text() == "Title safe" => *n += 1,
                    Shape::Vec(v) => v.iter().for_each(|s| count(s, n)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| count(&c.shape, &mut n));
            n
        };
        if let Some(v) = app.view_mut() {
            v.zoom = 1.0;
        }
        assert_eq!(texts(&mut app), 0);
        assert_eq!(label(&app, "view.videoRulers"), "Show Video Rulers");
        app.run("view.videoRulers", json!({})).unwrap();
        assert_eq!(label(&app, "view.videoRulers"), "Hide Video Rulers");
        assert_eq!(texts(&mut app), 2, "one title-safe area per artboard");
        let entries = crate::menus::menu_entries(&app);
        let rulers: Vec<_> = entries.iter().filter(|e| e.path.last().is_some_and(|p| p == "Rulers") && e.path[0] == "View").collect();
        assert!(rulers.iter().all(|e| e.command.is_some()) && rulers.len() == 3);
    }

    #[test]
    fn a_drag_from_a_ruler_onto_the_canvas_makes_a_guide() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        app.ui.view.rulers = true;
        app.ui.view.guides = false;
        // A drawing tool: the drag must not draw.
        app.select_tool("rectangle");
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let rect = app.canvas_rect.unwrap();
        let xf = Xf::new(rect, app.view().unwrap());
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let drag = |app: &mut SplinxApp, from: Pos2, to: Pos2| {
            frame(app, &ctx, vec![egui::Event::PointerMoved(from)]);
            frame(app, &ctx, vec![button(from, true)]);
            frame(app, &ctx, vec![egui::Event::PointerMoved(to)]);
            frame(app, &ctx, vec![button(to, false)]);
        };
        let guides = |app: &SplinxApp| app.session.active().unwrap().doc.guides.iter().map(|g| (g.vertical, g.pos)).collect::<Vec<_>>();
        // From the top ruler: a horizontal guide where the button was released.
        let to = pos2(rect.center().x, rect.top() + 120.0);
        drag(&mut app, pos2(rect.center().x, rect.top() - RULER / 2.0), to);
        assert_eq!(guides(&app), [(false, xf.to_doc(to).y)]);
        assert!(app.ui.view.guides, "the new guide shows");
        // From the left ruler: a vertical one.
        let to2 = pos2(rect.left() + 200.0, rect.center().y);
        drag(&mut app, pos2(rect.left() - RULER / 2.0, rect.center().y), to2);
        assert_eq!(guides(&app), [(false, xf.to_doc(to).y), (true, xf.to_doc(to2).x)]);
        // Released back on the ruler: no guide.
        drag(&mut app, pos2(rect.center().x, rect.top() - RULER / 2.0), pos2(rect.center().x + 40.0, rect.top() - 4.0));
        assert_eq!(guides(&app).len(), 2);
        assert_eq!(app.session.active().unwrap().doc.art_bounds(), None, "the tool drew nothing");
    }

    #[test]
    fn cmd_with_another_tool_drags_with_the_selection_tool_used_last() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id = app.session.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 100, "height": 50})).unwrap()["id"].as_u64().unwrap();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let cmd_frame = |app: &mut SplinxApp, events: Vec<egui::Event>| {
            let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let events = std::iter::once(egui::Event::ModifiersChanged(egui::Modifiers::COMMAND)).chain(events).collect();
            let raw = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show(app, ui));
            out.textures_delta.clear();
        };
        let button =
            |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::COMMAND };
        // A Cmd drag from `a` to `b` with the Pen tool; → the tool that did it.
        let cmd_drag = |app: &mut SplinxApp, a: Pos2, b: Pos2| {
            app.select_tool("pen");
            cmd_frame(app, vec![egui::Event::PointerMoved(a), button(a, true)]);
            let used = app.session.tool_id().to_string();
            cmd_frame(app, vec![egui::Event::PointerMoved(b)]);
            cmd_frame(app, vec![button(b, false)]);
            assert_eq!(app.session.tool_id(), "pen", "back to the Pen tool");
            used
        };
        let bounds = |app: &SplinxApp| app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap();
        // Direct Selection used last: the drag moves the rectangle's bottom-right corner only.
        app.select_tool("directSelection");
        let corner = xf.to_screen(Point::new(200.0, 150.0));
        assert_eq!(cmd_drag(&mut app, corner, corner + vec2(20.0, 20.0)), "directSelection");
        let b = bounds(&app);
        assert_eq!((b.x0, b.y0), (100.0, 100.0));
        assert!((b.x1 - xf.to_doc(corner + vec2(20.0, 20.0)).x).abs() < 1e-6, "{b:?}");
        // Group Selection, then Selection: each is the one used.
        app.select_tool("groupSelection");
        let inside = xf.to_screen(Point::new(130.0, 120.0));
        assert_eq!(cmd_drag(&mut app, inside, inside), "groupSelection");
        app.select_tool("selection");
        assert_eq!(cmd_drag(&mut app, inside, inside), "selection");
    }

    #[test]
    fn cmd_space_zooms_and_space_pans_whatever_the_tool() {
        use egui::{Event, Modifiers};
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        app.select_tool("rectangle");
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let at = app.canvas_rect.unwrap().center();
        let space = |pressed, modifiers| Event::Key { key: egui::Key::Space, physical_key: None, pressed, repeat: false, modifiers };
        let button = |pos, pressed, modifiers| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers };
        // A drag from `at` to `to` with Space and `held` down.
        let drag = |app: &mut SplinxApp, held: Modifiers, to: Pos2| {
            frame(app, &ctx, vec![Event::ModifiersChanged(held), space(true, held), Event::PointerMoved(at)]);
            frame(app, &ctx, vec![button(at, true, held)]);
            frame(app, &ctx, vec![Event::PointerMoved(to)]);
            frame(app, &ctx, vec![button(to, false, held)]);
            frame(app, &ctx, vec![space(false, held), Event::ModifiersChanged(Modifiers::NONE)]);
        };
        let z0 = app.view().unwrap().zoom;
        drag(&mut app, Modifiers::COMMAND, at);
        let z1 = app.view().unwrap().zoom;
        assert_eq!(z1, crate::state::next_zoom(z0, true), "Cmd+Space click zooms in");
        drag(&mut app, Modifiers::COMMAND | Modifiers::ALT, at);
        assert_eq!(app.view().unwrap().zoom, crate::state::next_zoom(z1, false), "Cmd+Alt+Space click zooms out");
        assert_eq!(app.session.active().unwrap().doc.art_bounds(), None, "the Rectangle tool drew nothing");
        // Space alone pans, with the Zoom tool too.
        app.select_tool("zoom");
        let before = *app.view().unwrap();
        drag(&mut app, Modifiers::NONE, at + vec2(30.0, 0.0));
        let after = *app.view().unwrap();
        assert_eq!(after.zoom, before.zoom);
        assert!((after.center.x - (before.center.x - 30.0 / before.zoom)).abs() < 1e-6, "{before:?} → {after:?}");
    }

    #[test]
    fn space_pressed_mid_drag_moves_what_the_tool_draws() {
        use egui::{Event, Modifiers};
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        app.ui.view.smart_guides = false;
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let space = |pressed| Event::Key { key: egui::Key::Space, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        // Press at `a`, drag to `b`, then hold Space while moving on by `by` and let go of both.
        let draw = |app: &mut SplinxApp, a: Pos2, b: Pos2, by: egui::Vec2| {
            frame(app, &ctx, vec![Event::PointerMoved(a)]);
            frame(app, &ctx, vec![button(a, true)]);
            frame(app, &ctx, vec![Event::PointerMoved(b)]);
            frame(app, &ctx, vec![space(true)]);
            frame(app, &ctx, vec![Event::PointerMoved(b + by)]);
            frame(app, &ctx, vec![space(false)]);
            frame(app, &ctx, vec![button(b + by, false)]);
        };
        let near = |p: Point, q: Point| p.distance(q) < 1e-3;
        let at = app.canvas_rect.unwrap().center() - vec2(100.0, 60.0);
        let center = app.view().unwrap().center;
        // The rectangle moves at its size instead of growing, and the view doesn't pan.
        app.select_tool("rectangle");
        draw(&mut app, at, at + vec2(80.0, 40.0), vec2(30.0, 20.0));
        assert_eq!(app.view().unwrap().center, center, "Space during a drag doesn't pan");
        let st = app.session.active().unwrap();
        let r = st.doc.node(st.selection.objects[0]).unwrap().path_data().unwrap().bounds().unwrap();
        assert!(
            near(Point::new(r.x0, r.y0), xf.to_doc(at + vec2(30.0, 20.0))) && near(Point::new(r.x1, r.y1), xf.to_doc(at + vec2(110.0, 60.0))),
            "{r:?}"
        );
        // The Pen's anchor being dragged out moves, handles and all.
        app.session.execute("select.none", &json!({})).unwrap();
        app.select_tool("pen");
        let a = at + vec2(0.0, 120.0);
        draw(&mut app, a, a + vec2(40.0, 0.0), vec2(20.0, 10.0));
        let st = app.session.active().unwrap();
        let anchor = st.doc.node(st.selection.objects[0]).unwrap().path_data().unwrap().subpaths[0].anchors[0];
        assert!(near(anchor.p, xf.to_doc(a + vec2(20.0, 10.0))) && near(anchor.h_out, xf.to_doc(a + vec2(60.0, 10.0))), "{anchor:?}");
    }

    #[test]
    fn double_clicking_type_with_the_selection_tool_puts_the_caret_there() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id = app.session.execute("text.create", &json!({"x": 100, "y": 150, "text": "Hello world", "size": 24})).unwrap()["id"].as_u64().unwrap();
        app.session.execute("select.none", &json!({})).unwrap();
        app.select_tool("selection");
        let ctx = egui::Context::default();
        let timed = |app: &mut SplinxApp, time: f64, events: Vec<egui::Event>| {
            let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let mut out =
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() }, |ui| show(app, ui));
            out.textures_delta.clear();
        };
        timed(&mut app, 0.0, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let text = |app: &SplinxApp| match &app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().kind {
            NodeKind::Text(t) => t.plain_text(),
            _ => panic!("not text"),
        };
        // Double-click the middle of the text.
        let b = app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap();
        let at = xf.to_screen(b.center());
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        timed(&mut app, 1.0, vec![egui::Event::PointerMoved(at), button(true), button(false), button(true), button(false)]);
        timed(&mut app, 1.1, vec![]);
        // The Type tool edits the text, with the caret inside it, where it was clicked: typing goes
        // into the text, not to tool shortcuts (X would swap fill and stroke).
        assert_eq!(app.session.tool_id(), "type");
        assert!(app.session.tool_wants_text());
        let o = app.session.tool_options();
        assert_eq!(o["editing"], json!(id));
        let caret = o["caret"].as_u64().unwrap();
        assert!((1..11).contains(&caret), "caret {caret}");
        app.session.tool_text("X", app.view_info()).unwrap();
        let t = text(&app);
        assert_eq!((t.len(), t.find('X')), (12, Some(caret as usize)), "{t}");
    }

    /// Type › Insert … Character while typing goes in at the caret, as the Glyphs panel does.
    #[test]
    fn insert_character_while_typing_goes_in_at_the_caret() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id = app.session.execute("text.create", &json!({"x": 100, "y": 150, "text": "Hello world", "size": 24})).unwrap()["id"].as_u64().unwrap();
        let b = app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap();
        app.select_tool("type");
        let v = app.view_info();
        for kind in [splinx_tools::PointerKind::Down, splinx_tools::PointerKind::Up] {
            dispatch(&mut app, &splinx_tools::PointerEvent::new(kind, b.center().x, b.center().y), v);
        }
        assert!(app.session.tool_wants_text());
        let caret = app.session.tool_options()["caret"].as_u64().unwrap() as usize;
        assert!((1..11).contains(&caret), "caret {caret}");
        app.run("type.insert", json!({"char": "emDash"})).unwrap();
        let t = match &app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().kind {
            NodeKind::Text(t) => t.plain_text(),
            _ => panic!("not text"),
        };
        assert_eq!(t.chars().position(|c| c == '—'), Some(caret), "{t}");
        assert_eq!(t.chars().count(), 12, "{t}");
    }

    #[test]
    fn a_symbol_dropped_on_the_canvas_is_placed_there() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        app.session.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 40, "height": 20})).unwrap();
        let name = app.session.execute("symbol.new", &json!({})).unwrap()["name"].as_str().unwrap().to_string();
        app.session.execute("select.none", &json!({})).unwrap();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        // Released over empty canvas: an instance centred there.
        let at = xf.to_screen(Point::new(250.0, 180.0));
        egui::DragAndDrop::set_payload(&ctx, widgets::PanelDrag::Symbol(name.clone()));
        let up = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), up]);
        let st = app.session.active().unwrap();
        let placed = st.selection.objects.first().copied().unwrap();
        let n = st.doc.node(placed).unwrap();
        assert!(matches!(&n.kind, NodeKind::SymbolInstance { symbol, .. } if *symbol == name));
        let c = n.geometric_bounds().unwrap().center();
        assert!((c - xf.to_doc(at)).hypot() < 1e-6, "{c:?}");
    }

    #[test]
    fn a_brush_dropped_on_a_path_is_applied_to_it() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id =
            app.session.execute("path.create", &json!({"anchors": [{"x": 100, "y": 150}, {"x": 300, "y": 150}]})).unwrap()["id"].as_u64().unwrap();
        app.session.execute("select.none", &json!({})).unwrap();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let brush = |app: &SplinxApp| {
            let st = app.session.active().unwrap();
            st.doc.node(splinx_doc::NodeId(id)).unwrap().appearance.stroke().and_then(|s| s.brush.clone())
        };
        let drop = |app: &mut SplinxApp, at: Point| {
            let at = xf.to_screen(at);
            egui::DragAndDrop::set_payload(&ctx, widgets::PanelDrag::Brush { name: "Arrow".into(), def: json!({}) });
            let up = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
            frame(app, &ctx, vec![egui::Event::PointerMoved(at), up]);
        };
        // Off the path: nothing.
        drop(&mut app, Point::new(200.0, 250.0));
        assert_eq!(brush(&app), None);
        // On it: the path's stroke takes the brush.
        drop(&mut app, Point::new(200.0, 150.0));
        assert_eq!(brush(&app).as_deref(), Some("Arrow"));
    }

    #[test]
    fn middle_drag_pans_the_view_with_any_tool() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        // A drawing tool: the middle button must pan, never draw.
        app.select_tool("rectangle");
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos2(400.0, 300.0))]);
        let before = *app.view().unwrap();
        frame(&mut app, &ctx, vec![middle(pos2(400.0, 300.0), true)]);
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos2(450.0, 330.0))]);
        frame(&mut app, &ctx, vec![middle(pos2(450.0, 330.0), false)]);
        let after = *app.view().unwrap();
        assert_eq!(after.zoom, before.zoom);
        assert!((after.center.x - (before.center.x - 50.0 / before.zoom)).abs() < 1e-6);
        assert!((after.center.y - (before.center.y - 30.0 / before.zoom)).abs() < 1e-6);
        // Released: moving no longer pans, and nothing was drawn.
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos2(300.0, 200.0))]);
        assert_eq!(app.view().unwrap().center, after.center);
        assert_eq!(app.session.active().unwrap().doc.art_bounds(), None);
    }

    #[test]
    fn swatches_and_proxy_paints_dropped_on_art_fill_the_object_hit() {
        use splinx_color::{Color, GradientGeom, GradientPaint, Paint};
        use widgets::{PanelDrag, SwatchRows};
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id = app.session.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap();
        app.session.execute("select.none", &json!({})).unwrap();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let drop = |app: &mut SplinxApp, d: PanelDrag, at: Point| {
            let at = xf.to_screen(at);
            egui::DragAndDrop::set_payload(&ctx, d);
            let up = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
            frame(app, &ctx, vec![egui::Event::PointerMoved(at), up]);
        };
        let fill = |app: &SplinxApp| app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().appearance.fill_paint();
        let red = Paint::solid(Color::from_hex("#ed1c24").unwrap());
        let rows = SwatchRows { grabbed: "Red".into(), names: vec!["Red".into()], groups: false };
        let swatch = PanelDrag::Paint { paint: red.clone(), params: json!({"swatch": "Red"}), rows: Some(rows) };
        // Off the art nothing happens.
        drop(&mut app, swatch.clone(), Point::new(300.0, 250.0));
        assert_eq!(fill(&app), Paint::solid(Color::WHITE));
        drop(&mut app, swatch, Point::new(100.0, 100.0));
        assert_eq!(fill(&app), red, "paint.setFill with the hit id");
        assert!(app.session.active().unwrap().selection.is_empty(), "the selection stays as it was");
        // A proxy's paint works the same.
        drop(&mut app, PanelDrag::paint(Paint::solid(Color::rgb(0.0, 0.0, 1.0))), Point::new(60.0, 60.0));
        assert_eq!(fill(&app), Paint::solid(Color::rgb(0.0, 0.0, 1.0)));
        // A dragged gradient (the Gradient panel's thumbnail, a proxy) fits the object it lands on.
        let mut g = GradientPaint::new(Default::default());
        g.geom = Some(GradientGeom { start: Point::new(0.0, 0.0), end: Point::new(10.0, 0.0), aspect: 1.0, focal: None });
        drop(&mut app, PanelDrag::paint(Paint::Gradient(Box::new(g))), Point::new(100.0, 100.0));
        assert!(matches!(fill(&app), Paint::Gradient(g) if g.geom.is_none()));
    }

    #[test]
    fn dropping_the_appearance_thumbnail_on_art_copies_the_appearance() {
        use splinx_doc::NodeId;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        let run = |app: &mut SplinxApp, id: &str, p: serde_json::Value| app.session.execute(id, &p).unwrap();
        run(&mut app, "file.new", json!({"width": 400, "height": 300}));
        let a = run(&mut app, "shape.rectangle", json!({"x": 20, "y": 20, "width": 100, "height": 100}))["id"].as_u64().unwrap();
        run(&mut app, "effect.apply", json!({"effect": "distort.twist"}));
        run(&mut app, "transparency.set", json!({"opacity": 40}));
        let b = run(&mut app, "shape.rectangle", json!({"x": 200, "y": 20, "width": 100, "height": 100}))["id"].as_u64().unwrap();
        run(&mut app, "select.set", json!({ "ids": [a] }));
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        // The Appearance panel's thumbnail (its drag payload) released over the second rectangle.
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let drop = |app: &mut SplinxApp, at: Point| {
            let at = xf.to_screen(at);
            egui::DragAndDrop::set_payload(&ctx, widgets::PanelDrag::Appearance(NodeId(a)));
            frame(app, &ctx, vec![egui::Event::PointerMoved(at)]);
            let up = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
            frame(app, &ctx, vec![up]);
        };
        drop(&mut app, Point::new(250.0, 70.0));
        let doc = &app.session.active().unwrap().doc;
        let (na, nb) = (doc.node(NodeId(a)).unwrap(), doc.node(NodeId(b)).unwrap());
        assert_eq!((&nb.appearance, nb.opacity), (&na.appearance, na.opacity));
        assert_eq!(nb.appearance.effects[0].id, "distort.twist");
        // Dropped on empty canvas or on the source itself: nothing changes.
        let undo_len = app.session.active().unwrap().history.undo.len();
        drop(&mut app, Point::new(350.0, 250.0));
        drop(&mut app, Point::new(70.0, 70.0));
        assert_eq!(app.session.active().unwrap().history.undo.len(), undo_len);
    }

    #[test]
    fn a_graphic_style_dropped_on_art_applies_to_the_object_hit() {
        use splinx_doc::NodeId;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        let run = |app: &mut SplinxApp, id: &str, p: serde_json::Value| app.session.execute(id, &p).unwrap();
        run(&mut app, "file.new", json!({"width": 400, "height": 300}));
        let a = NodeId(run(&mut app, "shape.rectangle", json!({"x": 20, "y": 20, "width": 100, "height": 100}))["id"].as_u64().unwrap());
        let b = NodeId(run(&mut app, "shape.rectangle", json!({"x": 200, "y": 20, "width": 100, "height": 100}))["id"].as_u64().unwrap());
        run(&mut app, "select.set", json!({ "ids": [a.0] }));
        let name = app.session.active().unwrap().doc.graphic_styles[2].name.clone();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let at = xf.to_screen(Point::new(250.0, 70.0));
        egui::DragAndDrop::set_payload(&ctx, widgets::PanelDrag::GraphicStyle(name.clone()));
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at)]);
        let up = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
        frame(&mut app, &ctx, vec![up]);
        let st = app.session.active().unwrap();
        let g = st.doc.graphic_style(&name).unwrap();
        // `graphicStyle.apply` with the hit object's id: linked, the selection left alone.
        assert_eq!(st.doc.node(b).unwrap().graphic_style, Some(g.id));
        assert_eq!(st.doc.node(b).unwrap().appearance, g.appearance);
        assert_eq!(st.doc.node(a).unwrap().graphic_style, None);
        assert_eq!(st.selection.objects, [a]);
    }

    #[test]
    fn art_moved_off_the_canvas_becomes_a_panel_drag_and_stays_put() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let id = app.session.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap();
        let id = splinx_doc::NodeId(id);
        app.select_tool("selection");
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let before = app.session.active().unwrap().doc.clone();
        let undo = app.session.active().unwrap().history.undo.len();
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let start = xf.to_screen(Point::new(100.0, 100.0));
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(start), button(start, true)]);
        // Moving on the canvas moves the art...
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(start + vec2(40.0, 0.0))]);
        assert!(app.session.active().unwrap().interaction.is_some());
        // ...until the pointer leaves it: the move is dropped and the panels get the art.
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos2(850.0, 100.0))]);
        assert!(app.session.active().unwrap().interaction.is_none());
        assert_eq!(*app.session.active().unwrap().doc, *before, "the art is back where it was");
        assert_eq!(egui::DragAndDrop::payload::<widgets::PanelDrag>(&ctx).as_deref(), Some(&widgets::PanelDrag::Art(vec![id])));
        assert!(!app.session.tool_busy());
        // Released anywhere, nothing moves and nothing is recorded.
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(start), button(start, false)]);
        let st = app.session.active().unwrap();
        assert_eq!(*st.doc, *before);
        assert_eq!(st.history.undo.len(), undo);
    }

    /// One frame of keyboard handling and canvas, as the app runs them; returns the IME output.
    fn typing_frame(app: &mut SplinxApp, ctx: &egui::Context, events: Vec<egui::Event>) -> Option<egui::output::IMEOutput> {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            crate::shortcuts::handle(app, ui.ctx());
            show(app, ui);
        });
        out.textures_delta.clear();
        out.platform_output.ime
    }

    fn preedit(t: &str, chars: usize) -> egui::Event {
        egui::Event::Ime(egui::ImeEvent::Preedit { text: t.into(), active_range_chars: Some(chars..chars) })
    }

    fn plain(app: &SplinxApp, id: u64) -> String {
        match &app.session.active().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().kind {
            NodeKind::Text(t) => t.plain_text(),
            _ => panic!("not text"),
        }
    }

    #[test]
    fn japanese_ime_composes_on_the_canvas_with_its_window_at_the_caret() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let ctx = egui::Context::default();
        // Not editing: the IME stays off (single-key tool shortcuts keep working).
        assert!(typing_frame(&mut app, &ctx, vec![]).is_none());
        app.select_tool("type");
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let at = xf.to_screen(Point::new(100.0, 100.0));
        let click =
            |p: Pos2, pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        typing_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), click(at, true)]);
        typing_frame(&mut app, &ctx, vec![click(at, false)]);
        assert!(app.session.tool_wants_text());
        let id = app.session.active().unwrap().selection.objects[0].0;
        // Editing: the IME is allowed, its window at the caret (the text's baseline at y = 100).
        let ime = typing_frame(&mut app, &ctx, vec![]).expect("IME allowed while editing");
        assert!(ime.rect.contains(pos2(ime.rect.center().x, at.y)) && (ime.rect.center().x - at.x).abs() < 2.0, "{:?} vs {at:?}", ime.rect);
        assert!(!ime.should_interrupt_composition);
        // gagaku → がが → 雅楽, then commit (the macOS sequence).
        typing_frame(&mut app, &ctx, vec![preedit("g", 1)]);
        typing_frame(&mut app, &ctx, vec![preedit("が", 1), preedit("がg", 2)]);
        typing_frame(&mut app, &ctx, vec![preedit("ががく", 3)]);
        assert_eq!(plain(&app, id), "ががく");
        // While composing: plain text events, the clipboard and Undo (the native menu's ⌘Z
        // reaches `menus::invoke`) all wait.
        typing_frame(&mut app, &ctx, vec![egui::Event::Text("x".into()), egui::Event::Paste("y".into())]);
        crate::menus::invoke(&mut app, "edit.undo", json!({}));
        assert!(!crate::menus::enabled(&app, "edit.undo"));
        assert_eq!(plain(&app, id), "ががく");
        let ime2 =
            typing_frame(&mut app, &ctx, vec![egui::Event::Ime(egui::ImeEvent::Preedit { text: "雅楽".into(), active_range_chars: Some(0..2) })])
                .unwrap();
        assert!(ime2.rect.center().x <= ime.rect.center().x + 1.0, "the window stays at the clause being converted");
        typing_frame(&mut app, &ctx, vec![preedit("", 0), egui::Event::Ime(egui::ImeEvent::Commit("雅楽".into()))]);
        assert_eq!(plain(&app, id), "雅楽");
        assert!(!app.session.tool_composing());
        // After the commit, text and Undo work again.
        typing_frame(&mut app, &ctx, vec![egui::Event::Text("!".into())]);
        assert_eq!(plain(&app, id), "雅楽!");
        crate::menus::invoke(&mut app, "edit.undo", json!({}));
        assert_eq!(plain(&app, id), "");
    }

    #[test]
    fn clicking_away_mid_composition_keeps_the_text_and_interrupts_the_ime() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let ctx = egui::Context::default();
        typing_frame(&mut app, &ctx, vec![]);
        app.select_tool("type");
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let (a, b) = (xf.to_screen(Point::new(100.0, 100.0)), xf.to_screen(Point::new(300.0, 250.0)));
        let click =
            |p: Pos2, pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        typing_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(a), click(a, true)]);
        typing_frame(&mut app, &ctx, vec![click(a, false)]);
        let id = app.session.active().unwrap().selection.objects[0].0;
        typing_frame(&mut app, &ctx, vec![preedit("しょうこ", 4)]);
        // macOS sends nothing for a click away; the tool keeps the marked text and the IME is
        // told to drop its composition.
        typing_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(b), click(b, true)]);
        let ime = typing_frame(&mut app, &ctx, vec![click(b, false)]);
        assert_eq!(plain(&app, id), "しょうこ");
        assert!(!app.session.tool_composing());
        assert!(ime.expect("editing the new text").should_interrupt_composition);
        assert!(app.ime_marked.is_none());
        assert!(app.take_ime_discard(), "the host tells the system IME to drop its marked text");
        // Interrupted once, not every frame.
        assert!(!typing_frame(&mut app, &ctx, vec![]).unwrap().should_interrupt_composition);
        assert!(!app.take_ime_discard());
    }

    #[test]
    fn ime_edge_orders_never_eat_committed_text_or_lose_the_composition() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let ctx = egui::Context::default();
        typing_frame(&mut app, &ctx, vec![]);
        app.select_tool("type");
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let at = xf.to_screen(Point::new(100.0, 100.0));
        let click =
            |p: Pos2, pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        typing_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), click(at, true)]);
        typing_frame(&mut app, &ctx, vec![click(at, false)]);
        let id = app.session.active().unwrap().selection.objects[0].0;
        typing_frame(&mut app, &ctx, vec![egui::Event::Text("雅".into())]);
        let backspace =
            |pressed| egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        // The IME empties its marked text and the Backspace comes in the same frame.
        typing_frame(&mut app, &ctx, vec![preedit("が", 1)]);
        typing_frame(&mut app, &ctx, vec![preedit("", 0), backspace(true), backspace(false)]);
        assert_eq!(plain(&app, id), "雅", "the committed character stays");
        // A bare line-break commit ends the composition with the marked text, no newline.
        typing_frame(&mut app, &ctx, vec![preedit("がく", 2)]);
        typing_frame(&mut app, &ctx, vec![egui::Event::Ime(egui::ImeEvent::Commit("\n".into()))]);
        assert!(!app.session.tool_composing());
        assert_eq!(plain(&app, id), "雅がく");
        assert!(app.take_ime_discard());
        // Switching apps mid-composition: the composition goes on when the window comes back.
        typing_frame(&mut app, &ctx, vec![preedit("らく", 2)]);
        typing_frame(&mut app, &ctx, vec![egui::Event::WindowFocused(false)]);
        typing_frame(&mut app, &ctx, vec![egui::Event::WindowFocused(true), preedit("らくか", 3)]);
        assert!(app.session.tool_composing());
        assert!(!app.take_ime_discard());
        assert_eq!(plain(&app, id), "雅がくらくか");
    }

    #[test]
    fn zoom_with_mouse_wheel_makes_the_wheel_zoom_and_cmd_wheel_pan() {
        let none = egui::Modifiers::NONE;
        let wheel = vec2(0.0, 40.0);
        // Off (the default): the wheel pans, a Cmd-scroll (egui's zoom) zooms.
        assert_eq!(zoom_or_pan(1.0, wheel, none, false), (1.0, wheel));
        assert_eq!(zoom_or_pan(1.2, egui::Vec2::ZERO, egui::Modifiers::COMMAND, false).0, 1.2);
        // On: the wheel zooms around the pointer (in for a scroll up), and doesn't pan.
        let (f, pan) = zoom_or_pan(1.0, wheel, none, true);
        assert!(f > 1.0 && pan == egui::Vec2::ZERO, "{f} {pan:?}");
        // ...and a Cmd-scroll pans by what egui had turned into a zoom.
        let (f, pan) = zoom_or_pan((40.0f64 / 200.0).exp(), egui::Vec2::ZERO, egui::Modifiers::COMMAND, true);
        assert_eq!(f, 1.0);
        assert!((pan.y - 40.0).abs() < 1e-3, "{pan:?}");
    }

    #[test]
    fn use_precise_cursors_turns_drawing_cursors_into_the_crosshair() {
        assert_eq!(precise(Cursor::Pen, false), Cursor::Pen);
        assert_eq!(precise(Cursor::Pen, true), Cursor::Crosshair);
        assert_eq!(precise(Cursor::Eyedropper, true), Cursor::Crosshair);
        // Selecting and typing keep theirs.
        assert_eq!(precise(Cursor::Arrow, true), Cursor::Arrow);
        assert_eq!(precise(Cursor::Text, true), Cursor::Text);
        // The cursor the canvas shows for the Pen follows the preference.
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        app.select_tool("pen");
        let at = splinx_geom::Point::new(50.0, 50.0);
        let shown = |app: &mut SplinxApp| {
            let v = app.view_info();
            let on = app.session.prefs.use_precise_cursors;
            precise(app.session.cursor(at, splinx_tools::Mods::default(), v), on)
        };
        assert_ne!(shown(&mut app), Cursor::Crosshair);
        app.run("prefs.set", json!({"key": "usePreciseCursors", "value": true})).unwrap();
        assert_eq!(shown(&mut app), Cursor::Crosshair);
    }

    /// The texts a frame of the canvas painted.
    fn painted_texts(app: &mut SplinxApp) -> Vec<String> {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| show(app, ui));
        out.textures_delta.clear();
        fn texts(s: &Shape, out: &mut Vec<String>) {
            match s {
                Shape::Text(t) => out.push(t.galley.text().to_string()),
                Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut v = vec![];
        out.shapes.iter().for_each(|c| texts(&c.shape, &mut v));
        v
    }

    #[test]
    fn show_home_screen_decides_what_shows_with_no_document_open() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        let empty = |t: &[String]| t.iter().any(|t| t.starts_with("No document open"));
        assert!(!empty(&painted_texts(&mut app)), "on (the default): the Home screen");
        app.run("prefs.set", json!({"key": "showHomeScreen", "value": false})).unwrap();
        assert!(empty(&painted_texts(&mut app)), "off: the empty workspace");
        // Home still opens when asked for.
        app.run("app.home", json!({})).unwrap();
        assert!(!empty(&painted_texts(&mut app)));
    }

    #[test]
    fn anti_aliased_artwork_sets_the_canvas_edges_and_redraws() {
        assert_eq!(canvas_anti_alias(&splinx_engine::Prefs::default()), splinx_render::AntiAlias::Art);
        let p = splinx_engine::Prefs { anti_aliased_artwork: false, ..Default::default() };
        assert_eq!(canvas_anti_alias(&p), splinx_render::AntiAlias::None);
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 100, "height": 100})).unwrap();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        crate::prefs_dialog::apply_runtime(&mut app, &ctx);
        frame(&mut app, &ctx, vec![]);
        assert!(app.canvas.key.is_some());
        app.run("prefs.set", json!({"key": "antiAliasedArtwork", "value": false})).unwrap();
        crate::prefs_dialog::apply_runtime(&mut app, &ctx);
        assert!(app.canvas.key.is_none(), "the canvas renders again, with hard edges");
    }

    /// The circles and squares (rects) one canvas frame painted.
    fn painted_marks(app: &mut SplinxApp) -> (Vec<egui::epaint::CircleShape>, Vec<egui::epaint::RectShape>) {
        painted_marks_at(app, None)
    }

    /// [`painted_marks`] with the pointer at document point `at`.
    fn painted_marks_at(app: &mut SplinxApp, at: Option<splinx_geom::Point>) -> (Vec<egui::epaint::CircleShape>, Vec<egui::epaint::RectShape>) {
        let ctx = egui::Context::default();
        let events = match (at, app.canvas_rect, app.view()) {
            (Some(p), Some(r), Some(v)) => vec![egui::Event::PointerMoved(Xf::new(r, v).to_screen(p))],
            _ => vec![],
        };
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| show(app, ui));
        out.textures_delta.clear();
        fn walk(s: &Shape, c: &mut Vec<egui::epaint::CircleShape>, r: &mut Vec<egui::epaint::RectShape>) {
            match s {
                Shape::Circle(x) => c.push(*x),
                Shape::Rect(x) => r.push(x.clone()),
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, c, r)),
                _ => {}
            }
        }
        let (mut c, mut r) = (vec![], vec![]);
        out.shapes.iter().for_each(|x| walk(&x.shape, &mut c, &mut r));
        (c, r)
    }

    /// An ellipse selected whole with the Direct Selection tool: four anchors, eight handles.
    fn direct_ellipse() -> SplinxApp {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        app.session.execute("shape.ellipse", &json!({"x": 100, "y": 100, "width": 200, "height": 100})).unwrap();
        app.select_tool("directSelection");
        app
    }

    #[test]
    fn anchor_and_handle_display_follow_their_preferences() {
        let mut app = direct_ellipse();
        let set = |app: &mut SplinxApp, k: &str, v: Value| app.run("prefs.set", json!({"key": k, "value": v})).unwrap();
        let dots = |app: &mut SplinxApp| painted_marks(app).0;
        // The anchors' squares are the largest small squares (the centre mark is 4 points).
        let anchor_side = |app: &mut SplinxApp| painted_marks(app).1.iter().map(|r| r.rect.width()).filter(|w| *w < 20.0).fold(0.0f32, f32::max);
        // Defaults: 5-point squares, solid 2.75-point handle dots.
        let d = dots(&mut app);
        assert!(d.len() >= 8 && d.iter().all(|c| (c.radius - 2.75).abs() < 1e-3 && c.fill != Color32::WHITE), "{d:?}");
        assert_eq!(anchor_side(&mut app), 5.0);
        // Size 7: larger anchors and handles.
        set(&mut app, "anchorSize", json!(7));
        assert_eq!(anchor_side(&mut app), 9.0);
        assert!(dots(&mut app).iter().all(|c| (c.radius - 4.95).abs() < 1e-3));
        set(&mut app, "anchorSize", json!(3));
        // Hollow handles: white rings; Large: bigger dots.
        set(&mut app, "handleStyle", json!("hollow"));
        let d = dots(&mut app);
        assert!(d.iter().all(|c| c.fill == Color32::WHITE || c.fill == Color32::TRANSPARENT) && d.iter().any(|c| c.stroke.width > 0.0), "{d:?}");
        set(&mut app, "handleStyle", json!("large"));
        assert!(dots(&mut app).iter().all(|c| c.radius > 4.0));
        set(&mut app, "handleStyle", json!("solid"));
        // Four anchors selected: with Show handles when multiple anchors are selected off, none.
        set(&mut app, "showHandlesMultipleAnchors", json!(false));
        assert!(dots(&mut app).is_empty());
        set(&mut app, "showHandlesMultipleAnchors", json!(true));
        // The anchor under the pointer is drawn larger, unless the preference is off.
        let anchor = app.session.active().unwrap().doc.layers[0].children().unwrap()[0].path_data().unwrap().anchors().next().unwrap().2.p;
        let big = |app: &mut SplinxApp| painted_marks_at(app, Some(anchor)).1.iter().any(|r| r.rect.width() > 7.0 && r.rect.width() < 20.0);
        assert!(big(&mut app));
        set(&mut app, "highlightAnchorsOnHover", json!(false));
        assert!(!big(&mut app));
    }

    /// The line segments one canvas frame painted, as (colour, from, to).
    fn painted_lines(app: &mut SplinxApp, at: Option<splinx_geom::Point>) -> Vec<(Color32, Pos2, Pos2)> {
        let ctx = egui::Context::default();
        let events = match (at, app.canvas_rect, app.view()) {
            (Some(p), Some(r), Some(v)) => vec![egui::Event::PointerMoved(Xf::new(r, v).to_screen(p))],
            _ => vec![],
        };
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| show(app, ui));
        out.textures_delta.clear();
        fn walk(s: &Shape, v: &mut Vec<(Color32, Pos2, Pos2)>) {
            match s {
                Shape::LineSegment { points, stroke } => v.push((stroke.color, points[0], points[1])),
                Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        let mut v = vec![];
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut v));
        v
    }

    fn doc_app() -> SplinxApp {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        // One frame lays the canvas out.
        painted_lines(&mut app, None);
        app
    }

    #[test]
    fn the_grid_follows_its_colour_style_and_place() {
        let mut app = doc_app();
        app.ui.view.grid = true;
        let set = |app: &mut SplinxApp, k: &str, v: Value| app.run("prefs.set", json!({"key": k, "value": v})).unwrap();
        set(&mut app, "gridColor", json!("#ff0000"));
        let red = |app: &mut SplinxApp| painted_lines(app, None).iter().filter(|(c, ..)| *c == Color32::from_rgb(255, 0, 0)).count();
        assert!(red(&mut app) > 4, "gridlines in the grid colour");
        // Dots: no gridlines, a dot where they cross.
        set(&mut app, "gridStyle", json!("dots"));
        assert_eq!(red(&mut app), 0);
        let (_, rects) = painted_marks(&mut app);
        assert!(rects.iter().filter(|r| r.fill == Color32::from_rgb(255, 0, 0)).count() > 4);
        set(&mut app, "gridStyle", json!("lines"));
        // Grids In Back: painted before the art (its image); off, after it.
        let grid_after_art = |app: &mut SplinxApp| {
            let ctx = egui::Context::default();
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show(app, ui));
            out.textures_delta.clear();
            fn flat(s: &Shape, v: &mut Vec<Shape>) {
                match s {
                    Shape::Vec(x) => x.iter().for_each(|s| flat(s, v)),
                    s => v.push(s.clone()),
                }
            }
            let mut v = vec![];
            out.shapes.iter().for_each(|c| flat(&c.shape, &mut v));
            let art = v.iter().position(|s| matches!(s, Shape::Mesh(m) if m.texture_id != egui::TextureId::default())).unwrap();
            let grid = v.iter().position(|s| matches!(s, Shape::LineSegment { stroke, .. } if stroke.color == Color32::from_rgb(255, 0, 0))).unwrap();
            grid > art
        };
        assert!(!grid_after_art(&mut app), "in back (the default)");
        set(&mut app, "gridsInBack", json!(false));
        assert!(grid_after_art(&mut app), "over the art");
    }

    #[test]
    fn guides_take_their_colour_and_style() {
        let mut app = doc_app();
        app.run("guide.add", json!({"vertical": true, "pos": 100})).unwrap();
        app.run("prefs.set", json!({"key": "guideColor", "value": "#00ff00"})).unwrap();
        let green = |app: &mut SplinxApp| painted_lines(app, None).iter().filter(|(c, ..)| *c == Color32::from_rgb(0, 255, 0)).count();
        assert_eq!(green(&mut app), 1, "one line");
        app.run("prefs.set", json!({"key": "guideStyle", "value": "dots"})).unwrap();
        assert!(green(&mut app) > 20, "dots: many short dashes");
    }

    #[test]
    fn the_pixel_grid_shows_in_pixel_preview_past_600_percent() {
        let mut app = doc_app();
        app.run("view.setZoom", json!({"zoom": 800, "center": [25, 25]})).unwrap();
        app.run("view.pixelPreview", json!({})).unwrap();
        let hairlines = |app: &mut SplinxApp| painted_lines(app, None).iter().filter(|(c, ..)| *c == Color32::from_black_alpha(28)).count();
        assert!(hairlines(&mut app) > 50);
        app.run("prefs.set", json!({"key": "showPixelGrid", "value": false})).unwrap();
        assert_eq!(hairlines(&mut app), 0);
    }

    #[test]
    fn object_highlighting_outlines_the_object_under_the_pointer() {
        let mut app = doc_app();
        app.session.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 100, "height": 80})).unwrap();
        app.session.execute("select.none", &json!({})).unwrap();
        let at = Some(splinx_geom::Point::new(150.0, 140.0));
        let outlined = |app: &mut SplinxApp| !painted_paths(app, at).is_empty();
        assert!(outlined(&mut app), "on (the default)");
        app.run("prefs.set", json!({"key": "objectHighlighting", "value": false})).unwrap();
        assert!(!outlined(&mut app));
    }

    /// A track matte isn't drawn, so the canvas outlines it (dashed) with the Timeline closed, and a click on that
    /// outline selects it; with the Timeline open only a selected matte is outlined.
    #[test]
    fn a_track_matte_shows_as_an_outline_and_is_clicked_on_it() {
        let mut app = doc_app();
        let disc = app.run("shape.ellipse", json!({"x": 100, "y": 100, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap();
        let title = app.run("shape.rectangle", json!({"x": 60, "y": 130, "width": 200, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.matte", json!({"ids": [title], "matte": disc})).unwrap();
        app.run("select.none", json!({})).unwrap();
        let dashes = |app: &mut SplinxApp| {
            let ctx = egui::Context::default();
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show(app, ui));
            out.textures_delta.clear();
            fn walk(s: &Shape, n: &mut usize) {
                match s {
                    Shape::LineSegment { .. } => *n += 1,
                    Shape::Vec(x) => x.iter().for_each(|s| walk(s, n)),
                    _ => {}
                }
            }
            let mut n = 0;
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut n));
            n
        };
        let _ = dashes(&mut app);
        let outlined = dashes(&mut app);
        app.run("anim.matte", json!({"ids": [title], "remove": true})).unwrap();
        let _ = dashes(&mut app);
        assert!(outlined > dashes(&mut app) + 20, "the matte's dashed outline");
        app.run("anim.matte", json!({"ids": [title], "matte": disc})).unwrap();
        app.run("select.none", json!({})).unwrap();
        // its outline (the disc's left edge) is clicked; inside, the title under it
        let hit = |app: &SplinxApp, x: f64, y: f64| hit_at(app, splinx_geom::Point::new(x, y), 1.0).map(|h| h.leaf.0);
        assert_eq!(hit(&app, 100.5, 150.0), Some(disc));
        assert_eq!(hit(&app, 150.0, 150.0), Some(title));
        assert_eq!(hit(&app, 150.0, 110.0), None);
        // Timeline open: outlined only while selected
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("select.none", json!({})).unwrap();
        let none = dashes(&mut app);
        app.run("select.set", json!({"ids": [disc]})).unwrap();
        assert!(dashes(&mut app) > none + 20, "selected: outlined");
    }

    /// The stroked polylines (path outlines) one canvas frame painted with the pointer at `at`.
    fn painted_paths(app: &mut SplinxApp, at: Option<splinx_geom::Point>) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let events = match (at, app.canvas_rect, app.view()) {
            (Some(p), Some(r), Some(v)) => vec![egui::Event::PointerMoved(Xf::new(r, v).to_screen(p))],
            _ => vec![],
        };
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| show(app, ui));
        out.textures_delta.clear();
        fn walk(s: &Shape, v: &mut Vec<Shape>) {
            match s {
                Shape::Path(p) if p.stroke.width >= 1.4 => v.push(s.clone()),
                Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        let mut v = vec![];
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut v));
        v
    }

    #[test]
    fn real_time_drawing_off_keeps_the_art_still_while_a_tool_drags() {
        for live in [true, false] {
            let mut app = doc_app();
            // Render in the frame (no worker), as a light document does.
            app.canvas.worker = None;
            app.session.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 100, "height": 80})).unwrap();
            app.run("prefs.set", json!({"key": "realTimeDrawing", "value": live})).unwrap();
            painted_lines(&mut app, None);
            let before = app.canvas.key.clone().unwrap().revision;
            // A Selection-tool drag of the rectangle, still held.
            let v = app.view_info();
            for (k, x) in [(PointerKind::Down, 150.0), (PointerKind::Drag, 180.0), (PointerKind::Drag, 200.0)] {
                app.session.pointer(&PointerEvent::new(k, x, 140.0), v).unwrap();
            }
            assert!(app.session.tool_busy());
            painted_lines(&mut app, None);
            let drawn = app.canvas.key.clone().unwrap().revision;
            assert_eq!(drawn != before, live, "real-time drawing {live}: the art redrawn mid-drag");
            app.session.pointer(&PointerEvent::new(PointerKind::Up, 200.0, 140.0), v).unwrap();
            painted_lines(&mut app, None);
            assert_eq!(app.canvas.key.clone().unwrap().revision, app.session.active().unwrap().revision, "drawn when the drag ends");
        }
    }

    #[test]
    fn gpu_performance_and_anti_aliased_bitmaps_reach_the_canvas_render() {
        // The options the canvas renders with ([`canvas_render_flags`]).
        let p = splinx_engine::Prefs::default();
        assert_eq!(canvas_render_flags(&p, false), (true, true));
        assert_eq!(canvas_render_flags(&p, true), (true, false), "Pixel Preview: bitmaps not smoothed by default");
        let p = splinx_engine::Prefs { gpu_performance: false, anti_aliased_bitmaps: true, ..Default::default() };
        assert_eq!(canvas_render_flags(&p, true), (false, true));
    }

    #[test]
    fn touch_gestures_off_stops_pinch_zoom() {
        for on in [true, false] {
            let mut app = doc_app();
            app.run("prefs.set", json!({"key": "touchGestures", "value": on})).unwrap();
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos2(400.0, 300.0))]);
            let before = app.view().unwrap().zoom;
            frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos2(400.0, 300.0)), egui::Event::Zoom(1.5)]);
            let after = app.view().unwrap().zoom;
            assert_eq!((after - before * 1.5).abs() < 1e-6, on, "touch gestures {on}: {before} → {after}");
        }
    }

    #[test]
    fn scale_cursor_with_ui_decides_whether_the_painted_cursor_scales() {
        for on in [true, false] {
            let mut app = doc_app();
            app.select_tool("pen");
            app.run("prefs.set", json!({"key": "scaleCursorWithUi", "value": on})).unwrap();
            let ctx = egui::Context::default();
            ctx.set_zoom_factor(2.0);
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                    focused: true,
                    events: vec![egui::Event::PointerMoved(pos2(200.0, 150.0))],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| show(&mut app, ui));
                out.textures_delta.clear();
            }
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tool-cursor"));
            let s = ctx.layer_transform_to_global(layer).map_or(1.0, |t| t.scaling);
            assert_eq!((s - 1.0).abs() < 1e-6, on, "scale with UI {on}: {s}");
        }
    }
}
