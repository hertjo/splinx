//! CSL-JSON: reading it, and preparing items for the processor.
//!
//! Items are kept as the user's JSON (the document stores them as they came). Before formatting,
//! [`prepare`] makes a clean copy the processor accepts: rich-text markup taken out (`<i>`, `<b>`,
//! `<sup>`, `<sub>`, `<span class="nocase">`), dates reduced to one date, names and numbers in
//! their CSL shapes, anything else left out.

use hayagriva::citationberg::json;
use serde_json::{Map, Value, json};

use crate::Item;

/// Most items one bibliography holds.
pub const MAX_ITEMS: usize = 20_000;
/// Longest string kept in an item (bytes).
const MAX_STRING: usize = 64 * 1024;

/// CSL name variables.
pub const NAME_VARS: [&str; 26] = [
    "author",
    "chair",
    "collection-editor",
    "compiler",
    "composer",
    "container-author",
    "contributor",
    "curator",
    "director",
    "editor",
    "editorial-director",
    "executive-producer",
    "guest",
    "host",
    "illustrator", // brand-ok: a CSL-JSON contributor role
    "interviewer",
    "narrator",
    "organizer",
    "original-author",
    "performer",
    "producer",
    "recipient",
    "reviewed-author",
    "script-writer",
    "series-creator",
    "translator",
];

/// CSL date variables.
pub const DATE_VARS: [&str; 6] = ["accessed", "available-date", "event-date", "issued", "original-date", "submitted"];

/// CSL item types.
pub const TYPES: [&str; 45] = [
    "article",
    "article-journal",
    "article-magazine",
    "article-newspaper",
    "bill",
    "book",
    "broadcast",
    "chapter",
    "classic",
    "collection",
    "dataset",
    "document",
    "entry",
    "entry-dictionary",
    "entry-encyclopedia",
    "event",
    "figure",
    "graphic",
    "hearing",
    "interview",
    "legal_case",
    "legislation",
    "manuscript",
    "map",
    "motion_picture",
    "musical_score",
    "pamphlet",
    "paper-conference",
    "patent",
    "performance",
    "periodical",
    "personal_communication",
    "post",
    "post-weblog",
    "regulation",
    "report",
    "review",
    "review-book",
    "software",
    "song",
    "speech",
    "standard",
    "thesis",
    "treaty",
    "webpage",
];

/// Read CSL-JSON: an array of items or one item → (items, warnings). Items without an `id` get
/// one from their first author and year; repeated ids get a letter.
pub fn parse(src: &str) -> Result<(Vec<Item>, Vec<String>), String> {
    let v: Value = serde_json::from_str(src).map_err(|e| format!("not valid CSL-JSON: {e}"))?;
    let list = match v {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.remove("items") {
            Some(Value::Array(a)) => a,
            _ => vec![Value::Object(o)],
        },
        _ => return Err("CSL-JSON must be an array of items or one item".into()),
    };
    let mut items = vec![];
    let mut warnings = vec![];
    for (n, v) in list.into_iter().enumerate() {
        if items.len() >= MAX_ITEMS {
            warnings.push(format!("only the first {MAX_ITEMS} items were read"));
            break;
        }
        let Value::Object(mut it) = v else {
            warnings.push(format!("item {}: not an object, left out", n + 1));
            continue;
        };
        if let Some(Value::Number(id)) = it.get("id").cloned() {
            it.insert("id".into(), Value::String(id.to_string()));
        }
        if !it.get("type").and_then(Value::as_str).is_some_and(|t| !t.is_empty()) {
            it.insert("type".into(), "document".into());
        }
        items.push(it);
    }
    let w = assign_ids(&mut items);
    warnings.extend(w);
    Ok((items, warnings))
}

