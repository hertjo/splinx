//! Paragraph panel: seven alignment buttons, indents, space before/after, Hyphenate, and lists
//! (bulleted, numbered, levels, marker format, start and continue numbering, indent).

use egui::{Ui, vec2};
use serde_json::{Value, json};
use splinx_doc::Justify;

use super::character::text_style;
use super::{pstate, set_pstate};
use crate::SplinxApp;
use crate::theme::Tokens;
use crate::widgets::{self, menu_item};

pub const ALIGNMENTS: [(Justify, &str, &str, &str); 7] = [
    (Justify::Left, "sx-para-left", "Align left", "left"),
    (Justify::Center, "sx-para-center", "Align center", "center"),
    (Justify::Right, "sx-para-right", "Align right", "right"),
    (Justify::JustifyLeft, "sx-para-justify-left", "Justify with last line aligned left", "justifyLeft"),
    (Justify::JustifyCenter, "sx-para-justify-center", "Justify with last line aligned center", "justifyCenter"),
    (Justify::JustifyRight, "sx-para-justify-right", "Justify with last line aligned right", "justifyRight"),
    (Justify::JustifyAll, "sx-para-justify-all", "Justify all lines", "justifyAll"),
];

/// Paragraph attributes apply to the whole text object (ending a Type tool typing session first).
fn format(app: &mut SplinxApp, p: Value) {
    para_cmd(app, "text.setFormat", p);
}

fn para_cmd(app: &mut SplinxApp, cmd: &str, mut p: Value) {
    if let Some((id, _, _)) = super::character::text_editing(app) {
        super::character::end_typing(app);
        p["ids"] = json!([id.0]);
    }
    app.run(cmd, p).ok();
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some((_, para)) = text_style(app) else {
        super::empty_state(ui, "pilcrow", tl!("No text selected"), tl!("Select a text object to edit its paragraph attributes."));
        return;
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (j, icon, tip, id) in ALIGNMENTS {
            if widgets::icon_button(ui, icon, tip, para.justify == j, 28.0).clicked() {
                para_cmd(app, "text.setStyle", json!({"justify": id}));
            }
        }
    });
    ui.add_space(4.0);
    let fw = ((ui.available_width() - 66.0) / 2.0).clamp(60.0, 100.0);
    // Indents and paragraph spacing are distances (General); type sizes follow Units ▸ Type.
    let unit = app.session.general_unit();
    let label = |ui: &mut Ui, s: &str, tip: &str| {
        ui.add_sized(vec2(22.0, 24.0), egui::Label::new(egui::RichText::new(s).size(11.5).strong().color(t.text))).on_hover_text(tip);
    };
    egui::Grid::new("para-grid").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
        label(ui, "→|", tl!("Left Indent"));
        if let Some(v) = widgets::spin_field(ui, "pa-li", Some(para.left_indent), unit, fw, 1.0, -1296.0, &[]) {
            format(app, json!({"leftIndent": v}));
        }
        label(ui, "|←", tl!("Right Indent"));
        if let Some(v) = widgets::spin_field(ui, "pa-ri", Some(para.right_indent), unit, fw, 1.0, -1296.0, &[]) {
            format(app, json!({"rightIndent": v}));
        }
        ui.end_row();
        label(ui, "1→", tl!("First-line Left Indent"));
        if let Some(v) = widgets::spin_field(ui, "pa-fi", Some(para.first_line_indent), unit, fw, 1.0, -1296.0, &[]) {
            format(app, json!({"firstLineIndent": v}));
        }
        ui.label("");
        ui.label("");
        ui.end_row();
        label(ui, "↑¶", tl!("Space Before Paragraph"));
        if let Some(v) = widgets::spin_field(ui, "pa-sb", Some(para.space_before), unit, fw, 1.0, 0.0, &[]) {
            format(app, json!({"spaceBefore": v}));
        }
        label(ui, "↓¶", tl!("Space After Paragraph"));
        if let Some(v) = widgets::spin_field(ui, "pa-sa", Some(para.space_after), unit, fw, 1.0, 0.0, &[]) {
            format(app, json!({"spaceAfter": v}));
        }
        ui.end_row();
    });
    ui.add_space(4.0);
    if !pstate::<bool>(ui.ctx(), "pa-hide-options") && widgets::check(ui, tl!("Hyphenate"), para.hyphenate, true) {
        format(app, json!({"hyphenate": !para.hyphenate}));
    }
    // Japanese composition: how punctuation is spaced (JLREQ 3.1).
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Mojikumi"));
        let sets = [tl!("None"), tl!("Line-end Punctuation Half Width")];
        let current = if para.mojikumi == splinx_doc::Mojikumi::LineEndHalf { sets[1] } else { sets[0] };
        // Already translated: shown as they are.
        if let Some(i) = widgets::dropdown_names(ui, "pa-mojikumi", current, &sets, ui.available_width() - 4.0) {
            format(app, json!({"mojikumi": if i == 1 { "lineEndHalf" } else { "none" }}));
        }
    });
    ui.add_space(6.0);
    lists(app, ui, &para);
}

/// Bullets offered, each with the bullets of the deeper levels.
pub const BULLETS: [&str; 6] = ["•", "–", "◦", "▪", "‣", "→"];
/// Number formats offered: the first level's, with the deeper levels' after it.
pub const NUMBER_FORMATS: [[&str; 3]; 7] =
    [["1.", "a)", "i."], ["1)", "a)", "i)"], ["(1)", "(a)", "(i)"], ["a)", "i.", "1."], ["A.", "1.", "a)"], ["i.", "a)", "1."], ["I.", "A.", "1."]];

