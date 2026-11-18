//! A code editor for Python scripts (the Script panel): line numbers, the current line, Python
//! syntax colours, and the editing keys a code editor has (Tab indents, Shift+Tab dedents, Enter
//! keeps the indentation, ⌘/ toggles comments).
//!
//! It is an [`egui::TextEdit`] (so selection, the clipboard, IME and undo are egui's) with a
//! layouter that colours [`tokenize`]'s tokens, and the editing keys applied to the text before
//! the text edit sees them ([`indent`], [`dedent`], [`newline`], [`toggle_comment`] work on
//! strings, so they are tested without a frame).

use std::ops::Range;
use std::sync::Arc;

use egui::text::{ByteIndex, CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Color32, Key, Modifiers, Sense, Stroke, Ui, vec2};

use crate::theme::{self, Tokens};

/// Spaces one indentation level is.
pub const INDENT: usize = 4;
/// Font size of the code.
pub const FONT_SIZE: f32 = 12.5;
/// Height of one line of code.
pub const LINE_HEIGHT: f32 = 20.0;

// ---------------------------------------------------------------- tokens

/// What a run of source text is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    /// Names, whitespace.
    Plain,
    /// Operators and brackets.
    Punct,
    Keyword,
    /// `True`, `False`, `None`.
    Constant,
    /// Built-in functions and exceptions (`print`, `range`, `ValueError`…).
    Builtin,
    /// String literals, every quote style (the replacement fields of an f-string are code).
    Str,
    Number,
    Comment,
    /// `@decorator` (with its dotted name).
    Decorator,
    /// The name after `def` or `class`.
    Definition,
    /// A name called: `name(`.
    Call,
}

impl Tok {
    /// The token's colour and whether it is set in italics.
    pub fn style(self, t: &Tokens) -> (Color32, bool) {
        match self {
            Tok::Plain | Tok::Punct => (t.text, false),
            Tok::Keyword => (t.syn_keyword, false),
            Tok::Constant | Tok::Number => (t.syn_number, false),
            Tok::Builtin => (t.syn_builtin, false),
            Tok::Str => (t.syn_string, false),
            Tok::Comment => (t.syn_comment, true),
            Tok::Decorator => (t.syn_decorator, false),
            Tok::Definition | Tok::Call => (t.syn_function, false),
        }
    }
}

const KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
    "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match",
    "case",
];

const BUILTINS: &[&str] = &[
    "abs",
    "all",
    "any",
    "ascii",
    "bin",
    "bool",
    "bytearray",
    "bytes",
    "callable",
    "chr",
    "classmethod",
    "complex",
    "dict",
    "dir",
    "divmod",
    "enumerate",
    "eval",
    "exec",
    "filter",
    "float",
    "format",
    "frozenset",
    "getattr",
    "globals",
    "hasattr",
    "hash",
    "help",
    "hex",
    "id",
    "input",
    "int",
    "isinstance",
    "issubclass",
    "iter",
    "len",
    "list",
    "locals",
    "map",
    "max",
    "min",
    "next",
    "object",
    "oct",
    "open",
    "ord",
    "pow",
    "print",
    "property",
    "range",
    "repr",
    "reversed",
    "round",
    "set",
    "setattr",
    "slice",
    "sorted",
    "staticmethod",
    "str",
    "sum",
    "super",
    "tuple",
    "type",
    "vars",
    "zip",
    "self",
    "cls",
    "Exception",
    "BaseException",
    "ValueError",
    "TypeError",
    "KeyError",
    "IndexError",
    "RuntimeError",
    "NameError",
    "AttributeError",
    "ZeroDivisionError",
    "FileNotFoundError",
    "OSError",
    "StopIteration",
    "NotImplementedError",
    "AssertionError",
    "ImportError",
    "KeyboardInterrupt",
];

/// How deep f-string replacement fields are tokenized as code (deeper ones stay string-coloured).
const MAX_DEPTH: usize = 4;

/// The Python tokens of `src`: contiguous byte ranges covering all of it, each with its kind
/// (neighbours of one kind merged). Never fails: anything it doesn't know is [`Tok::Plain`] or
/// [`Tok::Punct`], and an unterminated string runs to the end of its line (or, triple-quoted, of
/// the text).
pub fn tokenize(src: &str) -> Vec<(Range<usize>, Tok)> {
    let mut out = vec![];
    tokenize_into(src, 0, 0, &mut out);
    merge(out)
}

fn merge(toks: Vec<(Range<usize>, Tok)>) -> Vec<(Range<usize>, Tok)> {
    let mut out: Vec<(Range<usize>, Tok)> = Vec::with_capacity(toks.len());
    for (r, k) in toks {
        if r.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((last, lk)) if *lk == k && last.end == r.start => last.end = r.end,
            _ => out.push((r, k)),
        }
    }
    out
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// The char at byte `i` of `s`, if `i` is on a char boundary inside it.
fn char_at(s: &str, i: usize) -> Option<char> {
    s.get(i..).and_then(|r| r.chars().next())
}

/// Tokenize `src` (a slice that starts at byte `base` of the whole text) into `out`.
fn tokenize_into(src: &str, base: usize, depth: usize, out: &mut Vec<(Range<usize>, Tok)>) {
    let mut i = 0;
    // The previous significant word was `def` or `class`: the next name is a definition.
    let mut defining = false;
    // Only whitespace since the start of the line (a `@` there starts a decorator).
    let mut line_start = true;
    while let Some(c) = char_at(src, i) {
        let start = i;
        if c == '\n' {
            i += 1;
            line_start = true;
            out.push((base + start..base + i, Tok::Plain));
            continue;
        }
        if c.is_whitespace() {
            i += c.len_utf8();
            out.push((base + start..base + i, Tok::Plain));
            continue;
        }
        let at_line_start = std::mem::replace(&mut line_start, false);
        if c == '#' {
            i = src[i..].find('\n').map_or(src.len(), |n| i + n);
            out.push((base + start..base + i, Tok::Comment));
            continue;
        }
        if let Some(quote_at) = string_start(src, i) {
            let prefix = src.get(i..quote_at).unwrap_or("");
            let f = prefix.contains(['f', 'F']);
            i = string_literal(src, i, quote_at, f, base, depth, out);
            defining = false;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && char_at(src, i + 1).is_some_and(|d| d.is_ascii_digit())) {
            i = number_end(src, i);
            out.push((base + start..base + i, Tok::Number));
            defining = false;
            continue;
        }
        if is_ident_start(c) {
            while let Some(d) = char_at(src, i).filter(|d| is_ident(*d)) {
                i += d.len_utf8();
            }
            let word = &src[start..i];
            let next = src[i..].trim_start_matches([' ', '\t']).chars().next();
            let kind = if defining {
                Tok::Definition
            } else if KEYWORDS.contains(&word) {
                Tok::Keyword
            } else if matches!(word, "True" | "False" | "None") {
                Tok::Constant
            } else if BUILTINS.contains(&word) {
                Tok::Builtin
            } else if next == Some('(') {
                Tok::Call
            } else {
                Tok::Plain
            };
            defining = matches!(word, "def" | "class") && kind == Tok::Keyword;
            out.push((base + start..base + i, kind));
            continue;
        }
        if c == '@' && at_line_start {
            i += 1;
            while let Some(d) = char_at(src, i).filter(|d| is_ident(*d) || *d == '.') {
                i += d.len_utf8();
            }
            out.push((base + start..base + i, Tok::Decorator));
            continue;
        }
        i += c.len_utf8();
        defining = false;
        out.push((base + start..base + i, Tok::Punct));
    }
}

