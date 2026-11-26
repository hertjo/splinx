//! Window chrome: application bar (menus), Control bar, document tabs, status bar.

use std::borrow::Cow;

use egui::{CornerRadius, Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::json;
use splinx_doc::NodeKind;

use crate::panels::stroke as stroke_panel;
use crate::state::{ZOOM_STOPS, zoom_label};
use crate::theme::{self, Tokens};
use crate::widgets;
use crate::{SplinxApp, icons, menus, titlebar};

/// Height of the top bar.
pub const APP_BAR: f32 = 40.0;

/// The top bar: the brand mark (Home), the menus (a row of titles, one menu button with
/// [`crate::state::UiState::compact_menu`], or nothing with a native menu bar) and the document's
/// name at the left; the command palette's search field in the middle; the workspace switcher and
/// the theme toggle at the right. With [`SplinxApp::custom_titlebar`] it is also the window's
/// title bar ([`titlebar`]): the caption buttons take the right end and the rest of the bar drags
/// the window. With [`SplinxApp::integrated_titlebar`] (macOS) it starts after the traffic lights.
pub fn app_bar(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let custom = app.custom_titlebar;
    let left = if app.integrated_titlebar { 80 } else { 10 };
    let frame = egui::Frame::NONE.fill(t.app_bar).inner_margin(egui::Margin { left, right: if custom { 0 } else { 12 }, top: 0, bottom: 0 });
    let bar = egui::Panel::top("app_bar").exact_size(APP_BAR).frame(frame).show(ui, |ui| {
        let full = ui.max_rect();
        ui.painter()
            .line_segment([full.left_bottom() - vec2(f32::from(left), 0.5), full.right_bottom() + vec2(20.0, -0.5)], Stroke::new(1.0, t.border));
        if custom {
            titlebar::drag_area(ui, full);
        }
        let right_edge = if custom { full.right() - titlebar::WIDTH - 8.0 } else { full.right() };
        let left_end = ui
            .horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // The brand mark is the Home button.
                let on_home = app.ui.home.is_some() || (app.session.active().is_none() && app.session.prefs.show_home_screen);
                let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                if on_home || resp.hovered() {
                    ui.painter().rect_filled(r, t.cr(), if on_home { t.tool_active } else { t.hover });
                }
                crate::brand::paint_mark(ui, r.shrink(3.0));
                if resp.on_hover_text(tl!("Home")).clicked() {
                    app.run("app.home", json!({})).ok();
                }
                // The menu bar fills the row; the name goes after its titles.
                let mut end = ui.cursor().min.x;
                if !app.native_menu {
                    if app.ui.compact_menu {
                        menus::compact_menu(app, ui);
                        end = ui.cursor().min.x;
                    } else {
                        ui.add_space(2.0);
                        end = menus::menu_bar(app, ui);
                    }
                }
                // The document's name (dim when Home covers it), with a dot while it has unsaved changes.
                if let Some(d) = app.session.active() {
                    let (name, dirty) = (d.title(), d.is_dirty());
                    let color = if app.ui.home.is_some() { t.text_dim } else { t.text_strong };
                    let mut job = egui::text::LayoutJob::simple_singleline(name, theme::semibold(13.0), color);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(((full.width() - 620.0) / 2.0).clamp(80.0, 280.0));
                    let galley = ui.fonts_mut(|f| f.layout_job(job));
                    let x = end + 8.0;
                    let r = egui::Rect::from_min_size(egui::pos2(x, full.center().y - galley.size().y / 2.0), galley.size());
                    ui.painter().with_clip_rect(full).galley(r.min, galley, color);
                    end = r.right();
                    if dirty {
                        ui.painter().circle_filled(egui::pos2(end + 9.0, full.center().y), 3.0, t.text_dim);
                        end += 14.0;
                    }
                }
                end
            })
            .inner;
        // Right: theme toggle and workspace switcher.
        let right = egui::Rect::from_min_max(egui::pos2(left_end + 8.0, full.top()), egui::pos2(right_edge, full.bottom()));
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let rui = &mut rui;
        rui.spacing_mut().item_spacing.x = 4.0;
        theme_toggle(app, rui);
        let ws_name = if crate::workspaces::is_builtin(&app.ui.workspace) { tl!(&app.ui.workspace).to_string() } else { app.ui.workspace.clone() };
        let ws = rui.painter().layout_no_wrap(ws_name, egui::FontId::proportional(12.5), t.text);
        let ws_w = (ws.size().x + 34.0).clamp(72.0, 180.0).min((right.width() - 40.0).max(40.0));
        let (wr, wresp) = rui.allocate_exact_size(vec2(ws_w, 28.0), Sense::click());
        if wresp.hovered() || egui::Popup::is_id_open(rui.ctx(), egui::Popup::default_response_id(&wresp)) {
            rui.painter().rect_filled(wr, t.cr(), t.hover);
        }
        rui.painter().with_clip_rect(wr.shrink2(vec2(4.0, 0.0))).galley(wr.left_center() + vec2(10.0, -ws.size().y / 2.0), ws, t.text);
        icons::paint(rui, "chevron-down", egui::Rect::from_center_size(wr.right_center() - vec2(13.0, 0.0), vec2(12.0, 12.0)), t.text_dim);
        let wresp = wresp.on_hover_text(tl!("Switch workspace"));
        egui::Popup::menu(&wresp).show(|ui| crate::workspaces::popup(app, ui));
        let right_start = rui.min_rect().left();
        // Middle: the command palette's search field, centred in the window while it fits between
        // the two sides, else in the room left between them, else an icon.
        let room = egui::Rect::from_min_max(egui::pos2(left_end + 16.0, full.top()), egui::pos2(right_start - 16.0, full.bottom()));
        let want = 360.0_f32.min(room.width());
        let open_palette = if want >= 150.0 {
            let cx = full.center().x.clamp(room.left() + want / 2.0, room.right() - want / 2.0);
            let r = egui::Rect::from_center_size(egui::pos2(cx, full.center().y), vec2(want, 28.0));
            let resp = ui.interact(r, ui.id().with("search-field"), Sense::click());
            ui.painter().rect_filled(r, t.cr(), if resp.hovered() { t.input } else { t.panel });
            ui.painter().rect_stroke(r, t.cr(), Stroke::new(1.0, if resp.hovered() { t.input_border } else { t.divider }), StrokeKind::Inside);
            icons::paint(ui, "search", egui::Rect::from_center_size(r.left_center() + vec2(16.0, 0.0), vec2(14.0, 14.0)), t.text_dim);
            let shortcut = menus::item_shortcut("help.commandPalette", &serde_json::Value::Null).map(menus::pretty_shortcut).unwrap_or_default();
            let sc = ui.painter().layout_no_wrap(shortcut, egui::FontId::proportional(11.5), t.text_disabled);
            let sc_w = sc.size().x;
            let text_right = if sc_w > 0.0 && want >= 260.0 {
                let chip = egui::Rect::from_center_size(r.right_center() - vec2(12.0 + sc_w / 2.0, 0.0), vec2(sc_w + 10.0, 18.0));
                ui.painter().rect_filled(chip, CornerRadius::same(4), t.panel_darker);
                ui.painter().galley(chip.center() - sc.size() / 2.0, sc, t.text_disabled);
                chip.left() - 8.0
            } else {
                r.right() - 10.0
            };
            let hint =
                ui.painter().layout_no_wrap(tl!("Search commands, tools and panels…").to_string(), egui::FontId::proportional(12.5), t.text_dim);
            let clip = egui::Rect::from_min_max(r.min, egui::pos2(text_right, r.bottom()));
            ui.painter().with_clip_rect(clip).galley(egui::pos2(r.left() + 30.0, r.center().y - hint.size().y / 2.0), hint, t.text_dim);
            resp.on_hover_text(tl!("Search commands and tools")).clicked()
        } else {
            let r = egui::Rect::from_center_size(egui::pos2(room.right() - 14.0, full.center().y), vec2(28.0, 28.0));
            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(r));
            widgets::icon_button(&mut cui, "search", tl!("Search commands and tools"), false, 28.0).clicked()
        };
        if open_palette {
            app.ui.palette_open = true;
            app.ui.palette_query.clear();
        }
    });
    if custom {
        titlebar::caption_buttons(app, ui, bar.response.rect);
    }
}

