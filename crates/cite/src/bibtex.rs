//! BibTeX and BibLaTeX → CSL-JSON.
//!
//! The biblatex parser reads the file (string macros, `crossref`, LaTeX accents and escapes); each
//! entry then maps onto a CSL item the way reference managers map them: entry types onto CSL
//! types, `journal` and `booktitle` onto `container-title`, `school` and `institution` onto
//! `publisher`, `address` onto `publisher-place`, and so on. Braced words keep their case (CSL's
//! `nocase` markup), as BibTeX styles keep them.

use biblatex::{Bibliography, Chunk, DateValue, Entry, EntryType, PermissiveType, Person, Spanned};
use serde_json::{Map, Value, json};

use crate::Item;
use crate::csl_json::{MAX_ITEMS, assign_ids, month_number};

/// Largest .bib text read (bytes).
pub const MAX_BYTES: usize = 32 << 20;

/// Parse BibTeX/BibLaTeX → (CSL-JSON items, warnings). An entry that doesn't parse is left out
/// with a warning; the rest are read.
pub fn parse(src: &str) -> Result<(Vec<Item>, Vec<String>), String> {
    if src.len() > MAX_BYTES {
        return Err(format!("the bibliography is larger than {} MB", MAX_BYTES >> 20));
    }
    let mut warnings = vec![];
    let entries: Vec<Entry> = match Bibliography::parse(src) {
        Ok(b) => b.into_iter().collect(),
        Err(_) => {
            // One bad entry fails the whole file: read the entries one by one (with the @string
            // definitions before each).
            let (strings, chunks) = split_entries(src);
            let mut out = vec![];
            for (line, chunk) in chunks {
                match Bibliography::parse(&format!("{strings}\n{chunk}")) {
                    Ok(b) => out.extend(b),
                    Err(e) => warnings.push(format!("line {line}: an entry that couldn't be read was left out ({:?})", e.kind)),
                }
            }
            out
        }
    };
    if entries.is_empty() && !src.contains('@') {
        return Err("no BibTeX entries found".into());
    }
    let mut items = vec![];
    for e in entries.iter().take(MAX_ITEMS) {
        if matches!(e.entry_type, EntryType::XData | EntryType::Set) {
            continue;
        }
        items.push(convert(e));
    }
    if entries.len() > MAX_ITEMS {
        warnings.push(format!("only the first {MAX_ITEMS} entries were read"));
    }
    warnings.extend(assign_ids(&mut items));
    Ok((items, warnings))
}

/// The @string/@preamble blocks, and the other entries with the line each starts on.
fn split_entries(src: &str) -> (String, Vec<(usize, String)>) {
    let mut strings = String::new();
    let mut chunks: Vec<(usize, String)> = vec![];
    let mut cur: Option<(usize, String)> = None;
    let flush = |cur: &mut Option<(usize, String)>, strings: &mut String, chunks: &mut Vec<(usize, String)>| {
        if let Some((line, text)) = cur.take() {
            let head = text.trim_start().to_ascii_lowercase();
            if head.starts_with("@string") || head.starts_with("@preamble") {
                strings.push_str(&text);
                strings.push('\n');
            } else if !head.starts_with("@comment") {
                chunks.push((line, text));
            }
        }
    };
    for (i, l) in src.lines().enumerate() {
        if l.trim_start().starts_with('@') {
            flush(&mut cur, &mut strings, &mut chunks);
            cur = Some((i + 1, String::new()));
        }
        if let Some((_, t)) = cur.as_mut() {
            t.push_str(l);
            t.push('\n');
        }
    }
    flush(&mut cur, &mut strings, &mut chunks);
    (strings, chunks)
}

