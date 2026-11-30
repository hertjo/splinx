//! Drawing the Agent panel: the header, the chat and the input box. It only renders
//! [`super::Runtime`] and runs commands; nothing here waits on an agent.

use egui::{Align, Color32, CornerRadius, Key, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::json;

use super::{AgentKind, Entry, brand, md_view, view};
use crate::theme::{self, Tokens};
use crate::{SplinxApp, icons};

/// The docked panel's width until it has been resized.
const DOCK_WIDTH: f32 = 400.0;
/// Height of the header strip.
const HEADER: f32 = 44.0;
use view::TEXT;
/// The input box grows with its text up to this height, then scrolls.
const INPUT_MAX: f32 = 200.0;

/// The panel docked at the window's right edge (when it is open and not floating).
pub fn show_docked(app: &mut SplinxApp, ui: &mut Ui) {
    if !super::panel_shown(app) || app.ui.agent.floating {
        return;
    }
    let t = Tokens::get(ui.ctx());
    egui::Panel::right("agent-panel")
        .resizable(true)
        .default_size(DOCK_WIDTH)
        .size_range(280.0..=900.0)
        .frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| contents(app, ui));
}

/// The panel floating over the window as a window of its own.
pub fn show_window(app: &mut SplinxApp, ctx: &egui::Context) {
    if !super::panel_shown(app) || !app.ui.agent.floating {
        return;
    }
    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    egui::Window::new("Agent")
        .id(egui::Id::new("agent-window"))
        .title_bar(false)
        .resizable(true)
        .collapsible(false)
        .default_size(vec2(420.0, (screen.height() - 160.0).clamp(320.0, 680.0)))
        .default_pos(egui::pos2(screen.right() - 460.0, screen.top() + 90.0))
        .min_size(vec2(280.0, 280.0))
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.divider))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::ZERO)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_black_alpha(if t.dark { 110 } else { 40 }),
                }),
        )
        .show(ctx, |ui| {
            ui.set_min_size(ui.available_size());
            contents(app, ui);
        });
}

/// Header, chat and input, filling `ui`.
pub(super) fn contents(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let whole = ui.max_rect();
    app.agent.panel_rect = Some((whole, ui.ctx().cumulative_frame_nr()));
    super::attach::drop_hint(ui, whole);
    super::attach::preview(app, &ui.ctx().clone());
    super::changes::finish(app);
    super::plan::sync(&mut app.agent);
    super::point::overlay(app, &ui.ctx().clone());
    super::changes::overlay(app, &ui.ctx().clone());
    // voice: the hold-to-talk key, a finished transcription, the voice reading replies
    super::voice::keys(app, ui);
    super::voice::poll(app, &ui.ctx().clone());
    egui::Panel::top("agent-header")
        .exact_size(HEADER)
        .frame(egui::Frame::NONE.fill(t.panel).inner_margin(Margin { left: 12, right: 8, top: 0, bottom: 0 }))
        .show_separator_line(false)
        .show(ui, |ui| header(app, ui));
    let line = ui.available_rect_before_wrap();
    ui.painter().line_segment([line.left_top(), line.right_top()], Stroke::new(1.0, t.divider));
    egui::Panel::bottom("agent-composer")
        .frame(egui::Frame::NONE.fill(t.panel).inner_margin(Margin { left: 10, right: 10, top: 6, bottom: 10 }))
        .show_separator_line(false)
        .show(ui, |ui| composer(app, ui));
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| chat(app, ui));
}

/// A square icon button of the header.
fn header_button(ui: &mut Ui, icon: &str, tip: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), t.hover);
    }
    icons::paint(ui, icon, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), if resp.hovered() { t.text_strong } else { t.icon });
    resp.on_hover_text(tl!(tip))
}

fn header(app: &mut SplinxApp, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        // The badge gets what's left beside the five buttons and a short picker (an email is cut).
        let badge_max = (ui.available_width() - 5.0 * 32.0 - 8.0 - 80.0).min(BADGE_MAX);
        let badge = badge_width(app, ui, badge_max);
        picker(app, ui, badge);
        if badge > 0.0 {
            account_badge(app, ui, badge_max);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if header_button(ui, "x", "Close").clicked() {
                crate::menus::invoke(app, "agent.panel", json!({"on": false}));
            }
            let (icon, tip) = if app.ui.agent.floating { ("panel-right", "Dock to the Right") } else { ("picture-in-picture-2", "Float") };
            if header_button(ui, icon, tip).clicked() {
                crate::menus::invoke(app, "agent.float", json!({}));
            }
            if header_button(ui, "message-square-plus", "New Chat").clicked() {
                crate::menus::invoke(app, "agent.new", json!({}));
            }
            let resp = header_button(ui, "history", "Past Chats");
            egui::Popup::menu(&resp).width(320.0).align(egui::RectAlign::BOTTOM_END).show(|ui| history_menu(app, ui));
            let resp = header_button(ui, "ellipsis", "More");
            egui::Popup::menu(&resp).width(240.0).align(egui::RectAlign::BOTTOM_END).show(|ui| more_menu(app, ui));
        });
    });
}

/// A row of a header menu: an icon, a label, a check when it is on. Returns whether it was clicked.
fn menu_row(ui: &mut Ui, icon: &str, label: &str, checked: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
    }
    icons::paint(ui, icon, Rect::from_center_size(row.left_center() + vec2(14.0, 0.0), vec2(13.0, 13.0)), t.icon);
    ui.painter().text(row.left_center() + vec2(28.0, 0.0), egui::Align2::LEFT_CENTER, tl!(label), egui::FontId::proportional(12.5), t.text_strong);
    if checked {
        icons::paint(ui, "check", Rect::from_center_size(row.right_center() - vec2(14.0, 0.0), vec2(13.0, 13.0)), t.accent);
    }
    resp.clicked()
}

/// The header's ⋯ menu: how the chat shows the agent's tool activity.
fn more_menu(app: &mut SplinxApp, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 2.0;
    menu_title(ui, "Tool activity");
    let all = app.agent.activity.expand_all;
    if menu_row(ui, "chevron-down", "Expand All", all && app.agent.activity.toggled.is_empty()) {
        crate::menus::invoke(app, "agent.expandAll", json!({"on": true}));
        ui.close();
    }
    if menu_row(ui, "chevron-right", "Collapse All", !all && app.agent.activity.toggled.is_empty()) {
        crate::menus::invoke(app, "agent.expandAll", json!({"on": false}));
        ui.close();
    }
    menu_title(ui, "Voice");
    if menu_row(ui, "volume-2", "Speak Replies", app.ui.agent.voice.speak) {
        crate::menus::invoke(app, "agent.voice.speak", json!({}));
        ui.close();
    }
    if menu_row(ui, "settings", "Voice Settings…", false) {
        crate::menus::invoke(app, "ui.voiceSettings", json!({}));
        ui.close();
    }
}

/// Past chats: open one, delete one, clear them all.
fn history_menu(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let list = match app.run("agent.history", json!({})) {
        Ok(v) => v,
        Err(e) => {
            ui.label(RichText::new(e).size(12.0).color(t.error));
            return;
        }
    };
    menu_title(ui, "Past chats");
    if list["kept"] != true {
        ui.label(RichText::new(tl!("Chats aren't kept in this run.")).size(11.5).color(t.text_dim));
        return;
    }
    let chats: Vec<super::history::ChatInfo> = serde_json::from_value(list["chats"].clone()).unwrap_or_default();
    if chats.is_empty() {
        ui.label(RichText::new(tl!("No past chats yet.")).size(11.5).color(t.text_dim));
        return;
    }
    let current = list["current"].as_str().map(str::to_string);
    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        for c in &chats {
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            let here = current.as_deref() == Some(c.id.as_str());
            if resp.hovered() || here {
                ui.painter().rect_filled(row, CornerRadius::same(6), if here { t.row_selected } else { t.hover });
            }
            let kind = AgentKind::from_id(&c.agent).unwrap_or_default();
            brand::paint_mark(ui, kind, Rect::from_center_size(row.left_center() + vec2(16.0, 0.0), vec2(14.0, 14.0)), 0.9);
            let trash = Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), vec2(20.0, 20.0));
            let title = fit(ui, &c.title, egui::FontId::proportional(12.5), t.text_strong, trash.left() - row.left() - 40.0);
            ui.painter().galley(egui::pos2(row.left() + 32.0, row.center().y - 15.0), title, t.text_strong);
            let sub =
                format!("{} · {} {}", super::history::ago(c.updated), c.messages, if c.messages == 1 { tl!("message") } else { tl!("messages") });
            ui.painter().text(
                egui::pos2(row.left() + 32.0, row.center().y + 9.0),
                egui::Align2::LEFT_CENTER,
                sub,
                egui::FontId::proportional(11.0),
                t.text_dim,
            );
            let tr = ui.interact(trash, ui.id().with(("del-chat", &c.id)), Sense::click());
            if resp.hovered() || tr.hovered() {
                icons::paint(ui, "trash-2", trash.shrink(3.0), if tr.hovered() { t.error } else { t.text_dim });
            }
            if tr.on_hover_text(tl!("Delete")).clicked() {
                crate::menus::invoke(app, "agent.history.delete", json!({"id": c.id}));
            } else if resp.clicked() && !here {
                crate::menus::invoke(app, "agent.history.open", json!({"id": c.id}));
                ui.close();
            }
        }
    });
    ui.separator();
    if ui.add(egui::Button::new(RichText::new(tl!("Clear History")).size(12.0).color(t.error)).frame(false)).clicked() {
        crate::menus::invoke(app, "agent.history.clear", json!({}));
    }
}