/// The theme toggle: shows the theme preference (System, Light or Dark) and moves to the next.
fn theme_toggle(app: &mut SplinxApp, ui: &mut Ui) {
    use crate::theme::Brightness;
    let cur = app.ui.brightness;
    let (icon, next) = match cur {
        Brightness::System => ("monitor", Brightness::Light),
        Brightness::Light => ("sun", Brightness::Dark),
        Brightness::Dark => ("sx-moon", Brightness::System),
    };
    let tip = crate::i18n::fmt(tl!("Theme: {theme}"), &[("theme", tl!(cur.label()))]);
    let resp = widgets::icon_button(ui, icon, "", false, 28.0).on_hover_text(tip);
    if resp.clicked()
        && let Err(e) = app.run("window.brightness", json!({ "brightness": next.id() }))
    {
        app.status(e);
    }
}

/// The Control bar (Window → Interface → Control), context-sensitive like Illustrator's.
pub fn control_bar(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::top("control_bar")
        .exact_size(34.0)
        .frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin::symmetric(10, 0)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                // Gripper
                let (g, _) = ui.allocate_exact_size(vec2(6.0, 20.0), Sense::hover());
                for i in 0..5 {
                    ui.painter().circle_filled(g.center_top() + vec2(0.0, 2.0 + i as f32 * 4.0), 0.9, t.text_disabled);
                }
                let Some(st) = app.session.active() else {
                    ui.label(egui::RichText::new(tl!("No Document")).color(t.text_dim));
                    return;
                };
                let sel = st.selection.objects.clone();
                let units = app.session.general_unit();
                let first = sel.first().and_then(|id| st.doc.node(*id)).cloned();
                let anchor_mode = !st.selection.anchors.is_empty();
                let label = match &first {
                    Some(_) if sel.len() == 1 && anchor_mode => tl!("Anchor Point"),
                    Some(splinx_doc::Node { kind: NodeKind::Image(im), .. }) if sel.len() == 1 => {
                        if im.link.is_some() {
                            tl!("Linked File")
                        } else {
                            tl!("Embedded")
                        }
                    }
                    _ => tl!(crate::panels::appearance::object_label(app)),
                };
                ui.label(egui::RichText::new(label).font(theme::semibold(12.0)).color(t.text));
                if anchor_mode && widgets::icon_button(ui, "sx-pen-delete", "Remove Anchor Points", false, 24.0).clicked() {
                    crate::menus::invoke(app, "path.removeAnchors", json!({}));
                }
                ui.add_space(6.0);
                crate::place::control_bar_details(app, ui);
                crate::toolbar::control_bar_options(app, ui);
                crate::dialogs::envelope::control_bar(app, ui);
                let shown_stroke = crate::panels::current_stroke(app);
                let mixed = crate::panels::stroke_mixed(app, ui.ctx());
                let weight = stroke_panel::shown_weight(app, shown_stroke.as_ref(), &mixed);
                let opacity = if first.is_some() { crate::panels::current_transparency(app).map_or(1.0, |t| t.0) } else { 1.0 };
                crate::panels::paint_chip(app, ui, false, 22.0, true);
                crate::panels::paint_chip(app, ui, true, 22.0, true);
                // The link opens the Stroke panel as a popover under it; then the weight spinner
                // (with presets) and the width profile.
                let link = ui.link(egui::RichText::new(tl!("Stroke:")).size(12.0).color(t.text).underline()).on_hover_text(tl!("Stroke options"));
                stroke_panel::popover(app, &link);
                stroke_panel::weight_field(app, ui, "cb-stroke", weight, 100.0);
                if let Some(id) = stroke_panel::profile_dropdown(app, ui, shown_stroke.as_ref().and_then(|s| s.profile.as_ref())) {
                    app.run("stroke.set", json!({"profile": id})).ok();
                }
                ui.add_space(4.0);
                ui.separator();
                if ui.link(egui::RichText::new(tl!("Opacity:")).size(12.0).color(t.text).underline()).clicked() {
                    app.ui.open_panel = Some("transparency".into());
                }
                if let Some(o) = widgets::plain_field(ui, "cb-opacity", opacity as f64 * 100.0, "%", 0, 56.0)
                    && !sel.is_empty()
                {
                    app.run("transparency.set", json!({"opacity": o.clamp(0.0, 100.0)})).ok();
                }
                if !sel.is_empty() {
                    // Style picker: the selection's graphic style; its menu applies another.
                    ui.add_space(4.0);
                    if ui.link(egui::RichText::new(tl!("Style:")).size(12.0).color(t.text).underline()).clicked() {
                        app.ui.open_panel = Some("graphicStyles".into());
                    }
                    let resp = widgets::chip_button(ui, 22.0, true, |ui, r| crate::panels::graphic_styles::paint_linked(app, ui, r))
                        .on_hover_text(tl!("Graphic Style"));
                    egui::Popup::menu(&resp).show(|ui| crate::panels::graphic_styles::picker(app, ui));
                }
                ui.separator();
                if sel.is_empty() {
                    if widgets::flat_button(ui, tl!("Document Setup"), 112.0).clicked() {
                        app.run("file.documentSetup", json!({})).ok();
                    }
                    if widgets::flat_button(ui, tl!("Preferences"), 90.0).clicked() {
                        app.run("edit.preferences", json!({})).ok();
                    }
                    return;
                }
                // Align buttons.
                for (icon, tip, p) in [
                    ("align-start-vertical", "Horizontal Align Left", json!({"horizontal": "left"})),
                    ("align-center-vertical", "Horizontal Align Center", json!({"horizontal": "center"})),
                    ("align-end-vertical", "Horizontal Align Right", json!({"horizontal": "right"})),
                    ("align-start-horizontal", "Vertical Align Top", json!({"vertical": "top"})),
                    ("align-center-horizontal", "Vertical Align Center", json!({"vertical": "center"})),
                    ("align-end-horizontal", "Vertical Align Bottom", json!({"vertical": "bottom"})),
                ] {
                    if widgets::icon_button(ui, icon, tl!(tip), false, 24.0).clicked() {
                        let mut p = p;
                        if sel.len() == 1 {
                            p["to"] = json!("artboard");
                        }
                        app.run("object.align", p).ok();
                    }
                }
                ui.separator();
                // Transform fields.
                // The bounding box, rotated with rotated objects: its centre and its own sides.
                if let Some(b) = app.selection_box() {
                    let c = b.center();
                    let link = app.session.prefs.constrain_proportions;
                    for (k, lbl, v) in [("x", "X:", c.x), ("y", "Y:", c.y), ("width", "W:", b.rect.width()), ("height", "H:", b.rect.height())] {
                        // The W/H link sits between W and H.
                        if k == "height" {
                            crate::panels::transform::constrain_link(app, ui);
                        }
                        ui.label(egui::RichText::new(tl!(lbl)).size(12.0).color(t.text_dim));
                        if let Some(nv) = widgets::num_field(ui, ("cb", k), Some(v), units, 80.0) {
                            app.run("object.setBounds", json!({k: nv, "reference": 4, "proportional": link})).ok();
                        }
                    }
                }
            });
        });
}

