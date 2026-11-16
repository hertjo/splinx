//! File › Import TikZ… and Object › Edit TikZ…: TikZ code in a code editor (line numbers, LaTeX
//! colours, the line of a LaTeX error marked with its message), a preamble, an Examples menu, a
//! live preview compiled in the background about 0.7 s after typing stops, the size the figure
//! comes in at and how its labels come in. Place puts the figure at the centre of the view
//! (`file.importTikz`); editing a placed figure, Update compiles it again in place (`replace`).
//!
//! Fields: `code`, `preamble`, `size` (`natural` | `width` | `scale`, and `keep` when editing),
//! `width` (pt), `scale` (%), `labels` (`text` | `outlines`), `live`, and when editing `replace`
//! (the figure's id) and `dir` (the folder of the file it came from). Place compiles first when
//! the figure isn't compiled yet: the dialog stays open, showing "Compiling…" with the time, and
//! closes once the figure is placed. The code and options are remembered for the next time.

use serde_json::{Value, json};
use splinx_engine::tikz::{TikzFailure, TikzSource};
use splinx_engine::tikz_examples::EXAMPLES;

use super::DialogSpec;
use crate::code_editor::{self, Decor, Marker};
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

pub const KIND: &str = "importTikz";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |d| if d.fields.get("replace").is_some_and(|v| !v.is_null()) { tl!("Edit TikZ").into() } else { tl!("Import TikZ").into() },
    body,
    confirm,
    ok: Some("Place"),
    ok_label: Some(|app| if app.tikz.editing.is_some() { "Update" } else { "Place" }),
    min_width: 980.0,
    max_width: Some(1040.0),
    ..DialogSpec::FORM
};

/// The editor's and the preview's height (points).
const EDITOR_H: f32 = 320.0;
const PREAMBLE_H: f32 = 74.0;
/// The live preview compiles this long after typing stops (seconds).
const LIVE_DELAY: f64 = 0.7;

/// The fields a new dialog starts with: the last ones used, else an example.
fn fresh(app: &SplinxApp, code: Option<String>) -> Value {
    let mut f = app.tikz.last.clone().unwrap_or_else(|| {
        json!({ "code": EXAMPLES.first().map_or("", |e| e.code), "preamble": "", "size": "natural", "width": 300.0, "scale": 100.0, "labels": "text", "live": true })
    });
    if let Some(c) = code {
        f["code"] = json!(c);
    }
    if let Some(o) = f.as_object_mut() {
        o.remove("replace");
        o.remove("dir");
        if o.get("size").and_then(Value::as_str) == Some("keep") {
            o.insert("size".into(), json!("natural"));
        }
    }
    f
}

/// Open Import TikZ with `code` (pasted text) or the code used last, its preview started.
pub fn open(app: &mut SplinxApp, code: Option<String>) -> Value {
    let fields = fresh(app, code);
    app.tikz.place = None;
    app.tikz.editing = None;
    let d = Dialog::new(KIND, fields);
    start(app, d);
    json!({ "dialog": KIND })
}

/// Open the dialog on the placed TikZ figure `id`, to edit its code and update it in place.
pub fn open_edit(app: &mut SplinxApp, id: u64) -> Result<Value, String> {
    let fig = app
        .session
        .active()
        .and_then(|st| st.doc.node(splinx_doc::NodeId(id)))
        .and_then(|n| n.tikz.as_deref().cloned())
        .ok_or_else(|| tl!("That isn't a TikZ figure").to_string())?;
    let last = app.tikz.last.clone().unwrap_or_default();
    let fields = json!({
        "code": fig.code, "preamble": fig.preamble, "size": "keep",
        "width": last.get("width").cloned().unwrap_or(json!(300.0)), "scale": last.get("scale").cloned().unwrap_or(json!(100.0)),
        "labels": fig.labels.id(), "live": last.get("live").cloned().unwrap_or(json!(true)), "replace": id, "dir": fig.dir,
    });
    app.tikz.place = None;
    app.tikz.editing = Some(id);
    start(app, Dialog::new(KIND, fields));
    Ok(json!({ "dialog": KIND, "replace": id }))
}

fn start(app: &mut SplinxApp, d: Dialog) {
    let src = source(&d);
    app.ui.dialog = Some(d);
    if let Some(ctx) = app.equations.ctx.clone() {
        let compiler = app.session.tikz.clone();
        app.tikz.jobs.warm(&compiler, &ctx);
        if let Some(src) = src {
            crate::tikz::request_preview(app, &ctx, src);
        }
    }
}

/// Keep the open dialog's code and options for the next time it opens (not an edit's).
pub fn remember(app: &mut SplinxApp) {
    if let Some(d) = app.ui.dialog.as_ref().filter(|d| d.kind == KIND && !d.fields.get("replace").is_some_and(|v| !v.is_null())) {
        app.tikz.last = Some(Value::Object(d.fields.clone()));
    }
}

