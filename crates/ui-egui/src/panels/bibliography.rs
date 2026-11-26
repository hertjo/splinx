//! Window › Document › Bibliography: the document's works, its citation style, and the tools to fill it.
//!
//! The style and locale pickers, numbering and footnote marks at the top; a search field and the
//! works below (each with its number or a mark when cited); the selected work's fields to edit; and
//! Import…, Paste…, Add by DOI…, New and Delete at the bottom. Everything runs through the `bib.*`
//! commands. Add by DOI looks the work up on a thread of its own ([`fetch_doi`], [`poll`]).

use std::sync::{Arc, Mutex};

use egui::Ui;
use serde_json::{Map, Value, json};

use super::{pstate, set_pstate};
use crate::theme::Tokens;
use crate::widgets::{self, menu_item};
use crate::{FilePick, SplinxApp};

pub const ID: &str = "bibliography";

const NUMBERING: [(&str, &str); 2] = [("appearance", "By first citation"), ("alphabetical", "Alphabetical")];
const NOTES: [(&str, &str); 4] = [("numbers", "1, 2, 3"), ("symbols", "*, †, ‡"), ("letters", "a, b, c"), ("roman", "i, ii, iii")];
const TYPES: [(&str, &str); 11] = [
    ("article-journal", "Journal article"),
    ("paper-conference", "Conference paper"),
    ("book", "Book"),
    ("chapter", "Book chapter"),
    ("thesis", "Thesis"),
    ("report", "Report"),
    ("article", "Preprint"),
    ("webpage", "Web page"),
    ("dataset", "Dataset"),
    ("software", "Software"),
    ("document", "Other"),
];

/// A DOI being looked up: (DOI, its result when it arrives).
type Pending = (String, Arc<Mutex<Option<Result<Map<String, Value>, String>>>>);
static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());

/// Look `doi` up at doi.org on a thread of its own; [`poll`] adds the work when it arrives.
pub fn fetch_doi(app: &mut SplinxApp, doi: &str) {
    let slot = Arc::new(Mutex::new(None));
    if let Ok(mut p) = PENDING.lock() {
        p.push((doi.to_string(), slot.clone()));
    }
    let d = doi.to_string();
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        let r = splinx_cite::doi::fetch(&d);
        if let Ok(mut s) = slot.lock() {
            *s = Some(r);
        }
    });
    #[cfg(target_arch = "wasm32")]
    if let Ok(mut s) = slot.lock() {
        *s = Some(splinx_cite::doi::fetch(&d));
    }
    app.status(format!("Looking up {doi} at doi.org…"));
}

/// Add the works whose DOI lookups finished (every frame).
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    type Done = (String, Result<Map<String, Value>, String>);
    let done: Vec<Done> = match PENDING.lock() {
        Ok(mut p) => {
            let mut out = vec![];
            p.retain(|(doi, slot)| match slot.lock().ok().and_then(|mut s| s.take()) {
                Some(r) => {
                    out.push((doi.clone(), r));
                    false
                }
                None => true,
            });
            out
        }
        Err(_) => vec![],
    };
    for (doi, r) in done {
        let r = r.and_then(|entry| app.run("bib.addDoi", json!({ "doi": doi, "entry": entry })));
        match r {
            Ok(v) => {
                let key = v["key"].as_str().unwrap_or_default().to_string();
                app.status(format!("Added {key} from doi.org"));
                set_pstate(ctx, "bib-selected", key);
                ctx.request_repaint();
            }
            Err(e) => app.status(format!("{doi}: {e}")),
        }
    }
}

/// Is a DOI lookup under way?
pub fn looking_up() -> bool {
    PENDING.lock().is_ok_and(|p| !p.is_empty())
}