/// A document tab's title: "Name* @ 66.67 % (RGB/Preview)", or while an opacity mask is edited
/// "Name* @ 66.67 % (<Opacity Mask>/Opacity Mask)".
pub(crate) fn tab_title(d: &splinx_engine::DocState, zoom: f64, outline: bool) -> String {
    let mode = if d.doc.mask_edit.is_some() {
        format!("<{0}>/{0}", tl!("Opacity Mask"))
    } else {
        let color = if d.doc.color_mode == splinx_doc::ColorMode::Cmyk { "CMYK" } else { "RGB" };
        format!("{color}/{}", if outline { tl!("Outline") } else { tl!("Preview") })
    };
    format!("{}{} @ {} ({mode})", d.title(), if d.is_dirty() { "*" } else { "" }, zoom_label(zoom).replace('%', " %"))
}

/// Document tab strip ([`crate::tab_strip`]): "Name* @ 66.67% (RGB/Preview)". Quiet
/// ([`crate::state::UiState::quiet_chrome`]): slim tabs with the name only, and no strip while a
/// single document is open (the top bar names it).
pub fn doc_tabs(app: &mut SplinxApp, ui: &mut Ui) {
    if app.ui.quiet_chrome {
        if app.session.documents().len() + usize::from(app.decks.open.is_some()) > 1 {
            crate::tab_strip::show(app, ui, crate::tab_strip::Look::Quiet);
        }
    } else {
        crate::tab_strip::show(app, ui, crate::tab_strip::Look::Full);
    }
    breadcrumbs(app, ui);
}

