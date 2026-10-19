//! A small terminal for `!command` output: text with ANSI colours and styles (SGR: 16, 256 and
//! true colours, bold, dim, italic, underline), carriage returns and erase-line for progress
//! bars, cursor up for redrawn lines, tabs and backspaces. Other control sequences are dropped.
//! The output is untrusted: lines, line lengths and escape sequences are capped.

/// A colour as the program asked for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Default,
    /// One of the 256 indexed colours (0–15: the basic and bright ones).
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

/// Lines kept (the oldest go first) and characters per line.
pub const MAX_LINES: usize = 5_000;
pub const MAX_COLS: usize = 2_000;
/// Bytes an escape sequence may have before it is dropped.
const MAX_ESCAPE: usize = 256;

#[derive(Clone, Debug, PartialEq)]
enum Mode {
    Text,
    Esc,
    Csi(Vec<u8>),
    Osc,
    OscEsc,
}

/// The terminal's text so far.
#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub lines: Vec<Vec<(char, Style)>>,
    row: usize,
    col: usize,
    style: Style,
    mode: Mode,
    /// The start of a UTF-8 character split between two reads.
    partial: Vec<u8>,
    /// Lines dropped from the top.
    pub dropped: usize,
}

impl Default for Term {
    fn default() -> Self {
        Self { lines: vec![vec![]], row: 0, col: 0, style: Style::default(), mode: Mode::Text, partial: vec![], dropped: 0 }
    }
}

