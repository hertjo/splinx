//! Palette cards: when the agent's `propose_palette` tool comes back, the chat shows the proposal
//! as one native card, outside the folded tool activity, so the user sees what the agent then asks
//! about (`ask_user`: Use this palette?): a strip of the colours, one aligned row per role
//! (swatch, role, hex, RGB, what it is for; a click on a swatch, hex or RGB copies it), the
//! contrast adjustments folded under a disclosure, and the sources as links. The tool's swatch
//! card PNG stays in the tool result for the model; the chat doesn't repeat it.
//!
//! The card is read from the tool's Markdown (the role table, the adjustment notes, the sources),
//! parsed once per text and kept; Markdown it can't read is drawn as Markdown.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use serde_json::Value;

use super::md_view::{self, MdCache};
use super::transcript::Tool;
use super::view::Action;
use crate::icons;
use crate::theme::{self, Tokens};

/// A proposed palette as the chat shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaletteCard {
    /// The tool call it came from (one card per call).
    pub tool: String,
    /// The organisation (the card's title).
    pub name: String,
    /// `light` or `dark`.
    pub mode: String,
    /// The swatch card PNG, when the tool wrote one (the model's view; not drawn in the chat).
    pub card: Option<String>,
    /// The role / hex / RGB table (Markdown), with notes and sources.
    pub markdown: String,
    /// The brand's own colours as the agent gave them, in order: (name, may be empty; `#RRGGBB`).
    pub brand: Vec<(String, String)>,
    /// Whether the contrast adjustments are unfolded (folded by default, not saved).
    pub open: bool,
}

/// Whether a tool call is `propose_palette`.
pub fn is_palette_tool(name: Option<&str>, title: &str) -> bool {
    [name.unwrap_or(title), title].into_iter().any(|n| super::canvas::splinx_tool(n) == Some("propose_palette"))
}

/// After tool call `id` changed: a finished `propose_palette` call gets its palette card (once).
pub fn follow(rt: &mut super::transcript::Runtime, id: &str) {
    use super::transcript::Entry;
    if !rt.palette_tools.contains(id) || rt.entries.iter().any(|e| matches!(e, Entry::Palette(p) if p.tool == id)) {
        return;
    }
    let card = rt.entries.iter().rev().find_map(|e| match e {
        Entry::Tool(t) if t.id == id => from_tool(t),
        _ => None,
    });
    if let Some(c) = card {
        rt.push(Entry::Palette(Box::new(c)));
    }
}

/// The first JSON object in a tool's output (its text may follow or precede an `[image]` line).
fn first_object(out: &str) -> Option<Value> {
    let start = out.find('{')?;
    serde_json::Deserializer::from_str(&out[start..]).into_iter::<Value>().next()?.ok().filter(Value::is_object)
}

/// The card for a finished `propose_palette` call, from its output (`None` until it completed
/// with a palette).
pub fn from_tool(t: &Tool) -> Option<PaletteCard> {
    if t.status != "completed" {
        return None;
    }
    let info = first_object(t.output.as_deref()?)?;
    let palette = info.get("palette").filter(|p| p.is_object())?;
    let s = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_string();
    let mut markdown = s(info.get("markdown"));
    if markdown.trim().is_empty() {
        markdown = table_from_json(palette);
    }
    Some(PaletteCard {
        tool: t.id.clone(),
        name: Some(s(palette.get("brand"))).filter(|n| !n.is_empty()).unwrap_or_else(|| s(palette.get("name"))),
        mode: s(palette.get("theme")),
        card: info.get("card").and_then(Value::as_str).filter(|p| !p.is_empty()).map(str::to_string),
        markdown,
        brand: brand_colors(info.get("brand_colors")),
        open: false,
    })
}

/// The tool's `brand_colors` (`[{name?, hex}]`) as (name, hex), the valid ones in order.
fn brand_colors(v: Option<&Value>) -> Vec<(String, String)> {
    let Some(list) = v.and_then(Value::as_array) else { return vec![] };
    list.iter()
        .filter_map(|c| {
            let hex = hex_rgb(c.get("hex").and_then(Value::as_str).unwrap_or(""))?.0;
            Some((c.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string(), hex))
        })
        .take(16)
        .collect()
}

/// A role / hex / RGB table from the palette JSON's `rgb` map, for output without the Markdown.
fn table_from_json(p: &Value) -> String {
    let mut out = String::from("| Role | Hex | RGB |\n|---|---|---|\n");
    let Some(rgb) = p.get("rgb").and_then(Value::as_object) else { return String::new() };
    for (role, c) in rgb {
        let v: Vec<u8> = c.as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x.min(255) as u8).collect()).unwrap_or_default();
        if let [r, g, b] = v[..] {
            out.push_str(&format!("| {role} | `#{r:02X}{g:02X}{b:02X}` | {r}, {g}, {b} |\n"));
        }
    }
    out
}

/// One role of the palette.
#[derive(Clone, Debug, PartialEq)]
pub struct Role {
    pub name: String,
    pub hex: String,
    pub rgb: [u8; 3],
    /// What it is for (empty when the table has no such column).
    pub used: String,
}

/// A colour named in a note: its hex as written and its value.
pub type Hex = (String, [u8; 3]);

/// One line of the contrast adjustments.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// `label: old → new for 4.5:1 contrast on bg`.
    Adjust { label: String, old: Hex, new: Hex, ratio: String, on: Option<Hex> },
    /// A note in another form, drawn as Markdown.
    Text(String),
}

/// What a palette card shows, read from the tool's Markdown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    pub roles: Vec<Role>,
    pub notes: Vec<Note>,
    pub sources: Vec<String>,
}

