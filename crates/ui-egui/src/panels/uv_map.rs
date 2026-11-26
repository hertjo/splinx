//! UV Map panel (Window › Arrange and Shape › UV Map): the selected solid's mesh laid out flat in UV space, every face's
//! edges at its texture coordinates. The islands (front, back, sides) are side by side, each at its own
//! coordinates, so one sees where art placed on an island (Map Art) lands on the solid.

use egui::{Sense, Ui, pos2, vec2};
use splinx_doc::Node;

use super::first_selected;
use crate::SplinxApp;
use crate::theme::Tokens;
use crate::widgets::{self, dim_label};

/// The panel id (Window › Arrange and Shape › UV Map).
pub const ID: &str = "uvMap";

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let Some(n) = first_selected(app) else {
        dim_label(ui, tl!("Select a 3D solid to see its UV map."));
        return;
    };
    if splinx_effects::uv_map(&n).is_some() {
        uv_view(app, ui, &n);
        return;
    }
    // a scene: its solids as tabs (clicking one on the canvas selects the whole scene)
    let solids = solids_in(&n);
    if solids.is_empty() {
        dim_label(ui, tl!("Select a 3D solid (Extrude, Revolve or Inflate) to see its UV map."));
        return;
    }
    let id = egui::Id::new(("uv-map-member", n.id.0));
    let current = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(solids.len() - 1);
    let labels: Vec<String> = solids.iter().enumerate().map(|(k, s)| label(s, k)).collect();
    let chosen = if solids.len() <= 4 {
        widgets::tab_bar(ui, &labels.iter().map(String::as_str).collect::<Vec<_>>(), current)
    } else {
        let mut pick = None;
        egui::ComboBox::from_id_salt(id).selected_text(&labels[current]).show_ui(ui, |ui| {
            for (k, l) in labels.iter().enumerate() {
                if ui.selectable_label(k == current, l).clicked() {
                    pick = Some(k);
                }
            }
        });
        pick
    };
    let current = chosen.unwrap_or(current);
    ui.data_mut(|d| d.insert_temp(id, current));
    ui.add_space(4.0);
    uv_view(app, ui, &solids[current]);
}

/// The solids in a scene (its members with a 3D solid, in nested groups too), in paint order.
fn solids_in(n: &Node) -> Vec<Node> {
    let mut out = vec![];
    for c in n.children().into_iter().flatten() {
        if splinx_effects::uv_map(c).is_some() {
            out.push((**c).clone());
        } else if c.children().is_some() {
            out.extend(solids_in(c));
        }
    }
    out
}

/// A solid's tab: its name, else its kind and number.
fn label(n: &Node, k: usize) -> String {
    if let Some(name) = n.name.as_deref().filter(|s| !s.trim().is_empty()) {
        return name.to_string();
    }
    let kind = n.appearance.effects.iter().rev().find(|e| e.visible && splinx_effects::is_three_d(&e.id)).map_or("Solid", |e| match e.id.as_str() {
        splinx_effects::THREE_D_EXTRUDE => "Extrude",
        splinx_effects::THREE_D_REVOLVE => "Revolve",
        splinx_effects::THREE_D_INFLATE => "Inflate",
        _ => "Solid",
    });
    format!("{} {}", tl!(kind), k + 1)
}

