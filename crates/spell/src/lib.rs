//! Spell checking: Hunspell dictionaries (English (USA) bundled, more read from `.aff`/`.dic`
//! files), splitting text into the words to check, the text parts of LaTeX source, and
//! suggestions ranked by their edit distance to the misspelled word.
//!
//! The checking and the candidate generation are [`spellbook`]'s (a pure-Rust reading of the
//! Hunspell format: affix rules, compounds, case handling). This crate decides which words are
//! checked ([`words`], [`latex_words`]), finds repeated words, and orders the candidates by the
//! Damerau–Levenshtein distance ([`edit_distance`]).

use std::ops::Range;
use std::sync::{Arc, OnceLock};

/// The dictionaries compiled in: (code, name).
pub const BUNDLED: &[(&str, &str)] = &[("en_US", "English (USA)")];

const EN_US_AFF: &str = include_str!("../../../assets/dictionaries/en_US.aff");
const EN_US_DIC: &str = include_str!("../../../assets/dictionaries/en_US.dic");

/// Longest word checked or suggested for (longer runs of letters are left alone).
const MAX_WORD: usize = 64;

/// One language's dictionary.
pub struct Speller {
    pub code: String,
    pub name: String,
    dict: spellbook::Dictionary,
}

impl std::fmt::Debug for Speller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speller").field("code", &self.code).field("name", &self.name).finish()
    }
}

/// A suggested replacement and its edit distance to the word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub word: String,
    pub distance: usize,
}

impl Speller {
    /// A dictionary from the text of its Hunspell `.aff` and `.dic` files.
    pub fn new(code: &str, name: &str, aff: &str, dic: &str) -> Result<Self, String> {
        let dict = spellbook::Dictionary::new(aff, dic).map_err(|e| format!("the dictionary can't be read: {e}"))?;
        Ok(Self { code: code.to_string(), name: name.to_string(), dict })
    }

    /// A dictionary from the bytes of its files, decoded with the encoding the `.aff` file names
    /// (`SET UTF-8`, `SET ISO8859-1` or `SET ISO8859-15`).
    pub fn from_bytes(code: &str, name: &str, aff: &[u8], dic: &[u8]) -> Result<Self, String> {
        let enc = encoding(aff);
        let (aff, dic) = (decode(aff, &enc)?, decode(dic, &enc)?);
        // The text is UTF-8 now: say so to the reader.
        let aff: String = aff
            .lines()
            .map(|l| if l.trim_start().starts_with("SET ") { "SET UTF-8" } else { l })
            .collect::<Vec<_>>()
            .join("\n");
        Self::new(code, name, &aff, &dic)
    }

    /// Whether the dictionary knows `word` (with its affix forms and capitalisations).
    pub fn check(&self, word: &str) -> bool {
        self.dict.check(&normalize(word))
    }

    /// Up to `limit` replacements for `word`, closest first: the dictionary's candidates and those
    /// of `extra` (the user's words) within edit distance 2, ordered by [`edit_distance`]; ties go
    /// to the words keeping the first letter, then to those with the same letters, then to those
    /// of the same length, then keep the dictionary's order.
    pub fn suggest(&self, word: &str, extra: &[&str], limit: usize) -> Vec<Suggestion> {
        let word = normalize(word);
        if word.chars().count() > MAX_WORD || limit == 0 {
            return vec![];
        }
        let mut found = Vec::new();
        self.dict.suggest(&word, &mut found);
        let mut out: Vec<Suggestion> = Vec::with_capacity(found.len() + 2);
        for w in found.into_iter().chain(extra.iter().map(|s| s.to_string())) {
            let distance = edit_distance(&word, &w);
            if distance == 0 && w == word || out.iter().any(|s| s.word == w) {
                continue;
            }
            out.push(Suggestion { word: w, distance });
        }
        // Words of the user's own list only when close.
        let n_dict = out.len().saturating_sub(extra.len());
        let mut i = 0;
        out.retain(|s| {
            i += 1;
            i <= n_dict || s.distance <= 2
        });
        // Closest first; among equally close ones, those keeping the word's first letter (it is
        // rarely the one mistyped), then those with the same letters (two swapped: the commonest
        // slip), then those of its length (a wrong letter is likelier than a lost or doubled one),
        // then the dictionary's order.
        let first = word.chars().next().map(|c| c.to_lowercase().collect::<String>());
        let len = word.chars().count();
        let letters = |w: &str| {
            let mut v: Vec<char> = w.chars().flat_map(char::to_lowercase).collect();
            v.sort_unstable();
            v
        };
        let own = letters(&word);
        out.sort_by_cached_key(|s| {
            let keeps_first = s.word.chars().next().map(|c| c.to_lowercase().collect::<String>()) == first;
            (s.distance, !keeps_first, letters(&s.word) != own, s.word.chars().count().abs_diff(len))
        });
        out.truncate(limit);
        out
    }
}