/// `#RRGGBB` (backticks and spaces around it allowed) as RGB.
fn hex_rgb(s: &str) -> Option<Hex> {
    let s = s.trim().trim_matches('`').trim();
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((format!("#{}", h.to_ascii_uppercase()), [c(0)?, c(2)?, c(4)?]))
}

/// A note as an [`Note::Adjust`] when it has that form.
fn parse_note(s: &str) -> Note {
    let adjust = || -> Option<Note> {
        let (left, right) = s.split_once('→')?;
        let left = left.trim_end();
        let old_at = left.rfind(char::is_whitespace).map_or(0, |i| i + 1);
        let old = hex_rgb(&left[old_at..])?;
        let label = left[..old_at].trim().trim_end_matches(':').trim().to_string();
        let mut words = right.split_whitespace();
        let new = hex_rgb(words.next()?)?;
        let rest: Vec<&str> = words.collect();
        let ratio = rest.iter().find(|w| w.ends_with(":1")).map(|w| w.to_string()).unwrap_or_default();
        let on = rest.last().and_then(|w| hex_rgb(w.trim_end_matches(['.', ','])));
        Some(Note::Adjust { label, old, new, ratio, on })
    };
    adjust().unwrap_or_else(|| Note::Text(s.to_string()))
}

impl Spec {
    /// Read the role table (`| role | hex | RGB | used for |`), the lines under "Adjusted for
    /// contrast" and under "Sources" (`- ` items) from the tool's Markdown.
    pub fn parse(md: &str) -> Spec {
        #[derive(PartialEq)]
        enum In {
            Other,
            Notes,
            Sources,
        }
        let mut spec = Spec::default();
        let mut at = In::Other;
        for line in md.lines().map(str::trim) {
            if line.starts_with('|') {
                at = In::Other;
                let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
                if let [name, hex, rest @ ..] = &cells[..]
                    && let Some((hex, rgb)) = hex_rgb(hex)
                {
                    let used = rest.get(1).map_or(String::new(), |u| u.to_string());
                    spec.roles.push(Role { name: name.trim_matches('`').to_string(), hex, rgb, used });
                }
            } else if line.to_ascii_lowercase().starts_with("adjusted for contrast") {
                at = In::Notes;
            } else if line.to_ascii_lowercase().starts_with("sources") {
                at = In::Sources;
            } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                match at {
                    In::Notes => spec.notes.push(parse_note(item.trim())),
                    In::Sources => {
                        // A bare address, `<address>` or `[text](address)`.
                        let item = item.trim();
                        let url = item.rsplit_once("](").map_or(item, |(_, u)| u.trim_end_matches(')'));
                        spec.sources.push(url.trim_matches(['<', '>']).to_string());
                    }
                    In::Other => {}
                }
            } else if !line.is_empty() {
                at = In::Other;
            }
        }
        spec
    }
}

/// The card's [`Spec`], parsed once per Markdown text.
fn spec(ctx: &egui::Context, md: &str) -> Arc<Spec> {
    let id = egui::Id::new(("agent-palette-spec", md));
    if let Some(s) = ctx.data(|d| d.get_temp::<Arc<Spec>>(id)) {
        return s;
    }
    let s = Arc::new(Spec::parse(md));
    ctx.data_mut(|d| d.insert_temp(id, s.clone()));
    s
}

/// A note in another form, parsed as Markdown once.
fn note_blocks(ctx: &egui::Context, s: &str) -> Arc<Vec<super::markdown::Block>> {
    let id = egui::Id::new(("agent-palette-note", s));
    if let Some(b) = ctx.data(|d| d.get_temp::<Arc<Vec<super::markdown::Block>>>(id)) {
        return b;
    }
    let b = Arc::new(super::markdown::parse(s));
    ctx.data_mut(|d| d.insert_temp(id, b.clone()));
    b
}

/// A role row's swatch.
pub const SWATCH: Vec2 = vec2(28.0, 18.0);
/// The swatches of the contrast adjustments.
const SMALL_SWATCH: Vec2 = vec2(20.0, 14.0);
/// Height of the strip of all colours at the top.
const STRIP_H: f32 = 26.0;
/// Space between columns.
const COL_GAP: f32 = 12.0;
/// The "used for" column is put under the role when narrower than this.
const MIN_USED: f32 = 96.0;
/// How long "Copied" shows (ms).
const COPIED_MS: f64 = 1200.0;

/// A swatch: filled, rounded 3 pt, with a hairline edge (a dark colour on a dark panel shows).
pub fn paint_swatch(ui: &Ui, r: Rect, color: Color32, t: &Tokens) {
    ui.painter().rect_filled(r, CornerRadius::same(3), color);
    ui.painter().rect_stroke(r, CornerRadius::same(3), md_view::swatch_edge(t), egui::StrokeKind::Inside);
}