/// The badge's text, colour and how wide it is drawn (at most [`BADGE_MAX`]).
fn badge_label(app: &SplinxApp, t: &Tokens) -> (String, Color32) {
    use super::signin::Badge;
    let kind = app.ui.agent.agent;
    match app.agent.auth.badge(app.agent.auth_needed) {
        Badge::SignedIn { email: Some(e), .. } => (e, t.text_dim),
        Badge::SignedIn { .. } => (tl!("Signed in").to_string(), t.text_dim),
        Badge::ApiKey(_) => (tl!("API key").to_string(), t.text_dim),
        Badge::SignedOut => (tl!("Not signed in").to_string(), t.warning),
        Badge::Checking => (tl!("Checking…").to_string(), t.text_disabled),
        Badge::Unknown if kind.key_vars().is_empty() => (String::new(), t.text_dim),
        Badge::Unknown if app.ui.agent.account() == super::Account::ApiKey => (tl!("API key").to_string(), t.text_dim),
        Badge::Unknown => (tl!("Account").to_string(), t.text_dim),
    }
}

/// The widest the badge gets (an email is cut short).
const BADGE_MAX: f32 = 130.0;

/// The badge's width (none: no badge).
fn badge_width(app: &SplinxApp, ui: &Ui, max: f32) -> f32 {
    let t = Tokens::get(ui.ctx());
    let (label, _) = badge_label(app, &t);
    if label.is_empty() {
        return 0.0;
    }
    if max < 56.0 {
        return 0.0;
    }
    let g = fit(ui, &label, egui::FontId::proportional(11.0), t.text_dim, max - 14.0);
    g.size().x + 14.0 + 4.0
}

/// Who the agent is signed in as, as a small badge ("me@example.org", "API key", "Not signed
/// in"); a click opens Sign in / Sign out / Use API key / Use my account.
fn account_badge(app: &mut SplinxApp, ui: &mut Ui, max: f32) {
    let kind = app.ui.agent.agent;
    let t = Tokens::get(ui.ctx());
    let (label, color) = badge_label(app, &t);
    if label.is_empty() {
        return;
    }
    let g = fit(ui, &label, egui::FontId::proportional(11.0), color, max - 14.0);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 20.0), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    ui.painter().rect_filled(r, CornerRadius::same(10), if resp.hovered() || open { t.hover } else { t.panel_darker });
    let border = if color == t.warning { t.warning } else { t.divider };
    ui.painter().rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, border), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, color);
    let status = app.agent.auth.status.clone();
    let tip = match &status {
        Some(s) => {
            let mut lines = vec![s.label.clone()];
            lines.extend(s.email.clone());
            lines.extend(s.detail.clone());
            lines.join("\n")
        }
        None => format!("{}: {}", kind.label(), tl!("how it signs in")),
    };
    let resp = resp.on_hover_text(tip);
    egui::Popup::menu(&resp).width(250.0).show(|ui| account_menu(app, ui));
}

/// The badge's menu.
fn account_menu(app: &mut SplinxApp, ui: &mut Ui) {
    use super::signin::Badge;
    let t = Tokens::get(ui.ctx());
    ui.spacing_mut().item_spacing.y = 2.0;
    let kind = app.ui.agent.agent;
    menu_title(ui, kind.label());
    let badge = app.agent.auth.badge(app.agent.auth_needed);
    let line = match &badge {
        Badge::SignedIn { label, email } => format!("{label}{}", email.as_ref().map(|e| format!(" · {e}")).unwrap_or_default()),
        Badge::ApiKey(d) => format!("{}{}", tl!("API key"), d.as_ref().map(|d| format!(" · {d}")).unwrap_or_default()),
        Badge::SignedOut => tl!("Not signed in").to_string(),
        Badge::Checking => tl!("Checking…").to_string(),
        Badge::Unknown => tl!("The agent doesn't say who is signed in").to_string(),
    };
    ui.add(egui::Label::new(RichText::new(line).size(11.5).color(t.text_dim)).wrap());
    ui.add_space(4.0);
    let signed_in = matches!(badge, Badge::SignedIn { .. });
    let label = if signed_in { tl!("Sign in again") } else { tl!(super::signin::sign_in_label(kind)) };
    if menu_row(ui, "lock-open", label, false) {
        crate::menus::invoke(app, "agent.signIn", json!({}));
        ui.close();
    }
    if (signed_in || app.agent.auth.logout) && menu_row(ui, "x", "Sign out", false) {
        crate::menus::invoke(app, "agent.signOut", json!({}));
        ui.close();
    }
    if !kind.key_vars().is_empty() {
        ui.separator();
        let account = app.ui.agent.account();
        let (a, k) = kind.account_labels();
        if menu_row(ui, "lock", "Use my account", account == super::Account::Subscription) {
            crate::menus::invoke(app, "agent.account", json!({"mode": "account"}));
            ui.close();
        }
        let resp_key = menu_row(ui, "settings", "Use API key", account == super::Account::ApiKey);
        if resp_key {
            crate::menus::invoke(app, "agent.account", json!({"mode": "apiKey"}));
            ui.close();
        }
        let present = super::signin::key_present(kind);
        let note = if account == super::Account::ApiKey && !present {
            format!("{} {}", kind.key_vars().join(" / "), tl!("isn't set in Splinx's environment"))
        } else if account == super::Account::ApiKey {
            format!("{} {}", tl!("Uses the key in"), kind.key_vars().join(" / "))
        } else {
            format!("{} {a}; {k}: {}", tl!("Signs in with the"), kind.key_vars().join(" / "))
        };
        ui.add(egui::Label::new(RichText::new(note).size(10.5).color(t.text_disabled)).wrap());
    }
}

/// The model the picker shows: the one chosen for this agent, else the session's first.
fn model_name(app: &SplinxApp) -> Option<String> {
    let chosen = app.ui.agent.models.get(app.ui.agent.agent.id());
    let opts = &app.agent.options;
    chosen.and_then(|c| opts.iter().find(|o| &o.id == c)).or(opts.first()).map(|o| o.name.clone())
}

/// The agent and model picker: the agent's mark and name, the model, a chevron.
fn picker(app: &mut SplinxApp, ui: &mut Ui, badge: f32) {
    let t = Tokens::get(ui.ctx());
    let kind = app.ui.agent.agent;
    // Room left of the three header buttons; the model gives way first (ellipsized, then left
    // out), the agent's name only when even it doesn't fit.
    let room = (ui.available_width() - 5.0 * 32.0 - 8.0 - badge).max(80.0);
    let fixed = 8.0 + 20.0 + 8.0 + 24.0;
    let name_font = theme::semibold(13.0);
    let model_font = egui::FontId::proportional(12.0);
    let name = fit(ui, kind.label(), name_font, t.text_strong, room - fixed);
    let left = room - fixed - name.size().x - 8.0;
    let model = model_name(app).filter(|_| left >= 48.0).map(|m| fit(ui, &m, model_font, t.text_dim, left));
    let model_w = model.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(fixed + name.size().x + model_w, 30.0), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || open {
        ui.painter().rect_filled(rect, CornerRadius::same(8), t.hover);
    }
    let mark = Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(18.0, 18.0));
    brand::paint_mark(ui, kind, mark, 1.0);
    let mut x = mark.right() + 9.0;
    let name_w = name.size().x;
    ui.painter().galley(egui::pos2(x, rect.center().y - name.size().y / 2.0), name, t.text_strong);
    x += name_w + 8.0;
    if let Some(m) = model {
        ui.painter().galley(egui::pos2(x, rect.center().y - m.size().y / 2.0), m, t.text_dim);
    }
    icons::paint(ui, "chevron-down", Rect::from_center_size(rect.right_center() - vec2(12.0, 0.0), vec2(12.0, 12.0)), t.text_dim);
    let resp = resp.on_hover_text(tl!("Choose the agent and its model"));
    egui::Popup::menu(&resp).width(290.0).show(|ui| picker_menu(app, ui));
}