/// The solid's mesh in UV space: every face's edges at its texture coordinates, over the art mapped onto
/// it. Front and back side by side on top, the sides' strip across below, each island at its own
/// coordinates (art reaching past an island is cut at its edge), drawn by the renderer so art keeps its
/// holes, and kept until the document changes.
fn uv_view(app: &mut SplinxApp, ui: &mut Ui, n: &Node) {
    controls(app, ui, n);
    ui.add_space(4.0);
    let t = Tokens::get(ui.ctx());
    let w = ui.available_width();
    let h = ui.available_height().max(140.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
    ui.painter().rect_filled(rect, 3.0, t.input);
    // the map and its layout at the view's size: rebuilt only when the document or the view's size changes
    let key = format!(
        "{}:{}:{}:{}x{}",
        app.session.active().map_or(0, |d| d.uid),
        app.session.active().map_or(0, |d| d.revision),
        n.id.0,
        w.round(),
        h.round()
    );
    let Some(laid) = laid_out(&key, n, w as f64, h as f64) else {
        dim_label(ui, tl!("No UV map: this solid has no faces."));
        return;
    };
    let mut view = View::load(ui, n.id.0, [w as f64, h as f64]);
    let uid = app.session.active().map_or(0, |d| d.uid);
    // a click picks the chart under the pointer (empty room: none), shown on the solid on the canvas too;
    // a double-click on a chart zooms to it
    // (a click on the zoom control is the control's, not a pick of what lies under it)
    let on_bar = resp.interact_pointer_pos().is_some_and(|p| bar_rect(rect).contains(p));
    let picked = (resp.clicked() || resp.double_clicked()) && !on_bar;
    let hit = if picked { resp.interact_pointer_pos().and_then(|at| pick(&laid, &view, rect, at)) } else { None };
    if picked {
        let new = hit.map(|fi| crate::UvHighlight {
            doc: uid,
            solid: n.id,
            faces: (0..laid.chart_of.len()).filter(|k| laid.chart_of[*k] == laid.chart_of[fi]).collect(),
        });
        if new != app.canvas.uv_highlight {
            app.canvas.uv_highlight = new;
            // the canvas (drawn before this panel) shows it on the next frame
            ui.ctx().request_repaint();
        }
    }
    let selected: Vec<usize> =
        app.canvas.uv_highlight.as_ref().filter(|h| h.doc == uid && h.solid == n.id).map(|h| h.faces.clone()).unwrap_or_default();
    let focus = selection_bounds(&laid, &selected);
    if resp.double_clicked() && hit.is_some() {
        if let Some(b) = focus {
            view.frame(b, ui.input(|i| i.time));
        }
    } else {
        view.navigate(ui, &resp, rect);
    }
    view.store(ui, n.id.0);
    draw(ui, rect, &key, &laid, &view, t.text);
    highlight(ui, rect, &laid, &view, &selected, t.accent);
    // the islands' names, where they are in the view
    let painter = ui.painter_at(rect);
    for (island, _, at, _) in &laid.placed {
        let name = match island {
            splinx_three::Island::Front => tl!("Front"),
            splinx_three::Island::Back => tl!("Back"),
            splinx_three::Island::Sides => tl!("Sides"),
            splinx_three::Island::Surface => tl!("Surface"),
        };
        let p = view.to_screen(rect, [at[0], at[1] - f64::from(LABEL) / view.zoom.max(1.0) + 2.0 / view.zoom]);
        painter.text(p, egui::Align2::LEFT_TOP, name, egui::FontId::proportional(10.0), t.text_dim);
    }
    zoom_bar(ui, rect, n.id.0, &mut view, focus);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    }
}

/// The map, where its islands go and its charts (faces joined by shared UV edges: the parts one picks),
/// cached by `key` (document, revision, object, view size).
struct LaidOut {
    map: splinx_effects::UvMap,
    placed: Vec<Placed>,
    chart_of: Vec<usize>,
}

type Laid = std::rc::Rc<LaidOut>;

/// Each face's chart: faces of one island that share a UV edge are one chart.
fn charts(map: &splinx_effects::UvMap) -> Vec<usize> {
    let n = map.faces.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let key = |q: &[f64; 2]| ((q[0] * 1e4).round() as i64, (q[1] * 1e4).round() as i64);
    // (island, one end, the other) → the first face with that edge
    type Edge = (u8, (i64, i64), (i64, i64));
    let mut seen: std::collections::HashMap<Edge, usize> = std::collections::HashMap::new();
    for (fi, (island, rings)) in map.faces.iter().enumerate() {
        for ring in rings {
            for k in 0..ring.len() {
                let (a, b) = (key(&ring[k]), key(&ring[(k + 1) % ring.len()]));
                let edge = (*island as u8, a.min(b), a.max(b));
                match seen.get(&edge) {
                    Some(&other) => {
                        let (x, y) = (root(&mut parent, fi), root(&mut parent, other));
                        parent[x] = y;
                    }
                    None => {
                        seen.insert(edge, fi);
                    }
                }
            }
        }
    }
    (0..n).map(|i| root(&mut parent, i)).collect()
}

fn laid_out(key: &str, n: &Node, w: f64, h: f64) -> Option<Laid> {
    use std::cell::RefCell;
    thread_local! {
        static LAID: RefCell<Option<(String, Laid)>> = const { RefCell::new(None) };
    }
    LAID.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((k, l)) = c.as_ref()
            && k == key
        {
            return Some(l.clone());
        }
        let map = splinx_effects::uv_map(n)?;
        let placed = layout(&map, w, h)?;
        let chart_of = charts(&map);
        let l = std::rc::Rc::new(LaidOut { map, placed, chart_of });
        *c = Some((key.to_string(), l.clone()));
        Some(l)
    })
}

/// How far in the view is zoomed and where it looks: `zoom` 1 shows the whole map (the layout fills the
/// view), `center` is the point of the layout at the view's centre (layout points).
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    zoom: f64,
    center: [f64; 2],
    /// the view's size the layout was made for (a resized panel starts over, fitted)
    size: [f64; 2],
    /// when the view last moved (seconds, the UI's clock): it is drawn sharp again once it rests
    moved: f64,
}

