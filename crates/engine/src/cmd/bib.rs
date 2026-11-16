//! Window › Bibliography and Type › Insert Citation / Insert Footnote / Insert Bibliography /
//! Lists: the document's works (BibTeX, CSL-JSON, DOI, edited by hand), its citation style, live
//! citations and footnotes in text, the generated reference list, and bulleted and numbered lists.
//! Labels, notes and numbers are set by [`super::fields`] after every edit.

use serde_json::{Map, Value, json};
use splinx_doc::text::{GeneratedText, ListKind, ListStyle, MAX_LIST_LEVELS, TextField};
use splinx_doc::{CiteNumbering, Document, NodeId, NodeKind, NoteFormat, TextKind, TextObject, TextRun};
use splinx_geom::{Point, Rect, shapes};
use splinx_text::edit;

use super::fields;
use super::typecmd::refresh_bounds;
use super::*;

/// Largest bibliography or CSL file read (bytes).
const MAX_FILE: u64 = 32 << 20;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "bib.import",
            "Import Bibliography…",
            [],
            None,
            "{path?: .bib/.json file | text?: BibTeX or CSL-JSON pasted, replace?: bool = false (drop the works there are first)} add works to the document's bibliography; a work whose key is there already is updated → {added, updated, total, keys, warnings}",
            has_doc,
            import
        ),
        cmd!(
            "bib.add",
            "Add Work",
            [],
            None,
            "{entry?: CSL-JSON object (id = citation key, type, title, author: [{family, given}], issued: {\"date-parts\": [[2021]]}, container-title, volume, issue, page, DOI…) | bibtex?: one or more BibTeX entries} add works by hand → {keys}",
            has_doc,
            add
        ),
        cmd!(
            "bib.addDoi",
            "Add by DOI…",
            [],
            None,
            "{doi, entry?: its CSL-JSON when already fetched (the app fetches off its UI thread)} fetch a work's metadata from doi.org (the one network request citations make, only when asked) and add it; a work with that DOI already there is updated → {key, entry}",
            has_doc,
            add_doi
        ),
        cmd!(
            "bib.update",
            "Edit Work",
            [],
            None,
            "{key, set?: {field: value | null (removes)}, entry?: whole CSL-JSON object, newKey?: string (citations follow)} edit a work → {key}",
            has_doc,
            update
        ),
        cmd!(
            "bib.remove",
            "Delete Works",
            [],
            None,
            "{keys: [key…]} delete works from the bibliography (their citations then show their keys with a question mark) → {removed}",
            has_doc,
            remove
        ),
        cmd!(
            query "bib.list",
            "Bibliography",
            [],
            None,
            "{query?: author, year or title words} the works → {entries: [{key, type, authors, year, title, container, cited, label}], style, styleName, kind: numeric|superscript|authorDate, locale, numbering, footnotes, source, cited}",
            has_doc,
            list
        ),
        cmd!(query "bib.get", "Get Work", [], None, "{key} → the work's CSL-JSON object", has_doc, get),
        cmd!(
            "bib.setStyle",
            "Citation Style",
            [],
            None,
            "{style?: numeric|apa|nature|ieee or a bundled CSL style name (bib.styles), csl?: a CSL style's XML | cslPath?: a .csl file, locale?: en-US|de-DE|… (\"\": the style's), numbering?: appearance|alphabetical, order?: [key…] (fixed numbering) | bbl?: a LaTeX .bbl file (number as the deck does), footnotes?: numbers|symbols|letters|roman} → the settings",
            has_doc,
            set_style
        ),
        cmd!(query "bib.styles", "Citation Styles", [], None, "{} → {presets: [{id, name, kind}], more: [{id, name}], bundled: [{id, name}], locales}", always, styles),
        cmd!(
            query "bib.format",
            "Format Citations",
            [],
            None,
            "{citations: [[key…]…] in reading order, style?, locale?, list?: \"cited\"|\"all\"} format citations and the reference list with the document's works, changing nothing → {citations: [{text, superscript}], references: [{key, label, text, runs}], missing}",
            has_doc,
            format_cmd
        ),
        cmd!(
            query "bib.export",
            "Export Bibliography",
            [],
            None,
            "{path?: file to write} the works as CSL-JSON → {text}",
            has_doc,
            export
        ),
        cmd!(
            "text.insertCitation",
            "Insert Citation",
            [],
            None,
            "{keys: [key…], id?: text object (default: the selected one), at?: byte (the caret; default: the end), end?: byte (replaces at..end)} a live citation: set in the document's style ([1], [1–3], (Smith et al., 2021) or raised), renumbered as citations are added or moved → {id, caret, text}",
            has_doc,
            insert_citation
        ),
        cmd!(
            "text.insertFootnote",
            "Insert Footnote",
            [],
            None,
            "{note: text, id?: text object, at?: byte (default: the end)} a numbered footnote mark; the note is set at the bottom of the area type's frame, or of the artboard for point type → {id, caret, mark}",
            has_doc,
            insert_footnote
        ),
        cmd!(
            "text.editField",
            "Edit Citation or Footnote",
            [],
            None,
            "{id, at: byte in or right after the field, keys?: [key…] (a citation), note?: text (a footnote)} change a citation's works or a footnote's text; no change given: → {kind, keys | note, start, end}",
            has_doc,
            edit_field
        ),
        cmd!(
            "bib.insertList",
            "Insert Bibliography",
            ["Type"],
            None,
            "{x?, y?, width?: pt (default: under the selection, or the lower part of the artboard), all?: bool (every work, not just those cited), keys?: [key…] (these too), size?: pt = 9, font?, style?} a text frame listing the cited works in the document's style, kept up to date → {id}",
            has_doc,
            insert_list
        ),
        cmd!(
            "text.list.set",
            "List",
            [],
            None,
            "{ids?|id?, kind?: bullet|number|none, bullets?: [glyph per level], numbers?: [format per level: \"1.\", \"a)\", \"i.\", \"A.\", \"(1)\"…], indent?: pt per level (null: 1.6 em), start?: first number, continue?: bool (continue the previous list's numbering)} make the paragraphs of text objects a list; tabs at a paragraph's start nest it → {list}",
            has_doc,
            list_set
        ),
        cmd!("text.list.bullets", "Bulleted List", ["Type", "Lists"], None, "{ids?|id?}", has_doc, |s, p| list_kind(s, p, Some(ListKind::Bullet))),
        cmd!("text.list.numbers", "Numbered List", ["Type", "Lists"], None, "{ids?|id?}", has_doc, |s, p| list_kind(s, p, Some(ListKind::Number))),
        cmd!("text.list.none", "No List", ["Type", "Lists"], None, "{ids?|id?}", has_doc, |s, p| list_kind(s, p, None)),
        cmd!(
            "text.list.indent",
            "Increase List Level",
            ["Type", "Lists"],
            None,
            "{ids?|id?, start?: byte, end?: byte (the paragraphs they touch; default: all), delta?: 1|-1 = 1} nest list items one level deeper (or shallower) → {start, end}",
            has_doc,
            list_indent
        ),
        cmd!("text.list.outdent", "Decrease List Level", ["Type", "Lists"], None, "{ids?|id?, start?, end?}", has_doc, |s, p| {
            let mut p = p.clone();
            p["delta"] = json!(-1);
            list_indent(s, &p)
        }),
        cmd!("text.list.restart", "Restart Numbering", ["Type", "Lists"], None, "{ids?|id?, start?: number = 1}", has_doc, |s, p| {
            let start = p.get("start").and_then(Value::as_u64).unwrap_or(1);
            let mut q = json!({"continue": false, "start": start});
            copy_targets(p, &mut q);
            list_set(s, &q)
        }),
        cmd!("text.list.continue", "Continue Numbering", ["Type", "Lists"], None, "{ids?|id?}", has_doc, |s, p| {
            let mut q = json!({"continue": true});
            copy_targets(p, &mut q);
            list_set(s, &q)
        }),
    ]
}

