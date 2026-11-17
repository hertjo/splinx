//! Drawing [`markdown`](super::markdown) blocks: one galley per paragraph (links hit-tested
//! in it), lists with bullets, numbers or task boxes, quotes, tables, rules, code blocks and math;
//! a colour code (`#RRGGBB`) gets a small chip of its colour in front of it, painted into space
//! the layout reserves for it (no extra widgets, nothing parsed while drawing).

use std::collections::HashMap;
use std::sync::Arc;

use egui::text::CCursor;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, CornerRadius, Margin, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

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
    /// The latest answer, when the agent is idle: its suggested next steps show as chips ([`super::suggest`]).
    /// When the turn changed the document, the changes card after the answer: the chips show under it.
    pub suggest_at: Option<usize>,
    /// The latest answer's suggested next steps (for the changes card that shows them).
    pub suggestions: &'a [String],
    /// The agent is working (the plan's step under way spins).
    pub live: bool,
    /// The pictures each turn made, by its last answer ([`super::media`]).
    pub media: &'a std::collections::HashMap<usize, Vec<String>>,
}

/// Body text size.
const TEXT: f32 = 13.0;

fn body_font(size: f32, bold: bool) -> egui::FontId {
    if bold { theme::semibold(size) } else { egui::FontId::proportional(size) }
}

/// Space between a colour chip and its code.
const CHIP_GAP: f32 = 4.0;

/// Size of the placeholder glyph that marks where a chip goes (it is invisible; the chip's
/// width is reserved as leading space on the code after it).
const MARK_SIZE: f32 = 1.0;

/// The colour chip of text at `size`: about 0.8 em square.
pub fn chip_size(size: f32) -> Vec2 {
    let s = (size * 0.8).round();
    vec2(s, s)
}

/// A layout job's link targets (byte ranges) and colour chips (the char index of the mark each is
/// painted at, its colour).
pub type JobMarks = (Vec<(std::ops::Range<usize>, String)>, Vec<(usize, Color32)>);

/// `inlines` as one layout job, with its links and room reserved for colour chips of `chip` size.
///
/// A chip's place is a tiny transparent mark (not whitespace, so a wrapped row never trims it and
/// the mark stays on the row of the code it precedes unless a single word overflows the row)
/// followed by the code, laid out `chip.x + CHIP_GAP` further right: the chip fills that gap.
pub fn inline_job(inlines: &[markdown::Span], size: f32, color: Color32, bold: bool, chip: Vec2, t: &Tokens) -> (LayoutJob, JobMarks) {
    let mut job = LayoutJob::default();
    let mut links = vec![];
    let mut chips = vec![];
    let mut chars = 0;
    for span in inlines {
        let st = span.style;
        let mut lead = 0.0;
        if let Some([r, g, b]) = st.swatch {
            chips.push((chars, Color32::from_rgb(r, g, b)));
            let mark = TextFormat { font_id: egui::FontId::proportional(MARK_SIZE), color: Color32::TRANSPARENT, ..Default::default() };
            job.append(CHIP_MARK, 0.0, mark);
            chars += 1;
            lead = chip.x + CHIP_GAP;
        }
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
        job.append(&span.text, lead, f);
        chars += span.text.chars().count();
        if let Some(url) = &span.link {
            links.push((start..job.text.len(), url.clone()));
        }
    }
    (job, (links, chips))
}

/// The invisible glyph a chip is placed at (a word joiner would have no glyph in most fonts).
const CHIP_MARK: &str = "x";

/// The hairline around a chip or swatch, visible on a background of about its own colour.
pub fn swatch_edge(t: &Tokens) -> Stroke {
    Stroke::new(1.0, t.text.gamma_multiply(0.35))
}

/// One colour chip in `r`: filled, rounded, with a hairline edge so a colour close to the
/// background shows.
pub fn paint_chip(ui: &Ui, r: Rect, color: Color32, t: &Tokens) {
    let radius = CornerRadius::same((r.height() * 0.22).round().clamp(2.0, 4.0) as u8);
    ui.painter().rect_filled(r, radius, color);
    ui.painter().rect_stroke(r, radius, swatch_edge(t), egui::StrokeKind::Inside);
}

/// Where the chips of a galley laid out by [`inline_job`] go, relative to the galley: each starts
/// at its mark and is centred on the row of the code after it.
pub fn chip_rects(galley: &egui::Galley, chips: &[(usize, Color32)], chip: Vec2) -> Vec<(Rect, Color32)> {
    chips
        .iter()
        .map(|&(at, color)| {
            let mark = galley.pos_from_cursor(CCursor::new(at));
            let code = galley.pos_from_cursor(CCursor::new(at + 1));
            // Normally the code is on the mark's row; when an overlong word broke between them,
            // the chip stays after the mark at the end of its row.
            let row = if (code.center().y - mark.center().y).abs() < 1.0 { code } else { mark };
            (Rect::from_min_size(pos2(mark.min.x, row.center().y - chip.y / 2.0), chip), color)
        })
        .collect()
}