/// The bundled dictionary `code` (parsed once per process on first use).
pub fn bundled(code: &str) -> Option<Arc<Speller>> {
    static EN_US: OnceLock<Option<Arc<Speller>>> = OnceLock::new();
    match code {
        "en_US" => EN_US.get_or_init(|| Speller::new("en_US", "English (USA)", EN_US_AFF, EN_US_DIC).ok().map(Arc::new)).clone(),
        _ => None,
    }
}

fn encoding(aff: &[u8]) -> String {
    let head = String::from_utf8_lossy(&aff[..aff.len().min(4096)]).to_string();
    head.lines()
        .find_map(|l| l.trim_start().strip_prefix("SET ").map(|e| e.trim().to_ascii_uppercase()))
        .unwrap_or_else(|| "UTF-8".into())
}

fn decode(b: &[u8], enc: &str) -> Result<String, String> {
    let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
    match enc.replace('-', "").as_str() {
        "UTF8" => Ok(String::from_utf8_lossy(b).into_owned()),
        "ISO88591" => Ok(b.iter().map(|&c| char::from(c)).collect()),
        "ISO885915" => Ok(b
            .iter()
            .map(|&c| match c {
                0xA4 => '€',
                0xA6 => 'Š',
                0xA8 => 'š',
                0xB4 => 'Ž',
                0xB8 => 'ž',
                0xBC => 'Œ',
                0xBD => 'œ',
                0xBE => 'Ÿ',
                c => char::from(c),
            })
            .collect()),
        _ => Err(format!("dictionaries in {enc} aren't supported: convert the .aff and .dic files to UTF-8 (and write SET UTF-8)")),
    }
}

/// Typographic apostrophes as straight ones (the form dictionaries list).
fn normalize(word: &str) -> String {
    word.replace(['\u{2019}', '\u{02BC}'], "'")
}

/// A word to check: its byte range in the text and its letters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub range: Range<usize>,
    pub text: String,
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{02BC}')
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_apostrophe(c) || ('\u{0300}'..='\u{036F}').contains(&c)
}

/// A whitespace-separated chunk that is a link, an e-mail address or a file path (not checked).
fn is_link(chunk: &str) -> bool {
    chunk.contains("://") || chunk.contains('@') || chunk.starts_with("www.") || chunk.contains('/') || chunk.contains('\\')
}

/// The words of `text` to check: runs of letters with apostrophes inside them. Runs with digits or
/// underscores (`3D`, `x_1`), links, e-mail addresses and paths are skipped; hyphens and other
/// punctuation split words.
pub fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut chunk_start = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        match (c.is_whitespace(), chunk_start) {
            (false, None) => chunk_start = Some(i),
            (true, Some(a)) => {
                chunk_start = None;
                let chunk = text.get(a..i).unwrap_or("");
                if !is_link(chunk) {
                    chunk_words(chunk, a, &mut out);
                }
            }
            _ => {}
        }
    }
    out
}

fn chunk_words(chunk: &str, offset: usize, out: &mut Vec<Word>) {
    let mut run: Option<usize> = None;
    for (i, c) in chunk.char_indices().chain(std::iter::once((chunk.len(), ' '))) {
        match (is_word_char(c), run) {
            (true, None) => run = Some(i),
            (false, Some(a)) => {
                run = None;
                let raw = chunk.get(a..i).unwrap_or("");
                // Apostrophes at the ends are quotes, not part of the word.
                let lead = raw.len() - raw.trim_start_matches(is_apostrophe).len();
                let w = raw.trim_matches(is_apostrophe);
                if w.is_empty() || w.chars().any(|c| c.is_numeric() || c == '_') || w.chars().count() > MAX_WORD {
                    continue;
                }
                let start = offset + a + lead;
                out.push(Word { range: start..start + w.len(), text: w.to_string() });
            }
            _ => {}
        }
    }
}

/// LaTeX commands whose argument is running text.
const TEXT_COMMANDS: &[&str] = &["text", "textrm", "textit", "textbf", "textsf", "textnormal", "textup", "textsl", "emph", "mbox", "intertext", "shortintertext"];

/// The byte ranges of the text parts of LaTeX math source: the arguments of `\text{…}`,
/// `\textrm{…}`, `\mbox{…}` and the like (braces nested inside them included).
pub fn latex_text_spans(src: &str) -> Vec<Range<usize>> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            i += 1;
            continue;
        }
        let name_start = i + 1;
        let mut j = name_start;
        while j < b.len() && b[j].is_ascii_alphabetic() {
            j += 1;
        }
        let name = src.get(name_start..j).unwrap_or("");
        if j == name_start {
            // `\{`, `\\` and other one-character commands.
            i = j + 1;
            continue;
        }
        i = j;
        if !TEXT_COMMANDS.contains(&name) {
            continue;
        }
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) != Some(&b'{') {
            continue;
        }
        let open = i + 1;
        let mut depth = 1;
        let mut k = open;
        while k < b.len() {
            match b[k] {
                b'\\' => k += 1,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            k += 1;
        }
        out.push(open..k.min(b.len()));
        i = k + 1;
    }
    out
}

