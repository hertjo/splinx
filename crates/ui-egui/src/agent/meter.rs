//! The context meter: a small ring in the composer showing how full the agent's context window is (as the agent
//! reports it), and, on hover, about how much the next message adds: its text, the document, selection or script it
//! takes, pictures, notes of where you pointed, command output, and the earlier conversation a fresh session gets.

use egui::{Rect, Sense, Stroke, Ui, vec2};

use super::transcript::Entry;
use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// Tokens in `text` (about four characters each).
fn tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

/// Tokens a picture costs once scaled to fit 2000 px (width × height / 750, as image models count, capped).
fn picture_tokens(path: &str) -> u64 {
    let Ok((w, h)) = image::image_dimensions(path) else { return 1000 };
    let k = (2000.0 / f64::from(w.max(h))).min(1.0);
    (((f64::from(w) * k) * (f64::from(h) * k)) / 750.0).clamp(85.0, 1600.0) as u64
}

/// What the next message would add: (what, tokens).
pub fn next_message(app: &mut SplinxApp) -> Vec<(String, u64)> {
    let mut out = vec![];
    let text = super::slash::expand(app.agent.input.trim());
    if !text.is_empty() {
        out.push((tl!("Your message").to_string(), tokens(&text)));
    }
    for c in app.agent.chips.clone() {
        if let Ok(t) = super::canvas::context(app, c) {
            out.push((format!("@{}", c.id()), tokens(&t)));
        }
    }
    let files = app.agent.files.clone();
    let pictures: Vec<&String> = files.iter().filter(|f| super::attach::is_image(f)).collect();
    if !pictures.is_empty() {
        let n = pictures.len();
        out.push((
            if n == 1 { tl!("1 picture").to_string() } else { format!("{n} {}", tl!("pictures")) },
            pictures.iter().map(|p| picture_tokens(p)).sum(),
        ));
    }
    let others = files.len() - pictures.len();
    if others > 0 {
        out.push((format!("{others} {}", tl!("files (read when needed)")), 30 * others as u64));
    }
    if !app.agent.pointed.is_empty() {
        out.push((tl!("Where you pointed").to_string(), app.agent.pointed.iter().map(|n| tokens(n)).sum()));
    }
    let shell: u64 = app
        .agent
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Shell(b) if b.attach => Some(tokens(&b.term.plain())),
            _ => None,
        })
        .sum();
    if shell > 0 {
        out.push((tl!("Command output").to_string(), shell));
    }
    if app.agent.history.replay_pending && app.agent.connection.is_none() {
        let earlier = super::history::replay(&app.agent.entries);
        if !earlier.is_empty() {
            out.push((tl!("Earlier conversation").to_string(), tokens(&earlier)));
        }
    }
    out
}

/// "12.3k", "850".
fn short(n: u64) -> String {
    if n >= 1000 { format!("{:.1}k", n as f64 / 1000.0).replace(".0k", "k") } else { n.to_string() }
}

/// The ring and its tooltip.
pub fn ring(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let usage = app.agent.usage;
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    let c = rect.center();
    let r = 7.5;
    let frac = usage.map_or(0.0, |(u, s)| if s > 0 { (u as f32 / s as f32).clamp(0.0, 1.0) } else { 0.0 });
    let color = if frac > 0.95 {
        t.error
    } else if frac > 0.8 {
        t.warning
    } else {
        t.accent
    };
    ui.painter().circle_stroke(c, r, Stroke::new(2.2, t.divider));
    if frac > 0.0 {
        let n = 40;
        let pts: Vec<egui::Pos2> = (0..=n)
            .map(|k| {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * k as f32 / n as f32;
                c + r * vec2(a.cos(), a.sin())
            })
            .collect();
        ui.painter().add(egui::Shape::line(pts, Stroke::new(2.2, color)));
    }
    if !resp.hovered() {
        return;
    }
    let adds = next_message(app);
    let total: u64 = adds.iter().map(|a| a.1).sum();
    resp.on_hover_ui(|ui| {
        ui.set_width(260.0);
        ui.label(egui::RichText::new(tl!("Context")).font(theme::semibold(12.5)).color(t.text_strong));
        match usage {
            Some((u, s)) => {
                ui.label(
                    egui::RichText::new(format!("{} / {} {}  ·  {:.0}%", short(u), short(s), tl!("tokens"), frac * 100.0)).size(12.0).color(t.text),
                );
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                ui.painter().rect_filled(bar, egui::CornerRadius::same(3), t.divider);
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * frac, bar.height())), egui::CornerRadius::same(3), color);
            }
            None => {
                ui.label(egui::RichText::new(tl!("The agent reports its context once a chat starts.")).size(11.5).color(t.text_dim));
            }
        }
        ui.add_space(6.0);
        if adds.is_empty() {
            ui.label(egui::RichText::new(tl!("Nothing is attached to the next message yet.")).size(11.5).color(t.text_dim));
        } else {
            ui.label(egui::RichText::new(format!("{} ~{}", tl!("The next message adds about"), short(total))).size(11.5).color(t.text_dim));
            for (what, n) in adds {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(what).size(11.5).color(t.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(short(n)).size(11.5).color(t.text_dim).monospace());
                    });
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_message_is_estimated_from_what_goes_with_it() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.agent.input = "x".repeat(400);
        app.agent.pointed.push("y".repeat(80));
        let adds = next_message(&mut app);
        assert_eq!(adds[0].1, 100);
        assert!(adds.iter().any(|(w, n)| w.contains("pointed") && *n == 20));
        assert_eq!(short(12_345), "12.3k");
        assert_eq!(short(2_000), "2k");
        assert_eq!(short(850), "850");
    }
}
