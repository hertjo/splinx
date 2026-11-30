//! Drawing the chat's entries: bubbles, the agent's answers with code blocks, reasoning, tool-call
//! cards with diffs, plans and permission requests.

use egui::{Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, vec2};

use super::md_view::{self, MdCache};
use super::transcript::{Entry, Tool};
use super::{AgentKind, brand};
use crate::theme::{self, Tokens};
use crate::{code_editor, icons};

/// Body text size of the chat.
pub const TEXT: f32 = 13.0;

/// What a click in an entry asks for.
pub enum Action {
    /// Open or close entry `i` (a tool card, the reasoning).
    Toggle(usize),
    /// Answer permission request `request` with option `option` (its name for the record).
    Answer { request: u64, option: String, name: String },
    /// Copy text to the clipboard.
    Copy(String),
    /// Open a link from an answer.
    OpenUrl(String),
    /// Stop `!command` block `id`.
    ShellStop(u64),
    /// Send entry `i`'s command output with the next message, or not.
    ShellAttach(usize),
    /// A click on the sign-in card.
    SignIn(super::signin::CardAction),
    /// A click in question card entry `i`.
    Question(usize, super::question::CardAction),
    /// Open an attached picture large.
    Preview(String),
    /// Take the chat back to before message `index` (or the message answer `index` answers): ask it again
    /// (`resend`), or put it back in the input to edit.
    Rewind { index: usize, resend: bool },
    /// A new chat with the conversation up to entry `index`.
    Branch(usize),
    /// Run a panel command (the changes card's Compare, Undo, Redo).
    Command(&'static str, serde_json::Value),
}

/// While the pointer is over a message (`r`, its bubble), its tools float on its top edge: Copy (the whole message as
/// written), and for a conversation Edit (yours only), Retry and Branch. Text can also be selected by dragging, and
/// ⌘C copies that.
fn message_tools(ui: &mut Ui, r: Rect, i: usize, text: &str, mine: bool, env: &mut md_view::Env) {
    let id = (i, mine);
    let copied_at = ui.ctx().data(|d| d.get_temp::<f64>(egui::Id::new(("agent-copied", id))));
    let now = ui.input(|i| i.time);
    let fresh = copied_at.is_some_and(|at| now - at < 1.4);
    let tools: &[(&str, &str)] = if mine {
        &[("copy", "Copy"), ("pencil", "Edit"), ("rotate-ccw", "Retry"), ("git-branch", "Branch from here")]
    } else {
        &[("copy", "Copy"), ("rotate-ccw", "Retry"), ("git-branch", "Branch from here")]
    };
    let (bw, gap) = (26.0, 2.0);
    let w = tools.len() as f32 * bw + (tools.len() - 1) as f32 * gap + 8.0;
    // on the top edge, at the end the message is aligned to
    let x = r.right() - w - 10.0;
    let bar = Rect::from_min_size(egui::pos2(x.max(r.left()), r.top() - 24.0), vec2(w, 30.0));
    let near = ui.rect_contains_pointer(r.union(bar).expand(4.0));
    if !near && !fresh {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let p = ui.painter();
    p.add(
        egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(if t.dark { 90 } else { 28 }) }
            .as_shape(bar, CornerRadius::same(9)),
    );
    p.rect_filled(bar, CornerRadius::same(9), t.panel);
    p.rect_stroke(bar, CornerRadius::same(9), Stroke::new(1.0, t.divider), StrokeKind::Inside);
    for (k, (icon, tip)) in tools.iter().enumerate() {
        let b = Rect::from_min_size(egui::pos2(bar.left() + 4.0 + k as f32 * (bw + gap), bar.top() + 2.0), vec2(bw, bw));
        let resp = ui.interact(b, ui.id().with(("msg-tool", id, k)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(b, CornerRadius::same(7), t.hover);
        }
        let (icon, tint) = if *icon == "copy" && fresh { ("check", t.accent) } else { (*icon, if resp.hovered() { t.text_strong } else { t.icon }) };
        crate::icons::paint(ui, icon, Rect::from_center_size(b.center(), vec2(14.0, 14.0)), tint);
        if resp.on_hover_text(tl!(tip)).clicked() {
            match tools[k].0 {
                "copy" => {
                    env.actions.push(Action::Copy(text.to_string()));
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("agent-copied", id)), now));
                }
                "pencil" => env.actions.push(Action::Rewind { index: i, resend: false }),
                "rotate-ccw" => env.actions.push(Action::Rewind { index: i, resend: true }),
                _ => env.actions.push(Action::Branch(i)),
            }
        }
    }
    if fresh {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }
}

