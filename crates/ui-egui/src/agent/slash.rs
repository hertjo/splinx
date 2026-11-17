//! Slash commands: typing `/` in the input opens a picker of Splinx's commands (each a well-made prompt: `/plot
//! accuracy over steps` asks for a publication-quality plot of it) and the agent's own (sent as typed). ↑ ↓ move,
//! ↵ or Tab picks, Esc closes. The message shows what you typed; the agent gets the prompt it stands for.

use egui::{Color32, CornerRadius, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::SplinxApp;
use crate::icons;
use crate::theme::{self, Tokens};

/// A Splinx command: its name, icon, what it does, and the prompt it stands for (`{}`: what follows the command;
/// None: it acts in the panel instead).
pub struct Slash {
    pub name: &'static str,
    pub icon: &'static str,
    pub blurb: &'static str,
    pub prompt: Option<&'static str>,
    /// What follows the command, as a hint (empty: it takes nothing).
    pub arg: &'static str,
}

pub const OURS: &[Slash] = &[
    Slash {
        name: "plot",
        icon: "dt-chart",
        blurb: "A publication-quality plot",
        arg: "what to plot",
        prompt: Some(
            "Make a publication-quality plot on the canvas of: {}. Use the document's house style, label the axes with units, add a legend only when it is needed, and keep it editable.",
        ),
    },
    Slash {
        name: "diagram",
        icon: "dt-layout",
        blurb: "A clean diagram: pipeline, network, flow",
        arg: "what it shows",
        prompt: Some(
            "Draw a clean, well-aligned diagram on the canvas of: {}. Use live connectors and auto-layout so it stays editable, and the house style.",
        ),
    },
    Slash {
        name: "poster",
        icon: "layout-grid",
        blurb: "Lay out an academic poster",
        arg: "title or content",
        prompt: Some(
            "Lay out an academic poster for: {}. Use a clear column grid, a strong title block, sections with figures, and the house style.",
        ),
    },
    Slash {
        name: "animate",
        icon: "dt-play",
        blurb: "Animate what is on the canvas",
        arg: "what should move",
        prompt: Some("Animate on the canvas: {}. Use keyframes on the timeline with smooth easing; keep the drawing editable."),
    },
    Slash {
        name: "fix",
        icon: "wand-sparkles",
        blurb: "Find and fix layout problems",
        arg: "",
        prompt: Some(
            "Look at the canvas and fix its layout problems: overlaps, misalignment, uneven spacing, clashing or inconsistent fonts, sizes and colours, text too small to read. Say briefly what you changed. {}",
        ),
    },
    Slash {
        name: "style",
        icon: "palette",
        blurb: "Apply the house style",
        arg: "",
        prompt: Some(
            "Apply the house style to the selection (or the whole document when nothing is selected): its fonts, colours, line widths and sizes. {}",
        ),
    },
    Slash {
        name: "explain",
        icon: "info",
        blurb: "Explain what is on the canvas",
        arg: "",
        prompt: Some("Explain what is on the canvas (the selection, if there is one): what it shows and how it is built, in a few sentences. {}"),
    },
    Slash { name: "point", icon: "dt-point", blurb: "Point at part of the canvas", arg: "", prompt: None },
    Slash { name: "snapshot", icon: "dt-image", blurb: "Attach a picture of the canvas", arg: "", prompt: None },
    Slash { name: "new", icon: "message-square-plus", blurb: "Start a new chat", arg: "", prompt: None },
];

/// A command in the picker: ours, or one the agent offers (name, description).
enum Item<'a> {
    Ours(&'static Slash),
    Agent(&'a str, &'a str),
}

impl Item<'_> {
    fn name(&self) -> &str {
        match self {
            Item::Ours(s) => s.name,
            Item::Agent(n, _) => n,
        }
    }
}

/// The input as a command being typed: the part after `/` while it has no space yet.
fn typing(input: &str) -> Option<&str> {
    let rest = input.strip_prefix('/')?;
    (!rest.contains(char::is_whitespace)).then_some(rest)
}

