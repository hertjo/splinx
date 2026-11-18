//! The right dock: the Inspector, one panel with Inspector | Layers | Libraries tabs (the
//! Inspector is the contextual Properties panel, id `properties`), plus the column of panel icons
//! whose panels pop out to the left (`window.iconColumn`; without it the panels open from the
//! Window menu and the command palette, next to the Inspector). The double arrow at the top of the
//! dock collapses the tabbed group to icons at the top of the icon column (`window.collapseDock`);
//! the arrow above the column then expands it again.

use egui::{CornerRadius, Rect, Sense, Stroke, Ui, vec2};
use serde_json::json;

use crate::state::{DockTab, ICON_PANEL_GROUPS, ICON_PANELS};
use crate::theme::{self, Tokens};
use crate::{SplinxApp, icons, panels, widgets};

const ICON_COL: f32 = 38.0;
/// Height of the strip along the top of a dock column that carries its double arrow.
const HEADER: f32 = 14.0;
/// The tabbed group's width until the dock has been laid out (its default size).
const DOCK_WIDTH: f32 = 300.0;
/// The dock's default width while it shows the Script tab.
const SCRIPT_WIDTH: f32 = 520.0;
/// Top of a popped-out panel.
const FLYOUT_TOP: f32 = 110.0;

/// Where the icon column's left edge was drawn last (egui temp memory, one frame old).
fn column_left_id() -> egui::Id {
    egui::Id::new("dock-icon-column-left")
}

/// Collapse the tabbed group to icons or expand it again (`window.collapseDock`). Expanding while
/// one of its panels is popped out shows that panel's tab instead.
pub fn set_collapsed(app: &mut SplinxApp, collapsed: bool) {
    app.ui.dock_collapsed = collapsed;
    app.ui.dock = true;
    if !collapsed && let Some(tab) = app.ui.open_panel.as_deref().and_then(DockTab::from_id) {
        app.ui.dock_tab = tab;
        app.ui.open_panel = None;
    }
}

/// The strip along the top of a dock column with its double arrow: » collapses the dock to icons,
/// « expands it. The whole strip is the click target (as on the toolbar). True when clicked.
fn collapse_header(ui: &mut Ui, collapsed: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (hdr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::click());
    ui.painter().rect_filled(hdr, 0.0, t.tab_strip);
    let arrow = Rect::from_min_size(hdr.right_top() + vec2(-16.0, 1.0), vec2(12.0, 12.0));
    if resp.hovered() {
        ui.painter().rect_filled(arrow, CornerRadius::same(2), t.hover);
    }
    let icon = if collapsed { "chevrons-left" } else { "chevrons-right" };
    icons::paint(ui, icon, arrow.shrink(1.0), if resp.hovered() { t.text_strong } else { t.text });
    resp.on_hover_text(if collapsed { tl!("Expand Panels") } else { tl!("Collapse to Icons") }).clicked()
}

/// Run `window.collapseDock` for a click on a double arrow.
fn toggle(app: &mut SplinxApp, collapsed: bool) {
    // It only fails on bad params, which this never sends; show it all the same.
    if let Err(e) = app.run("window.collapseDock", json!({ "collapsed": collapsed })) {
        app.ui.status = e;
    }
}

/// Icon cell size in the column.
const CELL: f32 = 30.0;

/// A group of the column as a bordered card of icon cells: a click pops a panel out (or puts it
/// away).
fn icon_card(app: &mut SplinxApp, ui: &mut Ui, items: &[(&str, &str, &str)]) {
    let t = Tokens::get(ui.ctx());
    if items.is_empty() {
        return;
    }
    let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), items.len() as f32 * CELL), Sense::hover());
    let card = Rect::from_min_size(egui::pos2(outer.center().x - CELL / 2.0, outer.top()), vec2(CELL, outer.height()));
    ui.painter().rect_filled(card, CornerRadius::same(6), t.panel_darker);
    for (n, (id, label, icon)) in items.iter().enumerate() {
        let cell = Rect::from_min_size(card.min + vec2(0.0, n as f32 * CELL), vec2(CELL, CELL));
        let open = app.ui.open_panel.as_deref() == Some(*id);
        let resp = ui.interact(cell, ui.id().with(("panel-icon", *id)), Sense::click());
        let well = cell.shrink(3.0);
        if open {
            ui.painter().rect_filled(well, CornerRadius::same(4), t.tool_active);
            ui.painter().rect_stroke(well, CornerRadius::same(4), Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_filled(well, CornerRadius::same(4), t.hover);
        }
        icons::paint(ui, icon, Rect::from_center_size(cell.center(), vec2(16.0, 16.0)), if open { t.text_strong } else { t.icon });
        if n > 0 {
            ui.painter().line_segment([cell.left_top() + vec2(4.0, 0.0), cell.right_top() - vec2(4.0, 0.0)], Stroke::new(1.0, t.divider));
        }
        if resp.on_hover_text(tl!(label)).clicked() {
            app.ui.open_panel = if open { None } else { Some(id.to_string()) };
        }
    }
    ui.painter().rect_stroke(card, CornerRadius::same(6), Stroke::new(1.0, t.divider), egui::StrokeKind::Inside);
}