/// Import… a .bib or CSL-JSON file.
pub fn import_file(app: &mut SplinxApp) -> Result<(), String> {
    let pick = FilePick { filters: vec![("Bibliography", &["bib", "json"])], ..Default::default() };
    let path = app.services.pick_open.as_mut().and_then(|f| f(&pick)).ok_or("Importing a file needs the desktop app: use Paste… here")?;
    let r = app.run("bib.import", json!({ "path": path }))?;
    let warn = r["warnings"].as_array().map_or(0, Vec::len);
    app.status(format!(
        "Added {} works, updated {}{}",
        r["added"].as_u64().unwrap_or(0),
        r["updated"].as_u64().unwrap_or(0),
        if warn > 0 { format!(" ({warn} entries couldn't be read)") } else { String::new() }
    ));
    Ok(())
}

fn pick_and_run(app: &mut SplinxApp, label: &'static str, ext: &'static [&'static str], cmd: &str, key: &str) {
    let pick = FilePick { filters: vec![(label, ext)], ..Default::default() };
    let Some(path) = app.services.pick_open.as_mut().and_then(|f| f(&pick)) else { return };
    match app.run(cmd, json!({ key: path })) {
        Ok(_) => app.status(format!("{label}: {path}")),
        Err(e) => app.status(e),
    }
}

fn export_file(app: &mut SplinxApp) {
    let pick = FilePick { name: "references.json".into(), filters: vec![("CSL-JSON", &["json"])], ..Default::default() };
    let Some(path) = app.services.pick_save.as_mut().and_then(|f| f(&pick)) else { return };
    if let Err(e) = app.run("bib.export", json!({ "path": path })) {
        app.status(e);
    }
}

/// A new work to fill in.
fn new_work(app: &mut SplinxApp, ctx: &egui::Context) {
    let taken = app.session.execute("bib.list", &json!({})).unwrap_or_default();
    let taken: Vec<String> = taken["entries"].as_array().into_iter().flatten().filter_map(|e| e["key"].as_str().map(str::to_string)).collect();
    let key = (1..).map(|i| format!("work{i}")).find(|k| !taken.contains(k)).unwrap_or_default();
    match app.run("bib.add", json!({ "entry": { "id": key, "type": "article-journal", "title": "Untitled" } })) {
        Ok(_) => set_pstate(ctx, "bib-selected", key),
        Err(e) => app.status(e),
    }
}

/// "Family, Given; Family, Given" → CSL names.
fn parse_names(s: &str) -> Value {
    let names: Vec<Value> = s
        .split(';')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| match n.split_once(',') {
            Some((f, g)) => json!({ "family": f.trim(), "given": g.trim() }),
            None => match n.rsplit_once(' ') {
                Some((g, f)) => json!({ "family": f.trim(), "given": g.trim() }),
                None => json!({ "literal": n }),
            },
        })
        .collect();
    Value::Array(names)
}

