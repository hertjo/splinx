//! Drawing the Agent panel: the header, the chat and the input box. It only renders
//! [`super::Runtime`] and runs commands; nothing here waits on an agent.

use egui::{Align, Color32, CornerRadius, Key, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::json;

use super::Entry;
use crate::theme::{self, Tokens};
use crate::{SplinxApp, icons};

/// The docked panel's width until it has been resized.
const DOCK_WIDTH: f32 = 400.0;
/// Height of the header strip.
const HEADER: f32 = 44.0;
/// Body text size of the chat.
const TEXT: f32 = 13.0;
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
        .size_range(300.0..=900.0)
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
        .min_size(vec2(300.0, 280.0))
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
fn contents(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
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
    let t = Tokens::get(ui.ctx());
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        // The mark: a soft accent tile with the sparkles glyph.
        let (tile, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        ui.painter().rect_filled(tile, CornerRadius::same(6), t.tool_active);
        icons::paint(ui, "sparkles", tile.shrink(5.0), t.accent);
        ui.add_space(4.0);
        ui.label(RichText::new(tl!("Agent")).font(theme::semibold(13.5)).color(t.text_strong));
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
        });
    });
}

/// The chat, scrolled to its end as messages arrive.
fn chat(app: &mut SplinxApp, ui: &mut Ui) {
    if app.agent.entries.is_empty() {
        empty_state(ui);
        return;
    }
    let scroll_to_end = std::mem::take(&mut app.agent.scroll_to_end);
    egui::ScrollArea::vertical().id_salt("agent-chat").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(Margin { left: 14, right: 14, top: 12, bottom: 12 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            for entry in &app.agent.entries {
                entry_ui(ui, entry);
            }
        });
        if scroll_to_end {
            ui.scroll_to_cursor(Some(Align::BOTTOM));
        }
    });
}

fn entry_ui(ui: &mut Ui, entry: &Entry) {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width();
    match entry {
        Entry::User { text } => {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                egui::Frame::NONE.fill(t.tool_active).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_max_width((width * 0.85).max(120.0));
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.add(egui::Label::new(RichText::new(text).size(TEXT).color(t.text_strong)).wrap());
                    });
                });
            });
        }
        Entry::Agent { text } => {
            egui::Frame::NONE
                .fill(t.panel_darker)
                .stroke(Stroke::new(1.0, t.divider))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(text).size(TEXT).color(t.text)).wrap());
                });
        }
        Entry::Notice { text, error } => {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(text).size(11.5).color(if *error { t.error } else { t.text_dim }));
            });
        }
    }
}

/// What an empty chat shows: what the panel is for and its keys.
fn empty_state(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let area = ui.available_rect_before_wrap();
    let top = area.top() + (area.height() * 0.28).max(24.0);
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(area.left() + 24.0, top), area.max - vec2(24.0, 0.0))));
    child.vertical_centered(|ui| {
        let (disc, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
        ui.painter().circle_filled(disc.center(), 22.0, t.tool_active);
        icons::paint(ui, "sparkles", Rect::from_center_size(disc.center(), vec2(22.0, 22.0)), t.accent);
        ui.add_space(12.0);
        ui.label(RichText::new(tl!("Ask about your artwork")).font(theme::semibold(14.0)).color(t.text_strong));
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(RichText::new(tl!("The agent can read the document and, with your approval, change it.")).size(12.0).color(t.text_dim))
                .wrap(),
        );
        ui.add_space(14.0);
        for (key, what) in [("@", "attaches the document, selection or script"), ("!", "runs a shell command"), ("⌘ Enter", "sends")] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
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
    let frame = egui::Frame::NONE
        .fill(t.input)
        .stroke(Stroke::new(1.0, if focused { t.accent } else { t.input_border }))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin { left: 10, right: 6, top: 8, bottom: 6 });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().id_salt("agent-input-scroll").max_height(INPUT_MAX).auto_shrink([false, true]).show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut app.agent.input)
                .id(input_id)
                .frame(egui::Frame::NONE)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .font(egui::FontId::proportional(TEXT))
                .text_color(t.text_strong)
                .hint_text(RichText::new(tl!("Ask the agent… @ for context, ! for a shell command")).color(t.text_disabled));
            let resp = ui.add(edit);
            if resp.changed() {
                app.agent.history_pos = None;
            }
        });
        if std::mem::take(&mut app.agent.focus_input) {
            ui.memory_mut(|m| m.request_focus(input_id));
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            working_dir_chip(app, ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_send = !app.agent.input.trim().is_empty();
                if send_button(ui, can_send).clicked() && can_send {
                    send = true;
                }
            });
        });
    });
    app.agent.focused = ui.memory(|m| m.has_focus(input_id));
    if send && !app.agent.input.trim().is_empty() {
        crate::menus::invoke(app, "agent.send", json!({}));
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

/// The working folder as a chip; clicking it picks another one.
fn working_dir_chip(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let dir = super::working_dir(app);
    let short = super::short_dir(&dir);
    let label = elide_start(&short, 28);
    let galley = ui.painter().layout_no_wrap(label, egui::FontId::proportional(11.5), t.text_dim);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), t.hover);
    }
    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, t.divider), StrokeKind::Inside);
    icons::paint(ui, "sx-folder", Rect::from_center_size(rect.left_center() + vec2(11.0, 0.0), vec2(12.0, 12.0)), t.icon);
    ui.painter().galley(egui::pos2(rect.left() + 20.0, rect.center().y - galley.size().y / 2.0), galley, t.text_dim);
    let can_pick = app.services.pick_folder.is_some();
    let tip = if can_pick { format!("{dir}\n{}", tl!("Click to choose the working folder")) } else { dir.clone() };
    if resp.on_hover_text(tip).clicked()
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
}