/// Close tab `close`, else make `activate` the current document.
pub(crate) fn switch_tabs(app: &mut SplinxApp, activate: Option<usize>, close: Option<usize>) {
    if let Some(i) = close {
        if let Err(e) = crate::unsaved::close(app, i) {
            app.status(e);
        }
    } else if let Some(i) = activate {
        app.ui.home = None;
        app.decks.shown = false;
        app.session.set_active(i);
    }
}

/// The isolation mode's breadcrumb bar (with pattern editing's Save a Copy, Done and Cancel).
fn breadcrumbs(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    // Isolation mode breadcrumb bar.
    if let Some(st) = app.session.active()
        && let Some(iso) = st.isolation
    {
        let mut crumbs: Vec<String> =
            st.doc.ancestry(iso).unwrap_or_default().iter().filter_map(|id| st.doc.node(*id)).map(|n| n.display_name()).collect();
        // Pattern editing mode: the pattern's name, and Save a Copy / Done / Cancel at the right.
        let pattern_edit = st.doc.pattern_edit.as_ref().map(|e| e.pattern.clone());
        if let Some(pn) = &pattern_edit {
            crumbs.push(pn.clone());
        }
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, t.panel);
        let back = egui::Rect::from_min_size(bar.min + vec2(6.0, 3.0), vec2(18.0, 18.0));
        let bresp = ui.interact(back, ui.id().with("iso-back"), Sense::click());
        icons::paint(ui, "chevron-left", back, if bresp.hovered() { t.text } else { t.icon });
        ui.painter().text(
            bar.left_center() + vec2(30.0, 0.0),
            egui::Align2::LEFT_CENTER,
            crumbs.join("  ›  "),
            egui::FontId::proportional(12.0),
            t.text,
        );
        let mut pattern_cmd = None;
        if pattern_edit.is_some() {
            let mut x = bar.right() - 6.0;
            for (label, cmd) in [("Cancel", "object.pattern.cancel"), ("Done", "object.pattern.done"), ("Save a Copy", "object.pattern.saveCopy")] {
                let label = tl!(label);
                let w = 12.0 + 7.0 * label.len() as f32;
                let r = egui::Rect::from_min_max(egui::pos2(x - w, bar.top() + 3.0), egui::pos2(x, bar.bottom() - 3.0));
                let resp = ui.interact(r, ui.id().with(("pat-bar", cmd)), Sense::click());
                ui.painter().rect_filled(r, 3.0, if resp.hovered() { t.hover } else { t.panel });
                ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, t.button_border), egui::StrokeKind::Inside);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.0), t.text);
                if resp.clicked() {
                    pattern_cmd = Some(cmd);
                }
                x -= w + 6.0;
            }
        }
        if bresp.clicked() {
            pattern_cmd = pattern_cmd.or(pattern_edit.as_ref().map(|_| "object.pattern.done"));
            if pattern_cmd.is_none() {
                app.run("object.exitIsolation", json!({})).ok();
            }
        }
        if let Some(cmd) = pattern_cmd {
            app.run(cmd, json!({})).ok();
        }
    }
}