/// The `file.importTikz` params for the source alone (code, preamble, labels, folder).
fn source_params(d: &Dialog) -> Value {
    let mut p =
        json!({ "code": d.str("code"), "preamble": d.str("preamble"), "labels": if d.str("labels") == "outlines" { "outlines" } else { "text" } });
    if let Some(dir) = d.fields.get("dir").filter(|v| v.is_string()) {
        p["dir"] = dir.clone();
    }
    p
}

/// What the dialog compiles (as `file.importTikz` would), or None without code.
fn source(d: &Dialog) -> Option<TikzSource> {
    if d.str("code").trim().is_empty() {
        return None;
    }
    splinx_engine::tikz::source_of(&source_params(d)).ok()
}

/// The 1-based line a LaTeX error names, in the code (`line 3: …`) or the preamble
/// (`preamble line 2: …`), and the message without it.
pub fn error_line(msg: &str) -> Option<(bool, usize, String)> {
    let (preamble, rest) = match msg.strip_prefix("preamble line ") {
        Some(r) => (true, r),
        None => (false, msg.strip_prefix("line ")?),
    };
    let (n, text) = rest.split_once(": ")?;
    Some((preamble, n.parse().ok()?, text.to_string()))
}

/// A code box: line numbers, LaTeX colours, the error line marked with its message.
fn editor(
    ui: &mut Ui,
    d: &mut Dialog,
    key: &str,
    height: f32,
    error: Option<(usize, &str)>,
    focus: bool,
    reveal: bool,
) -> code_editor::EditorResponse {
    let t = Tokens::get(ui.ctx());
    let mut text = d.str(key);
    let markers: Vec<Marker> = error.map(|(line, _)| Marker { line, error: true }).into_iter().collect();
    let width = ui.available_width();
    let r = egui::Frame::NONE
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(egui::CornerRadius::same(4))
        .show(ui, |ui| {
            ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
            ui.allocate_ui(egui::vec2(width - 2.0, height), |ui| {
                ui.set_min_size(egui::vec2(width - 2.0, height));
                let salt = format!("tikz-{key}");
                let r = code_editor::show(
                    ui,
                    &salt,
                    &mut text,
                    &markers,
                    None,
                    &Decor { latex: true, note: error, reveal: error.filter(|_| reveal).map(|(l, _)| l), ..Default::default() },
                );
                if focus {
                    let id = code_editor::editor_id(ui, &salt);
                    ui.memory_mut(|m| m.request_focus(id));
                }
                r
            })
            .inner
        })
        .inner;
    if r.changed {
        d.fields.insert(key.into(), Value::String(text));
    }
    r
}

use egui::Ui;

fn body(app: &mut SplinxApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let now = ui.input(|i| i.time);
    let editing = d.fields.get("replace").is_some_and(|v| !v.is_null());
    // ⌘↩ previews (the editor takes it itself when it has the keyboard).
    let mut ask = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
    // The LaTeX error the preview shows, on its line.
    let err = app.tikz.preview.error.clone().filter(|_| app.tikz.preview.src == source(d));
    let parsed = err.as_deref().and_then(error_line);
    let code_err = parsed.as_ref().filter(|(pre, _, _)| !pre).map(|(_, n, m)| (*n, m.as_str()));
    let pre_err = parsed.as_ref().filter(|(pre, _, _)| *pre).map(|(_, n, m)| (*n, m.as_str()));
    // A new error: its line is scrolled into view (once).
    let reveal = err.is_some() && d.fields.get("__revealed").and_then(Value::as_str) != err.as_deref();
    if reveal && let Some(e) = &err {
        d.fields.insert("__revealed".into(), json!(e));
    }
    let mut changed = false;
    ui.horizontal_top(|ui| {
        let left = ui.available_width() * 0.56;
        // Left: the code and the preamble.
        ui.allocate_ui_with_layout(egui::vec2(left, EDITOR_H + PREAMBLE_H + 70.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(left);
            ui.horizontal(|ui| {
                widgets::dim_label(ui, tl!("A tikzpicture, its drawing commands, or a whole LaTeX document"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button(tl!("Examples"), |ui| {
                        ui.set_min_width(240.0);
                        for ex in EXAMPLES {
                            if ui.button(ex.label).clicked() {
                                d.fields.insert("code".into(), json!(ex.code));
                                d.fields.insert("preamble".into(), json!(""));
                                ask = true;
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(tl!("Start from a well-made figure"));
                });
            });
            ui.add_space(4.0);
            let focus = ui.data_mut(|m| m.remove_temp::<bool>(widgets::dialog_focus_flag())).is_some();
            let r = editor(ui, d, "code", EDITOR_H, code_err, focus, reveal);
            changed |= r.changed;
            ask |= r.run;
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tl!("Preamble")).size(12.0).color(t.text));
                widgets::dim_label(ui, tl!("Packages and macros the figure needs (optional)"));
            });
            ui.add_space(3.0);
            let r = editor(ui, d, "preamble", PREAMBLE_H, pre_err, false, reveal);
            changed |= r.changed;
            ask |= r.run;
        });
        ui.add_space(14.0);
        // Right: the preview, then the options.
        ui.vertical(|ui| {
            preview(app, ui, d);
            ui.add_space(10.0);
            options(ui, d, editing);
        });
    });
    // Live preview: compiled once typing has stopped for a moment.
    if changed {
        d.fields.insert("__edited".into(), json!(now));
    }
    let src = source(d);
    if let Some(at) = d.fields.get("__edited").and_then(Value::as_f64) {
        if d.bool("live") && now - at >= LIVE_DELAY {
            d.fields.remove("__edited");
            ask = true;
        } else if d.bool("live") {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((LIVE_DELAY - (now - at)).max(0.02)));
        }
    }
    if ask && let Some(src) = src {
        let ctx = ui.ctx().clone();
        crate::tikz::request_preview(app, &ctx, src);
    }
    if !editing {
        let mut f = d.fields.clone();
        f.remove("__edited");
        f.remove("__revealed");
        app.tikz.last = Some(Value::Object(f));
    }
    false
}

