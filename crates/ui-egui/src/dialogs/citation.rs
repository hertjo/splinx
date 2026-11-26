//! Type › Insert Citation…, Insert Footnote… and Edit Citation or Footnote…, and the
//! Bibliography panel's Add by DOI… and Paste… dialogs.
//!
//! Insert Citation (`insertCitation`) searches the document's works by author, year and title and
//! cites the ones ticked, in the order ticked, at the Type tool's caret (else at the end of the
//! selected text). Fields: `id`, `at`, `end` (where), `edit` (change the citation there instead),
//! `query`, `keys` (ticked). Insert Footnote (`footnote`): `id`, `at`, `end`, `edit`, `note`.
//! Add by DOI (`addDoi`): `doi`; OK looks the work up at doi.org on a thread of its own
//! ([`crate::panels::bibliography::fetch_doi`]). Paste (`pasteBibliography`): `text`, BibTeX or
//! CSL-JSON.

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

pub const CITE: &str = "insertCitation";
pub const FOOTNOTE: &str = "footnote";
pub const DOI: &str = "addDoi";
pub const PASTE: &str = "pasteBibliography";

pub(super) const CITE_SPEC: DialogSpec = DialogSpec {
    heading: |d| if d.bool("edit") { tl!("Edit Citation").into() } else { tl!("Insert Citation").into() },
    body: cite_body,
    confirm: cite_confirm,
    ok: Some("Insert"),
    min_width: 520.0,
    max_width: Some(560.0),
    ..DialogSpec::FORM
};

pub(super) const FOOTNOTE_SPEC: DialogSpec = DialogSpec {
    heading: |d| if d.bool("edit") { tl!("Edit Footnote").into() } else { tl!("Insert Footnote").into() },
    body: footnote_body,
    confirm: footnote_confirm,
    min_width: 420.0,
    ..DialogSpec::FORM
};

pub(super) const DOI_SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Add by DOI").into(),
    body: doi_body,
    confirm: doi_confirm,
    ok: Some("Look Up"),
    min_width: 420.0,
    ..DialogSpec::FORM
};

pub(super) const PASTE_SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Paste Bibliography").into(),
    body: paste_body,
    confirm: paste_confirm,
    ok: Some("Add"),
    min_width: 520.0,
    ..DialogSpec::FORM
};

/// Where a field goes: the text the Type tool is in (its caret or selection), else the one
/// selected text object (its end) → (id, at, end).
pub(crate) fn place(app: &SplinxApp) -> Option<(u64, Option<usize>, Option<usize>)> {
    if let Some((id, a, b)) = crate::panels::character::text_editing(app) {
        return Some((id.0, Some(a), Some(b)));
    }
    let st = app.session.active()?;
    let texts: Vec<u64> = st
        .selection
        .objects
        .iter()
        .filter(|id| matches!(st.doc.node(**id).map(|n| &n.kind), Some(splinx_doc::NodeKind::Text(t)) if t.generated.is_none()))
        .map(|id| id.0)
        .collect();
    match texts.as_slice() {
        [one] => Some((*one, None, None)),
        _ => None,
    }
}

const NO_PLACE: &str = "Click into text with the Type tool (or select one text object) first";

fn place_fields(id: u64, at: Option<usize>, end: Option<usize>) -> Value {
    let mut f = json!({ "id": id });
    if let Some(a) = at {
        f["at"] = json!(a);
    }
    if let Some(b) = end {
        f["end"] = json!(b);
    }
    f
}

/// Insert Citation… at the caret.
pub fn open_cite(app: &mut SplinxApp) -> Result<Value, String> {
    let (id, at, end) = place(app).ok_or(NO_PLACE)?;
    let mut f = place_fields(id, at, end);
    f["query"] = json!("");
    f["keys"] = json!([]);
    app.ui.dialog = Some(Dialog::new(CITE, f));
    Ok(json!({ "dialog": CITE }))
}