/// Give items without an id one (author + year), and make ids unique (a, b, … appended) →
/// warnings for the ids changed.
pub fn assign_ids(items: &mut [Item]) -> Vec<String> {
    let mut seen: Vec<String> = vec![];
    let mut warnings = vec![];
    for it in items.iter_mut() {
        let id = it.get("id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let base = id.clone().unwrap_or_else(|| suggest_key(it));
        let mut key = base.clone();
        let mut n = 0u32;
        while seen.contains(&key) {
            key = format!("{base}{}", letter(n));
            n += 1;
        }
        if id.as_deref().is_some_and(|i| i != key) {
            warnings.push(format!("the key `{base}` was used twice: the second is `{key}`"));
        }
        it.insert("id".into(), Value::String(key.clone()));
        seen.push(key);
    }
    warnings
}

fn letter(n: u32) -> String {
    let mut s = String::new();
    let mut n = n;
    loop {
        s.insert(0, char::from(b'a' + (n % 26) as u8));
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s
}

/// A citation key for an item: the first author's family name and the year (`smith2021`).
pub fn suggest_key(it: &Item) -> String {
    let name = first_family(it)
        .unwrap_or_else(|| it.get("title").and_then(Value::as_str).unwrap_or("ref").split_whitespace().next().unwrap_or("ref").to_string());
    let mut key: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if key.is_empty() {
        key = "ref".into();
    }
    if let Some(y) = year(it) {
        key.push_str(&y.to_string());
    }
    key
}

fn first_family(it: &Item) -> Option<String> {
    ["author", "editor"].iter().find_map(|k| {
        it.get(*k)?.as_array()?.first().and_then(|n| n.get("family").or_else(|| n.get("literal")).and_then(Value::as_str).map(str::to_string))
    })
}

/// The year an item was issued.
pub fn year(it: &Item) -> Option<i64> {
    let d = it.get("issued")?;
    match d {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.get(..4)?.parse().ok(),
        Value::Object(o) => {
            if let Some(p) = o.get("date-parts").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_array).and_then(|a| a.first()) {
                return p.as_i64().or_else(|| p.as_str().and_then(|s| s.trim().parse().ok()));
            }
            o.get("raw").or_else(|| o.get("literal")).and_then(Value::as_str).and_then(|s| {
                let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
                (digits.len() == 4).then(|| digits.parse().ok()).flatten()
            })
        }
        _ => None,
    }
}

/// The text searched for an item: key, names, year, title, container and DOI.
pub fn search_text(it: &Item) -> String {
    let mut s = String::new();
    let mut add = |t: &str| {
        s.push_str(t);
        s.push(' ');
    };
    for k in ["id", "title", "container-title", "DOI", "publisher"] {
        if let Some(v) = it.get(k).and_then(Value::as_str) {
            add(&strip_markup(v).0);
        }
    }
    for k in ["author", "editor"] {
        for n in it.get(k).and_then(Value::as_array).into_iter().flatten() {
            for f in ["family", "given", "literal"] {
                if let Some(v) = n.get(f).and_then(Value::as_str) {
                    add(v);
                }
            }
        }
    }
    if let Some(y) = year(it) {
        add(&y.to_string());
    }
    s
}

/// A short description of an item for lists: (authors, year, title, container).
pub fn summary(it: &Item) -> (String, Option<i64>, String, String) {
    let names: Vec<String> = ["author", "editor"]
        .iter()
        .find_map(|k| it.get(*k).and_then(Value::as_array).filter(|a| !a.is_empty()))
        .map(|a| a.iter().filter_map(|n| n.get("family").or_else(|| n.get("literal")).and_then(Value::as_str).map(str::to_string)).collect())
        .unwrap_or_default();
    let authors = match names.as_slice() {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} & {b}"),
        [a, ..] => format!("{a} et al."),
    };
    let text = |k: &str| it.get(k).and_then(Value::as_str).map(|s| strip_markup(s).0).unwrap_or_default();
    (authors, year(it), text("title"), text("container-title"))
}

/// Take rich-text markup out of a CSL-JSON string → (plain text, the words in `nocase` spans).
pub fn strip_markup(s: &str) -> (String, Vec<String>) {
    if !s.contains('<') {
        return (s.to_string(), vec![]);
    }
    let mut out = String::with_capacity(s.len());
    let mut nocase: Vec<String> = vec![];
    // Depth of open nocase spans, and the stack of open spans (true: nocase).
    let mut spans: Vec<bool> = vec![];
    let mut current = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        let (before, tail) = rest.split_at(i);
        out.push_str(before);
        if spans.iter().any(|n| *n) {
            current.push_str(before);
        }
        let Some(j) = tail.find('>') else {
            out.push_str(tail);
            rest = "";
            break;
        };
        let tag = tail[1..j].trim().to_ascii_lowercase();
        let known = ["i", "b", "sup", "sub", "sc", "/i", "/b", "/sup", "/sub", "/sc", "/span"];
        if tag.starts_with("span") {
            spans.push(tag.contains("nocase"));
        } else if tag == "/span" {
            if spans.pop() == Some(true) && !spans.iter().any(|n| *n) {
                nocase.extend(current.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string));
                current.clear();
            }
        } else if !known.contains(&tag.as_str()) {
            // Not markup: a literal "<".
            out.push_str(&tail[..=j]);
        }
        rest = &tail[j + 1..];
    }
    out.push_str(rest);
    (out, nocase)
}

/// Words whose case CSL keeps: an upper-case letter after the first, with lower-case letters too
/// ("NeurIPS", "mRNA", "TeXbook").
fn mixed_case_words(s: &str, out: &mut Vec<String>) {
    for w in s.split(|c: char| !c.is_alphanumeric()) {
        let mut chars = w.chars();
        let Some(_) = chars.next() else { continue };
        if chars.clone().any(char::is_uppercase) && w.chars().any(char::is_lowercase) {
            out.push(w.to_string());
        }
    }
}