/// Where the opening quote of a string literal starting at byte `i` is (after its prefix, such
/// as `rb` or `f`), if one starts there.
fn string_start(src: &str, i: usize) -> Option<usize> {
    let rest = src.get(i..)?;
    let prefix_len = rest.chars().take_while(|c| matches!(c, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F')).take(3).count();
    // A prefix is at most two letters (`rb`, `fr`), then a quote.
    if prefix_len > 2 {
        return None;
    }
    let q = rest.get(prefix_len..)?.chars().next()?;
    // A prefix must not be part of a longer name (`buffer'` is not a string).
    (q == '\'' || q == '"').then_some(i + prefix_len)
}

/// Push the string literal starting at `start` (its quote at `quote_at`) and return where it
/// ends. f-strings tokenize their replacement fields as code.
fn string_literal(src: &str, start: usize, quote_at: usize, f: bool, base: usize, depth: usize, out: &mut Vec<(Range<usize>, Tok)>) -> usize {
    let bytes = src.as_bytes();
    let q = bytes.get(quote_at).copied().unwrap_or(b'"');
    let triple = bytes.get(quote_at + 1) == Some(&q) && bytes.get(quote_at + 2) == Some(&q);
    let open = if triple { 3 } else { 1 };
    let mut i = quote_at + open;
    let mut seg = start;
    let mut closed_at = None;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i += 2;
            continue;
        }
        if !triple && b == b'\n' {
            // Unterminated: the string ends with its line.
            break;
        }
        if b == q && (!triple || (bytes.get(i + 1) == Some(&q) && bytes.get(i + 2) == Some(&q))) {
            closed_at = Some(i + open);
            break;
        }
        if f && b == b'{' {
            if bytes.get(i + 1) == Some(&b'{') {
                i += 2;
                continue;
            }
            // A replacement field: `{` … the matching `}` (or the end of the string).
            let field_start = i + 1;
            let mut level = 1usize;
            let mut j = field_start;
            while j < bytes.len() && level > 0 {
                match bytes[j] {
                    b'{' => level += 1,
                    b'}' => level -= 1,
                    b'\n' if !triple => break,
                    c if c == q && !triple => break,
                    _ => {}
                }
                if level > 0 {
                    j += 1;
                }
            }
            let field_end = j.min(bytes.len());
            out.push((base + seg..base + field_start, Tok::Str));
            if let Some(code) = src.get(field_start..field_end) {
                if depth < MAX_DEPTH {
                    // A format spec (`:.2f`) after the expression stays string-coloured.
                    let expr_len = format_spec_at(code).unwrap_or(code.len());
                    tokenize_into(&code[..expr_len], base + field_start, depth + 1, out);
                    out.push((base + field_start + expr_len..base + field_end, Tok::Str));
                } else {
                    out.push((base + field_start..base + field_end, Tok::Str));
                }
            }
            seg = field_end;
            i = field_end;
            continue;
        }
        i += 1;
    }
    let end = closed_at.unwrap_or(i).min(src.len());
    // Never split a char: an escape before the end can step past it.
    let end = (end..=src.len()).find(|e| src.is_char_boundary(*e)).unwrap_or(src.len());
    let seg = seg.min(end);
    out.push((base + seg..base + end, Tok::Str));
    end
}

/// Where a format spec (`:` outside brackets, not part of `:=`) starts in an f-string field.
fn format_spec_at(code: &str) -> Option<usize> {
    let mut level = 0i32;
    let bytes = code.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        match b {
            b'(' | b'[' | b'{' => level += 1,
            b')' | b']' | b'}' => level -= 1,
            b'!' if level == 0 && bytes.get(i + 1) != Some(&b'=') => return Some(i),
            b':' if level == 0 && bytes.get(i + 1) != Some(&b'=') => return Some(i),
            _ => {}
        }
    }
    None
}

