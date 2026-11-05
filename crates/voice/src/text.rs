//! Text for and from speech: what a voice reads of a Markdown reply, the reply cut into sentences as it streams in,
//! and dictated text tidied.

/// What a voice reads of Markdown: the prose, without code blocks, tables, maths, images or URLs; a link reads as its
/// text, short inline code as its words, list markers and emphasis go.
pub fn speakable(md: &str) -> String {
    let mut out = String::new();
    let mut fence = false;
    let mut math = false;
    for raw in md.lines() {
        let line = raw.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if line == "$$" || (line.starts_with("$$") && line.ends_with("$$") && line.len() > 3) {
            if line == "$$" {
                math = !math;
            }
            continue;
        }
        if fence || math || line.starts_with('|') || line.starts_with("    ") && !raw.trim_start().is_empty() && raw.starts_with("    ") {
            continue;
        }
        // headings, quotes, list markers
        let mut l = line.trim_start_matches('#').trim_start_matches('>').trim_start();
        for m in ["- [ ] ", "- [x] ", "- ", "* ", "+ "] {
            if let Some(rest) = l.strip_prefix(m) {
                l = rest;
                break;
            }
        }
        if let Some(dot) = l.find(". ").filter(|&i| i > 0 && i <= 3 && l[..i].chars().all(|c| c.is_ascii_digit())) {
            l = &l[dot + 2..];
        }
        if l.chars().all(|c| c == '-' || c == '*' || c == '_' || c == '=') {
            // a rule, or nothing
            if !out.ends_with("\n\n") && !out.is_empty() {
                out.push_str("\n\n");
            }
            continue;
        }
        out.push_str(&inline(l));
        out.push('\n');
    }
    // collapse spaces, keep paragraph breaks
    let mut tidy = String::with_capacity(out.len());
    for para in out.split("\n\n") {
        let p = para.split_whitespace().collect::<Vec<_>>().join(" ");
        if !p.is_empty() {
            if !tidy.is_empty() {
                tidy.push_str("\n\n");
            }
            tidy.push_str(&p);
        }
    }
    tidy
}

