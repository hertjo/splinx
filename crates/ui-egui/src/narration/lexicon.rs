//! Pronunciations: the document's (saved with it, `narration.lexicon.*`) and the global list every document shares
//! (`pronunciation.json` in the support folder). The document's entries come first, so they win over the global
//! ones; the voices read through both, after the maths reading table (`splinx.anim.lexicon`). Captions always show
//! the written words.

use std::hash::{Hash, Hasher};

use serde_json::{Value, json};
use splinx_doc::narration::Respelling;

/// The global pronunciations.
#[derive(Clone, Debug, Default)]
pub struct Global {
    pub entries: Vec<Respelling>,
    /// Read from its file (once).
    pub loaded: bool,
}

/// The global list's file.
pub fn global_path() -> Option<std::path::PathBuf> {
    splinx_engine::agent_workspace::support_dir().map(|d| d.join("pronunciation.json"))
}

impl Global {
    /// Read the list from its file the first time it is needed (an absent or unreadable file: none).
    pub fn ensure(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = global_path()
            && let Ok(s) = std::fs::read_to_string(p)
        {
            self.entries = serde_json::from_str(&s).unwrap_or_default();
        }
    }

    /// Write the list to its file.
    pub fn save(&self) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let p = global_path().ok_or("no support folder for the global pronunciations")?;
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let body = serde_json::to_string_pretty(&self.entries).map_err(|e| e.to_string())?;
            let tmp = p.with_extension("json.tmp");
            std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &p).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Add `e` (replacing an entry for the same written form) or remove the entry for `written`.
    pub fn set(&mut self, e: Option<Respelling>, written: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|x| x.written != written);
        let removed = self.entries.len() != before;
        if let Some(e) = e {
            self.entries.push(e);
            return true;
        }
        removed
    }
}

/// The pronunciations in force: the document's, then the global ones (as the voices read them).
pub fn effective(doc: &[Respelling], global: &[Respelling]) -> Value {
    json!(doc.iter().chain(global).collect::<Vec<_>>())
}

/// A short tag of the pronunciations in force, part of every line's sound key (an edit makes the lines again).
pub fn tag(lexicon: &Value) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lexicon.to_string().hash(&mut h);
    format!("{:012x}", h.finish() & 0xffff_ffff_ffff)
}

/// Does entry `e` apply to the written word `w` (as the voices match it: punctuation aside; case unless `case`)?
/// Regular expressions and LaTeX are matched the same way the Python package does, approximately.
pub fn applies(e: &Respelling, w: &str) -> bool {
    let core = w.trim_matches(|c: char| ".,;:!?…\"'“”‘’".contains(c));
    match e.kind.as_str() {
        "regex" => regex_lite_match(&e.written, core, e.case),
        "latex" => core.trim_matches('$').replace(' ', "") == e.written.replace(' ', ""),
        _ => {
            if e.written.contains(' ') {
                e.written.split_whitespace().any(|p| if e.case { p == core } else { p.eq_ignore_ascii_case(core) })
            } else if e.case {
                core == e.written
            } else {
                core.to_lowercase() == e.written.to_lowercase()
            }
        }
    }
}

/// A regular expression's whole-word match, for highlighting only: literal text with `.`, `*`, `+`, `?`, `\d`, `\w`
/// and `[…]` sets understood; anything richer is taken as matching (the voice applies the real rule).
fn regex_lite_match(pat: &str, s: &str, case: bool) -> bool {
    let (p, s) = if case { (pat.to_string(), s.to_string()) } else { (pat.to_lowercase(), s.to_lowercase()) };
    let p: Vec<char> = p.chars().collect();
    let s: Vec<char> = s.chars().collect();
    if p.iter().any(|c| matches!(c, '(' | ')' | '|' | '{' | '}' | '^' | '$')) {
        return true;
    }
    /// What a pattern item matches, and how many pattern characters it takes.
    type Item = (Box<dyn Fn(char) -> bool>, usize);
    fn item(p: &[char]) -> Option<Item> {
        let (f, n): (Box<dyn Fn(char) -> bool>, usize) = match p.first()? {
            '.' => (Box::new(|_| true), 1),
            '\\' => match p.get(1)? {
                'd' => (Box::new(|c: char| c.is_ascii_digit()), 2),
                'w' => (Box::new(|c: char| c.is_alphanumeric() || c == '_'), 2),
                's' => (Box::new(char::is_whitespace), 2),
                c => {
                    let c = *c;
                    (Box::new(move |x| x == c), 2)
                }
            },
            '[' => {
                let end = p.iter().position(|c| *c == ']')?;
                let set: Vec<char> = p[1..end].to_vec();
                let neg = set.first() == Some(&'^');
                let set = if neg { set[1..].to_vec() } else { set };
                (
                    Box::new(move |x| {
                        let mut hit = false;
                        let mut i = 0;
                        while i < set.len() {
                            if i + 2 < set.len() && set[i + 1] == '-' {
                                hit |= (set[i]..=set[i + 2]).contains(&x);
                                i += 3;
                            } else {
                                hit |= set[i] == x;
                                i += 1;
                            }
                        }
                        hit != neg
                    }),
                    end + 1,
                )
            }
            c => {
                let c = *c;
                (Box::new(move |x| x == c), 1)
            }
        };
        Some((f, n))
    }
    fn go(p: &[char], s: &[char]) -> bool {
        if p.is_empty() {
            return s.is_empty();
        }
        let Some((f, n)) = item(p) else { return false };
        match p.get(n) {
            Some('*') | Some('+') | Some('?') => {
                let q = p[n];
                let rest = &p[n + 1..];
                let min = usize::from(q == '+');
                let max = if q == '?' { 1 } else { usize::MAX };
                let mut k = 0;
                loop {
                    if k >= min && go(rest, &s[k..]) {
                        return true;
                    }
                    if k >= max || k >= s.len() || !f(s[k]) {
                        return false;
                    }
                    k += 1;
                }
            }
            _ => !s.is_empty() && f(s[0]) && go(&p[n..], &s[1..]),
        }
    }
    go(&p, &s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(written: &str, kind: &str) -> Respelling {
        Respelling { written: written.into(), spoken: Some("x".into()), kind: kind.into(), ..Default::default() }
    }

    #[test]
    fn entries_apply_to_their_words() {
        assert!(applies(&e("DDPM", ""), "DDPM,"));
        assert!(applies(&e("ddpm", ""), "DDPM"));
        assert!(!applies(&Respelling { case: true, ..e("ddpm", "") }, "DDPM"));
        assert!(applies(&e("x_\\d+", "regex"), "x_12"));
        assert!(!applies(&e("x_\\d+", "regex"), "x_a"));
        assert!(applies(&e("[a-c]+", "regex"), "abc."));
        assert!(applies(&e("\\bar\\alpha", "latex"), "$\\bar\\alpha$"));
        // the document's entries come first; the tag changes with any entry
        let a = effective(&[e("a", "")], &[e("b", "")]);
        assert_eq!(a[0]["written"], "a");
        assert_ne!(tag(&a), tag(&effective(&[e("a", "")], &[])));
        let mut g = Global { loaded: true, ..Default::default() };
        assert!(g.set(Some(e("q", "")), "q") && g.entries.len() == 1);
        assert!(g.set(None, "q") && g.entries.is_empty());
    }
}