fn rgb32([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// `r, g, b`.
fn rgb_text([r, g, b]: [u8; 3]) -> String {
    format!("{r}, {g}, {b}")
}

/// The fonts of the card.
fn role_font() -> FontId {
    theme::semibold(12.0)
}
fn hex_font() -> FontId {
    theme::mono(11.5)
}
fn small_font() -> FontId {
    FontId::proportional(11.5)
}

/// Make `resp` copy `text` on click (pointer cursor, a tooltip, then "Copied" for a moment).
fn copyable(ui: &Ui, resp: &egui::Response, text: &str, what: &str, env: &mut md_view::Env) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let key = egui::Id::new("agent-palette-copied");
    if resp.clicked() {
        env.actions.push(Action::Copy(text.to_string()));
        ui.ctx().data_mut(|d| d.insert_temp(key, (resp.id, crate::now_ms())));
    }
    let copied = ui.ctx().data(|d| d.get_temp::<(egui::Id, f64)>(key)).filter(|(id, at)| *id == resp.id && crate::now_ms() - at < COPIED_MS);
    if copied.is_some() {
        copied_toast(ui, resp.rect);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
    } else {
        let copy = format!("{} {text}", tl!("Copy"));
        resp.clone().on_hover_text(if what.is_empty() { copy } else { format!("{what}\n{copy}") });
    }
}

/// A small "Copied" pill over `at`.
fn copied_toast(ui: &Ui, at: Rect) {
    let t = Tokens::get(ui.ctx());
    let g = ui.painter().layout_no_wrap(tl!("Copied").to_string(), FontId::proportional(10.5), t.text_strong);
    let size = g.size() + vec2(10.0, 4.0);
    let r = Rect::from_center_size(pos2(at.center().x, at.top() - size.y / 2.0 - 2.0), size);
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("agent-palette-toast")));
    p.rect_filled(r, CornerRadius::same(4), t.panel_darker);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, t.divider), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, t.text_strong);
}

/// The strip of all colours: equal rectangles side by side, rounded at the ends.
fn strip(ui: &mut Ui, i: usize, roles: &[Role], env: &mut md_view::Env) -> Rect {
    let t = Tokens::get(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STRIP_H), Sense::hover());
    let n = roles.len().max(1) as f32;
    let w = rect.width() / n;
    for (k, role) in roles.iter().enumerate() {
        let x0 = (rect.left() + w * k as f32).round();
        let x1 = if k + 1 == roles.len() { rect.right() } else { (rect.left() + w * (k + 1) as f32).round() };
        let r = Rect::from_x_y_ranges(x0..=x1, rect.y_range());
        let cr = CornerRadius {
            nw: if k == 0 { 5 } else { 0 },
            sw: if k == 0 { 5 } else { 0 },
            ne: if k + 1 == roles.len() { 5 } else { 0 },
            se: if k + 1 == roles.len() { 5 } else { 0 },
        };
        ui.painter().rect_filled(r, cr, rgb32(role.rgb));
        let resp = ui.interact(r, ui.id().with(("agent-palette-strip", i, k)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_stroke(r.shrink(1.0), cr, Stroke::new(1.5, t.text_strong.gamma_multiply(0.8)), egui::StrokeKind::Inside);
        }
        copyable(ui, &resp, &role.hex, &format!("{} {}", role.name, role.hex), env);
    }
    ui.painter().rect_stroke(rect, CornerRadius::same(5), md_view::swatch_edge(&t), egui::StrokeKind::Inside);
    rect
}

/// Column widths of the role rows: role, hex, RGB.
fn role_columns(ui: &Ui, roles: &[Role]) -> [f32; 3] {
    let width = |text: &str, font: FontId| ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER).size().x;
    let mut cols = [0.0f32; 3];
    for r in roles {
        cols[0] = cols[0].max(width(&r.name, role_font()));
        cols[1] = cols[1].max(width(&r.hex, hex_font()));
        cols[2] = cols[2].max(width(&rgb_text(r.rgb), small_font()));
    }
    cols
}

/// Where the parts of a role row go, relative to its left edge: swatch, role, hex, RGB and the
/// "used for" text (its x and width; under the role when the row is narrow, `second` true).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowLayout {
    pub role_x: f32,
    pub hex_x: f32,
    /// `None`: RGB moves to the second line.
    pub rgb_x: Option<f32>,
    pub used_x: f32,
    pub used_w: f32,
    pub second: bool,
}

/// The columns of the role rows at `width`.
pub fn row_layout(width: f32, cols: [f32; 3]) -> RowLayout {
    let role_x = SWATCH.x + 10.0;
    let hex_x = role_x + cols[0] + COL_GAP;
    let rgb_x = hex_x + cols[1] + COL_GAP;
    let used_x = rgb_x + cols[2] + COL_GAP;
    if width - used_x >= MIN_USED {
        return RowLayout { role_x, hex_x, rgb_x: Some(rgb_x), used_x, used_w: width - used_x, second: false };
    }
    let rgb_x = (rgb_x + cols[2] <= width).then_some(rgb_x);
    RowLayout { role_x, hex_x, rgb_x, used_x: role_x, used_w: (width - role_x).max(40.0), second: true }
}

