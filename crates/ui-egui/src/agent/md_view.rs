//! Drawing [`markdown`](super::markdown) blocks: one galley per paragraph (links hit-tested
//! in it), lists with bullets, numbers or task boxes, quotes, tables, rules, code blocks and math.

use std::collections::HashMap;
use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, CornerRadius, Margin, Rect, Sense, Stroke, Ui, vec2};

use super::markdown::{self, Align, Block, Inlines};
use super::math::{Math, Shown};
use super::view::{Action, code_box};
use crate::icons;
use crate::theme::{self, Tokens};
use splinx_engine::tex::Typesetter;

/// Parsed blocks per chat entry, with the text length they were parsed from (an answer only
/// grows while it streams, so a new length means a new parse).
pub type MdCache = HashMap<usize, (usize, Arc<Vec<Block>>, f64)>;

/// While an answer streams in, it is parsed again at most this often (ms).
const REPARSE_MS: f64 = 60.0;

/// The blocks of entry `i`'s `text`, parsed once per change (at most every [`REPARSE_MS`]
/// while it grows, so a long answer streaming in doesn't parse every frame).
pub fn blocks(ctx: &egui::Context, cache: &mut MdCache, i: usize, text: &str) -> Arc<Vec<Block>> {
    let now = crate::now_ms();
    match cache.get(&i) {
        Some((len, b, _)) if *len == text.len() => b.clone(),
        Some((len, b, at)) if *len < text.len() && now - at < REPARSE_MS => {
            ctx.request_repaint_after(std::time::Duration::from_millis(REPARSE_MS as u64));
            b.clone()
        }
        _ => {
            let b = Arc::new(markdown::parse(text));
            cache.insert(i, (text.len(), b.clone(), now));
            b
        }
    }
}

/// What drawing an answer needs besides the blocks: where clicks go, the formulas' typesetting.
pub struct Env<'a> {
    pub actions: &'a mut Vec<Action>,
    pub math: &'a mut Math,
    pub typesetter: &'a Arc<Typesetter>,
    /// Tool calls waiting for the user's permission (their cards say so).
    pub waiting: &'a std::collections::HashSet<String>,
    /// How the agent signs in (the sign-in card offers the other way).
    pub account: super::Account,
    /// A sign-in under way: what the sign-in card says instead of its buttons.
    pub signing: Option<&'a str>,
}

/// Body text size.
const TEXT: f32 = 13.0;

fn body_font(size: f32, bold: bool) -> egui::FontId {
    if bold { theme::semibold(size) } else { egui::FontId::proportional(size) }
}

/// `inlines` as one layout job; returns the byte ranges of its links with their targets.
pub fn inline_job(
    inlines: &[markdown::Span],
    size: f32,
    color: Color32,
    bold: bool,
    t: &Tokens,
) -> (LayoutJob, Vec<(std::ops::Range<usize>, String)>) {
    let mut job = LayoutJob::default();
    let mut links = vec![];
    for span in inlines {
        let st = span.style;
        let mut f = TextFormat { font_id: body_font(size, bold || st.bold), color, italics: st.italic, ..Default::default() };
        if st.code {
            f.font_id = theme::mono(size - 1.0);
            f.background = t.code_line;
            f.color = t.text_strong;
        }
        if st.math {
            f.font_id = theme::mono(size - 1.0);
            f.italics = true;
            f.color = t.syn_number;
        }
        if st.strike {
            f.strikethrough = Stroke::new(1.0, color);
        }
        if span.link.is_some() {
            f.color = t.accent;
            f.underline = Stroke::new(1.0, t.accent.gamma_multiply(0.6));
        }
        let start = job.text.len();
        job.append(&span.text, 0.0, f);
        if let Some(url) = &span.link {
            links.push((start..job.text.len(), url.clone()));
        }
    }
    (job, links)
}

/// A paragraph-like run of inline text, wrapped to the width; links open on click.
fn inline(ui: &mut Ui, inlines: &Inlines, size: f32, color: Color32, bold: bool, env: &mut Env) {
    if inlines.iter().any(|s| s.style.math) {
        inline_with_math(ui, inlines, size, color, bold, env);
        return;
    }
    let t = Tokens::get(ui.ctx());
    let (mut job, links) = inline_job(inlines, size, color, bold, &t);
    job.wrap.max_width = ui.available_width().max(40.0);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(galley.size(), if links.is_empty() { Sense::hover() } else { Sense::click() });
    let hit = |pos: egui::Pos2| -> Option<String> {
        let c = galley.cursor_from_pos(pos - rect.min);
        let byte = galley.text().char_indices().nth(c.index.0).map_or(galley.text().len(), |(b, _)| b);
        links.iter().find(|(r, _)| r.contains(&byte)).map(|(_, u)| u.clone())
    };
    if !links.is_empty()
        && let Some(pos) = resp.hover_pos()
        && let Some(url) = hit(pos)
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            env.actions.push(Action::OpenUrl(url.clone()));
        }
        resp.clone().on_hover_text(url);
    }
    ui.painter().galley(rect.min, galley, color);
}

/// Inline text with formulas: the runs flow in a wrapping row, each formula an image of its
/// typeset outlines (its source in monospace until it is typeset).
fn inline_with_math(ui: &mut Ui, inlines: &Inlines, size: f32, color: Color32, bold: bool, env: &mut Env) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
        for span in inlines {
            if span.style.math {
                formula(ui, &span.text, false, size, color, env);
                continue;
            }
            let (job, _) = inline_job(std::slice::from_ref(span), size, color, bold, &t);
            let sense = if span.link.is_some() { Sense::click() } else { Sense::hover() };
            let resp = ui.add(egui::Label::new(job).wrap().sense(sense));
            if let Some(url) = &span.link {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    env.actions.push(Action::OpenUrl(url.clone()));
                }
            }
        }
    });
}

