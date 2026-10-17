//! Type › Equation Settings: the document's equation font and LaTeX preamble (macros such as
//! `\newcommand{\R}{\mathbb{R}}`, packages).
//!
//! Fields: `font` (a font preset id) and `preamble` (`equation.preamble` reports and takes them).
//! OK typesets every equation in the document with the new settings in the background, with
//! progress in the status bar, then changes them all as one undo step
//! ([`crate::equations::apply_settings`]); when one doesn't typeset, nothing changes.

use serde_json::{Value, json};
use splinx_doc::equation::TEX_FONTS;

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

pub const KIND: &str = "equationSettings";

pub(super) const SPEC: DialogSpec =
    DialogSpec { heading: |_| tl!("Equation Settings").into(), body, confirm, min_width: 480.0, max_width: Some(520.0), ..DialogSpec::FORM };

const LABEL: f32 = 76.0;

/// Open Equation Settings on the active document's.
pub fn open(app: &mut SplinxApp) -> Result<Value, String> {
    let v = app.session.execute("equation.preamble", &json!({})).map_err(|e| e.to_string())?;
    let fields = json!({ "font": v["font"], "preamble": v["preamble"], "__equations": v["equations"] });
    app.ui.dialog = Some(Dialog::new(KIND, fields));
    Ok(json!({ "dialog": KIND }))
}

fn body(_: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let fonts: Vec<(&str, &str)> = TEX_FONTS.iter().map(|f| (f.id, f.label)).collect();
    form::choice(ui, d, "font", tl!("Font:"), (LABEL, 220.0), &fonts);
    ui.add_space(8.0);
    widgets::label_row(ui, tl!("Preamble:"), LABEL, |ui| {
        widgets::dim_label(ui, tl!("Macros and packages, before \\begin{document}"));
    });
    let mut s = d.str("preamble");
    let r = egui::Frame::NONE
        .fill(t.code_bg)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut s)
                    .id(egui::Id::new("equation-preamble"))
                    .frame(egui::Frame::NONE)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(ui.available_width())
                    .desired_rows(7)
                    .hint_text("\\newcommand{\\R}{\\mathbb{R}}"),
            )
        });
    if r.inner.changed() {
        d.fields.insert("preamble".into(), Value::String(s));
    }
    if r.inner.has_focus() {
        // Enter makes a new line here, not OK.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    ui.add_space(6.0);
    let n = d.fields.get("__equations").and_then(Value::as_u64).unwrap_or(0);
    let note = match n {
        0 => tl!("New equations in this document use these settings.").to_string(),
        n => crate::i18n::tn(n, "OK typesets the document's {n} equation again.", "OK typesets the document's {n} equations again."),
    };
    widgets::dim_label(ui, &note);
    false
}

/// Close, then typeset in the background (an error shows in the status bar).
fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let params = json!({ "font": d.str("font"), "preamble": d.str("preamble") });
    app.ui.dialog = None;
    let ctx = app.equations.ctx.clone().unwrap_or_default();
    crate::equations::apply_settings(app, &ctx, params)
}