/// The bullets of a list starting with `b`: then the defaults it isn't.
fn bullet_levels(b: &str) -> Vec<&str> {
    std::iter::once(b).chain(["•", "–", "◦"].into_iter().filter(|x| *x != b)).take(3).collect()
}

/// Make the paragraphs one level deeper (`delta` 1) or shallower (-1): those the Type tool's
/// selection touches, else all of the selected text.
fn list_level(app: &mut SplinxApp, delta: i64) {
    let mut p = json!({ "delta": delta });
    let editing = super::character::text_editing(app);
    if let Some((id, a, b)) = editing {
        super::character::end_typing(app);
        p = json!({ "ids": [id.0], "start": a, "end": b, "delta": delta });
    }
    match app.run("text.list.indent", p) {
        Ok(r) if editing.is_some() => {
            app.session.set_tool_option("select", &json!({ "start": r["start"], "end": r["end"] }));
            app.sync_views();
        }
        Ok(_) => {}
        Err(e) => app.status(e),
    }
}

fn lists(app: &mut SplinxApp, ui: &mut Ui, para: &splinx_doc::ParaStyle) {
    use splinx_doc::text::ListKind;
    let kind = para.list.as_ref().map(|l| l.kind);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        widgets::dim_label(ui, tl!("List"));
        ui.add_space(6.0);
        if widgets::icon_button(ui, "sx-list-bullet", tl!("Bulleted list"), kind == Some(ListKind::Bullet), 28.0).clicked() {
            let cmd = if kind == Some(ListKind::Bullet) { "text.list.none" } else { "text.list.bullets" };
            para_cmd(app, cmd, json!({}));
        }
        if widgets::icon_button(ui, "sx-list-number", tl!("Numbered list"), kind == Some(ListKind::Number), 28.0).clicked() {
            let cmd = if kind == Some(ListKind::Number) { "text.list.none" } else { "text.list.numbers" };
            para_cmd(app, cmd, json!({}));
        }
        ui.add_space(6.0);
        if widgets::icon_button(ui, "sx-list-outdent", tl!("Decrease list level"), false, 28.0).clicked() {
            list_level(app, -1);
        }
        if widgets::icon_button(ui, "sx-list-indent", tl!("Increase list level (Tab at an item's start)"), false, 28.0).clicked() {
            list_level(app, 1);
        }
    });
    let Some(l) = para.list.as_ref() else { return };
    let unit = app.session.general_unit();
    ui.add_space(2.0);
    ui.horizontal(|ui| match l.kind {
        ListKind::Bullet => {
            widgets::dim_label(ui, tl!("Bullet"));
            let cur = l.bullets.first().map_or("•", String::as_str);
            if let Some(i) = widgets::dropdown_names(ui, "pa-bullet", cur, &BULLETS, 64.0) {
                para_cmd(app, "text.list.set", json!({ "bullets": bullet_levels(BULLETS[i]) }));
            }
        }
        ListKind::Number => {
            widgets::dim_label(ui, tl!("Format"));
            let cur = l.numbers.first().map_or("1.", String::as_str);
            let names: Vec<&str> = NUMBER_FORMATS.iter().map(|f| f[0]).collect();
            if let Some(i) = widgets::dropdown_names(ui, "pa-numbers", cur, &names, 64.0) {
                para_cmd(app, "text.list.set", json!({ "numbers": NUMBER_FORMATS[i] }));
            }
            widgets::dim_label(ui, tl!("Start"));
            if let Some(v) = widgets::spin_plain(ui, "pa-list-start", f64::from(l.first_number()), "", 0, 48.0, 1.0, 0.0, &[]) {
                para_cmd(app, "text.list.set", json!({ "start": v.round().max(0.0), "continue": false }));
            }
        }
    });
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Indent"));
        if let Some(v) = widgets::spin_field(ui, "pa-list-indent", l.indent, unit, 80.0, 1.0, 0.0, &[]) {
            para_cmd(app, "text.list.set", json!({ "indent": v }));
        }
        if l.kind == ListKind::Number && widgets::check(ui, tl!("Continue numbering"), l.continue_numbering, true) {
            para_cmd(app, "text.list.set", json!({ "continue": !l.continue_numbering }));
        }
    });
}

pub fn menu(app: &mut SplinxApp, ui: &mut Ui) {
    let has = text_style(app).is_some();
    let hidden: bool = pstate(ui.ctx(), "pa-hide-options");
    if menu_item(ui, if hidden { tl!("Show Options") } else { tl!("Hide Options") }, true, false) {
        set_pstate(ui.ctx(), "pa-hide-options", !hidden);
    }
    ui.separator();
    for l in [tl!("Roman Hanging Punctuation"), tl!("Justification…"), tl!("Hyphenation…")] {
        menu_item(ui, l, false, false);
    }
    ui.separator();
    menu_item(ui, tl!("Single-line Composer"), false, false);
    menu_item(ui, tl!("Every-line Composer"), false, true);
    ui.separator();
    if menu_item(ui, tl!("Reset Panel"), has, false) {
        para_cmd(app, "text.setStyle", json!({"justify": "left"}));
        format(app, json!({"leftIndent": 0, "rightIndent": 0, "firstLineIndent": 0, "spaceBefore": 0, "spaceAfter": 0, "hyphenate": false}));
    }
}
