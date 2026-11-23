//! Spell checking (Edit → Spelling): the words of text objects and the text parts of equations
//! (`\text{…}` and the like) checked against a Hunspell dictionary ([`splinx_spell`]), with
//! suggestions ranked by edit distance; Change, Change All, Ignore All, and the user's own words
//! (the custom dictionary, kept in the preferences).
//!
//! English (USA) is bundled. More dictionaries are `.aff` + `.dic` pairs: in the user dictionary
//! folder (`Dictionaries` next to the preferences, rescanned by `spell.languages`) or loaded from
//! anywhere with `spell.loadDictionary`.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::{Document, NodeId, NodeKind};
use splinx_spell::{BUNDLED, Issue, Options, Speller};
use splinx_text::edit;

use super::fileio::read_file;
use super::typecmd::refresh_bounds;
use super::*;

/// Most issues `spell.check` reports (a document full of foreign text stays quick).
const MAX_ISSUES: usize = 2000;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "spell.check",
            "Check Spelling",
            [],
            None,
            "{text?: a string to check instead of the document (issues without id), latex?: true (with text: check it as LaTeX, only its \\text{…} parts), ids?, scope?: \"selection\"|\"document\" (default: the selected text objects and equations, else the document), language?: code (default: the spellingLanguage preference), suggestions?: count per word (5; 0: none), equations?: true (check the text parts of equations: \\text{…}, \\textrm{…}, \\mbox{…}…), ignoreUppercase?: true, ignoreMixedCase?: true, repeated?: true (report a word written twice)} → {language, checked: objects, issues: [{id, source: \"text\"|\"equation\", kind: \"misspelled\"|\"repeated\", word, start, end (byte range in the object's plain text, or in the equation's LaTeX), context, suggestions: [{word, distance}]}]}. Words of the custom dictionary and words ignored this session pass; a repeated word's range covers the space before it, so changing it to \"\" removes it",
            always,
            check
        ),
        cmd!(
            query "spell.suggest",
            "Spelling Suggestions",
            [],
            None,
            "{word, language?, limit?: 8} → {word, correct: bool, suggestions: [{word, distance}]} replacements closest first (Damerau–Levenshtein distance; the custom dictionary's words join within distance 2)",
            always,
            suggest
        ),
        cmd!(
            "spell.change",
            "Change",
            [],
            None,
            "{id, start, end, to, word?: the text expected there (an error when it differs)} replace one word of a text object (bytes start..end of its plain text) or of an equation's LaTeX (typeset again) → {id, text}",
            has_doc,
            change
        ),
        cmd!(
            "spell.changeAll",
            "Change All",
            [],
            None,
            "{word, to, ids?, scope?: \"selection\"|\"document\" (as spell.check), equations?: true} replace every occurrence of the whole word (case-sensitive) in text objects and the text parts of equations, as one undo step → {count, ids}",
            has_doc,
            change_all
        ),
        cmd!(
            query "spell.ignore",
            "Ignore All",
            [],
            None,
            "{word?, remove?: bool, clear?: bool} accept a word for the rest of the session without adding it to the custom dictionary (remove: take it back; clear: forget them all) → {ignored: [words]}",
            always,
            ignore
        ),
        cmd!(
            "spell.dictionary",
            "Edit Custom Dictionary",
            [],
            None,
            "{add?: word or [words], remove?: word or [words], clear?: bool} the user's own words, accepted by spell checking in every document (kept in the preferences as customWords; matching is exact, and a lower-case word also accepts its capitalised form) → {words}",
            always,
            dictionary
        ),
        cmd!(
            query "spell.languages",
            "Spelling Dictionaries",
            [],
            None,
            "{} → {language: the current one, languages: [{code, name, source: \"bundled\"|\"user\"|\"loaded\", path?}], userFolder} the dictionaries spell checking can use (the user dictionary folder is rescanned: every <code>.aff with its <code>.dic)",
            always,
            languages
        ),
        cmd!(
            "spell.setLanguage",
            "Spelling Language",
            [],
            None,
            "{language: code (spell.languages)} the dictionary spell checking uses, kept as the spellingLanguage preference → {language, name}",
            always,
            set_language
        ),
        cmd!(
            query "spell.loadDictionary",
            "Load Dictionary…",
            [],
            None,
            "{aff: path | affData: the .aff text, dic?: path (default: the .aff's name with .dic) | dicData: the .dic text, code?: (default: the file name, en_GB; required with affData), name?, use?: true (make it the spelling language)} read a Hunspell dictionary (UTF-8, ISO8859-1 or ISO8859-15) for this session; copy the two files into the user dictionary folder to keep it → {code, name, words?: true}",
            always,
            load_dictionary
        ),
        cmd!(
            "spell.auto",
            "Auto Spell Check",
            ["Edit", "Spelling"],
            None,
            "{on?: bool} underline misspelled words while text is edited (the autoSpellCheck preference); toggles when omitted → {on}",
            always,
            auto
        ),
    ]
}

