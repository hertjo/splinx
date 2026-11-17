//! The document tab strip. Tabs keep a minimum width (long titles end in "…") and scroll
//! sideways when they don't all fit, like a code editor's tabs: a trackpad's sideways swipe, the
//! mouse wheel (with or without Shift) over the strip, or the chevrons at either end that show
//! while tabs are hidden on that side. The document that becomes the current one (a click, a new
//! or opened document, Next/Previous Document, a script or the agent) scrolls into view, and the
//! button at the right end lists every open document while the strip overflows.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, CornerRadius, Galley, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::theme::{self, Tokens};
use crate::{SplinxApp, icons};

/// The strip's scroll state (not saved with the preferences).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabStrip {
    /// How far the tabs are scrolled to the left, in points.
    pub offset: f32,
    /// The tabs' total width and the width they are shown in, as of the last frame.
    pub content: f32,
    pub viewport: f32,
    /// Where the visible tabs start in the window (x, points), as of the last frame.
    pub left: f32,
    /// The current document (uid) and the document count when the strip last brought the current
    /// tab into view: either changing brings it into view again.
    revealed: Option<(u64, usize)>,
}

impl TabStrip {
    /// Whether some tabs don't fit (as of the last frame).
    pub fn overflows(&self) -> bool {
        self.content > self.viewport + 0.5
    }
}

/// One look of the strip: the full tabs (title, zoom and colour mode, × at the left) or the quiet
/// ones (the name, a dot or × at the right, the current one underlined).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Full,
    Quiet,
}

impl Look {
    /// The strip's height; `large`: User Interface › Large Tabs.
    fn height(self, large: bool) -> f32 {
        let h = match self {
            Look::Full => 35.0,
            Look::Quiet => 32.0,
        };
        if large { h + LARGE_EXTRA } else { h }
    }
    /// Room around the title (the tab's width is the title's plus this).
    fn padding(self) -> f32 {
        match self {
            Look::Full => 50.0,
            Look::Quiet => 52.0,
        }
    }
    fn min_width(self) -> f32 {
        match self {
            Look::Full => 120.0,
            Look::Quiet => 84.0,
        }
    }
    fn max_width(self) -> f32 {
        match self {
            Look::Full => 320.0,
            Look::Quiet => 240.0,
        }
    }
    fn gap(self) -> f32 {
        match self {
            Look::Full => 0.0,
            Look::Quiet => 2.0,
        }
    }
    fn lead(self) -> f32 {
        match self {
            Look::Full => 0.0,
            Look::Quiet => 8.0,
        }
    }
}

/// How much taller Large Tabs are.
pub const LARGE_EXTRA: f32 = 8.0;

/// Width of the "all documents" button at the right end, shown while the tabs overflow.
const MENU_BUTTON: f32 = 32.0;
/// Width of the fade (and the chevron's click area) at an end with hidden tabs.
const FADE: f32 = 28.0;

/// The offset that shows the span `start..end` (content coordinates) in a viewport `view` wide,
/// moving as little as possible and keeping `margin` clear at either end (under the fades).
pub fn reveal(offset: f32, start: f32, end: f32, view: f32, margin: f32) -> f32 {
    let margin = margin.min(((view - (end - start)) / 2.0).max(0.0));
    // A tab wider than the view shows its start.
    if start - margin < offset || end - start >= view {
        start - margin
    } else if end + margin > offset + view {
        end + margin - view
    } else {
        offset
    }
}

/// `offset` kept between 0 and the farthest the tabs can scroll.
pub fn clamp(offset: f32, content: f32, view: f32) -> f32 {
    if offset.is_finite() { offset.clamp(0.0, (content - view).max(0.0)) } else { 0.0 }
}

/// One frame's sideways scroll from the wheel or trackpad: a sideways swipe, or the vertical
/// wheel (Shift+wheel arrives as either). Positive scrolls the tabs left (shows later tabs).
pub fn wheel_step(delta: Vec2) -> f32 {
    if delta.x.abs() > delta.y.abs() { -delta.x } else { -delta.y }
}