/// The end of the number starting at byte `i`.
fn number_end(src: &str, mut i: usize) -> usize {
    let bytes = src.as_bytes();
    let hex = bytes.get(i) == Some(&b'0') && matches!(bytes.get(i + 1), Some(b'x' | b'X'));
    while let Some(&b) = bytes.get(i) {
        let exponent_sign = !hex && matches!(b, b'+' | b'-') && i > 0 && matches!(bytes.get(i - 1), Some(b'e' | b'E'));
        if b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || exponent_sign {
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// The LaTeX tokens of `src` (contiguous, covering it): `%` comments, `\commands` (and escaped
/// characters), math between `$`, braces and brackets.
pub fn tokenize_latex(src: &str) -> Vec<(Range<usize>, Tok)> {
    let b = src.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    let mut plain = 0;
    let mut math = false;
    let flush = |out: &mut Vec<(Range<usize>, Tok)>, from: usize, to: usize, math: bool| {
        if to > from {
            out.push((from..to, if math { Tok::Str } else { Tok::Plain }));
        }
    };
    while let Some(&c) = b.get(i) {
        let (tok, end) = match c {
            b'%' => (Tok::Comment, src[i..].find('\n').map_or(src.len(), |n| i + n)),
            b'\\' => {
                let mut j = i + 1;
                while b.get(j).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'@') {
                    j += 1;
                }
                // A one-character command (\\, \%, \{): the character after the backslash.
                if j == i + 1 {
                    j = (i + 1 + src[i + 1..].chars().next().map_or(0, char::len_utf8)).min(src.len());
                }
                (Tok::Keyword, j)
            }
            b'$' => {
                flush(&mut out, plain, i, math);
                math = !math;
                plain = i + 1;
                out.push((i..i + 1, Tok::Number));
                i += 1;
                continue;
            }
            b'{' | b'}' | b'[' | b']' | b'&' => (Tok::Punct, i + 1),
            _ => {
                i += 1;
                continue;
            }
        };
        flush(&mut out, plain, i, math);
        out.push((i..end, if math && tok == Tok::Keyword { Tok::Builtin } else { tok }));
        i = end.max(i + 1);
        plain = i;
    }
    flush(&mut out, plain, src.len(), math);
    merge(out)
}

/// The layout of `src` in the code font, coloured.
pub fn layout_job(src: &str, t: &Tokens) -> LayoutJob {
    layout_job_in(src, t, false)
}

/// [`layout_job`] for Python, or for LaTeX (`latex`).
pub fn layout_job_in(src: &str, t: &Tokens, latex: bool) -> LayoutJob {
    let mut job = LayoutJob { text: src.to_owned(), ..Default::default() };
    job.wrap.max_width = f32::INFINITY;
    job.keep_trailing_whitespace = true;
    for (r, k) in if latex { tokenize_latex(src) } else { tokenize(src) } {
        let (color, italics) = k.style(t);
        let format = TextFormat { font_id: theme::mono(FONT_SIZE), color, italics, line_height: Some(LINE_HEIGHT), ..Default::default() };
        job.sections.push(egui::text::LayoutSection { leading_space: 0.0, byte_range: ByteIndex(r.start)..ByteIndex(r.end), format });
    }
    if job.sections.is_empty() {
        job.sections.push(egui::text::LayoutSection {
            leading_space: 0.0,
            byte_range: ByteIndex(0)..ByteIndex(0),
            format: TextFormat { font_id: theme::mono(FONT_SIZE), color: t.text, line_height: Some(LINE_HEIGHT), ..Default::default() },
        });
    }
    job
}

// ---------------------------------------------------------------- editing on strings

/// Text after an edit and the selection in it (char indices, `start <= end`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

fn byte_of(text: &str, ch: usize) -> usize {
    text.char_indices().nth(ch).map_or(text.len(), |(b, _)| b)
}

fn char_of(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or_else(|| text.chars().count(), |s| s.chars().count())
}

/// Byte ranges of the lines (without their `\n`) the selection `start..end` (bytes) touches. A
/// selection ending right at the start of a line leaves that line out.
fn touched_lines(text: &str, start: usize, end: usize) -> Vec<Range<usize>> {
    let mut lines = vec![];
    let mut at = 0;
    for line in text.split('\n') {
        let r = at..at + line.len();
        at = r.end + 1;
        let first = lines.is_empty() && r.end >= start;
        let inside = !lines.is_empty() && (r.start < end || (r.start == end && start == end));
        if first || inside {
            lines.push(r);
        }
        if at > end && !lines.is_empty() {
            break;
        }
    }
    lines
}

fn leading_spaces(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Rewrite the touched lines with `f` (byte ranges into `text`), keeping the selection on the same
/// text: `shift(line, column)` says how far a char at `column` of `line` moved.
fn rewrite_lines(text: &str, start: usize, end: usize, f: impl Fn(&str) -> (String, isize, usize)) -> Edited {
    let (sb, eb) = (byte_of(text, start), byte_of(text, end));
    let lines = touched_lines(text, sb, eb);
    let mut out = String::with_capacity(text.len() + lines.len() * INDENT);
    let mut prev = 0;
    let (mut new_start, mut new_end) = (sb as isize, eb as isize);
    let mut delta: isize = 0;
    for r in &lines {
        out.push_str(text.get(prev..r.start).unwrap_or(""));
        let line = text.get(r.clone()).unwrap_or("");
        let (new, change, at) = f(line);
        // Selection ends inside or after this line move with it.
        let edit_at = (r.start + at) as isize;
        for pos in [&mut new_start, &mut new_end] {
            let orig = *pos - delta;
            if orig >= edit_at && orig <= r.end as isize {
                *pos = (orig + delta + change).max(edit_at + delta);
            } else if orig > r.end as isize {
                *pos = orig + delta + change;
            }
        }
        delta += change;
        out.push_str(&new);
        prev = r.end;
    }
    out.push_str(text.get(prev..).unwrap_or(""));
    let (s, e) = (new_start.max(0) as usize, new_end.max(0) as usize);
    Edited { start: char_of(&out, s.min(out.len())), end: char_of(&out, e.min(out.len())), text: out }
}

/// Tab: four spaces at the cursor (replacing a selection within one line), or every line of a
/// selection spanning lines indented by four.
pub fn indent(text: &str, start: usize, end: usize) -> Edited {
    let (sb, eb) = (byte_of(text, start), byte_of(text, end));
    let multi_line = text.get(sb..eb).is_some_and(|s| s.contains('\n'));
    if !multi_line {
        let mut out = String::with_capacity(text.len() + INDENT);
        out.push_str(text.get(..sb).unwrap_or(""));
        // To the next multiple of four, as code editors do.
        let column = text.get(..sb).map_or(0, |s| s.rsplit('\n').next().map_or(0, |l| l.chars().count()));
        let n = INDENT - column % INDENT;
        out.extend(std::iter::repeat_n(' ', n));
        out.push_str(text.get(eb..).unwrap_or(""));
        return Edited { text: out, start: start + n, end: start + n };
    }
    rewrite_lines(text, start, end, |line| {
        if line.trim().is_empty() { (line.to_string(), 0, 0) } else { (format!("{}{line}", " ".repeat(INDENT)), INDENT as isize, 0) }
    })
}

/// Shift+Tab: up to four leading spaces (or a tab) off every line the selection touches.
pub fn dedent(text: &str, start: usize, end: usize) -> Edited {
    rewrite_lines(text, start, end, |line| {
        let n = if line.starts_with('\t') { 1 } else { leading_spaces(line).min(INDENT) };
        (line.get(n..).unwrap_or("").to_string(), -(n as isize), 0)
    })
}

/// Enter: a line break carrying the line's indentation, one level more after a line ending in
/// `:` (a block opens), one less after `return`, `pass`, `break`, `continue` or `raise`.
pub fn newline(text: &str, start: usize, end: usize) -> Edited {
    let (sb, eb) = (byte_of(text, start), byte_of(text, end));
    let before = text.get(..sb).unwrap_or("");
    let line = before.rsplit('\n').next().unwrap_or("");
    let mut indent = leading_spaces(line);
    let code = line.split('#').next().unwrap_or("").trim_end();
    if code.ends_with(':') {
        indent += INDENT;
    } else {
        let word = code.trim_start().split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
        if matches!(word, "return" | "pass" | "break" | "continue" | "raise") {
            indent = indent.saturating_sub(INDENT);
        }
    }
    let insert = format!("\n{}", " ".repeat(indent));
    // Spaces right after the cursor would push the next line's text past its indentation.
    let after = text.get(eb..).unwrap_or("");
    let skip = after.len() - after.trim_start_matches(' ').len();
    let mut out = String::with_capacity(text.len() + insert.len());
    out.push_str(before);
    out.push_str(&insert);
    out.push_str(after.get(skip..).unwrap_or(""));
    let at = start + insert.chars().count();
    Edited { text: out, start: at, end: at }
}

/// ⌘/: comment out the lines the selection touches (`# ` at their common indentation), or
/// uncomment them when every non-blank one is a comment already.
pub fn toggle_comment(text: &str, start: usize, end: usize) -> Edited {
    toggle_comment_with(text, start, end, '#')
}

/// [`toggle_comment`] with another comment mark (`%` for LaTeX).
pub fn toggle_comment_with(text: &str, start: usize, end: usize, mark: char) -> Edited {
    let (sb, eb) = (byte_of(text, start), byte_of(text, end));
    let lines = touched_lines(text, sb, eb);
    let body = |r: &Range<usize>| text.get(r.clone()).unwrap_or("");
    let code_lines: Vec<&str> = lines.iter().map(body).filter(|l| !l.trim().is_empty()).collect();
    if code_lines.is_empty() {
        return Edited { text: text.to_string(), start, end };
    }
    let all_comments = code_lines.iter().all(|l| l.trim_start().starts_with(mark));
    let column = code_lines.iter().map(|l| leading_spaces(l)).min().unwrap_or(0);
    rewrite_lines(text, start, end, |line| {
        if line.trim().is_empty() {
            return (line.to_string(), 0, 0);
        }
        if all_comments {
            let at = leading_spaces(line);
            let rest = line.get(at + 1..).unwrap_or("");
            let n = if rest.starts_with(' ') { 2 } else { 1 };
            (format!("{}{}", line.get(..at).unwrap_or(""), line.get(at + n..).unwrap_or("")), -(n as isize), at)
        } else {
            let at = column.min(line.len());
            (format!("{}{mark} {}", line.get(..at).unwrap_or(""), line.get(at..).unwrap_or("")), 2, at)
        }
    })
}

/// The 1-based line of char index `ch`.
pub fn line_of(text: &str, ch: usize) -> usize {
    text.chars().take(ch).filter(|c| *c == '\n').count() + 1
}

/// The char index where 1-based `line` starts (the end of the text past the last line).
pub fn line_start(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut n = 1;
    for (i, c) in text.chars().enumerate() {
        if c == '\n' {
            n += 1;
            if n == line {
                return i + 1;
            }
        }
    }
    text.chars().count()
}

// ---------------------------------------------------------------- colour literals

/// A colour literal `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` (in a string or not) at character
/// `ch` of `text`: its character range and RGBA. Only the line holding `ch` is read. Not a colour:
/// a `#` that ends a word (`a#fff`), other digit counts, or hex digits running on into a name.
pub fn color_at(text: &str, ch: usize) -> Option<(Range<usize>, [u8; 4])> {
    let at = byte_of(text, ch);
    let start = text.get(..at)?.rfind('\n').map_or(0, |i| i + 1);
    let end = text.get(at..)?.find('\n').map_or(text.len(), |i| at + i);
    let line = text.get(start..end)?;
    let bytes = line.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    for (i, b) in bytes.iter().enumerate() {
        if *b != b'#' || (i > 0 && bytes.get(i - 1).is_some_and(|p| word(*p))) {
            continue;
        }
        let digits = bytes.get(i + 1..).map_or(0, |r| r.iter().take_while(|c| c.is_ascii_hexdigit()).count());
        if !matches!(digits, 3 | 4 | 6 | 8) || bytes.get(i + 1 + digits).is_some_and(|c| word(*c)) {
            continue;
        }
        let (lo, hi) = (start + i, start + i + 1 + digits);
        if !(lo..hi).contains(&at) {
            continue;
        }
        let rgba = parse_hex(text.get(lo + 1..hi)?)?;
        return Some((char_of(text, lo)..char_of(text, hi), rgba));
    }
    None
}

/// `rgb`, `rgba`, `rrggbb` or `rrggbbaa` hex digits → RGBA.
pub fn parse_hex(h: &str) -> Option<[u8; 4]> {
    let n = |s: &str| u8::from_str_radix(s, 16).ok();
    let short = |i: usize| h.get(i..i + 1).and_then(n).map(|v| v * 17);
    let long = |i: usize| h.get(2 * i..2 * i + 2).and_then(n);
    Some(match h.len() {
        3 => [short(0)?, short(1)?, short(2)?, 255],
        4 => [short(0)?, short(1)?, short(2)?, short(3)?],
        6 => [long(0)?, long(1)?, long(2)?, 255],
        8 => [long(0)?, long(1)?, long(2)?, long(3)?],
        _ => return None,
    })
}

/// The tooltip of a colour literal: a swatch (a checkerboard behind a translucent one) beside its
/// hex and rgb values.
fn color_tooltip(ctx: &egui::Context, id: egui::Id, at: egui::Pos2, rgba: [u8; 4], t: &Tokens) {
    let [r, g, b, a] = rgba;
    let hex = if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") };
    let rgb = if a == 255 { format!("rgb({r}, {g}, {b})") } else { format!("rgba({r}, {g}, {b}, {:.2})", f32::from(a) / 255.0) };
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id.with("color-tooltip")));
    let font = theme::mono(11.5);
    let g1 = p.layout_no_wrap(hex, font.clone(), t.text);
    let g2 = p.layout_no_wrap(rgb, font, t.text_dim);
    let sw = 30.0;
    let size = vec2(sw + 10.0 + g1.size().x.max(g2.size().x), sw) + vec2(16.0, 12.0);
    let mut rect = egui::Rect::from_min_size(at + vec2(12.0, 16.0), size);
    let screen = ctx.content_rect();
    if rect.right() > screen.right() {
        rect = rect.translate(vec2(screen.right() - rect.right(), 0.0));
    }
    if rect.bottom() > screen.bottom() {
        rect = rect.translate(vec2(0.0, at.y - 8.0 - rect.bottom()));
    }
    p.rect(rect, egui::CornerRadius::same(6), t.panel, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let swatch = egui::Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(sw, sw));
    if a < 255 {
        // The usual transparency checkerboard (content colours, not theme colours).
        let cell = sw / 4.0;
        for i in 0..4 {
            for j in 0..4 {
                let c = if (i + j) % 2 == 0 { Color32::WHITE } else { Color32::from_gray(0xcc) };
                p.rect_filled(egui::Rect::from_min_size(swatch.min + vec2(i as f32 * cell, j as f32 * cell), vec2(cell, cell)), 0.0, c);
            }
        }
    }
    p.rect_filled(swatch, 0.0, Color32::from_rgba_unmultiplied(r, g, b, a));
    p.rect_stroke(swatch, 0.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let x = swatch.right() + 10.0;
    p.galley(egui::pos2(x, swatch.top()), g1, t.text);
    p.galley(egui::pos2(x, swatch.bottom() - g2.size().y), g2, t.text_dim);
}

// ---------------------------------------------------------------- the widget

/// A mark in the gutter: an error (red) or a warning (amber) on a 1-based line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub line: usize,
    pub error: bool,
}

/// Lines the editor marks for the canvas: those of the selected object's source.
#[derive(Clone, Copy, Debug, Default)]
pub struct Decor<'a> {
    /// 1-based lines banded as linked to the selection: the first strongly (where it was drawn),
    /// the rest (the lines that called it) faintly.
    pub linked: &'a [usize],
    /// Scroll this line into view (the cursor stays).
    pub reveal: Option<usize>,
    /// How many objects each 1-based line drew: a count in the gutter, which selects them when
    /// clicked ([`EditorResponse::count_clicked`]).
    pub counts: Option<&'a std::collections::BTreeMap<u32, usize>>,
    /// The text is LaTeX (its colours and `%` comments), not Python.
    pub latex: bool,
    /// A message shown at the end of a 1-based line (a compile error's), in the error colour.
    pub note: Option<(usize, &'a str)>,
    /// Wrap lines longer than the editor is wide (else they run on and the editor scrolls sideways).
    pub wrap: bool,
}

/// What happened in the editor this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct EditorResponse {
    /// The text changed.
    pub changed: bool,
    /// ⌘↩ (run the script).
    pub run: bool,
    /// ⌘S (save the script).
    pub save: bool,
    /// The editor has the keyboard.
    pub focused: bool,
    /// The cursor's 1-based line and column.
    pub cursor: (usize, usize),
    /// The 1-based line under the pointer (over the code or its number).
    pub hovered_line: Option<usize>,
    /// The line whose gutter count was clicked.
    pub count_clicked: Option<usize>,
    /// The colour literal under the pointer (its RGBA), shown in a tooltip.
    pub hovered_color: Option<[u8; 4]>,
}