/// A dictionary read from files: (code, name, source, path, dictionary).
type Loaded = (String, String, &'static str, Option<String>, Arc<Speller>);

/// Byte-range replacements in one object: (object, [(start, end, replacement)]).
type Edits = (NodeId, Vec<(usize, usize, String)>);

/// Spell checking's session state: words ignored this session and dictionaries read from files.
#[derive(Default, Debug)]
pub struct SpellState {
    ignored: HashSet<String>,
    /// Auto Spell Check's last answer: (language, custom words, ignored count, text) → ranges, so
    /// the Type tool's overlay doesn't check the same text every frame.
    auto: std::sync::Mutex<Option<AutoKey>>,
    /// (code, name, source, path, dictionary)
    loaded: Vec<Loaded>,
    user_dir: Option<String>,
}

impl SpellState {
    /// The user dictionary folder (`<code>.aff` + `<code>.dic` pairs).
    pub fn set_user_dir(&mut self, dir: Option<String>) {
        self.user_dir = dir;
    }

    pub fn user_dir(&self) -> Option<&str> {
        self.user_dir.as_deref()
    }

    /// The words ignored this session.
    pub fn ignored(&self) -> &HashSet<String> {
        &self.ignored
    }

    /// The `.aff` files of the user folder with their codes: (code, aff path).
    fn user_files(&self) -> Vec<(String, String)> {
        let Some(dir) = &self.user_dir else { return vec![] };
        let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
        let mut v: Vec<(String, String)> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let is_aff = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("aff"));
                if !is_aff || !p.with_extension("dic").is_file() {
                    return None;
                }
                Some((p.file_stem()?.to_string_lossy().to_string(), p.to_string_lossy().to_string()))
            })
            .collect();
        v.sort();
        v
    }
}

#[derive(Debug)]
struct AutoKey {
    language: String,
    words: Vec<String>,
    ignored: usize,
    text: String,
    ranges: Vec<std::ops::Range<usize>>,
}

/// Auto Spell Check for the Type tool ([`splinx_tools::MisspelledWords`]): the session's
/// dictionary (bundled or already read) with the user's words.
pub(crate) struct AutoCheck<'a> {
    pub state: &'a SpellState,
    pub words: &'a [String],
    pub language: &'a str,
}

impl splinx_tools::MisspelledWords for AutoCheck<'_> {
    fn misspelled(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        let mut cache = self.state.auto.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = cache.as_ref()
            && k.text == text
            && k.language == self.language
            && k.words == self.words
            && k.ignored == self.state.ignored.len()
        {
            return k.ranges.clone();
        }
        let sp = splinx_spell::bundled(self.language)
            .or_else(|| self.state.loaded.iter().find(|e| e.0 == self.language).map(|e| e.4.clone()))
            .or_else(|| splinx_spell::bundled("en_US"));
        let Some(sp) = sp else { return vec![] };
        let known = |w: &str| known_in(&self.state.ignored, self.words, w);
        let ranges: Vec<_> = splinx_spell::check(&sp, text, Options::default(), &known).into_iter().map(|i| i.range).collect();
        *cache = Some(AutoKey {
            language: self.language.to_string(),
            words: self.words.to_vec(),
            ignored: self.state.ignored.len(),
            text: text.to_string(),
            ranges: ranges.clone(),
        });
        ranges
    }
}