/// A tab's title laid out on one line, ending in "…" when longer than `max_width`, and whether it
/// was cut. The cut keeps whole words and the file extension where it can
/// ([`crate::widgets::elide_name`]).
fn title_galley(ui: &Ui, text: String, font: egui::FontId, color: Color32, max_width: f32) -> (Arc<Galley>, bool) {
    let shown = crate::widgets::elide_name(ui, &text, &font, max_width.max(8.0));
    let cut = shown != text;
    let mut job = LayoutJob::simple_singleline(shown, font, color);
    job.wrap = TextWrapping { max_width: max_width.max(8.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = ui.painter().layout_job(job);
    let cut = cut || g.elided;
    (g, cut)
}

/// A tab to draw: its title, whether it is current and has unsaved changes.
struct Tab {
    title: String,
    name: String,
    dirty: bool,
    active: bool,
    uid: u64,
}

/// Draw the tab strip in `look` and act on clicks (switch, close, scroll, the documents menu).
pub fn show(app: &mut SplinxApp, ui: &mut Ui, look: Look) {
    let t = Tokens::get(ui.ctx());
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), look.height(app.session.prefs.large_tabs)), Sense::hover());
    match look {
        Look::Full => {
            ui.painter().rect_filled(strip, 0.0, t.tab_strip);
            ui.painter().line_segment([strip.left_bottom(), strip.right_bottom()], Stroke::new(1.0, t.border));
        }
        Look::Quiet => {
            ui.painter().rect_filled(strip, 0.0, t.app_bar);
            ui.painter().line_segment([strip.left_bottom() - vec2(0.0, 0.5), strip.right_bottom() - vec2(0.0, 0.5)], Stroke::new(1.0, t.border));
        }
    }
    let bg = if look == Look::Full { t.tab_strip } else { t.app_bar };
    let active = app.session.active_index();
    let on_home = app.ui.home.is_some() || crate::deck::shown(app);
    let mut tabs: Vec<Tab> = app
        .session
        .documents()
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let title = match look {
                Look::Full => crate::chrome::tab_title(d, app.views.get(i).map(|v| v.zoom).unwrap_or(1.0), app.ui.view.outline),
                Look::Quiet => d.title(),
            };
            // On the Home screen no tab is the current one.
            Tab { title, name: d.title(), dirty: d.is_dirty(), active: Some(i) == active && !on_home, uid: d.uid }
        })
        .collect();
    // The open deck is the first tab.
    let deck = crate::deck::tab(app);
    if let Some((title, shown)) = &deck {
        tabs.insert(0, Tab { title: title.clone(), name: title.clone(), dirty: false, active: *shown && app.ui.home.is_none(), uid: DECK_TAB });
    }
    let font = theme::semibold(12.5);
    // The tabs' widths from their titles' natural widths (laid-out text is cached by egui).
    let widths: Vec<f32> = tabs
        .iter()
        .map(|tab| {
            let w = ui.painter().layout_no_wrap(tab.title.clone(), font.clone(), t.text).size().x;
            (w + look.padding()).clamp(look.min_width(), look.max_width())
        })
        .collect();
    let mut starts = Vec::with_capacity(widths.len());
    let mut x = look.lead();
    for w in &widths {
        starts.push(x);
        x += w + look.gap();
    }
    let content = x - look.gap() + look.lead();
    let overflow = content > strip.width();
    let view_rect =
        if overflow { Rect::from_min_max(strip.min, pos2((strip.right() - MENU_BUTTON).max(strip.left()), strip.bottom())) } else { strip };
    let view = view_rect.width();

    // Scroll with the wheel or trackpad while the pointer is over the strip.
    let mut offset = app.ui.tab_strip.offset;
    if overflow && ui.rect_contains_pointer(view_rect) {
        let step = ui.input(|i| wheel_step(i.smooth_scroll_delta));
        if step != 0.0 {
            offset += step;
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    // Bring the current tab into view when it changes (or a document opens or closes).
    let n = tabs.len();
    if let Some(i) = tabs.iter().position(|tab| tab.active) {
        let key = (tabs[i].uid, n);
        if app.ui.tab_strip.revealed != Some(key) {
            app.ui.tab_strip.revealed = Some(key);
            let (start, end) = (starts[i], starts[i] + widths[i]);
            offset = reveal(offset, start, end, view, if overflow { FADE } else { 0.0 });
        }
    }
    let offset = clamp(offset, content, view);
    app.ui.tab_strip.offset = offset;
    app.ui.tab_strip.content = content;
    app.ui.tab_strip.viewport = view;
    app.ui.tab_strip.left = view_rect.left();

    let mut activate = None;
    let mut close = None;
    let clip = view_rect.intersect(ui.clip_rect());
    let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(view_rect));
    tui.set_clip_rect(clip);
    let base = ui.id().with("doc-tabs");
    for (i, tab) in tabs.iter().enumerate() {
        let left = view_rect.left() + starts[i] - offset;
        let w = widths[i];
        if left + w < view_rect.left() || left > view_rect.right() {
            continue;
        }
        let (clicked, middle, closed) = match look {
            Look::Full => full_tab(&tui, base, tab, Rect::from_min_size(pos2(left, strip.top()), vec2(w, strip.height() - 1.0)), &t),
            Look::Quiet => quiet_tab(&tui, base, tab, Rect::from_min_size(pos2(left, strip.top() + 3.0), vec2(w, strip.height() - 6.0)), &t),
        };
        if closed || middle {
            close = Some(i);
        } else if clicked {
            activate = Some(i);
        }
    }

    // The fades and chevrons at an end with hidden tabs; a click scrolls by most of a page.
    let max = (content - view).max(0.0);
    let page = (view * 0.8).max(40.0);
    let mut scroll_to = None;
    if offset > 0.5 {
        let r = Rect::from_min_size(view_rect.min, vec2(FADE, view_rect.height() - 1.0));
        if edge(ui, base.with("tabs-left"), r, bg, true, &t) {
            scroll_to = Some(offset - page);
        }
    }
    if offset < max - 0.5 {
        let r = Rect::from_min_size(pos2(view_rect.right() - FADE, view_rect.top()), vec2(FADE, view_rect.height() - 1.0));
        if edge(ui, base.with("tabs-right"), r, bg, false, &t) {
            scroll_to = Some(offset + page);
        }
    }
    if let Some(o) = scroll_to {
        app.ui.tab_strip.offset = clamp(o, content, view);
    }

    if overflow {
        let r = Rect::from_min_max(pos2(view_rect.right(), strip.top()), pos2(strip.right(), strip.bottom() - 1.0));
        let (a, c) = documents_menu(ui, base, r, &tabs, &t);
        activate = activate.or(a);
        close = close.or(c);
    }
    // Tab 0 is the deck's when one is open: the documents' indices come after it.
    if deck.is_some() {
        if close == Some(0) {
            let _ = app.run("deck.close", serde_json::json!({}));
            return;
        }
        if activate == Some(0) {
            app.ui.home = None;
            app.decks.shown = true;
            return;
        }
        activate = activate.map(|i| i - 1);
        close = close.map(|i| i - 1);
    }
    crate::chrome::switch_tabs(app, activate, close);
}