/// Insert Footnote… at the caret.
pub fn open_footnote(app: &mut SplinxApp) -> Result<Value, String> {
    let (id, at, end) = place(app).ok_or(NO_PLACE)?;
    let mut f = place_fields(id, at, end);
    f["note"] = json!("");
    app.ui.dialog = Some(Dialog::new(FOOTNOTE, f));
    Ok(json!({ "dialog": FOOTNOTE }))
}

/// Edit Citation or Footnote…: the dialog of the field at (or just before) the caret.
pub fn open_edit(app: &mut SplinxApp) -> Result<Value, String> {
    let (id, Some(at), _) = place(app).ok_or(NO_PLACE)? else {
        return Err("Click into a citation or footnote mark with the Type tool".into());
    };
    let f = app.run("text.editField", json!({ "id": id, "at": at }))?;
    let (kind, mut fields) = match f["kind"].as_str() {
        Some("cite") => (CITE, json!({ "keys": f["keys"], "query": "" })),
        Some("footnote") => (FOOTNOTE, json!({ "note": f["note"] })),
        _ => return Err("no citation or footnote there".into()),
    };
    fields["id"] = json!(id);
    fields["at"] = f["start"].clone();
    fields["edit"] = json!(true);
    app.ui.dialog = Some(Dialog::new(kind, fields));
    Ok(json!({ "dialog": kind }))
}

fn keys(d: &Dialog) -> Vec<String> {
    d.fields.get("keys").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn cite_body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let list = app.session.execute("bib.list", &json!({ "query": d.str("query") })).unwrap_or_default();
    let total = list["total"].as_u64().unwrap_or(0);
    if total == 0 {
        widgets::dim_label(ui, tl!("The bibliography has no works yet."));
        ui.add_space(6.0);
        ui.label(tl!("Import a .bib or CSL-JSON file, paste BibTeX, or add a work by its DOI in Window › Document › Bibliography."));
        ui.add_space(8.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if widgets::flat_button(ui, tl!("Import…"), 90.0).clicked() {
                close = true;
                if let Err(e) = crate::panels::bibliography::import_file(app) {
                    app.status(e);
                }
            }
            // Paste… and Add by DOI… take this dialog's place.
            if widgets::flat_button(ui, tl!("Paste…"), 80.0).clicked() {
                *d = Dialog::new(PASTE, json!({ "text": "" }));
            }
            if widgets::flat_button(ui, tl!("Add by DOI…"), 100.0).clicked() {
                *d = Dialog::new(DOI, json!({ "doi": "" }));
            }
        });
        return close;
    }
    widgets::label_row(ui, tl!("Search:"), 64.0, |ui| {
        form::text(ui, d, "query", 420.0);
    });
    ui.add_space(6.0);
    let mut chosen = keys(d);
    let mut toggled = None;
    widgets::list_box(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("cite-works").min_scrolled_height(230.0).max_height(230.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(230.0);
            let entries = list["entries"].as_array().cloned().unwrap_or_default();
            if entries.is_empty() {
                widgets::dim_label(ui, tl!("No work matches."));
            }
            for e in entries {
                let key = e["key"].as_str().unwrap_or_default().to_string();
                let on = chosen.contains(&key);
                let who = e["authors"].as_str().unwrap_or_default();
                let year = e["year"].as_i64().map(|y| format!(" ({y})")).unwrap_or_default();
                let head = format!("{}{who}{year}", if on { "✓ " } else { "" });
                let r = ui
                    .add(egui::Button::selectable(on, egui::RichText::new(head).strong()).min_size(egui::vec2(ui.available_width(), 0.0)))
                    .on_hover_text(&key);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(egui::RichText::new(e["title"].as_str().unwrap_or_default()).size(11.5).color(t.text_dim));
                    if e["cited"].as_bool() == Some(true) {
                        ui.label(egui::RichText::new(format!("cited {}", e["label"].as_str().unwrap_or_default())).size(10.5).color(t.accent));
                    }
                });
                if r.clicked() {
                    toggled = Some(key);
                }
            }
        });
    });
    if let Some(k) = toggled {
        match chosen.iter().position(|c| *c == k) {
            Some(i) => {
                chosen.remove(i);
            }
            None => chosen.push(k),
        }
        d.fields.insert("keys".into(), json!(chosen));
    }
    ui.add_space(6.0);
    let preview = if chosen.is_empty() {
        tl!("Tick the works to cite (in the order to cite them).").to_string()
    } else {
        let f = app.session.execute("bib.format", &json!({ "citations": [chosen] })).unwrap_or_default();
        format!("{} {}   ({})", tl!("Cites:"), f["citations"][0]["text"].as_str().unwrap_or_default(), chosen.join(", "))
    };
    widgets::dim_label(ui, &preview);
    false
}

