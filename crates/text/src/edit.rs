//! Rich-text editing on style runs (range replace, range styling with run splitting) and
//! character/word/paragraph navigation on plain text. Shared by the engine commands
//! (`text.editRange`, `text.setRangeStyle`) and the Type tool.

use std::ops::Range;

use splinx_doc::{CharStyle, TextRun};

/// Total byte length of `runs`.
pub fn runs_len(runs: &[TextRun]) -> usize {
    runs.iter().map(|r| r.text.len()).sum()
}

/// Clamp `b` to `s.len()` and back to a char boundary.
pub fn floor_char(s: &str, b: usize) -> usize {
    let mut b = b.min(s.len());
    while b > 0 && !s.is_char_boundary(b) {
        b -= 1;
    }
    b
}

/// Style of the character at `byte` (the character before it when `byte` is at a run end or the
/// text end), used for inserted text.
pub fn style_at(runs: &[TextRun], byte: usize) -> CharStyle {
    let mut off = 0;
    let mut last = None;
    for r in runs {
        let end = off + r.text.len();
        if byte < end || (byte == end && byte == off) {
            return r.style.clone();
        }
        if !r.text.is_empty() {
            last = Some(&r.style);
            if byte == end {
                return r.style.clone();
            }
        }
        off = end;
    }
    last.or(runs.first().map(|r| &r.style)).cloned().unwrap_or_default()
}

/// Style for text typed over `start..end` (Illustrator: the first replaced character's style, or
/// the character before the caret). Next to a field (a citation, a footnote mark) it is the text's
/// around it, not raised like a mark.
pub fn insertion_style(runs: &[TextRun], start: usize, end: usize) -> CharStyle {
    let Some(i) = insertion_run(runs, start, end) else { return style_at(runs, start) };
    let Some(r) = runs.get(i) else { return style_at(runs, start) };
    if r.field.is_none() {
        return r.style.clone();
    }
    // A field: the plain text before it, else after it, else its own style unraised.
    let plain = |x: &&TextRun| x.field.is_none() && !x.text.is_empty();
    runs[..i]
        .iter()
        .rev()
        .find(plain)
        .or_else(|| runs[i + 1..].iter().find(plain))
        .map(|x| x.style.clone())
        .unwrap_or_else(|| CharStyle { position: splinx_doc::text::CharPosition::Normal, ..r.style.clone() })
}

/// The run whose style text typed over `start..end` takes (see [`insertion_style`]).
fn insertion_run(runs: &[TextRun], start: usize, end: usize) -> Option<usize> {
    let mut off = 0;
    let mut last = None;
    for (i, r) in runs.iter().enumerate() {
        let r_end = off + r.text.len();
        if end > start {
            if start < r_end {
                return Some(i);
            }
        } else {
            if start < r_end || (start == r_end && start == off) {
                return Some(i);
            }
            if !r.text.is_empty() {
                last = Some(i);
                if start == r_end {
                    return Some(i);
                }
            }
        }
        off = r_end;
    }
    last.or((!runs.is_empty()).then_some(0))
}

/// The byte range of the field run that `byte` falls strictly inside of.
pub fn field_around(runs: &[TextRun], byte: usize) -> Option<Range<usize>> {
    let mut off = 0;
    for r in runs {
        let end = off + r.text.len();
        if r.field.is_some() && off < byte && byte < end {
            return Some(off..end);
        }
        off = end;
    }
    None
}

/// `a..b` grown to cover the fields it cuts into (fields are edited whole). An empty range inside
/// a field moves past it.
pub fn snap_to_fields(runs: &[TextRun], a: usize, b: usize) -> (usize, usize) {
    if a == b {
        return match field_around(runs, a) {
            Some(f) => (f.end, f.end),
            None => (a, b),
        };
    }
    let a = field_around(runs, a).map_or(a, |f| f.start);
    let b = field_around(runs, b).map_or(b, |f| f.end);
    (a, b)
}

/// Merge adjacent runs with equal styles and drop empty runs (keeping one run so the object
/// remembers its style). Fields stay runs of their own.
pub fn normalize(runs: &mut Vec<TextRun>) {
    let first_style = runs.first().map(|r| r.style.clone());
    let mut out: Vec<TextRun> = Vec::with_capacity(runs.len());
    for r in runs.drain(..) {
        if r.text.is_empty() && r.field.is_none() {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.style == r.style && l.field.is_none() && r.field.is_none() => l.text.push_str(&r.text),
            _ => out.push(r),
        }
    }
    if out.is_empty() {
        out.push(TextRun::new(String::new(), first_style.unwrap_or_default()));
    }
    *runs = out;
}

/// Split runs so that `byte` falls on a run boundary; returns the index of the run starting at
/// `byte` (== `runs.len()` at the end).
fn split_at(runs: &mut Vec<TextRun>, byte: usize) -> usize {
    let mut off = 0;
    for i in 0..runs.len() {
        let len = runs[i].text.len();
        if byte == off {
            return i;
        }
        if byte < off + len {
            let at = floor_char(&runs[i].text, byte - off);
            let tail = runs[i].text.split_off(at);
            let style = runs[i].style.clone();
            let field = runs[i].field.clone();
            runs.insert(i + 1, TextRun { text: tail, style, field });
            return i + 1;
        }
        off += len;
    }
    runs.len()
}