/// The words of the text parts of LaTeX source ([`latex_text_spans`]), without command names
/// (`\alpha` inside `\text{…}`) and inline maths (`$…$`).
pub fn latex_words(src: &str) -> Vec<Word> {
    let mut out = Vec::new();
    for span in latex_text_spans(src) {
        let Some(part) = src.get(span.clone()) else { continue };
        // Inline maths in the text: its byte ranges.
        let mut math = Vec::new();
        let mut open = None;
        let mut prev = '\0';
        for (i, c) in part.char_indices() {
            if c == '$' && prev != '\\' {
                match open.take() {
                    Some(a) => math.push(a..i + 1),
                    None => open = Some(i),
                }
            }
            prev = c;
        }
        for mut w in words(part) {
            let after_backslash = w.range.start > 0 && part.as_bytes().get(w.range.start - 1) == Some(&b'\\');
            if after_backslash || math.iter().any(|m| m.contains(&w.range.start)) {
                continue;
            }
            w.range = span.start + w.range.start..span.start + w.range.end;
            out.push(w);
        }
    }
    out
}

/// Which words [`check`] leaves alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Words in capitals (`SVG`, `NASA`).
    pub ignore_uppercase: bool,
    /// Words with capitals after the first letter (`iPhone`, `macOS`).
    pub ignore_mixed_case: bool,
    /// Report a word written twice in a row (`the the`).
    pub repeated: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { ignore_uppercase: true, ignore_mixed_case: true, repeated: true }
    }
}

/// Why a word is reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// Not in the dictionary or the user's words.
    Misspelled,
    /// The same word twice in a row; the range covers the space before the second one and the
    /// word, so replacing it with nothing removes the repetition.
    Repeated,
}

impl IssueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            IssueKind::Misspelled => "misspelled",
            IssueKind::Repeated => "repeated",
        }
    }
}

/// A word [`check`] reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub range: Range<usize>,
    pub word: String,
    pub kind: IssueKind,
}

/// The misspelled and repeated words of `text`. `known` says whether the user's words (the custom
/// dictionary, words ignored this session) hold a word.
pub fn check(sp: &Speller, text: &str, opts: Options, known: &dyn Fn(&str) -> bool) -> Vec<Issue> {
    check_words(sp, text, words(text), opts, known)
}

/// [`check`] for the text parts of LaTeX source ([`latex_words`]).
pub fn check_latex(sp: &Speller, src: &str, opts: Options, known: &dyn Fn(&str) -> bool) -> Vec<Issue> {
    check_words(sp, src, latex_words(src), opts, known)
}

/// [`check`] for words already split from `text`.
pub fn check_words(sp: &Speller, text: &str, words: Vec<Word>, opts: Options, known: &dyn Fn(&str) -> bool) -> Vec<Issue> {
    let mut out = Vec::new();
    for (k, w) in words.iter().enumerate() {
        let prev = k.checked_sub(1).and_then(|j| words.get(j));
        if opts.repeated
            && let Some(p) = prev
            && p.text.to_lowercase() == w.text.to_lowercase()
            && text.get(p.range.end..w.range.start).is_some_and(|gap| !gap.is_empty() && gap.chars().all(char::is_whitespace))
        {
            out.push(Issue { range: p.range.end..w.range.end, word: w.text.clone(), kind: IssueKind::Repeated });
            continue;
        }
        if skipped(&w.text, opts) || known(&w.text) || known(&normalize(&w.text)) || sp.check(&w.text) {
            continue;
        }
        out.push(Issue { range: w.range.clone(), word: w.text.clone(), kind: IssueKind::Misspelled });
    }
    out
}

fn skipped(w: &str, opts: Options) -> bool {
    let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() < 2 {
        return true;
    }
    let upper = letters.iter().filter(|c| c.is_uppercase()).count();
    (opts.ignore_uppercase && upper == letters.len()) || (opts.ignore_mixed_case && upper < letters.len() && letters.iter().skip(1).any(|c| c.is_uppercase()))
}

/// The Damerau–Levenshtein distance (optimal string alignment) between `a` and `b`, ignoring case:
/// the fewest insertions, deletions, substitutions and swaps of two neighbouring letters that turn
/// one into the other.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().flat_map(char::to_lowercase).collect();
    let b: Vec<char> = b.chars().flat_map(char::to_lowercase).collect();
    let m = b.len();
    // Rows i−2, i−1 and i of the dynamic-programming table.
    let mut two: Vec<usize> = vec![0; m + 1];
    let mut one: Vec<usize> = (0..=m).collect();
    let mut cur: Vec<usize> = vec![0; m + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (one[j] + 1).min(cur[j - 1] + 1).min(one[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(two[j - 2] + 1);
            }
            cur[j] = d;
        }
        std::mem::swap(&mut two, &mut one);
        std::mem::swap(&mut one, &mut cur);
    }
    one[m]
}

#[cfg(test)]
mod tests;