/// `text` laid out on one line, ellipsized to at most `width` points.
fn fit(ui: &Ui, text: &str, font: egui::FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

/// A dim, spaced-out section title of the picker.
fn menu_title(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(4.0);
    ui.label(RichText::new(tl!(text).to_uppercase()).size(10.5).color(t.text_dim));
    ui.add_space(2.0);
}

fn picker_menu(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.spacing_mut().item_spacing.y = 2.0;
    menu_title(ui, "Agent");
    for kind in AgentKind::ALL {
        let selected = app.ui.agent.agent == kind;
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        if resp.hovered() || selected {
            ui.painter().rect_filled(row, CornerRadius::same(8), if selected { t.row_selected } else { t.hover });
        }
        let mark = Rect::from_center_size(row.left_center() + vec2(20.0, 0.0), vec2(22.0, 22.0));
        brand::paint_mark(ui, kind, mark, if selected || resp.hovered() { 1.0 } else { 0.85 });
        ui.painter().text(
            egui::pos2(mark.right() + 10.0, row.center().y - 8.0),
            egui::Align2::LEFT_CENTER,
            kind.label(),
            theme::semibold(13.0),
            t.text_strong,
        );
        ui.painter().text(
            egui::pos2(mark.right() + 10.0, row.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            tl!(kind.blurb()),
            egui::FontId::proportional(11.5),
            t.text_dim,
        );
        if selected {
            icons::paint(ui, "check", Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), vec2(14.0, 14.0)), t.accent);
        }
        if resp.clicked() && !selected {
            if kind == AgentKind::Custom && app.ui.agent.custom_command.is_empty() {
                // Choose it; the command field below asks for the command.
                app.ui.agent.agent = kind;
                app.agent.options.clear();
            } else {
                crate::menus::invoke(app, "agent.use", json!({"agent": kind.id()}));
            }
        }
    }
    if app.ui.agent.agent == AgentKind::Custom {
        ui.add_space(4.0);
        let mut cmd = app.ui.agent.custom_command.clone();
        let r = ui.add(
            egui::TextEdit::singleline(&mut cmd)
                .desired_width(f32::INFINITY)
                .font(theme::mono(12.0))
                .hint_text(RichText::new(tl!("Command, e.g. my-agent --acp")).color(t.text_disabled)),
        );
        if r.changed() {
            app.ui.agent.custom_command = cmd;
        }
    }
    ui.add_space(6.0);
    ui.separator();
    menu_title(ui, "Model");
    if app.agent.options.is_empty() {
        ui.label(RichText::new(tl!("The agent lists its models once it has started.")).size(11.5).color(t.text_dim));
    } else {
        let current = app.ui.agent.models.get(app.ui.agent.agent.id()).cloned().or_else(|| app.agent.options.first().map(|o| o.id.clone()));
        let options = app.agent.options.clone();
        for o in options {
            let selected = current.as_deref() == Some(o.id.as_str());
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
            }
            ui.painter().text(
                row.left_center() + vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &o.name,
                egui::FontId::proportional(12.5),
                t.text_strong,
            );
            if selected {
                icons::paint(ui, "check", Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), vec2(13.0, 13.0)), t.accent);
            }
            let resp = match &o.description {
                Some(d) => resp.on_hover_text(d),
                None => resp,
            };
            if resp.clicked() {
                crate::menus::invoke(app, "agent.model", json!({"model": o.id}));
            }
        }
    }
    let kind = app.ui.agent.agent;
    if !kind.key_vars().is_empty() {
        ui.add_space(6.0);
        ui.separator();
        menu_title(ui, "Sign in with");
        let (a, k) = kind.account_labels();
        for (account, label) in [(super::Account::Subscription, a), (super::Account::ApiKey, k)] {
            let selected = app.ui.agent.account() == account;
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
            }
            ui.painter().text(
                row.left_center() + vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                tl!(label),
                egui::FontId::proportional(12.5),
                t.text_strong,
            );
            if selected {
                icons::paint(ui, "check", Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), vec2(13.0, 13.0)), t.accent);
            }
            if resp.clicked() && !selected {
                crate::menus::invoke(app, "agent.account", json!({"mode": account.id()}));
            }
        }
    }
    let modes = app.agent.connection.as_ref().map(|c| (c.modes.clone(), c.mode.clone())).filter(|(m, _)| !m.is_empty());
    if let Some((modes, current)) = modes {
        ui.add_space(6.0);
        ui.separator();
        menu_title(ui, "Mode");
        for (id, mode_name) in modes {
            let selected = current.as_deref() == Some(id.as_str());
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
            }
            ui.painter().text(
                row.left_center() + vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &mode_name,
                egui::FontId::proportional(12.5),
                t.text_strong,
            );
            if selected {
                icons::paint(ui, "check", Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), vec2(13.0, 13.0)), t.accent);
            }
            if resp.clicked() && !selected {
                crate::menus::invoke(app, "agent.mode", json!({"mode": id}));
            }
        }
    }
    if app.ui.agent.agent != AgentKind::Custom {
        node_setting(app, ui);
    }
    ui.add_space(4.0);
}

/// The picker's Settings: where npx is, for when Splinx doesn't find Node.js on its own.
fn node_setting(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(6.0);
    ui.separator();
    menu_title(ui, "Settings");
    ui.label(RichText::new(tl!("Node.js (npx) path")).size(12.0).color(t.text_strong));
    let mut path = app.ui.agent.node_path.clone();
    let r = ui.add(
        egui::TextEdit::singleline(&mut path)
            .desired_width(f32::INFINITY)
            .font(theme::mono(12.0))
            .hint_text(RichText::new(tl!("Optional, found automatically")).color(t.text_disabled)),
    );
    if r.changed() {
        app.ui.agent.node_path = path.trim().to_string();
        // The adapter starts through npx: the next message starts it again.
        super::session::disconnect(app);
    }
    let (text, color) = if app.ui.agent.node_path.is_empty() {
        (tl!("Only needed when Node.js isn't found (nvm, fnm, Volta, asdf, mise, n and Homebrew are looked in)").to_string(), t.text_dim)
    } else {
        match splinx_engine::search_path::tool_at(&app.ui.agent.node_path, "npx") {
            Ok(npx) => (format!("{} {}", tl!("Uses"), npx.display()), t.text_dim),
            Err(e) => (e, t.error),
        }
    };
    ui.label(RichText::new(text).size(11.0).color(color));
}

