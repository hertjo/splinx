//! Citations and bibliographies.
//!
//! A bibliography is a list of CSL-JSON items (the interchange format of reference managers and of
//! doi.org): a JSON object per work, keyed by `id` (the citation key). This crate reads them from
//! BibTeX/BibLaTeX ([`bibtex`]) and CSL-JSON ([`csl_json`]), fetches one by DOI ([`doi`], on an
//! explicit request only), and formats citations and reference lists in a Citation Style Language
//! style ([`format`]).
//!
//! Formatting runs the hayagriva CSL processor on the items as CSL-JSON, with the official CSL
//! styles and locales it bundles: the four presets ([`PRESETS`]), any other bundled style by name,
//! or a CSL file the user supplies. Numbering follows the order of first citation, or a given order
//! (alphabetical, or the order of a LaTeX deck's `.bbl`): the works are cited in that order first,
//! unseen, so the processor numbers them so.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use hayagriva::citationberg::{IndependentStyle, Locale, LocaleCode, Style, json};
use hayagriva::{BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, ElemChild, ElemChildren};
use serde_json::{Map, Value};

pub mod bibtex;
pub mod csl_json;
pub mod doi;

/// One work: a CSL-JSON object with at least `id` and `type`.
pub type Item = Map<String, Value>;

/// The style presets offered first: (id, name, bundled CSL style, kind).
pub const PRESETS: [(&str, &str, &str, StyleKind); 4] = [
    ("numeric", "Numeric (Vancouver)", "taylor-and-francis-national-library-of-medicine", StyleKind::Numeric),
    ("apa", "Author–date (APA)", "american-psychological-association", StyleKind::AuthorDate),
    ("nature", "Superscript (Nature)", "nature", StyleKind::Superscript),
    ("ieee", "IEEE", "institute-of-electrical-and-electronics-engineers", StyleKind::Numeric),
];

/// More bundled styles offered by name in the style picker: (id, name).
pub const MORE_STYLES: [(&str, &str); 10] = [
    ("chicago-author-date", "Chicago (author–date)"),
    ("harvard-cite-them-right", "Harvard (Cite Them Right)"),
    ("elsevier-harvard", "Elsevier (Harvard)"),
    ("american-medical-association", "AMA"),
    ("american-chemical-society", "ACS"),
    ("american-physics-society", "American Physical Society"),
    ("american-institute-of-physics", "AIP"),
    ("springer-basic", "Springer (numeric)"),
    ("elsevier-with-titles", "Elsevier (numeric)"),
    ("springer-vancouver", "Springer (Vancouver)"),
];

/// Locales offered by the locale picker (CSL locale codes; every bundled one is accepted).
pub const LOCALES: [&str; 12] = ["en-US", "en-GB", "de-DE", "fr-FR", "es-ES", "it-IT", "nl-NL", "pt-BR", "sv-SE", "pl-PL", "ja-JP", "zh-CN"];

/// How a style cites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleKind {
    /// Bracketed numbers: [1], [1–3].
    Numeric,
    /// Raised numbers.
    Superscript,
    /// (Smith et al., 2021).
    AuthorDate,
    /// Notes or labels.
    Other,
}

impl StyleKind {
    pub fn id(self) -> &'static str {
        match self {
            StyleKind::Numeric => "numeric",
            StyleKind::Superscript => "superscript",
            StyleKind::AuthorDate => "authorDate",
            StyleKind::Other => "other",
        }
    }
}

/// The style to format in: a preset or bundled style by id, or a CSL style's XML.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StyleChoice {
    Named(String),
    Csl(String),
}

/// How numeric styles number the works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Numbering {
    /// In the order the works are first cited.
    #[default]
    Appearance,
    /// Alphabetically by first author, then year and title.
    Alphabetical,
}

/// Which works the reference list holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ListScope {
    /// The works cited.
    #[default]
    Cited,
    /// Every work in the bibliography.
    All,
    /// These works, besides the cited ones.
    Keys(Vec<String>),
}

/// What to format.
#[derive(Clone, Debug)]
pub struct Request<'a> {
    pub items: &'a [Item],
    pub style: &'a StyleChoice,
    /// CSL locale code; empty: the style's default.
    pub locale: &'a str,
    /// The citations in reading order, each the keys it cites.
    pub citations: &'a [Vec<String>],
    /// A fixed numbering order (keys); works not in it follow in `numbering` order.
    pub order: &'a [String],
    pub numbering: Numbering,
    pub list: ListScope,
}