/// Replace `start..end` of the plain text with `insert`, styled like the replaced text (see
/// [`insertion_style`]). Offsets are clamped to char boundaries. Returns the caret after the
/// insertion.
pub fn replace_range(runs: &mut Vec<TextRun>, start: usize, end: usize, insert: &str) -> usize {
    let (a, b) = snap_to_fields(runs, start.min(end), start.max(end));
    let style = insertion_style(runs, a, b);
    replace_range_styled(runs, a, b, &[TextRun::new(insert, style)])
}

/// Replace `start..end` with styled runs (paste with formatting). Returns the caret after them.
/// A range cutting into a field covers all of it (a field is edited whole).
pub fn replace_range_styled(runs: &mut Vec<TextRun>, start: usize, end: usize, insert: &[TextRun]) -> usize {
    let plain: String = runs.iter().map(|r| r.text.as_str()).collect();
    let (mut a, mut b) = (floor_char(&plain, start), floor_char(&plain, end));
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    (a, b) = snap_to_fields(runs, a, b);
    let i = split_at(runs, a);
    let j = split_at(runs, b);
    runs.splice(i..j, insert.iter().cloned());
    normalize(runs);
    a + insert.iter().map(|r| r.text.len()).sum::<usize>()
}

/// Apply `f` to the character style of `start..end`, splitting runs at the range ends.
pub fn style_range(runs: &mut Vec<TextRun>, start: usize, end: usize, mut f: impl FnMut(&mut CharStyle)) {
    let plain: String = runs.iter().map(|r| r.text.as_str()).collect();
    let (mut a, mut b) = (floor_char(&plain, start), floor_char(&plain, end));
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    if a == b {
        // Empty text: style the (single, empty) run so the next typed text uses it.
        if plain.is_empty() {
            for r in runs.iter_mut() {
                f(&mut r.style);
            }
        }
        return;
    }
    (a, b) = snap_to_fields(runs, a, b);
    let i = split_at(runs, a);
    let j = split_at(runs, b);
    for r in &mut runs[i..j] {
        f(&mut r.style);
    }
    normalize(runs);
}

/// Styled copy of `start..end` (for copy/cut with formatting).
pub fn slice_runs(runs: &[TextRun], start: usize, end: usize) -> Vec<TextRun> {
    let mut out = vec![];
    let mut off = 0;
    for r in runs {
        let (rs, re) = (off, off + r.text.len());
        let (a, b) = (start.max(rs), end.min(re));
        if a < b {
            let t = &r.text[floor_char(&r.text, a - rs)..floor_char(&r.text, b - rs)];
            // A whole field is copied as the field; part of one as its text.
            let field = if a == rs && b == re { r.field.clone() } else { None };
            out.push(TextRun { text: t.to_string(), style: r.style.clone(), field });
        }
        off = re;
    }
    out
}

// ---------- navigation on plain text ----------

pub fn prev_char(s: &str, i: usize) -> usize {
    let i = floor_char(s, i);
    s[..i].char_indices().next_back().map(|(k, _)| k).unwrap_or(0)
}

pub fn next_char(s: &str, i: usize) -> usize {
    let i = floor_char(s, i);
    s[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(s.len())
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\'' || c == '’'
}

/// Start of the previous word (Cmd/Alt+Left).
pub fn prev_word(s: &str, i: usize) -> usize {
    let i = floor_char(s, i);
    let chars: Vec<(usize, char)> = s[..i].char_indices().collect();
    let mut k = chars.len();
    while k > 0 && !is_word_char(chars[k - 1].1) {
        k -= 1;
    }
    while k > 0 && is_word_char(chars[k - 1].1) {
        k -= 1;
    }
    chars.get(k).map(|c| c.0).unwrap_or(i)
}

/// End of the next word (Cmd/Alt+Right).
pub fn next_word(s: &str, i: usize) -> usize {
    let i = floor_char(s, i);
    let mut it = s[i..].char_indices().peekable();
    while it.peek().is_some_and(|(_, c)| !is_word_char(*c)) {
        it.next();
    }
    while it.peek().is_some_and(|(_, c)| is_word_char(*c)) {
        it.next();
    }
    it.peek().map(|(k, _)| i + k).unwrap_or(s.len())
}

/// The word (or run of spaces / single punctuation) at `i` (double-click selection).
pub fn word_at(s: &str, i: usize) -> Range<usize> {
    let i = floor_char(s, i);
    let (next, prev) = (s[i..].chars().next(), s[..i].chars().next_back());
    // At a word's end, the word wins over the following space or punctuation.
    let (c, at) = match (next, prev) {
        (Some(n), Some(p)) if !is_word_char(n) && is_word_char(p) => (p, i - p.len_utf8()),
        (Some(n), _) => (n, i),
        (None, Some(p)) => (p, i - p.len_utf8()),
        (None, None) => return i..i,
    };
    let class = |c: char| {
        if is_word_char(c) {
            0
        } else if c.is_whitespace() && c != '\n' {
            1
        } else {
            2
        }
    };
    let k = class(c);
    if k == 2 {
        return at..at + c.len_utf8();
    }
    let mut a = at;
    for (p, d) in s[..at].char_indices().rev() {
        if class(d) != k {
            break;
        }
        a = p;
    }
    let mut b = at;
    for (p, d) in s[at..].char_indices() {
        if class(d) != k {
            break;
        }
        b = at + p + d.len_utf8();
    }
    a..b
}

/// The paragraph containing `i`, excluding its `\n` (triple-click selection).
pub fn paragraph_at(s: &str, i: usize) -> Range<usize> {
    let i = floor_char(s, i);
    let a = s[..i].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let b = s[i..].find('\n').map(|p| i + p).unwrap_or(s.len());
    a..b
}