/// A language's display name from its code (`en_GB` → "English (UK)"), else the code.
fn language_name(code: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("en_US", "English (USA)"),
        ("en_GB", "English (UK)"),
        ("en_CA", "English (Canada)"),
        ("en_AU", "English (Australia)"),
        ("de_DE", "German (Germany)"),
        ("de_AT", "German (Austria)"),
        ("de_CH", "German (Switzerland)"),
        ("fr_FR", "French"),
        ("es_ES", "Spanish"),
        ("it_IT", "Italian"),
        ("nl_NL", "Dutch"),
        ("pt_PT", "Portuguese (Portugal)"),
        ("pt_BR", "Portuguese (Brazil)"),
        ("sv_SE", "Swedish"),
        ("da_DK", "Danish"),
        ("nb_NO", "Norwegian (Bokmål)"),
        ("pl_PL", "Polish"),
    ];
    NAMES.iter().find(|(c, _)| *c == code).map_or_else(|| code.to_string(), |(_, n)| n.to_string())
}

/// The dictionary for `code` (bundled, loaded, or read from the user folder now).
pub fn speller(s: &mut Session, code: &str) -> Result<Arc<Speller>> {
    const C: &str = "spell";
    if let Some(sp) = splinx_spell::bundled(code) {
        return Ok(sp);
    }
    if let Some(e) = s.spell.loaded.iter().find(|e| e.0 == code) {
        return Ok(e.4.clone());
    }
    let Some((_, aff)) = s.spell.user_files().into_iter().find(|(c, _)| c == code) else {
        return Err(bad(C, format!("no dictionary `{code}` (spell.languages lists them)")));
    };
    let sp = read_dictionary(&aff, None, code, &language_name(code), C)?;
    s.spell.loaded.push((code.to_string(), sp.name.clone(), "user", Some(aff), sp.clone()));
    Ok(sp)
}

fn read_dictionary(aff: &str, dic: Option<&str>, code: &str, name: &str, cmd: &str) -> Result<Arc<Speller>> {
    let dic_path = dic.map(str::to_string).unwrap_or_else(|| std::path::Path::new(aff).with_extension("dic").to_string_lossy().to_string());
    let (a, d) = (read_file(aff)?, read_file(&dic_path)?);
    Speller::from_bytes(code, name, &a, &d).map(Arc::new).map_err(|e| bad(cmd, e))
}

/// The dictionary `p` names (`language`), else the preference's (falling back to English (USA)).
fn speller_for(s: &mut Session, p: &Value) -> Result<Arc<Speller>> {
    match str_param(p, "language") {
        Some(code) => speller(s, code),
        None => {
            let code = s.prefs.spelling_language.clone();
            speller(s, &code).or_else(|_| splinx_spell::bundled("en_US").ok_or_else(|| bad("spell", "the bundled dictionary can't be read")))
        }
    }
}

/// Whether the user's words accept `w`: the custom dictionary (a lower-case entry also accepts
/// the word capitalised) and the words ignored this session.
pub fn known_word(s: &Session, w: &str) -> bool {
    known_in(&s.spell.ignored, &s.prefs.custom_words, w)
}

fn known_in(ignored: &HashSet<String>, words: &[String], w: &str) -> bool {
    let lower = w.to_lowercase();
    ignored.contains(w) || words.iter().any(|c| c == w || (*c == lower && c.chars().all(|ch| !ch.is_uppercase())))
}

pub fn options(p: &Value) -> Options {
    Options {
        ignore_uppercase: bool_or(p, "ignoreUppercase", true),
        ignore_mixed_case: bool_or(p, "ignoreMixedCase", true),
        repeated: bool_or(p, "repeated", true),
    }
}

/// What spell checking reads in an object.
enum Source {
    Text(String),
    Equation(String),
}