/// Vertical position of a piece of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Script {
    #[default]
    Normal,
    Super,
    Sub,
}

/// A piece of formatted text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub italic: bool,
    pub bold: bool,
    pub small_caps: bool,
    pub script: Script,
}

impl Piece {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
    fn same_format(&self, o: &Piece) -> bool {
        (self.italic, self.bold, self.small_caps, self.script) == (o.italic, o.bold, o.small_caps, o.script)
    }
}

/// The plain text of `pieces`.
pub fn plain(pieces: &[Piece]) -> String {
    pieces.iter().map(|p| p.text.as_str()).collect()
}

/// One entry of the reference list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reference {
    pub key: String,
    /// The label set apart before the entry ("[1]", "1."); empty for styles without one.
    pub label: Vec<Piece>,
    pub body: Vec<Piece>,
}

/// Formatted citations and reference list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Formatted {
    /// One per requested citation (empty for one citing no known work).
    pub citations: Vec<Vec<Piece>>,
    pub references: Vec<Reference>,
    /// The style sets the list with a hanging indent.
    pub hanging: bool,
    /// Keys cited that the bibliography doesn't have.
    pub missing: Vec<String>,
    /// Items left out because they couldn't be read ("key: reason").
    pub skipped: Vec<String>,
}

impl Formatted {
    /// Do the citations print raised (every visible piece superscript)?
    pub fn superscript(&self) -> bool {
        let mut visible = self.citations.iter().flatten().filter(|p| !p.text.trim().is_empty()).peekable();
        visible.peek().is_some() && visible.all(|p| p.script == Script::Super)
    }
}

/// The bundled CSL style for a preset id, alias or bundled style name.
pub fn bundled_name(id: &str) -> Option<&'static str> {
    let id = id.trim().to_ascii_lowercase();
    if let Some(p) = PRESETS.iter().find(|p| p.0 == id) {
        return Some(p.2);
    }
    // Plain "vancouver" is the numeric preset (the bundled NLM file loses its authors in this
    // processor).
    if id == "vancouver" {
        return Some(PRESETS[0].2);
    }
    hayagriva::archive::ArchivedStyle::by_name(&id).and_then(|s| s.names().first().copied())
}

/// The kind of a style, by how it cites a work.
pub fn style_kind(style: &StyleChoice) -> StyleKind {
    if let StyleChoice::Named(id) = style
        && let Some(p) = PRESETS.iter().find(|p| p.0 == id.as_str())
    {
        return p.3;
    }
    let Ok(st) = load_style(style) else { return StyleKind::Other };
    let mut probe = Item::new();
    probe.insert("id".into(), "probe".into());
    probe.insert("type".into(), "book".into());
    probe.insert("title".into(), "T".into());
    probe.insert("author".into(), serde_json::json!([{"family": "Probe", "given": "A"}]));
    probe.insert("issued".into(), serde_json::json!({"date-parts": [[2000]]}));
    let req = Request {
        items: std::slice::from_ref(&probe),
        style,
        locale: "",
        citations: &[vec!["probe".into()]],
        order: &[],
        numbering: Numbering::Appearance,
        list: ListScope::Cited,
    };
    let Ok(r) = format_with(&st, &req) else { return StyleKind::Other };
    let text = r.citations.first().map(|c| plain(c)).unwrap_or_default();
    if r.superscript() {
        StyleKind::Superscript
    } else if text.contains("Probe") {
        StyleKind::AuthorDate
    } else if text.contains('1') {
        StyleKind::Numeric
    } else {
        StyleKind::Other
    }
}

/// A display name for a style choice.
pub fn style_name(style: &StyleChoice) -> String {
    match style {
        StyleChoice::Csl(xml) => check_csl(xml).unwrap_or_else(|_| "Custom CSL style".into()),
        StyleChoice::Named(id) => {
            if let Some(p) = PRESETS.iter().find(|p| p.0 == id.as_str()) {
                return p.1.into();
            }
            if let Some(m) = MORE_STYLES.iter().find(|m| m.0 == id.as_str()) {
                return m.1.into();
            }
            hayagriva::archive::ArchivedStyle::by_name(id).map_or_else(|| id.clone(), |s| s.display_name().to_string())
        }
    }
}