/// The role rows: aligned columns, vertically centred.
fn role_rows(ui: &mut Ui, i: usize, roles: &[Role], env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width();
    let lay = row_layout(width, role_columns(ui, roles));
    for (k, role) in roles.iter().enumerate() {
        let rgb = rgb_text(role.rgb);
        let below = if lay.second {
            [if lay.rgb_x.is_none() { rgb.as_str() } else { "" }, role.used.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        } else {
            role.used.clone()
        };
        let used_g = (!below.is_empty()).then(|| ui.painter().layout(below, small_font(), t.text_dim, lay.used_w));
        let line = 24.0f32;
        let h = match &used_g {
            Some(g) if lay.second => line + g.size().y + 2.0,
            Some(g) => line.max(g.size().y + 6.0),
            None => line,
        };
        let (rect, row) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        if row.hovered() {
            ui.painter().rect_filled(rect.expand2(vec2(4.0, 0.0)), CornerRadius::same(4), t.hover.gamma_multiply(0.6));
        }
        let mid = rect.top() + line / 2.0;
        let mid = if lay.second { mid } else { rect.center().y };
        let x = rect.left();
        let sw = Rect::from_min_size(pos2(x, mid - SWATCH.y / 2.0), SWATCH);
        paint_swatch(ui, sw, rgb32(role.rgb), &t);
        let resp = ui.interact(sw, ui.id().with(("agent-palette-swatch", i, k)), Sense::click());
        copyable(ui, &resp, &role.hex, "", env);
        let text = |ui: &Ui, s: &str, font: FontId, color: Color32, x: f32| -> Rect {
            let g = ui.painter().layout_no_wrap(s.to_string(), font, color);
            let r = Rect::from_min_size(pos2(x, mid - g.size().y / 2.0), g.size());
            ui.painter().galley(r.min, g, color);
            r
        };
        text(ui, &role.name, role_font(), t.text_strong, x + lay.role_x);
        let hex = text(ui, &role.hex, hex_font(), t.text, x + lay.hex_x);
        let resp = ui.interact(hex.expand(2.0), ui.id().with(("agent-palette-hex", i, k)), Sense::click());
        copyable(ui, &resp, &role.hex, "", env);
        if let Some(rx) = lay.rgb_x {
            let r = text(ui, &rgb, small_font(), t.text_dim, x + rx);
            let resp = ui.interact(r.expand(2.0), ui.id().with(("agent-palette-rgb", i, k)), Sense::click());
            copyable(ui, &resp, &rgb, "", env);
        }
        if let Some(g) = used_g {
            let y = if lay.second { rect.top() + line } else { mid - g.size().y / 2.0 };
            ui.painter().galley(pos2(x + lay.used_x, y), g, t.text_dim);
        }
    }
}

/// One piece of an adjustment row.
enum Piece<'a> {
    /// A swatch and its hex (copied on click).
    Colour(&'a Hex),
    /// Dim text.
    Text(String),
}

/// The pieces of an adjustment: old → new · ratio on bg.
fn pieces<'a>(old: &'a Hex, new: &'a Hex, ratio: &str, on: Option<&'a Hex>) -> Vec<Piece<'a>> {
    let mut v = vec![Piece::Colour(old), Piece::Text("→".into()), Piece::Colour(new)];
    if let Some(on) = on {
        let r = if ratio.is_empty() { tl!("on").to_string() } else { format!("{ratio} {}", tl!("on")) };
        v.push(Piece::Text(r));
        v.push(Piece::Colour(on));
    }
    v
}

/// Width of a piece.
fn piece_width(ui: &Ui, p: &Piece) -> f32 {
    match p {
        Piece::Colour((hex, _)) => SMALL_SWATCH.x + 5.0 + ui.painter().layout_no_wrap(hex.clone(), hex_font(), Color32::PLACEHOLDER).size().x,
        Piece::Text(s) => ui.painter().layout_no_wrap(s.clone(), small_font(), Color32::PLACEHOLDER).size().x,
    }
}

/// Space between the pieces of an adjustment.
const PIECE_GAP: f32 = 8.0;
/// Height of a line of pieces.
const PIECE_H: f32 = 20.0;

/// Where the pieces of each adjustment go (x, line), columns aligned across the adjustments when
/// they fit the width, else each flowing onto more lines.
pub fn piece_positions(widths: &[Vec<f32>], width: f32) -> Vec<Vec<(f32, usize)>> {
    let n = widths.iter().map(Vec::len).max().unwrap_or(0);
    let mut cols = vec![0.0f32; n];
    for w in widths {
        for (c, x) in w.iter().enumerate() {
            cols[c] = cols[c].max(*x);
        }
    }
    let total: f32 = cols.iter().sum::<f32>() + PIECE_GAP * n.saturating_sub(1) as f32;
    widths
        .iter()
        .map(|w| {
            if total <= width {
                let mut x = 0.0;
                return cols
                    .iter()
                    .take(w.len())
                    .map(|c| {
                        let at = x;
                        x += c + PIECE_GAP;
                        (at, 0)
                    })
                    .collect();
            }
            let (mut x, mut line) = (0.0, 0);
            w.iter()
                .map(|pw| {
                    if x > 0.0 && x + pw > width {
                        (x, line) = (0.0, line + 1);
                    }
                    let at = (x, line);
                    x += pw + PIECE_GAP;
                    at
                })
                .collect()
        })
        .collect()
}