/// The deck tab's id among the documents' uids.
const DECK_TAB: u64 = u64::MAX;

/// A full tab: × at the left like Illustrator, then the title. → (clicked, middle-clicked, closed)
fn full_tab(ui: &Ui, base: egui::Id, tab: &Tab, r: Rect, t: &Tokens) -> (bool, bool, bool) {
    let resp = ui.interact(r, base.with(("tab", tab.uid)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, tab.active, &tab.name));
    if tab.active {
        ui.painter().rect_filled(r, 0.0, t.panel);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, t.hover.gamma_multiply(0.4));
    }
    ui.painter().line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.5, t.border));
    let xr = Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(12.0, 12.0));
    let xresp = ui.interact(xr.expand(3.0), base.with(("tabx", tab.uid)), Sense::click());
    xresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Close {}", tab.name)));
    icons::paint(ui, "x", xr, if xresp.hovered() { t.text_strong } else { t.text });
    let color = if tab.active { t.text_strong } else { t.text_dim };
    let (galley, _) = title_galley(ui, tab.title.clone(), theme::semibold(12.5), color, r.width() - Look::Full.padding());
    ui.painter().galley(pos2(r.left() + 32.0, r.center().y - galley.size().y / 2.0), galley, t.text);
    let resp = resp.on_hover_text(&tab.title);
    (resp.clicked(), resp.middle_clicked(), xresp.clicked())
}