fn items<'a>(app: &'a SplinxApp, filter: &str) -> Vec<Item<'a>> {
    let f = filter.to_ascii_lowercase();
    let ours = OURS.iter().filter(|s| s.name.starts_with(&f)).map(Item::Ours);
    let agent = app
        .agent
        .agent_commands
        .iter()
        .filter(|(n, _)| n.to_ascii_lowercase().starts_with(&f) && !OURS.iter().any(|s| s.name == n.as_str()))
        .map(|(n, d)| Item::Agent(n.as_str(), d.as_str()));
    ours.chain(agent).collect()
}

/// What a message becomes: our commands expand into their prompt (the input's text otherwise, the agent's commands
/// included, goes as typed).
pub fn expand(text: &str) -> String {
    let Some(rest) = text.strip_prefix('/') else { return text.to_string() };
    let (name, args) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(n, a)| (n, a.trim()));
    match OURS.iter().find(|s| s.name.eq_ignore_ascii_case(name)).and_then(|s| s.prompt) {
        Some(p) => p.replace("{}", args).trim().to_string(),
        None => text.to_string(),
    }
}

/// A command that acts in the panel (`/new`, `/snapshot`): done here, and the rest of the input stays. True when it
/// was one.
pub fn act(app: &mut SplinxApp, text: &str) -> bool {
    let Some(rest) = text.strip_prefix('/') else { return false };
    let (name, args) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(n, a)| (n, a.trim()));
    match name {
        "new" => {
            crate::menus::invoke(app, "agent.new", serde_json::json!({}));
        }
        "point" => super::point::toggle(app, Some(true)),
        "snapshot" => {
            if let Err(e) = super::attach::snapshot(app) {
                app.status(e);
            }
        }
        _ => return false,
    }
    app.agent.input = args.to_string();
    app.agent.focus_input = true;
    true
}