/// Paint the chips of a galley laid out by [`inline_job`] and drawn at `origin`.
fn paint_chips(ui: &Ui, galley: &egui::Galley, origin: egui::Pos2, chips: &[(usize, Color32)], chip: Vec2, t: &Tokens) {
    for (r, color) in chip_rects(galley, chips, chip) {
        paint_chip(ui, r.translate(origin.to_vec2()), color, t);
    }
}

/// A paragraph-like run of inline text, wrapped to the width; links open on click.
fn inline(ui: &mut Ui, inlines: &Inlines, size: f32, color: Color32, bold: bool, env: &mut Env) {
    if inlines.iter().any(|s| s.style.math) {
        inline_with_math(ui, inlines, size, color, bold, env);
        return;
    }
    let t = Tokens::get(ui.ctx());
    let chip = chip_size(size);
    let (job, (links, chips)) = inline_job(inlines, size, color, bold, chip, &t);
    show_job(ui, wrapped(job, ui), links, &chips, chip, color, env);
}

/// `job` wrapped to the width left.
fn wrapped(mut job: LayoutJob, ui: &Ui) -> LayoutJob {
    job.wrap.max_width = ui.available_width().max(40.0);
    job
}

/// A laid-out run of inline text: links hit-tested and opened on click, colour chips painted.
fn show_job(
    ui: &mut Ui,
    job: LayoutJob,
    links: Vec<(std::ops::Range<usize>, String)>,
    chips: &[(usize, Color32)],
    chip: Vec2,
    color: Color32,
    env: &mut Env,
) {
    let t = Tokens::get(ui.ctx());
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    // a selectable label: drag across it (and on into the next ones) and ⌘C copies the text
    let resp = ui.add(egui::Label::new(egui::WidgetText::Galley(galley.clone())).selectable(true).sense(if links.is_empty() {
        Sense::hover()
    } else {
        Sense::click()
    }));
    let rect = resp.rect;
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
    let _ = color;
    if !chips.is_empty() {
        paint_chips(ui, &galley, rect.min, chips, chip, &t);
    }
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
            if let Some([r, g, b]) = span.style.swatch {
                let chip = chip_size(size);
                let (rect, _) = ui.allocate_exact_size(vec2(chip.x + CHIP_GAP, size * 1.2), Sense::hover());
                paint_chip(ui, Rect::from_min_size(pos2(rect.min.x, rect.center().y - chip.y / 2.0), chip), Color32::from_rgb(r, g, b), &t);
            }
            let plain = markdown::Span { style: markdown::Style { swatch: None, ..span.style }, ..span.clone() };
            let (job, _) = inline_job(std::slice::from_ref(&plain), size, color, bold, Vec2::ZERO, &t);
            let sense = if span.link.is_some() { Sense::click() } else { Sense::hover() };
            let resp = ui.add(egui::Label::new(job).wrap().selectable(true).sense(sense));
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
            Block::Palette(rows) => palette(ui, rows, env),
        }
    }
}

/// Size of the chips of a ```` ```palette ```` block.
const PALETTE_CHIP: Vec2 = vec2(30.0, 16.0);