fn copy_targets(from: &Value, to: &mut Value) {
    for k in ["ids", "id"] {
        if let Some(v) = from.get(k) {
            to[k] = v.clone();
        }
    }
}

fn key_of(e: &Map<String, Value>) -> &str {
    e.get("id").and_then(Value::as_str).unwrap_or_default()
}

fn read_file(path: &str, cmd: &str) -> Result<String> {
    let meta = std::fs::metadata(path).map_err(|e| bad(cmd, format!("can't read {path}: {e}")))?;
    if meta.len() > MAX_FILE {
        return Err(bad(cmd, format!("{path} is larger than {} MB", MAX_FILE >> 20)));
    }
    let bytes = std::fs::read(path).map_err(|e| bad(cmd, format!("can't read {path}: {e}")))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Add `items` to the bibliography (a key there already is updated) → (added, updated keys).
fn merge(d: &mut Document, items: Vec<Map<String, Value>>) -> (Vec<String>, Vec<String>) {
    let (mut added, mut updated) = (vec![], vec![]);
    for it in items {
        let k = key_of(&it).to_string();
        if k.is_empty() {
            continue;
        }
        match d.bibliography.entries.iter_mut().find(|e| key_of(e) == k) {
            Some(e) => {
                if *e != it {
                    *e = it;
                    updated.push(k);
                }
            }
            None => {
                if d.bibliography.entries.len() < splinx_cite::csl_json::MAX_ITEMS {
                    d.bibliography.entries.push(it);
                    added.push(k);
                }
            }
        }
    }
    (added, updated)
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "bib.import";
    let path = str_param(p, "path").map(str::to_string);
    let text = match (&path, str_param(p, "text")) {
        (Some(path), _) => read_file(path, C)?,
        (None, Some(t)) => t.to_string(),
        (None, None) => return Err(bad(C, "give `path` (a .bib or CSL-JSON file) or `text`")),
    };
    let (items, warnings) = splinx_cite::parse_any(&text).map_err(|e| bad(C, e))?;
    if items.is_empty() {
        return Err(bad(C, "no works found"));
    }
    let replace = bool_or(p, "replace", false);
    let keys: Vec<String> = items.iter().map(|i| key_of(i).to_string()).collect();
    let (added, updated, total) = s.edit("Import Bibliography", |d, _| {
        if replace {
            d.bibliography.entries.clear();
        }
        let (a, u) = merge(d, items);
        if let Some(path) = &path {
            d.bibliography.source = Some(path.clone());
        }
        Ok((a, u, d.bibliography.entries.len()))
    })?;
    Ok(json!({"added": added.len(), "updated": updated.len(), "total": total, "keys": keys, "warnings": warnings}))
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "bib.add";
    let items: Vec<Map<String, Value>> = match (p.get("entry"), str_param(p, "bibtex")) {
        (Some(e), _) => {
            let src = serde_json::to_string(e).map_err(|e| bad(C, e.to_string()))?;
            let (mut items, _) = splinx_cite::csl_json::parse(&src).map_err(|e| bad(C, e))?;
            // A new work keeps its key; one already there gets a fresh one.
            let taken: Vec<String> = s.doc()?.doc.bibliography.entries.iter().map(|e| key_of(e).to_string()).collect();
            for it in &mut items {
                if key_of(it).is_empty() {
                    let k = splinx_cite::csl_json::suggest_key(it);
                    it.insert("id".into(), Value::String(super::unique_name(&k, |n| taken.iter().any(|t| t == n))));
                }
            }
            items
        }
        (None, Some(b)) => splinx_cite::bibtex::parse(b).map_err(|e| bad(C, e))?.0,
        (None, None) => return Err(bad(C, "give `entry` (CSL-JSON) or `bibtex`")),
    };
    if items.is_empty() {
        return Err(bad(C, "no work given"));
    }
    let keys: Vec<String> = items.iter().map(|i| key_of(i).to_string()).collect();
    s.edit("Add Work", |d, _| {
        merge(d, items);
        Ok(())
    })?;
    Ok(json!({ "keys": keys }))
}

fn add_doi(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "bib.addDoi";
    let doi = str_param(p, "doi").ok_or_else(|| bad(C, "missing `doi`"))?;
    let mut it = match p.get("entry") {
        Some(e) => {
            let doi = splinx_cite::doi::normalize(doi).ok_or_else(|| bad(C, format!("`{doi}` is not a DOI")))?;
            splinx_cite::doi::clean_fetched(e.clone(), &doi).map_err(|e| bad(C, e))?
        }
        None => splinx_cite::doi::fetch(doi).map_err(|e| bad(C, e))?,
    };
    add_fetched(s, &mut it)
}

/// Add a work fetched by DOI (the fetch itself may run elsewhere, e.g. off the UI thread): a work
/// with that DOI already there is updated, a new one gets a free key → {key, entry}.
pub fn add_fetched(s: &mut Session, it: &mut Map<String, Value>) -> Result<Value> {
    let doi = it.get("DOI").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
    let d = &s.doc()?.doc;
    let same =
        d.bibliography.entries.iter().find(|e| !doi.is_empty() && e.get("DOI").and_then(Value::as_str).is_some_and(|x| x.eq_ignore_ascii_case(&doi)));
    let key = match same {
        Some(e) => key_of(e).to_string(),
        None => {
            let base = key_of(it).to_string();
            super::unique_name(&base, |n| d.bibliography.has(n))
        }
    };
    it.insert("id".into(), Value::String(key.clone()));
    let entry = Value::Object(it.clone());
    let item = it.clone();
    s.edit("Add by DOI", |d, _| {
        merge(d, vec![item]);
        Ok(())
    })?;
    Ok(json!({"key": key, "entry": entry}))
}

/// Rename citation key `from` to `to` in every citation.
fn rename_in_text(d: &mut Document, from: &str, to: &str) {
    let mut ids = vec![];
    for l in &d.layers {
        l.walk(&mut |n| {
            if let NodeKind::Text(t) = &n.kind
                && t.runs.iter().any(|r| matches!(&r.field, Some(TextField::Cite { keys }) if keys.iter().any(|k| k == from)))
            {
                ids.push(n.id);
            }
        });
    }
    for id in ids {
        if let Some(NodeKind::Text(t)) = d.node_mut(id).map(|n| &mut n.kind) {
            for r in &mut t.runs {
                if let Some(TextField::Cite { keys }) = &mut r.field {
                    for k in keys.iter_mut().filter(|k| *k == from) {
                        *k = to.to_string();
                    }
                }
            }
        }
    }
}

fn update(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "bib.update";
    let key = str_param(p, "key").ok_or_else(|| bad(C, "missing `key`"))?.to_string();
    if !s.doc()?.doc.bibliography.has(&key) {
        return Err(bad(C, format!("no work with key `{key}`")));
    }
    let new_key = str_param(p, "newKey").map(str::trim).filter(|k| !k.is_empty() && *k != key).map(str::to_string);
    if let Some(n) = &new_key {
        if s.doc()?.doc.bibliography.has(n) {
            return Err(bad(C, format!("the key `{n}` is taken")));
        }
        if n.chars().any(|c| c.is_whitespace() || c == ',' || c == '{' || c == '}') {
            return Err(bad(C, "a key has no spaces, commas or braces"));
        }
    }
    let whole = match p.get("entry") {
        Some(Value::Object(o)) => Some(o.clone()),
        Some(_) => return Err(bad(C, "`entry` must be a CSL-JSON object")),
        None => None,
    };
    let set = match p.get("set") {
        Some(Value::Object(o)) => o.clone(),
        Some(_) => return Err(bad(C, "`set` must be an object of fields")),
        None => Map::new(),
    };
    let out_key = new_key.clone().unwrap_or_else(|| key.clone());
    s.edit("Edit Work", |d, _| {
        let e = d.bibliography.entries.iter_mut().find(|e| key_of(e) == key).ok_or_else(|| bad(C, "no such work"))?;
        if let Some(w) = whole {
            *e = w;
        }
        for (k, v) in set {
            if k == "id" {
                continue;
            }
            if v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty()) {
                e.remove(&k);
            } else {
                e.insert(k, v);
            }
        }
        e.insert("id".into(), Value::String(out_key.clone()));
        if !e.get("type").is_some_and(Value::is_string) {
            e.insert("type".into(), "document".into());
        }
        if let Some(n) = &new_key {
            rename_in_text(d, &key, n);
        }
        Ok(())
    })?;
    Ok(json!({ "key": out_key }))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    let keys: Vec<String> =
        p.get("keys").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    if keys.is_empty() {
        return Err(bad("bib.remove", "missing `keys`"));
    }
    let removed = s.edit("Delete Works", |d, _| {
        let before = d.bibliography.entries.len();
        d.bibliography.entries.retain(|e| !keys.iter().any(|k| k == key_of(e)));
        d.bibliography.order.retain(|k| !keys.contains(k));
        Ok(before - d.bibliography.entries.len())
    })?;
    Ok(json!({ "removed": removed }))
}

