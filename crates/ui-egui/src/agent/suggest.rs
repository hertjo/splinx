//! Follow-up suggestions: the panel asks the agent to end an answer with up to three next steps in a hidden comment
//! (`<!-- next: … | … | … -->`). The comment never shows; the steps become chips under the latest answer, and a click
//! sends one.

use egui::{CornerRadius, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::icons;
use crate::theme::{self, Tokens};

/// What the panel adds to the agent's instructions.
pub const PROMPT: &str = "## Suggested next steps (Splinx panel)\n\nEnd every answer with one line, an HTML comment the panel turns into buttons the user can click to send: `<!-- next: <step> | <step> | <step> -->`. Give up to three short follow-ups (2–6 words each, in the user's language, phrased as the user would ask: \"Use the brand blue\", \"Add error bars\", \"Export as PDF\") that would most likely help next with what is on the canvas. Leave it out when a question to the user is open or nothing sensible follows. Never mention the comment.";

const OPEN: &str = "<!-- next:";

/// An answer's text without its suggestions comments (every one, also an unfinished one while it streams in), and
/// the suggestions of the last one.
pub fn split(text: &str) -> (std::borrow::Cow<'_, str>, Vec<String>) {
    let Some(first) = text.find(OPEN) else { return (text.into(), vec![]) };
    let mut body = String::from(&text[..first]);
    let mut steps = vec![];
    let mut rest = &text[first..];
    while let Some(at) = rest.find(OPEN) {
        body.push_str(&rest[..at]);
        let after = &rest[at + OPEN.len()..];
        let Some(end) = after.find("-->") else {
            rest = "";
            break;
        };
        steps = after[..end]
            .split('|')
            .map(|s| s.trim().trim_matches('"').to_string())
            .filter(|s| !s.is_empty() && s.chars().count() <= 60)
            .take(3)
            .collect();
        rest = &after[end + 3..];
    }
    body.push_str(rest);
    let body = body.trim_end();
    (body.to_string().into(), steps)
}

/// The suggestions as chips; returns the one clicked.
pub fn chips(ui: &mut Ui, steps: &[String]) -> Option<String> {
    let t = Tokens::get(ui.ctx());
    let mut out = None;
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (k, s) in steps.iter().enumerate() {
            let g = ui.painter().layout_no_wrap(s.clone(), theme::semibold(12.0), t.text_strong);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 28.0), Sense::click());
            let hov = resp.hovered();
            ui.painter().rect_filled(r, CornerRadius::same(14), if hov { t.accent.gamma_multiply(0.16) } else { t.panel_darker });
            ui.painter().rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0, if hov { t.accent } else { t.divider }), StrokeKind::Inside);
            icons::paint(ui, "arrow-up", egui::Rect::from_center_size(r.left_center() + vec2(15.0, 0.0), vec2(12.0, 12.0)), t.accent);
            ui.painter().galley(egui::pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, t.text_strong);
            if resp.on_hover_text(tl!("Send this")).clicked() {
                out = Some(steps[k].clone());
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn suggestions_are_read_from_the_comment_and_never_shown() {
        let (body, steps) = split("Done: the line is orange.\n\n<!-- next: Use the brand blue | Add error bars | \"Export as PDF\" -->");
        assert_eq!(body, "Done: the line is orange.");
        assert_eq!(steps, ["Use the brand blue", "Add error bars", "Export as PDF"]);
        // streaming in: the half comment is hidden already
        assert_eq!(split("Done.\n<!-- next: Use the br"), ("Done.".into(), vec![]));
        assert_eq!(split("No comment here."), ("No comment here.".into(), vec![]));
    }

    /// Two answers that ran together (an older panel, a saved chat): no comment shows, the last one's steps count.
    #[test]
    fn every_comment_is_stripped_and_the_last_one_counts() {
        let (body, steps) = split("Blue now.\n<!-- next: Add a legend | Export -->Done: the star is drawn.\n\n<!-- next: Fill it -->");
        assert_eq!(body, "Blue now.\nDone: the star is drawn.");
        assert_eq!(steps, ["Fill it"]);
        let (body, steps) = split("Blue now.\n<!-- next: Add a legend -->And the star<!-- next: Fi");
        assert_eq!((body.as_ref(), steps), ("Blue now.\nAnd the star", vec!["Add a legend".to_string()]));
    }
}
