//! Edits to the deck's LaTeX that the Deck view makes itself: a frame's speaker notes and the
//! order of the frames. Both stay in the source, so the deck builds the same without the app.
//!
//! Notes are Beamer's own `\note{…}` inside the frame, written as plain text: the characters TeX
//! treats specially are escaped (`50\%`, `\&`, `\_` …) and each line ends in `\par`. Reading undoes
//! exactly that, so what the notes strip shows is what was typed; other TeX in a note written by
//! hand is shown as it is written. A frame keeps its notes when it moves, and the notes print
//! with `deck build --only notes` (Beamer's `show notes`).
//!
//! Moving a frame moves its lines, from the line of its `\begin{frame}` to the line of its
//! `\end{frame}`, to before (or after) another frame's lines, in the same file or another one the
//! deck `\input`s.

use std::ops::Range;

/// The byte range of each line of `text`, its line break included (1-based line `n` is `[n - 1]`).
fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut at = 0;
    for l in text.split_inclusive('\n') {
        out.push(at..at + l.len());
        at += l.len();
    }
    out
}

/// The bytes of 1-based lines `first..=last` of `text` (line breaks included).
fn lines_span(text: &str, first: usize, last: usize) -> Option<Range<usize>> {
    let r = line_ranges(text);
    if first == 0 || last < first || last > r.len() {
        return None;
    }
    Some(r[first - 1].start..r[last - 1].end)
}

/// Past a comment from `%` at `i`: the index of its line break (or the end).
fn skip_comment(b: &[u8], i: usize) -> usize {
    b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |p| i + p)
}