/// The deepest zoom (×100,000: a point of the layout across a whole screen).
const MAX_ZOOM: f64 = 100_000.0;

/// How long the view rests before it is drawn sharp at its new zoom (seconds).
const SETTLE: f64 = 0.12;

impl View {
    fn fit(size: [f64; 2]) -> Self {
        Self { zoom: 1.0, center: [size[0] / 2.0, size[1] / 2.0], size, moved: 0.0 }
    }

    fn load(ui: &Ui, id: u64, size: [f64; 2]) -> Self {
        let v = ui.data(|d| d.get_temp::<View>(egui::Id::new(("uv-view", id))));
        v.filter(|v| v.size == size).unwrap_or_else(|| Self::fit(size))
    }

    fn store(&self, ui: &Ui, id: u64) {
        ui.data_mut(|d| d.insert_temp(egui::Id::new(("uv-view", id)), *self));
    }

    fn to_screen(self, rect: egui::Rect, p: [f64; 2]) -> egui::Pos2 {
        let c = rect.center();
        pos2(c.x + ((p[0] - self.center[0]) * self.zoom) as f32, c.y + ((p[1] - self.center[1]) * self.zoom) as f32)
    }

    fn to_layout(self, rect: egui::Rect, p: egui::Pos2) -> [f64; 2] {
        let c = rect.center();
        [self.center[0] + f64::from(p.x - c.x) / self.zoom, self.center[1] + f64::from(p.y - c.y) / self.zoom]
    }

    /// Zoom by `factor` keeping the layout point under `at` (a screen point) where it is.
    fn zoom_about(&mut self, rect: egui::Rect, at: egui::Pos2, factor: f64, now: f64) {
        let before = self.to_layout(rect, at);
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        let after = self.to_layout(rect, at);
        self.center = [self.center[0] + before[0] - after[0], self.center[1] + before[1] - after[1]];
        self.clamp();
        self.moved = now;
    }

    /// Zoom to show the layout box `b` with some room round it.
    fn frame(&mut self, b: ([f64; 2], [f64; 2]), now: f64) {
        let (w, h) = ((b.1[0] - b.0[0]).max(1e-9), (b.1[1] - b.0[1]).max(1e-9));
        self.zoom = (self.size[0] / (w * 1.3)).min(self.size[1] / (h * 1.3)).clamp(1.0, MAX_ZOOM);
        self.center = [(b.0[0] + b.1[0]) / 2.0, (b.0[1] + b.1[1]) / 2.0];
        self.clamp();
        self.moved = now;
    }

    /// Keep the view over the map (its centre within the layout).
    fn clamp(&mut self) {
        self.center = [self.center[0].clamp(0.0, self.size[0]), self.center[1].clamp(0.0, self.size[1])];
        if self.zoom <= 1.0 + 1e-9 {
            self.center = [self.size[0] / 2.0, self.size[1] / 2.0];
        }
    }

    /// Pinch or ⌘/Ctrl-scroll zooms about the pointer; scrolling or dragging pans; a double-click fits.
    fn navigate(&mut self, ui: &Ui, resp: &egui::Response, rect: egui::Rect) {
        let now = ui.input(|i| i.time);
        if resp.double_clicked() {
            *self = Self { moved: now, ..Self::fit(self.size) };
            return;
        }
        if resp.dragged() {
            let d = resp.drag_delta();
            self.center = [self.center[0] - f64::from(d.x) / self.zoom, self.center[1] - f64::from(d.y) / self.zoom];
            self.clamp();
            self.moved = now;
        }
        if !resp.hovered() {
            return;
        }
        let (zoom, scroll, at) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
        let at = at.unwrap_or(rect.center());
        if (zoom - 1.0).abs() > 1e-4 {
            self.zoom_about(rect, at, f64::from(zoom), now);
        } else if scroll != egui::Vec2::ZERO && self.zoom > 1.0 {
            self.center = [self.center[0] - f64::from(scroll.x) / self.zoom, self.center[1] - f64::from(scroll.y) / self.zoom];
            self.clamp();
            self.moved = now;
        }
    }

    /// The part of the layout in view: (min, max).
    fn region(&self) -> ([f64; 2], [f64; 2]) {
        let half = [self.size[0] / (2.0 * self.zoom), self.size[1] / (2.0 * self.zoom)];
        ([self.center[0] - half[0], self.center[1] - half[1]], [self.center[0] + half[0], self.center[1] + half[1]])
    }
}