/// A gutter count as shown: `7`, `99+` past 99.
pub fn count_label(n: usize) -> String {
    if n > 99 { "99+".to_string() } else { n.to_string() }
}

/// The editor's text edit id (`id_salt` under `ui`'s id).
pub fn editor_id(ui: &Ui, id_salt: &str) -> egui::Id {
    ui.id().with(("code-editor", id_salt))
}

/// The colour job of `text`, cached per editor by the text's hash and the palette.
fn cached_job(ui: &Ui, id: egui::Id, text: &str, t: &Tokens, latex: bool, wrap_width: f32) -> Arc<LayoutJob> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    t.dark.hash(&mut h);
    latex.hash(&mut h);
    wrap_width.to_bits().hash(&mut h);
    let key = h.finish();
    let cache_id = id.with("layout-job");
    if let Some((k, job)) = ui.ctx().data(|d| d.get_temp::<(u64, Arc<LayoutJob>)>(cache_id))
        && k == key
    {
        return job;
    }
    let mut job = layout_job_in(text, t, latex);
    job.wrap.max_width = wrap_width;
    let job = Arc::new(job);
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, (key, job.clone())));
    job
}

/// Apply the code editor's keys to `text` before the text edit sees them (only while it has the
/// keyboard). Returns (changed, run, save).
fn handle_keys(ui: &Ui, id: egui::Id, text: &mut String, comment: char) -> (bool, bool, bool) {
    let ctx = ui.ctx();
    if !ctx.memory(|m| m.has_focus(id)) {
        return (false, false, false);
    }
    let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) else { return (false, false, false) };
    let (mut changed, mut run, mut save) = (false, false, false);
    let range = state.cursor.char_range().unwrap_or_else(|| CCursorRange::one(CCursor::new(text.chars().count())));
    let (mut start, mut end) = (range.primary.index.0.min(range.secondary.index.0), range.primary.index.0.max(range.secondary.index.0));
    let events = ctx.input(|i| i.events.clone());
    let mut keep = Vec::with_capacity(events.len());
    for e in events {
        let edit = match &e {
            egui::Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.alt => {
                Some(if modifiers.shift { dedent(text, start, end) } else { indent(text, start, end) })
            }
            egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.command => {
                run = true;
                None
            }
            egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none() || *modifiers == Modifiers::SHIFT => {
                Some(newline(text, start, end))
            }
            egui::Event::Key { key: Key::Slash, pressed: true, modifiers, .. } if modifiers.command && !modifiers.shift => {
                Some(toggle_comment_with(text, start, end, comment))
            }
            egui::Event::Key { key: Key::S, pressed: true, modifiers, .. } if modifiers.command && !modifiers.shift && !modifiers.alt => {
                save = true;
                None
            }
            // Their releases (and repeats) go with their presses.
            egui::Event::Key { key: Key::Tab | Key::Enter | Key::Slash, pressed: false, .. } => None,
            egui::Event::Key { key: Key::S, pressed: false, modifiers, .. } if modifiers.command => None,
            // The text a Tab or Enter also sends.
            egui::Event::Text(s) if s == "\t" || s == "\n" || s == "\r" => None,
            _ => {
                keep.push(e);
                continue;
            }
        };
        if let Some(ed) = edit
            && (ed.text != *text || ed.start != start || ed.end != end)
        {
            changed |= ed.text != *text;
            *text = ed.text;
            (start, end) = (ed.start, ed.end);
            // A selection keeps its direction; a cursor stays one.
            let r = if start == end { CCursorRange::one(CCursor::new(start)) } else { CCursorRange::two(CCursor::new(start), CCursor::new(end)) };
            state.cursor.set_char_range(Some(r));
        }
    }
    ctx.input_mut(|i| i.events = keep);
    state.store(ctx, id);
    (changed, run, save)
}

