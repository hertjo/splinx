//! Edit → Spelling: Check Spelling (⌘I) walks the misspelled and repeated words of the document's
//! text and equation labels one at a time, with the dictionary's suggestions closest first; and Edit
//! Custom Dictionary keeps the user's own words. Both act through the `spell.*` engine commands.
//!
//! Check Spelling fields: `language` (a dictionary code), `scope` (`document` or `selection`),
//! `ignoreUppercase`, `ignoreMixedCase`, `repeated`, `equations`, `changeTo`, and `action`, which a
//! button (or `ui.dialog.set`) sets to `ignore`, `ignoreAll`, `change`, `changeAll`, `add` or
//! `recheck`. `issues` holds the words still to see (as `spell.check` reports them), the first one
//! shown; `suggestions` its suggestions.
//!
//! Edit Custom Dictionary fields: `word`, `selected`, and `action` (`add`, `change`, `remove`).

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

/// The dialog kind of Check Spelling.
pub const KIND: &str = "checkSpelling";
/// The dialog kind of Edit Custom Dictionary.
pub const DICTIONARY: &str = "customDictionary";

fn close(app: &mut SplinxApp, _: &Dialog) -> Result<Value, String> {
    app.ui.dialog = None;
    Ok(Value::Null)
}

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Check Spelling").into(),
    body,
    confirm: close,
    ok: None,
    min_width: 460.0,
    max_width: Some(460.0),
    ..DialogSpec::FORM
};

pub(super) const DICTIONARY_SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Edit Custom Dictionary").into(),
    body: dictionary_body,
    confirm: close,
    ok: None,
    min_width: 380.0,
    max_width: Some(420.0),
    ..DialogSpec::FORM
};

/// Open Check Spelling and check at once: the selected text and equations, else the document.
pub fn open(app: &mut SplinxApp) {
    let has_sel = app.session.active().is_some_and(|d| !d.selection.objects.is_empty());
    let mut d = Dialog::new(
        KIND,
        json!({
            "language": app.session.prefs.spelling_language, "scope": if has_sel { "selection" } else { "document" },
            "ignoreUppercase": true, "ignoreMixedCase": true, "repeated": true, "equations": true,
            "changeTo": "", "issues": [], "skipped": [], "suggestions": [], "action": "recheck",
        }),
    );
    put_languages(app, &mut d);
    run_action(app, &mut d);
    app.ui.dialog = Some(d);
}

/// The dictionaries (code, name) into the `languages` field (read when the dialog opens, so the
/// user folder isn't scanned every frame).
fn put_languages(app: &mut SplinxApp, d: &mut Dialog) {
    let r = app.run("spell.languages", json!({})).unwrap_or_default();
    let v: Vec<Value> = r["languages"].as_array().map(|a| a.iter().map(|l| json!([l["code"], l["name"]])).collect()).unwrap_or_default();
    d.fields.insert("languages".into(), Value::Array(v));
}

/// Open Edit Custom Dictionary.
pub fn open_dictionary(app: &mut SplinxApp) {
    app.ui.dialog = Some(Dialog::new(DICTIONARY, json!({"word": "", "selected": "", "action": ""})));
}