fn source_of(d: &Document, id: NodeId) -> Option<Source> {
    let n = d.node(id)?;
    match &n.kind {
        NodeKind::Text(t) => {
            // Fields (citation labels, footnote marks) are blanked: the engine writes them.
            let mut text = String::new();
            for r in &t.runs {
                if r.field.is_some() {
                    text.extend(std::iter::repeat_n(' ', r.text.len()));
                } else {
                    text.push_str(&r.text);
                }
            }
            Some(Source::Text(text))
        }
        NodeKind::Path { .. } => n.equation.as_ref().map(|e| Source::Equation(e.latex.clone())),
        _ => None,
    }
}

/// The objects to check: `ids`, the selection (with `scope: selection`, or by default when it holds
/// text or equations), else every visible, unlocked one, in paint order.
fn scope_ids(s: &Session, p: &Value, equations: bool) -> Result<Vec<NodeId>> {
    let st = s.doc()?;
    let d = &st.doc;
    let wanted =
        |n: &splinx_doc::Node| matches!(n.kind, NodeKind::Text(_)) || (equations && n.equation.is_some() && matches!(n.kind, NodeKind::Path { .. }));
    let from = |ids: &[NodeId]| {
        let mut out = vec![];
        for id in ids {
            if let Some(n) = d.node(*id) {
                n.walk(&mut |c| {
                    if wanted(c) && !out.contains(&c.id) {
                        out.push(c.id);
                    }
                });
            }
        }
        out
    };
    if let Some(ids) = ids_param(p, "ids") {
        return Ok(from(&ids));
    }
    let scope = str_param(p, "scope");
    if scope != Some("document") {
        let sel = from(&st.selection.objects);
        if !sel.is_empty() || scope == Some("selection") {
            return Ok(sel);
        }
    }
    let mut out = vec![];
    for l in d.layers.iter().filter(|l| l.visible && !l.locked) {
        l.walk(&mut |n| {
            if n.visible && !n.locked && wanted(n) {
                out.push(n.id);
            }
        });
    }
    Ok(out)
}

/// A short excerpt of `text` around `a..b` (for the dialog and agents).
fn context(text: &str, a: usize, b: usize) -> String {
    let start = text.get(..a).and_then(|t| t.char_indices().rev().nth(24)).map_or(0, |(i, _)| i);
    let end = text.get(b..).and_then(|t| t.char_indices().nth(24)).map_or(text.len(), |(i, _)| b + i);
    text.get(start..end).unwrap_or("").replace(['\n', '\r', '\u{2029}', '\u{2028}'], " ")
}

/// The issues of one object, with `known` the user's words.
fn issues_of(sp: &Speller, src: &Source, opts: Options, known: &dyn Fn(&str) -> bool) -> Vec<Issue> {
    match src {
        Source::Text(t) => splinx_spell::check(sp, t, opts, known),
        Source::Equation(l) => splinx_spell::check_latex(sp, l, opts, known),
    }
}

fn check(s: &mut Session, p: &Value) -> Result<Value> {
    let sp = speller_for(s, p)?;
    if let Some(text) = str_param(p, "text") {
        return check_string(s, &sp, text, p);
    }
    // Enabled without a document (for `text`), so say what to pass instead of `NoDocument`.
    if s.active().is_none() {
        return Err(bad("spell.check", "no document open: pass `text` to check a string"));
    }
    let equations = bool_or(p, "equations", true);
    let ids = scope_ids(s, p, equations)?;
    let n_sugg = p.get("suggestions").and_then(Value::as_u64).unwrap_or(5).min(20) as usize;
    let opts = options(p);
    let custom: Vec<&str> = s.prefs.custom_words.iter().map(String::as_str).collect();
    let known = |w: &str| known_word(s, w);
    let d = &s.doc()?.doc;
    let mut out = vec![];
    let mut cache: std::collections::HashMap<String, Value> = Default::default();
    for id in &ids {
        let Some(src) = source_of(d, *id) else { continue };
        let (text, kind) = match &src {
            Source::Text(t) => (t, "text"),
            Source::Equation(l) => (l, "equation"),
        };
        for is in issues_of(&sp, &src, opts, &known) {
            if out.len() >= MAX_ISSUES {
                break;
            }
            let sugg = match is.kind {
                splinx_spell::IssueKind::Repeated => json!([{"word": "", "distance": is.word.chars().count() + 1}]),
                _ if n_sugg == 0 => json!([]),
                _ => cache
                    .entry(is.word.clone())
                    .or_insert_with(|| {
                        json!(
                            sp.suggest(&is.word, &custom, n_sugg)
                                .into_iter()
                                .map(|s| json!({"word": s.word, "distance": s.distance}))
                                .collect::<Vec<_>>()
                        )
                    })
                    .clone(),
            };
            out.push(json!({
                "id": id.0, "source": kind, "kind": is.kind.as_str(), "word": is.word,
                "start": is.range.start, "end": is.range.end, "context": context(text, is.range.start, is.range.end),
                "suggestions": sugg,
            }));
        }
    }
    Ok(json!({"language": sp.code, "checked": ids.len(), "issues": out}))
}