/// A spinning arc (work under way); asks for a frame soon, not every frame.
pub fn spinner(ui: &Ui, center: egui::Pos2, radius: f32, color: Color32) {
    let time = ui.input(|i| i.time);
    let start = (time * 5.0) % std::f64::consts::TAU;
    let points: Vec<egui::Pos2> = (0..=16)
        .map(|k| {
            let a = start + f64::from(k) / 16.0 * 4.5;
            center + radius * vec2(a.cos() as f32, a.sin() as f32)
        })
        .collect();
    ui.painter().add(egui::Shape::line(points, Stroke::new(1.6, color)));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// The agent's avatar and name over its answer.
pub fn agent_label(ui: &mut Ui, kind: AgentKind, name: &str) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        brand::paint_mark(ui, kind, r, 1.0);
        ui.label(RichText::new(name).font(theme::semibold(11.5)).color(t.text_dim));
    });
}

#[allow(clippy::too_many_arguments)]
pub fn entry(ui: &mut Ui, i: usize, e: &Entry, kind: AgentKind, name: &str, prev_agentish: bool, md: &mut MdCache, env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width();
    match e {
        Entry::User { text, chips } => {
            ui.add_space(4.0);
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                let files: Vec<&str> = chips.iter().filter_map(|c| c.strip_prefix(super::attach::CHIP)).collect();
                let context: Vec<&String> = chips.iter().filter(|c| !c.starts_with(super::attach::CHIP)).collect();
                if !files.is_empty()
                    && let Some(p) = super::attach::in_message(ui, &files, width)
                {
                    env.actions.push(Action::Preview(p));
                }
                if !context.is_empty() {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            for c in context.iter().rev() {
                                chip_label(ui, c);
                            }
                        });
                    });
                }
                if text.trim().is_empty() {
                    return;
                }
                let bubble = egui::Frame::NONE
                    .fill(t.tool_active)
                    .corner_radius(CornerRadius { nw: 14, ne: 14, sw: 14, se: 4 })
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_max_width((width * 0.85).max(120.0));
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.add(egui::Label::new(RichText::new(text).size(TEXT).color(t.text_strong)).wrap().selectable(true));
                        });
                    })
                    .response;
                message_tools(ui, bubble.rect, i, text, true, env);
            });
        }
        Entry::Agent { text } => {
            // the suggestions comment never shows ([`super::suggest`])
            // the plan and suggestions comments never show ([`super::plan`], [`super::suggest`])
            let (unplanned, _) = super::plan::split(text);
            let (body, steps) = super::suggest::split(&unplanned);
            let body: &str = &body;
            if body.trim().is_empty() {
                return;
            }
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            let bubble = egui::Frame::NONE
                .fill(t.panel_darker)
                .stroke(Stroke::new(1.0, t.divider))
                .corner_radius(CornerRadius { nw: 4, ne: 14, sw: 14, se: 14 })
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    message(ui, i, body, md, env);
                })
                .response;
            message_tools(ui, bubble.rect, i, body, false, env);
            if let Some(pics) = env.media.get(&i) {
                let (open, place) = super::media::gallery(ui, pics);
                if let Some(p) = open {
                    env.actions.push(Action::Preview(p));
                }
                if let Some(p) = place {
                    env.actions.push(Action::Command("agent.placeMedia", serde_json::json!({"path": p})));
                }
            }
            if env.suggest_at == Some(i)
                && !steps.is_empty()
                && let Some(s) = super::suggest::chips(ui, &steps)
            {
                env.actions.push(Action::Command("agent.send", serde_json::json!({"text": s})));
            }
        }
        Entry::Thought { text, open } => {
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            let resp = disclosure(ui, if *open { "chevron-down" } else { "chevron-right" }, tl!("Thought"), t.text_dim);
            if resp.clicked() {
                env.actions.push(Action::Toggle(i));
            }
            if *open {
                egui::Frame::NONE.inner_margin(Margin { left: 20, right: 4, top: 0, bottom: 2 }).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(12.0).italics().color(t.text_dim)).wrap().selectable(true));
                });
            }
        }
        Entry::Tool(tool) => {
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            let waiting = env.waiting.contains(&tool.id);
            tool_card(ui, i, tool, waiting, env.actions);
        }
        Entry::Plan(steps) => {
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            super::plan::card(ui, steps, env.live);
        }
        Entry::Permission { request, title, kind: tool_kind, resource, detail, choices, answer, .. } => {
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            let border = if answer.is_some() { t.divider } else { t.accent };
            card(ui, border, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    icons::paint(
                        ui,
                        if answer.is_some() { tool_icon(tool_kind) } else { "lock" },
                        r,
                        if answer.is_some() { t.text_dim } else { t.warning },
                    );
                    let q = if answer.is_some() { tl!("Permission") } else { tl!("Allow the agent to do this?") };
                    ui.label(RichText::new(q).font(theme::semibold(12.5)).color(t.text_strong));
                });
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(super::canvas::display_title(title)).size(12.5).color(t.text)).wrap());
                if !resource.is_empty() {
                    ui.add_space(4.0);
                    code_box(ui, None, resource, false, i, env.actions);
                }
                if let Some(d) = detail {
                    ui.add_space(4.0);
                    let shown: String = d.lines().take(8).collect::<Vec<_>>().join("\n");
                    if d.starts_with("The agent's reason:") || d.starts_with("Permissions:") {
                        ui.add(egui::Label::new(RichText::new(shown).size(12.0).color(t.text_dim)).wrap());
                    } else {
                        code_box(ui, None, &shown, false, i, env.actions);
                    }
                }
                ui.add_space(8.0);
                match answer {
                    Some(a) => {
                        let denied = a.starts_with("Denied");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (r, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                            icons::paint(ui, if denied { "x" } else { "check" }, r, if denied { t.error } else { t.diff_added });
                            ui.label(RichText::new(a).size(12.0).color(t.text_dim));
                        });
                    }
                    None => {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            for c in choices {
                                let primary = c.kind == "allow_once";
                                let danger = c.kind.starts_with("reject");
                                let label = super::transcript::choice_label(&c.kind, &c.name);
                                if pill(ui, &label, primary, danger).on_hover_text(&c.name).clicked() {
                                    env.actions.push(Action::Answer { request: *request, option: c.id.clone(), name: c.name.clone() });
                                }
                            }
                        });
                    }
                }
            });
        }
        Entry::Question(c) => {
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            super::question::draw(ui, i, c, env.actions);
        }
        Entry::Palette(c) => {
            if !prev_agentish {
                agent_label(ui, kind, name);
            }
            super::palette::draw(ui, i, c, md, env);
        }
        Entry::SignIn { agent, resolved } => super::signin::draw(ui, *agent, env.account, *resolved, env.signing, env.actions),
        Entry::Shell(b) => super::shell::draw(ui, i, b, env.actions),
        Entry::Changes { id, docs, undone } => {
            if let Some((cmd, params)) = super::changes::card(ui, *id, docs, *undone) {
                env.actions.push(Action::Command(cmd, params));
            }
            // the answer before it suggested next steps: they show under the card, the turn's end
            if env.suggest_at == Some(i)
                && !env.suggestions.is_empty()
                && let Some(s) = super::suggest::chips(ui, env.suggestions)
            {
                env.actions.push(Action::Command("agent.send", serde_json::json!({"text": s})));
            }
        }
        Entry::Notice { text, error } => {
            ui.vertical_centered(|ui| {
                ui.add(egui::Label::new(RichText::new(text).size(11.5).color(if *error { t.error } else { t.text_dim })).wrap().selectable(true));
            });
        }
    }
}