/// The face under the screen point `at`, if any.
fn pick(laid: &LaidOut, view: &View, rect: egui::Rect, at: egui::Pos2) -> Option<usize> {
    let p = view.to_layout(rect, at);
    for (island, lo, origin, scale) in &laid.placed {
        let uv = [lo[0] + (p[0] - origin[0]) / scale, lo[1] + (p[1] - origin[1]) / scale];
        let inside = |ring: &Vec<[f64; 2]>| {
            let n = ring.len();
            let mut odd = false;
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + n - 1) % n]);
                if (a[1] > uv[1]) != (b[1] > uv[1]) && uv[0] < (b[0] - a[0]) * (uv[1] - a[1]) / (b[1] - a[1]) + a[0] {
                    odd = !odd;
                }
            }
            odd
        };
        let hit = laid
            .map
            .faces
            .iter()
            .enumerate()
            .filter(|(_, (i, _))| i == island)
            .find(|(_, (_, rings))| rings.iter().filter(|r| inside(r)).count() % 2 == 1);
        if let Some((fi, _)) = hit {
            return Some(fi);
        }
    }
    None
}

/// Where a face's UV point lands in the layout.
fn placed_at(laid: &LaidOut, island: splinx_three::Island, q: [f64; 2]) -> Option<[f64; 2]> {
    let (_, lo, at, scale) = laid.placed.iter().find(|p| p.0 == island)?;
    Some([at[0] + (q[0] - lo[0]) * scale, at[1] + (q[1] - lo[1]) * scale])
}

/// The layout bounds of the faces `faces`.
fn selection_bounds(laid: &LaidOut, faces: &[usize]) -> Option<([f64; 2], [f64; 2])> {
    let pts = faces
        .iter()
        .filter_map(|i| laid.map.faces.get(*i))
        .flat_map(|(island, rings)| rings.iter().flatten().filter_map(|q| placed_at(laid, *island, *q)));
    let (lo, hi) = pts
        .fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]));
    (lo[0] <= hi[0]).then_some((lo, hi))
}

/// The edges of `rings` (closed outlines of faces) that only one of them has: the outline of the region they make.
pub(crate) fn boundary(rings: &[Vec<egui::Pos2>]) -> Vec<[egui::Pos2; 2]> {
    let key = |p: egui::Pos2| ((p.x * 64.0).round() as i64, (p.y * 64.0).round() as i64);
    type Key = ((i64, i64), (i64, i64));
    let mut count: std::collections::HashMap<Key, (usize, [egui::Pos2; 2])> = std::collections::HashMap::new();
    for ring in rings {
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                continue;
            }
            count.entry((ka.min(kb), ka.max(kb))).or_insert((0, [a, b])).0 += 1;
        }
    }
    count.into_values().filter(|(n, _)| *n == 1).map(|(_, e)| e).collect()
}

/// The faces `rings` (convex: triangles, quads) filled with `fill` as one plain triangle mesh: no feathered edges,
/// which spike out of slivers of faces.
pub(crate) fn fill_faces(painter: &egui::Painter, rings: &[Vec<egui::Pos2>], fill: egui::Color32) {
    let mut mesh = egui::epaint::Mesh::default();
    for ring in rings.iter().filter(|r| r.len() >= 3 && r.len() <= 4) {
        let base = mesh.vertices.len() as u32;
        for p in ring {
            mesh.colored_vertex(*p, fill);
        }
        for k in 1..ring.len() as u32 - 1 {
            mesh.add_triangle(base, base + k, base + k + 1);
        }
    }
    if !mesh.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// The picked chart, tinted and outlined in the accent colour.
fn highlight(ui: &Ui, rect: egui::Rect, laid: &LaidOut, view: &View, faces: &[usize], accent: egui::Color32) {
    if faces.is_empty() {
        return;
    }
    let painter = ui.painter_at(rect);
    let fill = egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70);
    let mut rings = vec![];
    for (island, face) in faces.iter().filter_map(|i| laid.map.faces.get(*i)) {
        for ring in face {
            let pts: Vec<egui::Pos2> = ring.iter().filter_map(|q| placed_at(laid, *island, *q)).map(|q| view.to_screen(rect, q)).collect();
            if pts.len() < 3 {
                continue;
            }
            rings.push(pts);
        }
    }
    fill_faces(&painter, &rings, fill);
    // the chart's border only, edge by edge (strokes along many tiny faces would spike at their sharp corners)
    for [a, b] in boundary(&rings) {
        painter.line_segment([a, b], egui::Stroke::new(1.2, accent));
    }
}

/// The last rendering of the view: what it shows (map key, region, zoom) and its texture.
struct Shot {
    key: String,
    region: ([f64; 2], [f64; 2]),
    zoom: f64,
    tex: egui::TextureHandle,
}