impl Term {
    /// Take bytes the program wrote.
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(bytes);
        let (text, rest) = match std::str::from_utf8(&data) {
            Ok(s) => (s.to_string(), &[][..]),
            Err(e) => {
                let valid = e.valid_up_to();
                let bad = e.error_len();
                let s = String::from_utf8_lossy(data.get(..valid).unwrap_or_default()).into_owned();
                match bad {
                    // An invalid byte: show it as a replacement and go on after it.
                    Some(n) => {
                        let mut s = s;
                        s.push('\u{FFFD}');
                        let after = data.get(valid + n..).unwrap_or_default().to_vec();
                        self.feed_str(&s);
                        self.feed(&after);
                        return;
                    }
                    None => (s, data.get(valid..).unwrap_or_default()),
                }
            }
        };
        self.partial = rest.to_vec();
        self.feed_str(&text);
    }

    fn feed_str(&mut self, s: &str) {
        for ch in s.chars() {
            self.feed_char(ch);
        }
    }

    fn line(&mut self) -> &mut Vec<(char, Style)> {
        if self.lines.is_empty() {
            self.lines.push(vec![]);
            self.row = 0;
        }
        let row = self.row.min(self.lines.len() - 1);
        &mut self.lines[row]
    }

    fn put(&mut self, ch: char) {
        let (col, style) = (self.col, self.style);
        if col >= MAX_COLS {
            return;
        }
        let line = self.line();
        while line.len() < col {
            line.push((' ', Style::default()));
        }
        if col < line.len() {
            line[col] = (ch, style);
        } else {
            line.push((ch, style));
        }
        self.col += 1;
    }

    fn newline(&mut self) {
        self.row += 1;
        self.col = 0;
        if self.row >= self.lines.len() {
            self.lines.push(vec![]);
            self.row = self.lines.len() - 1;
        }
        if self.lines.len() > MAX_LINES {
            let extra = self.lines.len() - MAX_LINES;
            self.lines.drain(..extra);
            self.row = self.row.saturating_sub(extra);
            self.dropped += extra;
        }
    }

    fn feed_char(&mut self, ch: char) {
        match std::mem::replace(&mut self.mode, Mode::Text) {
            Mode::Text => match ch {
                '\x1b' => self.mode = Mode::Esc,
                '\n' => self.newline(),
                '\r' => self.col = 0,
                '\x08' => self.col = self.col.saturating_sub(1),
                '\t' => {
                    let to = (self.col / 8 + 1) * 8;
                    while self.col < to && self.col < MAX_COLS {
                        self.put(' ');
                    }
                }
                '\x07' | '\0' => {}
                c if c.is_control() => {}
                c => self.put(c),
            },
            Mode::Esc => match ch {
                '[' => self.mode = Mode::Csi(vec![]),
                ']' => self.mode = Mode::Osc,
                _ => {}
            },
            Mode::Csi(mut buf) => {
                if ('@'..='~').contains(&ch) {
                    self.csi(&buf, ch);
                } else if buf.len() < MAX_ESCAPE {
                    let mut b = [0u8; 4];
                    buf.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                    self.mode = Mode::Csi(buf);
                }
            }
            Mode::Osc => match ch {
                '\x07' => {}
                '\x1b' => self.mode = Mode::OscEsc,
                _ => self.mode = Mode::Osc,
            },
            Mode::OscEsc => {}
        }
    }

    fn csi(&mut self, params: &[u8], fin: char) {
        let text = String::from_utf8_lossy(params);
        let private = text.starts_with('?');
        let nums: Vec<u16> = text.trim_start_matches('?').split(';').map(|p| p.parse().unwrap_or(0)).collect();
        let n = |i: usize, d: u16| nums.get(i).copied().filter(|v| *v != 0).unwrap_or(d) as usize;
        match fin {
            'm' if !private => self.sgr(&nums),
            'K' => {
                let col = self.col;
                let mode = nums.first().copied().unwrap_or(0);
                let line = self.line();
                match mode {
                    0 => line.truncate(col),
                    1 => line.iter_mut().take(col + 1).for_each(|c| *c = (' ', Style::default())),
                    _ => line.clear(),
                }
            }
            'G' => self.col = n(0, 1).saturating_sub(1).min(MAX_COLS),
            'C' => self.col = (self.col + n(0, 1)).min(MAX_COLS),
            'D' => self.col = self.col.saturating_sub(n(0, 1)),
            'A' => self.row = self.row.saturating_sub(n(0, 1)),
            'B' | 'E' => {
                for _ in 0..n(0, 1).min(MAX_LINES) {
                    self.newline();
                }
            }
            'F' => {
                self.row = self.row.saturating_sub(n(0, 1));
                self.col = 0;
            }
            _ => {}
        }
    }

    fn sgr(&mut self, nums: &[u16]) {
        let mut i = 0;
        if nums.is_empty() {
            self.style = Style::default();
        }
        while i < nums.len() {
            let p = nums[i];
            match p {
                0 => self.style = Style::default(),
                1 => self.style.bold = true,
                2 => self.style.dim = true,
                3 => self.style.italic = true,
                4 => self.style.underline = true,
                22 => {
                    self.style.bold = false;
                    self.style.dim = false;
                }
                23 => self.style.italic = false,
                24 => self.style.underline = false,
                30..=37 => self.style.fg = Color::Indexed((p - 30) as u8),
                39 => self.style.fg = Color::Default,
                40..=47 => self.style.bg = Color::Indexed((p - 40) as u8),
                49 => self.style.bg = Color::Default,
                90..=97 => self.style.fg = Color::Indexed((p - 90 + 8) as u8),
                100..=107 => self.style.bg = Color::Indexed((p - 100 + 8) as u8),
                38 | 48 => {
                    let c = match nums.get(i + 1) {
                        Some(5) => {
                            let c = nums.get(i + 2).map(|v| Color::Indexed((*v).min(255) as u8));
                            i += 2;
                            c
                        }
                        Some(2) => {
                            let g = |k: usize| nums.get(i + k).map_or(0, |v| (*v).min(255) as u8);
                            let c = Some(Color::Rgb(g(2), g(3), g(4)));
                            i += 4;
                            c
                        }
                        _ => None,
                    };
                    if let Some(c) = c {
                        if p == 38 {
                            self.style.fg = c;
                        } else {
                            self.style.bg = c;
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// The output as plain text (no styles), trailing blank lines left out.
    pub fn plain(&self) -> String {
        let mut lines: Vec<String> = self.lines.iter().map(|l| l.iter().map(|c| c.0).collect::<String>().trim_end().to_string()).collect();
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines.join("\n")
    }

    /// Lines with any text.
    pub fn len(&self) -> usize {
        self.lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The RGB of an indexed colour: the 16 basic colours tuned per theme, then the 6×6×6 cube and
/// the grey ramp.
pub fn indexed_rgb(i: u8, dark: bool) -> (u8, u8, u8) {
    const DARK: [(u8, u8, u8); 16] = [
        (0x3b, 0x40, 0x5c),
        (0xf0, 0x64, 0x70),
        (0x5c, 0xd6, 0x8f),
        (0xf0, 0xc0, 0x5a),
        (0x7c, 0x9c, 0xff),
        (0xc9, 0x8b, 0xf5),
        (0x5c, 0xd0, 0xe6),
        (0xd8, 0xdb, 0xea),
        (0x6b, 0x72, 0x99),
        (0xff, 0x8a, 0x95),
        (0x86, 0xe8, 0xb0),
        (0xff, 0xd8, 0x80),
        (0xa5, 0xb8, 0xff),
        (0xdd, 0xae, 0xff),
        (0x8c, 0xe4, 0xf2),
        (0xf7, 0xf8, 0xfe),
    ];
    const LIGHT: [(u8, u8, u8); 16] = [
        (0x1b, 0x20, 0x33),
        (0xc8, 0x32, 0x3f),
        (0x18, 0x79, 0x4e),
        (0x9a, 0x67, 0x00),
        (0x2b, 0x3f, 0xc4),
        (0x8a, 0x3f, 0xd1),
        (0x0b, 0x6e, 0x99),
        (0x64, 0x69, 0x79),
        (0x64, 0x69, 0x79),
        (0xe0, 0x45, 0x52),
        (0x1f, 0xa6, 0x7a),
        (0xb8, 0x6e, 0x00),
        (0x3b, 0x5b, 0xdb),
        (0xa6, 0x3d, 0x7a),
        (0x0f, 0xa3, 0xc2),
        (0x11, 0x16, 0x3a),
    ];
    match i {
        0..=15 => (if dark { DARK } else { LIGHT })[i as usize],
        16..=231 => {
            let k = i - 16;
            let v = |c: u8| if c == 0 { 0 } else { 55 + c * 40 };
            (v(k / 36), v((k / 6) % 6), v(k % 6))
        }
        _ => {
            let g = 8 + (i - 232) * 10;
            (g, g, g)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &Term) -> String {
        t.plain()
    }

    #[test]
    fn colours_and_styles() {
        let mut t = Term::default();
        t.feed(b"\x1b[1;31mred\x1b[0m plain \x1b[38;5;208mo\x1b[38;2;1;2;3mr\x1b[94mb");
        assert_eq!(text(&t), "red plain orb");
        let line = &t.lines[0];
        assert_eq!(line[0].1.fg, Color::Indexed(1));
        assert!(line[0].1.bold);
        assert_eq!(line[4].1, Style::default());
        assert_eq!(line[10].1.fg, Color::Indexed(208));
        assert_eq!(line[11].1.fg, Color::Rgb(1, 2, 3));
        assert_eq!(line[12].1.fg, Color::Indexed(12));
    }

    #[test]
    fn progress_bars_redraw_in_place() {
        let mut t = Term::default();
        t.feed(b"[=   ] 10%\r[==  ] 50%\r[====] 100%\n");
        t.feed(b"line\x1b[2K\rdone\n");
        t.feed(b"a\nb\x1b[1A\rA\n");
        assert_eq!(text(&t), "[====] 100%\ndone\nA\nb");
    }

    #[test]
    fn utf8_split_across_reads_and_junk() {
        let mut t = Term::default();
        let s = "héllo ✓".as_bytes();
        t.feed(&s[..2]);
        t.feed(&s[2..]);
        t.feed(b"\xff!\x1b]0;title\x07\x1b[?25l\ttab");
        assert_eq!(text(&t), "héllo ✓\u{FFFD}!       tab", "the tab stops at column 16");
    }

    #[test]
    fn output_is_capped() {
        let mut t = Term::default();
        for _ in 0..(MAX_LINES + 50) {
            t.feed(b"x\n");
        }
        assert!(t.lines.len() <= MAX_LINES);
        assert!(t.dropped > 0);
        t.feed(&vec![b'y'; MAX_COLS + 100]);
        assert!(t.lines.last().is_some_and(|l| l.len() <= MAX_COLS));
        t.feed(format!("\x1b[{}m", "1;".repeat(1000)).as_bytes());
    }
}
