//! Finding the script lines a Python script's output points at: traceback frames
//! (`File "fig.py", line 7, in <module>`), the drawing package's errors
//! (`… failed at fig.py:12: …`) and its layout reports (`… (fig.py:42; fig.py:43)`).
//!
//! Also the module a failed import names (`ModuleNotFoundError: No module named 'numpy'`), so the
//! panel can say how to install it ([`missing_module`]).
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

/// A module a script couldn't import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingModule {
    /// The name the error gives (`numpy.linalg`).
    pub module: String,
    /// The package to install for it (`pillow` for `PIL`).
    pub package: String,
}

/// Longest module name taken from an error line.
const MAX_MODULE: usize = 200;

/// The module `line` says is missing: `ModuleNotFoundError: No module named 'x'` (and the older
/// `ImportError: No module named x`), as a traceback's last line prints it.
pub fn missing_module(line: &str) -> Option<MissingModule> {
    const KEY: &str = "No module named ";
    let end = (0..=line.len().min(MAX_SCAN)).rev().find(|i| line.is_char_boundary(*i)).unwrap_or(0);
    let line = line.get(..end)?;
    let at = line.find(KEY)?;
    // The exception's name before it (`ModuleNotFoundError: `, `jonzier.x.ImportError: `).
    let head = line.get(..at)?.trim_end();
    let head = head.strip_suffix(':')?;
    if !(head.ends_with("ModuleNotFoundError") || head.ends_with("ImportError")) || head.contains(char::is_whitespace) {
        return None;
    }
    let rest = line.get(at + KEY.len()..)?;
    let (quoted, rest) = match rest.chars().next() {
        Some(q @ ('\'' | '"')) => (Some(q), rest.get(1..)?),
        _ => (None, rest),
    };
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).unwrap_or(rest.len());
    let module = rest.get(..end)?;
    if let Some(q) = quoted
        && !rest.get(end..)?.starts_with(q)
    {
        return None;
    }
    let top = module.split('.').next()?;
    if module.is_empty() || module.len() > MAX_MODULE || top.is_empty() || top.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    Some(MissingModule { module: module.to_string(), package: pip_name(top).to_string() })
}

/// The package that provides the module imported as `top` (`PIL` → `pillow`).
pub fn pip_name(top: &str) -> &str {
    match top {
        "PIL" => "pillow",
        "cv2" => "opencv-python",
        "sklearn" => "scikit-learn",
        "skimage" => "scikit-image",
        "yaml" => "pyyaml",
        "bs4" => "beautifulsoup4",
        "dateutil" => "python-dateutil",
        "Crypto" => "pycryptodome",
        "OpenGL" => "PyOpenGL",
        other => other,
    }
}

/// `program` as a shell word: quoted when it holds anything but plain path characters.
pub fn shell_word(program: &str) -> String {
    let plain = !program.is_empty() && program.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+~:\\".contains(c));
    if plain {
        return program.to_string();
    }
    if cfg!(windows) { format!("\"{}\"", program.replace('"', "\\\"")) } else { format!("'{}'", program.replace('\'', "'\\''")) }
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

    #[test]
    fn missing_modules_are_named() {
        let m = missing_module("ModuleNotFoundError: No module named 'numpy'").unwrap();
        assert_eq!((m.module.as_str(), m.package.as_str()), ("numpy", "numpy"));
        // Import names that aren't the package's name.
        for (import, package) in [("PIL", "pillow"), ("cv2", "opencv-python"), ("sklearn", "scikit-learn"), ("yaml", "pyyaml")] {
            let m = missing_module(&format!("ModuleNotFoundError: No module named '{import}'")).unwrap();
            assert_eq!(m.package, package, "{import}");
        }
        // A submodule: the package of its top level.
        let m = missing_module("ModuleNotFoundError: No module named 'PIL.Image'").unwrap();
        assert_eq!((m.module.as_str(), m.package.as_str()), ("PIL.Image", "pillow"));
        // Python 2's wording, and a qualified exception name.
        assert_eq!(missing_module("ImportError: No module named yaml").unwrap().package, "pyyaml");
        assert_eq!(missing_module("builtins.ModuleNotFoundError: No module named \"scipy\"").unwrap().module, "scipy");
        // Not an import error.
        assert_eq!(missing_module("print('No module named x')"), None);
        assert_eq!(missing_module("    No module named 'x'"), None);
        assert_eq!(missing_module("ValueError: No module named 'x'"), None);
        assert_eq!(missing_module("ModuleNotFoundError: No module named ''"), None);
        assert_eq!(missing_module("ModuleNotFoundError: No module named 'a b'"), None);
        assert_eq!(missing_module("ModuleNotFoundError: No module named '9x'"), None);
    }

    #[test]
    fn commands_quote_their_program() {
        assert_eq!(shell_word("/opt/homebrew/bin/python3"), "/opt/homebrew/bin/python3");
        if !cfg!(windows) {
            assert_eq!(shell_word("/Users/me/My Python/bin/python3"), "'/Users/me/My Python/bin/python3'");
            assert_eq!(shell_word("it's"), "'it'\\''s'");
        }
        assert_eq!(shell_word(""), if cfg!(windows) { "\"\"" } else { "''" });
    }

    proptest::proptest! {
        /// Any text: no panic; a module found is a dotted name and a package to install.
        #[test]
        fn arbitrary_import_errors_never_panic(line in "\\PC{0,200}", head in proptest::sample::select(vec![
            "ModuleNotFoundError: No module named ", "ImportError: No module named '", "x: No module named \"", "",
        ])) {
            for l in [line.clone(), format!("{head}{line}")] {
                if let Some(m) = missing_module(&l) {
                    proptest::prop_assert!(!m.module.is_empty() && m.module.len() <= MAX_MODULE);
                    proptest::prop_assert!(m.module.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.'));
                    proptest::prop_assert!(!m.package.is_empty());
                }
            }
        }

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