/// The map drawn in the view. While it moves, the last rendering follows it (scaled and shifted); once it
/// rests, the region in view is rendered afresh at the zoom, so lines stay hairlines and edges sharp at
/// any depth.
fn draw(ui: &Ui, rect: egui::Rect, key: &str, laid: &Laid, view: &View, line: egui::Color32) {
    use std::cell::RefCell;
    thread_local! {
        static RENDERER: RefCell<splinx_render::Renderer> = RefCell::new(splinx_render::Renderer::new());
        static SHOT: RefCell<Option<Shot>> = const { RefCell::new(None) };
    }
    let now = ui.input(|i| i.time);
    let region = view.region();
    let current = SHOT.with(|s| s.borrow().as_ref().is_some_and(|s| s.key == key && s.region == region && s.zoom == view.zoom));
    let resting = now - view.moved >= SETTLE;
    let stale = SHOT.with(|s| s.borrow().as_ref().is_none_or(|s| s.key != key));
    if !current && (resting || stale) {
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let doc = uv_doc(&laid.map, &laid.placed, view.size[0], view.size[1], line, 0.6 / view.zoom);
        let r = splinx_geom::Rect::new(region.0[0], region.0[1], region.1[0], region.1[1]);
        let img = RENDERER.with(|rd| rd.borrow_mut().render_region(&doc, r, ppp * view.zoom, false));
        let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
        let tex = ui.ctx().load_texture("uv-map-view", color, egui::TextureOptions::LINEAR);
        SHOT.with(|s| *s.borrow_mut() = Some(Shot { key: key.to_string(), region, zoom: view.zoom, tex }));
    } else if !current {
        // moving: drawn sharp once it rests
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(SETTLE));
    }
    SHOT.with(|s| {
        if let Some(shot) = s.borrow().as_ref().filter(|s| s.key == key) {
            let screen = egui::Rect::from_min_max(view.to_screen(rect, shot.region.0), view.to_screen(rect, shot.region.1));
            ui.painter_at(rect).image(shot.tex.id(), screen, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
    });
}

/// The zoom control floating at the view's bottom right: out, the zoom, in, fit.
/// Where the zoom control sits in the view `rect`.
fn bar_rect(rect: egui::Rect) -> egui::Rect {
    let (bw, bh) = (158.0, 26.0);
    egui::Rect::from_min_size(pos2(rect.right() - bw - 8.0, rect.bottom() - bh - 8.0), vec2(bw, bh))
}

fn zoom_bar(ui: &mut Ui, rect: egui::Rect, id: u64, view: &mut View, focus: Option<([f64; 2], [f64; 2])>) {
    let t = Tokens::get(ui.ctx());
    let bar = bar_rect(rect);
    let (bw, bh) = (bar.width(), bar.height());
    if rect.width() < bw + 24.0 || rect.height() < bh + 24.0 {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(bar, bh / 2.0, t.panel);
    painter.rect_stroke(bar, bh / 2.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let now = ui.input(|i| i.time);
    let button = |ui: &mut Ui, r: egui::Rect, icon: &str, tip: &str, enabled: bool| -> bool {
        if !enabled {
            crate::icons::paint(ui, icon, egui::Rect::from_center_size(r.center(), vec2(14.0, 14.0)), t.text_dim.gamma_multiply(0.5));
            return false;
        }
        let resp = ui.interact(r, egui::Id::new(("uv-zoom", id, icon)), Sense::click()).on_hover_text(tip);
        if resp.hovered() {
            ui.painter().rect_filled(r.shrink(2.0), 9.0, t.hover);
        }
        crate::icons::paint(
            ui,
            icon,
            egui::Rect::from_center_size(r.center(), vec2(14.0, 14.0)),
            if resp.hovered() { t.text_strong } else { t.icon },
        );
        resp.clicked()
    };
    let cell = |k: f32, wd: f32| egui::Rect::from_min_size(pos2(bar.left() + 4.0 + k, bar.top() + 1.0), vec2(wd, bh - 2.0));
    let center = pos2(rect.center().x, rect.center().y);
    if button(ui, cell(0.0, 24.0), "minus", tl!("Zoom out"), true) {
        view.zoom_about(rect, center, 0.5, now);
    }
    // the zoom, as a percentage of the whole map in view
    let pct = view.zoom * 100.0;
    let label = if pct < 10_000.0 { format!("{pct:.0}%") } else { format!("{:.0}×", view.zoom) };
    ui.painter().text(cell(26.0, 48.0).center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), t.text);
    if button(ui, cell(76.0, 24.0), "plus", tl!("Zoom in"), true) {
        view.zoom_about(rect, center, 2.0, now);
    }
    if button(ui, cell(102.0, 24.0), "maximize-2", tl!("Fit the whole map (double-click an empty spot)"), true) {
        *view = View { moved: now, ..View::fit(view.size) };
    }
    let tip = if focus.is_some() { tl!("Zoom to the picked part (double-click it)") } else { tl!("Click a part of the map to pick it") };
    if button(ui, cell(128.0, 24.0), "frame", tip, focus.is_some())
        && let Some(b) = focus
    {
        view.frame(b, now);
    }
    view.store(ui, id);
}

/// The unwrap method and the UV checker, set on the solid shown (by id: in a scene it isn't selected).
fn controls(app: &mut SplinxApp, ui: &mut Ui, n: &Node) {
    use splinx_three::Unwrap;
    let Some((index, e)) = n.appearance.effects.iter().enumerate().rev().find(|(_, e)| e.visible && splinx_effects::is_three_d(&e.id)) else {
        return;
    };
    let p = &e.params;
    let set = |app: &mut SplinxApp, params: serde_json::Value| {
        app.run("effect.setParams", serde_json::json!({"index": index, "item": null, "ids": [n.id.0], "params": params})).ok();
    };
    let current = p.get("unwrap").and_then(serde_json::Value::as_str).and_then(Unwrap::parse).unwrap_or_default();
    let labels: Vec<&str> = Unwrap::ALL.iter().map(|u| unwrap_label(*u)).collect();
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Unwrap"));
        let w = (ui.available_width() - 4.0).max(90.0);
        if let Some(k) = widgets::dropdown(ui, ("uv-unwrap", n.id.0), unwrap_label(current), &labels, w) {
            set(app, serde_json::json!({"unwrap": Unwrap::ALL[k].name()}));
        }
    });
    ui.horizontal(|ui| {
        // the checker: a map of its own, added or taken away (other maps stay)
        let maps: Vec<serde_json::Value> = p.get("maps").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
        let on = maps.iter().any(|m| m.get("checker").is_some());
        if widgets::check(ui, tl!("UV Checker"), on, true) {
            let mut maps: Vec<serde_json::Value> = maps.into_iter().filter(|m| m.get("checker").is_none()).collect();
            if !on {
                // squares about a sixteenth of the layout across
                let size = splinx_effects::uv_map(n)
                    .and_then(|m| {
                        let pts = m.faces.iter().flat_map(|(_, r)| r.iter().flatten());
                        let (lo, hi) = pts.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
                            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
                        });
                        (lo[0] <= hi[0]).then(|| ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 16.0).max(1.0))
                    })
                    .unwrap_or(20.0);
                maps.push(serde_json::json!({"checker": {"size": (size * 10.0).round() / 10.0}}));
            }
            set(app, serde_json::json!({"maps": maps}));
        }
    });
}