fn kind_name(d: &Document) -> &'static str {
    splinx_cite::style_kind(&fields::style_choice(d)).id()
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let b = &d.bibliography;
    let sites = fields::citation_sites(d);
    let mut cited: Vec<String> = vec![];
    for (_, _, keys) in &sites {
        for k in keys {
            if !cited.contains(k) {
                cited.push(k.clone());
            }
        }
    }
    // Each cited work's number (or label) as its first citation shows it alone.
    let groups: Vec<Vec<String>> = sites.iter().map(|s| s.2.clone()).collect();
    let labels: Vec<(String, String)> = fields::format_cached(d, &groups, splinx_cite::ListScope::Cited)
        .map(|f| f.references.iter().map(|r| (r.key.clone(), splinx_cite::plain(&r.label))).collect())
        .unwrap_or_default();
    let idx: Vec<usize> = match str_param(p, "query").map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => splinx_cite::search(&b.entries, q),
        None => (0..b.entries.len()).collect(),
    };
    let entries: Vec<Value> = idx
        .into_iter()
        .filter_map(|i| b.entries.get(i))
        .map(|e| {
            let (authors, year, title, container) = splinx_cite::csl_json::summary(e);
            let key = key_of(e);
            json!({
                "key": key, "type": e.get("type").cloned().unwrap_or(Value::Null), "authors": authors, "year": year,
                "title": title, "container": container, "cited": cited.iter().any(|c| c == key),
                "label": labels.iter().find(|l| l.0 == key).map(|l| l.1.clone()).unwrap_or_default(),
                "doi": e.get("DOI").cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    let style = fields::style_choice(d);
    Ok(json!({
        "entries": entries, "total": b.entries.len(), "style": b.style, "styleName": splinx_cite::style_name(&style), "kind": kind_name(d),
        "locale": b.locale, "numbering": if b.numbering == CiteNumbering::Alphabetical { "alphabetical" } else { "appearance" },
        "footnotes": b.footnotes.id(), "source": b.source, "cited": cited, "order": b.order,
    }))
}

fn get(s: &mut Session, p: &Value) -> Result<Value> {
    let key = str_param(p, "key").ok_or_else(|| bad("bib.get", "missing `key`"))?;
    s.doc()?.doc.bibliography.entry(key).map(|e| Value::Object(e.clone())).ok_or_else(|| bad("bib.get", format!("no work with key `{key}`")))
}

/// The citation keys of a LaTeX `.bbl`, in the order the references are numbered.
pub fn bbl_keys(src: &str) -> Vec<String> {
    let mut keys = vec![];
    let mut rest = src;
    while let Some(i) = rest.find("\\bibitem") {
        rest = &rest[i + "\\bibitem".len()..];
        let mut t = rest.trim_start();
        // An optional [label], which may hold braces.
        if t.starts_with('[') {
            let mut depth = 0i32;
            let mut end = None;
            for (j, c) in t.char_indices() {
                match c {
                    '[' | '{' => depth += 1,
                    ']' | '}' => {
                        depth -= 1;
                        if depth == 0 && c == ']' {
                            end = Some(j + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            t = t.get(end.unwrap_or(t.len())..).unwrap_or("").trim_start();
        }
        if let Some(body) = t.strip_prefix('{')
            && let Some(close) = body.find('}')
        {
            let k = body[..close].trim().to_string();
            if !k.is_empty() && !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    keys
}

fn set_style(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "bib.setStyle";
    let mut style: Option<String> = None;
    let mut csl: Option<String> = None;
    if let Some(st) = str_param(p, "style") {
        let st = st.trim().to_ascii_lowercase();
        if st != "custom" && splinx_cite::bundled_name(&st).is_none() {
            return Err(bad(C, format!("unknown style `{st}`: numeric, apa, nature, ieee or a bundled CSL style name (bib.styles)")));
        }
        style = Some(st);
    }
    let xml = match (str_param(p, "csl"), str_param(p, "cslPath")) {
        (Some(x), _) => Some(x.to_string()),
        (None, Some(path)) => Some(read_file(path, C)?),
        _ => None,
    };
    if let Some(x) = xml {
        splinx_cite::check_csl(&x).map_err(|e| bad(C, e))?;
        csl = Some(x);
        style = Some("custom".into());
    }
    if style.as_deref() == Some("custom") && csl.is_none() && s.doc()?.doc.bibliography.csl.is_none() {
        return Err(bad(C, "a custom style needs its CSL file (`csl` or `cslPath`)"));
    }
    let locale = match str_param(p, "locale") {
        Some(l) if !splinx_cite::has_locale(l) => return Err(bad(C, format!("unknown locale `{l}` (e.g. en-US, de-DE)"))),
        Some(l) => Some(l.trim().to_string()),
        None => None,
    };
    let numbering = match str_param(p, "numbering") {
        None => None,
        Some("appearance") => Some(CiteNumbering::Appearance),
        Some("alphabetical") => Some(CiteNumbering::Alphabetical),
        Some(_) => return Err(bad(C, "`numbering` is appearance or alphabetical")),
    };
    let order: Option<Vec<String>> = match (p.get("order"), str_param(p, "bbl")) {
        (Some(Value::Array(a)), _) => Some(a.iter().filter_map(Value::as_str).map(str::to_string).collect()),
        (Some(Value::Null), _) => Some(vec![]),
        (Some(_), _) => return Err(bad(C, "`order` is a list of keys")),
        (None, Some(path)) => Some(bbl_keys(&read_file(path, C)?)),
        (None, None) => None,
    };
    let notes = match str_param(p, "footnotes") {
        None => None,
        Some(f) => Some(NoteFormat::parse(f).ok_or_else(|| bad(C, "`footnotes` is numbers, symbols, letters or roman"))?),
    };
    if style.is_some() || locale.is_some() || numbering.is_some() || order.is_some() || notes.is_some() {
        s.edit("Citation Style", |d, _| {
            let b = &mut d.bibliography;
            if let Some(st) = style {
                b.style = st;
            }
            if let Some(x) = csl {
                b.csl = Some(x);
            }
            if let Some(l) = locale {
                b.locale = l;
            }
            if let Some(n) = numbering {
                b.numbering = n;
            }
            if let Some(o) = order {
                b.order = o;
            }
            if let Some(f) = notes {
                b.footnotes = f;
            }
            Ok(())
        })?;
    }
    let d = &s.doc()?.doc;
    let b = &d.bibliography;
    Ok(json!({
        "style": b.style, "styleName": splinx_cite::style_name(&fields::style_choice(d)), "kind": kind_name(d), "locale": b.locale,
        "numbering": if b.numbering == CiteNumbering::Alphabetical { "alphabetical" } else { "appearance" }, "order": b.order, "footnotes": b.footnotes.id(),
    }))
}

fn styles(_: &mut Session, _: &Value) -> Result<Value> {
    let presets: Vec<Value> = splinx_cite::PRESETS.iter().map(|(id, name, _, kind)| json!({"id": id, "name": name, "kind": kind.id()})).collect();
    let more: Vec<Value> = splinx_cite::MORE_STYLES.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    let bundled: Vec<Value> = splinx_cite::bundled_styles().into_iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    Ok(json!({"presets": presets, "more": more, "bundled": bundled, "locales": splinx_cite::LOCALES}))
}

fn pieces_json(p: &[splinx_cite::Piece]) -> Value {
    Value::Array(
        p.iter()
            .map(|x| {
                json!({"text": x.text, "italic": x.italic, "bold": x.bold, "smallCaps": x.small_caps,
                    "script": match x.script { splinx_cite::Script::Super => "super", splinx_cite::Script::Sub => "sub", _ => "normal" }})
            })
            .collect(),
    )
}

fn format_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "bib.format";
    let citations: Vec<Vec<String>> = match p.get("citations") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|c| match c {
                Value::String(k) => vec![k.clone()],
                Value::Array(ks) => ks.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                _ => vec![],
            })
            .collect(),
        None => vec![],
        Some(_) => return Err(bad(C, "`citations` is a list of key lists")),
    };
    let d = &s.doc()?.doc;
    let b = &d.bibliography;
    let style = match str_param(p, "style") {
        Some(st) => splinx_cite::StyleChoice::Named(st.to_string()),
        None => fields::style_choice(d),
    };
    let locale = str_param(p, "locale").unwrap_or(&b.locale);
    let list = if str_param(p, "list") == Some("all") { splinx_cite::ListScope::All } else { splinx_cite::ListScope::Cited };
    let f = splinx_cite::format(&splinx_cite::Request {
        items: &b.entries,
        style: &style,
        locale,
        citations: &citations,
        order: &b.order,
        numbering: if b.numbering == CiteNumbering::Alphabetical { splinx_cite::Numbering::Alphabetical } else { splinx_cite::Numbering::Appearance },
        list,
    })
    .map_err(|e| bad(C, e))?;
    let sup = f.superscript();
    let cites: Vec<Value> = f
        .citations
        .iter()
        .zip(&citations)
        .map(|(c, keys)| {
            let text = splinx_cite::plain(c);
            let text = if text.trim().is_empty() { format!("[{}?]", keys.join(", ")) } else { text };
            json!({"text": text, "superscript": sup})
        })
        .collect();
    let refs: Vec<Value> = f
        .references
        .iter()
        .map(|r| json!({"key": r.key, "label": splinx_cite::plain(&r.label), "text": splinx_cite::plain(&r.body), "runs": pieces_json(&r.body), "labelRuns": pieces_json(&r.label)}))
        .collect();
    Ok(json!({"citations": cites, "references": refs, "missing": f.missing, "hanging": f.hanging, "superscript": sup}))
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let entries = &s.doc()?.doc.bibliography.entries;
    let text = serde_json::to_string_pretty(entries).map_err(|e| bad("bib.export", e.to_string()))?;
    if let Some(path) = str_param(p, "path") {
        std::fs::write(path, &text).map_err(|e| bad("bib.export", format!("can't write {path}: {e}")))?;
    }
    Ok(json!({ "text": text }))
}

// ---------- fields in text ----------

/// The text object a field goes into: `id`, else the one selected text object.
fn field_target(s: &Session, p: &Value, cmd: &str) -> Result<NodeId> {
    if let Some(id) = id_param(p, "id") {
        return Ok(id);
    }
    let st = s.doc()?;
    let texts: Vec<NodeId> =
        st.selection.objects.iter().copied().filter(|id| matches!(st.doc.node(*id).map(|n| &n.kind), Some(NodeKind::Text(_)))).collect();
    match texts.as_slice() {
        [one] => Ok(*one),
        [] => Err(bad(cmd, "select a text object (or give `id`)")),
        _ => Err(bad(cmd, "select one text object (or give `id`)")),
    }
}

fn text_obj(s: &Session, id: NodeId, cmd: &str) -> Result<TextObject> {
    match s.doc()?.doc.node(id).map(|n| &n.kind) {
        Some(NodeKind::Text(t)) if t.generated.is_none() => Ok((**t).clone()),
        Some(NodeKind::Text(_)) => Err(bad(cmd, "this text is written by Splinx (a reference list or footnotes): insert into other text")),
        Some(_) => Err(bad(cmd, format!("object {} is not text", id.0))),
        None => Err(EngineError::NoNode(id)),
    }
}

/// Insert a field run at `at..end` (default: the end) → (id, caret after the field, its text).
fn insert_field(s: &mut Session, p: &Value, cmd: &str, label: &str, field: TextField, placeholder: &str) -> Result<(NodeId, usize, String)> {
    let id = field_target(s, p, cmd)?;
    let t = text_obj(s, id, cmd)?;
    let len = edit::runs_len(&t.runs);
    let at = p.get("at").and_then(Value::as_u64).map(|v| (v as usize).min(len));
    let end = p.get("end").and_then(Value::as_u64).map(|v| (v as usize).min(len));
    let (a, b) = match (at, end) {
        (Some(a), Some(b)) => (a.min(b), a.max(b)),
        (Some(a), None) => (a, a),
        (None, _) => (len, len),
    };
    let (a, b) = edit::snap_to_fields(&t.runs, a, b);
    let style = edit::insertion_style(&t.runs, a, b);
    let run = TextRun { text: placeholder.to_string(), style, field: Some(field.clone()) };
    s.edit(label, |d, _| {
        let Some(NodeKind::Text(t)) = d.node_mut(id).map(|n| &mut n.kind) else { return Err(EngineError::NoNode(id)) };
        edit::replace_range_styled(&mut t.runs, a, b, &[run]);
        refresh_bounds(t);
        Ok(())
    })?;
    // The label is set now (the edit's refresh); the caret goes after it.
    let t = text_obj(s, id, cmd)?;
    let mut off = 0;
    for r in &t.runs {
        let e = off + r.text.len();
        if off >= a && r.field.as_ref() == Some(&field) {
            return Ok((id, e, r.text.clone()));
        }
        off = e;
    }
    Ok((id, a, String::new()))
}

fn keys_param(p: &Value, cmd: &str) -> Result<Vec<String>> {
    let keys: Vec<String> = match p.get("keys") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect(),
        Some(Value::String(k)) => k.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect(),
        _ => vec![],
    };
    if keys.is_empty() {
        return Err(bad(cmd, "missing `keys` (citation keys of the bibliography's works)"));
    }
    if keys.len() > 200 {
        return Err(bad(cmd, "at most 200 works in one citation"));
    }
    Ok(keys)
}

fn insert_citation(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "text.insertCitation";
    let keys = keys_param(p, C)?;
    let (id, caret, text) = insert_field(s, p, C, "Insert Citation", TextField::Cite { keys: keys.clone() }, "[?]")?;
    let missing: Vec<&String> = keys.iter().filter(|k| !s.doc().is_ok_and(|d| d.doc.bibliography.has(k))).collect();
    Ok(json!({"id": id.0, "caret": caret, "text": text, "missing": missing}))
}

fn insert_footnote(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "text.insertFootnote";
    let note = str_param(p, "note").map(str::trim).unwrap_or_default().to_string();
    if note.is_empty() {
        return Err(bad(C, "missing `note` (the footnote's text)"));
    }
    if note.len() > 8192 {
        return Err(bad(C, "a footnote is at most 8192 bytes"));
    }
    let (id, caret, mark) = insert_field(s, p, C, "Insert Footnote", TextField::Footnote { note }, "*")?;
    Ok(json!({"id": id.0, "caret": caret, "mark": mark}))
}

/// The field run containing `at` or ending at it → (run index, start, end).
pub fn field_at(t: &TextObject, at: usize) -> Option<(usize, usize, usize)> {
    let mut off = 0;
    let mut hit = None;
    for (i, r) in t.runs.iter().enumerate() {
        let e = off + r.text.len();
        if r.field.is_some() && off <= at && at <= e {
            // A field starting at the caret loses to one ending there.
            if hit.is_none() || at < e {
                hit = Some((i, off, e));
            }
        }
        off = e;
    }
    hit
}

fn edit_field(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "text.editField";
    let id = id_param(p, "id").ok_or_else(|| bad(C, "missing `id`"))?;
    let at = p.get("at").and_then(Value::as_u64).ok_or_else(|| bad(C, "missing `at`"))? as usize;
    let t = text_obj(s, id, C)?;
    let (ri, a, b) = field_at(&t, at).ok_or_else(|| bad(C, "no citation or footnote there"))?;
    let field = t.runs.get(ri).and_then(|r| r.field.clone()).ok_or_else(|| bad(C, "no field there"))?;
    let new = match (&field, p.get("keys"), str_param(p, "note")) {
        (TextField::Cite { .. }, Some(_), _) => Some(TextField::Cite { keys: keys_param(p, C)? }),
        (TextField::Footnote { .. }, _, Some(n)) if !n.trim().is_empty() => Some(TextField::Footnote { note: n.trim().to_string() }),
        (TextField::Footnote { .. }, _, Some(_)) => return Err(bad(C, "a footnote needs text (delete its mark to remove it)")),
        _ => None,
    };
    let Some(new) = new else {
        return Ok(match field {
            TextField::Cite { keys } => json!({"kind": "cite", "keys": keys, "start": a, "end": b}),
            TextField::Footnote { note } => json!({"kind": "footnote", "note": note, "start": a, "end": b}),
        });
    };
    s.edit("Edit Field", |d, _| {
        let Some(NodeKind::Text(t)) = d.node_mut(id).map(|n| &mut n.kind) else { return Err(EngineError::NoNode(id)) };
        if let Some(r) = t.runs.get_mut(ri) {
            r.field = Some(new);
        }
        Ok(())
    })?;
    Ok(json!({"id": id.0}))
}

fn insert_list(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let d = &st.doc;
    let sel = d.bounds_of(&st.selection.objects, false);
    let ab = st.selection.objects.first().and_then(|id| d.node(*id)).and_then(|n| n.geometric_bounds()).and_then(|b| d.artboard_at(b.center()));
    let ab = ab.and_then(|i| d.artboards.get(i)).or(d.artboards.first()).map(|a| a.rect);
    let ab = ab.unwrap_or(Rect::new(0.0, 0.0, 612.0, 792.0));
    let m = (ab.width().min(ab.height()) * 0.06).clamp(12.0, 72.0);
    let (x, y, w) = match sel {
        Some(b) if p.get("x").is_none() => (b.x0, b.y1 + 12.0, b.width().max(240.0)),
        _ => (ab.x0 + m, ab.y0 + ab.height() * 0.55, ab.width() - 2.0 * m),
    };
    let x = f64_or(p, "x", x);
    let y = f64_or(p, "y", y);
    let w = f64_or(p, "width", w).clamp(20.0, 20000.0);
    let mut q = p.clone();
    if q.get("size").is_none() {
        q["size"] = json!(9.0);
    }
    let style = super::create::new_type_style(s, &q);
    let mut t = TextObject::point(Point::new(x, y), "", style);
    t.kind = TextKind::Area { frame: shapes::rectangle(Rect::new(0.0, 0.0, w, f64_or(p, "height", 40.0).max(10.0))) };
    let keys: Vec<String> =
        p.get("keys").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    t.generated = Some(GeneratedText::Bibliography { all: bool_or(p, "all", false), keys });
    refresh_bounds(&mut t);
    let r =
        super::create::add_node(s, "Insert Bibliography", NodeKind::Text(Box::new(t)), splinx_doc::Appearance::default(), Some("References".into()))?;
    Ok(r)
}

// ---------- lists ----------

fn text_targets(s: &Session, p: &Value, cmd: &str) -> Result<Vec<NodeId>> {
    let d = &s.doc()?.doc;
    let ids: Vec<NodeId> =
        targets(s, p)?.into_iter().filter(|id| matches!(d.node(*id).map(|n| &n.kind), Some(NodeKind::Text(t)) if t.generated.is_none())).collect();
    if ids.is_empty() {
        return Err(bad(cmd, "select text (or give `ids`)"));
    }
    Ok(ids)
}

fn strings(v: &Value, cmd: &str, what: &str) -> Result<Vec<String>> {
    let a = v.as_array().ok_or_else(|| bad(cmd, format!("`{what}` is a list of strings, one per level")))?;
    let out: Vec<String> =
        a.iter().filter_map(Value::as_str).map(str::to_string).filter(|s| !s.is_empty() && s.chars().count() <= 8).take(MAX_LIST_LEVELS).collect();
    if out.is_empty() {
        return Err(bad(cmd, format!("`{what}`: give at least one (up to 8 characters each)")));
    }
    Ok(out)
}

fn list_set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "text.list.set";
    let ids = text_targets(s, p, C)?;
    let kind = match str_param(p, "kind") {
        None => None,
        Some("bullet" | "bullets") => Some(Some(ListKind::Bullet)),
        Some("number" | "numbers" | "numbered") => Some(Some(ListKind::Number)),
        Some("none") => Some(None),
        Some(_) => return Err(bad(C, "`kind` is bullet, number or none")),
    };
    let bullets = p.get("bullets").map(|v| strings(v, C, "bullets")).transpose()?;
    let numbers = p.get("numbers").map(|v| strings(v, C, "numbers")).transpose()?;
    let indent = match p.get("indent") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => Some(Some(v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(C, "`indent` is a number of points"))?.clamp(0.0, 1000.0))),
    };
    let start = p.get("start").and_then(Value::as_u64).map(|v| v.min(1_000_000) as u32);
    let cont = p.get("continue").and_then(Value::as_bool);
    let out = s.edit("List", |d, _| {
        let mut out = Value::Null;
        for id in &ids {
            let Some(NodeKind::Text(t)) = d.node_mut(*id).map(|n| &mut n.kind) else { continue };
            let mut l = match kind {
                Some(None) => {
                    t.para.list = None;
                    refresh_bounds(t);
                    continue;
                }
                Some(Some(k)) => {
                    let mut l = t.para.list.clone().unwrap_or_default();
                    l.kind = k;
                    l
                }
                None => t.para.list.clone().unwrap_or_default(),
            };
            if let Some(b) = &bullets {
                l.bullets = b.clone();
            }
            if let Some(n) = &numbers {
                l.numbers = n.clone();
            }
            if let Some(i) = indent {
                l.indent = i;
            }
            if let Some(st) = start {
                l.start = st;
            }
            if let Some(c) = cont {
                l.continue_numbering = c;
                if !c {
                    l.continued_at = None;
                }
            }
            out = serde_json::to_value(&l).unwrap_or(Value::Null);
            t.para.list = Some(l);
            refresh_bounds(t);
        }
        Ok(out)
    })?;
    Ok(json!({ "list": out }))
}

fn list_kind(s: &mut Session, p: &Value, kind: Option<ListKind>) -> Result<Value> {
    let mut q = json!({"kind": match kind { Some(ListKind::Bullet) => "bullet", Some(ListKind::Number) => "number", None => "none" }});
    copy_targets(p, &mut q);
    list_set(s, &q)
}

/// Paragraph starts (bytes) of `text` whose paragraph touches `a..b`.
fn paragraph_starts(text: &str, a: usize, b: usize) -> Vec<usize> {
    let mut starts = vec![0];
    starts.extend(text.char_indices().filter(|(_, c)| *c == '\n').map(|(i, _)| i + 1));
    let ends: Vec<usize> = starts.iter().skip(1).map(|s| s - 1).chain(std::iter::once(text.len())).collect();
    starts.into_iter().zip(ends).filter(|(s, e)| *s <= b && *e >= a).map(|(s, _)| s).collect()
}

fn list_indent(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "text.list.indent";
    let ids = text_targets(s, p, C)?;
    let delta = p.get("delta").and_then(Value::as_i64).unwrap_or(1).signum();
    let range = (p.get("start").and_then(Value::as_u64), p.get("end").and_then(Value::as_u64));
    let out = s.edit(if delta > 0 { "Increase List Level" } else { "Decrease List Level" }, |d, _| {
        let mut out = (0usize, 0usize);
        for id in &ids {
            let Some(NodeKind::Text(t)) = d.node_mut(*id).map(|n| &mut n.kind) else { continue };
            let text = t.plain_text();
            let (a, b) = match range {
                (Some(a), Some(b)) => (a as usize, b as usize),
                (Some(a), None) => (a as usize, a as usize),
                _ => (0, text.len()),
            };
            let (mut na, mut nb) = (a.min(b), a.max(b));
            // From the last paragraph back, so earlier offsets stay put.
            for st in paragraph_starts(&text, na, nb).into_iter().rev() {
                let tabs = text.get(st..).map_or(0, |r| r.bytes().take_while(|c| *c == b'\t').count());
                if delta > 0 && tabs + 1 < MAX_LIST_LEVELS {
                    let style = edit::style_at(&t.runs, st);
                    edit::replace_range_styled(&mut t.runs, st, st, &[TextRun::new("\t", style)]);
                    if st <= na {
                        na += 1;
                    }
                    nb += 1;
                } else if delta < 0 && tabs > 0 {
                    edit::replace_range(&mut t.runs, st, st + 1, "");
                    if st < na {
                        na -= 1;
                    }
                    nb = nb.saturating_sub(1);
                }
            }
            if t.para.list.is_none() {
                t.para.list = Some(ListStyle::default());
            }
            refresh_bounds(t);
            out = (na, nb);
        }
        Ok(out)
    })?;
    Ok(json!({"start": out.0, "end": out.1}))
}

#[cfg(test)]
#[path = "tests_bib.rs"]
mod tests;
