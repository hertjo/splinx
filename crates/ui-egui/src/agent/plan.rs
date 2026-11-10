//! The agent's plan: a card in the chat (its steps on a timeline, how many are done, a progress bar) and, while the
//! agent works through it, a slim strip above the input with the step under way.

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, Ui, vec2};

use super::transcript::Entry;
use crate::SplinxApp;
use crate::icons;
use crate::theme::{self, Tokens};

/// What the panel asks of the agent: keep its plan in a hidden line, so the panel can show it while the agent works
/// (an agent without a plan or todo tool of its own, the usual case, still gets the plan card and progress strip).
pub const PROMPT: &str = "## Your plan (required for multi-step requests, Splinx panel)\n\nThe panel shows the user a live checklist of your work, read from one HTML comment: `<!-- plan: [x] done step | [>] step under way | [ ] next step -->`. For any request that takes three or more steps, your very first output, before any tool call, must be this comment with all steps `[ ]` except the first `[>]`. After each step finishes, write the comment again with that step `[x]` and the next `[>]`, before the next tool call, and keep the same steps in the same order (3 to 7 steps, each 2 to 8 words, in the user's language). Your last message repeats it with every step `[x]`. Skip it only for one- or two-step requests. Never mention the comment or describe it in prose.";

const OPEN: &str = "<!-- plan:";

/// The plan in `text` (its last plan comment; a half-written one while it streams in counts as none), and `text`
/// without any plan comments.
pub fn split(text: &str) -> (String, Option<Vec<(String, String)>>) {
    let mut body = String::new();
    let mut plan = None;
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        body.push_str(&rest[..at]);
        let after = &rest[at + OPEN.len()..];
        let Some(end) = after.find("-->") else {
            rest = "";
            break;
        };
        let steps: Vec<(String, String)> = after[..end]
            .split('|')
            .filter_map(|s| {
                let s = s.trim();
                let (status, step) = if let Some(r) = s.strip_prefix("[x]").or_else(|| s.strip_prefix("[X]")) {
                    ("completed", r)
                } else if let Some(r) = s.strip_prefix("[>]") {
                    ("in_progress", r)
                } else if let Some(r) = s.strip_prefix("[ ]") {
                    ("pending", r)
                } else {
                    ("pending", s)
                };
                let step = step.trim();
                (!step.is_empty() && step.chars().count() <= 80).then(|| (step.to_string(), status.to_string()))
            })
            .take(10)
            .collect();
        if !steps.is_empty() {
            plan = Some(steps);
        }
        rest = &after[end + 3..];
    }
    body.push_str(rest);
    (body.trim_end().to_string(), plan)
}

/// The turn under way's plan, from the plan comments in its answers, kept in one plan entry right after the user's
/// message (a plan the agent sends itself, through its own tool, takes precedence).
pub fn sync(rt: &mut super::transcript::Runtime) {
    let Some(user) = rt.entries.iter().rposition(|e| matches!(e, Entry::User { .. })) else { return };
    let latest = rt.entries[user..].iter().rev().find_map(|e| match e {
        Entry::Agent { text } if text.contains(OPEN) => split(text).1,
        _ => None,
    });
    let Some(mut steps) = latest else { return };
    // the turn is over: the step that was under way finished with it (the agent rarely writes a last, all-done plan)
    if rt.busy.is_none() {
        for (_, status) in steps.iter_mut() {
            if status == "in_progress" {
                *status = "completed".into();
            }
        }
    }
    match rt.entries[user..].iter_mut().find_map(|e| match e {
        Entry::Plan(p) => Some(p),
        _ => None,
    }) {
        Some(p) => {
            if *p != steps {
                *p = steps;
            }
        }
        None => rt.entries.insert(user + 1, Entry::Plan(steps)),
    }
}

/// (done, total, the step under way)
pub fn progress(steps: &[(String, String)]) -> (usize, usize, Option<(usize, &str)>) {
    let done = steps.iter().filter(|s| s.1 == "completed").count();
    let current = steps.iter().enumerate().find(|(_, s)| s.1 == "in_progress").map(|(i, s)| (i, s.0.as_str()));
    (done, steps.len(), current)
}

/// A spinning arc around `c`.
fn spinner(ui: &Ui, c: egui::Pos2, r: f32, color: Color32) {
    let time = ui.input(|i| i.time);
    let start = (time * 4.5) % std::f64::consts::TAU;
    let pts: Vec<egui::Pos2> = (0..=18)
        .map(|k| {
            let a = start + f64::from(k) / 18.0 * 4.4;
            c + r * vec2(a.cos() as f32, a.sin() as f32)
        })
        .collect();
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.8, color)));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
}

/// A progress bar across `ui`, `frac` full.
fn bar(ui: &mut Ui, frac: f32, h: f32) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same((h / 2.0) as u8), t.divider);
    let w = r.width() * ui.ctx().animate_value_with_time(ui.id().with("plan-bar"), frac, 0.4);
    if w > 0.5 {
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(w.max(h), h)), CornerRadius::same((h / 2.0) as u8), t.accent);
    }
}

