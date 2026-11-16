//! The document's bibliography and notes settings (model only; reading and formatting live in
//! `splinx-cite`, the live fields are refreshed by the engine).
//!
//! Citations are fields in text ([`crate::text::TextField::Cite`]): their keys stay, their text is
//! the label the style gives them, set again after every edit. A reference list is a text object
//! the engine writes ([`crate::text::GeneratedText::Bibliography`]).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// How numeric citation styles number the works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CiteNumbering {
    /// In the order the works are first cited (reading order: artboard, then top to bottom).
    #[default]
    Appearance,
    /// Alphabetically by first author, year and title.
    Alphabetical,
}

/// How footnotes are marked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoteFormat {
    /// 1, 2, 3
    #[default]
    Numbers,
    /// *, †, ‡, §, ¶, ‖, then doubled
    Symbols,
    /// a, b, c
    Letters,
    /// i, ii, iii
    Roman,
}

impl NoteFormat {
    pub const ALL: [(NoteFormat, &'static str); 4] =
        [(NoteFormat::Numbers, "numbers"), (NoteFormat::Symbols, "symbols"), (NoteFormat::Letters, "letters"), (NoteFormat::Roman, "roman")];
    pub fn id(self) -> &'static str {
        Self::ALL.iter().find(|(f, _)| *f == self).map_or("numbers", |(_, n)| n)
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(s.trim())).map(|(f, _)| *f)
    }
    /// The mark of note `n` (from 1).
    pub fn mark(self, n: usize) -> String {
        let n = n.max(1);
        match self {
            NoteFormat::Numbers => n.to_string(),
            NoteFormat::Symbols => {
                const S: [&str; 6] = ["*", "†", "‡", "§", "¶", "‖"];
                let k = (n - 1) / S.len() + 1;
                S.get((n - 1) % S.len()).copied().unwrap_or("*").repeat(k.min(8))
            }
            NoteFormat::Letters => crate::text::alpha(n, false),
            NoteFormat::Roman => crate::text::roman(n, false),
        }
    }
}

/// The document's bibliography: its works as CSL-JSON items, and how citations are set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Bibliography {
    /// The works, each a CSL-JSON object with `id` (the citation key) and `type`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<Map<String, Value>>,
    /// Citation style: a preset (`numeric`, `apa`, `nature`, `ieee`) or a bundled CSL style's name;
    /// `custom` uses [`Bibliography::csl`].
    pub style: String,
    /// A CSL style file's XML (style `custom`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csl: Option<String>,
    /// CSL locale (`en-US`, `de-DE`…); empty: the style's own.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub locale: String,
    pub numbering: CiteNumbering,
    /// A fixed numbering order (citation keys), e.g. a LaTeX deck's reference order, so a figure
    /// numbers its citations as the deck does; works not in it follow.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// The .bib or CSL-JSON file the entries were last imported from (to import it again, and to
    /// share it with a deck).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// How footnotes are marked.
    #[serde(skip_serializing_if = "crate::skip::is_default")]
    pub footnotes: NoteFormat,
}

impl Default for Bibliography {
    fn default() -> Self {
        Self {
            entries: vec![],
            style: "numeric".into(),
            csl: None,
            locale: String::new(),
            numbering: CiteNumbering::Appearance,
            order: vec![],
            source: None,
            footnotes: NoteFormat::Numbers,
        }
    }
}

impl Bibliography {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// The entry with citation key `key`.
    pub fn entry(&self, key: &str) -> Option<&Map<String, Value>> {
        self.entries.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(key))
    }
    pub fn has(&self, key: &str) -> bool {
        self.entry(key).is_some()
    }
}