/// `spell.check {text}`: a string rather than the document.
fn check_string(s: &Session, sp: &Speller, text: &str, p: &Value) -> Result<Value> {
    let n_sugg = p.get("suggestions").and_then(Value::as_u64).unwrap_or(5).min(20) as usize;
    let custom: Vec<&str> = s.prefs.custom_words.iter().map(String::as_str).collect();
    let src = if bool_or(p, "latex", false) { Source::Equation(text.to_string()) } else { Source::Text(text.to_string()) };
    let issues: Vec<Value> = issues_of(sp, &src, options(p), &|w| known_word(s, w))
        .into_iter()
        .take(MAX_ISSUES)
        .map(|is| {
            let sugg: Vec<Value> = match is.kind {
                splinx_spell::IssueKind::Repeated => vec![json!({"word": "", "distance": is.word.chars().count() + 1})],
                _ => sp.suggest(&is.word, &custom, n_sugg).into_iter().map(|s| json!({"word": s.word, "distance": s.distance})).collect(),
            };
            json!({"kind": is.kind.as_str(), "word": is.word, "start": is.range.start, "end": is.range.end,
                   "context": context(text, is.range.start, is.range.end), "suggestions": sugg})
        })
        .collect();
    Ok(json!({"language": sp.code, "checked": 1, "issues": issues}))
}

fn suggest(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "spell.suggest";
    let word = str_param(p, "word").filter(|w| !w.trim().is_empty()).ok_or_else(|| bad(C, "missing `word`"))?.trim().to_string();
    let sp = speller_for(s, p)?;
    let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(8).min(50) as usize;
    let custom: Vec<&str> = s.prefs.custom_words.iter().map(String::as_str).collect();
    let correct = sp.check(&word) || known_word(s, &word);
    let sugg: Vec<Value> = sp.suggest(&word, &custom, limit).into_iter().map(|s| json!({"word": s.word, "distance": s.distance})).collect();
    Ok(json!({"word": word, "correct": correct, "suggestions": sugg}))
}

/// Replace bytes `a..b` of an object's text (or its equation's LaTeX) with `to`, checking that
/// the text there is `expect`. Equations typeset again through `equation.edit`.
fn replace_in(s: &mut Session, id: NodeId, edits: &[(usize, usize, String)], cmd: &str) -> Result<String> {
    let src = source_of(&s.doc()?.doc, id).ok_or_else(|| bad(cmd, format!("object {} is neither text nor an equation", id.0)))?;
    // Back to front, so the earlier ranges stay put.
    let mut edits = edits.to_vec();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    match src {
        Source::Text(_) => s.edit("Spelling", |d, _| {
            let Some(NodeKind::Text(t)) = d.node_mut(id).map(|n| &mut n.kind) else { return Err(EngineError::NoNode(id)) };
            for (a, b, to) in &edits {
                edit::replace_range(&mut t.runs, *a, *b, to);
            }
            refresh_bounds(t);
            Ok(t.plain_text())
        }),
        Source::Equation(mut latex) => {
            for (a, b, to) in &edits {
                if latex.get(*a..*b).is_none() {
                    return Err(bad(cmd, "the range isn't in the equation's source"));
                }
                latex.replace_range(*a..*b, to);
            }
            let run = find_command("equation.edit").map(|c| c.run).ok_or_else(|| bad(cmd, "equations unavailable"))?;
            run(s, &json!({"id": id.0, "latex": latex}))?;
            Ok(latex)
        }
    }
}