/// The status bar: zoom, view rotation, the artboard navigator, the tool, then the pointer's
/// position and messages at the right (and the frame timings, when the preference is on). Quiet ([`crate::state::UiState::quiet_chrome`]): slimmer
/// and dim, without separators or the frame timings, the rotation only while the view is rotated,
/// and the tool's hint in place of the hint bar.
pub fn status_bar(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    expire_status(app, ui);
    let quiet = app.ui.quiet_chrome;
    let (height, fill, text) = if quiet { (24.0, t.app_bar, 11.0) } else { (24.0, t.panel, 11.5) };
    egui::Panel::bottom("status_bar")
        .exact_size(height)
        .frame(egui::Frame::NONE.fill(fill).inner_margin(egui::Margin::symmetric(if quiet { 12 } else { 8 }, 0)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if quiet {
                    ui.spacing_mut().item_spacing.x = 4.0;
                }
                if crate::deck::shown(app) {
                    // The Deck view: where it is in the deck, in place of the canvas's zoom,
                    // artboards and tool (none of which act on it).
                    if let Some(label) = crate::deck::status_label(app) {
                        ui.label(egui::RichText::new(label).size(text).color(if quiet { t.text_dim } else { t.text }));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| status_messages(app, ui, &t));
                    return;
                }
                let zoom = app.view().map(|v| v.zoom).unwrap_or(1.0);
                let zoom_text = egui::RichText::new(zoom_label(zoom)).size(text).color(if quiet { t.text_dim } else { t.text });
                egui::ComboBox::from_id_salt("zoom-combo").selected_text(zoom_text).width(if quiet { 64.0 } else { 76.0 }).show_ui(ui, |ui| {
                    for z in ZOOM_STOPS.iter().rev() {
                        if ui.selectable_label((z / 100.0 - zoom).abs() < 1e-4, zoom_label(z / 100.0)).clicked() {
                            app.run("view.setZoom", json!({"zoom": z})).ok();
                        }
                    }
                    ui.separator();
                    if ui.selectable_label(false, tl!("Fit on Screen")).clicked() {
                        app.run("view.fitArtboard", json!({})).ok();
                    }
                    if ui.selectable_label(false, tl!("Fit All")).clicked() {
                        app.run("view.fitAll", json!({})).ok();
                    }
                });
                let rot = app.view().map(|v| v.rotation).unwrap_or(0.0);
                if !quiet || rot != 0.0 {
                    let rot_text = egui::RichText::new(format!("{rot:.0}°")).size(text).color(if quiet { t.text_dim } else { t.text });
                    egui::ComboBox::from_id_salt("rot-combo").selected_text(rot_text).width(52.0).show_ui(ui, |ui| {
                        for a in [0.0, 15.0, 30.0, 45.0, 60.0, 90.0, 180.0, -15.0, -30.0, -45.0, -60.0, -90.0] {
                            if ui.selectable_label(rot == a, format!("{a:.0}°")).clicked()
                                && let Some(v) = app.view_mut()
                            {
                                v.rotation = a;
                            }
                        }
                    });
                }
                // Window › Split View: a click splits the canvas side by side (a stacked split stays
                // stacked), another goes back to one canvas.
                let stacked = app.split.mode == crate::split::Mode::Vertical;
                let (icon, cmd) = if stacked { ("sx-split-rows", "view.split.stacked") } else { ("sx-split-columns", "view.split.sideBySide") };
                let tip = if app.split.on() { "Single Canvas" } else { "Split View" };
                if widgets::icon_button(ui, icon, tip, app.split.on(), 18.0).clicked()
                    && let Err(e) = app.run(cmd, json!({}))
                {
                    app.status(e);
                }
                if !quiet {
                    ui.separator();
                }
                // The artboard navigator: first, previous, the current artboard's number, next, last.
                let nab = app.session.active().map(|d| d.doc.artboards.len()).unwrap_or(0);
                let cur = app.view().map_or(0, |v| v.artboard).min(nab.saturating_sub(1));
                let mut go = None;
                for (icon, to, tip) in [("chevrons-left", "first", "First Artboard"), ("chevron-left", "previous", "Previous Artboard")] {
                    if widgets::icon_button_enabled(ui, icon, tip, false, cur > 0, 18.0).clicked() {
                        go = Some(to);
                    }
                }
                let number = if nab > 0 { (cur + 1).to_string() } else { "–".into() };
                ui.label(egui::RichText::new(number).size(text).color(if quiet { t.text_dim } else { t.text }));
                for (icon, to, tip) in [("chevron-right", "next", "Next Artboard"), ("chevrons-right", "last", "Last Artboard")] {
                    if widgets::icon_button_enabled(ui, icon, tip, false, cur + 1 < nab, 18.0).clicked() {
                        go = Some(to);
                    }
                }
                if let Some(to) = go
                    && let Err(e) = app.run("view.goToArtboard", json!({ "index": to }))
                {
                    app.status(e);
                }
                let tool = splinx_tools::tool_info(app.session.tool_id())
                    .map(|t| {
                        // The catalog keys carry the full label ("Selection Tool"); only English drops the suffix.
                        let shown = tl!(t.label);
                        if crate::i18n::current() == crate::i18n::Lang::EN { shown.trim_end_matches(" Tool") } else { shown }
                    })
                    .unwrap_or("");
                let mut hint = None;
                if quiet {
                    // The tool and its hint, dim, one line.
                    ui.add_space(14.0);
                    let mut job = egui::text::LayoutJob::default();
                    let font = egui::FontId::proportional(text);
                    job.append(tool, 0.0, egui::TextFormat { font_id: font.clone(), color: t.text, ..Default::default() });
                    if !tool.is_empty() {
                        job.append("   ", 0.0, egui::TextFormat { font_id: font.clone(), color: t.text_dim, ..Default::default() });
                    }
                    for (txt, bold) in hint_segments(app.session.tool_id()) {
                        let color = if bold { t.text } else { t.text_dim };
                        job.append(&txt, 0.0, egui::TextFormat { font_id: font.clone(), color, ..Default::default() });
                    }
                    hint = Some(job);
                } else {
                    ui.separator();
                    ui.label(egui::RichText::new(tool).size(11.5).color(t.text_dim));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Frame timings are a readout for tracking down slow documents: shown only
                    // when Preferences › Performance › Show Frame Timings is on.
                    if !quiet && app.session.prefs.show_frame_timings {
                        ui.label(
                            egui::RichText::new(format!(
                                "render {:.1} ms · ui {:.1} ms · {:.0} fps",
                                app.perf.render_ms, app.perf.frame_ms, app.perf.fps
                            ))
                            .size(10.5)
                            .color(t.text_disabled),
                        );
                    }
                    if let Some(p) = app.hover_doc {
                        let u = app.session.general_unit();
                        ui.label(
                            egui::RichText::new(format!("X: {}  Y: {}", u.readout(p.x), u.readout(p.y))).font(theme::mono(10.5)).color(t.text_dim),
                        );
                    }
                    status_messages(app, ui, &t);
                    // The hint takes what the right side (status, position, timings) leaves, never under it.
                    if let Some(job) = hint {
                        ui.add_space(16.0);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(job).truncate());
                        });
                    }
                });
            });
        });
}

/// How long a status message stays (seconds) before the bar clears it.
const STATUS_SECONDS: f64 = 8.0;

/// Clear a status message once it has shown for [`STATUS_SECONDS`] (a new message starts its own time).
fn expire_status(app: &mut SplinxApp, ui: &Ui) {
    let id = egui::Id::new("status-shown-since");
    let now = ui.input(|i| i.time);
    if app.ui.status.is_empty() {
        ui.data_mut(|d| d.remove::<(String, f64)>(id));
        return;
    }
    let seen = ui.data(|d| d.get_temp::<(String, f64)>(id));
    match seen {
        Some((text, since)) if text == app.ui.status => {
            if now - since > STATUS_SECONDS {
                app.ui.status.clear();
                ui.data_mut(|d| d.remove::<(String, f64)>(id));
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(STATUS_SECONDS - (now - since) + 0.05));
            }
        }
        _ => {
            ui.data_mut(|d| d.insert_temp(id, (app.ui.status.clone(), now)));
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(STATUS_SECONDS + 0.05));
        }
    }
}

/// The widest a status message may be (longer ones end in an ellipsis; the full text is its tooltip).
const STATUS_MAX: f32 = 420.0;

