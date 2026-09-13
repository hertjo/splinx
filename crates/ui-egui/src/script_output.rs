//! Finding the script lines a Python script's output points at: traceback frames
//! (`File "fig.py", line 7, in <module>`), the drawing package's errors
//! (`… failed at fig.py:12: …`) and its layout reports (`… (fig.py:42; fig.py:43)`).
//!
//! The output is untrusted text (anything a script prints): the parser never panics, caps what it
//! reads and returns byte ranges on char boundaries of the line.

use std::ops::Range;

/// A `file:line` reference in one output line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    pub file: String,
    /// 1-based.
    pub line: usize,
    /// Bytes of the output line to underline (the file and line as written).
    pub span: Range<usize>,
}

/// References a line holds at most (a line of junk can't make a long list).
const MAX_REFS: usize = 16;
/// Lines longer than this are scanned only this far.
const MAX_SCAN: usize = 4096;
/// Line numbers have at most this many digits.
const MAX_DIGITS: usize = 9;

/// Every reference in `line`, in order.
pub fn refs(line: &str) -> Vec<FileRef> {
    let end = (0..=line.len().min(MAX_SCAN)).rev().find(|i| line.is_char_boundary(*i)).unwrap_or(0);
    let line = line.get(..end).unwrap_or("");
    let mut out = vec![];
    traceback(line, &mut out);
    failed_at(line, &mut out);
    parenthesized(line, &mut out);
    out.sort_by_key(|r| r.span.start);
    out.dedup_by(|a, b| a.span.start < b.span.end);
    out.truncate(MAX_REFS);
    out
}

/// The digits starting at byte `at` of `s`, as a line number (none: no digits, too many, or 0).
fn line_number(s: &str, at: usize) -> Option<(usize, usize)> {
    let digits = s.get(at..)?.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > MAX_DIGITS {
        return None;
    }
    let n: usize = s.get(at..at + digits)?.parse().ok()?;
    (n > 0).then_some((n, at + digits))
}

/// `File "path", line N` (Python tracebacks and syntax errors).
fn traceback(line: &str, out: &mut Vec<FileRef>) {
    let mut from = 0;
    while let Some(k) = line.get(from..).and_then(|s| s.find("File \"")) {
        let path_start = from + k + 6;
        let Some(q) = line.get(path_start..).and_then(|s| s.find('"')) else { return };
        let path_end = path_start + q;
        from = path_end + 1;
        let Some(rest) = line.get(path_end..) else { return };
        let Some(after) = rest.strip_prefix("\", line ") else { continue };
        let at = line.len() - after.len();
        if let Some((n, end)) = line_number(line, at)
            && let Some(file) = line.get(path_start..path_end).filter(|f| !f.is_empty())
        {
            out.push(FileRef { file: file.to_string(), line: n, span: path_start..end });
        }
    }
}

/// `path:N` ending at a `:`, `;`, `)`, whitespace or the end, starting at byte `start` of `line`
/// (the path is everything from `start` to the last `:` before the digits).
fn path_and_line(line: &str, start: usize, stop: usize) -> Option<FileRef> {
    let seg = line.get(start..stop)?;
    // The last `:digits` followed by an end of the reference (`C:\x.py:3` keeps its drive).
    let mut found = None;
    for (i, _) in seg.match_indices(':') {
        let at = start + i + 1;
        if let Some((n, end)) = line_number(line, at) {
            let ends = line.get(end..).and_then(|s| s.chars().next()).is_none_or(|c| matches!(c, ':' | ';' | ')' | ',') || c.is_whitespace());
            if ends && end <= stop.max(end) {
                found = Some((start + i, n, end));
            }
        }
    }
    let (colon, n, end) = found?;
    let file = line.get(start..colon)?.trim();
    // A file name has an extension or a folder (`12:30` is a time).
    if file.is_empty() || !file.contains(['.', '/', '\\']) {
        return None;
    }
    let lead = line.get(start..colon)?.len() - line.get(start..colon)?.trim_start().len();
    Some(FileRef { file: file.to_string(), line: n, span: start + lead..end })
}

/// `… failed at path:N: message` (the drawing package's `JonzierError`).
fn failed_at(line: &str, out: &mut Vec<FileRef>) {
    const KEY: &str = "failed at ";
    let mut from = 0;
    while let Some(k) = line.get(from..).and_then(|s| s.find(KEY)) {
        let start = from + k + KEY.len();
        from = start;
        // The reference ends at the first `: ` after a `:digits`.
        let stop = line.get(start..).and_then(|s| s.find(": ")).map_or(line.len(), |i| start + i);
        if let Some(r) = path_and_line(line, start, stop) {
            from = r.span.end;
            out.push(r);
        }
    }
}