/// Every bundled style: (name, display name).
pub fn bundled_styles() -> Vec<(&'static str, &'static str)> {
    hayagriva::archive::ArchivedStyle::all().iter().filter_map(|s| s.names().first().map(|n| (*n, s.display_name()))).collect()
}

/// Check a CSL style file: its title for an independent style.
pub fn check_csl(xml: &str) -> Result<String, String> {
    match Style::from_xml(xml) {
        Ok(Style::Independent(s)) => Ok(s.info.title.value.clone()),
        Ok(Style::Dependent(d)) => {
            Err(format!("this is a dependent CSL style: it uses the format of {}; load that style instead", d.parent_link.href))
        }
        Err(e) => Err(format!("not a CSL style: {e}")),
    }
}

fn locales() -> &'static [Locale] {
    static L: OnceLock<Vec<Locale>> = OnceLock::new();
    L.get_or_init(hayagriva::archive::locales)
}

/// Is `code` a bundled locale (or the language of one)? Empty means the style's own.
pub fn has_locale(code: &str) -> bool {
    let code = code.trim();
    code.is_empty()
        || locales().iter().any(|l| l.lang.as_ref().is_some_and(|c| c.0.eq_ignore_ascii_case(code) || c.0.split('-').next() == Some(code)))
}

fn load_style(style: &StyleChoice) -> Result<Arc<IndependentStyle>, String> {
    static CACHE: OnceLock<Mutex<HashMap<StyleChoice, Arc<IndependentStyle>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(s) = cache.lock().ok().and_then(|c| c.get(style).cloned()) {
        return Ok(s);
    }
    let parsed = match style {
        StyleChoice::Csl(xml) => match Style::from_xml(xml) {
            Ok(Style::Independent(s)) => s,
            Ok(Style::Dependent(_)) => return Err("a dependent CSL style can't be used on its own: load its parent style".into()),
            Err(e) => return Err(format!("not a CSL style: {e}")),
        },
        StyleChoice::Named(id) => {
            let name = bundled_name(id).ok_or_else(|| format!("unknown citation style `{id}`"))?;
            let archived = hayagriva::archive::ArchivedStyle::by_name(name).ok_or_else(|| format!("unknown citation style `{id}`"))?;
            match archived.get() {
                Style::Independent(s) => s,
                Style::Dependent(_) => return Err(format!("`{id}` is a dependent style")),
            }
        }
    };
    let s = Arc::new(parsed);
    if let Ok(mut c) = cache.lock() {
        // Custom styles come and go: keep a few.
        if c.len() > 32 {
            c.clear();
        }
        c.insert(style.clone(), s.clone());
    }
    Ok(s)
}

/// Format citations and the reference list.
pub fn format(req: &Request<'_>) -> Result<Formatted, String> {
    let style = load_style(req.style)?;
    format_with(&style, req)
}

/// Sort key for alphabetical numbering: first author's (or editor's) family name, year, title.
fn alpha_key(item: &Item) -> (String, i64, String) {
    let author = ["author", "editor"]
        .iter()
        .find_map(|k| item.get(*k).and_then(Value::as_array).and_then(|a| a.first()))
        .and_then(|n| n.get("family").or_else(|| n.get("literal")).and_then(Value::as_str))
        .unwrap_or_default()
        .to_lowercase();
    let year = csl_json::year(item).unwrap_or(i64::MAX);
    let title = item.get("title").and_then(Value::as_str).unwrap_or_default().to_lowercase();
    (author, year, title)
}

/// A work prepared for the processor: its key, the CSL-JSON item, the words whose case it keeps,
/// and the alphabetical sort key.
struct Prepared {
    key: String,
    item: json::Item,
    protect: Vec<String>,
    alpha: (String, i64, String),
}