/// Where the latest answer's suggested next steps show, and the steps: the answer itself when it
/// is the last entry, else the changes card that follows it (a turn that changed the document).
pub fn suggestions(entries: &[Entry]) -> Option<(usize, Vec<String>)> {
    let last = entries.len().checked_sub(1)?;
    let answer = entries.iter().rev().find(|e| !matches!(e, Entry::Changes { .. }))?;
    let Entry::Agent { text } = answer else { return None };
    let (unplanned, _) = super::plan::split(text);
    Some((last, super::suggest::split(&unplanned).1))
}

/// A small `@chip` tag (the context a message took along).
pub fn chip_label(ui: &mut Ui, id: &str) {
    let t = Tokens::get(ui.ctx());
    let icon = super::canvas::Chip::from_id(id).map_or("at-sign", |c| c.icon());
    let g = ui.painter().layout_no_wrap(format!("@{id}"), egui::FontId::proportional(11.0), t.text_dim);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 20.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(6), t.panel_darker);
    ui.painter().rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, t.divider), egui::StrokeKind::Inside);
    icons::paint(ui, icon, Rect::from_center_size(r.left_center() + vec2(10.0, 0.0), vec2(11.0, 11.0)), t.icon);
    ui.painter().galley(egui::pos2(r.left() + 19.0, r.center().y - g.size().y / 2.0), g, t.text_dim);
}