/// Run a field command and put the Type tool's caret after the field.
fn run_field(app: &mut SplinxApp, cmd: &str, p: Value) -> Result<Value, String> {
    crate::panels::character::end_typing(app);
    let r = app.run(cmd, p)?;
    if let Some(c) = r.get("caret").and_then(Value::as_u64) {
        app.session.set_tool_option("select", &json!({ "start": c, "end": c }));
        app.sync_views();
    }
    Ok(r)
}

fn target(d: &Dialog) -> Value {
    let mut p = json!({ "id": d.fields.get("id").cloned().unwrap_or(Value::Null) });
    for k in ["at", "end"] {
        if let Some(v) = d.fields.get(k).filter(|v| v.is_u64()) {
            p[k] = v.clone();
        }
    }
    p
}

fn cite_confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let keys = keys(d);
    if keys.is_empty() {
        return Err("tick at least one work".into());
    }
    let mut p = target(d);
    p["keys"] = json!(keys);
    let r = if d.bool("edit") { app.run("text.editField", p) } else { run_field(app, "text.insertCitation", p) };
    if r.is_ok() {
        app.ui.dialog = None;
    }
    r
}

fn footnote_body(_: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    widgets::dim_label(ui, tl!("The note is set at the foot of the text frame (of the artboard for point type)."));
    ui.add_space(6.0);
    form::text_area(ui, d, "note", 380.0, 4);
    false
}

fn footnote_confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let note = d.str("note");
    if note.trim().is_empty() {
        return Err("write the footnote's text".into());
    }
    let mut p = target(d);
    p["note"] = json!(note.trim());
    let r = if d.bool("edit") { app.run("text.editField", p) } else { run_field(app, "text.insertFootnote", p) };
    if r.is_ok() {
        app.ui.dialog = None;
    }
    r
}

/// Add by DOI….
pub fn open_doi(app: &mut SplinxApp) {
    app.ui.dialog = Some(Dialog::new(DOI, json!({ "doi": "" })));
}

fn doi_body(_: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    widgets::label_row(ui, tl!("DOI:"), 44.0, |ui| {
        form::text(ui, d, "doi", 320.0);
    });
    ui.add_space(8.0);
    widgets::dim_label(ui, tl!("Look Up asks doi.org for this work's details: the only time citations use the network."));
    false
}

fn doi_confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let doi = d.str("doi");
    let doi = splinx_cite::doi::normalize(&doi).ok_or("not a DOI (they start with 10.)")?;
    crate::panels::bibliography::fetch_doi(app, &doi);
    app.ui.dialog = None;
    Ok(Value::Null)
}

/// Paste… (BibTeX or CSL-JSON).
pub fn open_paste(app: &mut SplinxApp) {
    app.ui.dialog = Some(Dialog::new(PASTE, json!({ "text": "" })));
}

fn paste_body(_: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    widgets::dim_label(ui, tl!("BibTeX entries or CSL-JSON, as a reference manager exports them:"));
    ui.add_space(6.0);
    form::text_area(ui, d, "text", 480.0, 12);
    false
}

fn paste_confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let r = app.run("bib.import", json!({ "text": d.str("text") }))?;
    app.ui.dialog = None;
    let warn = r["warnings"].as_array().map_or(0, Vec::len);
    app.status(format!(
        "Added {} works, updated {}{}",
        r["added"].as_u64().unwrap_or(0),
        r["updated"].as_u64().unwrap_or(0),
        if warn > 0 { format!(" ({warn} entries couldn't be read)") } else { String::new() }
    ));
    Ok(r)
}