/// The chat, scrolled to its end as messages arrive.
fn chat(app: &mut SplinxApp, ui: &mut Ui) {
    if app.agent.entries.is_empty() {
        empty_state(app, ui);
        return;
    }
    let t = Tokens::get(ui.ctx());
    let scroll_to_end = std::mem::take(&mut app.agent.scroll_to_end);
    if std::mem::take(&mut app.agent.focus_card) {
        // A question card arrived: its keys work at once.
        ui.memory_mut(|m| m.surrender_focus(egui::Id::new("agent-input")));
    }

    let kind = app.ui.agent.agent;
    let name = kind.label();
    let mut actions = vec![];
    let mut toggled_groups = vec![];
    let groups = super::activity::groups(&app.agent.entries, app.agent.busy.is_some());
    let chat = app.agent.chat_gen;
    let ctx = ui.ctx().clone();
    let rows = super::activity::rows(&app.agent.entries, &groups, &app.agent.activity, |g, open| {
        ctx.animate_bool_with_time(egui::Id::new(("agent-group", chat, g.start)), open, super::activity::ANIMATION)
    });
    egui::ScrollArea::vertical().id_salt("agent-chat").stick_to_bottom(true).auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
        let origin = ui.max_rect().top();
        // Rows this far outside the view are skipped (their measured height kept).
        let near = egui::Rangef::new(viewport.min.y - 600.0, viewport.max.y + 600.0);
        egui::Frame::NONE.inner_margin(Margin { left: 14, right: 14, top: 12, bottom: 14 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let mut prev_agentish = false;
            let typesetter = app.session.typesetter.clone();
            let cwd = super::working_dir(app);
            let rt = &mut app.agent;
            let waiting: std::collections::HashSet<String> = rt
                .entries
                .iter()
                .filter_map(|e| match e {
                    Entry::Permission { tool, answer: None, .. } => Some(tool.clone()),
                    _ => None,
                })
                .collect();
            let account = app.ui.agent.account();
            // the latest entry, an answer (or the changes card after it), with the agent idle: its suggestions show
            let (suggest_at, suggestions) = match view::suggestions(&rt.entries) {
                Some((i, steps)) if rt.busy.is_none() => (Some(i), steps),
                _ => (None, vec![]),
            };
            let live = rt.busy.is_some();
            // the pictures turns made: found again only when the chat changes
            let sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (rt.entries.len(), live, rt.chat_gen).hash(&mut h);
                if let Some(Entry::Agent { text }) = rt.entries.last() {
                    text.len().hash(&mut h);
                }
                h.finish()
            };
            if rt.media.0 != sig {
                rt.media = (sig, super::media::of_turns(&rt.entries, &cwd));
            }
            let mut env = md_view::Env {
                suggest_at,
                suggestions: &suggestions,
                live,
                media: &rt.media.1,
                actions: &mut actions,
                math: &mut rt.math,
                typesetter: &typesetter,
                waiting: &waiting,
                account,
                signing: rt.auth.signing.as_deref(),
            };
            let width = ui.available_width();
            rt.heights.resize(rt.entries.len(), (0, 0.0));
            let last = rt.entries.len().saturating_sub(1);
            let spacing = ui.spacing().item_spacing.y;
            for row in &rows {
                match *row {
                    super::activity::Row::Entry(i) => {
                        let Some(e) = rt.entries.get(i) else { continue };
                        // Off screen and measured at this width with this content: only its space.
                        let sig = view::signature(e, prev_agentish, width);
                        let top = ui.cursor().top() - origin;
                        let (known, h) = rt.heights.get(i).copied().unwrap_or((0, 0.0));
                        if known == sig && i != last && h > 0.0 && !near.intersects(egui::Rangef::new(top, top + h)) {
                            ui.add_space(h);
                        } else {
                            let y0 = ui.cursor().top();
                            // each entry in its own id scope: its widgets keep their ids (a text selection holds) whatever
                            // appears or goes above it
                            ui.push_id(("agent-entry", i), |ui| view::entry(ui, i, e, kind, name, prev_agentish, &mut rt.md, &mut env));
                            if let Some(slot) = rt.heights.get_mut(i) {
                                *slot = (sig, ui.cursor().top() - y0);
                            }
                        }
                        prev_agentish = !matches!(e, Entry::User { .. } | Entry::Notice { .. } | Entry::Shell(_));
                    }
                    super::activity::Row::Summary { group, open } => {
                        let top = ui.cursor().top() - origin;
                        let h = super::activity::SUMMARY_H + if prev_agentish { 0.0 } else { 24.0 };
                        if !near.intersects(egui::Rangef::new(top, top + h)) && prev_agentish {
                            ui.add_space(super::activity::SUMMARY_H);
                        } else {
                            if !prev_agentish {
                                view::agent_label(ui, kind, name);
                            }
                            let summary = super::activity::summarize(rt.entries.get(group.start..group.end).unwrap_or_default());
                            if super::activity::draw_summary(ui, &summary, open) {
                                toggled_groups.push((group.start, !open));
                            }
                        }
                        prev_agentish = true;
                    }
                    super::activity::Row::Animating { group, t: f } => {
                        // The whole group in a clipped area that grows or shrinks; the scroll area
                        // keeps the newest message in view.
                        let members = rt.entries.get(group.start..group.end).unwrap_or_default();
                        let estimate = rt
                            .group_heights
                            .get(&group.start)
                            .copied()
                            .unwrap_or_else(|| (group.start..group.end).map(|i| rt.heights.get(i).map_or(0.0, |s| s.1) + spacing).sum::<f32>());
                        let min = ui.cursor().min;
                        let shown = (estimate * f).max(0.0);
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(Rect::from_min_size(min, vec2(width, f32::INFINITY)))
                                .layout(Layout::top_down(Align::Min)),
                        );
                        child.spacing_mut().item_spacing.y = spacing;
                        child.set_clip_rect(child.clip_rect().intersect(Rect::from_min_size(min, vec2(width + 4.0, shown))));
                        for (k, e) in members.iter().enumerate() {
                            view::entry(&mut child, group.start + k, e, kind, name, true, &mut rt.md, &mut env);
                        }
                        let full = child.min_rect().height() + spacing;
                        rt.group_heights.insert(group.start, full);
                        ui.allocate_exact_size(vec2(width, (full * f - spacing).max(0.0)), Sense::hover());
                        ui.ctx().request_repaint();
                        prev_agentish = true;
                    }
                }
            }
            if let Some(since) = app.agent.busy {
                if !prev_agentish {
                    ui.add_space(2.0);
                }
                let asking = app.agent.entries.iter().any(|e| matches!(e, Entry::Question(c) if c.is_open()));
                thinking(ui, since, asking, &t);
            }
        });
        if scroll_to_end {
            ui.scroll_to_cursor(Some(Align::BOTTOM));
        }
    });
    for (start, open) in toggled_groups {
        crate::menus::invoke(app, "agent.group", json!({"index": start, "open": open}));
    }
    for a in actions {
        match a {
            view::Action::Toggle(i) => match app.agent.entries.get_mut(i) {
                Some(Entry::Tool(tool)) => tool.open = !tool.open,
                Some(Entry::Thought { open, .. }) => *open = !*open,
                Some(Entry::Shell(b)) => b.open = !b.open,
                Some(Entry::Palette(p)) => p.open = !p.open,
                _ => {}
            },
            view::Action::Answer { request, option, name } => {
                crate::menus::invoke(app, "agent.permission", json!({"request": request, "option": option, "name": name}));
            }
            view::Action::OpenUrl(url) => app.open_url(&url),
            view::Action::Preview(path) => app.agent.preview = Some(path),
            view::Action::Rewind { index, resend } => {
                if let Err(e) = app.run("agent.rewind", json!({"index": index, "resend": resend})) {
                    app.status(e);
                }
            }
            view::Action::Command(cmd, params) => {
                if let Err(e) = app.run(cmd, params) {
                    app.status(e);
                }
            }
            view::Action::Branch(index) => {
                if let Err(e) = app.run("agent.branch", json!({"index": index})) {
                    app.status(e);
                }
            }
            view::Action::ShellStop(id) => {
                crate::menus::invoke(app, "agent.shell.stop", json!({"id": id}));
            }
            view::Action::ShellAttach(i) => {
                if let Some(Entry::Shell(b)) = app.agent.entries.get_mut(i) {
                    b.attach = !b.attach;
                }
            }
            view::Action::Question(i, act) => {
                let id = match app.agent.entries.get_mut(i) {
                    Some(Entry::Question(c)) => {
                        c.apply(&act);
                        c.id
                    }
                    _ => continue,
                };
                match act {
                    super::question::CardAction::Submit => crate::menus::invoke(app, "agent.answer", json!({"id": id})),
                    super::question::CardAction::Skip => crate::menus::invoke(app, "agent.answer", json!({"id": id, "skip": true})),
                    _ => {}
                }
            }
            view::Action::SignIn(act) => {
                use super::signin::CardAction;
                match act {
                    CardAction::SignIn => crate::menus::invoke(app, "agent.signIn", json!({})),
                    CardAction::UseKey | CardAction::UseAccount => {
                        let mode = if act == CardAction::UseKey { "apiKey" } else { "account" };
                        crate::menus::invoke(app, "agent.account", json!({"mode": mode}));
                        crate::menus::invoke(app, "agent.retry", json!({}));
                    }
                    CardAction::Retry => crate::menus::invoke(app, "agent.retry", json!({})),
                    CardAction::Terminal => crate::menus::invoke(app, "agent.signIn", json!({"terminal": true})),
                    CardAction::Cancel => crate::menus::invoke(app, "agent.signIn", json!({"cancel": true})),
                }
            }
            view::Action::Copy(text) => {
                ui.ctx().copy_text(text);
                app.ui.status = tl!("Copied").to_string();
            }
        }
    }
}

/// "Thinking" with three pulsing dots while the agent works.
fn thinking(ui: &mut Ui, since: f64, asking: bool, t: &Tokens) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let time = ui.input(|i| i.time);
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 16.0), Sense::hover());
        for k in 0..3 {
            let phase = (time * 3.0 - f64::from(k) * 0.5).sin() * 0.5 + 0.5;
            let c = egui::pos2(r.left() + 5.0 + k as f32 * 8.0, r.center().y);
            ui.painter().circle_filled(c, 2.6, t.text_dim.gamma_multiply(0.35 + 0.65 * phase as f32));
        }
        let secs = ((crate::now_ms() - since) / 1000.0).max(0.0);
        let label = if asking {
            tl!("Waiting for your answer").to_string()
        } else if secs >= 5.0 {
            format!("{} · {secs:.0} s", tl!("Thinking"))
        } else {
            tl!("Thinking").to_string()
        };
        ui.label(RichText::new(label).size(12.0).color(t.text_dim));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    });
}

/// What an empty chat shows: the agent's logo, what the panel is for and its keys.
fn empty_state(app: &SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let area = ui.available_rect_before_wrap();
    let top = area.top() + (area.height() * 0.26).max(24.0);
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(area.left() + 24.0, top), area.max - vec2(24.0, 0.0))));
    child.vertical_centered(|ui| {
        brand::hero(ui, app.ui.agent.agent);
        ui.add_space(16.0);
        ui.label(RichText::new(tl!("Ask about your artwork")).font(theme::semibold(14.0)).color(t.text_strong));
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(RichText::new(tl!("The agent can read the document and, with your approval, change it.")).size(12.0).color(t.text_dim))
                .wrap(),
        );
        ui.add_space(14.0);
        for (key, what) in [("@", "attaches the document, selection or script"), ("!", "runs a shell command"), ("⌘ Enter", "sends")] {
            ui.horizontal(|ui| {
                let label = format!("{key}  {}", tl!(what));
                let galley = ui.painter().layout_no_wrap(label, egui::FontId::proportional(11.5), t.text_dim);
                let pad = ((ui.available_width() - galley.size().x) / 2.0).max(0.0);
                ui.add_space(pad);
                let (r, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(r.min, galley, t.text_dim);
            });
        }
    });
}