/// Height of the Inspector's tab strip.
const TABS: f32 = 40.0;
/// The room the panel menu (≡) takes at the right of the tab strip.
const MENU_ROOM: f32 = 36.0;

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    // Collapsed, the tabbed group needs the column for its icons.
    let column_shown = app.ui.icon_column || app.ui.dock_collapsed;
    // Main tabbed group, unless it is collapsed to icons.
    if !app.ui.dock_collapsed {
        // The Script tab keeps a width of its own: code wants more room than the other panels.
        let script = matches!(app.ui.dock_tab, DockTab::Script | DockTab::Narration);
        let dock = egui::Panel::right(if script { "dock-script" } else { "dock" })
            .resizable(true)
            .default_size(if script { SCRIPT_WIDTH } else { DOCK_WIDTH })
            .size_range(if script { 300.0..=1100.0 } else { 230.0..=520.0 })
            .frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)))
            .show(ui, |ui| {
                // The double arrow that collapses the group to the column's icons.
                if column_shown && collapse_header(ui, false) {
                    toggle(app, true);
                }
                // Tab strip: the names, the current one underlined; no boxes.
                let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), TABS), Sense::hover());
                ui.painter().line_segment([strip.left_bottom() - vec2(0.0, 0.5), strip.right_bottom() - vec2(0.0, 0.5)], Stroke::new(1.0, t.divider));
                let mut x = strip.left() + 8.0;
                // The names keep clear of the panel menu at the right: in a narrow dock the gaps
                // close up first, then the type gets smaller.
                let room = strip.width() - 8.0 - MENU_ROOM;
                let layout = |size: f32| -> Vec<std::sync::Arc<egui::Galley>> {
                    DockTab::ALL
                        .iter()
                        .map(|tab| ui.painter().layout_no_wrap(tl!(tab.info().1).to_string(), theme::semibold(size), egui::Color32::PLACEHOLDER))
                        .collect()
                };
                let mut galleys = layout(12.5);
                let n = galleys.len() as f32;
                let names = |g: &[std::sync::Arc<egui::Galley>]| g.iter().map(|g| g.size().x).sum::<f32>();
                let mut pad = 20.0;
                if names(&galleys) + pad * n > room {
                    pad = ((room - names(&galleys)) / n).clamp(8.0, 20.0);
                    if names(&galleys) + pad * n > room {
                        galleys = layout((12.5 * (room - pad * n) / names(&galleys)).floor().max(10.0));
                    }
                }
                for (tab, galley) in DockTab::ALL.into_iter().zip(galleys) {
                    let (_, label, _) = tab.info();
                    let active = app.ui.dock_tab == tab;
                    let r = egui::Rect::from_min_size(egui::pos2(x, strip.top()), vec2(galley.size().x + pad, strip.height()));
                    let resp = ui.interact(r, ui.id().with(("docktab", label)), Sense::click());
                    let color = if active {
                        t.text_strong
                    } else if resp.hovered() {
                        t.text
                    } else {
                        t.text_dim
                    };
                    ui.painter().galley(egui::pos2(r.left() + pad / 2.0, r.center().y - galley.size().y / 2.0), galley, color);
                    if active {
                        let line = egui::Rect::from_min_max(
                            egui::pos2(r.left() + pad / 2.0, strip.bottom() - 2.0),
                            egui::pos2(r.right() - pad / 2.0, strip.bottom()),
                        );
                        ui.painter().rect_filled(line, CornerRadius::same(1), t.accent);
                    }
                    if resp.clicked() {
                        app.ui.dock_tab = tab;
                    }
                    x = r.right();
                }
                let menu_id = app.ui.dock_tab.info().0;
                panels::panel_menu(app, ui, menu_id, egui::Rect::from_center_size(strip.right_center() - vec2(18.0, 0.0), vec2(16.0, 16.0)));
                if app.ui.dock_tab == DockTab::Script {
                    // The editor runs edge to edge.
                    crate::script::show(app, ui);
                    return;
                }
                if app.ui.dock_tab == DockTab::Narration {
                    crate::narration::panel::show(app, ui);
                    return;
                }
                egui::Frame::NONE.inner_margin(egui::Margin { left: 16, right: 14, top: 14, bottom: 10 }).show(ui, |ui| match app.ui.dock_tab {
                    DockTab::Properties => {
                        egui::ScrollArea::vertical().id_salt("props").auto_shrink([false, false]).show(ui, |ui| panels::properties::show(app, ui));
                    }
                    DockTab::Layers => panels::layers::show(app, ui),
                    DockTab::Libraries => panels::libraries(app, ui),
                    DockTab::Script => crate::script::show(app, ui),
                    DockTab::Narration => crate::narration::panel::show(app, ui),
                });
            });
        if !column_shown {
            // The panels that pop out keep left of the Inspector.
            let left = dock.response.rect.left();
            ui.ctx().data_mut(|d| d.insert_temp(column_left_id(), left));
            return;
        }
    }
    // Collapsed icon-panel strip, left of the expanded panel group (like Illustrator's dock). A
    // collapsed group's panels head it, under the « that expands them again.
    let collapsed = app.ui.dock_collapsed;
    let column = egui::Panel::right("icon_column")
        .resizable(false)
        .exact_size(ICON_COL)
        .frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            if collapsed && collapse_header(ui, true) {
                toggle(app, false);
            }
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(4, 6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                // The icons scroll in a window too short for them.
                widgets::strip_scroll(ui, "icon_column", |ui| {
                    if collapsed {
                        let tabs: Vec<_> = DockTab::ALL.iter().map(|tab| tab.info()).collect();
                        icon_card(app, ui, &tabs);
                        ui.add_space(8.0);
                    }
                    for (gi, group) in ICON_PANEL_GROUPS.iter().enumerate() {
                        if gi > 0 {
                            ui.add_space(8.0);
                        }
                        let items: Vec<_> = group.iter().filter_map(|id| ICON_PANELS.iter().find(|p| p.0 == *id).map(|p| (p.0, p.1, p.2))).collect();
                        icon_card(app, ui, &items);
                    }
                });
            });
        });
    let left = column.response.rect.left();
    ui.ctx().data_mut(|d| d.insert_temp(column_left_id(), left));
}