fn format_with(style: &IndependentStyle, req: &Request<'_>) -> Result<Formatted, String> {
    let mut out = Formatted::default();
    let mut prepared: Vec<Prepared> = Vec::with_capacity(req.items.len());
    for it in req.items {
        let key = it.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        if prepared.iter().any(|p| p.key == key) {
            continue;
        }
        match csl_json::prepare(it) {
            Ok((item, protect)) => prepared.push(Prepared { key, item, protect, alpha: alpha_key(it) }),
            Err(e) => out.skipped.push(format!("{key}: {e}")),
        }
    }
    let index: HashMap<&str, usize> = prepared.iter().enumerate().map(|(i, p)| (p.key.as_str(), i)).collect();
    let mut protect: Vec<String> = prepared.iter().flat_map(|p| p.protect.iter().cloned()).collect();
    protect.sort();
    protect.dedup();
    for k in req.citations.iter().flatten() {
        if !index.contains_key(k.as_str()) && !out.missing.contains(k) {
            out.missing.push(k.clone());
        }
    }
    let mut cited: Vec<usize> = vec![];
    for k in req.citations.iter().flatten() {
        if let Some(&i) = index.get(k.as_str())
            && !cited.contains(&i)
        {
            cited.push(i);
        }
    }
    let mut listed: Vec<usize> = match &req.list {
        ListScope::Cited => vec![],
        ListScope::All => (0..prepared.len()).collect(),
        ListScope::Keys(keys) => keys.iter().filter_map(|k| index.get(k.as_str()).copied()).collect(),
    };
    listed.retain(|i| !cited.contains(i));
    let alphabetical = req.numbering == Numbering::Alphabetical;
    if alphabetical {
        cited.sort_by(|a, b| prepared[*a].alpha.cmp(&prepared[*b].alpha));
        listed.sort_by(|a, b| prepared[*a].alpha.cmp(&prepared[*b].alpha));
    }
    // A fixed order: the given keys, then the cited works (alphabetically when asked).
    let mut seq: Vec<usize> = req.order.iter().filter_map(|k| index.get(k.as_str()).copied()).collect();
    seq.dedup();
    let explicit = !seq.is_empty() || alphabetical;
    if explicit {
        for &i in &cited {
            if !seq.contains(&i) {
                seq.push(i);
            }
        }
    }
    let locale = (!req.locale.trim().is_empty()).then(|| LocaleCode(req.locale.trim().to_string()));
    let locs = locales();
    fn request<'a>(
        items: Vec<CitationItem<'a, json::Item>>,
        style: &'a IndependentStyle,
        locale: &Option<LocaleCode>,
        locs: &'a [Locale],
    ) -> CitationRequest<'a, json::Item> {
        CitationRequest::new(items, style, locale.clone(), locs, None)
    }
    let run = || {
        let mut driver: BibliographyDriver<'_, json::Item> = BibliographyDriver::new();
        let request = |items| request(items, style, &locale, locs);
        let hidden = |i: usize| CitationItem::new(&prepared[i].item, None, None, true, None);
        // Unseen citations fix the numbers first.
        if explicit && !seq.is_empty() {
            driver.citation(request(seq.iter().map(|&i| hidden(i)).collect()));
        }
        for c in req.citations {
            let items: Vec<CitationItem<'_, json::Item>> =
                c.iter().filter_map(|k| index.get(k.as_str())).map(|&i| CitationItem::with_entry(&prepared[i].item)).collect();
            driver.citation(request(items));
        }
        if !listed.is_empty() {
            driver.citation(request(listed.iter().map(|&i| hidden(i)).collect()));
        }
        driver.finish(BibliographyRequest { style, locale: locale.clone(), locale_files: locs })
    };
    let rendered = guarded(run).ok_or("the citation processor failed on this bibliography")?;
    let skip = usize::from(explicit && !seq.is_empty());
    for (c, keys) in rendered.citations.iter().skip(skip).zip(req.citations) {
        let mut pieces = if keys.iter().any(|k| index.contains_key(k.as_str())) { pieces(&c.citation) } else { vec![] };
        restore_case(&mut pieces, &protect);
        out.citations.push(pieces);
    }
    out.citations.resize(req.citations.len(), vec![]);
    if let Some(b) = rendered.bibliography {
        out.hanging = b.hanging_indent;
        let keep: Option<Vec<&str>> = match &req.list {
            ListScope::All => None,
            _ => Some(cited.iter().chain(&listed).map(|&i| prepared[i].key.as_str()).collect()),
        };
        for item in b.items {
            if keep.as_ref().is_some_and(|k| !k.contains(&item.key.as_str())) {
                continue;
            }
            let mut label = item.first_field.map(|f| pieces(&ElemChildren(vec![f]))).unwrap_or_default();
            trim_pieces(&mut label);
            let mut body = pieces(&item.content);
            trim_pieces(&mut body);
            restore_case(&mut body, &protect);
            out.references.push(Reference { key: item.key, label, body });
        }
    }
    Ok(out)
}