fn issues(d: &Dialog) -> Vec<Value> {
    d.fields.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Check again, leave out the words skipped with Ignore, and fetch the first one's suggestions.
fn recheck(app: &mut SplinxApp, d: &mut Dialog) {
    let mut p = json!({"suggestions": 0, "scope": d.str("scope")});
    for k in ["ignoreUppercase", "ignoreMixedCase", "repeated", "equations"] {
        p[k] = json!(d.bool(k));
    }
    let skipped = d.fields.get("skipped").and_then(Value::as_array).cloned().unwrap_or_default();
    let found = match app.run("spell.check", p) {
        Ok(r) => r["issues"].as_array().cloned().unwrap_or_default(),
        Err(e) => {
            app.status(e);
            vec![]
        }
    };
    let left: Vec<Value> = found.into_iter().filter(|i| !skipped.contains(&json!([i["id"], i["start"], i["word"]]))).collect();
    let (sugg, first) = match left.first() {
        Some(i) if i["kind"] == "repeated" => (json!([]), String::new()),
        Some(i) => {
            let r = app.run("spell.suggest", json!({"word": i["word"]})).unwrap_or_default();
            let s = r["suggestions"].clone();
            let first = s.get(0).and_then(|s| s["word"].as_str()).unwrap_or("").to_string();
            (s, first)
        }
        None => (json!([]), String::new()),
    };
    // Show where the word is: its object selected.
    if let Some(id) = left.first().and_then(|i| i["id"].as_u64())
        && app.session.active().is_some_and(|st| st.selection.objects.first().map(|n| n.0) != Some(id))
    {
        let _ = app.run("select.set", json!({"ids": [id]}));
    }
    d.fields.insert("issues".into(), Value::Array(left));
    d.fields.insert("suggestions".into(), sugg);
    d.fields.insert("changeTo".into(), json!(first));
    d.fields.insert("done".into(), json!(true));
}

/// Do the pending `action` on the word shown, then check again.
fn run_action(app: &mut SplinxApp, d: &mut Dialog) {
    let action = d.str("action");
    if action.is_empty() {
        return;
    }
    d.fields.insert("action".into(), json!(""));
    let cur = issues(d).into_iter().next();
    let to = d.str("changeTo");
    let r = match (action.as_str(), &cur) {
        ("recheck", _) => Ok(Value::Null),
        ("ignore", Some(i)) => {
            if let Some(Value::Array(s)) = d.fields.get_mut("skipped") {
                s.push(json!([i["id"], i["start"], i["word"]]));
            }
            Ok(Value::Null)
        }
        ("ignoreAll", Some(i)) => app.run("spell.ignore", json!({"word": i["word"]})),
        ("change", Some(i)) => app.run("spell.change", json!({"id": i["id"], "start": i["start"], "end": i["end"], "to": to})),
        ("changeAll", Some(i)) if i["kind"] == "repeated" => {
            app.run("spell.change", json!({"id": i["id"], "start": i["start"], "end": i["end"], "to": ""}))
        }
        ("changeAll", Some(i)) => app.run("spell.changeAll", json!({"word": i["word"], "to": to, "scope": d.str("scope")})),
        ("add", Some(i)) => app.run("spell.dictionary", json!({"add": i["word"]})),
        (a, None) if a != "recheck" => Ok(Value::Null),
        (a, _) => Err(format!("unknown action `{a}`")),
    };
    if let Err(e) = r {
        app.status(e);
    }
    recheck(app, d);
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    run_action(app, d);
    let list = issues(d);
    let cur = list.first();
    let mut act: Option<&str> = None;
    // The language: the dictionaries spell checking has.
    let langs: Vec<(String, String)> = d
        .fields
        .get("languages")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|l| (l[0].as_str().unwrap_or("").to_string(), l[1].as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Language:"));
        let code = app.session.prefs.spelling_language.clone();
        let cur_name = langs.iter().find(|l| l.0 == code).map_or(code.clone(), |l| l.1.clone());
        let names: Vec<&str> = langs.iter().map(|l| l.1.as_str()).collect();
        if let Some(i) = widgets::dropdown_names(ui, "spell-lang", &cur_name, &names, 170.0)
            && let Some((c, _)) = langs.get(i)
        {
            if let Err(e) = app.run("spell.setLanguage", json!({"language": c})) {
                app.status(e);
            }
            act = Some("recheck");
        }
        ui.add_space(12.0);
        widgets::dim_label(ui, tl!("Check:"));
        for (v, label) in [("selection", tl!("Selection")), ("document", tl!("Document"))] {
            if widgets::radio(ui, label, d.str("scope") == v, true) && d.str("scope") != v {
                d.fields.insert("scope".into(), json!(v));
                act = Some("recheck");
            }
        }
    });
    ui.add_space(10.0);
    match cur {
        None => {
            let msg = if d.bool("done") { tl!("No misspelled or repeated words.") } else { tl!("Checking…") };
            ui.label(egui::RichText::new(msg).color(t.text_strong));
            ui.add_space(4.0);
            widgets::dim_label(ui, tl!("Words of the custom dictionary and words ignored this session are skipped."));
        }
        Some(i) => {
            let repeated = i["kind"] == "repeated";
            ui.horizontal(|ui| {
                widgets::dim_label(ui, if repeated { tl!("Repeated Word:") } else { tl!("Not Found:") });
                ui.label(egui::RichText::new(i["word"].as_str().unwrap_or("")).color(t.text_strong).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    widgets::dim_label(ui, &format!("{} {}", list.len(), if list.len() == 1 { tl!("word left") } else { tl!("words left") }));
                });
            });
            let source = if i["source"] == "equation" { tl!("in an equation") } else { tl!("in text") };
            ui.label(egui::RichText::new(format!("“…{}…” ({source})", i["context"].as_str().unwrap_or("").trim())).color(t.text_dim).size(11.5));
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(250.0);
                    ui.horizontal(|ui| {
                        widgets::dim_label(ui, tl!("Change to:"));
                        let r = form::text_edit(ui, d, "changeTo", 160.0);
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            act = Some("change");
                        }
                    });
                    ui.add_space(6.0);
                    widgets::dim_label(ui, tl!("Suggestions:"));
                    widgets::list_box(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("spell-suggestions").min_scrolled_height(130.0).max_height(130.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(130.0);
                            let sugg = d.fields.get("suggestions").and_then(Value::as_array).cloned().unwrap_or_default();
                            if repeated {
                                ui.label(egui::RichText::new(tl!("Change removes the second one.")).color(t.text_dim));
                            } else if sugg.is_empty() {
                                ui.label(egui::RichText::new(tl!("No suggestions")).color(t.text_dim));
                            }
                            let to = d.str("changeTo");
                            for s in &sugg {
                                let w = s["word"].as_str().unwrap_or("");
                                let r = ui.selectable_label(w == to, w);
                                if r.clicked() {
                                    d.fields.insert("changeTo".into(), json!(w));
                                }
                                if r.double_clicked() {
                                    act = Some("change");
                                }
                            }
                        });
                    });
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let rows: [(&str, &str, &str); 6] = [
                        ("ignore", "Ignore", "Skip this one"),
                        ("ignoreAll", "Ignore All", "Accept the word until Splinx quits"),
                        ("change", "Change", "Replace this one with Change to"),
                        ("changeAll", "Change All", "Replace the word everywhere checked"),
                        ("add", "Add", "Add the word to the custom dictionary"),
                        ("recheck", "Check Again", "Check the text again"),
                    ];
                    for (a, label, tip) in rows {
                        if a == "add" && repeated {
                            continue;
                        }
                        if widgets::flat_button(ui, label, 120.0).on_hover_text(tl!(tip)).clicked() {
                            act = Some(a);
                        }
                    }
                });
            });
        }
    }
    ui.add_space(10.0);
    egui::CollapsingHeader::new(tl!("Options")).id_salt("spell-options").show(ui, |ui| {
        let before: Vec<bool> = ["ignoreUppercase", "ignoreMixedCase", "repeated", "equations"].iter().map(|k| d.bool(k)).collect();
        form::check(ui, d, "ignoreUppercase", "Ignore words in capitals (SVG, NASA)");
        form::check(ui, d, "ignoreMixedCase", "Ignore words with inner capitals (macOS)");
        form::check(ui, d, "repeated", "Find repeated words");
        form::check(ui, d, "equations", "Check the text in equations (\\text{…})");
        let after: Vec<bool> = ["ignoreUppercase", "ignoreMixedCase", "repeated", "equations"].iter().map(|k| d.bool(k)).collect();
        if before != after {
            act = Some("recheck");
        }
    });
    if let Some(a) = act {
        d.fields.insert("action".into(), json!(a));
        run_action(app, d);
    }
    false
}

