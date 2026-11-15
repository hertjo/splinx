//! File › Import TikZ…: TikZ code pasted into a code box (with an optional preamble), a preview
//! compiled in the background (Preview, ⌘↩), and Place, which puts the figure at the centre of the
//! view as one group of editable paths (`file.importTikz`).
//!
//! Fields: `code`, `preamble`. OK compiles first when the preview isn't of this code: the dialog
//! stays open, showing "Compiling…", and closes once the figure is placed; a LaTeX error shows in
//! the preview, with its line.

use serde_json::{Value, json};
use splinx_engine::tikz::TikzSource;

use super::DialogSpec;
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

pub const KIND: &str = "importTikz";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Import TikZ").into(),
    body,
    confirm,
    ok: Some("Place"),
    min_width: 640.0,
    max_width: Some(720.0),
    ..DialogSpec::FORM
};

/// The preview's height (points).
const PREVIEW_H: f32 = 220.0;

/// An example the empty code box shows.
const HINT: &str = "\\begin{tikzpicture}\n  \\draw[->] (0,0) -- (2,1) node[right] {$f(x)$};\n\\end{tikzpicture}";

/// Open Import TikZ, with `code` in its code box (pasted text, a file's figure) and its preview
/// started.
pub fn open(app: &mut SplinxApp, code: Option<String>) -> Value {
    let code = code.unwrap_or_default();
    app.tikz.place = None;
    app.ui.dialog = Some(Dialog::new(KIND, json!({ "code": code, "preamble": "" })));
    if !code.trim().is_empty()
        && let Some(ctx) = app.equations.ctx.clone()
    {
        crate::tikz::request_preview(app, &ctx, TikzSource::new(code));
    }
    json!({ "dialog": KIND })
}

fn source(d: &Dialog) -> TikzSource {
    TikzSource { code: d.str("code"), preamble: d.str("preamble"), libraries: vec![] }
}

/// A monospace text box in the code style. Returns its response.
fn code_box(ui: &mut egui::Ui, d: &mut Dialog, key: &str, id: &str, rows: usize, hint: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let mut s = d.str(key);
    let r = egui::Frame::NONE
        .fill(t.code_bg)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(id).max_height(rows as f32 * 15.0 + 8.0).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut s)
                        .id(egui::Id::new(id))
                        .frame(egui::Frame::NONE)
                        .font(egui::TextStyle::Monospace)
                        .code_editor()
                        .desired_width(ui.available_width())
                        .desired_rows(rows)
                        .hint_text(hint),
                )
            })
        });
    let resp = r.inner.inner;
    if resp.changed() {
        d.fields.insert(key.into(), Value::String(s));
    }
    if resp.has_focus() {
        // Enter makes a new line here, not OK.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    resp
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    widgets::dim_label(ui, tl!("Paste a tikzpicture, its drawing commands, or a whole LaTeX document."));
    ui.add_space(6.0);
    let focus = ui.data_mut(|m| m.remove_temp::<bool>(widgets::dialog_focus_flag())).is_some();
    let code = code_box(ui, d, "code", "tikz-code", 12, HINT);
    if focus {
        code.request_focus();
    }
    ui.add_space(8.0);
    widgets::label_row(ui, tl!("Preamble:"), 76.0, |ui| {
        widgets::dim_label(ui, tl!("Optional: packages and macros the figure needs"));
    });
    code_box(ui, d, "preamble", "tikz-preamble", 3, "\\usepackage{xcolor}\n\\newcommand{\\R}{\\mathbb{R}}");
    ui.add_space(10.0);
    // ⌘↩ (or the button) previews.
    let src = source(d);
    let preview_key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
    let mut ask = preview_key;
    ui.horizontal(|ui| {
        ask |= widgets::secondary_button(ui, tl!("Preview")).on_hover_text(tl!("Compile the figure with LaTeX and show it (⌘↩)")).clicked();
        ui.add_space(8.0);
        let p = &app.tikz.preview;
        let (msg, color) = if app.tikz.place.is_some() || p.requested.is_some() {
            (tl!("Compiling…").to_string(), t.text_dim)
        } else if p.src.as_ref().is_some_and(|s| *s != src) && (p.texture.is_some() || p.error.is_some()) {
            (tl!("The preview shows an earlier version").to_string(), t.text_dim)
        } else {
            (String::new(), t.text_dim)
        };
        ui.label(egui::RichText::new(msg).size(11.5).color(color));
    });
    if ask && !src.code.trim().is_empty() {
        let ctx = ui.ctx().clone();
        crate::tikz::request_preview(app, &ctx, src.clone());
    }
    ui.add_space(6.0);
    // The preview: the figure on white (as on paper), fitted.
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), PREVIEW_H), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, egui::Color32::WHITE);
    ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let p = &app.tikz.preview;
    // Messages are labels (read by screen readers and the tests), put in the preview's box.
    let inner = rect.shrink(12.0);
    let note = |ui: &mut egui::Ui, text: egui::RichText, layout: egui::Layout| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| ui.add(egui::Label::new(text).wrap()));
    };
    match (&p.error, &p.texture) {
        (Some(e), _) => note(ui, egui::RichText::new(e).monospace().size(11.5).color(t.error), egui::Layout::top_down(egui::Align::Min)),
        (None, Some(tex)) => {
            let ppp = ui.ctx().pixels_per_point();
            let size = egui::vec2(p.size[0] as f32, p.size[1] as f32) / ppp;
            let k = (inner.width() / size.x.max(1.0)).min(inner.height() / size.y.max(1.0)).min(ppp);
            let r = egui::Rect::from_center_size(rect.center(), size * k);
            ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        (None, None) => {
            let msg = if crate::tikz::busy(app) { tl!("Compiling…") } else { tl!("Preview the figure here before placing it") };
            note(
                ui,
                egui::RichText::new(msg).size(12.5).color(egui::Color32::from_gray(140)),
                egui::Layout::centered_and_justified(egui::Direction::TopDown),
            );
        }
    }
    ui.add_space(6.0);
    widgets::dim_label(ui, tl!("The figure comes in at its size in TikZ (1 pt = 1 pt) as editable paths; text as outlines."));
    false
}

/// Place: the figure at the centre of the view, once it is compiled (see the module docs).
fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let src = source(d);
    if src.code.trim().is_empty() {
        return Err(tl!("Paste the TikZ code to import first").into());
    }
    let Some(doc) = app.session.active().map(|s| s.uid) else { return Err("no active document".into()) };
    let mut params = json!({ "code": src.code, "preamble": src.preamble });
    if let Some(v) = app.view() {
        params["at"] = json!([v.center.x, v.center.y]);
    }
    let compiler = app.session.tikz.clone();
    match compiler.cached(&src) {
        Some(Ok(_)) => {
            let r = app.run("file.importTikz", params);
            match &r {
                Ok(_) => app.ui.dialog = None,
                Err(e) => app.tikz.preview.error = Some(e.clone()),
            }
            r
        }
        Some(Err(splinx_engine::tikz::TikzFailure::Latex(m))) => {
            let p = &mut app.tikz.preview;
            p.src = Some(src);
            p.texture = None;
            p.error = Some(m.clone());
            Err(m)
        }
        _ => {
            // Compiled (with its preview) in the background; placed when it arrives (crate::tikz::poll).
            let ctx = app.equations.ctx.clone().unwrap_or_default();
            app.tikz.place = Some((doc, params));
            app.tikz.preview.requested = None;
            crate::tikz::request_preview(app, &ctx, src);
            Ok(json!({ "compiling": true }))
        }
    }
}