/// A ```` ```palette ```` block: a bordered box, one monospace row per line, each colour with a
/// large chip.
fn palette(ui: &mut Ui, rows: &[Inlines], env: &mut Env) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.stroke(Stroke::new(1.0, t.divider)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(10, 8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            for row in rows {
                let (mut job, (links, chips)) = inline_job(row, TEXT, t.text, false, PALETTE_CHIP, &t);
                for s in &mut job.sections {
                    if s.format.color != Color32::TRANSPARENT {
                        s.format.font_id = theme::mono(TEXT - 0.5);
                    }
                    // Rows tall enough for the chips.
                    s.format.line_height = Some(PALETTE_CHIP.y + 4.0);
                }
                show_job(ui, wrapped(job, ui), links, &chips, PALETTE_CHIP, t.text, env);
            }
        },
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_reserve_room_before_their_code() {
        let blocks = markdown::parse("ink #1E1B26, main `#A31F34`");
        let Block::Paragraph(p) = &blocks[0] else { panic!("{blocks:?}") };
        let t = Tokens::ink();
        let chip = chip_size(TEXT);
        assert_eq!(chip, vec2(10.0, 10.0), "about 0.8 em square");
        let (job, (links, chips)) = inline_job(p, TEXT, Color32::WHITE, false, chip, &t);
        assert!(links.is_empty());
        let rgb = |r, g, b| Color32::from_rgb(r, g, b);
        assert_eq!(chips, [(4, rgb(0x1E, 0x1B, 0x26)), (19, rgb(0xA3, 0x1F, 0x34))]);
        let marks: Vec<_> = job.sections.iter().filter(|s| s.format.color == Color32::TRANSPARENT).collect();
        assert_eq!(marks.len(), 2);
        let after: Vec<_> = job.sections.iter().filter(|s| s.leading_space > 0.0).collect();
        assert_eq!(after.len(), 2);
        assert!(after.iter().all(|s| s.leading_space == chip.x + CHIP_GAP), "room for the chip on the code after each mark");
    }

    /// Lays `md`'s first paragraph out at `size` and `width` and returns the chip rectangles and the
    /// rectangles of the visible glyphs.
    fn chips_and_glyphs(md: &str, size: f32, width: f32) -> (Vec<Rect>, Vec<Rect>) {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let mut out = (vec![], vec![]);
        for _ in 0..2 {
            let mut frame = ctx.run_ui(Default::default(), |ui| {
                let blocks = markdown::parse(md);
                let Block::Paragraph(p) = &blocks[0] else { panic!("{blocks:?}") };
                let t = Tokens::get(ui.ctx());
                let chip = chip_size(size);
                let (mut job, (_, chips)) = inline_job(p, size, t.text, false, chip, &t);
                job.wrap.max_width = width;
                let galley = ui.fonts_mut(|f| f.layout_job(job.clone()));
                let rects = chip_rects(&galley, &chips, chip).into_iter().map(|(r, _)| r).collect();
                let mut glyphs = vec![];
                for row in &galley.rows {
                    for g in &row.row.glyphs {
                        // The chip's mark is the only glyph of a 1 pt font.
                        if g.font_height > MARK_SIZE * 2.0 && !g.chr.is_whitespace() {
                            glyphs.push(g.logical_rect().translate(row.pos.to_vec2()));
                        }
                    }
                }
                out = (rects, glyphs);
            });
            // (headless: no renderer takes the font atlas)
            frame.textures_delta.clear();
        }
        out
    }

    #[test]
    fn chips_never_cover_text_when_wrapping_or_at_other_sizes() {
        let md = "- primary (title, main): #8C1515 → #CD564C for 4.5:1 contrast on #1C0907, then `#BC1A1A` and #5E6064.";
        let md = md.trim_start_matches("- ");
        for size in [11.0, 12.5, 13.0, 17.0] {
            for width in [90.0, 140.0, 220.0, 600.0] {
                let (chips, glyphs) = chips_and_glyphs(md, size, width);
                assert_eq!(chips.len(), 5);
                for c in &chips {
                    for g in &glyphs {
                        assert!(!c.intersects(*g), "chip {c:?} over a glyph {g:?} (size {size}, width {width})");
                    }
                    // Vertically centred on a text row.
                    let row = glyphs.iter().filter(|g| g.top() <= c.center().y && c.center().y <= g.bottom()).count();
                    assert!(row > 0, "chip {c:?} not on a row of text (size {size}, width {width})");
                }
            }
        }
    }

    /// Draws `md` as an answer and returns the fill colours of the rectangles painted.
    fn painted_fills(md: &str) -> Vec<Color32> {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let ts = Arc::new(Typesetter::new(Some(Arc::new(splinx_testkit::fixtures::BoxTypesetter))));
        let mut math = Math::default();
        let blocks = markdown::parse(md);
        let waiting = Default::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mut actions = vec![];
            let mut env = Env {
                actions: &mut actions,
                math: &mut math,
                typesetter: &ts,
                waiting: &waiting,
                account: Default::default(),
                signing: None,
                suggest_at: None,
                suggestions: &[],
                live: false,
                media: &Default::default(),
            };
            show(ui, &blocks, 0, &mut env, 0);
        });
        out.textures_delta.clear();
        let mut fills = vec![];
        for s in out.shapes {
            if let egui::Shape::Rect(r) = s.shape {
                fills.push(r.fill);
            }
        }
        fills
    }

    #[test]
    fn answers_paint_a_chip_per_colour() {
        let main = Color32::from_rgb(0xA3, 0x1F, 0x34);
        let accent = Color32::from_rgb(0x8A, 0x8B, 0x8C);
        let fills = painted_fills("| Role | Hex | RGB |\n|---|---|---|\n| main | `#A31F34` | 163, 31, 52 |\n| accent | #8A8B8C | 138, 139, 140 |\n");
        assert!(fills.contains(&main) && fills.contains(&accent), "{fills:?}");
        let fills = painted_fills("```palette\nmain #A31F34\n```\n\nWith $x$ math and #8A8B8C.");
        assert!(fills.contains(&main) && fills.contains(&accent), "palette blocks and text with formulas: {fills:?}");
        assert!(!painted_fills("No colours, issue #123.").contains(&main));
    }
}