fn unwrap_label(u: splinx_three::Unwrap) -> &'static str {
    use splinx_three::Unwrap;
    match u {
        Unwrap::Auto => tl!("Automatic"),
        Unwrap::Smart => tl!("Smart (conformal)"),
        Unwrap::Box => tl!("Box"),
        Unwrap::Spherical => tl!("Spherical"),
        Unwrap::Cylindrical => tl!("Cylindrical"),
        Unwrap::Planar => tl!("Planar"),
    }
}

/// Room for an island's name above it (points).
const LABEL: f32 = 13.0;

/// Where each island goes in a `w` × `h` view: (island, its UV bounds' top-left, where that lands in the
/// view, the scale). Front and back side by side on top, the sides below, the whole fitted with margins.
type Placed = (splinx_three::Island, [f64; 2], [f64; 2], f64);

fn layout(map: &splinx_effects::UvMap, w: f64, h: f64) -> Option<Vec<Placed>> {
    use splinx_three::Island;
    let bounds = |i: Island| {
        let pts = map.faces.iter().filter(|(j, _)| *j == i).flat_map(|(_, r)| r.iter().flatten());
        let (lo, hi) = pts.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
        });
        (lo[0] <= hi[0]).then_some((lo, hi))
    };
    let top: Vec<(Island, [f64; 2], [f64; 2])> =
        [Island::Front, Island::Back].into_iter().filter_map(|i| bounds(i).map(|(lo, hi)| (i, lo, hi))).collect();
    // the long islands, one row each: the sides' strip, a whole surface's packed charts
    let below: Vec<(Island, [f64; 2], [f64; 2])> =
        [Island::Sides, Island::Surface].into_iter().filter_map(|i| bounds(i).map(|(lo, hi)| (i, lo, hi))).collect();
    if top.is_empty() && below.is_empty() {
        return None;
    }
    let size = |lo: [f64; 2], hi: [f64; 2]| [(hi[0] - lo[0]).max(1e-6), (hi[1] - lo[1]).max(1e-6)];
    let top_w: f64 = top.iter().map(|(_, lo, hi)| size(*lo, *hi)[0]).sum();
    let top_h = top.iter().map(|(_, lo, hi)| size(*lo, *hi)[1]).fold(0.0, f64::max);
    let below_w = below.iter().map(|(_, lo, hi)| size(*lo, *hi)[0]).fold(0.0, f64::max);
    let below_h: f64 = below.iter().map(|(_, lo, hi)| size(*lo, *hi)[1]).sum();
    // gaps and labels are in view points, so the scale solves around them
    let (margin, gap, label) = (10.0, 14.0, f64::from(LABEL));
    let rows = usize::from(!top.is_empty()) + below.len();
    let room_w = (w - 2.0 * margin).max(1.0);
    let room_h = (h - 2.0 * margin - rows as f64 * label - (rows.saturating_sub(1)) as f64 * gap).max(1.0);
    let top_room = room_w - gap * (top.len().saturating_sub(1)) as f64;
    let scale = [top_room / top_w.max(1e-6), room_w / below_w.max(1e-6), room_h / (top_h + below_h).max(1e-6)]
        .into_iter()
        .filter(|s| s.is_finite() && *s > 0.0)
        .fold(f64::INFINITY, f64::min);
    let mut out = vec![];
    let mut y = margin + label;
    let mut x = margin;
    for (i, lo, hi) in &top {
        out.push((*i, *lo, [x, y], scale));
        x += size(*lo, *hi)[0] * scale + gap;
    }
    if !top.is_empty() {
        y += top_h * scale + gap + label;
    }
    for (i, lo, hi) in &below {
        out.push((*i, *lo, [margin, y], scale));
        y += size(*lo, *hi)[1] * scale + gap + label;
    }
    Some(out)
}

