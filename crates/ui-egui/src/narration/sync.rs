//! Two-way sync between the Narration panel and the script's `sx.voiceover` calls.
//!
//! **Finding the call.** A run records, for each voiceover, the line of the main script that made it (the same
//! source-line capture that links shapes to code, [`crate::script_source`]). On that line the call is found by a
//! small tokenizer that knows Python's strings (quotes, triple quotes, prefixes), comments and brackets: from
//! `voiceover(` to its matching `)`, with each argument's span. Editing a line in the panel replaces only the span
//! of the argument it changes (`text=`, `voice=`, `rate=`; the text also as the second positional argument), or
//! adds a keyword argument before the `)`, so the rest of the call, its quotes and its layout stay as written.
//!
//! **Conflicts.** The panel knows what the last run ran. A write goes through only when the call at that line still
//! reads as it did then (edits elsewhere in the script are fine); otherwise nothing is written and the panel says the
//! script changed since it ran: run it again, then edit.
//!
//! **Moving a line into the script.** A panel line becomes a `with <seq>.voiceover(text=…):` block wrapping the
//! statement of the segment it is pinned to (its animation then runs while the line is spoken), with
//! `<seq>.at_word("…")` first when it is anchored on a word; a segment whose statement spans several lines gets the
//! block just before it instead.

use serde_json::{Value, json};

/// A span of the source (byte offsets).
pub type Span = (usize, usize);

/// A call found in the source: the whole call, its arguments (keyword name or none, value span), and where its
/// closing bracket is.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub span: Span,
    pub args: Vec<(Option<String>, Span)>,
    pub close: usize,
}

/// Byte offset where 1-based `line` starts.
pub fn line_start(src: &str, line: usize) -> Option<usize> {
    if line == 0 {
        return None;
    }
    if line == 1 {
        return Some(0);
    }
    src.match_indices('\n').nth(line - 2).map(|(i, _)| i + 1)
}

/// The end of the string literal starting at `i` (its quote, after any prefix), or none.
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let q = b[i];
    let triple = b.len() >= i + 3 && b[i + 1] == q && b[i + 2] == q;
    let mut j = if triple { i + 3 } else { i + 1 };
    while j < b.len() {
        if b[j] == b'\\' {
            j += 2;
            continue;
        }
        if triple {
            if b[j] == q && j + 2 < b.len() && b[j + 1] == q && b[j + 2] == q {
                return Some(j + 3);
            }
        } else if b[j] == q {
            return Some(j + 1);
        } else if b[j] == b'\n' {
            return None;
        }
        j += 1;
    }
    None
}