/// A few TeX maths commands as Unicode (titles like "$\alpha$-helix").
fn math_text(s: &str) -> String {
    const GREEK: [(&str, &str); 30] = [
        ("alpha", "α"),
        ("beta", "β"),
        ("gamma", "γ"),
        ("delta", "δ"),
        ("epsilon", "ε"),
        ("varepsilon", "ε"),
        ("zeta", "ζ"),
        ("eta", "η"),
        ("theta", "θ"),
        ("kappa", "κ"),
        ("lambda", "λ"),
        ("mu", "μ"),
        ("nu", "ν"),
        ("xi", "ξ"),
        ("pi", "π"),
        ("rho", "ρ"),
        ("sigma", "σ"),
        ("tau", "τ"),
        ("phi", "φ"),
        ("varphi", "φ"),
        ("chi", "χ"),
        ("psi", "ψ"),
        ("omega", "ω"),
        ("Gamma", "Γ"),
        ("Delta", "Δ"),
        ("Theta", "Θ"),
        ("Lambda", "Λ"),
        ("Sigma", "Σ"),
        ("Omega", "Ω"),
        ("infty", "∞"),
    ];
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut name = String::new();
                while let Some(&n) = chars.peek().filter(|n| n.is_ascii_alphabetic()) {
                    name.push(n);
                    chars.next();
                }
                match GREEK.iter().find(|(k, _)| *k == name) {
                    Some((_, g)) => out.push_str(g),
                    None => out.push_str(&name),
                }
            }
            '{' | '}' | '$' => {}
            '^' | '_' => {}
            _ => out.push(c),
        }
    }
    out
}