/// A quiet tab: the name, a dot while it has unsaved changes, × at the right while it is current
/// or hovered, the current one underlined. → (clicked, middle-clicked, closed)
fn quiet_tab(ui: &Ui, base: egui::Id, tab: &Tab, r: Rect, t: &Tokens) -> (bool, bool, bool) {
    let resp = ui.interact(r, base.with(("tab", tab.uid)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, tab.active, &tab.name));
    if resp.hovered() && !tab.active {
        ui.painter().rect_filled(r, t.cr(), t.hover);
    }
    if tab.active {
        let line = Rect::from_min_max(pos2(r.left() + 10.0, r.bottom() + 0.5), pos2(r.right() - 10.0, r.bottom() + 2.5));
        ui.painter().rect_filled(line, CornerRadius::same(1), t.accent);
    }
    let color = if tab.active { t.text_strong } else { t.text_dim };
    let (galley, truncated) = title_galley(ui, tab.title.clone(), theme::semibold(12.5), color, r.width() - Look::Quiet.padding());
    ui.painter().galley(pos2(r.left() + 12.0, r.center().y - galley.size().y / 2.0), galley, t.text);
    let xr = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(11.0, 11.0));
    let xresp = ui.interact(xr.expand(4.0), base.with(("tabx", tab.uid)), Sense::click());
    xresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Close {}", tab.name)));
    if tab.dirty && !(xresp.hovered() || resp.hovered()) {
        ui.painter().circle_filled(xr.center(), 3.0, t.text_dim);
    } else if tab.active || resp.hovered() || xresp.hovered() {
        if xresp.hovered() {
            ui.painter().rect_filled(xr.expand(4.0), CornerRadius::same(4), t.hover);
        }
        icons::paint(ui, "x", xr, if xresp.hovered() { t.text_strong } else { t.text_dim });
    }
    let resp = if truncated { resp.on_hover_text(&tab.title) } else { resp };
    (resp.clicked(), resp.middle_clicked(), xresp.clicked())
}