/// What an entry's height depends on (its content, whether it is open, the width, whether the
/// agent's name heads it), hashed: a change means it must be measured again.
pub fn signature(e: &Entry, prev_agentish: bool, width: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (width.to_bits(), prev_agentish).hash(&mut h);
    match e {
        Entry::User { text, chips } => (0u8, text.len(), chips.len()).hash(&mut h),
        Entry::Agent { text } => (1u8, text.len()).hash(&mut h),
        Entry::Thought { text, open } => (2u8, text.len(), open).hash(&mut h),
        Entry::Tool(t) => {
            (3u8, &t.title, &t.status, t.open, t.input.as_ref().map(String::len), t.output.as_ref().map(String::len), t.diffs.len()).hash(&mut h)
        }
        Entry::Plan(steps) => (4u8, steps).hash(&mut h),
        Entry::Permission { answer, title, .. } => (5u8, answer, title.len()).hash(&mut h),
        Entry::Shell(b) => (6u8, b.term.len(), b.running, b.open, b.attach, b.exit.is_some()).hash(&mut h),
        Entry::Notice { text, .. } => (7u8, text.len()).hash(&mut h),
        Entry::Changes { id, undone, docs } => (11u8, id, undone, docs.len()).hash(&mut h),
        Entry::SignIn { resolved, .. } => (9u8, resolved).hash(&mut h),
        Entry::Palette(c) => (10u8, &c.card, c.markdown.len(), c.open).hash(&mut h),
        Entry::Question(c) => {
            (8u8, c.state, c.focus, c.summary.as_ref().map(String::len), c.message.len()).hash(&mut h);
            for it in &c.items {
                (&it.picked, it.other_on, it.other.len(), it.question.text.len()).hash(&mut h);
            }
        }
    }
    h.finish()
}

/// A bordered card filling the width.
fn card(ui: &mut Ui, border: Color32, add: impl FnOnce(&mut Ui)) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// A small chevron and a label that opens or closes something.
fn disclosure(ui: &mut Ui, chevron: &str, label: &str, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), color);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 20.0), Sense::click());
    icons::paint(ui, chevron, Rect::from_center_size(r.left_center() + vec2(7.0, 0.0), vec2(12.0, 12.0)), color);
    ui.painter().galley(egui::pos2(r.left() + 18.0, r.center().y - galley.size().y / 2.0), galley, color);
    resp
}