/// The preview: the figure on white (as on paper), fitted; a spinner and the time while LaTeX
/// works; LaTeX's error when it fails.
fn preview(app: &mut SplinxApp, ui: &mut Ui, d: &Dialog) {
    let t = Tokens::get(ui.ctx());
    let src = source(d);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), EDITOR_H - 40.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, egui::Color32::WHITE);
    ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let p = &app.tikz.preview;
    let inner = rect.shrink(12.0);
    let note = |ui: &mut Ui, text: egui::RichText, layout: egui::Layout| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| ui.add(egui::Label::new(text).wrap()));
    };
    match (&p.error, &p.texture) {
        (Some(e), _) => note(ui, egui::RichText::new(e).monospace().size(11.5).color(t.error), egui::Layout::top_down(egui::Align::Min)),
        (None, Some(tex)) => {
            let ppp = ui.ctx().pixels_per_point();
            let size = egui::vec2(p.size[0] as f32, p.size[1] as f32) / ppp;
            let k = (inner.width() / size.x.max(1.0)).min(inner.height() / size.y.max(1.0)).min(ppp);
            let r = egui::Rect::from_center_size(rect.center(), size * k);
            let tint = if p.requested.is_some() { egui::Color32::from_white_alpha(150) } else { egui::Color32::WHITE };
            ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
        }
        (None, None) if !crate::tikz::busy(app) => note(
            ui,
            egui::RichText::new(tl!("The preview shows here")).size(12.5).color(egui::Color32::from_gray(140)),
            egui::Layout::centered_and_justified(egui::Direction::TopDown),
        ),
        (None, None) => {}
    }
    // The state under the picture: compiling (with the time), out of date, or nothing.
    let status = egui::Rect::from_min_size(rect.left_bottom() + egui::vec2(0.0, 6.0), egui::vec2(rect.width(), 18.0));
    ui.allocate_rect(status, egui::Sense::hover());
    ui.scope_builder(egui::UiBuilder::new().max_rect(status).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        if let Some(secs) = crate::tikz::waiting_for(app) {
            ui.add(egui::Spinner::new().size(13.0).color(t.text_dim));
            let mut msg = crate::i18n::fmt(tl!("Compiling… {s} s"), &[("s", &format!("{secs:.1}"))]);
            if secs > 3.0 {
                msg.push_str(tl!(" (the first figure takes longer: LaTeX fetches the packages it uses once)"));
            }
            ui.label(egui::RichText::new(msg).size(11.5).color(t.text_dim));
        } else if p_outdated(app, src.as_ref()) {
            ui.label(egui::RichText::new(tl!("The preview shows an earlier version (⌘↩ to update)")).size(11.5).color(t.text_dim));
        } else if app.tikz.preview.texture.is_some() && app.tikz.preview.error.is_none() {
            ui.label(egui::RichText::new(tl!("Up to date")).size(11.5).color(t.text_dim));
        }
    });
}

fn p_outdated(app: &SplinxApp, src: Option<&TikzSource>) -> bool {
    let p = &app.tikz.preview;
    p.src.is_some() && p.src.as_ref() != src && (p.texture.is_some() || p.error.is_some())
}