/// The contrast adjustments, folded: "Contrast adjustments (n)", opened by a click.
fn adjustments(ui: &mut Ui, i: usize, c: &PaletteCard, notes: &[Note], env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    let label = format!("{} ({})", tl!("Contrast adjustments"), notes.len());
    let g = ui.painter().layout_no_wrap(label, theme::semibold(11.5), t.text_dim);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 20.0), Sense::click());
    let color = if resp.hovered() { t.text_strong } else { t.text_dim };
    icons::paint(
        ui,
        if c.open { "chevron-down" } else { "chevron-right" },
        Rect::from_center_size(r.left_center() + vec2(7.0, 0.0), vec2(12.0, 12.0)),
        color,
    );
    ui.painter().galley(pos2(r.left() + 18.0, r.center().y - g.size().y / 2.0), g, color);
    if resp.on_hover_text(tl!("Colours moved in lightness only (hue kept) to reach the contrast")).clicked() {
        env.actions.push(Action::Toggle(i));
    }
    if !c.open {
        return;
    }
    let width = ui.available_width() - 18.0;
    let rows: Vec<Vec<Piece>> = notes
        .iter()
        .map(|n| match n {
            Note::Adjust { old, new, ratio, on, .. } => pieces(old, new, ratio, on.as_ref()),
            Note::Text(_) => vec![],
        })
        .collect();
    let widths: Vec<Vec<f32>> = rows.iter().map(|r| r.iter().map(|p| piece_width(ui, p)).collect()).collect();
    let places = piece_positions(&widths, width);
    for (k, note) in notes.iter().enumerate() {
        ui.add_space(2.0);
        match note {
            Note::Text(s) => {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.vertical(|ui| {
                        let blocks = note_blocks(ui.ctx(), s);
                        md_view::show(ui, &blocks, i, env, 1);
                    });
                });
            }
            Note::Adjust { label, .. } => {
                if !label.is_empty() {
                    let g = ui.painter().layout(label.clone(), small_font(), t.text, width);
                    let (r, _) = ui.allocate_exact_size(vec2(width + 18.0, g.size().y), Sense::hover());
                    ui.painter().galley(pos2(r.left() + 18.0, r.top()), g, t.text);
                }
                let lines = places[k].iter().map(|p| p.1).max().unwrap_or(0) + 1;
                let (r, _) = ui.allocate_exact_size(vec2(width + 18.0, PIECE_H * lines as f32), Sense::hover());
                for (n, (p, (x, line))) in rows[k].iter().zip(&places[k]).enumerate() {
                    let mid = r.top() + PIECE_H * (*line as f32 + 0.5);
                    let x = r.left() + 18.0 + x;
                    match p {
                        Piece::Colour((hex, rgb)) => {
                            let sw = Rect::from_min_size(pos2(x, mid - SMALL_SWATCH.y / 2.0), SMALL_SWATCH);
                            paint_swatch(ui, sw, rgb32(*rgb), &t);
                            let g = ui.painter().layout_no_wrap(hex.clone(), hex_font(), t.text);
                            let hr = Rect::from_min_size(pos2(sw.right() + 5.0, mid - g.size().y / 2.0), g.size());
                            ui.painter().galley(hr.min, g, t.text);
                            let resp = ui.interact(sw.union(hr), ui.id().with(("agent-palette-note", i, k, n)), Sense::click());
                            copyable(ui, &resp, hex, "", env);
                        }
                        Piece::Text(s) => {
                            let g = ui.painter().layout_no_wrap(s.clone(), small_font(), t.text_dim);
                            ui.painter().galley(pos2(x, mid - g.size().y / 2.0), g, t.text_dim);
                        }
                    }
                }
            }
        }
    }
}

/// A source link's text: the address without its scheme and `www.`, shortened.
fn short_url(url: &str) -> String {
    let s = url.split_once("://").map_or(url, |(_, r)| r);
    let s = s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/');
    if s.chars().count() > 56 { format!("{}…", s.chars().take(55).collect::<String>()) } else { s.to_string() }
}

/// The sources as small links.
fn sources(ui: &mut Ui, urls: &[String], env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(tl!("Sources")).font(theme::semibold(11.0)).color(t.text_dim));
    for url in urls {
        let resp = ui.add(egui::Label::new(RichText::new(short_url(url)).size(11.0).color(t.accent)).truncate().sense(Sense::click()));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.on_hover_text(url).clicked() {
            env.actions.push(Action::OpenUrl(url.clone()));
        }
    }
}

/// The brand's own colours: a label, then each as a swatch, its name and hex, flowing onto more
/// lines when narrow.
fn brand_row(ui: &mut Ui, i: usize, brand: &[(String, String)], env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(tl!("Brand colours")).font(theme::semibold(11.5)).color(t.text_dim));
    let width = ui.available_width();
    let items: Vec<(Hex, String)> = brand.iter().filter_map(|(name, hex)| Some((hex_rgb(hex)?, name.clone()))).collect();
    let widths: Vec<f32> = items
        .iter()
        .map(|((hex, _), name)| {
            let label = if name.is_empty() { hex.clone() } else { format!("{name} {hex}") };
            SMALL_SWATCH.x + 5.0 + ui.painter().layout_no_wrap(label, small_font(), Color32::PLACEHOLDER).size().x + 6.0
        })
        .collect();
    // One flowing row: the pieces of a single "adjustment".
    let places = piece_positions(std::slice::from_ref(&widths), width).pop().unwrap_or_default();
    let lines = places.iter().map(|p| p.1).max().map_or(0, |l| l + 1);
    let (r, _) = ui.allocate_exact_size(vec2(width, PIECE_H * lines as f32), Sense::hover());
    for (k, (((hex, rgb), name), (x, line))) in items.iter().zip(&places).enumerate() {
        let mid = r.top() + PIECE_H * (*line as f32 + 0.5);
        let sw = Rect::from_min_size(pos2(r.left() + x, mid - SMALL_SWATCH.y / 2.0), SMALL_SWATCH);
        paint_swatch(ui, sw, rgb32(*rgb), &t);
        let mut job = egui::text::LayoutJob::default();
        if !name.is_empty() {
            job.append(name, 0.0, egui::TextFormat { font_id: small_font(), color: t.text, ..Default::default() });
            job.append(" ", 0.0, egui::TextFormat { font_id: small_font(), color: t.text, ..Default::default() });
        }
        job.append(hex, 0.0, egui::TextFormat { font_id: hex_font(), color: t.text_dim, ..Default::default() });
        let g = ui.painter().layout_job(job);
        let tr = Rect::from_min_size(pos2(sw.right() + 5.0, mid - g.size().y / 2.0), g.size());
        ui.painter().galley(tr.min, g, t.text);
        let resp = ui.interact(sw.union(tr), ui.id().with(("agent-palette-brand", i, k)), Sense::click());
        copyable(ui, &resp, hex, "", env);
    }
}