fn dictionary_body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    // The pending action (a button, or `ui.dialog.set`).
    let action = d.str("action");
    if !action.is_empty() {
        d.fields.insert("action".into(), json!(""));
        let (word, sel) = (d.str("word").trim().to_string(), d.str("selected"));
        let p = match action.as_str() {
            "add" => Some(json!({"add": word})),
            "change" if !sel.is_empty() => Some(json!({"remove": sel, "add": word})),
            "remove" if !sel.is_empty() => Some(json!({"remove": sel})),
            _ => None,
        };
        if let Some(p) = p {
            match app.run("spell.dictionary", p) {
                Ok(_) => {
                    let keep = if action == "remove" { String::new() } else { word };
                    d.fields.insert("selected".into(), json!(keep));
                    d.fields.insert("word".into(), json!(""));
                }
                Err(e) => app.status(e),
            }
        }
    }
    let words = app.session.prefs.custom_words.clone();
    let sel = d.str("selected");
    let mut act = None;
    widgets::dim_label(ui, tl!("Words spell checking accepts in every document:"));
    ui.add_space(4.0);
    widgets::list_box(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("custom-dictionary").min_scrolled_height(200.0).max_height(200.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(200.0);
            if words.is_empty() {
                ui.label(egui::RichText::new(tl!("No words yet: Add in Check Spelling, or type one below.")).color(t.text_dim));
            }
            for w in &words {
                if ui.selectable_label(*w == sel, w).clicked() {
                    d.fields.insert("selected".into(), json!(w));
                    d.fields.insert("word".into(), json!(w));
                }
            }
        });
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Word:"));
        let r = form::text_edit(ui, d, "word", 150.0);
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            act = Some("add");
        }
        ui.spacing_mut().item_spacing.x = 4.0;
        let has_word = !d.str("word").trim().is_empty();
        if ui.add_enabled_ui(has_word, |ui| widgets::flat_button(ui, tl!("Add"), 56.0)).inner.clicked() {
            act = Some("add");
        }
        if ui.add_enabled_ui(has_word && !sel.is_empty(), |ui| widgets::flat_button(ui, tl!("Change"), 64.0)).inner.clicked() {
            act = Some("change");
        }
        if ui.add_enabled_ui(!sel.is_empty(), |ui| widgets::flat_button(ui, tl!("Delete"), 60.0)).inner.clicked() {
            act = Some("remove");
        }
    });
    if let Some(a) = act {
        d.fields.insert("action".into(), json!(a));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_engine::Session;

    fn frame(app: &mut SplinxApp) {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| super::super::show(app, ui.ctx()));
        out.textures_delta.clear();
    }

    fn plain(app: &SplinxApp, id: u64) -> String {
        match &app.session.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().kind {
            splinx_doc::NodeKind::Text(t) => t.plain_text(),
            _ => panic!(),
        }
    }

    fn set(app: &mut SplinxApp, k: &str, v: Value) {
        app.ui.dialog.as_mut().unwrap().fields.insert(k.into(), v);
        frame(app);
    }

    /// Check Spelling and Edit Custom Dictionary keep their width in a wide window, with a word to show or none.
    #[test]
    fn the_dialogs_keep_their_width_in_a_wide_window() {
        for (text, kind, cmd, max) in [
            ("Teh end", KIND, "ui.checkSpelling", 460.0),
            ("All fine", KIND, "ui.checkSpelling", 460.0),
            ("All fine", DICTIONARY, "ui.customDictionary", 420.0),
        ] {
            let mut app = SplinxApp::new(Session::new(), Default::default());
            app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
            app.run("text.create", json!({"x": 10, "y": 50, "text": text})).unwrap();
            app.run("select.none", json!({})).unwrap();
            app.run(cmd, json!({})).unwrap();
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let raw =
                || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1800.0, 900.0))), ..Default::default() };
            for _ in 0..4 {
                let mut out = ctx.run_ui(raw(), |ui| super::super::show(&mut app, ui.ctx()));
                out.textures_delta.clear();
            }
            assert_eq!(app.ui.dialog.as_ref().map(|d| d.kind.as_str()), Some(kind));
            let r = ctx.memory(|m| m.area_rect(egui::Id::new(("dialog", kind)))).expect("the dialog's window");
            // the width plus the window's margins
            assert!(r.width() <= max + 50.0, "{cmd} with {text:?}: {} wide", r.width());
        }
    }

    #[test]
    fn walks_the_words_with_change_ignore_and_add() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let id = app.run("text.create", json!({"x": 10, "y": 50, "text": "Teh Splinx recieve the the end"})).unwrap()["id"].as_u64().unwrap();
        app.run("select.none", json!({})).unwrap();
        app.run("ui.checkSpelling", json!({})).unwrap();
        frame(&mut app);
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.kind, KIND);
        assert_eq!(issues(d).len(), 4);
        assert_eq!(d.str("changeTo"), "The");
        set(&mut app, "action", json!("change"));
        assert_eq!(plain(&app, id), "The Splinx recieve the the end");
        // Splinx: added to the custom dictionary.
        assert_eq!(issues(app.ui.dialog.as_ref().unwrap())[0]["word"], "Splinx");
        set(&mut app, "action", json!("add"));
        assert_eq!(app.session.prefs.custom_words, vec!["Splinx"]);
        // recieve: skipped once.
        set(&mut app, "action", json!("ignore"));
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(issues(d)[0]["kind"], "repeated");
        set(&mut app, "action", json!("change"));
        assert_eq!(plain(&app, id), "The Splinx recieve the end");
        assert!(issues(app.ui.dialog.as_ref().unwrap()).is_empty());
        // Edit Custom Dictionary: rename and delete.
        app.run("ui.customDictionary", json!({})).unwrap();
        frame(&mut app);
        set(&mut app, "selected", json!("Splinx"));
        set(&mut app, "word", json!("Splinxes"));
        set(&mut app, "action", json!("change"));
        assert_eq!(app.session.prefs.custom_words, vec!["Splinxes"]);
        set(&mut app, "action", json!("remove"));
        assert!(app.session.prefs.custom_words.is_empty());
    }
}