fn change(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "spell.change";
    let id = id_param(p, "id").ok_or_else(|| bad(C, "missing `id`"))?;
    let to = str_param(p, "to").ok_or_else(|| bad(C, "missing `to` (the replacement; \"\" removes the word)"))?.to_string();
    let (a, b) = (p.get("start").and_then(Value::as_u64), p.get("end").and_then(Value::as_u64));
    let (Some(a), Some(b)) = (a, b) else { return Err(bad(C, "missing `start` and `end` (a byte range, as spell.check reports)")) };
    let (a, b) = (a as usize, b as usize);
    let text = match source_of(&s.doc()?.doc, id) {
        Some(Source::Text(t) | Source::Equation(t)) => t,
        None => return Err(bad(C, format!("object {} is neither text nor an equation", id.0))),
    };
    let here = text.get(a..b).ok_or_else(|| bad(C, "the range isn't in the text (or splits a character)"))?;
    if let Some(w) = str_param(p, "word")
        && here != w
    {
        return Err(bad(C, format!("the text there is \"{here}\", not \"{w}\" (check again)")));
    }
    let text = replace_in(s, id, &[(a, b, to)], C)?;
    Ok(json!({"id": id.0, "text": text}))
}

fn change_all(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "spell.changeAll";
    let word = str_param(p, "word").filter(|w| !w.is_empty()).ok_or_else(|| bad(C, "missing `word`"))?.to_string();
    let to = str_param(p, "to").ok_or_else(|| bad(C, "missing `to`"))?.to_string();
    let ids = scope_ids(s, p, bool_or(p, "equations", true))?;
    let mut plan: Vec<Edits> = vec![];
    for id in ids {
        let Some(src) = source_of(&s.doc()?.doc, id) else { continue };
        let words = match &src {
            Source::Text(t) => splinx_spell::words(t),
            Source::Equation(l) => splinx_spell::latex_words(l),
        };
        let edits: Vec<_> = words.into_iter().filter(|w| w.text == word).map(|w| (w.range.start, w.range.end, to.clone())).collect();
        if !edits.is_empty() {
            plan.push((id, edits));
        }
    }
    let count: usize = plan.iter().map(|(_, e)| e.len()).sum();
    if count == 0 {
        return Ok(json!({"count": 0, "ids": []}));
    }
    let opened = s.begin_transaction("Change All");
    let r = plan.iter().try_for_each(|(id, edits)| replace_in(s, *id, edits, C).map(|_| ()));
    if opened {
        s.end_transaction();
    }
    r?;
    Ok(json!({"count": count, "ids": plan.iter().map(|(id, _)| id.0).collect::<Vec<_>>()}))
}