/// A fade from the strip's colour over the tabs at one end, with a chevron; → clicked.
fn edge(ui: &Ui, id: egui::Id, r: Rect, bg: Color32, left: bool, t: &Tokens) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    let label = if left { "Scroll tabs left" } else { "Scroll tabs right" };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let clear = bg.gamma_multiply(0.0);
    let (outer, inner) = if left { (r.left(), r.right()) } else { (r.right(), r.left()) };
    // Solid under the chevron, fading out towards the tabs.
    let solid = outer + (inner - outer) * 0.45;
    let mut mesh = egui::Mesh::default();
    let mut quad = |x0: f32, x1: f32, c0: Color32, c1: Color32| {
        let i = mesh.vertices.len() as u32;
        let (a, b) = (x0.min(x1), x0.max(x1));
        let (ca, cb) = if x0 <= x1 { (c0, c1) } else { (c1, c0) };
        for (p, c) in [(pos2(a, r.top()), ca), (pos2(b, r.top()), cb), (pos2(b, r.bottom()), cb), (pos2(a, r.bottom()), ca)] {
            mesh.colored_vertex(p, c);
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    quad(outer, solid, bg, bg);
    quad(solid, inner, bg, clear);
    ui.painter().add(mesh);
    let c: Pos2 = pos2(outer + (solid - outer) / 2.0 + if left { 2.0 } else { -2.0 }, r.center().y);
    if resp.hovered() {
        ui.painter().rect_filled(Rect::from_center_size(c, vec2(18.0, 22.0)), CornerRadius::same(4), t.hover);
    }
    icons::paint(
        ui,
        if left { "chevron-left" } else { "chevron-right" },
        Rect::from_center_size(c, vec2(12.0, 12.0)),
        if resp.hovered() { t.text_strong } else { t.text_dim },
    );
    resp.clicked()
}

/// The button listing every open document (current one marked, a dot for unsaved changes, × to
/// close) and the list itself. → (document to make current, document to close)
fn documents_menu(ui: &mut Ui, base: egui::Id, r: Rect, tabs: &[Tab], t: &Tokens) -> (Option<usize>, Option<usize>) {
    let resp = ui.interact(r, base.with("tabs-menu"), Sense::click());
    let label = format!("All open documents ({})", tabs.len());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
    ui.painter().line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, t.border));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || open {
        ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(24.0, 24.0)), CornerRadius::same(4), t.hover);
    }
    icons::paint(ui, "chevron-down", Rect::from_center_size(r.center(), vec2(13.0, 13.0)), if open { t.text_strong } else { t.text_dim });
    let resp = resp.on_hover_text(&label);
    let mut activate = None;
    let mut close = None;
    // Frames the list has shown since it opened: it scrolls to the current document over the first
    // few (the first one only measures the popup).
    let shown_key = base.with("tabs-menu-shown");
    let shown = if open { ui.data(|d| d.get_temp::<u8>(shown_key).unwrap_or(0)) } else { 0 };
    let popup = egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(240.0);
        egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
            for (i, tab) in tabs.iter().enumerate() {
                let (row, rresp) = ui.allocate_exact_size(vec2(280.0, 26.0), Sense::click());
                rresp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, tab.active, &tab.name));
                let xr = Rect::from_center_size(pos2(row.right() - 14.0, row.center().y), vec2(11.0, 11.0));
                let xresp = ui.interact(xr.expand(4.0), base.with(("tabs-menu-x", tab.uid)), Sense::click());
                xresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Close {}", tab.name)));
                let hot = rresp.hovered() || xresp.hovered();
                if tab.active {
                    ui.painter().rect_filled(row, t.cr(), t.accent.gamma_multiply(0.18));
                } else if hot {
                    ui.painter().rect_filled(row, t.cr(), t.hover);
                }
                if tab.active {
                    let bar = Rect::from_min_size(pos2(row.left() + 2.0, row.top() + 6.0), vec2(2.5, row.height() - 12.0));
                    ui.painter().rect_filled(bar, CornerRadius::same(1), t.accent);
                }
                let color = if tab.active { t.text_strong } else { t.text };
                let (galley, _) = title_galley(ui, tab.name.clone(), egui::FontId::proportional(12.5), color, row.width() - 44.0);
                ui.painter().galley(pos2(row.left() + 12.0, row.center().y - galley.size().y / 2.0), galley, color);
                if tab.dirty && !hot {
                    ui.painter().circle_filled(xr.center(), 3.0, t.text_dim);
                } else if hot || tab.active {
                    if xresp.hovered() {
                        ui.painter().rect_filled(xr.expand(4.0), CornerRadius::same(4), t.hover);
                    }
                    icons::paint(ui, "x", xr, if xresp.hovered() { t.text_strong } else { t.text_dim });
                }
                if xresp.clicked() {
                    close = Some(i);
                    // Closing a document with unsaved changes asks first, in a dialog.
                    if tab.dirty {
                        ui.close();
                    }
                } else if rresp.clicked() {
                    activate = Some(i);
                    ui.close();
                }
                // The list opens scrolled to the current document.
                if tab.active && shown < 3 {
                    rresp.scroll_to_me(Some(egui::Align::Center));
                }
            }
        });
    });
    let shown = if popup.is_some() { shown.saturating_add(1) } else { 0 };
    ui.data_mut(|d| d.insert_temp(shown_key, shown));
    (activate, close)
}