fn names_text(v: &Value) -> String {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|n| match (n["family"].as_str(), n["given"].as_str(), n["literal"].as_str()) {
            (Some(f), Some(g), _) => format!("{f}, {g}"),
            (Some(f), None, _) => f.to_string(),
            (_, _, Some(l)) => l.to_string(),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    if app.session.active().is_none() {
        super::empty_state(ui, "sx-bibliography", tl!("No document"), tl!("Open a document to cite works in it."));
        return;
    }
    let query: String = pstate(ui.ctx(), "bib-query");
    let list = app.session.execute("bib.list", &json!({ "query": query })).unwrap_or_default();
    let w = ui.available_width();
    // Style, locale, numbering, footnote marks.
    let styles = app.session.execute("bib.styles", &json!({})).unwrap_or_default();
    let mut options: Vec<(String, String)> = vec![];
    for k in ["presets", "more"] {
        for s in styles[k].as_array().into_iter().flatten() {
            options.push((s["id"].as_str().unwrap_or_default().into(), s["name"].as_str().unwrap_or_default().into()));
        }
    }
    let style = list["style"].as_str().unwrap_or("numeric").to_string();
    let style_name = list["styleName"].as_str().unwrap_or_default().to_string();
    if !options.iter().any(|o| o.0 == style) {
        options.push((style.clone(), style_name.clone()));
    }
    let names: Vec<&str> = options.iter().map(|o| o.1.as_str()).collect();
    let label_w = 70.0;
    let field_w = (w - label_w - 8.0).max(120.0);
    widgets::label_row(ui, "Style", label_w, |ui| {
        if let Some(o) = widgets::dropdown_names(ui, "bib-style", &style_name, &names, field_w).and_then(|i| options.get(i))
            && let Err(e) = app.run("bib.setStyle", json!({ "style": o.0 }))
        {
            app.status(e);
        }
    });
    let locale = list["locale"].as_str().unwrap_or_default().to_string();
    let mut locales: Vec<String> = vec![tl!("Style's own").to_string()];
    locales.extend(styles["locales"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string));
    let shown = if locale.is_empty() { locales[0].clone() } else { locale.clone() };
    let locale_names: Vec<&str> = locales.iter().map(String::as_str).collect();
    widgets::label_row(ui, "Language", label_w, |ui| {
        if let Some(i) = widgets::dropdown_names(ui, "bib-locale", &shown, &locale_names, field_w) {
            let l = if i == 0 { String::new() } else { locales[i].clone() };
            if let Err(e) = app.run("bib.setStyle", json!({ "locale": l })) {
                app.status(e);
            }
        }
    });
    let numbering = list["numbering"].as_str().unwrap_or("appearance");
    let fixed = list["order"].as_array().is_some_and(|o| !o.is_empty());
    let current = if fixed { "As the LaTeX deck" } else { NUMBERING.iter().find(|n| n.0 == numbering).map_or("By first citation", |n| n.1) };
    widgets::label_row(ui, "Numbers", label_w, |ui| {
        let labels: Vec<&str> = NUMBERING.iter().map(|n| n.1).collect();
        if let Some(i) = widgets::dropdown(ui, "bib-numbering", current, &labels, field_w) {
            let r = app.run("bib.setStyle", json!({ "numbering": NUMBERING[i].0, "order": null }));
            if let Err(e) = r {
                app.status(e);
            }
        }
    });
    let notes = list["footnotes"].as_str().unwrap_or("numbers");
    widgets::label_row(ui, "Footnotes", label_w, |ui| {
        let labels: Vec<&str> = NOTES.iter().map(|n| n.1).collect();
        let cur = NOTES.iter().find(|n| n.0 == notes).map_or(NOTES[0].1, |n| n.1);
        if let Some(i) = widgets::dropdown_names(ui, "bib-notes", cur, &labels, field_w)
            && let Err(e) = app.run("bib.setStyle", json!({ "footnotes": NOTES[i].0 }))
        {
            app.status(e);
        }
    });
    ui.add_space(6.0);
    let q = widgets::search_field(ui, egui::Id::new("bib-search"), "Search author, year, title");
    if q != query {
        set_pstate(ui.ctx(), "bib-query", q);
    }
    ui.add_space(4.0);
    // The works.
    let entries = list["entries"].as_array().cloned().unwrap_or_default();
    let mut selected: String = pstate(ui.ctx(), "bib-selected");
    if !entries.iter().any(|e| e["key"].as_str() == Some(&selected)) {
        selected = entries.first().and_then(|e| e["key"].as_str()).unwrap_or_default().to_string();
    }
    let total = list["total"].as_u64().unwrap_or(0);
    widgets::list_box(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("bib-works").min_scrolled_height(200.0).max_height(240.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(120.0);
            if total == 0 {
                ui.add_space(8.0);
                widgets::dim_label(ui, tl!("No works yet: Import… a .bib or CSL-JSON file, Paste… BibTeX, or Add by DOI…"));
            } else if entries.is_empty() {
                widgets::dim_label(ui, tl!("No work matches."));
            }
            for e in &entries {
                let key = e["key"].as_str().unwrap_or_default();
                let cited = e["cited"].as_bool() == Some(true);
                let mark = match e["label"].as_str().filter(|l| !l.is_empty()) {
                    Some(l) => l.to_string(),
                    None if cited => "●".into(),
                    None => String::new(),
                };
                let who = e["authors"].as_str().filter(|a| !a.is_empty()).unwrap_or(key);
                let year = e["year"].as_i64().map(|y| format!(" ({y})")).unwrap_or_default();
                let on = key == selected;
                let r = ui.add(egui::Button::selectable(on, egui::RichText::new(format!("{who}{year}")).strong())).on_hover_text(if cited {
                    format!("{key} · cited")
                } else {
                    format!("{key} · not cited")
                });
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    if !mark.is_empty() {
                        ui.label(egui::RichText::new(&mark).size(11.0).color(t.accent));
                    }
                    ui.add(egui::Label::new(egui::RichText::new(e["title"].as_str().unwrap_or_default()).size(11.0).color(t.text_dim)).truncate());
                });
                if r.clicked() {
                    set_pstate(ui.ctx(), "bib-selected", key.to_string());
                }
                if r.double_clicked()
                    && crate::dialogs::citation::place(app).is_some()
                    && let Err(e) = cite_selected(app, key)
                {
                    app.status(e);
                }
            }
        });
    });
    // The selected work's fields.
    if !selected.is_empty()
        && let Ok(e) = app.session.execute("bib.get", &json!({ "key": selected }))
    {
        ui.add_space(6.0);
        work_fields(app, ui, &selected, &e, label_w, field_w);
    }
    widgets::bottom_bar(ui, |ui| {
        if widgets::flat_button(ui, tl!("Import…"), 64.0).clicked()
            && let Err(e) = import_file(app)
        {
            app.status(e);
        }
        if widgets::flat_button(ui, tl!("Paste…"), 56.0).clicked() {
            crate::dialogs::citation::open_paste(app);
        }
        let doi = widgets::flat_button(ui, if looking_up() { tl!("Looking up…") } else { tl!("Add by DOI…") }, 86.0);
        if doi.clicked() {
            crate::dialogs::citation::open_doi(app);
        }
        if widgets::icon_button(ui, "plus", tl!("New work"), false, 24.0).clicked() {
            new_work(app, ui.ctx());
        }
        if widgets::icon_button_enabled(ui, "trash-2", tl!("Delete work"), false, !selected.is_empty(), 24.0).clicked()
            && let Err(e) = app.run("bib.remove", json!({ "keys": [selected] }))
        {
            app.status(e);
        }
        let can_cite = !selected.is_empty() && crate::dialogs::citation::place(app).is_some();
        if widgets::icon_button_enabled(ui, "sx-bibliography", tl!("Cite at the caret"), false, can_cite, 24.0).clicked()
            && let Err(e) = cite_selected(app, &selected)
        {
            app.status(e);
        }
    });
}