/// Draw a palette card: the title, the strip, the role rows, the adjustments (folded) and the
/// sources. Markdown it can't read as a palette is drawn as Markdown.
pub fn draw(ui: &mut Ui, i: usize, c: &PaletteCard, md: &mut MdCache, env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            let title = match (c.name.is_empty(), c.mode.is_empty()) {
                (false, false) => format!("{}: {} ({})", tl!("Proposed palette"), c.name, c.mode),
                (false, true) => format!("{}: {}", tl!("Proposed palette"), c.name),
                _ => tl!("Proposed palette").to_string(),
            };
            ui.label(RichText::new(title).font(theme::semibold(12.5)).color(t.text_strong));
            ui.add_space(4.0);
            let spec = spec(ui.ctx(), &c.markdown);
            if spec.roles.is_empty() {
                if !c.markdown.trim().is_empty() {
                    let blocks = md_view::blocks(ui.ctx(), md, i, &c.markdown);
                    md_view::show(ui, &blocks, i, env, 0);
                }
                return;
            }
            strip(ui, i, &spec.roles, env);
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            role_rows(ui, i, &spec.roles, env);
            ui.spacing_mut().item_spacing.y = 4.0;
            if !c.brand.is_empty() {
                ui.add_space(6.0);
                brand_row(ui, i, &c.brand, env);
            }
            if !spec.notes.is_empty() {
                ui.add_space(6.0);
                adjustments(ui, i, c, &spec.notes, env);
            }
            if !spec.sources.is_empty() {
                ui.add_space(6.0);
                sources(ui, &spec.sources, env);
            }
        });
}