/// Over the input, before anything is sent: "Not signed in · Sign in" when the agent says nobody
/// is, or what a sign-in under way waits for (with Cancel).
fn sign_in_banner(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let signing = app.agent.auth.signing.clone();
    let signed_out = app.agent.auth.badge(app.agent.auth_needed) == super::signin::Badge::SignedOut;
    // The chat's sign-in card already says it.
    let card = matches!(app.agent.entries.last(), Some(Entry::SignIn { resolved: false, .. }));
    if signing.is_none() && (!signed_out || card) {
        return;
    }
    let kind = app.ui.agent.agent;
    let mut action = None;
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, if signing.is_some() { t.divider } else { t.warning }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 18.0), Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (label, act) = if signing.is_some() { (tl!("Cancel"), "cancel") } else { (tl!("Sign in"), "signIn") };
                let link = ui.add(egui::Label::new(RichText::new(label).size(11.5).color(t.accent).strong()).sense(Sense::click()));
                if link.clicked() {
                    action = Some(act);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                    match &signing {
                        Some(_) => view::spinner(ui, r.center(), 4.5, t.accent),
                        None => icons::paint(ui, "lock", r, t.warning),
                    }
                    let text = signing.clone().unwrap_or_else(|| format!("{} {}", kind.label(), tl!("isn't signed in")));
                    let resp = ui.add(egui::Label::new(RichText::new(&text).size(11.5).color(t.text)).truncate());
                    resp.on_hover_text(text);
                });
            });
        });
    ui.add_space(6.0);
    match action {
        Some("cancel") => crate::menus::invoke(app, "agent.signIn", json!({"cancel": true})),
        Some(_) => crate::menus::invoke(app, "agent.signIn", json!({})),
        None => {}
    }
}

/// The input box: multiline, ⌘↩ sends, ↑ / ↓ walk the sent messages, Esc leaves it.
fn composer(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let input_id = egui::Id::new("agent-input");
    let had_focus = ui.memory(|m| m.has_focus(input_id));
    let mut send = false;
    if had_focus {
        ui.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::Enter) {
                send = true;
            }
        });
        let single_line = !app.agent.input.contains('\n');
        let walking = app.agent.input.is_empty() || app.agent.history_pos.is_some();
        if single_line && walking {
            let up = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
            let down = !up && app.agent.history_pos.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
            if (up || down)
                && let Some(text) = app.agent.walk_history(&app.ui.agent.history, up)
            {
                app.agent.input = text;
                move_cursor_to_end(ui, input_id, &app.agent.input);
            }
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            ui.memory_mut(|m| m.surrender_focus(input_id));
        }
    }
    let focused = had_focus || app.agent.focus_input;
    // the slash picker (above the input as it was last drawn) takes ↑ ↓ ↵ Tab Esc before the input does
    if let Some(r) = app.agent.input_rect {
        super::slash::picker(app, ui, r, had_focus);
    }
    if std::mem::take(&mut app.agent.slash_end_cursor) {
        move_cursor_to_end(ui, input_id, &app.agent.input);
    }
    if std::mem::take(&mut app.agent.slash_send) {
        send = true;
    }
    sign_in_banner(app, ui);
    queued_strip(app, ui);
    super::plan::strip(app, ui);
    super::voice::strip(app, ui);
    let code_mode = super::signin::login_input(app).is_some() && !app.agent.input.trim_start().starts_with('!');
    let shell_mode = app.agent.input.trim_start().starts_with('!');
    let attached = super::shell::attached(app);
    if attached > 0 || shell_mode {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (icon, text) = if shell_mode {
                ("square-terminal", format!("{} {}", tl!("Runs in"), super::short_dir(&super::working_dir(app))))
            } else if attached == 1 {
                ("square-terminal", tl!("1 command output goes with your message").to_string())
            } else {
                ("square-terminal", format!("{attached} {}", tl!("command outputs go with your message")))
            };
            let (r, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
            icons::paint(ui, icon, r, if shell_mode { t.warning } else { t.text_dim });
            ui.label(RichText::new(text).size(11.5).color(t.text_dim));
        });
        ui.add_space(4.0);
    }
    let border = match (shell_mode, focused) {
        _ if code_mode => t.accent,
        (true, _) => t.warning,
        (false, true) => t.accent,
        _ => t.input_border,
    };
    let frame = egui::Frame::NONE.fill(t.input).stroke(Stroke::new(1.0, border)).corner_radius(CornerRadius::same(10)).inner_margin(Margin {
        left: 10,
        right: 6,
        top: 8,
        bottom: 6,
    });
    // a picture on the clipboard pasted into the input is attached (text pastes as text)
    if had_focus
        && ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, egui::Event::Paste(_)) || matches!(e, egui::Event::Key { key: Key::V, pressed: true, modifiers, .. } if modifiers.command)
            })
        })
    {
        super::attach::paste(app);
    }
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        super::attach::tray(app, ui);
        egui::ScrollArea::vertical().id_salt("agent-input-scroll").max_height(INPUT_MAX).auto_shrink([false, true]).show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut app.agent.input)
                .id(input_id)
                .frame(egui::Frame::NONE)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .font(egui::FontId::proportional(TEXT))
                .text_color(t.text_strong)
                .hint_text(
                    RichText::new(if code_mode {
                        tl!("Paste the code from the sign-in page, then ⌘ Enter")
                    } else {
                        tl!("Ask the agent…  / commands · @ context · ! shell")
                    })
                    .color(t.text_disabled),
                );
            let resp = ui.add(edit);
            if resp.changed() {
                app.agent.history_pos = None;
            }
        });
        if std::mem::take(&mut app.agent.focus_input) {
            ui.memory_mut(|m| m.request_focus(input_id));
        }
        ui.add_space(4.0);
        // The buttons at the right take their room first; the folder and the chips get what is
        // left, and the chips wrap onto another row rather than run under the buttons.
        let row = ui.available_rect_before_wrap();
        let mut right = ui.new_child(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(row.min, vec2(row.width(), 28.0))).layout(Layout::right_to_left(Align::Center)),
        );
        right.spacing_mut().item_spacing.x = 6.0;
        let can_send = !app.agent.input.trim().is_empty() || !app.agent.files.is_empty();
        if app.agent.busy.is_some() {
            if stop_button(&mut right).clicked() {
                crate::menus::invoke(app, "agent.stop", json!({}));
            }
        } else if send_button(&mut right, can_send).clicked() && can_send {
            send = true;
        }
        super::voice::mic_button(app, &mut right);
        super::meter::ring(app, &mut right);
        super::voice::speak_button(app, &mut right);
        let buttons = right.min_rect();
        let left_rect = Rect::from_min_max(row.min, egui::pos2((buttons.left() - 10.0).max(row.left()), row.top() + 28.0));
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(left_rect).layout(Layout::left_to_right(Align::Center).with_main_wrap(true)));
        left.spacing_mut().item_spacing = vec2(6.0, 4.0);
        let held = app.agent.chips.clone();
        let chips_w: f32 = held.iter().map(|c| held_chip_width(&left, *c) + 6.0).sum();
        working_dir_chip(app, &mut left, chips_w);
        context_button(app, &mut left);
        super::point::button(app, &mut left);
        for c in held {
            if held_chip(&mut left, c).clicked() {
                crate::menus::invoke(app, "agent.attach", json!({"what": c.id(), "on": false}));
            }
        }
        ui.advance_cursor_after_rect(left.min_rect().union(buttons));
    });
    app.agent.input_rect = Some(shown.response.rect);
    app.agent.focused = ui.memory(|m| m.has_focus(input_id));
    if send && (!app.agent.input.trim().is_empty() || !app.agent.files.is_empty()) {
        crate::menus::invoke(app, "agent.send", json!({}));
        app.agent.focus_input = true;
    } else if send && let Some(card) = super::question::open_card(&mut app.agent.entries).filter(|c| c.can_submit()) {
        // ⌘↵ in an empty input answers the open question card.
        let id = card.id;
        crate::menus::invoke(app, "agent.answer", json!({"id": id}));
    }
}

/// Messages sent while the agent was answering: pending until its turn ends, each with ✕ to take
/// it back into the input.
fn queued_strip(app: &mut SplinxApp, ui: &mut Ui) {
    if app.agent.queued.is_empty() {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let mut take = None;
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin { left: 10, right: 6, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (k, q) in app.agent.queued.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tl!("Pending")).font(theme::semibold(11.5)).color(t.text_dim));
                    let line = q.text.lines().next().unwrap_or("");
                    let room = (ui.available_width() - 28.0).max(20.0);
                    ui.allocate_ui_with_layout(vec2(room, 20.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(room);
                        ui.add(egui::Label::new(RichText::new(line).size(11.5).color(t.text_strong)).truncate());
                    });
                    let (x, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                    let x = Rect::from_center_size(x.center(), vec2(12.0, 12.0));
                    icons::paint(ui, "x", x, if resp.hovered() { t.text_strong } else { t.text_dim });
                    if resp.on_hover_text(tl!("Don't send: back to the input")).clicked() {
                        take = Some(k);
                    }
                });
            }
        });
    ui.add_space(6.0);
    if let Some(k) = take {
        let q = app.agent.queued.remove(k);
        let input = std::mem::take(&mut app.agent.input);
        app.agent.input = if input.trim().is_empty() { q.text } else { format!("{}\n\n{input}", q.text) };
        app.agent.focus_input = true;
    }
}

fn move_cursor_to_end(ui: &Ui, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
        let end = egui::text::CCursor::new(text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ui.ctx(), id);
    }
}

/// The round send button (an arrow up).
fn send_button(ui: &mut Ui, enabled: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let fill = match (enabled, resp.hovered()) {
        (true, true) => t.accent,
        (true, false) => t.accent_strong,
        _ => t.button,
    };
    ui.painter().circle_filled(rect.center(), 14.0, fill);
    if !enabled {
        ui.painter().circle_stroke(rect.center(), 13.5, Stroke::new(1.0, t.button_border));
    }
    icons::paint(ui, "arrow-up", Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), if enabled { Color32::WHITE } else { t.text_disabled });
    resp.on_hover_text(tl!("Send (⌘ Enter)"))
}