/// Background saves and exports in progress, else the last message (right to left).
fn status_messages(app: &SplinxApp, ui: &mut Ui, t: &Tokens) {
    if let Some(job) = app.background.jobs.first() {
        let more = app.background.jobs.len() - 1;
        let text = if more > 0 { format!("{}… (+{more})", job.label) } else { format!("{}…", job.label) };
        ui.label(egui::RichText::new(text).size(11.0).color(t.text));
        ui.add(egui::Spinner::new().size(12.0).color(t.accent));
    } else if !app.ui.status.is_empty() {
        let mut job = egui::text::LayoutJob::simple_singleline(app.ui.status.clone(), egui::FontId::proportional(11.0), t.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(STATUS_MAX);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let (r, resp) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
        ui.painter().galley(r.min, galley, t.text);
        resp.on_hover_text(&app.ui.status);
    }
}

/// Contextual hint for the active tool: segments of (text, bold). Keys in bold segments are
/// written as shortcuts are ("Alt+Click"); [`hint_segments`] names them for the platform.
fn hint_for(tool: &str) -> Option<&'static [(&'static str, bool)]> {
    Some(match tool {
        "selection" => &[
            ("Click", true),
            (" the object to select  |  ", false),
            ("Shift+Click", true),
            (" to select multiple objects  |  ", false),
            ("Alt+Drag", true),
            (" the object to duplicate", false),
        ],
        "directSelection" => &[
            ("Click", true),
            (" an anchor or path segment to select it  |  ", false),
            ("Drag", true),
            (" to move  |  ", false),
            ("Shift+Click", true),
            (" to add", false),
        ],
        "pen" => &[
            ("Click", true),
            (" to add a corner point  |  ", false),
            ("Drag", true),
            (" to add a smooth point  |  ", false),
            ("Click the first point", true),
            (" to close  |  ", false),
            ("Enter", true),
            (" to finish", false),
        ],
        "curvature" => &[
            ("Click", true),
            (" to add smooth points  |  ", false),
            ("Double-click", true),
            (" to toggle corner  |  ", false),
            ("Esc", true),
            (" to finish", false),
        ],
        "type" => &[
            ("Click", true),
            (" to create point type  |  ", false),
            ("Drag", true),
            (" to create area type  |  ", false),
            ("Esc", true),
            (" to exit editing", false),
        ],
        "rectangle" | "roundedRectangle" | "ellipse" | "polygon" | "star" => &[
            ("Drag", true),
            (" to draw  |  ", false),
            ("Shift+Drag", true),
            (" to constrain proportions  |  ", false),
            ("Alt+Drag", true),
            (" from center  |  ", false),
            ("Click", true),
            (" for exact size", false),
        ],
        "rotate" | "reflect" | "scale" | "shear" => &[
            ("Click", true),
            (" to set the reference point  |  ", false),
            ("Drag", true),
            (" to transform  |  ", false),
            ("Alt+Click", true),
            (" for exact values", false),
        ],
        "hand" => &[("Drag", true), (" to pan the view", false)],
        "zoom" => &[
            ("Click", true),
            (" to zoom in  |  ", false),
            ("Alt+Click", true),
            (" to zoom out  |  ", false),
            ("Drag", true),
            (" to zoom into an area", false),
        ],
        "eyedropper" => &[
            ("Click", true),
            (" an object to copy its attributes  |  ", false),
            ("Alt+Click", true),
            (" to apply the selection's to it  |  ", false),
            ("Shift+Click", true),
            (" to sample a color", false),
        ],
        "gradient" => &[("Drag", true), (" across a selected object to set the gradient direction", false)],
        "artboard" => &[("Click", true), (" to select an artboard  |  ", false), ("Drag", true), (" on the canvas to create one", false)],
        "width" => &[
            ("Drag", true),
            (" a stroke to add a width point  |  ", false),
            ("Alt+Drag", true),
            (" to change one side  |  ", false),
            ("Shift+Click", true),
            (" to select more points  |  ", false),
            ("Double-click", true),
            (" a point to edit it  |  ", false),
            ("Delete", true),
            (" to remove points", false),
        ],
        "puppetWarp" => &[
            ("Click", true),
            (" the art to add a pin  |  ", false),
            ("Shift+Click", true),
            (" to select more pins  |  ", false),
            ("Drag", true),
            (" a pin to warp  |  ", false),
            ("Alt+Drag", true),
            (" near a selected pin to rotate  |  ", false),
            ("Delete", true),
            (" to remove pins", false),
        ],
        "warp" => &[
            ("Drag", true),
            (" across paths to push them along  |  ", false),
            ("Alt+Drag", true),
            (" to size the brush (", false),
            ("Shift", true),
            (" keeps its proportions)", false),
        ],
        "twirl" | "pucker" | "bloat" => &[
            ("Click or drag", true),
            (" over paths, and hold still to keep going  |  ", false),
            ("Alt+Drag", true),
            (" to size the brush (", false),
            ("Shift", true),
            (" keeps its proportions)", false),
        ],
        "scallop" | "crystallize" | "wrinkle" => &[
            ("Click or drag", true),
            (" over paths to roughen their outlines  |  ", false),
            ("Alt+Drag", true),
            (" to size the brush (", false),
            ("Shift", true),
            (" keeps its proportions)", false),
        ],
        "perspectiveSelection" => &[
            ("Drag", true),
            (" to move in perspective  |  ", false),
            ("Alt+Drag", true),
            (" to copy  |  ", false),
            ("5", true),
            (" while dragging to move perpendicular to the plane  |  ", false),
            ("Drag a handle", true),
            (" to scale in perspective", false),
        ],
        "blend" => &[
            ("Click", true),
            (" an object, then another to blend them  |  ", false),
            ("Click an anchor point", true),
            (" to blend from it  |  ", false),
            ("Alt+Click", true),
            (" to set spacing and orientation", false),
        ],
        _ => return None,
    })
}