/// Run the processor, turning a panic inside it into `None`: a dependency's bug must not cost the
/// user the document. The web build has no unwinding; the input is sanitized beforehand
/// ([`csl_json::prepare`]) for the cases known to panic.
fn guarded<T>(f: impl FnOnce() -> T) -> Option<T> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        Some(f())
    }
}

/// Flatten formatted elements into pieces, merging neighbours of the same format.
fn pieces(children: &ElemChildren) -> Vec<Piece> {
    use hayagriva::citationberg::{FontStyle, FontVariant, FontWeight, VerticalAlign};
    fn walk(children: &ElemChildren, out: &mut Vec<Piece>) {
        for c in &children.0 {
            let (text, f) = match c {
                ElemChild::Text(t) => (t.text.as_str(), Some(t.formatting)),
                ElemChild::Link { text, .. } => (text.text.as_str(), Some(text.formatting)),
                ElemChild::Markup(m) => (m.as_str(), None),
                ElemChild::Elem(e) => {
                    walk(&e.children, out);
                    continue;
                }
                ElemChild::Transparent { .. } => continue,
            };
            if text.is_empty() {
                continue;
            }
            let p = Piece {
                text: text.to_string(),
                italic: f.is_some_and(|f| f.font_style == FontStyle::Italic),
                bold: f.is_some_and(|f| f.font_weight == FontWeight::Bold),
                small_caps: f.is_some_and(|f| f.font_variant == FontVariant::SmallCaps),
                script: match f.map(|f| f.vertical_align) {
                    Some(VerticalAlign::Sup) => Script::Super,
                    Some(VerticalAlign::Sub) => Script::Sub,
                    _ => Script::Normal,
                },
            };
            match out.last_mut() {
                Some(l) if l.same_format(&p) => l.text.push_str(&p.text),
                _ => out.push(p),
            }
        }
    }
    let mut out = vec![];
    walk(children, &mut out);
    // Double spaces and stray ". ." some styles leave where an empty part was.
    for p in &mut out {
        while p.text.contains("  ") {
            p.text = p.text.replace("  ", " ");
        }
    }
    out
}

/// Trim the white space around a piece list.
fn trim_pieces(p: &mut Vec<Piece>) {
    p.retain(|x| !x.text.is_empty());
    if let Some(f) = p.first_mut() {
        f.text = f.text.trim_start().to_string();
    }
    if let Some(l) = p.last_mut() {
        l.text = l.text.trim_end().to_string();
    }
    p.retain(|x| !x.text.is_empty());
}

/// Put back the case of the words the source protects (mixed case like "NeurIPS" or "mRNA", or
/// marked `nocase`): CSL title and sentence case keep them, which the processor doesn't.
fn restore_case(pieces: &mut [Piece], protect: &[String]) {
    if protect.is_empty() {
        return;
    }
    let lower: HashMap<String, &str> = protect.iter().map(|w| (w.to_lowercase(), w.as_str())).collect();
    for p in pieces {
        let mut out = String::with_capacity(p.text.len());
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if !word.is_empty() {
                out.push_str(lower.get(&word.to_lowercase()).copied().unwrap_or(word.as_str()));
                word.clear();
            }
        };
        for c in p.text.chars() {
            if c.is_alphanumeric() {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        p.text = out;
    }
}

/// Search items by key, author, year and title words (every word must match, ignoring case):
/// their indices, those whose key starts with a word first.
pub fn search(items: &[Item], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut hits: Vec<(u8, usize)> = vec![];
    for (i, it) in items.iter().enumerate() {
        let hay = csl_json::search_text(it).to_lowercase();
        if words.iter().all(|w| hay.contains(w.as_str())) {
            let key = it.get("id").and_then(Value::as_str).unwrap_or_default().to_lowercase();
            hits.push((u8::from(!words.iter().any(|w| key.starts_with(w.as_str()))), i));
        }
    }
    hits.sort();
    hits.into_iter().map(|h| h.1).collect()
}

/// Parse a bibliography in either format: CSL-JSON (an array or one object) or BibTeX →
/// (items, warnings).
pub fn parse_any(src: &str) -> Result<(Vec<Item>, Vec<String>), String> {
    let t = src.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('[') || t.starts_with('{') { csl_json::parse(t) } else { bibtex::parse(t) }
}

#[cfg(test)]
mod tests;