/// The view as a document: per island, the art mapped onto it (cut at the island's bounds) under its
/// faces' edges.
fn uv_doc(map: &splinx_effects::UvMap, layout: &[Placed], w: f64, h: f64, line: egui::Color32, width: f64) -> splinx_doc::Document {
    use splinx_doc::color::{Color, Paint};
    use splinx_doc::{Appearance, Document, NodeKind};
    use splinx_geom::{FillRule, PathData, Point, SubPath};
    use std::sync::Arc;
    let mut doc = Document::new(w, h);
    let layer = doc.layers[0].id;
    let poly = |rings: &[Vec<[f64; 2]>], to: &dyn Fn([f64; 2]) -> Point| {
        PathData::new(rings.iter().map(|r| SubPath::polyline(&r.iter().map(|q| to(*q)).collect::<Vec<_>>(), true)).collect())
    };
    let edge = Color::rgb(f32::from(line.r()) / 255.0, f32::from(line.g()) / 255.0, f32::from(line.b()) / 255.0);
    for (island, lo, at, scale) in layout {
        let to = |q: [f64; 2]| Point::new(at[0] + (q[0] - lo[0]) * scale, at[1] + (q[1] - lo[1]) * scale);
        let faces: Vec<&Vec<Vec<[f64; 2]>>> = map.faces.iter().filter(|(i, _)| i == island).map(|(_, r)| r).collect();
        let (blo, bhi) = faces.iter().flat_map(|r| r.iter().flatten()).fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
        });
        // the art, cut at the island's bounds
        let mut art: Vec<Arc<splinx_doc::Node>> = vec![];
        let mut clip =
            splinx_doc::Node::path(doc.alloc_id(), poly(&[vec![blo, [bhi[0], blo[1]], bhi, [blo[0], bhi[1]]]], &to), Appearance::default());
        if let NodeKind::Path { clipping, .. } = &mut clip.kind {
            *clipping = true;
        }
        art.push(Arc::new(clip));
        for (_, shapes) in map.art.iter().filter(|(i, _)| i.is_none_or(|i| i == *island)) {
            for s in shapes {
                let mut ap = Appearance::basic(Paint::solid(Color::rgb(s.rgb[0] as f32, s.rgb[1] as f32, s.rgb[2] as f32)), Paint::None, 0.0);
                if let Some(f) = ap.fill_mut() {
                    f.opacity = s.alpha as f32;
                }
                let mut node = splinx_doc::Node::path(doc.alloc_id(), poly(&s.contours, &to), ap);
                if let NodeKind::Path { rule, .. } = &mut node.kind {
                    *rule = FillRule::EvenOdd;
                }
                art.push(Arc::new(node));
            }
        }
        if art.len() > 1 {
            let mut g = splinx_doc::Node::group(doc.alloc_id(), art);
            if let NodeKind::Group { clip, .. } = &mut g.kind {
                *clip = true;
            }
            let _ = doc.insert(Some(layer), usize::MAX, g);
        }
        // the faces' edges on top
        for rings in faces {
            let ap = Appearance::basic(Paint::None, Paint::solid(edge), width);
            let id = doc.alloc_id();
            let _ = doc.insert(Some(layer), usize::MAX, splinx_doc::Node::path(id, poly(rings, &to), ap));
        }
    }
    doc
}