/// The hint bar's segments for `tool`, with keys named as the menus name them (Alt and Ctrl on
/// Windows and Linux, ⌥ and ⌘ on macOS). Tools without a hint point to Search Commands.
/// Every hint-bar fragment (the action after the last `+` of a chord included), so the catalog tests
/// can insist a complete language covers them.
pub fn hint_strings() -> Vec<&'static str> {
    let mut v = Vec::new();
    for tool in splinx_tools::catalog::all_tools() {
        for &(text, bold) in hint_for(tool.id).unwrap_or(&[]) {
            let text = if bold { text.rsplit_once('+').map_or(text, |(_, k)| k) } else { text };
            if !text.is_empty() && !text.chars().all(|c| c.is_ascii_digit()) && !v.contains(&text) {
                v.push(text);
            }
        }
    }
    v
}

fn hint_segments(tool: &str) -> Vec<(Cow<'static, str>, bool)> {
    let search;
    let segments = match hint_for(tool) {
        Some(s) => s,
        None => {
            search = match menus::shortcut_of("help.commandPalette") {
                Some(sc) => [(tl!("Press "), false), (sc, true), (tl!(" to search every command"), false)],
                None => [(tl!("Use "), false), (tl!("Help › Search Commands…"), true), (tl!(" to search every command"), false)],
            };
            &search
        }
    };
    segments
        .iter()
        .map(|&(text, bold)| {
            // Key names ("Click", "Esc") translate; in a chord ("Alt+Drag") the modifiers are named for
            // the platform and only the action after the last `+` translates.
            if !bold {
                return (Cow::Borrowed(tl!(text)), bold);
            }
            match text.rsplit_once('+') {
                Some((_, key)) if !key.is_empty() => {
                    let pretty = menus::pretty_shortcut(text);
                    let shown = pretty.strip_suffix(key).map_or(pretty.clone(), |m| format!("{m}{}", tl!(key)));
                    (Cow::Owned(shown), bold)
                }
                _ => (Cow::Owned(menus::pretty_shortcut(tl!(text))), bold),
            }
        })
        .collect()
}