/// `(path:N; path:N)` (the layout report of `jz.check`).
fn parenthesized(line: &str, out: &mut Vec<FileRef>) {
    let mut from = 0;
    while let Some(k) = line.get(from..).and_then(|s| s.find('(')) {
        let open = from + k + 1;
        let Some(close) = line.get(open..).and_then(|s| s.find(')')).map(|i| open + i) else { return };
        from = close + 1;
        let mut at = open;
        for part in line.get(open..close).unwrap_or("").split(';') {
            let stop = at + part.len();
            // Every part must be a reference, or the parentheses hold something else.
            if let Some(r) =
                path_and_line(line, at, stop).filter(|r| r.span.end == stop || line.get(r.span.end..stop).is_some_and(|s| s.trim().is_empty()))
            {
                out.push(r);
            }
            at = stop + 1;
        }
    }
}

/// Whether `file` (as the output wrote it) is the script at `script` (the path it ran from).
pub fn is_script(file: &str, script: &str) -> bool {
    let norm = |s: &str| s.replace('\\', "/");
    let (f, s) = (norm(file), norm(script));
    if f == s {
        return true;
    }
    // A relative name matches the script's file name.
    !f.contains('/') && s.rsplit('/').next() == Some(f.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(line: &str) -> Vec<(String, usize, &str)> {
        refs(line).into_iter().map(|r| (r.file, r.line, &line[r.span])).collect()
    }

    #[test]
    fn traceback_frames() {
        let l = r#"  File "/tmp/jz/fig.py", line 7, in <module>"#;
        assert_eq!(pairs(l), [("/tmp/jz/fig.py".into(), 7, r#"/tmp/jz/fig.py", line 7"#)]);
        // Syntax errors name the line without a function.
        assert_eq!(pairs(r#"  File "fig.py", line 12"#), [("fig.py".into(), 12, r#"fig.py", line 12"#)]);
        assert!(pairs(r#"  File "<string>", line x"#).is_empty());
        assert!(pairs(r#"File "unterminated"#).is_empty());
    }

    #[test]
    fn drawing_errors() {
        let l = "jonzier.client.JonzierError: shape.circle {\"r\": -1} failed at /Users/me/figs/fig.py:42: radius must be positive";
        assert_eq!(pairs(l), [("/Users/me/figs/fig.py".into(), 42, "/Users/me/figs/fig.py:42")]);
        // A Windows path keeps its drive letter.
        let l = r"X failed at C:\figs\fig.py:3: bad";
        assert_eq!(pairs(l), [(r"C:\figs\fig.py".into(), 3, r"C:\figs\fig.py:3")]);
        // An origin the package couldn't find.
        assert!(pairs("x failed at ?: nope").is_empty());
    }

    #[test]
    fn layout_reports() {
        let l = "  overlap: text 'a' and 'b' overlap by 4.5 pt (figs.py:42; figs.py:43)";
        assert_eq!(pairs(l), [("figs.py".into(), 42, "figs.py:42"), ("figs.py".into(), 43, "figs.py:43")]);
        // Parentheses that hold something else.
        assert!(pairs("wrote wave (0.4s)").is_empty());
        assert!(pairs("print(a, b)").is_empty());
        assert!(pairs("time (12:30)").is_empty(), "a file has a name with an extension or a folder");
    }

    #[test]
    fn the_script_is_recognised() {
        assert!(is_script("/tmp/a/fig.py", "/tmp/a/fig.py"));
        assert!(is_script("fig.py", "/tmp/a/fig.py"));
        assert!(is_script(r"C:\a\fig.py", "C:/a/fig.py"));
        assert!(!is_script("/other/fig.py", "/tmp/a/fig.py"));
        assert!(!is_script("/usr/lib/python3/site.py", "/tmp/a/fig.py"));
    }

    proptest::proptest! {
        /// Any text: no panic, at most MAX_REFS references, spans on char boundaries in order.
        #[test]
        fn arbitrary_output_never_panics(line in "\\PC{0,200}") {
            let rs = refs(&line);
            proptest::prop_assert!(rs.len() <= MAX_REFS);
            let mut last = 0;
            for r in &rs {
                proptest::prop_assert!(r.span.start >= last && r.span.start < r.span.end && r.span.end <= line.len());
                proptest::prop_assert!(line.is_char_boundary(r.span.start) && line.is_char_boundary(r.span.end));
                proptest::prop_assert!(r.line > 0);
                last = r.span.end;
            }
        }

        /// Text built from the pieces the patterns look for.
        #[test]
        fn pattern_soup_never_panics(parts in proptest::collection::vec(proptest::sample::select(vec![
            "File \"", "\", line ", "7", "failed at ", ":", ": ", "(", ")", ";", "fig.py", "é", " ", "99999999999", "C:\\", "?",
        ]), 0..40)) {
            let line: String = parts.concat();
            let _ = refs(&line);
        }
    }
}