/// Size, labels and live preview.
fn options(ui: &mut Ui, d: &mut Dialog, editing: bool) {
    let t = Tokens::get(ui.ctx());
    let label = |ui: &mut Ui, s: &str| {
        ui.label(egui::RichText::new(s).size(12.0).color(t.text));
    };
    label(ui, tl!("Size"));
    let size = d.str("size");
    let set = |d: &mut Dialog, v: &str| {
        d.fields.insert("size".into(), json!(v));
    };
    if editing && widgets::radio(ui, tl!("Keep its size and place"), size == "keep", true) {
        set(d, "keep");
    }
    if widgets::radio(ui, tl!("Natural size (1 pt = 1 pt)"), size == "natural" || size.is_empty(), true) {
        set(d, "natural");
    }
    ui.horizontal(|ui| {
        if widgets::radio(ui, tl!("Fit to width:"), size == "width", true) {
            set(d, "width");
        }
        if let Some(w) = widgets::plain_field(ui, "tikz-width", d.f64("width", 300.0), " pt", 1, 70.0) {
            d.fields.insert("width".into(), json!(w.clamp(1.0, 100_000.0)));
            set(d, "width");
        }
    });
    ui.horizontal(|ui| {
        if widgets::radio(ui, tl!("Scale:"), size == "scale", true) {
            set(d, "scale");
        }
        if let Some(s) = widgets::plain_field(ui, "tikz-scale", d.f64("scale", 100.0), " %", 0, 70.0) {
            d.fields.insert("scale".into(), json!(s.clamp(1.0, 10_000.0)));
            set(d, "scale");
        }
    });
    ui.add_space(8.0);
    label(ui, tl!("Labels as"));
    let outlines = d.str("labels") == "outlines";
    ui.horizontal(|ui| {
        if widgets::radio(ui, tl!("Editable text"), !outlines, true) {
            d.fields.insert("labels".into(), json!("text"));
            d.fields.insert("__edited".into(), json!(0.0));
        }
        if widgets::radio(ui, tl!("Outlines"), outlines, true) {
            d.fields.insert("labels".into(), json!("outlines"));
            d.fields.insert("__edited".into(), json!(0.0));
        }
    })
    .response
    .on_hover_text(tl!("Editable text: plain labels as type in LaTeX's font, maths as live equations. Outlines: every glyph as a path."));
    ui.add_space(8.0);
    let live = d.bool("live");
    if widgets::check(ui, tl!("Live preview"), live, true) {
        d.fields.insert("live".into(), json!(!live));
    }
}

/// The `file.importTikz` params the dialog's Place (or Update) sends.
fn place_params(app: &SplinxApp, d: &Dialog) -> Value {
    let mut params = source_params(d);
    match d.str("size").as_str() {
        "width" => params["width"] = json!(d.f64("width", 300.0)),
        "scale" => params["scale"] = json!(d.f64("scale", 100.0) / 100.0),
        _ => {}
    }
    match d.fields.get("replace").filter(|v| !v.is_null()) {
        Some(id) => {
            params["replace"] = id.clone();
            if d.str("size") == "natural" {
                params["scale"] = json!(1.0);
            }
        }
        None => {
            if let Some(v) = app.view() {
                params["at"] = json!([v.center.x, v.center.y]);
            }
        }
    }
    params
}

/// Place (or Update): the figure at the centre of the view, or in place of the one edited, once
/// it is compiled (see the module docs).
fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let Some(src) = source(d) else { return Err(tl!("Write or paste the TikZ code to import first").into()) };
    let Some(doc) = app.session.active().map(|s| s.uid) else { return Err("no active document".into()) };
    let params = place_params(app, d);
    let compiler = app.session.tikz.clone();
    match compiler.cached(&src) {
        Some(Ok(_)) => {
            let r = app.run("file.importTikz", params);
            match &r {
                Ok(_) => {
                    if d.fields.get("replace").is_none_or(Value::is_null) {
                        app.tikz.last = Some(Value::Object(d.fields.clone()));
                    }
                    app.ui.dialog = None;
                    app.tikz.editing = None;
                }
                Err(e) => app.tikz.preview.error = Some(e.clone()),
            }
            r
        }
        Some(Err(TikzFailure::Latex(m))) => {
            let p = &mut app.tikz.preview;
            p.src = Some(src);
            p.texture = None;
            p.error = Some(m.clone());
            Err(m)
        }
        _ => {
            // Compiled (with its preview) in the background; placed when it arrives (crate::tikz::poll).
            let ctx = app.equations.ctx.clone().unwrap_or_default();
            crate::tikz::request_preview(app, &ctx, src.clone());
            crate::tikz::wait_and_place(app, &ctx, doc, params, src);
            Ok(json!({ "compiling": true }))
        }
    }
}