/// The @ button: a menu of context to attach to the next message.
fn context_button(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), t.hover);
    }
    icons::paint(ui, "at-sign", rect.shrink(4.0), t.icon);
    let resp = resp.on_hover_text(tl!("Attach files, images, a snapshot, or the document, selection or script"));
    egui::Popup::menu(&resp).width(260.0).show(|ui| {
        // files and pictures, and what the canvas shows
        for (icon, title, blurb, which) in [
            ("dt-attach", tl!("Files and images…"), tl!("Screenshots, photos, PDFs, data, code"), 0),
            ("dt-image", tl!("Snapshot of the canvas"), tl!("What you see, as a picture the agent sees"), 1),
        ] {
            let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            if r.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
            }
            icons::paint(ui, icon, Rect::from_center_size(row.left_center() + vec2(16.0, 0.0), vec2(15.0, 15.0)), t.icon);
            ui.painter().text(
                egui::pos2(row.left() + 32.0, row.center().y - 8.0),
                egui::Align2::LEFT_CENTER,
                title,
                theme::semibold(12.5),
                t.text_strong,
            );
            ui.painter().text(
                egui::pos2(row.left() + 32.0, row.center().y + 8.0),
                egui::Align2::LEFT_CENTER,
                blurb,
                egui::FontId::proportional(11.0),
                t.text_dim,
            );
            if r.clicked() {
                if which == 0 {
                    super::attach::pick(app);
                } else if let Err(e) = super::attach::snapshot(app) {
                    app.status(e);
                }
                ui.close();
            }
        }
        ui.separator();
        for c in super::canvas::Chip::ALL {
            let held = app.agent.chips.contains(&c);
            let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            if r.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
            }
            icons::paint(ui, c.icon(), Rect::from_center_size(row.left_center() + vec2(16.0, 0.0), vec2(14.0, 14.0)), t.icon);
            ui.painter().text(
                egui::pos2(row.left() + 32.0, row.center().y - 8.0),
                egui::Align2::LEFT_CENTER,
                format!("@{}", c.id()),
                theme::semibold(12.5),
                t.text_strong,
            );
            ui.painter().text(
                egui::pos2(row.left() + 32.0, row.center().y + 8.0),
                egui::Align2::LEFT_CENTER,
                tl!(c.blurb()),
                egui::FontId::proportional(11.0),
                t.text_dim,
            );
            if held {
                icons::paint(ui, "check", Rect::from_center_size(row.right_center() - vec2(14.0, 0.0), vec2(13.0, 13.0)), t.accent);
            }
            if r.clicked() {
                crate::menus::invoke(app, "agent.attach", json!({"what": c.id()}));
            }
        }
    });
}

/// The width of [`held_chip`] `c`.
fn held_chip_width(ui: &Ui, c: super::canvas::Chip) -> f32 {
    ui.painter().layout_no_wrap(format!("@{}", c.id()), egui::FontId::proportional(11.5), Color32::WHITE).size().x + 40.0
}

/// A chip the next message takes along; a click removes it.
fn held_chip(ui: &mut Ui, c: super::canvas::Chip) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let g = ui.painter().layout_no_wrap(format!("@{}", c.id()), egui::FontId::proportional(11.5), t.accent);
    let (r, resp) = ui.allocate_exact_size(vec2(held_chip_width(ui, c), 22.0), Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(6), if resp.hovered() { t.hover } else { t.tool_active });
    icons::paint(ui, c.icon(), Rect::from_center_size(r.left_center() + vec2(11.0, 0.0), vec2(12.0, 12.0)), t.accent);
    ui.painter().galley(egui::pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, t.accent);
    icons::paint(ui, "x", Rect::from_center_size(r.right_center() - vec2(10.0, 0.0), vec2(10.0, 10.0)), t.text_dim);
    resp.on_hover_text(tl!(c.blurb()))
}

/// The round stop button while the agent works.
fn stop_button(ui: &mut Ui) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    ui.painter().circle_filled(rect.center(), 14.0, if resp.hovered() { t.hover } else { t.button });
    ui.painter().circle_stroke(rect.center(), 13.5, Stroke::new(1.0, t.button_border));
    ui.painter().rect_filled(Rect::from_center_size(rect.center(), vec2(9.0, 9.0)), CornerRadius::same(2), t.text_strong);
    resp.on_hover_text(tl!("Stop"))
}

/// The working folder as a chip; clicking it picks another one. `after`: the width of the chips
/// that follow it on the row.
fn working_dir_chip(app: &mut SplinxApp, ui: &mut Ui, after: f32) {
    let t = Tokens::get(ui.ctx());
    let dir = super::working_dir(app);
    let short = super::short_dir(&dir);
    // the room the row leaves it (the context and point buttons take about 60 points, then the chips): a shorter
    // name, or the icon alone
    let room = ui.available_width() - 60.0 - after - 26.0;
    let chars = (room / 6.3).floor().clamp(0.0, 28.0) as usize;
    let label = if chars < 6 { String::new() } else { elide_start(&short, chars) };
    let galley = ui.painter().layout_no_wrap(label, egui::FontId::proportional(11.5), t.text_dim);
    let w = if galley.size().x > 0.0 { galley.size().x + 26.0 } else { 24.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), t.hover);
    }
    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, t.divider), StrokeKind::Inside);
    icons::paint(ui, "sx-folder", Rect::from_center_size(rect.left_center() + vec2(11.0, 0.0), vec2(12.0, 12.0)), t.icon);
    ui.painter().galley(egui::pos2(rect.left() + 20.0, rect.center().y - galley.size().y / 2.0), galley, t.text_dim);
    let can_pick = app.services.pick_folder.is_some();
    let tip = if can_pick { format!("{dir}\n{}", tl!("Click to choose the working folder")) } else { dir.clone() };
    let resp = resp.on_hover_text(tip);
    if app.ui.agent.working_dir.is_some() {
        resp.context_menu(|ui| {
            if ui.button(tl!("Use the Agent Workspace")).clicked() {
                app.ui.agent.working_dir = None;
                ui.close();
            }
        });
    }
    if resp.clicked()
        && let Some(pick) = app.services.pick_folder.as_mut()
        && let Some(folder) = pick()
    {
        app.ui.agent.working_dir = Some(folder);
    }
}