/// A rounded button of the permission card.
fn pill(ui: &mut Ui, label: &str, primary: bool, danger: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(12.0), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let (fill, fg) = if primary {
        (if resp.hovered() { t.accent } else { t.accent_strong }, Color32::WHITE)
    } else {
        (if resp.hovered() { t.hover } else { t.button }, if danger { t.error } else { t.text_strong })
    };
    ui.painter().rect_filled(rect, CornerRadius::same(13), fill);
    if !primary {
        ui.painter().rect_stroke(rect, CornerRadius::same(13), Stroke::new(1.0, t.button_border), StrokeKind::Inside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

/// The icon of a tool's kind.
pub fn tool_icon(kind: &str) -> &'static str {
    match kind {
        "read" => "file-text",
        "edit" => "pencil",
        "delete" => "trash-2",
        "move" => "move",
        "search" => "search",
        "execute" => "square-terminal",
        "think" => "sparkles",
        "fetch" => "globe",
        _ => "settings",
    }
}

fn tool_card(ui: &mut Ui, i: usize, tool: &Tool, waiting: bool, actions: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.divider)).corner_radius(CornerRadius::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(row.shrink(1.0), CornerRadius::same(9), t.hover);
        }
        let status = row.left_center() + vec2(16.0, 0.0);
        match tool.status.as_str() {
            "completed" => icons::paint(ui, "check", Rect::from_center_size(status, vec2(13.0, 13.0)), t.diff_added),
            "failed" => icons::paint(ui, "x", Rect::from_center_size(status, vec2(13.0, 13.0)), t.error),
            _ if waiting => icons::paint(ui, "lock", Rect::from_center_size(status, vec2(12.0, 12.0)), t.warning),
            _ => spinner(ui, status, 5.0, t.accent),
        }
        let icon = if super::canvas::splinx_tool(&tool.title).is_some() { "pen-tool" } else { tool_icon(&tool.kind) };
        icons::paint(ui, icon, Rect::from_center_size(row.left_center() + vec2(36.0, 0.0), vec2(14.0, 14.0)), t.icon);
        let chev = Rect::from_center_size(row.right_center() - vec2(14.0, 0.0), vec2(12.0, 12.0));
        icons::paint(ui, if tool.open { "chevron-down" } else { "chevron-right" }, chev, t.text_dim);
        let mut x_right = chev.left() - 8.0;
        // +n −m for edits.
        if !tool.diffs.is_empty() {
            let (add, rem) = tool.changes;
            for (txt, color) in [(format!("−{rem}"), t.diff_removed), (format!("+{add}"), t.diff_added)] {
                let g = ui.painter().layout_no_wrap(txt, theme::mono(11.5), color);
                x_right -= g.size().x;
                ui.painter().galley(egui::pos2(x_right, row.center().y - g.size().y / 2.0), g, color);
                x_right -= 6.0;
            }
        }
        if waiting {
            let g = ui.painter().layout_no_wrap(tl!("Waiting for approval").to_string(), egui::FontId::proportional(11.5), t.warning);
            x_right -= g.size().x;
            ui.painter().galley(egui::pos2(x_right, row.center().y - g.size().y / 2.0), g, t.warning);
            x_right -= 8.0;
        }
        let title_left = row.left() + 50.0;
        let galley = ui.painter().layout(
            super::canvas::display_title(&tool.title),
            egui::FontId::proportional(12.5),
            t.text_strong,
            (x_right - title_left).max(20.0),
        );
        let clip = Rect::from_min_max(egui::pos2(title_left, row.top()), egui::pos2(x_right.max(title_left), row.bottom()));
        ui.painter().with_clip_rect(clip).galley(egui::pos2(title_left, row.center().y - 8.0), galley, t.text_strong);
        if resp.clicked() {
            actions.push(Action::Toggle(i));
        }
        if !tool.open {
            return;
        }
        egui::Frame::NONE.inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 10 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if let Some(input) = &tool.input {
                code_box(ui, None, input, false, i, actions);
            }
            for (n, ((path, _, _), hunk)) in tool.diffs.iter().zip(&tool.hunks).enumerate() {
                diff_view(ui, path, hunk, i * 1000 + n);
            }
            if let Some(out) = &tool.output {
                code_box(ui, None, out, false, i, actions);
            }
        });
    });
}