/// The call of `name(` starting on 1-based `line` (the first one there), with its arguments.
pub fn find_call(src: &str, line: usize, name: &str) -> Option<Call> {
    let a = line_start(src, line)?;
    let end_of_line = src[a..].find('\n').map_or(src.len(), |e| a + e);
    let pat = format!("{name}(");
    let k = src[a..end_of_line].find(&pat)? + a;
    let open = k + pat.len() - 1;
    let b = src.as_bytes();
    let (mut depth, mut i) = (0i32, open);
    let mut args = Vec::new();
    let mut arg_start = open + 1;
    while i < b.len() {
        let c = b[i];
        match c {
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'\'' | b'"' => {
                i = string_end(b, i)?;
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    push_arg(src, arg_start, i, &mut args);
                    let start = src[..k].rfind(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '.')).map_or(0, |p| p + 1);
                    return Some(Call { span: (start, i + 1), args, close: i });
                }
            }
            b',' if depth == 1 => {
                push_arg(src, arg_start, i, &mut args);
                arg_start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// One argument from `a .. b` (trimmed; keyword arguments split at their `=`).
fn push_arg(src: &str, a: usize, b: usize, args: &mut Vec<(Option<String>, Span)>) {
    let s = &src[a..b];
    let lead = s.len() - s.trim_start().len();
    let t = s.trim();
    if t.is_empty() || t.starts_with('#') {
        return;
    }
    let (a, b) = (a + lead, a + lead + t.len());
    // a keyword: name = value (not ==)
    let body = &src[a..b];
    if let Some(eq) = body.find('=')
        && body[..eq].trim().chars().all(|c| c.is_alphanumeric() || c == '_')
        && !body[..eq].trim().is_empty()
        && body.as_bytes().get(eq + 1) != Some(&b'=')
    {
        let name = body[..eq].trim().to_string();
        let v = &body[eq + 1..];
        let vl = v.len() - v.trim_start().len();
        args.push((Some(name), (a + eq + 1 + vl, b)));
        return;
    }
    args.push((None, (a, b)));
}

/// A Python string literal of `s`, in the quote style of `like` (a literal it replaces) when there is one.
pub fn py_string(s: &str, like: Option<&str>) -> String {
    let q = match like.map(|l| l.trim_start_matches(|c: char| c.is_ascii_alphabetic())) {
        Some(l) if l.starts_with('\'') => '\'',
        _ => '"',
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// The value of an argument (`text`: also the second positional one) of `call`.
pub fn arg_span(call: &Call, name: &str) -> Option<Span> {
    call.args
        .iter()
        .find(|(k, _)| k.as_deref() == Some(name))
        .map(|a| a.1)
        .or_else(|| (name == "text").then(|| call.args.iter().filter(|(k, _)| k.is_none()).nth(1).map(|a| a.1)).flatten())
}

/// `src` with `call`'s argument `name` set to `value` (Python source) — its span replaced, or the keyword added before
/// the closing bracket (on a line of its own, indented like the others, when the call spans lines) — or removed
/// (`value` none).
pub fn set_arg(src: &str, call: &Call, name: &str, value: Option<&str>) -> String {
    match (arg_span(call, name), value) {
        (Some((a, b)), Some(v)) => format!("{}{v}{}", &src[..a], &src[b..]),
        (Some((a, b)), None) => {
            // the whole argument, with the comma before it
            let key_start = src[..a].rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '=' || c == ' ')).map_or(a, |p| p + 1);
            let comma = src[..key_start].rfind(',').filter(|c| src[*c + 1..key_start].trim().is_empty()).unwrap_or(key_start);
            format!("{}{}", &src[..comma], &src[b..])
        }
        (None, Some(v)) => {
            let inner = &src[call.span.0..call.close];
            let multiline = inner.contains('\n');
            let last_end = call.args.last().map(|a| a.1.1);
            let trailing = last_end.is_some_and(|e| src[e..call.close].trim().starts_with(','));
            if multiline && let Some(e) = last_end {
                // a new line indented like the last argument's
                let line_a = src[..e].rfind('\n').map_or(0, |p| p + 1);
                let indent: String = src[line_a..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                let after = if trailing { src[e..].find(',').map_or(e, |c| e + c + 1) } else { e };
                let sep = if trailing { "" } else { "," };
                return format!("{}{sep}\n{indent}{name}={v}{}{}", &src[..after], if trailing { "," } else { "" }, &src[after..]);
            }
            let sep = if call.args.is_empty() {
                ""
            } else if trailing {
                " "
            } else {
                ", "
            };
            let at = if trailing { call.close } else { last_end.unwrap_or(call.close) };
            format!("{}{sep}{name}={v}{}", &src[..at], &src[at..])
        }
        (None, None) => src.to_string(),
    }
}

/// The source text of the call at `line` in `src` (to tell whether it changed).
pub fn call_text(src: &str, line: usize) -> Option<String> {
    find_call(src, line, "voiceover").map(|c| src[c.span.0..c.span.1].to_string())
}

/// Write `field` (text, voice or rate) of the voiceover at `line` into `current` (the editor's text), checked against
/// `ran` (the text the last run ran): Err when the call changed since.
pub fn write_back(current: &str, ran: &str, line: usize, field: &str, value: &Value) -> Result<String, String> {
    let was = call_text(ran, line).ok_or("the voiceover's call isn't on its line in the script that ran")?;
    let now = call_text(current, line);
    if now.as_deref() != Some(was.as_str()) {
        return Err(format!(
            "the script changed at line {line} since it ran ({}): run it again, then edit the line",
            if now.is_none() { "its voiceover call is gone" } else { "the call reads differently" }
        ));
    }
    let call = find_call(current, line, "voiceover").ok_or("no voiceover call there")?;
    let lit = match (field, value) {
        ("text", Value::String(s)) => Some(py_string(s, arg_span(&call, "text").map(|(a, b)| &current[a..b]))),
        ("voice", Value::String(s)) => Some(py_string(s, arg_span(&call, "voice").map(|(a, b)| &current[a..b]))),
        ("voice", Value::Null) | ("rate", Value::Null) => None,
        ("rate", Value::Number(n)) => Some(n.as_f64().map(|r| if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }).unwrap_or_default()),
        _ => return Err(format!("{field}: text, voice (a name or null) or rate (a number or null)")),
    };
    Ok(set_arg(current, &call, field, lit.as_deref()))
}

/// The object the script calls its animation methods on at `line` (`sx` in `sx.play(…)`, `seq` in `seq.play(…)`).
pub fn caller_at(src: &str, line: usize) -> Option<String> {
    let a = line_start(src, line)?;
    let l = src[a..].lines().next()?;
    let t = l.trim_start();
    let dot = t.find('.')?;
    let obj = &t[..dot];
    (!obj.is_empty() && obj.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| obj.to_string())
}

/// Whether the statement on `line` is complete on that line (its brackets close there).
fn single_line(src: &str, line: usize) -> bool {
    let Some(a) = line_start(src, line) else { return false };
    let l = src[a..].lines().next().unwrap_or("");
    let mut depth = 0i32;
    let b = l.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'#' => break,
            b'\'' | b'"' => match string_end(b, i) {
                Some(e) => {
                    i = e;
                    continue;
                }
                None => return false,
            },
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    depth == 0 && !l.trim_end().ends_with('\\') && !l.trim_end().ends_with(':')
}

/// A panel line moved into the script: `src` with a voiceover block at the statement on `line` (the segment's),
/// wrapping it when it is one line; `word`: the anchor word (an `at_word` first).
pub fn insert_voiceover(src: &str, line: usize, text: &str, voice: Option<&str>, rate: Option<f64>, word: Option<&str>) -> Result<String, String> {
    let a = line_start(src, line).ok_or("no such line in the script")?;
    let l = src[a..].lines().next().unwrap_or("");
    let indent: String = l.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let obj = caller_at(src, line).unwrap_or_else(|| "sx".into());
    let unit = if indent.contains('\t') { "\t".to_string() } else { "    ".to_string() };
    let mut call = format!("{obj}.voiceover(text={}", py_string(text, None));
    if let Some(v) = voice {
        call.push_str(&format!(", voice={}", py_string(v, None)));
    }
    if let Some(r) = rate {
        call.push_str(&format!(", rate={}", if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }));
    }
    call.push(')');
    let mut block = format!("{indent}with {call}:\n");
    if let Some(w) = word {
        block.push_str(&format!("{indent}{unit}{obj}.at_word({})\n", py_string(w, None)));
    }
    if single_line(src, line) {
        // the segment's statement inside the block: its animation runs while the line is spoken
        let end = src[a..].find('\n').map_or(src.len(), |e| a + e + 1);
        let stmt = &src[a..end];
        let body = format!("{unit}{stmt}");
        Ok(format!("{}{block}{body}{}{}", &src[..a], if stmt.ends_with('\n') { "" } else { "\n" }, &src[end..]))
    } else {
        block.push_str(&format!("{indent}{unit}pass\n"));
        Ok(format!("{}{block}{}", &src[..a], &src[a..]))
    }
}

/// The result of a write for the panel and agents.
pub fn written(line: usize, field: &str) -> Value {
    json!({"written": true, "line": line, "field": field, "note": "the Script panel's text was edited: run the script to hear the change"})
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "from splinx import draw as sx\n\nsx.play(a)\nwith sx.voiceover(text=\"A diffusion model, step by step.\", rate=180) as d:  # intro\n    sx.wait(d)\nwith sx.voiceover(\n    \"vo/02.m4a\",\n    'Then it learns to undo it.',\n    voice=\"am_onyx\",\n):\n    pass\nsx.play(b, label=\"noise it\")\n";

    #[test]
    fn the_call_and_its_arguments_are_found_on_their_line() {
        let c = find_call(SRC, 4, "voiceover").unwrap_or_else(|| panic!("no call"));
        assert_eq!(&SRC[c.span.0..c.span.1], "sx.voiceover(text=\"A diffusion model, step by step.\", rate=180)");
        assert_eq!(c.args.len(), 2);
        let (a, b) = arg_span(&c, "text").unwrap_or_default();
        assert_eq!(&SRC[a..b], "\"A diffusion model, step by step.\"");
        // over several lines, positional text, a comment after
        let c = find_call(SRC, 6, "voiceover").unwrap_or_else(|| panic!("no call"));
        let (a, b) = arg_span(&c, "text").unwrap_or_default();
        assert_eq!(&SRC[a..b], "'Then it learns to undo it.'");
        assert!(find_call(SRC, 3, "voiceover").is_none());
    }

    #[test]
    fn edits_land_on_the_right_argument_and_keep_the_formatting() {
        let ran = SRC;
        // the text: the same quotes; nothing else changes
        let out = write_back(SRC, ran, 4, "text", &json!("A diffusion model, one step at a time.")).unwrap_or_default();
        assert_eq!(out, SRC.replace("A diffusion model, step by step.", "A diffusion model, one step at a time."));
        // a single-quoted positional text keeps its single quotes (and escapes)
        let out = write_back(SRC, ran, 6, "text", &json!("Then it's undone.")).unwrap_or_default();
        assert!(out.contains("    'Then it\\'s undone.',\n"), "{out}");
        // a voice added: as a keyword; over several lines, on a line of its own
        let out = write_back(SRC, ran, 4, "voice", &json!("af_sky")).unwrap_or_default();
        assert!(out.contains("sx.voiceover(text=\"A diffusion model, step by step.\", rate=180, voice=\"af_sky\") as d:  # intro"), "{out}");
        let out = write_back(SRC, ran, 6, "rate", &json!(160)).unwrap_or_default();
        assert!(out.contains("    voice=\"am_onyx\",\n    rate=160,\n):"), "{out}");
        // the rate removed
        let out = write_back(SRC, ran, 4, "rate", &Value::Null).unwrap_or_default();
        assert!(out.contains("sx.voiceover(text=\"A diffusion model, step by step.\") as d:"), "{out}");
    }

    #[test]
    fn a_script_changed_since_the_run_is_never_overwritten() {
        // the call itself edited: refused
        let edited = SRC.replace("rate=180", "rate=170");
        assert!(write_back(&edited, SRC, 4, "text", &json!("x")).is_err());
        // a line inserted above: the call moved, refused (the line now points elsewhere)
        let shifted = format!("# a note\n{SRC}");
        assert!(write_back(&shifted, SRC, 4, "text", &json!("x")).is_err());
        // an edit elsewhere: fine
        let other = SRC.replace("sx.play(b, label=\"noise it\")", "sx.play(b, label=\"noise\")");
        assert!(write_back(&other, SRC, 4, "text", &json!("x")).is_ok());
    }

    #[test]
    fn a_panel_line_moves_into_the_script_around_its_segment() {
        let out = insert_voiceover(SRC, 12, "Each point drifts \"inward\".", Some("af_sky"), Some(160.0), None).unwrap_or_default();
        assert!(
            out.ends_with(
                "with sx.voiceover(text=\"Each point drifts \\\"inward\\\".\", voice=\"af_sky\", rate=160):\n    sx.play(b, label=\"noise it\")\n"
            ),
            "{out}"
        );
        // anchored: at_word first; the object the script uses
        let src = "seq = sx.Sequence()\nif True:\n    seq.play(c, label=\"lambda\")\n";
        let out = insert_voiceover(src, 3, "It decays at lambda.", None, None, Some("lambda")).unwrap_or_default();
        assert!(
            out.contains(
                "    with seq.voiceover(text=\"It decays at lambda.\"):\n        seq.at_word(\"lambda\")\n        seq.play(c, label=\"lambda\")\n"
            ),
            "{out}"
        );
        // a statement over several lines: the block before it
        let src = "sx.play(\n    a,\n)\n";
        let out = insert_voiceover(src, 1, "Hi.", None, None, None).unwrap_or_default();
        assert!(out.starts_with("with sx.voiceover(text=\"Hi.\"):\n    pass\nsx.play(\n"), "{out}");
    }
}