/// The code editor, filling the space `ui` has. `markers` mark lines in the gutter; `goto` puts
/// the cursor at the start of a 1-based line and scrolls it into view (giving the editor the
/// keyboard when its flag is set).
pub fn show(ui: &mut Ui, id_salt: &str, text: &mut String, markers: &[Marker], goto: Option<(usize, bool)>, decor: &Decor) -> EditorResponse {
    let t = Tokens::get(ui.ctx());
    let id = editor_id(ui, id_salt);
    let (changed_by_keys, run, save) = handle_keys(ui, id, text, if decor.latex { '%' } else { '#' });
    if let Some((line, focus)) = goto {
        let at = line_start(text, line);
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
        state.store(ui.ctx(), id);
        if focus {
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
    let outer = ui.available_rect_before_wrap();
    ui.painter().rect_filled(outer, 0.0, t.code_bg);
    let lines = text.split('\n').count().max(1);
    let digits = lines.to_string().len().max(2);
    let char_w = ui.fonts_mut(|f| f.glyph_width(&theme::mono(FONT_SIZE), '0'));
    // Counts of objects drawn take a column of their own on the gutter's left.
    let counts = decor.counts.filter(|c| !c.is_empty());
    let count_w = counts.map_or(0.0, |c| {
        let widest = c.values().map(|n| count_label(*n).len()).max().unwrap_or(1);
        (widest as f32 * char_w * 0.85 + 14.0).round()
    });
    let gutter_w = (digits as f32 * char_w + 30.0 + count_w).round();
    let margin = egui::Margin { left: 10, right: 24, top: 8, bottom: 40 };
    // The code's width (no wrapping): the text edit is at least as wide, inside a horizontal scroll.
    // Wrapping: rows break at the view's width, and only the vertical scroll is left.
    let wrap_width = if decor.wrap {
        (outer.width() - gutter_w - f32::from(margin.left) - f32::from(margin.right)).max(4.0 * char_w).floor()
    } else {
        f32::INFINITY
    };
    let job = cached_job(ui, id, text, &t, decor.latex, wrap_width);
    let galley = ui.fonts_mut(|f| f.layout_job((*job).clone()));
    let mut response = EditorResponse { run, save, changed: changed_by_keys, ..Default::default() };
    let cursor_line =
        egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range()).map_or(1, |r| line_of(text, r.primary.index.0));
    let focused = ui.memory(|m| m.has_focus(id));
    egui::ScrollArea::new([!decor.wrap, true]).id_salt(id.with("scroll")).auto_shrink([false, false]).show(ui, |ui| {
        let view = ui.clip_rect();
        let width = (galley.size().x + f32::from(margin.left) + f32::from(margin.right)).max(outer.width() - gutter_w);
        let height = (galley.size().y + f32::from(margin.top) + f32::from(margin.bottom)).max(outer.height());
        let top_left = ui.cursor().min;
        // The current line's band and error lines' tint go under the text: placeholders now.
        let under = ui.painter().add(egui::Shape::Noop);
        let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
            let job = cached_job(ui, id, buf.as_str(), &Tokens::get(ui.ctx()), decor.latex, wrap_width);
            ui.fonts_mut(|f| f.layout_job((*job).clone()))
        };
        let out = ui
            .horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(gutter_w);
                egui::TextEdit::multiline(text)
                    .id(id)
                    .font(theme::mono(FONT_SIZE))
                    .frame(egui::Frame::NONE.inner_margin(margin))
                    .lock_focus(true)
                    .min_size(vec2(width, height))
                    .desired_width(width)
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner;
        response.changed |= out.response.changed();
        response.focused = out.response.has_focus();
        let galley = &out.galley;
        let origin = out.galley_pos;
        let row_rect = |row: &egui::epaint::text::PlacedRow| row.rect().translate(origin.to_vec2());
        let full = |r: egui::Rect| egui::Rect::from_x_y_ranges(view.left()..=view.right().max(top_left.x + gutter_w + width), r.y_range());
        // Under the text: error and warning lines tinted, the current line banded.
        let mut under_shapes = vec![];
        let mut line = 1;
        for row in &galley.rows {
            let r = full(row_rect(row));
            if let Some(m) = markers.iter().find(|m| m.line == line) {
                let c = if m.error { t.error } else { t.warning };
                under_shapes.push(egui::Shape::rect_filled(r, 0.0, c.gamma_multiply(if t.dark { 0.16 } else { 0.09 })));
            } else if let Some(k) = decor.linked.iter().position(|l| *l == line) {
                let strength = if k == 0 { 0.22 } else { 0.09 };
                under_shapes.push(egui::Shape::rect_filled(r, 0.0, t.accent.gamma_multiply(if t.dark { strength * 1.4 } else { strength })));
            } else if line == cursor_line && focused {
                under_shapes.push(egui::Shape::rect_filled(r, 0.0, t.code_line));
            }
            if row.ends_with_newline {
                line += 1;
            }
        }
        ui.painter().set(under, egui::Shape::Vec(under_shapes));
        // The gutter stays at the left edge of the view as the code scrolls under it.
        let gutter = egui::Rect::from_min_max(
            egui::pos2(view.left(), top_left.y.min(view.top())),
            egui::pos2(view.left() + gutter_w, view.bottom().max(top_left.y + height)),
        );
        let painter = ui.painter_at(view);
        painter.rect_filled(gutter, 0.0, t.code_gutter);
        painter.line_segment([gutter.right_top() + vec2(-0.5, 0.0), gutter.right_bottom() + vec2(-0.5, 0.0)], Stroke::new(1.0, t.divider));
        // A note at the end of its line (past the text, inside the view).
        if let Some((note_line, note)) = decor.note {
            let mut line = 1;
            for row in &galley.rows {
                if line == note_line {
                    let r = row_rect(row);
                    let x = (r.right() + 24.0).max(gutter.right() + 40.0);
                    let galley = painter.layout_no_wrap(format!("\u{2190} {note}"), theme::mono(11.0), t.error);
                    let pill =
                        egui::Rect::from_min_size(egui::pos2(x - 6.0, r.center().y - galley.size().y / 2.0 - 2.0), galley.size() + vec2(12.0, 4.0));
                    painter.rect_filled(pill, egui::CornerRadius::same(3), t.error.gamma_multiply(if t.dark { 0.18 } else { 0.10 }));
                    painter.galley(pill.min + vec2(6.0, 2.0), galley, t.error);
                    break;
                }
                if row.ends_with_newline {
                    line += 1;
                }
            }
        }
        let mut line = 1;
        for (n, row) in galley.rows.iter().enumerate() {
            let starts_line = n == 0 || galley.rows.get(n - 1).is_some_and(|r| r.ends_with_newline);
            if starts_line {
                let r = row_rect(row);
                if r.bottom() >= view.top() && r.top() <= view.bottom() {
                    let marker = markers.iter().find(|m| m.line == line);
                    let color = match marker {
                        Some(m) if m.error => t.error,
                        Some(_) => t.warning,
                        None if line == cursor_line && focused => t.text_strong,
                        None => t.text_dim,
                    };
                    painter.text(
                        egui::pos2(gutter.right() - 12.0, r.center().y),
                        egui::Align2::RIGHT_CENTER,
                        line.to_string(),
                        theme::mono(11.5),
                        color,
                    );
                    if let Some(m) = marker {
                        let bar = egui::Rect::from_min_size(egui::pos2(gutter.left() + 4.0, r.top() + 3.0), vec2(3.0, r.height() - 6.0));
                        painter.rect_filled(bar, egui::CornerRadius::same(2), if m.error { t.error } else { t.warning });
                    } else if decor.linked.first() == Some(&line) {
                        let bar = egui::Rect::from_min_size(egui::pos2(gutter.left() + 4.0, r.top() + 3.0), vec2(3.0, r.height() - 6.0));
                        painter.rect_filled(bar, egui::CornerRadius::same(2), t.accent);
                    }
                    if let Some(n) = counts.and_then(|c| u32::try_from(line).ok().and_then(|l| c.get(&l))) {
                        let label = count_label(*n);
                        let galley = painter.layout_no_wrap(label, theme::mono(10.0), t.accent_strong);
                        let pill = egui::Rect::from_min_size(
                            egui::pos2(gutter.left() + 9.0, r.center().y - galley.size().y / 2.0 - 1.0),
                            galley.size() + vec2(6.0, 2.0),
                        );
                        let tip = if *n == 1 {
                            tl!("1 object drawn here: click to select it").to_string()
                        } else {
                            crate::i18n::fmt(tl!("{n} objects drawn here: click to select them"), &[("n", &n.to_string())])
                        };
                        let resp = ui.interact(pill.expand(2.0), id.with(("gutter-count", line)), Sense::click()).on_hover_text(tip);
                        let fill = if resp.hovered() { t.accent.gamma_multiply(0.35) } else { t.accent.gamma_multiply(0.16) };
                        painter.rect_filled(pill, egui::CornerRadius::same(3), fill);
                        painter.galley(pill.min + vec2(3.0, 1.0), galley, t.accent_strong);
                        if resp.clicked() {
                            response.count_clicked = Some(line);
                        }
                    }
                }
            }
            if row.ends_with_newline {
                line += 1;
            }
        }
        if let Some(pos) = ui.ctx().pointer_hover_pos().filter(|p| view.contains(*p) && ui.rect_contains_pointer(view)) {
            let mut line = 1;
            for row in &galley.rows {
                let r = row_rect(row);
                if pos.y >= r.top() && pos.y < r.bottom() {
                    response.hovered_line = Some(line);
                    // A colour literal under the pointer: only this line is read.
                    if pos.x >= r.left() && pos.x <= r.right() {
                        let ch = galley.cursor_from_pos(pos - origin).index.0;
                        let hit = color_at(text, ch).or_else(|| ch.checked_sub(1).and_then(|c| color_at(text, c)));
                        if let Some((_, rgba)) = hit {
                            response.hovered_color = Some(rgba);
                            color_tooltip(ui.ctx(), id, pos, rgba, &t);
                        }
                    }
                    break;
                }
                if row.ends_with_newline {
                    line += 1;
                }
            }
        }
        if let Some(line) = goto.map(|g| g.0).or(decor.reveal) {
            let row = galley.rows.iter().scan(1usize, |l, r| {
                let this = *l;
                if r.ends_with_newline {
                    *l += 1;
                }
                Some((this, r))
            });
            if let Some((_, r)) = row.filter(|(l, _)| *l == line).last() {
                // The line's start: a long line doesn't scroll the code sideways.
                let rr = row_rect(r);
                let start = egui::Rect::from_min_size(egui::pos2(top_left.x, rr.top()), vec2(1.0, rr.height()));
                ui.scroll_to_rect(start.expand2(vec2(0.0, LINE_HEIGHT)), Some(egui::Align::Center));
            }
        }
        response.cursor = out.cursor_range.map_or((cursor_line, 1), |r| {
            let at = r.primary.index.0;
            let line = line_of(text, at);
            (line, at - line_start(text, line) + 1)
        });
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<(&str, Tok)> {
        tokenize(src).into_iter().filter(|(r, k)| *k != Tok::Plain || !src[r.clone()].trim().is_empty()).map(|(r, k)| (src[r].trim(), k)).collect()
    }

    #[test]
    fn tokens_cover_the_text_without_gaps() {
        let src = "def f(x):\n    return x  # done\n";
        let toks = tokenize(src);
        let mut at = 0;
        for (r, _) in &toks {
            assert_eq!(r.start, at);
            at = r.end;
        }
        assert_eq!(at, src.len());
    }

    #[test]
    fn keywords_names_and_definitions() {
        let k = kinds("def wave(t):\n    return np.sin(t)\nclass Shape:\n    pass\n");
        assert!(k.contains(&("def", Tok::Keyword)));
        assert!(k.contains(&("wave", Tok::Definition)));
        assert!(k.contains(&("return", Tok::Keyword)));
        assert!(k.contains(&("sin", Tok::Call)));
        assert!(k.contains(&("class", Tok::Keyword)));
        assert!(k.contains(&("Shape", Tok::Definition)));
        assert!(k.contains(&("t", Tok::Plain)));
        let k = kinds("print(len(xs), None, True)");
        assert!(k.contains(&("print", Tok::Builtin)) && k.contains(&("len", Tok::Builtin)));
        assert!(k.contains(&("None", Tok::Constant)) && k.contains(&("True", Tok::Constant)));
        // A keyword inside a name is a name.
        assert!(kinds("define = 1").contains(&("define", Tok::Plain)));
    }

    #[test]
    fn strings_in_every_style() {
        assert_eq!(kinds("'a' \"b\""), [("'a'", Tok::Str), ("\"b\"", Tok::Str)]);
        assert_eq!(kinds(r#"r"\d+" b'\x00'"#), [(r#"r"\d+""#, Tok::Str), (r"b'\x00'", Tok::Str)]);
        // An escaped quote doesn't end the string.
        assert_eq!(kinds(r#""say \"hi\"" x"#), [(r#""say \"hi\"""#, Tok::Str), ("x", Tok::Plain)]);
        // Triple-quoted strings run over lines.
        let k = kinds("s = \"\"\"one\ntwo 'x' \"\"\"\ny = 1");
        assert!(k.contains(&("\"\"\"one\ntwo 'x' \"\"\"", Tok::Str)), "{k:?}");
        assert!(k.contains(&("y", Tok::Plain)) && k.contains(&("1", Tok::Number)));
        // An unterminated one-line string stops at the end of its line.
        let k = kinds("s = 'open\nx = 2");
        assert!(k.contains(&("'open", Tok::Str)) && k.contains(&("x", Tok::Plain)), "{k:?}");
        // A name ending in a prefix letter isn't a prefix.
        assert!(kinds("buffer'x'").contains(&("buffer", Tok::Plain)));
    }

    #[test]
    fn f_strings_colour_their_fields_as_code() {
        let k = kinds(r#"f"t = {k / 24:.2f} {{lit}}""#);
        assert_eq!(k.first(), Some(&("f\"t = {", Tok::Str)));
        assert!(k.contains(&("k", Tok::Plain)) && k.contains(&("24", Tok::Number)), "{k:?}");
        assert!(k.contains(&(":.2f} {{lit}}\"", Tok::Str)), "{k:?}");
        let k = kinds(r#"rf"$\alpha = {len(xs)}$""#);
        assert!(k.contains(&("len", Tok::Builtin)), "{k:?}");
    }

    #[test]
    fn numbers_comments_and_decorators() {
        let k = kinds("x = 1.5e-3 + 0x1F + .5 + 10_000  # note\n@sx.cache\ndef f(): a @ b");
        for n in ["1.5e-3", "0x1F", ".5", "10_000"] {
            assert!(k.contains(&(n, Tok::Number)), "{n}: {k:?}");
        }
        assert!(k.contains(&("# note", Tok::Comment)));
        assert!(k.contains(&("@sx.cache", Tok::Decorator)));
        // `@` as matrix multiplication isn't a decorator.
        assert!(k.contains(&("@", Tok::Punct)), "{k:?}");
    }

    #[test]
    fn the_layout_job_uses_the_palette() {
        let t = Tokens::paper();
        let job = layout_job("def f():\n    # c\n    return 'x'", &t);
        let colour_of = |s: &str| {
            let at = job.text.find(s).unwrap();
            job.sections
                .iter()
                .find(|x| (x.byte_range.start.0..x.byte_range.end.0).contains(&at))
                .map(|x| (x.format.color, x.format.italics))
                .unwrap()
        };
        assert_eq!(colour_of("def"), (t.syn_keyword, false));
        assert_eq!(colour_of("f()"), (t.syn_function, false));
        assert_eq!(colour_of("# c"), (t.syn_comment, true));
        assert_eq!(colour_of("'x'"), (t.syn_string, false));
        assert!(job.wrap.max_width.is_infinite(), "long lines scroll instead of wrapping");
        assert_eq!(layout_job("", &t).sections.len(), 1);
    }

    #[test]
    fn tab_indents_and_shift_tab_dedents() {
        // A cursor: spaces to the next multiple of four.
        assert_eq!(indent("x", 0, 0), Edited { text: "    x".into(), start: 4, end: 4 });
        assert_eq!(indent("ab", 2, 2), Edited { text: "ab  ".into(), start: 4, end: 4 });
        // A selection over lines indents each line and keeps the selection on them.
        let e = indent("a\nb\n\nc", 0, 6);
        assert_eq!(e.text, "    a\n    b\n\n    c");
        assert_eq!((e.start, e.end), (4, 18));
        let e = dedent(&e.text, e.start, e.end);
        assert_eq!(e.text, "a\nb\n\nc");
        assert_eq!((e.start, e.end), (0, 6));
        // Shift+Tab on a cursor dedents its line, at most four spaces.
        let e = dedent("x\n      y", 8, 8);
        assert_eq!(e.text, "x\n  y");
        assert_eq!(e.start, 4);
        assert_eq!(dedent("  y", 0, 0).text, "y");
        // A selection ending at the start of a line leaves that line alone.
        assert_eq!(indent("a\nb\nc", 0, 4).text, "    a\n    b\nc");
    }

    #[test]
    fn enter_keeps_the_indentation() {
        assert_eq!(newline("    x = 1", 9, 9), Edited { text: "    x = 1\n    ".into(), start: 14, end: 14 });
        // One level more after a colon (a comment after it doesn't count)…
        assert_eq!(newline("def f():  # go", 14, 14).text, "def f():  # go\n    ");
        assert_eq!(newline("    if x:", 9, 9).text, "    if x:\n        ");
        // … one less after return.
        assert_eq!(newline("        return x", 16, 16).text, "        return x\n    ");
        // Inside a line: the rest moves down with the indentation in front of it.
        let e = newline("    a(b, c)", 9, 9);
        assert_eq!(e.text, "    a(b, \n    c)");
        assert_eq!(e.start, 14);
        // A selection is replaced.
        assert_eq!(newline("abc", 1, 2).text, "a\nc");
        // Non-ASCII text before the cursor.
        assert_eq!(newline("é:", 2, 2), Edited { text: "é:\n    ".into(), start: 7, end: 7 });
    }

    #[test]
    fn command_slash_toggles_comments() {
        let e = toggle_comment("    a = 1\n    b = 2\nc", 0, 14);
        assert_eq!(e.text, "    # a = 1\n    # b = 2\nc");
        let back = toggle_comment(&e.text, 0, 16);
        assert_eq!(back.text, "    a = 1\n    b = 2\nc");
        // Mixed lines comment out (at the common indentation); blank lines stay as they are.
        assert_eq!(toggle_comment("x\n\n  # y", 0, 7).text, "# x\n\n#   # y");
        // The cursor follows its text.
        let e = toggle_comment("abc", 1, 1);
        assert_eq!((e.text.as_str(), e.start), ("# abc", 3));
        let e = toggle_comment("#abc", 2, 2);
        assert_eq!((e.text.as_str(), e.start), ("abc", 1));
        assert_eq!(toggle_comment("", 0, 0).text, "");
    }

    #[test]
    fn hovering_a_colour_literal_reports_it() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        let mut text = "x = 1\nink = \"#3b5bdb\"".to_string();
        let mut found = vec![];
        let mut frame = |pos: egui::Pos2| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(500.0, 300.0))),
                events: vec![egui::Event::PointerMoved(pos)],
                ..Default::default()
            };
            let mut r = EditorResponse::default();
            let mut out = ctx.run_ui(raw, |ui| r = show(ui, "t", &mut text, &[], None, &Decor::default()));
            out.textures_delta.clear();
            r
        };
        // Sweep the second line: the literal (and only it) shows a colour.
        for x in (0..400).step_by(3) {
            let r = frame(egui::pos2(x as f32, 8.0 + LINE_HEIGHT * 1.5));
            if r.hovered_line == Some(2) {
                found.push(r.hovered_color);
            }
        }
        assert!(found.contains(&Some([0x3b, 0x5b, 0xdb, 255])), "{found:?}");
        assert!(found.contains(&None), "not over the literal: no colour");
        let r = frame(egui::pos2(120.0, 8.0 + LINE_HEIGHT * 0.5));
        assert_eq!(r.hovered_color, None, "line 1 has no colour");
    }

    /// With wrapping on, a long line breaks into rows inside the editor's width and the next line's
    /// number sits by its first row; off, the line runs on in one row.
    #[test]
    fn long_lines_wrap_when_asked() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        let code = format!("x = '{}'\ny = 2", "long ".repeat(60));
        let frame = |wrap: bool| {
            let mut text = code.clone();
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(420.0, 300.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                show(ui, "wrap", &mut text, &[], None, &Decor { wrap, ..Default::default() });
            });
            out.textures_delta.clear();
            let mut texts = vec![];
            fn walk(s: &egui::Shape, v: &mut Vec<(String, egui::Rect, usize)>) {
                match s {
                    egui::Shape::Text(t) => v.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), t.galley.rows.len())),
                    egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
            texts
        };
        for _ in 0..2 {
            frame(true);
        }
        let wrapped = frame(true);
        let code_shape = wrapped.iter().find(|t| t.0 == code).expect("the code");
        assert!(code_shape.2 > 3, "the long line wraps: {} rows", code_shape.2);
        assert!(code_shape.1.right() <= 420.0 + 0.5, "inside the editor: {:?}", code_shape.1);
        let two = wrapped.iter().find(|t| t.0 == "2").expect("line 2's number");
        assert!(two.1.top() > code_shape.1.top() + 3.0 * LINE_HEIGHT, "line 2 is numbered under the wrapped rows");
        let ran_on = frame(false);
        let code_shape = ran_on.iter().find(|t| t.0 == code).expect("the code");
        assert_eq!(code_shape.2, 2, "one row per line");
    }

    #[test]
    fn colour_literals_are_found_where_the_pointer_is() {
        let src = "a = \"#3b5bdb\"\nb = sx.color('ink', '#3b5')  # c #3b5bdbcc\nd = '#0f08'";
        let at = |needle: &str, off: usize| src.find(needle).map(|b| src[..b].chars().count() + off).unwrap();
        assert_eq!(color_at(src, at("#3b5bdb", 0)).map(|c| c.1), Some([0x3b, 0x5b, 0xdb, 255]));
        assert_eq!(color_at(src, at("#3b5bdb", 6)).map(|c| c.0), Some(at("#3b5bdb", 0)..at("#3b5bdb", 7)));
        assert_eq!(color_at(src, at("#3b5'", 2)).map(|c| c.1), Some([0x33, 0xbb, 0x55, 255]));
        assert_eq!(color_at(src, at("#3b5bdbcc", 3)).map(|c| c.1), Some([0x3b, 0x5b, 0xdb, 0xcc]));
        assert_eq!(color_at(src, at("#0f08", 1)).map(|c| c.1), Some([0, 0xff, 0, 0x88]));
        // Not on one, or not one.
        assert_eq!(color_at(src, at("a = ", 0)), None);
        assert_eq!(color_at(src, at("# c", 0)), None, "a comment's #");
        for bad in ["#12", "#12345", "#1234567", "#123456789", "#ggg", "a#fff", "#fffx", "#fff_", "#"] {
            assert_eq!(color_at(bad, bad.chars().count() - 1), None, "{bad}");
        }
        assert_eq!(color_at("x = #fff;", 5).map(|c| c.1), Some([255, 255, 255, 255]), "outside strings too");
        assert_eq!(color_at("é = '#abc'", 6).map(|c| c.0), Some(5..9), "character offsets past non-ASCII text");
        assert_eq!(color_at("", 0), None);
        assert_eq!(color_at("#fff", 99), None);
        assert_eq!(parse_hex("FFF"), Some([255, 255, 255, 255]));
        assert_eq!(parse_hex("12345"), None);
    }

    #[test]
    fn lines_and_their_starts() {
        let s = "a\nbc\n\nd";
        assert_eq!((line_of(s, 0), line_of(s, 2), line_of(s, 5), line_of(s, 6)), (1, 2, 3, 4));
        assert_eq!((line_start(s, 1), line_start(s, 2), line_start(s, 4), line_start(s, 9)), (0, 2, 6, 7));
    }

    proptest::proptest! {
        /// Looking for a colour literal anywhere in any text never panics.
        #[test]
        fn colour_lookup_never_panics(src in "[ #a-f0-9\\né'x]{0,40}", ch in 0usize..50) {
            let _ = color_at(&src, ch);
        }

        /// Arbitrary text and selections never panic, the tokens tile the text, and the edits keep
        /// the selection inside it.
        #[test]
        fn editing_never_panics(src in "[ \\t\\na-z:#'\"fbr{}()@.0-9\\\\é]{0,80}", a in 0usize..90, b in 0usize..90) {
            let toks = tokenize(&src);
            let mut at = 0;
            for (r, _) in &toks {
                proptest::prop_assert_eq!(r.start, at);
                proptest::prop_assert!(src.is_char_boundary(r.end));
                at = r.end;
            }
            proptest::prop_assert_eq!(at, src.len());
            let n = src.chars().count();
            let (s, e) = (a.min(b).min(n), a.max(b).min(n));
            for ed in [indent(&src, s, e), dedent(&src, s, e), newline(&src, s, e), toggle_comment(&src, s, e)] {
                let len = ed.text.chars().count();
                proptest::prop_assert!(ed.start <= ed.end && ed.end <= len, "{:?}", ed);
            }
        }
    }
}

#[cfg(test)]
mod latex_tests {
    use super::*;

    #[test]
    fn latex_is_coloured_by_commands_math_and_comments() {
        let src = "\\begin{frame}{Title} 50\\% $x^2 \\le y$ % note\nnext ü";
        let toks = tokenize_latex(src);
        let kinds: Vec<(&str, Tok)> = toks.iter().map(|(r, k)| (&src[r.clone()], *k)).collect();
        assert_eq!(kinds[0], ("\\begin", Tok::Keyword));
        assert!(kinds.contains(&("\\%", Tok::Keyword)), "{kinds:?}");
        assert!(kinds.contains(&("\\le", Tok::Builtin)), "a command in math: {kinds:?}");
        assert!(kinds.contains(&("x^2 ", Tok::Str)), "math: {kinds:?}");
        assert!(kinds.contains(&("% note", Tok::Comment)), "{kinds:?}");
        // Contiguous and covering the text.
        assert_eq!(toks.first().unwrap().0.start, 0);
        assert_eq!(toks.last().unwrap().0.end, src.len());
        assert!(toks.windows(2).all(|w| w[0].0.end == w[1].0.start));
        assert!(tokenize_latex("\\").len() == 1 && tokenize_latex("").is_empty());
    }
}