fn words_param(p: &Value, key: &str) -> Vec<String> {
    match p.get(key) {
        Some(Value::String(w)) => vec![w.trim().to_string()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(|w| w.trim().to_string()).collect(),
        _ => vec![],
    }
    .into_iter()
    .filter(|w| !w.is_empty() && w.chars().count() <= 64 && !w.chars().any(char::is_whitespace))
    .collect()
}

fn ignore(s: &mut Session, p: &Value) -> Result<Value> {
    if bool_or(p, "clear", false) {
        s.spell.ignored.clear();
    }
    for w in words_param(p, "word") {
        if bool_or(p, "remove", false) {
            s.spell.ignored.remove(&w);
        } else {
            s.spell.ignored.insert(w);
        }
    }
    let mut v: Vec<&String> = s.spell.ignored.iter().collect();
    v.sort();
    Ok(json!({"ignored": v}))
}

fn dictionary(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "spell.dictionary";
    let (add, remove) = (words_param(p, "add"), words_param(p, "remove"));
    for key in ["add", "remove"] {
        if p.get(key).is_some_and(|v| !v.is_null()) && words_param(p, key).is_empty() {
            return Err(bad(C, format!("`{key}` takes a word or a list of words (no spaces)")));
        }
    }
    let mut prefs = s.prefs.clone();
    if bool_or(p, "clear", false) {
        prefs.custom_words.clear();
    }
    prefs.custom_words.retain(|w| !remove.contains(w));
    for w in add {
        if !prefs.custom_words.contains(&w) {
            prefs.custom_words.push(w);
        }
    }
    prefs.custom_words.sort_by_key(|w| w.to_lowercase());
    if prefs != s.prefs {
        s.apply_prefs(prefs);
    }
    Ok(json!({"words": s.prefs.custom_words}))
}

fn languages(s: &mut Session, _: &Value) -> Result<Value> {
    let mut v: Vec<Value> = BUNDLED.iter().map(|(c, n)| json!({"code": c, "name": n, "source": "bundled"})).collect();
    for (code, aff) in s.spell.user_files() {
        if !v.iter().any(|e| e["code"] == code) {
            v.push(json!({"code": code, "name": language_name(&code), "source": "user", "path": aff}));
        }
    }
    for (code, name, source, path, _) in &s.spell.loaded {
        if !v.iter().any(|e| e["code"] == *code) {
            v.push(json!({"code": code, "name": name, "source": source, "path": path}));
        }
    }
    Ok(json!({"language": s.prefs.spelling_language, "languages": v, "userFolder": s.spell.user_dir}))
}

fn set_language(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "spell.setLanguage";
    let code = str_param(p, "language").ok_or_else(|| bad(C, "missing `language`"))?.to_string();
    let sp = speller(s, &code)?;
    if s.prefs.spelling_language != code {
        let mut prefs = s.prefs.clone();
        prefs.spelling_language = code.clone();
        s.apply_prefs(prefs);
    }
    Ok(json!({"language": code, "name": sp.name}))
}

fn load_dictionary(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "spell.loadDictionary";
    let (sp, code, name, path) = if let Some(aff_text) = str_param(p, "affData") {
        let dic_text = str_param(p, "dicData").ok_or_else(|| bad(C, "give `dicData` with `affData`"))?;
        let code = str_param(p, "code").ok_or_else(|| bad(C, "give a `code` with `affData`"))?.to_string();
        let name = str_param(p, "name").map_or_else(|| language_name(&code), str::to_string);
        let sp = Speller::new(&code, &name, aff_text, dic_text).map(Arc::new).map_err(|e| bad(C, e))?;
        (sp, code, name, None)
    } else {
        let aff = str_param(p, "aff").ok_or_else(|| bad(C, "missing `aff` (the .aff file's path) or `affData`"))?.to_string();
        let stem = std::path::Path::new(&aff).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "custom".into());
        let code = str_param(p, "code").map_or(stem, str::to_string);
        let name = str_param(p, "name").map_or_else(|| language_name(&code), str::to_string);
        (read_dictionary(&aff, str_param(p, "dic"), &code, &name, C)?, code, name, Some(aff))
    };
    s.spell.loaded.retain(|e| e.0 != code);
    s.spell.loaded.push((code.clone(), name.clone(), "loaded", path, sp));
    if bool_or(p, "use", true) {
        set_language(s, &json!({"language": code}))?;
    }
    Ok(json!({"code": code, "name": name}))
}

fn auto(s: &mut Session, p: &Value) -> Result<Value> {
    let on = p.get("on").and_then(Value::as_bool).unwrap_or(!s.prefs.auto_spell_check);
    if on != s.prefs.auto_spell_check {
        let mut prefs = s.prefs.clone();
        prefs.auto_spell_check = on;
        s.apply_prefs(prefs);
    }
    Ok(json!({"on": on}))
}

#[cfg(test)]
#[path = "tests_spell.rs"]
mod tests;