/// The plan card: `live` while the agent works on it (the step under way spins).
pub fn card(ui: &mut Ui, steps: &[(String, String)], live: bool) {
    let t = Tokens::get(ui.ctx());
    let (done, total, _) = progress(steps);
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.divider))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin { left: 12, right: 12, top: 10, bottom: 10 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui, "dt-layout", r, t.accent);
                ui.label(egui::RichText::new(tl!("Plan")).font(theme::semibold(12.5)).color(t.text_strong));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if done == total && total > 0 { tl!("Done").to_string() } else { format!("{done} {} {total}", tl!("of")) };
                    ui.label(egui::RichText::new(label).font(theme::semibold(11.5)).color(if done == total { t.diff_added } else { t.text_dim }));
                });
            });
            ui.add_space(6.0);
            bar(ui, if total > 0 { done as f32 / total as f32 } else { 0.0 }, 4.0);
            ui.add_space(8.0);
            let n = steps.len();
            for (i, (step, status)) in steps.iter().enumerate() {
                let top = ui.cursor().top();
                let resp = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                    let c = r.center();
                    match status.as_str() {
                        "completed" => {
                            ui.painter().circle_filled(c, 7.0, t.accent);
                            icons::paint(ui, "check", Rect::from_center_size(c, vec2(9.5, 9.5)), Color32::WHITE);
                        }
                        "in_progress" if live => {
                            ui.painter().circle_filled(c, 7.0, t.accent.gamma_multiply(0.15));
                            spinner(ui, c, 5.5, t.accent);
                        }
                        "in_progress" => {
                            ui.painter().circle_stroke(c, 6.5, Stroke::new(1.6, t.accent));
                            ui.painter().circle_filled(c, 2.8, t.accent);
                        }
                        _ => {
                            ui.painter().circle_stroke(c, 6.5, Stroke::new(1.2, t.text_disabled));
                        }
                    }
                    let rt = egui::RichText::new(step);
                    let rt = match status.as_str() {
                        "completed" => rt.size(12.5).color(t.text_dim),
                        "in_progress" => rt.font(theme::semibold(12.5)).color(t.text_strong),
                        _ => rt.size(12.5).color(t.text),
                    };
                    ui.add(egui::Label::new(rt).wrap().selectable(true));
                    c
                });
                // the timeline between the dots
                if i + 1 < n {
                    let c = resp.inner;
                    let bottom = ui.cursor().top() + 2.0;
                    let color = if status == "completed" { t.accent.gamma_multiply(0.6) } else { t.divider };
                    ui.painter().line_segment([egui::pos2(c.x, c.y + 8.0), egui::pos2(c.x, bottom + 7.0)], Stroke::new(1.4, color));
                }
                let _ = top;
                ui.add_space(2.0);
            }
        });
}

/// The plan of the turn under way, if it has one.
fn current(app: &SplinxApp) -> Option<&Vec<(String, String)>> {
    app.agent.busy?;
    let last_user = app.agent.entries.iter().rposition(|e| matches!(e, Entry::User { .. }))?;
    app.agent.entries.iter().skip(last_user).rev().find_map(|e| match e {
        Entry::Plan(p) => Some(p),
        _ => None,
    })
}

/// While the agent works through a plan: a slim strip above the input with the step under way and the progress.
pub fn strip(app: &SplinxApp, ui: &mut Ui) {
    let Some(steps) = current(app) else { return };
    let (done, total, now) = progress(steps);
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin { left: 10, right: 10, top: 7, bottom: 7 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                spinner(ui, r.center(), 5.0, t.accent);
                let step = now.map_or(done.min(total), |(i, _)| i + 1);
                ui.label(
                    egui::RichText::new(format!("{} {step} {} {total}", tl!("Step"), tl!("of"))).font(theme::semibold(11.5)).color(t.text_strong),
                );
                if let Some((_, what)) = now {
                    ui.label(egui::RichText::new(what).size(11.5).color(t.text_dim));
                }
            });
            ui.add_space(5.0);
            bar(ui, if total > 0 { done as f32 / total as f32 } else { 0.0 }, 3.0);
        });
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::{progress, split};

    #[test]
    fn a_plan_comment_becomes_steps_and_never_shows() {
        let (body, plan) = split("On it.\n<!-- plan: [x] Read the chart | [>] Recolour the bars | [ ] Export -->\nDone with step one.");
        assert_eq!(body, "On it.\n\nDone with step one.");
        let plan = plan.unwrap();
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[1], ("Recolour the bars".to_string(), "in_progress".to_string()));
        // streaming in: hidden already, no plan yet
        assert_eq!(split("Sure. <!-- plan: [ ] Rea"), ("Sure.".to_string(), None));
    }

    #[test]
    fn progress_counts_the_done_steps_and_finds_the_one_under_way() {
        let steps =
            vec![("Read the chart".into(), "completed".into()), ("Recolour".into(), "in_progress".into()), ("Check".into(), "pending".into())];
        assert_eq!(progress(&steps), (1, 3, Some((1, "Recolour"))));
    }
}