/// `s` with its start replaced by `…` to keep at most `max` characters (paths keep their end).
pub fn elide_start(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let tail: String = s.chars().skip(n + 1 - max).collect();
    format!("…{tail}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use super::*;

    #[test]
    fn long_paths_keep_their_end() {
        assert_eq!(elide_start("~/a", 28), "~/a");
        let e = elide_start("/Users/someone/projects/very/deep/folder", 12);
        assert_eq!(e.chars().count(), 12);
        assert!(e.starts_with('…') && e.ends_with("folder"));
    }

    /// Frames of a headless app with the panel open, docked or floating, light and dark: it lays
    /// out without panicking and claims the window's right edge when docked.
    #[test]
    fn the_panel_lays_out_docked_and_floating() {
        let ctx = egui::Context::default();
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("agent.panel", json!({"on": true})).unwrap();
        app.run("agent.send", json!({"text": "Make the circle **blue**"})).unwrap();
        app.agent.push(Entry::Agent { text: "Done: the circle is blue now.".into() });
        for floating in [false, true] {
            app.ui.agent.floating = floating;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))), ..Default::default() };
                ctx.run_ui(input, |ui| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                })
                .textures_delta
                .clear();
            }
        }
        assert!(app.ui.status.is_empty(), "{}", app.ui.status);
    }

    /// A message sent while the agent answers shows as pending above the input; no answer shows
    /// a raw suggestions comment, even two that ran together in a saved chat.
    #[test]
    fn a_pending_message_shows_above_the_input() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("agent.panel", json!({"on": true})).unwrap();
        app.agent.push(Entry::User { text: "Make it blue".into(), chips: vec![] });
        app.agent.push(Entry::Agent { text: "Blue now.\n<!-- next: Add a legend -->And a star.\n<!-- next: Fill it -->".into() });
        app.agent.busy = Some(crate::now_ms());
        app.agent.queued.push(super::super::transcript::Queued { text: "Now draw a star".into(), chips: vec![], parts: vec![] });
        let mut texts = vec![];
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            });
            out.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, f32)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos.y)),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            texts.clear();
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        let y = |label: &str| texts.iter().find(|(t, _)| t == label).map(|(_, y)| *y);
        let pending = y("Pending").expect("the pending strip shows");
        assert!(y("Now draw a star").is_some_and(|m| (m - pending).abs() < 8.0), "{texts:?}");
        assert!(texts.iter().all(|(t, _)| !t.contains("<!--") && !t.contains("next:")), "{texts:?}");
        assert!(texts.iter().any(|(t, _)| t.contains("And a star.")), "{texts:?}");
    }

    /// A turn that changed the document ends with its changes card: the answer's suggested next
    /// steps show under the card.
    #[test]
    fn suggestions_show_under_the_changes_card() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("agent.panel", json!({"on": true})).unwrap();
        app.agent.push(Entry::User { text: "Make the line orange".into(), chips: vec![] });
        app.agent.push(Entry::Agent { text: "Done: the line is orange.\n\n<!-- next: Add error bars | Export as PDF -->".into() });
        app.agent.push(Entry::Changes { id: 1, docs: vec!["Untitled-1".into()], undone: false });
        let mut texts = vec![];
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            });
            out.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, f32)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos.y)),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            texts.clear();
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        let y = |label: &str| texts.iter().find(|(t, _)| t == label).map(|(_, y)| *y);
        let chip = y("Add error bars").expect("the suggestions show");
        let card = y("Compare").expect("the changes card shows");
        assert!(chip > card, "under the card: {chip} vs {card}");
    }

    /// An answer's text is selected by dragging across it, and Copy (⌘C, or Edit › Copy) copies that text rather
    /// than the selected objects.
    #[test]
    fn dragging_across_an_answer_selects_it_and_copy_copies_the_text() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("agent.panel", json!({"on": true})).unwrap();
        app.agent.push(Entry::User { text: "What is a learning curve?".into(), chips: vec![] });
        app.agent.push(Entry::Agent { text: "A learning curve shows how performance improves with practice.".into() });
        let frame = |app: &mut SplinxApp, events: Vec<egui::Event>| {
            let mut input =
                egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 900.0))), events, ..Default::default() };
            // as the app's runner does: injected events join the frame
            app.raw_input_hook(&mut input);
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            });
            out.textures_delta.clear();
            let mut texts = vec![];
            fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size()))),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
            let copied: Vec<String> = out
                .platform_output
                .commands
                .iter()
                .filter_map(|c| match c {
                    egui::OutputCommand::CopyText(t) => Some(t.clone()),
                    _ => None,
                })
                .collect();
            (texts, copied)
        };
        for _ in 0..4 {
            frame(&mut app, vec![]);
        }
        let (texts, _) = frame(&mut app, vec![]);
        let r = texts.iter().find(|(t, _)| t.starts_with("A learning curve")).map(|(_, r)| *r).expect("the answer is drawn");
        let (from, to) = (r.left_center() + vec2(1.0, 0.0), r.right_center() - vec2(1.0, 0.0));
        let b = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(&mut app, vec![egui::Event::PointerMoved(from)]);
        frame(&mut app, vec![b(from, true)]);
        for k in 1..=6 {
            frame(&mut app, vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0))]);
        }
        frame(&mut app, vec![b(to, false)]);
        frame(&mut app, vec![]);
        assert!(app.text_selected, "the drag selected text");
        // ⌘C: the text, not the objects
        let (_, copied) = frame(&mut app, vec![egui::Event::Copy]);
        assert!(copied.iter().any(|t| t.contains("learning curve shows")), "{copied:?}");
        // Edit › Copy from the menu does the same
        crate::menus::invoke(&mut app, "edit.copy", json!({}));
        let (_, copied) = frame(&mut app, vec![]);
        assert!(copied.iter().any(|t| t.contains("learning curve shows")), "{copied:?}");
    }

    /// The card in a real frame: its keys move, pick and submit (the canvas never sees them).
    #[test]
    fn a_question_card_takes_its_keys() {
        let ctx = egui::Context::default();
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("agent.demo", json!({"questions": true})).unwrap();
        app.agent.busy = None;
        let frame = |app: &mut SplinxApp, events: Vec<egui::Event>| {
            let input =
                egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 900.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            })
            .textures_delta
            .clear();
        };
        let key = |key: Key, modifiers: Modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let card = |app: &SplinxApp| match app.agent.entries.last() {
            Some(Entry::Question(c)) => c.as_ref().clone(),
            _ => panic!("no card"),
        };
        assert_eq!(card(&app).focus, 1);
        // ↓ ↓ moves to "Other…" of the first question… ↑ back to Blueprint, Space picks it.
        frame(&mut app, vec![key(Key::ArrowDown, Modifiers::NONE), key(Key::ArrowUp, Modifiers::NONE)]);
        frame(&mut app, vec![key(Key::ArrowDown, Modifiers::NONE), key(Key::Space, Modifiers::NONE)]);
        assert_eq!(card(&app).items[0].picked, [false, false, true]);
        // 2 picks the second option of the focused question.
        frame(&mut app, vec![key(Key::Num1, Modifiers::NONE)]);
        assert_eq!(card(&app).items[0].picked, [true, false, false]);
        frame(&mut app, vec![key(Key::Enter, Modifiers::COMMAND)]);
        let c = card(&app);
        assert_eq!(c.state, crate::agent::question::State::Answered, "{c:?}");
        assert_eq!(c.summary.as_deref(), Some("Style: Clean geometric (Recommended) · Extras: The formula a² + b² = c², Area labels"));
        for _ in 0..2 {
            frame(&mut app, vec![]);
        }
        assert!(app.ui.status.is_empty(), "{}", app.ui.status);
    }

    /// A long chat whose tool calls fold into groups: hidden entries are never laid out, the ones
    /// that need the user (a failed call) are, and Expand All opens the groups with a short
    /// animation, after which their entries are measured too.
    #[test]
    fn activity_groups_fold_and_open_in_the_virtualized_chat() {
        let ctx = egui::Context::default();
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("agent.panel", json!({"on": true})).unwrap();
        for i in 0..30 {
            app.agent.push(Entry::User { text: format!("Step {i}"), chips: vec![] });
            for k in 0..4 {
                let status = if i == 29 && k == 1 { "failed" } else { "completed" };
                app.agent.push(Entry::Tool(crate::agent::transcript::Tool {
                    id: format!("t{i}-{k}"),
                    title: format!("Run step {i}.{k}"),
                    kind: "execute".into(),
                    status: status.into(),
                    output: Some("ok\n".repeat(3)),
                    open: true,
                    ..Default::default()
                }));
            }
            app.agent.push(Entry::Agent { text: format!("Done with step {i}.") });
        }
        let mut time = 0.0;
        let mut frame = |app: &mut SplinxApp| {
            time += 0.05;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            })
            .textures_delta
            .clear();
        };
        for _ in 0..4 {
            frame(&mut app);
        }
        let n = app.agent.entries.len();
        let last_group = (n - 5)..(n - 1);
        let measured = |app: &SplinxApp, i: usize| app.agent.heights.get(i).is_some_and(|h| h.1 > 0.0);
        let status = app.run("agent.status", json!({})).unwrap();
        assert_eq!(status["activity"]["groups"].as_array().unwrap().len(), 30);
        assert_eq!(status["activity"]["groups"][29]["summary"], "4 tool calls · 1 failed");
        assert_eq!(status["activity"]["groups"][29]["open"], false);
        let failed = last_group.start + 1;
        assert!(measured(&app, failed), "the failed call stays visible");
        assert!(last_group.clone().filter(|&i| i != failed).all(|i| !measured(&app, i)), "folded calls are never laid out");
        assert!(measured(&app, n - 1), "the answer after them is");
        // Expand All: the groups open over a few frames, then their entries are measured.
        app.run("agent.expandAll", json!({"on": true})).unwrap();
        frame(&mut app);
        assert!(app.agent.group_heights.contains_key(&last_group.start), "animating: the whole group in a clipped area");
        for _ in 0..8 {
            frame(&mut app);
        }
        assert!(last_group.clone().all(|i| measured(&app, i)), "{:?}", app.agent.heights.get(last_group.clone()));
        // A click on the row folds one group back (the command the row runs).
        let v = app.run("agent.group", json!({"index": last_group.start + 2})).unwrap();
        assert_eq!(v, json!({"start": last_group.start, "open": false}));
        assert!(app.run("agent.group", json!({"index": 0})).is_err(), "a user message isn't activity");
        for _ in 0..8 {
            frame(&mut app);
        }
        assert!(app.ui.status.is_empty(), "{}", app.ui.status);
    }

    /// Previews of the panel at three widths, dark and light, rendered without a window (the
    /// screen may be locked): `SPLINX_PREVIEW_DIR=dir cargo test -p splinx-ui-egui previews --
    /// --ignored` writes `agent-<state>-<theme>-<width>.png` there (`SPLINX_PREVIEW_ONLY=state`:
    /// that state alone).
    #[test]
    #[ignore = "writes preview images; needs a GPU adapter"]
    fn previews() {
        let Ok(dir) = std::env::var("SPLINX_PREVIEW_DIR") else { return };
        type Setup = fn(&mut SplinxApp);
        let only = std::env::var("SPLINX_PREVIEW_ONLY").ok();
        let states: [(&str, Setup); 11] = [
            ("plan", |app| {
                app.agent.push(Entry::User { text: "Turn the results into a poster for the lab meeting".into(), chips: vec![] });
                app.agent.push(Entry::Plan(vec![
                    ("Read the results plot and the bar chart".into(), "completed".into()),
                    ("Lay out an A0 poster with three columns".into(), "completed".into()),
                    ("Place the two figures with captions".into(), "in_progress".into()),
                    ("Write the title block and the take-home message".into(), "pending".into()),
                    ("Check spacing and export a PDF".into(), "pending".into()),
                ]));
                app.agent.busy = Some(crate::now_ms());
                app.agent.usage = Some((61_000, 200_000));
            }),
            ("attachments", |app| {
                let asset = |p: &str| format!("{}/../../{p}", env!("CARGO_MANIFEST_DIR"));
                app.agent.push(Entry::User {
                    text: "Make the chart look like this screenshot, and use the colours of the second one".into(),
                    chips: vec![
                        format!("file:{}", asset("docs/images/deck-view.png")),
                        format!("file:{}", asset("docs/images/trace-landscape.png")),
                        format!("file:{}", asset("ROADMAP.md")),
                    ],
                });
                app.agent.push(Entry::Agent {
                    text: "The screenshot uses a **two-panel layout** with a muted grid and one accent. I'll take the landscape's blues for the series and keep the labels in ink.".into(),
                });
                app.agent.files = vec![asset("docs/images/app-tube.png"), asset("docs/images/app-curl3d.png"), asset("README.md")];
            }),
            ("palette", |app| {
                use crate::agent::palette::{PaletteCard, STANFORD};
                app.agent.push(Entry::User { text: "Use Stanford's colours for the deck".into(), chips: vec![] });
                app.agent.push(Entry::Agent {
                    text: "Adjusted for contrast:\n\n- primary (title, main): #8C1515 → #CD564C for 4.5:1 contrast on #1C0907\n- accent2: #4D4F53 → #5E6064 for 3:1 contrast on #1C0907\n\n| Role | Hex |\n|---|---|\n| main | `#CD564C` |\n| grid | #442320 |\n".into(),
                });
                app.agent.push(Entry::Palette(Box::new(PaletteCard {
                    tool: "t1".into(),
                    name: "Stanford".into(),
                    mode: "dark".into(),
                    markdown: STANFORD.into(),
                    brand: vec![("Cardinal Red".into(), "#8C1515".into()), ("Cool Grey".into(), "#4D4F53".into())],
                    open: false,
                    ..Default::default()
                })));
            }),
            ("activity", |app| {
                app.run("agent.demo", json!({"activity": true})).unwrap();
            }),
            ("signin", |app| {
                app.agent.auth.status =
                    Some(splinx_agent::AuthStatus { kind: "none".into(), label: "Not logged in".into(), email: None, detail: None });
                app.agent.push(Entry::User { text: "Make a poster".into(), chips: vec![] });
                crate::agent::signin::show_card(&mut app.agent, crate::agent::AgentKind::Claude);
            }),
            ("signing", |app| {
                app.agent.push(Entry::User { text: "Make a poster".into(), chips: vec![] });
                crate::agent::signin::show_card(&mut app.agent, crate::agent::AgentKind::Claude);
                let mut term = crate::agent::ansi::Term::default();
                term.feed(b"Opening browser to sign in\xe2\x80\xa6\r\nIf the browser didn't open, visit: https://claude.com/cai/oauth/authorize?code=true&client_id=example\r\nPaste code here if prompted > ");
                app.agent.push(Entry::Shell(Box::new(crate::agent::shell::ShellBlock {
                    id: 1,
                    command: "Sign in with Claude — Claude Subscription".into(),
                    cwd: "~".into(),
                    term,
                    running: true,
                    exit: None,
                    open: true,
                    attach: false,
                    login: true,
                    urls: vec!["https://claude.com/cai/oauth/authorize?code=true&client_id=example".into()],
                })));
                app.agent.auth.signing = Some("Finish signing in in your browser; paste a code here if it asks for one".into());
            }),
            ("signedin", |app| {
                app.agent.auth.status = Some(splinx_agent::AuthStatus {
                    kind: "account".into(),
                    label: "Claude Max".into(),
                    email: Some("you@example.org".into()),
                    detail: None,
                });
                app.agent.push(Entry::User { text: "Make a poster".into(), chips: vec![] });
                app.agent.push(Entry::Notice { text: "Signed in to Claude Code".into(), error: false });
                app.agent.push(Entry::Notice { text: "Sending your message again…".into(), error: false });
                app.agent.push(Entry::Agent { text: "Here is a first layout for the poster.".into() });
            }),
            ("questions", |app| {
                app.run("agent.demo", json!({"questions": true})).unwrap();
            }),
            ("demo", |app| {
                app.run("agent.demo", json!({})).unwrap();
            }),
            ("empty", |app| {
                app.run("agent.use", json!({"agent": "claude"})).unwrap();
            }),
            ("codex", |app| {
                app.run("agent.use", json!({"agent": "codex"})).unwrap();
            }),
        ];
        for (name, setup) in states {
            if only.as_deref().is_some_and(|o| o != name) {
                continue;
            }
            for dark in [true, false] {
                for width in [280.0, 360.0, 520.0] {
                    let mut app = SplinxApp::new(Session::new(), Default::default());
                    app.run("agent.panel", json!({"on": true})).unwrap();
                    setup(&mut app);
                    app.agent.busy = app.agent.busy.map(|_| crate::now_ms() - 12_000.0);
                    let mut styled = false;
                    let mut harness =
                        egui_kittest::Harness::builder().with_size(vec2(width, 900.0)).with_pixels_per_point(2.0).wgpu().build_ui_state(
                            move |ui, app: &mut SplinxApp| {
                                let ctx = ui.ctx().clone();
                                if !styled {
                                    crate::theme::install_fonts(&ctx);
                                    egui_extras::install_image_loaders(&ctx);
                                    styled = true;
                                    // The fonts take effect from the next frame.
                                    return;
                                }
                                crate::theme::apply(&ctx, dark);
                                let t = Tokens::get(&ctx);
                                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| contents(app, ui));
                            },
                            app,
                        );
                    harness.run_steps(6);
                    // Formulas typeset on worker threads: give them a moment.
                    for _ in 0..40 {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        harness.run_steps(1);
                    }
                    let image = harness.render().unwrap();
                    let theme = if dark { "dark" } else { "light" };
                    image.save(format!("{dir}/agent-{name}-{theme}-{width}.png")).unwrap();
                }
            }
        }
    }

    /// Frame time with a long chat (500 rounds: messages, Markdown answers with code, tool
    /// cards): `cargo test -p splinx-ui-egui --release long_chat_frame_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement; run it in release"]
    fn long_chat_frame_time() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("agent.panel", json!({"on": true})).unwrap();
        for i in 0..500 {
            app.agent.push(Entry::User { text: format!("Question {i}: make the {i}th circle blue and explain"), chips: vec![] });
            app.agent.push(Entry::Agent { text: format!("## Step {i}\n\nSome **bold** text, a [link](https://example.org) and `code`.\n\n- one\n- two\n\n```python\nx = {i}\nprint(x * 2)\n```\n") });
            let mut tool = crate::agent::transcript::Tool {
                id: format!("t{i}"),
                title: format!("Edit file {i}"),
                kind: "edit".into(),
                status: "completed".into(),
                ..Default::default()
            };
            tool.set_diffs(vec![(format!("f{i}.py"), Some("a\nb\n".into()), "a\nc\n".into())]);
            app.agent.push(Entry::Tool(tool));
        }
        let mut times = vec![];
        for frame in 0..60 {
            let input = egui::RawInput {
                time: Some(frame as f64 / 60.0),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0))),
                ..Default::default()
            };
            let t0 = std::time::Instant::now();
            ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            })
            .textures_delta
            .clear();
            times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        times.drain(..10);
        times.sort_by(|a, b| a.total_cmp(b));
        let median = times[times.len() / 2];
        let worst = times[times.len() - 1];
        println!("long chat (1500 entries, tool calls folded): median frame {median:.2} ms, worst {worst:.2} ms");
        app.run("agent.expandAll", json!({"on": true})).unwrap();
        let mut times = vec![];
        for frame in 60..120 {
            let input = egui::RawInput {
                time: Some(frame as f64 / 60.0),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0))),
                ..Default::default()
            };
            let t0 = std::time::Instant::now();
            ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            })
            .textures_delta
            .clear();
            times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        times.drain(..20);
        times.sort_by(|a, b| a.total_cmp(b));
        println!("long chat (1500 entries, all expanded): median frame {:.2} ms, worst {:.2} ms", times[times.len() / 2], times[times.len() - 1]);
    }

    /// At the panel's default width, the context chips stay clear of the buttons at the right
    /// (speaker, meter ring, microphone, send): they wrap onto a row of their own.
    #[test]
    fn context_chips_stay_clear_of_the_buttons() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 40, "height": 30})).unwrap();
        app.run("agent.panel", json!({"on": true})).unwrap();
        for what in ["selection", "document"] {
            crate::menus::invoke(&mut app, "agent.attach", json!({"what": what}));
        }
        assert_eq!(app.agent.chips.len(), 2);
        let mut texts = vec![];
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            });
            out.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size()))),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            texts.clear();
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        let input = app.agent.input_rect.expect("the composer");
        // speaker 26 + meter 22 + microphone 28 + send 28, 6 apart, inside the composer's margin
        let buttons_left = input.right() - 12.0 - (26.0 + 22.0 + 28.0 + 28.0 + 18.0);
        for chip in ["@selection", "@document"] {
            let r = texts.iter().find(|(t, _)| t == chip).map(|(_, r)| *r).unwrap_or_else(|| panic!("{chip} shows"));
            assert!(r.right() + 14.0 < buttons_left, "{chip} at {r:?}, the buttons from {buttons_left}");
        }
    }
}