/// A file edit as a unified diff: removed lines on red, added ones on green, three lines of
/// context around each change.
fn diff_view(ui: &mut Ui, path: &str, hunk: &[(char, String)], salt: usize) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.fill(t.code_bg).stroke(Stroke::new(1.0, t.divider)).corner_radius(CornerRadius::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Frame::NONE.inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.label(RichText::new(path).font(theme::mono(11.5)).color(t.text_dim));
        });
        let line_h = 17.0;
        egui::ScrollArea::horizontal().id_salt(("agent-diff", path, salt)).show(ui, |ui| {
            for (sign, text) in hunk {
                let (shown, bg, fg) = match sign {
                    '+' => (format!("+ {text}"), t.diff_added.gamma_multiply(0.16), t.text_strong),
                    '-' => (format!("− {text}"), t.diff_removed.gamma_multiply(0.16), t.text_strong),
                    '.' => ("⋯".to_string(), Color32::TRANSPARENT, t.text_disabled),
                    _ => (format!("  {text}"), Color32::TRANSPARENT, t.text_dim),
                };
                let galley = ui.painter().layout_no_wrap(shown, theme::mono(12.0), fg);
                let w = (galley.size().x + 20.0).max(ui.available_width());
                let (r, _) = ui.allocate_exact_size(vec2(w, line_h), Sense::hover());
                ui.painter().rect_filled(r, 0.0, bg);
                ui.painter().galley(egui::pos2(r.left() + 10.0, r.center().y - galley.size().y / 2.0), galley, fg);
            }
        });
        ui.add_space(4.0);
    });
}

/// A block of code (or a tool's input/output): monospace on the code background with its
/// language and a copy button; Python is coloured like the Script panel.
pub fn code_box(ui: &mut Ui, lang: Option<&str>, code: &str, header: bool, entry: usize, actions: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.fill(t.code_bg).stroke(Stroke::new(1.0, t.divider)).corner_radius(CornerRadius::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if header {
            let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
            ui.painter().text(
                strip.left_center() + vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                lang.unwrap_or("text"),
                theme::mono(11.0),
                t.text_dim,
            );
            let copy = Rect::from_center_size(strip.right_center() - vec2(16.0, 0.0), vec2(22.0, 22.0));
            let resp = ui.interact(copy, ui.id().with(("agent-copy", entry, code.len(), code.get(..32).unwrap_or(code))), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(copy, CornerRadius::same(5), t.hover);
            }
            icons::paint(ui, "copy", copy.shrink(5.0), if resp.hovered() { t.text_strong } else { t.text_dim });
            if resp.on_hover_text(tl!("Copy")).clicked() {
                actions.push(Action::Copy(code.to_string()));
            }
            ui.painter().line_segment([strip.left_bottom(), strip.right_bottom()], Stroke::new(1.0, t.divider));
        }
        let code = code.strip_suffix('\n').unwrap_or(code);
        egui::Frame::NONE.inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt(("agent-code", entry, code.len())).show(ui, |ui| {
                let python = matches!(lang.map(str::to_ascii_lowercase).as_deref(), Some("python" | "py"));
                let job = if python {
                    let mut job = code_editor::layout_job(code, &t);
                    for s in &mut job.sections {
                        s.format.font_id = theme::mono(12.0);
                    }
                    job
                } else {
                    egui::text::LayoutJob::simple(code.to_string(), theme::mono(12.0), t.text, f32::INFINITY)
                };
                ui.add(egui::Label::new(job).extend().selectable(true));
            });
        });
    });
}

/// An answer: its Markdown, parsed once per change.
fn message(ui: &mut Ui, entry: usize, text: &str, md: &mut MdCache, env: &mut md_view::Env) {
    let blocks = md_view::blocks(ui.ctx(), md, entry, text);
    md_view::show(ui, &blocks, entry, env, 0);
}