/// A panel popped out next to the icon column: an icon panel, or one of the tabbed group's panels
/// while the dock is collapsed.
pub fn floating_panel(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(id) = app.ui.open_panel.clone() else { return };
    let tab = DockTab::from_id(&id);
    let label = match tab {
        Some(tab) if app.ui.dock_collapsed => tab.info().1,
        // Expanded, the group shows its panels in the dock itself.
        Some(_) => return,
        None => match ICON_PANELS.iter().find(|p| p.0 == id) {
            Some((_, label, _)) => *label,
            None => return,
        },
    };
    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    // Pinned by its right edge, 6 points left of the icon column wherever the dock's width (or its
    // collapsed state) put it: content wider than the flyout grows it towards the canvas rather
    // than over the panel icons. Without a dock on screen it keeps to the window's right edge.
    let column = if app.ui.dock && app.ui.screen_mode < 3 {
        ctx.data(|d| d.get_temp::<f32>(column_left_id())).filter(|x| x.is_finite() && *x > screen.left() && *x <= screen.right()).unwrap_or_else(
            || {
                let column = if app.ui.icon_column || app.ui.dock_collapsed { ICON_COL } else { 0.0 };
                screen.right() - column - if app.ui.dock_collapsed { 0.0 } else { DOCK_WIDTH }
            },
        )
    } else {
        screen.right()
    };
    let right = column - 6.0;
    // The tabbed group's panels fill their height (Layers) or scroll (Properties): give them one
    // that keeps the flyout on screen.
    // The tabbed group's panels keep the width the dock gives them; icon panels are 256 points.
    let width = match tab {
        Some(DockTab::Script | DockTab::Narration) => SCRIPT_WIDTH,
        Some(_) => DOCK_WIDTH,
        None => 256.0,
    };
    let tall = (screen.height() - FLYOUT_TOP - 26.0 - 20.0 - 40.0).clamp(160.0, 560.0);
    let mut open = true;
    // User Interface › Auto-Collapse Iconic Panels: a click on the canvas puts the panel away.
    if app.session.prefs.auto_collapse_icon_panels
        && let Some(at) = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten())
        && crate::split::area(app).is_some_and(|r| r.contains(at))
        && ctx.layer_id_at(at).is_none_or(|l| l.order == egui::Order::Background)
    {
        open = false;
    }
    // Esc puts it away, as it closes menus and popovers: unless a field has the keyboard, a menu of
    // the panel is open (Esc closes that first) or a tool is mid-gesture (Esc is the tool's).
    if ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && !ctx.egui_wants_keyboard_input()
        && !egui::Popup::is_any_open(ctx)
        && !app.session.tool_busy()
    {
        open = false;
    }
    let area = egui::Area::new(egui::Id::new("icon-panel")).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_TOP);
    area.fixed_pos(egui::pos2(right, FLYOUT_TOP)).show(ctx, |ui| {
        egui::Frame::popup(ui.style())
            .fill(t.panel)
            .stroke(Stroke::new(1.0, t.divider))
            .corner_radius(t.cr())
            .inner_margin(egui::Margin::ZERO)
            .shadow(egui::epaint::Shadow {
                offset: [0, 6],
                blur: 22,
                spread: 0,
                color: egui::Color32::from_black_alpha(if t.dark { 100 } else { 36 }),
            })
            .show(ui, |ui| {
                ui.set_width(width);
                // Title row: the panel's name, its menu and the » that puts it away.
                let (strip, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
                ui.painter()
                    .line_segment([strip.left_bottom() + vec2(12.0, -0.5), strip.right_bottom() - vec2(12.0, 0.5)], Stroke::new(1.0, t.divider));
                ui.painter().text(strip.left_center() + vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, tl!(label), theme::semibold(12.5), t.text_strong);
                let close = egui::Rect::from_center_size(strip.right_center() - vec2(16.0, 0.0), vec2(14.0, 14.0));
                let cr = ui.interact(close.expand(4.0), ui.id().with("close-panel"), Sense::click());
                if cr.hovered() {
                    ui.painter().rect_filled(close.expand(4.0), CornerRadius::same(5), t.hover);
                }
                icons::paint(ui, "chevrons-right", close, if cr.hovered() { t.text } else { t.text_dim });
                if cr.on_hover_text(tl!("Close")).clicked() {
                    open = false;
                }
                let menu_r = egui::Rect::from_center_size(strip.right_center() - vec2(40.0, 0.0), vec2(16.0, 16.0));
                panels::panel_menu(app, ui, &id, menu_r);
                egui::Frame::NONE.inner_margin(egui::Margin { left: 14, right: 12, top: 12, bottom: 12 }).show(ui, |ui| {
                    ui.set_width(width - 26.0);
                    match tab {
                        Some(DockTab::Properties) => {
                            // At least `tall` when the sections are taller: the flyout's area keeps the
                            // size its content needs, and egui sizes a new area at most 400 points high,
                            // so a scroll area that only took the room it was given never grew past it.
                            egui::ScrollArea::vertical()
                                .id_salt("props-flyout")
                                .max_height(tall)
                                .min_scrolled_height(tall)
                                .auto_shrink([false, true])
                                .show(ui, |ui| panels::properties::show(app, ui));
                        }
                        Some(DockTab::Layers) => {
                            ui.set_max_height(tall);
                            panels::layers::show(app, ui);
                        }
                        Some(DockTab::Libraries) => panels::libraries(app, ui),
                        Some(DockTab::Script) => {
                            let (rect, _) = ui.allocate_exact_size(vec2(width - 26.0, tall), Sense::hover());
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| crate::script::show(app, ui));
                        }
                        Some(DockTab::Narration) => {
                            let (rect, _) = ui.allocate_exact_size(vec2(width - 26.0, tall), Sense::hover());
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| crate::narration::panel::show(app, ui));
                        }
                        None => {
                            // A tall panel (3D and Materials) scrolls within the window rather than running
                            // past its bottom edge; a short one keeps its own height.
                            let room = (screen.height() - FLYOUT_TOP - 34.0 - 24.0 - 16.0).max(160.0);
                            egui::ScrollArea::vertical()
                                .id_salt(("icon-flyout", id.as_str()))
                                .max_height(room)
                                .min_scrolled_height(room)
                                .auto_shrink([false, true])
                                .show(ui, |ui| panels::show_icon_panel(app, ui, &id));
                        }
                    }
                });
            });
    });
    if !open {
        app.ui.open_panel = None;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use super::*;
    use crate::toolbar::tests::{wheel, widget_rects};

    /// An app in the Classic workspace (the panel icons beside the dock).
    fn classic() -> SplinxApp {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("window.workspace", json!({"name": "Classic"})).unwrap();
        app
    }

    /// At the dock's narrowest, every tab name shows whole and clear of the panel menu (≡).
    #[test]
    fn the_tab_names_keep_clear_of_the_panel_menu() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 700.0));
        let mut shapes = vec![];
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                show(&mut app, ui);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let mut texts = vec![];
        fn walk(s: &egui::Shape, v: &mut Vec<(String, egui::Rect)>) {
            match s {
                egui::Shape::Text(t) => v.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        for tab in DockTab::ALL {
            let label = tab.info().1;
            let r = texts.iter().find(|t| t.0 == label).map(|t| t.1).unwrap_or_else(|| panic!("{label} is drawn: {texts:?}"));
            assert!(r.right() <= screen.right() - MENU_ROOM + 1.0, "{label} runs under the menu: {r:?}");
        }
    }

    #[test]
    fn every_flyout_stays_left_of_the_icon_column() {
        let mut app = classic();
        app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 40})).unwrap()["id"].clone();
        app.run("select.set", json!({ "ids": [id] })).unwrap();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1200.0));
        // Where the icon column begins: the flyout must stay left of it.
        let column = screen.right() - ICON_COL - 300.0;
        let mut too_wide = vec![];
        for (panel, _, _) in crate::state::ICON_PANELS {
            app.ui.open_panel = Some(panel.to_string());
            // Two frames: the first lays the panel out, the second places the settled area.
            for _ in 0..2 {
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                ctx.run_ui(input, |ui| floating_panel(&mut app, ui.ctx())).textures_delta.clear();
            }
            let rect = ctx.memory(|m| m.area_rect(egui::Id::new("icon-panel"))).unwrap();
            if rect.right() > column {
                too_wide.push(format!("{panel}: {:.0} past the column", rect.right() - column));
            }
        }
        assert!(too_wide.is_empty(), "flyouts reaching over the icon column: {too_wide:?}");
    }

    #[test]
    fn the_icon_column_scrolls_in_a_short_window() {
        let mut app = classic();
        app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let mut frame = |time: f64, events| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 400.0));
            let input = egui::RawInput { time: Some(time), events, screen_rect: Some(screen), ..Default::default() };
            ctx.run_ui(input, |ui| show(&mut app, ui)).textures_delta.clear();
            widget_rects(&ctx, vec2(30.0, 30.0))
        };
        let icons = frame(0.0, vec![]);
        assert!(icons.last().unwrap().bottom() > 400.0, "the last panel icon starts below the window");
        frame(0.1, wheel(icons[0].center(), 2000.0));
        let mut icons = vec![];
        for k in 2..40 {
            icons = frame(f64::from(k) * 0.1, vec![]);
        }
        assert!(icons.last().unwrap().bottom() <= 400.0, "scrolled into view: {:?}", icons.last());
    }

    const SCREEN: egui::Vec2 = vec2(1600.0, 1000.0);

    /// A frame of the dock and its flyout on a 1600 × 1000 window.
    struct Harness {
        app: SplinxApp,
        ctx: egui::Context,
        time: f64,
    }

    impl Harness {
        fn new() -> Self {
            Self::with(classic())
        }

        /// The harness around `app` (in any workspace).
        fn with(mut app: SplinxApp) -> Self {
            app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
            app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 40})).unwrap();
            let ctx = egui::Context::default();
            theme::install_fonts(&ctx);
            let mut h = Self { app, ctx, time: 0.0 };
            h.settle();
            h
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.05;
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN);
            let input = egui::RawInput { time: Some(self.time), events, screen_rect: Some(screen), ..Default::default() };
            let app = &mut self.app;
            self.ctx
                .run_ui(input, |ui| {
                    show(app, ui);
                    floating_panel(app, ui.ctx());
                })
                .textures_delta
                .clear();
        }

        fn settle(&mut self) {
            for _ in 0..3 {
                self.frame(vec![]);
            }
        }

        fn click(&mut self, at: egui::Pos2) {
            let button =
                |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![egui::Event::PointerMoved(at), button(true)]);
            self.frame(vec![button(false)]);
            self.settle();
        }

        /// The icon column's left edge as last drawn.
        fn column_left(&self) -> f32 {
            self.ctx.data(|d| d.get_temp::<f32>(column_left_id())).unwrap()
        }

        /// The panel icons of the column, top to bottom.
        fn icons(&self) -> Vec<Rect> {
            widget_rects(&self.ctx, vec2(30.0, 30.0))
        }

        /// The double arrow at the top right of the window (the dock's, or the collapsed column's).
        fn arrow(&self) -> egui::Pos2 {
            egui::pos2(SCREEN.x - 10.0, HEADER / 2.0)
        }
    }

    fn icon_panel_count() -> usize {
        ICON_PANEL_GROUPS.iter().map(|g| g.len()).sum()
    }

    #[test]
    fn escape_closes_the_align_flyout() {
        let mut h = Harness::new();
        h.app.ui.open_panel = Some("align".into());
        h.settle();
        assert!(h.ctx.memory(|m| m.area_rect(egui::Id::new("icon-panel"))).is_some(), "the Align flyout shows");
        let esc = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        h.frame(vec![esc]);
        assert_eq!(h.app.ui.open_panel, None, "Esc closed it");
    }

    #[test]
    fn the_double_arrow_collapses_the_dock_to_icons_and_back() {
        let mut h = Harness::new();
        assert!(!h.app.ui.dock_collapsed);
        // Expanded, the group (at least its 230-point minimum) is right of the column.
        let expanded = |left: f32| left <= SCREEN.x - ICON_COL - 230.0;
        assert!(expanded(h.column_left()), "expanded: the group is right of the column: {}", h.column_left());
        assert_eq!(h.icons().len(), icon_panel_count());
        h.click(h.arrow());
        assert!(h.app.ui.dock_collapsed, "the » collapses the dock");
        assert!(h.column_left() > SCREEN.x - ICON_COL - 2.0, "collapsed: only the icon column is left: {}", h.column_left());
        let icons = h.icons();
        assert_eq!(icons.len(), icon_panel_count() + 5, "Inspector, Layers, Libraries, Script and Narration became icons");
        assert!(icons[0].top() > HEADER, "the icons sit under the « strip");
        h.click(h.arrow());
        assert!(!h.app.ui.dock_collapsed, "the « expands the dock again");
        assert!(expanded(h.column_left()), "the group is back: {}", h.column_left());
        assert_eq!(h.icons().len(), icon_panel_count());
    }

    #[test]
    fn a_collapsed_panel_pops_out_left_of_the_column() {
        let mut h = Harness::new();
        h.app.run("window.collapseDock", json!({"collapsed": true})).unwrap();
        h.settle();
        // Properties, Layers, Libraries head the column.
        let layers = h.icons()[1];
        h.click(layers.center());
        assert_eq!(h.app.ui.open_panel.as_deref(), Some("layers"));
        h.settle();
        let rect = h.ctx.memory(|m| m.area_rect(egui::Id::new("icon-panel"))).unwrap();
        let column = h.column_left();
        assert!(rect.right() <= column, "the flyout {rect:?} stays left of the column at {column}");
        assert!(rect.left() >= 0.0 && rect.bottom() <= SCREEN.y, "the flyout {rect:?} is on screen");
        assert!(rect.height() > 200.0, "Layers gets room for its list: {rect:?}");
        // Its » puts it away.
        h.click(egui::pos2(rect.right() - 13.0, rect.top() + 13.0));
        assert_eq!(h.app.ui.open_panel, None, "the flyout's » closes it");
        // Expanding with a panel popped out shows its tab.
        h.click(layers.center());
        assert_eq!(h.app.ui.open_panel.as_deref(), Some("layers"));
        h.click(h.arrow());
        assert!(!h.app.ui.dock_collapsed);
        assert_eq!((h.app.ui.open_panel.as_deref(), h.app.ui.dock_tab), (None, DockTab::Layers));
        // Properties pops out as wide as the dock and shows its sections, not a sliver, also as
        // the first flyout of a session (a fresh harness: the flyouts share one area, which
        // would otherwise keep the size the Layers flyout gave it).
        let mut h = Harness::new();
        h.app.run("window.collapseDock", json!({"collapsed": true})).unwrap();
        h.app.run("window.panel", json!({"panel": "properties"})).unwrap();
        h.settle();
        let rect = h.ctx.memory(|m| m.area_rect(egui::Id::new("icon-panel"))).unwrap();
        assert!(rect.width() >= DOCK_WIDTH && rect.right() <= h.column_left(), "Properties flyout {rect:?}");
        // Taller than the 400 points egui sizes a new area at: its sections (Align, Quick
        // Actions) aren't cut off below Appearance.
        assert!(rect.height() > 450.0 && rect.bottom() <= SCREEN.y, "Properties flyout {rect:?}");
    }

    #[test]
    fn the_collapse_command_sets_or_toggles_the_dock() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        assert_eq!(app.run("window.collapseDock", json!({})).unwrap(), json!(true));
        assert!(app.ui.dock_collapsed && crate::menus::checked(&app, "window.collapseDock", &json!({})) == Some(true));
        assert_eq!(app.run("window.collapseDock", json!({"collapsed": true})).unwrap(), json!(true));
        assert!(app.run("window.collapseDock", json!({"collapsed": "yes"})).is_err());
        // Window › Layers pops Layers out of its icon while collapsed.
        app.run("window.panel", json!({"panel": "layers"})).unwrap();
        assert_eq!(app.ui.open_panel.as_deref(), Some("layers"));
        assert_eq!(crate::menus::checked(&app, "window.panel", &json!({"panel": "layers"})), Some(true));
        assert_eq!(app.run("window.collapseDock", json!({})).unwrap(), json!(false));
        assert_eq!((app.ui.open_panel.as_deref(), app.ui.dock_tab), (None, DockTab::Layers));
        app.run("window.panel", json!({"panel": "properties"})).unwrap();
        assert_eq!((app.ui.open_panel.as_deref(), app.ui.dock_tab), (None, DockTab::Properties));
        // Saved with the preferences and with a user workspace; the built-in ones expand it.
        app.run("window.collapseDock", json!({"collapsed": true})).unwrap();
        let saved: crate::UiState = serde_json::from_slice(&serde_json::to_vec(&app.ui).unwrap()).unwrap();
        assert!(saved.sanitized().dock_collapsed);
        app.run("window.workspace.new", json!({"name": "Icons"})).unwrap();
        app.run("window.workspace", json!({"name": "Essentials"})).unwrap();
        assert!(!app.ui.dock_collapsed, "Essentials shows the panels");
        app.run("window.workspace", json!({"name": "Icons"})).unwrap();
        assert!(app.ui.dock_collapsed, "the user workspace keeps them collapsed");
    }

    #[test]
    fn auto_collapse_iconic_panels_puts_a_panel_away_on_a_canvas_click() {
        for on in [false, true] {
            let mut h = Harness::new();
            h.app.run("prefs.set", json!({"key": "autoCollapseIconPanels", "value": on})).unwrap();
            let id = ICON_PANELS[0].0.to_string();
            h.app.ui.open_panel = Some(id.clone());
            h.settle();
            // The canvas is the window's left part here (the harness draws only the dock).
            h.app.canvas_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(150.0, SCREEN.y)));
            h.click(egui::pos2(60.0, 300.0));
            assert_eq!(h.app.ui.open_panel.is_none(), on, "auto-collapse {on}");
        }
    }
}