pub fn hint_bar(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::bottom("hint_bar")
        .exact_size(28.0)
        .frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin::symmetric(10, 0)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                ui.painter().circle_stroke(r.center(), 7.0, Stroke::new(1.2, t.text));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "?", theme::semibold(11.0), t.text);
                ui.add_space(6.0);
                let mut job = egui::text::LayoutJob::default();
                for (txt, bold) in hint_segments(app.session.tool_id()) {
                    let font = if bold { theme::semibold(12.5) } else { egui::FontId::proportional(12.5) };
                    job.append(&txt, 0.0, egui::TextFormat { font_id: font, color: if bold { t.text_strong } else { t.text }, ..Default::default() });
                }
                ui.label(job);
            });
        });
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    #[test]
    fn hints_name_keys_as_the_menus_do() {
        let text = |tool: &str| super::hint_segments(tool).into_iter().map(|(s, _)| s).collect::<String>();
        for tool in splinx_tools::catalog::all_tools().map(|t| t.id) {
            let hint = text(tool);
            assert!(!hint.contains("Option"), "{tool}: {hint}");
            assert!(cfg!(target_os = "macos") || !hint.contains("Cmd"), "{tool}: {hint}");
        }
        let pretty = crate::menus::pretty_shortcut;
        assert!(text("selection").contains(&pretty("Alt+Drag")));
        assert!(text("rectangle").contains(&pretty("Alt+Drag")));
        assert!(text("zoom").contains(&pretty("Alt+Click")));
        assert!(text("rotate").contains(&pretty("Alt+Click")));
        assert!(text("eyedropper").contains(&pretty("Alt+Click")));
        assert!(text("perspectiveSelection").contains(&pretty("Alt+Drag")) && text("perspectiveSelection").contains("perpendicular"));
        assert!(text("paintbrush").contains(&pretty("Cmd+Shift+/")), "the Search Commands shortcut");
        if !cfg!(target_os = "macos") {
            assert!(text("zoom").contains("Alt+Click") && text("paintbrush").contains("Ctrl+Shift+/"));
        }
    }

    /// Frames of the status bar at `width`, at time `time`; returns the texts drawn, with their rects.
    fn bar_texts(app: &mut crate::SplinxApp, ctx: &egui::Context, width: f32, time: f64) -> Vec<(String, egui::Rect)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 200.0));
        let mut out =
            ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(time), ..Default::default() }, |ui| super::status_bar(app, ui));
        out.textures_delta.clear();
        let mut v = vec![];
        fn walk(s: &egui::Shape, v: &mut Vec<(String, egui::Rect)>) {
            match s {
                egui::Shape::Text(t) => v.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut v));
        v
    }

    /// The Classic status bar shows the frame timings only with Preferences › Performance › Show
    /// Frame Timings on, in every build.
    #[test]
    fn frame_timings_show_only_when_the_preference_is_on() {
        let mut app = crate::SplinxApp::new(Session::new(), Default::default());
        app.ui.quiet_chrome = false;
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let timings = |app: &mut crate::SplinxApp| bar_texts(app, &ctx, 1200.0, 0.0).iter().any(|(s, _)| s.contains("fps"));
        assert!(!timings(&mut app), "off by default");
        app.run("prefs.set", json!({"key": "showFrameTimings", "value": true})).unwrap();
        assert!(timings(&mut app));
    }

    #[test]
    fn a_long_status_never_draws_over_the_tool_hint_and_clears_itself() {
        let mut app = crate::SplinxApp::new(Session::new(), Default::default());
        app.ui.quiet_chrome = true;
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        app.hover_doc = Some(splinx_geom::Point::new(125.05, 157.52));
        app.ui.status = "Restored 3 recovered document(s): save them to keep them, or they are gone when Splinx quits".into();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut texts = vec![];
        for k in 0..3 {
            texts = bar_texts(&mut app, &ctx, 900.0, k as f64 * 0.1);
        }
        let row: Vec<&(String, egui::Rect)> = texts.iter().filter(|(s, r)| !s.trim().is_empty() && r.width() > 1.0).collect();
        for (i, a) in row.iter().enumerate() {
            for b in &row[i + 1..] {
                assert!(!a.1.shrink(0.5).intersects(b.1.shrink(0.5)), "{:?} overlaps {:?}", a.0, b.0);
            }
        }
        // still there at 7 s, gone after 8
        bar_texts(&mut app, &ctx, 900.0, 7.0);
        assert!(!app.ui.status.is_empty());
        bar_texts(&mut app, &ctx, 900.0, 8.5);
        assert!(app.ui.status.is_empty());
    }

    /// One headless frame of the status bar; returns the artboard navigator's buttons, left to
    /// right: first, previous, next, last.
    fn navigator(app: &mut crate::SplinxApp, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<egui::Rect> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 300.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| super::status_bar(app, ui));
        out.textures_delta.clear();
        let size = egui::vec2(18.0, 18.0);
        let mut r: Vec<egui::Rect> =
            ctx.viewport(|vp| vp.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).filter(|w| w.rect.size() == size).map(|w| w.rect).collect());
        r.sort_by(|a, b| a.left().total_cmp(&b.left()));
        // the four right of the Split View button
        r.split_off(r.len().saturating_sub(4))
    }

    #[test]
    fn the_artboard_navigator_buttons_have_tooltips() {
        let mut app = crate::SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        app.run("artboard.new", json!({})).unwrap();
        app.run("artboard.new", json!({})).unwrap();
        app.run("view.goToArtboard", json!({"index": 1})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let buttons = navigator(&mut app, &ctx, vec![]);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 300.0));
        let mut time = 0.0;
        for (r, tip) in buttons.iter().zip(["First Artboard", "Previous Artboard", "Next Artboard", "Last Artboard"]) {
            let mut text = String::new();
            for k in 0..20 {
                time += 0.1;
                let events = if k == 0 { vec![egui::Event::PointerMoved(r.center())] } else { vec![] };
                let input = egui::RawInput { screen_rect: Some(screen), events, time: Some(time), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| super::status_bar(&mut app, ui));
                out.textures_delta.clear();
                text = crate::tests_labels::shapes_text(&out);
            }
            assert!(text.contains(tip), "{tip}: {text}");
        }
    }

    #[test]
    fn the_artboard_navigator_goes_to_artboards_and_fitting_shows_the_current_one() {
        use splinx_geom::Point;
        let mut app = crate::SplinxApp::new(Session::new(), Default::default());
        // The tool column: fitting centres in the whole canvas (the tool dock keeps a strip free).
        app.ui.tool_dock = false;
        // Three 200 × 100 artboards in a row, centred at x = 100, 320 and 540.
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        app.run("artboard.new", json!({})).unwrap();
        app.run("artboard.new", json!({})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(460.0, 260.0)));
        let ctx = egui::Context::default();
        let buttons = navigator(&mut app, &ctx, vec![]);
        assert_eq!(buttons.len(), 4);
        let click = |app: &mut crate::SplinxApp, r: egui::Rect| {
            let b = |pressed| egui::Event::PointerButton {
                pos: r.center(),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            navigator(app, &ctx, vec![egui::Event::PointerMoved(r.center())]);
            navigator(app, &ctx, vec![b(true)]);
            navigator(app, &ctx, vec![b(false)]);
        };
        let at = |app: &crate::SplinxApp| (app.view().unwrap().artboard, app.view().unwrap().center);
        click(&mut app, buttons[2]);
        assert_eq!(at(&app), (1, Point::new(320.0, 50.0)), "next");
        click(&mut app, buttons[3]);
        assert_eq!(at(&app), (2, Point::new(540.0, 50.0)), "last");
        click(&mut app, buttons[1]);
        assert_eq!(at(&app), (1, Point::new(320.0, 50.0)), "previous");
        // Fit Artboard in Window and Actual Size show the navigator's artboard.
        app.run("view.setZoom", json!({"zoom": 300, "center": [0, 0]})).unwrap();
        app.run("view.fitArtboard", json!({})).unwrap();
        assert_eq!(at(&app), (1, Point::new(320.0, 50.0)));
        app.run("view.actualSize", json!({})).unwrap();
        assert_eq!((at(&app).1, app.view().unwrap().zoom), (Point::new(320.0, 50.0), 1.0));
        click(&mut app, buttons[0]);
        assert_eq!(at(&app), (0, Point::new(100.0, 50.0)), "first");
        // The command also takes an index, clamped to the last artboard.
        assert_eq!(app.run("view.goToArtboard", json!({"index": 9})), Ok(json!({"index": 2})));
        assert!(app.run("view.goToArtboard", json!({"index": "sideways"})).is_err());
    }

    #[test]
    fn the_tab_title_names_the_opacity_mask_while_it_is_edited() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 100, "height": 100})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 50, "height": 50})).unwrap();
        let title = |s: &Session| super::tab_title(s.active().unwrap(), 1.0, false);
        assert!(title(&s).ends_with("(RGB/Preview)"), "{}", title(&s));
        s.execute("transparency.makeOpacityMask", &json!({})).unwrap();
        assert!(title(&s).ends_with("(<Opacity Mask>/Opacity Mask)"), "{}", title(&s));
        s.execute("transparency.stopEditingOpacityMask", &json!({})).unwrap();
        assert!(title(&s).ends_with("(RGB/Preview)"));
    }
}