/// The picker above the input (`input`: the input box's rect), while a command is being typed. Takes ↑ ↓ ↵ Tab Esc
/// from the input; returns true when it took the keyboard this frame.
pub fn picker(app: &mut SplinxApp, ui: &mut Ui, input: Rect, focused: bool) -> bool {
    let Some(filter) = typing(&app.agent.input).map(str::to_string) else {
        app.agent.slash_pick = 0;
        return false;
    };
    if !focused || app.agent.slash_closed.as_deref() == Some(app.agent.input.as_str()) {
        return false;
    }
    let list = items(app, &filter);
    if list.is_empty() {
        return false;
    }
    let n = list.len();
    let mut pick = app.agent.slash_pick.min(n - 1);
    let (up, down, enter, esc) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if up {
        pick = (pick + n - 1) % n;
    }
    if down {
        pick = (pick + 1) % n;
    }
    let t = Tokens::get(ui.ctx());
    let row_h = 44.0;
    let shown = n.min(7);
    let h = shown as f32 * row_h + 40.0;
    let card = Rect::from_min_size(egui::pos2(input.left(), input.top() - h - 8.0), vec2(input.width(), h));
    let mut chosen = enter.then_some(pick);
    egui::Area::new(egui::Id::new("agent-slash")).order(egui::Order::Foreground).fixed_pos(card.min).show(ui.ctx(), |ui| {
        let (card, _) = ui.allocate_exact_size(card.size(), Sense::hover());
        let p = ui.painter();
        p.add(
            egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(if t.dark { 110 } else { 36 }) }
                .as_shape(card, CornerRadius::same(12)),
        );
        p.rect_filled(card, CornerRadius::same(12), t.panel);
        p.rect_stroke(card, CornerRadius::same(12), Stroke::new(1.0, t.divider), StrokeKind::Inside);
        p.text(card.left_top() + vec2(14.0, 14.0), egui::Align2::LEFT_CENTER, tl!("COMMANDS"), egui::FontId::proportional(10.0), t.text_dim);
        p.text(
            card.right_top() + vec2(-14.0, 14.0),
            egui::Align2::RIGHT_CENTER,
            tl!("↑↓ choose  ·  ↵ use  ·  esc"),
            egui::FontId::proportional(10.5),
            t.text_disabled,
        );
        // keep the picked row in view
        let first = pick.saturating_sub(shown - 1);
        for (row, item) in list.iter().enumerate().skip(first).take(shown) {
            let r = Rect::from_min_size(
                egui::pos2(card.left() + 6.0, card.top() + 28.0 + (row - first) as f32 * row_h),
                vec2(card.width() - 12.0, row_h - 4.0),
            );
            let resp = ui.interact(r, ui.id().with(("slash", row)), Sense::click());
            if resp.hovered() && ui.input(|i| i.pointer.delta().length_sq() > 0.0) {
                pick = row;
            }
            if row == pick {
                ui.painter().rect_filled(r, CornerRadius::same(8), t.accent.gamma_multiply(if t.dark { 0.22 } else { 0.12 }));
            }
            let badge = Rect::from_min_size(r.left_center() - vec2(-6.0, 15.0), vec2(30.0, 30.0));
            ui.painter().rect_filled(badge, CornerRadius::same(8), if row == pick { t.panel } else { t.panel_darker });
            let (icon, blurb, arg) = match item {
                Item::Ours(s) => (s.icon, tl!(s.blurb).to_string(), s.arg),
                Item::Agent(_, d) => ("square-terminal", d.to_string(), ""),
            };
            icons::paint(ui, icon, badge.shrink(7.5), t.accent);
            let x = badge.right() + 10.0;
            let name = format!("/{}", item.name());
            let g = ui.painter().layout_no_wrap(name, theme::semibold(12.5), t.text_strong);
            let gw = g.size().x;
            ui.painter().galley(egui::pos2(x, r.top() + 5.0), g, t.text_strong);
            if !arg.is_empty() {
                ui.painter().text(
                    egui::pos2(x + gw + 6.0, r.top() + 12.0),
                    egui::Align2::LEFT_CENTER,
                    tl!(arg),
                    egui::FontId::proportional(11.5),
                    t.text_disabled,
                );
            }
            let w = r.right() - x - 8.0;
            let gb = ui.painter().layout(blurb, egui::FontId::proportional(11.0), t.text_dim, w);
            ui.painter().with_clip_rect(Rect::from_min_size(egui::pos2(x, r.top() + 22.0), vec2(w, 15.0))).galley(
                egui::pos2(x, r.top() + 22.0),
                gb,
                t.text_dim,
            );
            if matches!(item, Item::Agent(..)) {
                ui.painter().text(
                    r.right_center() - vec2(10.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    tl!("agent"),
                    egui::FontId::proportional(10.0),
                    t.text_disabled,
                );
            }
            if resp.clicked() {
                chosen = Some(row);
            }
        }
    });
    let picked = chosen.and_then(|row| list.get(row)).map(|item| (item.name().to_string(), matches!(item, Item::Ours(s) if s.arg.is_empty())));
    app.agent.slash_pick = pick;
    if esc {
        app.agent.slash_closed = Some(app.agent.input.clone());
    }
    if let Some((name, takes_nothing)) = picked {
        app.agent.input = format!("/{name} ");
        app.agent.slash_pick = 0;
        app.agent.focus_input = true;
        app.agent.slash_end_cursor = true;
        // a command that takes nothing goes right away
        if takes_nothing {
            app.agent.slash_send = true;
        }
    }
    up || down || enter || esc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_commands_expand_into_their_prompt_and_others_go_as_typed() {
        let p = expand("/plot accuracy over training steps");
        assert!(p.starts_with("Make a publication-quality plot") && p.contains("accuracy over training steps"), "{p}");
        assert!(!expand("/fix").contains("{}"));
        assert_eq!(expand("/compact"), "/compact");
        assert_eq!(expand("plain words"), "plain words");
        assert_eq!(typing("/pl"), Some("pl"));
        assert_eq!(typing("/plot x"), None);
    }
}