/// Cite work `key` at the caret (or the end of the selected text).
fn cite_selected(app: &mut SplinxApp, key: &str) -> Result<Value, String> {
    let (id, at, end) = crate::dialogs::citation::place(app).ok_or("Click into text with the Type tool first")?;
    crate::panels::character::end_typing(app);
    let mut p = json!({ "id": id, "keys": [key] });
    if let Some(a) = at {
        p["at"] = json!(a);
    }
    if let Some(b) = end {
        p["end"] = json!(b);
    }
    let r = app.run("text.insertCitation", p)?;
    if let Some(c) = r.get("caret").and_then(Value::as_u64) {
        app.session.set_tool_option("select", &json!({ "start": c, "end": c }));
        app.sync_views();
    }
    Ok(r)
}

fn year_of(e: &Value) -> String {
    e["issued"]["date-parts"][0][0]
        .as_i64()
        .map(|y| y.to_string())
        .or_else(|| e["issued"]["literal"].as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The fields of work `key`: each edit is one `bib.update`.
fn work_fields(app: &mut SplinxApp, ui: &mut Ui, key: &str, e: &Value, label_w: f32, field_w: f32) {
    // Shown without CSL-JSON markup (case the source protects stays protected: mixed-case words
    // keep their case anyway).
    let s = |k: &str| {
        e[k].as_str().map(|v| splinx_cite::csl_json::strip_markup(v).0).or_else(|| e[k].as_i64().map(|v| v.to_string())).unwrap_or_default()
    };
    let mut set: Option<(String, Value)> = None;
    let mut rename: Option<String> = None;
    widgets::label_row(ui, "Key", label_w, |ui| {
        if let Some(v) = widgets::text_field(ui, ("bib-key", key), Some(key), field_w, 1) {
            rename = Some(v);
        }
    });
    let ty = s("type");
    widgets::label_row(ui, "Type", label_w, |ui| {
        let labels: Vec<&str> = TYPES.iter().map(|x| x.1).collect();
        let cur = TYPES.iter().find(|x| x.0 == ty).map_or(ty.as_str(), |x| x.1);
        if let Some(i) = widgets::dropdown(ui, ("bib-type", key), cur, &labels, field_w) {
            set = Some(("type".into(), json!(TYPES[i].0)));
        }
    });
    let authors = names_text(&e["author"]);
    widgets::label_row(ui, "Authors", label_w, |ui| {
        if let Some(v) = widgets::text_field(ui, ("bib-author", key), Some(&authors), field_w, 2) {
            set = Some(("author".into(), parse_names(&v)));
        }
    });
    let fields: [(&str, &str, usize); 9] = [
        ("title", "Title", 2),
        ("container-title", "In", 1),
        ("volume", "Volume", 1),
        ("issue", "Issue", 1),
        ("page", "Pages", 1),
        ("publisher", "Publisher", 1),
        ("DOI", "DOI", 1),
        ("URL", "URL", 1),
        ("note", "Note", 1),
    ];
    let year = year_of(e);
    widgets::label_row(ui, "Year", label_w, |ui| {
        if let Some(v) = widgets::text_field(ui, ("bib-year", key), Some(&year), field_w, 1) {
            let parsed = v.trim().parse::<i64>().ok();
            set = Some(("issued".into(), parsed.map_or(Value::Null, |y| json!({ "date-parts": [[y]] }))));
        }
    });
    for (k, label, rows) in fields {
        let v = s(k);
        widgets::label_row(ui, label, label_w, |ui| {
            if let Some(nv) = widgets::text_field(ui, ("bib-field", key, k), Some(&v), field_w, rows) {
                set = Some((k.to_string(), if nv.is_empty() { Value::Null } else { json!(nv) }));
            }
        });
    }
    if let Some((k, v)) = set {
        let mut m = Map::new();
        m.insert(k, v);
        if let Err(e) = app.run("bib.update", json!({ "key": key, "set": m })) {
            app.status(e);
        }
    }
    if let Some(n) = rename {
        match app.run("bib.update", json!({ "key": key, "newKey": n })) {
            Ok(r) => set_pstate(ui.ctx(), "bib-selected", r["key"].as_str().unwrap_or_default().to_string()),
            Err(e) => app.status(e),
        }
    }
}

pub fn menu(app: &mut SplinxApp, ui: &mut Ui) {
    let doc = app.session.active().is_some();
    if menu_item(ui, tl!("Import…"), doc, false)
        && let Err(e) = import_file(app)
    {
        app.status(e);
    }
    if menu_item(ui, tl!("Paste BibTeX or CSL-JSON…"), doc, false) {
        crate::dialogs::citation::open_paste(app);
    }
    if menu_item(ui, tl!("Add by DOI…"), doc, false) {
        crate::dialogs::citation::open_doi(app);
    }
    if menu_item(ui, tl!("New Work"), doc, false) {
        new_work(app, ui.ctx());
    }
    ui.separator();
    if menu_item(ui, tl!("Insert Citation…"), doc, false)
        && let Err(e) = crate::dialogs::citation::open_cite(app)
    {
        app.status(e);
    }
    if menu_item(ui, tl!("Insert Bibliography"), doc, false)
        && let Err(e) = app.run("bib.insertList", json!({}))
    {
        app.status(e);
    }
    ui.separator();
    if menu_item(ui, tl!("Load CSL Style…"), doc, false) {
        pick_and_run(app, "CSL style", &["csl", "xml"], "bib.setStyle", "cslPath");
    }
    if menu_item(ui, tl!("Number as a LaTeX Deck (.bbl)…"), doc, false) {
        pick_and_run(app, "LaTeX bibliography", &["bbl"], "bib.setStyle", "bbl");
    }
    ui.separator();
    if menu_item(ui, tl!("Export CSL-JSON…"), doc, false) {
        export_file(app);
    }
}