#[cfg(test)]
pub(crate) fn layout_for_tests(map: &splinx_effects::UvMap, w: f64, h: f64) -> Option<Vec<Placed>> {
    layout(map, w, h)
}

#[cfg(test)]
pub(crate) fn doc_for_tests(map: &splinx_effects::UvMap, placed: &[Placed], w: f64, h: f64) -> splinx_doc::Document {
    uv_doc(map, placed, w, h, egui::Color32::WHITE, 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extruded() -> LaidOut {
        let mut path = splinx_doc::Node::path(
            splinx_doc::NodeId(5),
            splinx_geom::PathData::single(splinx_geom::SubPath::polyline(
                &[
                    splinx_geom::Point::new(0.0, 0.0),
                    splinx_geom::Point::new(100.0, 0.0),
                    splinx_geom::Point::new(100.0, 60.0),
                    splinx_geom::Point::new(0.0, 60.0),
                ],
                true,
            )),
            splinx_doc::Appearance::default(),
        );
        path.appearance.effects.push(splinx_doc::Effect {
            id: splinx_effects::THREE_D_EXTRUDE.into(),
            params: serde_json::json!({"depth": 20}),
            visible: true,
        });
        let map = splinx_effects::uv_map(&path).unwrap();
        let placed = layout(&map, 400.0, 300.0).unwrap();
        let chart_of = charts(&map);
        LaidOut { map, placed, chart_of }
    }

    #[test]
    fn a_click_picks_a_part_of_the_map_and_its_whole_chart() {
        let laid = extruded();
        // three parts: the front cap, the back cap, and the walls' strip (its four walls joined)
        let mut parts: Vec<usize> = laid.chart_of.clone();
        parts.sort_unstable();
        parts.dedup();
        assert_eq!(parts.len(), 3);
        let sides: Vec<usize> = (0..laid.map.faces.len()).filter(|k| laid.map.faces[*k].0 == splinx_three::Island::Sides).collect();
        assert!(sides.iter().all(|k| laid.chart_of[*k] == laid.chart_of[sides[0]]));
        // the middle of the front island picks the front cap; empty room picks nothing
        let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        let view = View::fit([400.0, 300.0]);
        let front = laid.placed.iter().find(|p| p.0 == splinx_three::Island::Front).unwrap();
        let fb = selection_bounds(&laid, &[laid.map.faces.iter().position(|(i, _)| *i == splinx_three::Island::Front).unwrap()]).unwrap();
        let mid = view.to_screen(rect, [(fb.0[0] + fb.1[0]) / 2.0, (fb.0[1] + fb.1[1]) / 2.0]);
        let hit = pick(&laid, &view, rect, mid).expect("the front cap");
        assert_eq!(laid.map.faces[hit].0, front.0);
        assert_eq!(pick(&laid, &view, rect, pos2(399.0, 299.0)), None);
        // zooming to it frames its bounds
        let mut v = view;
        v.frame(fb, 1.0);
        let (lo, hi) = v.region();
        assert!(lo[0] <= fb.0[0] && hi[0] >= fb.1[0] && lo[1] <= fb.0[1] && hi[1] >= fb.1[1] && v.zoom > 1.0, "{lo:?} {hi:?} {fb:?}");
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_and_stays_over_the_map() {
        let rect = egui::Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 300.0));
        let mut v = View::fit([400.0, 300.0]);
        assert_eq!(v.region(), ([0.0, 0.0], [400.0, 300.0]), "fitted: the whole layout in view");
        // zoom in about a point: the layout point under it stays under it
        let at = pos2(110.0, 70.0);
        let under = v.to_layout(rect, at);
        v.zoom_about(rect, at, 8.0, 1.0);
        let still = v.to_layout(rect, at);
        assert!((under[0] - still[0]).abs() < 1e-9 && (under[1] - still[1]).abs() < 1e-9, "{under:?} {still:?}");
        assert_eq!(v.zoom, 8.0);
        // as deep as one likes, up to the limit; never further out than the whole map
        for _ in 0..40 {
            v.zoom_about(rect, at, 2.0, 2.0);
        }
        assert_eq!(v.zoom, MAX_ZOOM);
        let (lo, hi) = v.region();
        assert!(hi[0] - lo[0] < 0.01, "a tiny piece of the layout across the view");
        for _ in 0..60 {
            v.zoom_about(rect, at, 0.5, 3.0);
        }
        assert_eq!(v.zoom, 1.0);
        assert_eq!(v.center, [200.0, 150.0], "zoomed out: the whole map, centred");
        // the view's centre never leaves the layout
        v.zoom_about(rect, rect.left_top(), 4.0, 4.0);
        v.center = [-500.0, 900.0];
        v.clamp();
        assert_eq!(v.center, [0.0, 300.0]);
    }
}