/// The text of a field: braced parts that carry capitals keep their case (`nocase` spans).
fn chunks_text(chunks: &[Spanned<Chunk>]) -> String {
    let mut out = String::new();
    for c in chunks {
        match &c.v {
            Chunk::Normal(s) => out.push_str(s),
            Chunk::Verbatim(s) if s.chars().any(char::is_uppercase) && s.chars().count() > 1 => {
                out.push_str("<span class=\"nocase\">");
                out.push_str(&escape(s));
                out.push_str("</span>");
            }
            Chunk::Verbatim(s) => out.push_str(s),
            Chunk::Math(s) => out.push_str(&math_text(s)),
        }
    }
    // BibTeX dashes and ties.
    let out = tex_leftovers(&out.replace("---", "—").replace("--", "–").replace('~', "\u{a0}"));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Clean what the parser leaves of some LaTeX: a backslash before a letter (`\i` of `{\'\i}`),
/// an accent placed before its letter, and decomposed accents (composed, NFC).
fn tex_leftovers(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;
    if !s.contains('\\') && !s.chars().any(is_combining_mark) {
        return s.to_string();
    }
    let mut chars: Vec<char> = vec![];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                // `\'\i`: the accent came out before a backslash and its letter.
                Some(m) if is_combining_mark(m) => {
                    it.next();
                    if let Some(l) = it.next_if(|l| l.is_alphabetic()) {
                        chars.push(if l == 'ı' { 'i' } else { l });
                    }
                    chars.push(m);
                    continue;
                }
                Some(n) if n.is_alphabetic() => continue,
                _ => {}
            }
        }
        chars.push(c);
    }
    // A combining mark with no letter before it belongs to the letter after it.
    let mut i = 0;
    while i + 1 < chars.len() {
        let before_ok = i > 0 && chars.get(i - 1).is_some_and(|p| p.is_alphabetic());
        if is_combining_mark(chars[i]) && !before_ok && chars[i + 1].is_alphabetic() {
            chars.swap(i, i + 1);
            if chars[i] == 'ı' {
                chars[i] = 'i';
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    chars.into_iter().collect::<String>().nfc().collect()
}

/// Keep a literal "<" from reading as markup.
fn escape(s: &str) -> String {
    s.replace('<', "‹")
}

fn text(e: &Entry, k: &str) -> Option<String> {
    e.get(k).map(chunks_text).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// The value without `nocase` markup (for numbers, identifiers and places).
fn plain(e: &Entry, k: &str) -> Option<String> {
    text(e, k).map(|s| crate::csl_json::strip_markup(&s).0)
}

fn name(p: &Person) -> Value {
    let part = |s: &str| tex_leftovers(s.trim());
    let (family, given, prefix, suffix) = (part(&p.name), part(&p.given_name), part(&p.prefix), part(&p.suffix));
    if given.is_empty() && prefix.is_empty() {
        return json!({ "literal": family });
    }
    let mut m = Map::new();
    m.insert("family".into(), family.into());
    if !given.is_empty() {
        m.insert("given".into(), given.into());
    }
    if !prefix.is_empty() {
        m.insert("non-dropping-particle".into(), prefix.into());
    }
    if !suffix.is_empty() {
        m.insert("suffix".into(), suffix.into());
    }
    Value::Object(m)
}

fn names(e: &Entry, k: &str) -> Option<Value> {
    let people: Vec<Person> = e.get_as(k).ok()?;
    let v: Vec<Value> = people.iter().filter(|p| !p.name.trim().is_empty()).map(name).collect();
    (!v.is_empty()).then_some(Value::Array(v))
}

fn date_value(d: &PermissiveType<biblatex::Date>) -> Option<Value> {
    match d {
        PermissiveType::Typed(d) => {
            let at = match &d.value {
                DateValue::At(a) | DateValue::After(a) | DateValue::Before(a) | DateValue::Between(a, _) => a,
            };
            let mut parts = vec![i64::from(at.year)];
            if let Some(m) = at.month {
                parts.push(i64::from(m) + 1);
                if let Some(day) = at.day {
                    parts.push(i64::from(day) + 1);
                }
            }
            Some(json!({ "date-parts": [parts] }))
        }
        PermissiveType::Chunks(c) => crate::csl_json::clean_date(&Value::String(chunks_text(c))),
    }
}

/// The CSL type of an entry, and a genre for theses and reports.
fn csl_type(e: &Entry) -> (&'static str, Option<&'static str>) {
    let has = |k: &str| e.get(k).is_some();
    match &e.entry_type {
        EntryType::Article => ("article-journal", None),
        EntryType::Book | EntryType::MvBook | EntryType::Collection | EntryType::MvCollection | EntryType::Reference | EntryType::MvReference => {
            ("book", None)
        }
        EntryType::Proceedings | EntryType::MvProceedings | EntryType::Manual => ("book", None),
        EntryType::InBook
        | EntryType::InCollection
        | EntryType::BookInBook
        | EntryType::SuppBook
        | EntryType::SuppCollection
        | EntryType::InReference => ("chapter", None),
        EntryType::InProceedings => ("paper-conference", None),
        EntryType::PhdThesis => ("thesis", Some("PhD thesis")),
        EntryType::MastersThesis => ("thesis", Some("Master's thesis")),
        EntryType::Thesis => ("thesis", None),
        EntryType::TechReport => ("report", Some("Technical report")),
        EntryType::Report => ("report", None),
        EntryType::Booklet => ("pamphlet", None),
        EntryType::Unpublished => ("manuscript", None),
        EntryType::Patent => ("patent", None),
        EntryType::Dataset => ("dataset", None),
        EntryType::Software => ("software", None),
        EntryType::Periodical | EntryType::SuppPeriodical => ("periodical", None),
        EntryType::Online => ("webpage", None),
        EntryType::Misc | EntryType::Set | EntryType::XData => {
            if has("eprint") || has("archiveprefix") || has("eprinttype") {
                ("article", None)
            } else if has("url") && !has("publisher") && !has("howpublished") {
                ("webpage", None)
            } else {
                ("document", None)
            }
        }
        EntryType::Unknown(t) => match t.to_ascii_lowercase().as_str() {
            "conference" => ("paper-conference", None),
            "electronic" | "www" | "webpage" => ("webpage", None),
            "standard" => ("standard", None),
            _ => ("document", None),
        },
    }
}

/// A DOI from a `doi` field or a doi.org URL.
fn doi_of(e: &Entry) -> Option<String> {
    plain(e, "doi")
        .and_then(|d| crate::doi::normalize(&d))
        .or_else(|| plain(e, "url").and_then(|u| u.contains("doi.org/").then(|| crate::doi::normalize(&u)).flatten()))
}

/// One BibTeX entry as a CSL-JSON item.
pub fn convert(e: &Entry) -> Item {
    let mut it = Map::new();
    let (ty, genre) = csl_type(e);
    it.insert("id".into(), e.key.trim().into());
    it.insert("type".into(), ty.into());
    let mut set = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            it.insert(k.into(), Value::String(v));
        }
    };
    set("title", text(e, "title"));
    set("title-short", text(e, "shorttitle"));
    let container = match ty {
        "article-journal" | "periodical" => text(e, "journaltitle").or_else(|| text(e, "journal")),
        "chapter" | "paper-conference" => text(e, "booktitle").or_else(|| text(e, "maintitle")),
        _ => None,
    };
    set("container-title", container);
    set("collection-title", text(e, "series"));
    set("volume", plain(e, "volume"));
    let number = plain(e, "number").or_else(|| plain(e, "issue"));
    if ty == "article-journal" {
        set("issue", number);
    } else {
        set("number", number);
    }
    set("page", plain(e, "pages").map(|p| p.replace(['–', '—'], "-")));
    set("edition", plain(e, "edition"));
    let publisher = text(e, "publisher").or_else(|| text(e, "school")).or_else(|| text(e, "institution")).or_else(|| text(e, "organization"));
    set("publisher", publisher);
    set("publisher-place", text(e, "location").or_else(|| text(e, "address")));
    set("genre", text(e, "type").or(genre.map(str::to_string)));
    set("ISBN", plain(e, "isbn"));
    set("ISSN", plain(e, "issn"));
    set("URL", plain(e, "url"));
    set("DOI", doi_of(e));
    set("note", text(e, "note").or_else(|| text(e, "howpublished").filter(|h| !h.contains("\\url") && !h.starts_with("http"))));
    set("language", plain(e, "langid").or_else(|| plain(e, "language")));
    set("event-title", text(e, "eventtitle"));
    // arXiv and other e-prints.
    if let Some(ep) = plain(e, "eprint") {
        let archive = plain(e, "archiveprefix").or_else(|| plain(e, "eprinttype")).unwrap_or_default();
        if archive.eq_ignore_ascii_case("arxiv") || ep.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            if !it.contains_key("container-title") && ty == "article" {
                it.insert("publisher".into(), "arXiv".into());
            }
            it.insert("number".into(), Value::String(format!("arXiv:{ep}")));
            // arXiv's own DOI, which styles print as a link.
            if !it.contains_key("DOI") {
                it.insert("DOI".into(), Value::String(format!("10.48550/arXiv.{ep}")));
            }
        }
    }
    for k in ["author", "editor", "translator"] {
        if let Some(v) = names(e, k) {
            it.insert(k.into(), v);
        }
    }
    if let Ok(d) = e.date() {
        if let Some(v) = date_value(&d) {
            it.insert("issued".into(), v);
        }
    } else if let Some(y) = plain(e, "year") {
        // A year biblatex won't read as a date ("2021a", "in press").
        if let Some(v) = crate::csl_json::clean_date(&Value::String(y.clone())) {
            let mut v = v;
            if let (Some(m), Some(parts)) =
                (plain(e, "month").and_then(|m| month_number(&m)), v.pointer_mut("/date-parts/0").and_then(Value::as_array_mut))
            {
                parts.truncate(1);
                parts.push(m.into());
            }
            it.insert("issued".into(), v);
        } else {
            it.insert("issued".into(), json!({ "literal": y }));
        }
    }
    if let Ok(d) = e.url_date()
        && let Some(v) = date_value(&d)
    {
        it.insert("accessed".into(), v);
    }
    it
}