fn clip(s: &str) -> String {
    if s.len() <= MAX_STRING {
        return s.to_string();
    }
    let mut end = MAX_STRING;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// One date of a CSL date value (the start of a range), as `{"date-parts": [[y, m, d]]}`.
pub fn clean_date(v: &Value) -> Option<Value> {
    let parts: Vec<i64> = match v {
        Value::Number(n) => vec![n.as_i64()?],
        Value::String(s) => parse_date_string(s)?,
        Value::Object(o) => {
            if let Some(first) = o.get("date-parts").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_array) {
                first.iter().take(3).map_while(|p| p.as_i64().or_else(|| p.as_str().and_then(|s| s.trim().parse().ok()))).collect()
            } else {
                let raw = o.get("raw").or_else(|| o.get("literal")).and_then(Value::as_str)?;
                parse_date_string(raw.split('/').next().unwrap_or(raw))?
            }
        }
        _ => return None,
    };
    let (y, rest) = parts.split_first()?;
    if !(-9999..=9999).contains(y) {
        return None;
    }
    let mut out = vec![*y];
    if let Some(m) = rest.first().filter(|m| (1..=12).contains(*m)) {
        out.push(*m);
        if let Some(d) = rest.get(1).filter(|d| (1..=31).contains(*d)) {
            out.push(*d);
        }
    }
    Some(json!({ "date-parts": [out] }))
}

/// "2021", "2021-05", "2021-05-03", "May 2021" → [y, m?, d?].
fn parse_date_string(s: &str) -> Option<Vec<i64>> {
    let s = s.trim();
    let nums: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect();
    let y = nums.iter().copied().find(|n| (1000..=9999).contains(n))?;
    if s.starts_with(|c: char| c.is_ascii_digit()) && nums.first() == Some(&y) {
        return Some(nums.into_iter().take(3).collect());
    }
    let month = month_number(s);
    Some(match month {
        Some(m) => vec![y, m],
        None => vec![y],
    })
}

/// The month a text names (English names and abbreviations).
pub fn month_number(s: &str) -> Option<i64> {
    const M: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let l = s.to_ascii_lowercase();
    M.iter().position(|m| l.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w.starts_with(m))).map(|i| i as i64 + 1)
}

/// A clean copy of `it` for the processor, and the words whose case must be kept.
pub fn prepare(it: &Item) -> Result<(json::Item, Vec<String>), String> {
    let mut clean = Map::new();
    let mut protect = vec![];
    for (k, v) in it {
        if k.len() > 64 {
            continue;
        }
        let value = if NAME_VARS.contains(&k.as_str()) {
            let Some(a) = v.as_array() else { continue };
            let names: Vec<Value> = a.iter().take(500).filter_map(clean_name).collect();
            if names.is_empty() {
                continue;
            }
            Value::Array(names)
        } else if DATE_VARS.contains(&k.as_str()) {
            match clean_date(v) {
                Some(d) => d,
                None => continue,
            }
        } else {
            match v {
                Value::String(s) => {
                    let (text, nocase) = strip_markup(s);
                    protect.extend(nocase);
                    mixed_case_words(&text, &mut protect);
                    Value::String(clip(&text))
                }
                Value::Number(n) => match n.as_i64() {
                    Some(i) => Value::from(i),
                    None => Value::String(n.to_string()),
                },
                _ => continue,
            }
        };
        clean.insert(k.clone(), value);
    }
    if !clean.get("id").is_some_and(Value::is_string) {
        return Err("no `id`".into());
    }
    let ty = clean.get("type").and_then(Value::as_str).unwrap_or_default();
    if !TYPES.contains(&ty) {
        // Preprints are articles to CSL 1.0; anything else unknown is a document.
        let to = if ty == "preprint" { "article" } else { "document" };
        clean.insert("type".into(), Value::String(to.into()));
    }
    let item: json::Item = serde_json::from_value(Value::Object(clean)).map_err(|e| format!("not a CSL item: {e}"))?;
    Ok((item, protect))
}

/// A CSL name object with string parts only (or a literal name from a plain string).
fn clean_name(n: &Value) -> Option<Value> {
    match n {
        Value::String(s) if !s.trim().is_empty() => Some(json!({ "literal": clip(s.trim()) })),
        Value::Object(o) => {
            let mut m = Map::new();
            for k in ["family", "given", "non-dropping-particle", "dropping-particle", "suffix", "literal"] {
                if let Some(s) = o.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                    m.insert(k.into(), Value::String(clip(&strip_markup(s).0)));
                }
            }
            if m.contains_key("literal") {
                let lit = m.remove("literal");
                if !m.contains_key("family") {
                    return Some(json!({ "literal": lit }));
                }
            }
            if !m.contains_key("family") {
                // A given name alone is a literal one.
                return m.remove("given").map(|g| json!({ "literal": g }));
            }
            Some(Value::Object(m))
        }
        _ => None,
    }
}