/// One formula: its typeset image (scaled down to fit the width), else its source.
fn formula(ui: &mut Ui, tex: &str, display: bool, size: f32, color: Color32, env: &mut Env) {
    let t = Tokens::get(ui.ctx());
    let ctx = ui.ctx().clone();
    match env.math.show(&ctx, env.typesetter, tex, display, size, color) {
        Shown::Ready { texture, size: s, .. } => {
            let fit = (ui.available_width().max(20.0) / s.x).min(1.0);
            ui.add(egui::Image::new(&texture).fit_to_exact_size(s * fit)).on_hover_text(tex);
        }
        Shown::Pending => {
            ui.label(egui::RichText::new(tex).font(theme::mono(size - 1.0)).italics().color(t.syn_number));
        }
        Shown::Failed(err) => {
            ui.label(egui::RichText::new(tex).font(theme::mono(size - 1.0)).italics().color(t.syn_number)).on_hover_text(err);
        }
    }
}

/// Draw `blocks` (an answer, a list item, a quote).
pub fn show(ui: &mut Ui, blocks: &[Block], entry: usize, env: &mut Env, depth: usize) {
    let t = Tokens::get(ui.ctx());
    ui.spacing_mut().item_spacing.y = 6.0;
    for b in blocks {
        match b {
            Block::Heading { level, text } => {
                let size = match level {
                    1 => 17.0,
                    2 => 15.5,
                    3 => 14.0,
                    _ => 13.0,
                };
                ui.add_space(if *level <= 2 { 4.0 } else { 2.0 });
                inline(ui, text, size, t.text_strong, true, env);
            }
            Block::Paragraph(text) => inline(ui, text, TEXT, t.text, false, env),
            Block::List { start, items } => {
                for (n, (task, item)) in items.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        match (task, start) {
                            (Some(done), _) => {
                                let b = Rect::from_center_size(r.center(), vec2(12.0, 12.0));
                                if *done {
                                    ui.painter().rect_filled(b, CornerRadius::same(3), t.accent);
                                    icons::paint(ui, "check", b.shrink(1.5), Color32::WHITE);
                                } else {
                                    ui.painter().rect_stroke(b, CornerRadius::same(3), Stroke::new(1.2, t.text_dim), egui::StrokeKind::Inside);
                                }
                            }
                            (None, Some(first)) => {
                                let label = format!("{}.", first.saturating_add(n as u64));
                                ui.painter().text(
                                    r.right_center() - vec2(2.0, 0.0),
                                    egui::Align2::RIGHT_CENTER,
                                    label,
                                    egui::FontId::proportional(TEXT),
                                    t.text_dim,
                                );
                            }
                            (None, None) => {
                                let dot = if depth.is_multiple_of(2) { 2.6 } else { 2.0 };
                                ui.painter().circle_filled(r.center(), dot, t.text_dim);
                            }
                        }
                        ui.vertical(|ui| show(ui, item, entry, env, depth + 1));
                    });
                }
            }
            Block::Quote(inner) => {
                let resp = egui::Frame::NONE
                    .inner_margin(Margin { left: 12, right: 0, top: 2, bottom: 2 })
                    .show(ui, |ui| show(ui, inner, entry, env, depth + 1));
                let r = resp.response.rect;
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), CornerRadius::same(2), t.divider);
            }
            Block::Code { lang, text } => code_box(ui, lang.as_deref(), text, true, entry, env.actions),
            Block::Math(tex) => {
                ui.vertical_centered(|ui| formula(ui, tex, true, TEXT + 1.0, t.text_strong, env));
            }
            Block::Rule => {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
                ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, t.divider));
            }
            Block::Table { aligns, head, rows } => table(ui, aligns, head, rows, entry, env),
        }
    }
}

/// A table in a bordered box: a bold header row, rows in alternating bands, scrolling sideways
/// when wider than the chat.
fn table(ui: &mut Ui, aligns: &[Align], head: &[Inlines], rows: &[Vec<Inlines>], entry: usize, env: &mut Env) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.stroke(Stroke::new(1.0, t.divider)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(10, 6)).show(
        ui,
        |ui| {
            egui::ScrollArea::horizontal().id_salt(("agent-table", entry, rows.len(), head.len())).show(ui, |ui| {
                let (header, band) = (t.hover, t.code_line);
                let has_head = !head.is_empty();
                egui::Grid::new(("agent-grid", entry, rows.len(), head.len()))
                    .spacing(vec2(18.0, 7.0))
                    .min_col_width(24.0)
                    .with_row_color(move |row, _| match row {
                        0 if has_head => Some(header),
                        r if r.is_multiple_of(2) => Some(band),
                        _ => None,
                    })
                    .show(ui, |ui| {
                        let cell = |ui: &mut Ui, c: &Inlines, col: usize, bold: bool, env: &mut Env| {
                            let layout = match aligns.get(col) {
                                Some(Align::Right) => egui::Layout::right_to_left(egui::Align::Center),
                                Some(Align::Center) => egui::Layout::top_down(egui::Align::Center),
                                _ => egui::Layout::left_to_right(egui::Align::Center),
                            };
                            ui.with_layout(layout, |ui| {
                                ui.set_max_width(260.0);
                                inline(ui, c, 12.5, if bold { t.text_strong } else { t.text }, bold, env);
                            });
                        };
                        if !head.is_empty() {
                            for (col, c) in head.iter().enumerate() {
                                cell(ui, c, col, true, env);
                            }
                            ui.end_row();
                        }
                        for row in rows.iter().take(500) {
                            for (col, c) in row.iter().enumerate() {
                                cell(ui, c, col, false, env);
                            }
                            ui.end_row();
                        }
                    });
            });
        },
    );
}