/// The Stanford palette as the tool's Markdown (for tests and previews).
#[cfg(test)]
pub(crate) const STANFORD: &str = "**Stanford** (dark)\n\n\
| Role | Hex | RGB | Used for |\n|---|---|---|---|\n\
| bg | `#1C0907` | 28, 9, 7 | slide background |\n\
| ink | `#FCE5E2` | 252, 229, 226 | body text |\n\
| title | `#CD564C` | 205, 86, 76 | title slide, card titles |\n\
| header | `#E56C60` | 229, 108, 96 | frame-title text |\n\
| band | `#461B18` | 70, 27, 24 | frame-title band |\n\
| main | `#CD564C` | 205, 86, 76 | key words, bullets, rules |\n\
| accent1 | `#BC1A1A` | 188, 26, 26 | definitions, second series |\n\
| accent2 | `#5E6064` | 94, 96, 100 | third series |\n\
| accent3 | `#296C62` | 41, 108, 98 | fourth series |\n\
| muted | `#BC938E` | 188, 147, 142 | captions, footer |\n\
| grid | `#442320` | 68, 35, 32 | hairlines, plot grids |\n\
\nAdjusted for contrast (lightness only, hue kept):\n\
- primary (title, main): #8C1515 → #CD564C for 4.5:1 contrast on #1C0907\n\
- header: #B83A33 → #E56C60 for 4.5:1 contrast on #461B18\n\
- accent1: #8C1515 → #BC1A1A for 3:1 contrast on #1C0907\n\
- accent2: #4D4F53 → #5E6064 for 3:1 contrast on #1C0907\n\
- muted: #8F6E6A → #BC938E for 3:1 contrast on #1C0907\n\
\nSources:\n- https://identity.stanford.edu/design-elements/color/\n";

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(status: &str, output: &str) -> Tool {
        Tool {
            id: "t1".into(),
            title: "mcp__splinx__propose_palette".into(),
            kind: "other".into(),
            status: status.into(),
            output: Some(output.into()),
            ..Default::default()
        }
    }

    const OUT: &str = r##"{
  "palette": {"brand": "MIT CSAIL", "theme": "light", "main": "#A31F34", "rgb": {"main": [163, 31, 52], "bg": [255, 255, 255]}},
  "markdown": "**MIT CSAIL** (light)\n\n| Role | Hex | RGB | Used for |\n|---|---|---|---|\n| main | `#A31F34` | 163, 31, 52 | key words |\n",
  "json": "/tmp/p/palette.json",
  "card": "/tmp/p/card.png",
  "next": "ask_user",
  "brand_colors": [{"name": "Cardinal Red", "hex": "#8c1515"}, {"hex": "#4D4F53"}, {"hex": "nope"}]
}
[image]"##;

    #[test]
    fn a_finished_call_becomes_a_card() {
        let c = from_tool(&tool("completed", OUT)).expect("a card");
        assert_eq!((c.tool.as_str(), c.name.as_str(), c.mode.as_str(), c.card.as_deref()), ("t1", "MIT CSAIL", "light", Some("/tmp/p/card.png")));
        assert!(c.markdown.contains("| main | `#A31F34` |"));
        assert_eq!(c.brand, [("Cardinal Red".to_string(), "#8C1515".to_string()), (String::new(), "#4D4F53".to_string())]);
        let blocks = super::super::markdown::parse(&c.markdown);
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, super::super::markdown::Block::Table { rows, .. } if rows[0][1][0].style.swatch == Some([163, 31, 52]))),
            "the table's hex gets a chip: {blocks:?}"
        );
        // The image first, then the text: found all the same.
        let c2 = from_tool(&tool("completed", &format!("[image]\n{OUT}"))).unwrap();
        assert_eq!(c2.card, c.card);
    }

    #[test]
    fn only_finished_palette_calls_with_a_palette() {
        assert!(from_tool(&tool("in_progress", OUT)).is_none());
        assert!(from_tool(&tool("failed", "the palette failed")).is_none());
        assert!(from_tool(&tool("completed", "not json")).is_none());
        assert!(from_tool(&tool("completed", "{\"x\": 1}")).is_none());
        assert!(is_palette_tool(Some("splinx/propose_palette"), "Propose palette"));
        assert!(is_palette_tool(None, "mcp__splinx__propose_palette"));
        assert!(!is_palette_tool(Some("mcp__splinx__screenshot"), "Screenshot"));
        assert!(!is_palette_tool(Some("mcp__other__propose_palette"), "propose_palette"), "another server's tool");
    }

    #[test]
    fn without_markdown_the_table_comes_from_the_rgb_values() {
        let out = r#"{"palette": {"name": "brand", "rgb": {"main": [163, 31, 52], "bad": [1, 2]}}}"#;
        let c = from_tool(&tool("completed", out)).unwrap();
        assert_eq!(c.markdown, "| Role | Hex | RGB |\n|---|---|---|\n| main | `#A31F34` | 163, 31, 52 |\n");
        assert_eq!((c.name.as_str(), c.card), ("brand", None));
    }

    #[test]
    fn a_finished_call_gets_one_card_after_it_saved_with_the_chat() {
        use super::super::transcript::{Entry, Runtime};
        let mut rt = Runtime::default();
        rt.push(Entry::Tool(tool("in_progress", "")));
        rt.palette_tools.insert("t1".into());
        follow(&mut rt, "t1");
        assert_eq!(rt.entries.len(), 1, "not finished yet");
        if let Entry::Tool(t) = &mut rt.entries[0] {
            *t = tool("completed", OUT);
        }
        follow(&mut rt, "t1");
        follow(&mut rt, "t1");
        assert_eq!(rt.entries.len(), 2, "one card per call");
        let Entry::Palette(c) = rt.entries[1].clone() else { panic!("{:?}", rt.entries[1]) };
        assert_eq!(c.name, "MIT CSAIL");
        assert_eq!(rt.entries[1].to_json()["kind"], "palette");
        // Another tool's output never makes a card.
        rt.push(Entry::Tool(Tool { id: "t2".into(), ..tool("completed", OUT) }));
        follow(&mut rt, "t2");
        assert_eq!(rt.entries.len(), 3);
        // Saved and loaded with the chat (as JSON), and replayed for a new session.
        let saved = super::super::history::save_entries(&rt.entries);
        let text = serde_json::to_string(&saved).unwrap();
        let back = super::super::history::load_entries(serde_json::from_str(&text).unwrap());
        let Entry::Palette(b) = &back[1] else { panic!("{back:?}") };
        assert_eq!((b.name.as_str(), b.card.as_deref(), b.markdown.as_str()), (c.name.as_str(), c.card.as_deref(), c.markdown.as_str()));
        assert_eq!(b.brand, c.brand, "the brand colours too");
        assert!(super::super::history::replay(&back).contains("(proposed palette: MIT CSAIL)"));
    }

    #[test]
    fn the_markdown_reads_as_roles_adjustments_and_sources() {
        let s = Spec::parse(STANFORD);
        assert_eq!(s.roles.len(), 11);
        assert_eq!(s.roles[0], Role { name: "bg".into(), hex: "#1C0907".into(), rgb: [28, 9, 7], used: "slide background".into() });
        assert_eq!(s.roles[10].used, "hairlines, plot grids");
        assert_eq!(s.notes.len(), 5);
        assert_eq!(
            s.notes[0],
            Note::Adjust {
                label: "primary (title, main)".into(),
                old: ("#8C1515".into(), [0x8C, 0x15, 0x15]),
                new: ("#CD564C".into(), [0xCD, 0x56, 0x4C]),
                ratio: "4.5:1".into(),
                on: Some(("#1C0907".into(), [28, 9, 7])),
            }
        );
        assert_eq!(s.sources, ["https://identity.stanford.edu/design-elements/color/"]);
        assert_eq!(parse_note("made the title larger"), Note::Text("made the title larger".into()));
        // The table built from the JSON alone (no "used for" column) reads too.
        let s = Spec::parse("| Role | Hex | RGB |\n|---|---|---|\n| main | `#a31f34` | 163, 31, 52 |\n");
        assert_eq!(s.roles, [Role { name: "main".into(), hex: "#A31F34".into(), rgb: [163, 31, 52], used: String::new() }]);
        assert!(Spec::parse("no table here").roles.is_empty());
        assert_eq!(short_url("https://www.example.org/brand/"), "example.org/brand");
    }

    #[test]
    fn role_columns_align_and_narrow_rows_take_two_lines() {
        let cols = [52.0, 56.0, 76.0];
        let wide = row_layout(520.0, cols);
        assert!(!wide.second && wide.rgb_x.is_some());
        assert!(wide.role_x >= SWATCH.x + 4.0, "the swatch has room");
        assert!(wide.hex_x >= wide.role_x + cols[0] + 8.0 && wide.rgb_x.unwrap() >= wide.hex_x + cols[1] + 8.0);
        assert!(wide.used_x + wide.used_w <= 520.0 && wide.used_w >= MIN_USED);
        let narrow = row_layout(256.0, cols);
        assert!(narrow.second, "used-for goes under the role: {narrow:?}");
        assert_eq!(narrow.used_x, narrow.role_x);
        let tiny = row_layout(180.0, cols);
        assert!(tiny.rgb_x.is_none(), "RGB moves to the second line too: {tiny:?}");
    }

    #[test]
    fn adjustment_pieces_line_up_or_flow_within_the_width() {
        let widths = vec![vec![80.0, 12.0, 80.0, 52.0, 80.0], vec![80.0, 12.0, 80.0, 44.0, 80.0]];
        let wide = piece_positions(&widths, 400.0);
        assert_eq!(wide[0], wide[1], "columns aligned across rows");
        assert!(wide[0].iter().all(|p| p.1 == 0));
        let narrow = piece_positions(&widths, 200.0);
        for (row, w) in narrow.iter().zip(&widths) {
            for ((x, _), pw) in row.iter().zip(w) {
                assert!(x + pw <= 200.0, "{row:?}");
            }
            for pair in row.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(b.1 > a.1 || b.0 > a.0, "no two pieces in one place: {row:?}");
            }
        }
        assert!(narrow[0].iter().any(|p| p.1 > 0), "it wraps");
    }

    /// Draws `card` `frames` times at `width` and returns the painted swatch rectangles (fills of
    /// the palette's colours) and text rectangles, and the actions.
    fn paint(card: &PaletteCard, width: f32, dark: bool, click: Option<egui::Pos2>) -> (Vec<(Rect, Color32)>, Vec<Rect>, Vec<Action>) {
        use splinx_engine::tex::Typesetter;
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let ts = Arc::new(Typesetter::new(Some(Arc::new(splinx_testkit::fixtures::BoxTypesetter))));
        let mut math = super::super::math::Math::default();
        let waiting = Default::default();
        let mut md = MdCache::default();
        let mut actions = vec![];
        let mut last = None;
        for frame in 0..3 {
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 1200.0))), ..Default::default() };
            if let (Some(p), 2) = (click, frame) {
                input.events = vec![
                    egui::Event::PointerMoved(p),
                    egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() },
                    egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() },
                ];
            }
            let mut out = ctx.run_ui(input, |ui| {
                theme::apply(ui.ctx(), dark);
                let mut env = md_view::Env {
                    suggest_at: None,
                    suggestions: &[],
                    live: false,
                    media: &Default::default(),
                    actions: &mut actions,
                    math: &mut math,
                    typesetter: &ts,
                    waiting: &waiting,
                    account: Default::default(),
                    signing: None,
                };
                egui::CentralPanel::default().show(ui, |ui| draw(ui, 3, card, &mut md, &mut env));
            });
            out.textures_delta.clear();
            last = Some(out);
        }
        let colours: Vec<Color32> = Spec::parse(&card.markdown)
            .roles
            .iter()
            .map(|r| rgb32(r.rgb))
            .chain([0x8C1515u32, 0xB83A33, 0x4D4F53, 0x8F6E6A].map(|c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)))
            .collect();
        let (mut swatches, mut texts) = (vec![], vec![]);
        for s in last.unwrap().shapes {
            match s.shape {
                egui::Shape::Rect(r) if colours.contains(&r.fill) => swatches.push((r.rect, r.fill)),
                egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => texts.push(t.visual_bounding_rect()),
                _ => {}
            }
        }
        (swatches, texts, actions)
    }

    fn stanford() -> PaletteCard {
        PaletteCard {
            tool: "t1".into(),
            name: "Stanford".into(),
            mode: "dark".into(),
            markdown: STANFORD.into(),
            brand: vec![("Cardinal Red".into(), "#8C1515".into()), ("Cool Grey".into(), "#4D4F53".into())],
            ..Default::default()
        }
    }

    #[test]
    fn swatches_never_cover_text_at_any_width_or_theme() {
        for open in [false, true] {
            for dark in [true, false] {
                for width in [260.0, 340.0, 520.0] {
                    let card = PaletteCard { open, ..stanford() };
                    let (swatches, texts, _) = paint(&card, width, dark, None);
                    assert!(swatches.len() >= 22, "a strip and a swatch per role: {}", swatches.len());
                    for (s, _) in &swatches {
                        for t in &texts {
                            assert!(!s.shrink(0.5).intersects(*t), "a swatch {s:?} over text {t:?} (width {width}, open {open})");
                        }
                    }
                    // Role swatches are 28 × 18 and line up in one column.
                    let rows: Vec<Rect> = swatches.iter().map(|s| s.0).filter(|r| (r.size() - SWATCH).length() < 0.01).collect();
                    assert_eq!(rows.len(), 11, "width {width}");
                    assert!(rows.windows(2).all(|w| w[0].left() == w[1].left() && w[1].top() > w[0].bottom()));
                }
            }
        }
    }

    #[test]
    fn the_adjustments_are_folded_until_clicked() {
        let card = stanford();
        assert!(!card.open && !from_tool(&tool("completed", OUT)).unwrap().open, "folded by default");
        let small = |sw: &[(Rect, Color32)]| sw.iter().filter(|s| (s.0.size() - SMALL_SWATCH).length() < 0.01).count();
        let (folded, texts, _) = paint(&card, 400.0, true, None);
        assert_eq!(small(&folded), 2, "the brand colours alone");
        let (open, _, _) = paint(&PaletteCard { open: true, ..stanford() }, 400.0, true, None);
        assert_eq!(small(&open), 2 + 15, "old, new and background per adjustment");
        // A click on the disclosure asks to open it.
        let below = texts
            .iter()
            .filter(|r| r.top() > folded.iter().map(|s| s.0.bottom()).fold(0.0, f32::max))
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap();
        let (_, _, actions) = paint(&card, 400.0, true, Some(below.center()));
        assert!(actions.iter().any(|a| matches!(a, Action::Toggle(3))), "{} actions", actions.len());
        // A click on a role's hex copies it.
        let (sw, _, _) = paint(&card, 400.0, true, None);
        let first = sw.iter().find(|s| (s.0.size() - SWATCH).length() < 0.01).unwrap().0;
        let (_, _, actions) = paint(&card, 400.0, true, Some(first.center()));
        assert!(actions.iter().any(|a| matches!(a, Action::Copy(h) if h == "#1C0907")), "{} actions", actions.len());
    }
}