/// One line's inline Markdown as words.
fn inline(l: &str) -> String {
    let chars: Vec<char> = l.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            // ![alt](url): an image, not read
            '!' if chars.get(i + 1) == Some(&'[') => {
                if let Some(end) = link_end(&chars, i + 1) {
                    i = end;
                    continue;
                }
                i += 1;
            }
            '[' => {
                if let Some(end) = link_end(&chars, i) {
                    let close = chars[i..].iter().position(|&c| c == ']').map_or(i, |p| i + p);
                    out.extend(&chars[i + 1..close]);
                    i = end;
                    continue;
                }
                out.push(c);
                i += 1;
            }
            '`' => {
                let close = chars[i + 1..].iter().position(|&c| c == '`').map(|p| i + 1 + p);
                match close {
                    Some(j) => {
                        let code: String = chars[i + 1..j].iter().collect();
                        // a short name reads; a long snippet doesn't
                        if code.chars().count() <= 24 && !code.contains(['(', '{', '=', ';']) {
                            out.push_str(&code.replace(['_', '.'], " "));
                        }
                        i = j + 1;
                    }
                    None => i += 1,
                }
            }
            '$' => {
                // inline maths is skipped
                match chars[i + 1..].iter().position(|&c| c == '$') {
                    Some(p) if p > 0 => i += p + 2,
                    _ => i += 1,
                }
            }
            '*' | '_'
                if chars.get(i + 1).is_some_and(|n| *n == c)
                    || i == 0
                    || !chars[i - 1].is_alphanumeric()
                    || !chars.get(i + 1).is_some_and(|n| n.is_alphanumeric()) =>
            {
                i += 1;
            }
            'h' if chars[i..].starts_with(&['h', 't', 't', 'p']) => {
                // a bare URL: "a link"
                let end = chars[i..].iter().position(|c| c.is_whitespace()).map_or(chars.len(), |p| i + p);
                out.push_str("a link");
                i = end;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Where `[text](url)` starting at `i` ends (one past its `)`), if it is a link.
fn link_end(chars: &[char], i: usize) -> Option<usize> {
    let close = i + chars[i..].iter().position(|&c| c == ']')?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = close + 1 + chars[close + 1..].iter().position(|&c| c == ')')?;
    Some(end + 1)
}

/// A reply cut into what a voice says, as it streams in: [`Sentences::push`] gives the sentences finished so far,
/// [`Sentences::finish`] the rest. Text inside a code block is held back until the block closes (and is then left
/// out). Short sentences are joined (to about `MIN` characters) so the voice keeps its flow.
#[derive(Debug, Default)]
pub struct Sentences {
    buf: String,
}

/// Sentences shorter than this are joined with the next.
const MIN: usize = 40;

impl Sentences {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a streamed piece; the sentences now complete, ready to speak.
    pub fn push(&mut self, chunk: &str) -> Vec<String> {
        self.buf.push_str(chunk);
        let Some(cut) = self.boundary() else { return vec![] };
        let done: String = self.buf.drain(..cut).collect();
        split(&speakable(&done))
    }

    /// The rest, when the reply has ended.
    pub fn finish(&mut self) -> Vec<String> {
        let done = std::mem::take(&mut self.buf);
        split(&speakable(&done))
    }

    /// The last place the text may be cut: after a sentence end or paragraph break, outside a code block, leaving at
    /// least `MIN` characters behind it.
    fn boundary(&self) -> Option<usize> {
        let b = self.buf.as_bytes();
        let mut fence = false;
        let mut best = None;
        let mut line_start = true;
        let mut i = 0;
        while i < b.len() {
            if line_start && self.buf[i..].trim_start_matches(' ').starts_with("```") {
                fence = !fence;
            }
            line_start = b[i] == b'\n';
            if !fence && i >= MIN {
                let end = matches!(b[i], b'.' | b'!' | b'?') && b.get(i + 1).is_some_and(|c| *c == b' ' || *c == b'\n');
                let para = b[i] == b'\n' && b.get(i + 1) == Some(&b'\n');
                if end || para {
                    best = Some(i + 1);
                }
            }
            i += 1;
        }
        best
    }
}

/// Prose cut into sentences (joined to at least `MIN` characters).
pub fn split(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '\n' {
            if !cur.trim().is_empty() && !cur.ends_with(' ') {
                cur.push(' ');
            }
        } else {
            cur.push(c);
        }
        let end = matches!(c, '.' | '!' | '?' | ':') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        let para = c == '\n' && chars.get(i + 1) == Some(&'\n');
        // "e.g." and "3.5" don't end a sentence
        let abbrev = c == '.' && (cur.ends_with("e.g.") || cur.ends_with("i.e.") || cur.ends_with("vs.") || cur.ends_with("etc."));
        if (end && !abbrev || para) && cur.trim().chars().count() >= MIN {
            out.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        match out.last_mut() {
            Some(last) if cur.trim().chars().count() < MIN / 2 => {
                last.push(' ');
                last.push_str(cur.trim());
            }
            _ => out.push(cur.trim().to_string()),
        }
    }
    out
}

/// Dictated text tidied: hesitations ("um", "uh", "erm") dropped with the comma after them, spaces collapsed, the
/// first letter capitalised.
pub fn clean_dictation(text: &str) -> String {
    let fillers = ["um", "umm", "uh", "uhh", "erm", "er", "uhm", "hmm", "mm"];
    let mut words: Vec<String> = vec![];
    for w in text.split_whitespace() {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        if fillers.contains(&bare.as_str()) {
            // keep a sentence end it carried ("um." ends a sentence)
            if w.ends_with(['.', '?', '!'])
                && let Some(last) = words.last_mut()
                && !last.ends_with(['.', '?', '!'])
            {
                last.push('.');
            }
            continue;
        }
        words.push(w.to_string());
    }
    let mut s = words.join(" ");
    if let Some(first) = s.chars().next() {
        s = first.to_uppercase().chain(s.chars().skip(1)).collect();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_reads_as_prose_without_its_code_tables_and_maths() {
        let md = "## Done\n\nI made the **plume** rise in `fog.smoke` — see [the docs](https://x.y/z).\n\n```python\nsx.solids(a)\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- First, the box.\n- Then $\\theta = 14°$ apart.\n\nMore at https://example.com today.";
        let s = speakable(md);
        assert!(s.contains("I made the plume rise in fog smoke — see the docs."), "{s}");
        assert!(!s.contains("sx.solids") && !s.contains('|') && !s.contains("theta") && !s.contains("https"), "{s}");
        assert!(s.contains("First, the box.") && s.contains("Then apart."), "{s}");
        assert!(s.contains("More at a link today."), "{s}");
    }

    #[test]
    fn a_streamed_reply_comes_out_a_sentence_at_a_time_and_waits_for_a_code_block_to_close() {
        let mut s = Sentences::new();
        let mut said = vec![];
        for piece in [
            "The smoke now rises inside the glass ",
            "case and drifts. Here is",
            " the script:\n\n```py\nx = 1. y = 2. z ",
            "= 3.\n```\n\nIt renders on the GPU in about two seconds a frame. Done",
        ] {
            said.extend(s.push(piece));
        }
        said.extend(s.finish());
        assert_eq!(said[0], "The smoke now rises inside the glass case and drifts.");
        assert!(said.iter().all(|x| !x.contains("x = 1")), "{said:?}");
        assert!(said.iter().any(|x| x.contains("renders on the GPU")), "{said:?}");
        assert!(said.last().unwrap().ends_with("Done"), "{said:?}");
    }

    #[test]
    fn short_sentences_are_joined_and_abbreviations_dont_cut() {
        let s = split("Yes. It works on the GPU as well, e.g. on an M5. The cone is 31.8 degrees wide here.");
        assert_eq!(s, vec!["Yes. It works on the GPU as well, e.g. on an M5.", "The cone is 31.8 degrees wide here."]);
    }

    #[test]
    fn dictation_loses_its_hesitations() {
        assert_eq!(clean_dictation("um make the uh smoke   rise, erm, higher"), "Make the smoke rise, higher");
        assert_eq!(clean_dictation("so that's it um."), "So that's it.");
    }
}