/// The index just past the `}` closing the `{` at `open` (escapes and comments skipped).
fn close_brace(b: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'%' => i = skip_comment(b, i),
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// A `\note` in a frame's source: the whole call and its text (between the braces).
#[derive(Clone, Debug, PartialEq)]
struct NoteCall {
    call: Range<usize>,
    body: Range<usize>,
}

/// The `\note…{…}` calls in `text` outside comments (`\note<2>{…}` and `\note[item]{…}` too).
fn note_calls(text: &str) -> Vec<NoteCall> {
    let b = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => i = skip_comment(b, i),
            b'\\' if b[i + 1..].starts_with(b"note") && !b.get(i + 5).is_some_and(u8::is_ascii_alphabetic) => {
                let mut j = i + 5;
                loop {
                    while b.get(j).is_some_and(u8::is_ascii_whitespace) {
                        j += 1;
                    }
                    let close = match b.get(j) {
                        Some(b'<') => b'>',
                        Some(b'[') => b']',
                        _ => break,
                    };
                    match b[j..].iter().position(|&c| c == close) {
                        Some(p) => j += p + 1,
                        None => break,
                    }
                }
                if b.get(j) == Some(&b'{')
                    && let Some(end) = close_brace(b, j)
                {
                    out.push(NoteCall { call: i..end, body: j + 1..end - 1 });
                    i = end;
                    continue;
                }
                i += 5;
            }
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    out
}

/// What `\X` (and an empty `{}` after it) stands for in a note written by [`escape`].
const ESCAPES: [(&str, char); 13] = [
    ("\\textbackslash{}", '\\'),
    ("\\textbackslash", '\\'),
    ("\\textasciicircum{}", '^'),
    ("\\textasciitilde{}", '~'),
    ("\\^{}", '^'),
    ("\\~{}", '~'),
    ("\\{", '{'),
    ("\\}", '}'),
    ("\\%", '%'),
    ("\\&", '&'),
    ("\\#", '#'),
    ("\\$", '$'),
    ("\\_", '_'),
];

/// Plain text as the body of a `\note{…}`: TeX's special characters escaped, each line ending in
/// `\par` (an empty line stays one).
pub fn escape(notes: &str) -> String {
    let notes = notes.replace("\r\n", "\n").replace('\r', "\n");
    let notes = notes.trim();
    let mut out = String::with_capacity(notes.len() + 16);
    if notes.is_empty() {
        return out;
    }
    for (i, line) in notes.split('\n').enumerate() {
        if i > 0 {
            out.push_str("\\par\n");
        }
        for c in line.trim_end().chars() {
            match c {
                '\\' => out.push_str("\\textbackslash{}"),
                '^' => out.push_str("\\^{}"),
                '~' => out.push_str("\\~{}"),
                '{' | '}' | '%' | '&' | '#' | '$' | '_' => {
                    out.push('\\');
                    out.push(c);
                }
                c => out.push(c),
            }
        }
    }
    out
}

/// A note's body as the text it was typed as (the reverse of [`escape`]); a line break in the
/// source is a space, as for TeX, an empty line or `\\` a new line.
pub fn unescape(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(c) = rest.chars().next() {
        if c == '\\' {
            if let Some((tex, ch)) = ESCAPES.iter().find(|(t, _)| rest.starts_with(t)) {
                out.push(*ch);
                rest = &rest[tex.len()..];
                continue;
            }
            // `\par` as written, the next line as it is; `\\` written by hand, its indent dropped
            if let Some(r) = rest.strip_prefix("\\par").filter(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic())) {
                out.push('\n');
                rest = r.strip_prefix('\n').unwrap_or(r);
                continue;
            }
            if let Some(r) = rest.strip_prefix("\\\\") {
                out.push('\n');
                rest = r.trim_start_matches([' ', '\t']);
                rest = rest.strip_prefix('\n').unwrap_or(rest).trim_start_matches([' ', '\t']);
                continue;
            }
        }
        if c == '\n' {
            // a blank line is a new paragraph, a single line break a space
            let after = rest[1..].trim_start_matches([' ', '\t']);
            if let Some(next) = after.strip_prefix('\n') {
                out.push('\n');
                rest = next.trim_start_matches([' ', '\t']);
            } else {
                if !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
                rest = after;
            }
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out.trim().to_string()
}

/// The speaker notes in a frame's source (its `\note`s, an empty line between two).
pub fn notes_of(frame: &str) -> String {
    let parts: Vec<String> = note_calls(frame).iter().map(|n| unescape(&frame[n.body.clone()])).filter(|t| !t.is_empty()).collect();
    parts.join("\n\n")
}

/// The position of the last `\end{frame}` in `text` outside comments.
fn last_end_frame(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut last = None;
    while i < b.len() {
        match b[i] {
            b'%' => i = skip_comment(b, i),
            b'\\' if b[i..].starts_with(b"\\end{frame}") => {
                last = Some(i);
                i += "\\end{frame}".len();
            }
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    last
}

fn gone() -> String {
    tl!("The slide's lines are not in its file any more: rebuild the deck").to_string()
}

/// `file` with the notes of the frame on 1-based lines `first..=last` set to `notes` (blank: its
/// `\note`s removed). The `\note` goes on its own line just before `\end{frame}`.
pub fn set_notes(file: &str, first: usize, last: usize, notes: &str) -> Result<String, String> {
    let span = lines_span(file, first, last).ok_or_else(gone)?;
    let block = &file[span.clone()];
    let opening = block.split_inclusive('\n').next().unwrap_or_default();
    if !opening.contains("\\begin{frame}") {
        return Err(tl!("Notes go on slides made with \\begin{frame}").to_string());
    }
    // Remove the notes there are (with their line when they had one to themselves).
    let mut cut: Vec<Range<usize>> = vec![];
    for n in note_calls(block) {
        let ls = block[..n.call.start].rfind('\n').map_or(0, |p| p + 1);
        let le = block[n.call.end..].find('\n').map_or(block.len(), |p| n.call.end + p + 1);
        let alone = block[ls..n.call.start].trim().is_empty() && block[n.call.end..le].trim().is_empty();
        cut.push(if alone { ls..le } else { n.call.clone() });
    }
    let mut kept = String::with_capacity(block.len());
    let mut at = 0;
    for c in &cut {
        kept.push_str(&block[at..c.start.max(at)]);
        at = at.max(c.end);
    }
    kept.push_str(&block[at..]);
    let body = escape(notes);
    if !body.is_empty() {
        let end = last_end_frame(&kept).ok_or_else(|| tl!("The frame has no \\end{frame} on its lines").to_string())?;
        let ls = kept[..end].rfind('\n').map_or(0, |p| p + 1);
        let indent: String = kept[ls..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let call = format!("{indent}  \\note{{{body}}}\n");
        if kept[ls..end].trim().is_empty() {
            kept.insert_str(ls, &call);
        } else {
            kept.insert_str(end, &format!("\n{call}{indent}"));
        }
    }
    let mut out = String::with_capacity(file.len() + kept.len());
    out.push_str(&file[..span.start]);
    out.push_str(&kept);
    out.push_str(&file[span.end..]);
    Ok(out)
}

/// Whether the frame on lines `first..=last` of `file` can be moved as whole lines: it starts its
/// first line and nothing but a comment follows its `\end{frame}`.
pub fn movable(file: &str, first: usize, last: usize) -> Result<(), String> {
    let span = lines_span(file, first, last).ok_or_else(gone)?;
    let block = &file[span];
    let opening = block.split_inclusive('\n').next().unwrap_or_default().trim_start();
    let starts = ["\\begin{frame}", "\\frame", "\\tocframe", "\\section", "\\subsection", "\\closingslide", "\\thanksslide", "\\IfFileExists"];
    if !starts.iter().any(|t| opening.starts_with(t)) {
        return Err(tl!("The slide shares its first line with other source: move it in the source").to_string());
    }
    if opening.starts_with("\\begin{frame}") {
        let end = last_end_frame(block).ok_or_else(|| tl!("The frame has no \\end{frame} on its lines").to_string())?;
        let tail = block[end + "\\end{frame}".len()..].split('\n').next().unwrap_or_default().trim();
        if !tail.is_empty() && !tail.starts_with('%') {
            return Err(tl!("The slide shares its last line with other source: move it in the source").to_string());
        }
    }
    Ok(())
}

/// `text` without 1-based lines `first..=last`, and those lines (ending in a line break).
pub fn cut_lines(text: &str, first: usize, last: usize) -> Option<(String, String)> {
    let span = lines_span(text, first, last)?;
    let mut block = text[span.clone()].to_string();
    if !block.ends_with('\n') {
        block.push('\n');
    }
    let mut rest = String::with_capacity(text.len());
    rest.push_str(&text[..span.start]);
    rest.push_str(&text[span.end..]);
    Some((rest, block))
}

/// `text` with `block` (whole lines) put before its 1-based line `line` (one past the last: at
/// the end).
pub fn insert_lines(text: &str, line: usize, block: &str) -> Option<String> {
    let r = line_ranges(text);
    if line == 0 || line > r.len() + 1 {
        return None;
    }
    let at = r.get(line - 1).map_or(text.len(), |x| x.start);
    let mut out = String::with_capacity(text.len() + block.len() + 1);
    out.push_str(&text[..at]);
    if at == text.len() && !text.is_empty() && !text.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(block);
    out.push_str(&text[at..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEX: &str = "\\begin{document}\n\\begin{frame}{One}\n  Hello\n\\end{frame}\n\\begin{frame}{Two} x \\end{frame}\n  \\begin{frame}{Three}\n  \\note{old 50\\% note}\n  y\n  \\end{frame} % last\n\\end{document}\n";

    #[test]
    fn plain_text_survives_the_round_trip() {
        for s in ["", "One line", "50% of {x}_1 & #2 costs $3 ~ ^ \\ done", "First\nSecond\n\nAfter a gap", "Ünïcode — “quotes” ✓"] {
            let e = escape(s);
            assert!(!e.contains('\n') || e.contains("\\par\n"), "{e}");
            assert_eq!(unescape(&e), s, "{e}");
            assert_eq!(close_brace(format!("{{{e}}}").as_bytes(), 0), Some(e.len() + 2), "balanced: {e}");
        }
        assert_eq!(unescape("Say $x^2$ here\\\\\n and\n  there"), "Say $x^2$ here\nand there", "hand-written TeX stays");
    }

    #[test]
    fn notes_are_read_from_the_frame() {
        assert_eq!(notes_of("\\begin{frame}\\note{A}\n% \\note{commented}\n\\note<2>[item]{B \\{b\\}}\\end{frame}"), "A\n\nB {b}");
        assert_eq!(notes_of("\\notefoo{x}"), "");
        assert_eq!(notes_of("\\note{unclosed"), "");
    }

    #[test]
    fn setting_notes_writes_one_note_before_the_end() {
        let t = set_notes(TEX, 2, 4, "Say hi\nthen 100%").unwrap();
        assert!(t.contains("  Hello\n  \\note{Say hi\\par\nthen 100\\%}\n\\end{frame}\n"), "{t}");
        assert_eq!(notes_of(&t[lines_span(&t, 2, 6).unwrap()]), "Say hi\nthen 100%");
        // replacing drops the old line, keeps the indentation and the comment after the end
        let t = set_notes(TEX, 6, 9, "new").unwrap();
        assert!(t.contains("  \\begin{frame}{Three}\n  y\n    \\note{new}\n  \\end{frame} % last\n"), "{t}");
        assert!(!t.contains("old"));
        // removing
        let t = set_notes(TEX, 6, 9, "  ").unwrap();
        assert!(t.contains("{Three}\n  y\n  \\end{frame}"), "{t}");
        // a frame on one line: the end goes on a line of its own
        let t = set_notes(TEX, 5, 5, "n").unwrap();
        assert!(t.contains("\\begin{frame}{Two} x \n  \\note{n}\n\\end{frame}\n"), "{t}");
        assert!(set_notes(TEX, 1, 1, "x").is_err(), "not a frame");
        assert!(set_notes(TEX, 9, 40, "x").is_err(), "past the end");
    }

    #[test]
    fn frames_move_as_whole_lines() {
        assert!(movable(TEX, 2, 4).is_ok());
        assert!(movable(TEX, 6, 9).is_ok(), "a comment after the end is fine");
        assert!(movable("a \\begin{frame}x\\end{frame}\n", 1, 1).is_err());
        assert!(movable("\\begin{frame}x\\end{frame} y\n", 1, 1).is_err());
        let (rest, block) = cut_lines(TEX, 2, 4).unwrap();
        assert_eq!(block, "\\begin{frame}{One}\n  Hello\n\\end{frame}\n");
        let moved = insert_lines(&rest, 7, &block).unwrap();
        let titles: Vec<&str> = moved.lines().filter(|l| l.contains("\\begin{frame}")).collect();
        assert_eq!(titles, ["\\begin{frame}{Two} x \\end{frame}", "  \\begin{frame}{Three}", "\\begin{frame}{One}"]);
        assert_eq!(moved.len(), TEX.len());
        assert_eq!(insert_lines("a", 2, "b\n").unwrap(), "a\nb\n");
        assert!(insert_lines("a\n", 3, "b\n").is_none());
    }
}
