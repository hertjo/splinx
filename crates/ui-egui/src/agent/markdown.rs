//! The agent's Markdown as blocks the panel draws: headings, paragraphs, lists (with task
//! boxes), quotes, fenced code, tables, rules and display math; inline bold, italic,
//! strikethrough, code, links and math. Parsed by pulldown-cmark once per message text (the
//! panel caches the blocks), never per frame.
//!
//! Colours: a `#RRGGBB` code anywhere in the text (a table of brand colours, a list, inline code)
//! becomes its own span carrying the colour, so the view draws a small chip of it next to the code;
//! a fenced block tagged `palette` (or `colors`/`colours`) is a [`Block::Palette`], one row per line.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// How a piece of inline text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    /// Inline TeX (`$…$`), typeset when the panel can.
    pub math: bool,
    /// A `#RRGGBB` code: the colour its chip shows.
    pub swatch: Option<[u8; 3]>,
}

/// A run of inline text with one style (and maybe a link).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: Style,
    pub link: Option<String>,
}

/// Inline content: spans in order.
pub type Inlines = Vec<Span>;

/// Column alignment of a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        text: Inlines,
    },
    Paragraph(Inlines),
    /// `start`: the first number of an ordered list. Each item is blocks; `task` is its checkbox.
    List {
        start: Option<u64>,
        items: Vec<(Option<bool>, Vec<Block>)>,
    },
    Quote(Vec<Block>),
    Code {
        lang: Option<String>,
        text: String,
    },
    /// Display TeX (`$$…$$`).
    Math(String),
    /// A fenced ```` ```palette ```` block: its lines, each with chips for its colours.
    Palette(Vec<Inlines>),
    Table {
        aligns: Vec<Align>,
        head: Vec<Inlines>,
        rows: Vec<Vec<Inlines>>,
    },
    Rule,
}

/// Blocks kept of one message, and nesting followed (deeper lists and quotes flatten).
const MAX_BLOCKS: usize = 5_000;
const MAX_DEPTH: usize = 16;

/// A container being filled while parsing.
enum Frame {
    Root(Vec<Block>),
    Quote(Vec<Block>),
    List { start: Option<u64>, items: Vec<(Option<bool>, Vec<Block>)> },
    Item { task: Option<bool>, blocks: Vec<Block>, loose: Inlines },
    Paragraph(Inlines),
    Heading(u8, Inlines),
    Code { lang: Option<String>, text: String },
    Table { aligns: Vec<Align>, head: Vec<Inlines>, rows: Vec<Vec<Inlines>>, row: Vec<Inlines>, cell: Inlines, in_head: bool },
}

struct Builder {
    stack: Vec<Frame>,
    style: Style,
    link: Option<String>,
    style_stack: Vec<Style>,
    count: usize,
}

impl Builder {
    fn inlines(&mut self) -> Option<&mut Inlines> {
        match self.stack.last_mut()? {
            Frame::Paragraph(i) | Frame::Heading(_, i) => Some(i),
            Frame::Item { loose, .. } => Some(loose),
            Frame::Table { cell, .. } => Some(cell),
            _ => None,
        }
    }

    /// Inline text outside a paragraph (a tight list item's text) or inside one.
    fn text(&mut self, text: &str, extra: Style) {
        if let Some(Frame::Code { text: t, .. }) = self.stack.last_mut() {
            t.push_str(text);
            return;
        }
        let style = Style { code: self.style.code || extra.code, math: extra.math, ..self.style };
        let link = self.link.clone();
        if self.inlines().is_none() {
            // Text straight in a container (shouldn't happen with CommonMark): a paragraph.
            self.stack.push(Frame::Paragraph(vec![]));
        }
        if let Some(inl) = self.inlines() {
            match inl.last_mut() {
                Some(last) if last.style == style && last.link == link => last.text.push_str(text),
                _ => inl.push(Span { text: text.to_string(), style, link }),
            }
        }
    }

    fn push_block(&mut self, b: Block) {
        if self.count >= MAX_BLOCKS || matches!(&b, Block::Paragraph(i) if i.is_empty()) {
            return;
        }
        self.count += 1;
        match self.stack.last_mut() {
            Some(Frame::Root(v) | Frame::Quote(v)) => v.push(b),
            Some(Frame::Item { blocks, loose, .. }) => {
                if !loose.is_empty() {
                    blocks.push(Block::Paragraph(std::mem::take(loose)));
                }
                blocks.push(b);
            }
            _ => {}
        }
    }

    fn close(&mut self) {
        let Some(frame) = self.stack.pop() else { return };
        let block = match frame {
            Frame::Root(v) => {
                // Never popped while parsing; keep it.
                self.stack.push(Frame::Root(v));
                return;
            }
            Frame::Paragraph(i) => Block::Paragraph(i),
            Frame::Heading(l, i) => Block::Heading { level: l, text: i },
            Frame::Quote(v) => Block::Quote(v),
            Frame::List { start, items } => Block::List { start, items },
            Frame::Code { lang, text } if lang.as_deref().is_some_and(is_palette_lang) => Block::Palette(
                text.lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(64)
                    .map(|l| vec![Span { text: l.trim_end().to_string(), style: Style::default(), link: None }])
                    .collect(),
            ),
            Frame::Code { lang, text } => Block::Code { lang, text },
            Frame::Table { aligns, head, rows, .. } => Block::Table { aligns, head, rows },
            Frame::Item { task, mut blocks, loose } => {
                if !loose.is_empty() {
                    blocks.push(Block::Paragraph(loose));
                }
                if let Some(Frame::List { items, .. }) = self.stack.last_mut() {
                    items.push((task, blocks));
                }
                return;
            }
        };
        self.push_block(block);
    }

    fn depth(&self) -> usize {
        self.stack.iter().filter(|f| matches!(f, Frame::Quote(_) | Frame::List { .. })).count()
    }
}

fn heading_level(l: HeadingLevel) -> u8 {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// `text` as blocks.
pub fn parse(text: &str) -> Vec<Block> {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_MATH;
    let mut b = Builder { stack: vec![Frame::Root(vec![])], style: Style::default(), link: None, style_stack: vec![], count: 0 };
    let mut skip_depth = 0usize;
    for ev in Parser::new_ext(text, opts) {
        match ev {
            Event::Start(tag) => {
                let deep = b.depth() >= MAX_DEPTH;
                match tag {
                    Tag::Paragraph => {
                        if !matches!(b.stack.last(), Some(Frame::Table { .. })) {
                            b.stack.push(Frame::Paragraph(vec![]));
                        }
                    }
                    Tag::Heading { level, .. } => b.stack.push(Frame::Heading(heading_level(level), vec![])),
                    Tag::BlockQuote(_) if !deep => b.stack.push(Frame::Quote(vec![])),
                    Tag::BlockQuote(_) => skip_depth += 1,
                    Tag::CodeBlock(kind) => {
                        let lang = match kind {
                            CodeBlockKind::Fenced(l) => Some(l.split_whitespace().next().unwrap_or("").to_string()).filter(|l| !l.is_empty()),
                            CodeBlockKind::Indented => None,
                        };
                        b.stack.push(Frame::Code { lang, text: String::new() });
                    }
                    Tag::List(start) if !deep => b.stack.push(Frame::List { start, items: vec![] }),
                    Tag::List(_) => skip_depth += 1,
                    Tag::Item => b.stack.push(Frame::Item { task: None, blocks: vec![], loose: vec![] }),
                    Tag::Table(aligns) => b.stack.push(Frame::Table {
                        aligns: aligns
                            .iter()
                            .map(|a| match a {
                                Alignment::Center => Align::Center,
                                Alignment::Right => Align::Right,
                                _ => Align::Left,
                            })
                            .collect(),
                        head: vec![],
                        rows: vec![],
                        row: vec![],
                        cell: vec![],
                        in_head: false,
                    }),
                    Tag::TableHead => {
                        if let Some(Frame::Table { in_head, .. }) = b.stack.last_mut() {
                            *in_head = true;
                        }
                    }
                    Tag::TableRow | Tag::TableCell => {}
                    Tag::Emphasis | Tag::Strong | Tag::Strikethrough => {
                        b.style_stack.push(b.style);
                        match tag {
                            Tag::Emphasis => b.style.italic = true,
                            Tag::Strong => b.style.bold = true,
                            _ => b.style.strike = true,
                        }
                    }
                    Tag::Link { dest_url, .. } => b.link = Some(dest_url.to_string()),
                    Tag::Image { dest_url, .. } => {
                        b.link = Some(dest_url.to_string());
                    }
                    _ => {}
                }
            }
            Event::End(end) => match end {
                TagEnd::Paragraph => {
                    if matches!(b.stack.last(), Some(Frame::Paragraph(_))) {
                        b.close();
                    }
                }
                TagEnd::Heading(_) | TagEnd::CodeBlock | TagEnd::Item | TagEnd::Table => b.close(),
                TagEnd::BlockQuote(_) | TagEnd::List(_) => {
                    if skip_depth > 0 {
                        skip_depth -= 1;
                    } else {
                        b.close();
                    }
                }
                TagEnd::TableHead => {
                    if let Some(Frame::Table { head, row, in_head, .. }) = b.stack.last_mut() {
                        if !row.is_empty() {
                            *head = std::mem::take(row);
                        }
                        *in_head = false;
                    }
                }
                TagEnd::TableRow => {
                    if let Some(Frame::Table { rows, row, .. }) = b.stack.last_mut() {
                        rows.push(std::mem::take(row));
                    }
                }
                TagEnd::TableCell => {
                    if let Some(Frame::Table { row, cell, head, in_head, .. }) = b.stack.last_mut() {
                        let c = std::mem::take(cell);
                        if *in_head {
                            head.push(c);
                        } else {
                            row.push(c);
                        }
                    }
                }
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => b.style = b.style_stack.pop().unwrap_or_default(),
                TagEnd::Link | TagEnd::Image => b.link = None,
                _ => {}
            },
            Event::Text(t) => b.text(&t, Style::default()),
            Event::Code(t) => b.text(&t, Style { code: true, ..Style::default() }),
            Event::InlineMath(t) => b.text(&t, Style { math: true, ..Style::default() }),
            Event::DisplayMath(t) => {
                // A display formula splits the paragraph it sits in.
                let in_para = matches!(b.stack.last(), Some(Frame::Paragraph(_)));
                if in_para {
                    b.close();
                }
                b.push_block(Block::Math(t.trim().to_string()));
                if in_para {
                    b.stack.push(Frame::Paragraph(vec![]));
                }
            }
            Event::SoftBreak => b.text(" ", Style::default()),
            Event::HardBreak => b.text("\n", Style::default()),
            Event::Rule => b.push_block(Block::Rule),
            Event::TaskListMarker(done) => {
                if let Some(Frame::Item { task, .. }) = b.stack.last_mut() {
                    *task = Some(done);
                }
            }
            Event::Html(t) | Event::InlineHtml(t) => b.text(&t, Style::default()),
            _ => {}
        }
    }
    // Close whatever an unfinished (streaming) message left open.
    while b.stack.len() > 1 {
        b.close();
    }
    let mut blocks: Vec<Block> = match b.stack.pop() {
        Some(Frame::Root(v)) => v.into_iter().filter(|bl| !matches!(bl, Block::Paragraph(i) if i.is_empty())).collect(),
        _ => vec![],
    };
    if text.contains('#') {
        swatch_blocks(&mut blocks);
    }
    blocks
}

/// Fence tags whose block is a [`Block::Palette`].
fn is_palette_lang(lang: &str) -> bool {
    matches!(lang.to_ascii_lowercase().as_str(), "palette" | "colors" | "colours")
}

/// The `#RRGGBB` codes in `text`: their byte ranges and colours. A code stands alone: not inside
/// a word, an entity (`&#123456;`) or a longer hex run (`#RRGGBBAA`, `#1234567`).
pub fn hex_colors(text: &str) -> Vec<(std::ops::Range<usize>, [u8; 3])> {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while let Some(off) = text[i..].find('#') {
        let at = i + off;
        i = at + 1;
        let end = at + 7;
        if end > bytes.len() || !bytes[at + 1..end].iter().all(u8::is_ascii_hexdigit) {
            continue;
        }
        let before = at.checked_sub(1).map(|p| bytes[p]);
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'&' | b'#' | b'_')) {
            continue;
        }
        if bytes.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
            continue;
        }
        let h = |k: usize| u8::from_str_radix(&text[at + 1 + 2 * k..at + 3 + 2 * k], 16).unwrap_or(0);
        out.push((at..end, [h(0), h(1), h(2)]));
        i = end;
    }
    out
}

/// `inlines` with every colour code split into its own span carrying the colour (formulas kept).
fn swatchify(inlines: &mut Inlines) {
    if !inlines.iter().any(|s| !s.style.math && s.text.contains('#')) {
        return;
    }
    let mut out = Vec::with_capacity(inlines.len() + 2);
    for span in inlines.drain(..) {
        let hits = if span.style.math { vec![] } else { hex_colors(&span.text) };
        if hits.is_empty() {
            out.push(span);
            continue;
        }
        let mut last = 0;
        for (r, rgb) in hits {
            if r.start > last {
                out.push(Span { text: span.text[last..r.start].to_string(), ..span.clone() });
            }
            out.push(Span { text: span.text[r.clone()].to_string(), style: Style { swatch: Some(rgb), ..span.style }, link: span.link.clone() });
            last = r.end;
        }
        if last < span.text.len() {
            out.push(Span { text: span.text[last..].to_string(), ..span });
        }
    }
    *inlines = out;
}

/// [`swatchify`] every run of inline text in `blocks`.
fn swatch_blocks(blocks: &mut [Block]) {
    for b in blocks {
        match b {
            Block::Heading { text, .. } | Block::Paragraph(text) => swatchify(text),
            Block::List { items, .. } => items.iter_mut().for_each(|(_, inner)| swatch_blocks(inner)),
            Block::Quote(inner) => swatch_blocks(inner),
            Block::Palette(lines) => lines.iter_mut().for_each(swatchify),
            Block::Table { head, rows, .. } => {
                head.iter_mut().for_each(swatchify);
                rows.iter_mut().flatten().for_each(swatchify);
            }
            Block::Code { .. } | Block::Math(_) | Block::Rule => {}
        }
    }
}

/// The plain text of `inlines`.
pub fn plain(inlines: &Inlines) -> String {
    inlines.iter().map(|s| s.text.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(text: &str) -> Span {
        Span { text: text.into(), style: Style::default(), link: None }
    }

    #[test]
    fn headings_paragraphs_and_inline_styles() {
        let b = parse("# Title\n\nSome **bold**, *italic*, `code`, ~~gone~~ and a [link](https://x.org).");
        assert_eq!(b[0], Block::Heading { level: 1, text: vec![span("Title")] });
        let Block::Paragraph(p) = &b[1] else { panic!("{b:?}") };
        assert!(p.iter().any(|s| s.text == "bold" && s.style.bold));
        assert!(p.iter().any(|s| s.text == "italic" && s.style.italic));
        assert!(p.iter().any(|s| s.text == "code" && s.style.code));
        assert!(p.iter().any(|s| s.text == "gone" && s.style.strike));
        assert!(p.iter().any(|s| s.text == "link" && s.link.as_deref() == Some("https://x.org")));
    }

    #[test]
    fn lists_tasks_quotes_rules_and_code() {
        let b = parse("1. one\n2. two\n   - nested\n\n- [x] done\n- [ ] todo\n\n> quoted\n\n---\n\n```rust\nfn x() {}\n```\n");
        let Block::List { start: Some(1), items } = &b[0] else { panic!("{b:?}") };
        assert_eq!(items.len(), 2);
        assert!(matches!(&items[1].1[1], Block::List { start: None, .. }), "{:?}", items[1]);
        let Block::List { items: tasks, .. } = &b[1] else { panic!() };
        assert_eq!((tasks[0].0, tasks[1].0), (Some(true), Some(false)));
        assert!(matches!(&b[2], Block::Quote(q) if matches!(&q[0], Block::Paragraph(_))));
        assert_eq!(b[3], Block::Rule);
        assert_eq!(b[4], Block::Code { lang: Some("rust".into()), text: "fn x() {}\n".into() });
    }

    #[test]
    fn tables_keep_their_alignment() {
        let b = parse("| a | b |\n|:--|--:|\n| 1 | **2** |\n");
        let Block::Table { aligns, head, rows } = &b[0] else { panic!("{b:?}") };
        assert_eq!(aligns, &[Align::Left, Align::Right]);
        assert_eq!(plain(&head[1]), "b");
        assert!(rows[0][1][0].style.bold);
    }

    #[test]
    fn math_inline_and_display() {
        let b = parse("Euler: $e^{i\\pi}+1=0$ and\n\n$$\\int_0^1 x\\,dx$$\n");
        let Block::Paragraph(p) = &b[0] else { panic!("{b:?}") };
        assert!(p.iter().any(|s| s.style.math && s.text == "e^{i\\pi}+1=0"));
        assert!(b.iter().any(|x| matches!(x, Block::Math(m) if m == "\\int_0^1 x\\,dx")), "{b:?}");
    }

    #[test]
    fn colour_codes_stand_alone() {
        let hits = |t: &str| hex_colors(t).into_iter().map(|(r, c)| (t[r].to_string(), c)).collect::<Vec<_>>();
        assert_eq!(hits("main #A31F34, ink `#1e1b26`."), [("#A31F34".into(), [0xA3, 0x1F, 0x34]), ("#1e1b26".into(), [0x1E, 0x1B, 0x26])]);
        assert_eq!(hits("#00FF00"), [("#00FF00".into(), [0, 255, 0])]);
        for no in ["#12345", "#1234567", "#AABBCCDD", "x#AABBCC", "&#123456;", "issue #123", "#GGHHII", "##AABBCC", "#AABBCC_x", "#"] {
            assert!(hits(no).is_empty(), "{no}");
        }
        assert_eq!(hits("#AABBCC#DDEEFF").len(), 1, "a code glued to the next is one code, then a word");
        assert_eq!(hits("é #ABCDEF ü").len(), 1, "multibyte text around a code");
    }

    #[test]
    fn colour_codes_get_their_own_spans_in_text_tables_and_code() {
        let b = parse("Main **#A31F34** and `#8A8B8C`.\n\n| Role | Hex | RGB |\n|---|---|---|\n| main | `#A31F34` | 163, 31, 52 |\n");
        let Block::Paragraph(p) = &b[0] else { panic!("{b:?}") };
        let chips: Vec<_> = p.iter().filter_map(|s| s.style.swatch.map(|c| (s.text.as_str(), c, s.style.bold, s.style.code))).collect();
        assert_eq!(chips, [("#A31F34", [163, 31, 52], true, false), ("#8A8B8C", [138, 139, 140], false, true)]);
        assert_eq!(plain(p), "Main #A31F34 and #8A8B8C.", "the text is unchanged");
        let Block::Table { rows, .. } = &b[1] else { panic!("{b:?}") };
        assert_eq!(rows[0][1][0].style.swatch, Some([163, 31, 52]));
        assert_eq!(rows[0][2][0].style.swatch, None);
        let math = parse("$x \\# AABBCC$ and $\\#AABBCC$");
        let Block::Paragraph(m) = &math[0] else { panic!() };
        assert!(m.iter().all(|s| s.style.swatch.is_none()), "formulas stay as they are: {m:?}");
        let fenced = parse("```css\ncolor: #A31F34;\n```");
        assert!(matches!(&fenced[0], Block::Code { .. }), "other code blocks stay code");
    }

    #[test]
    fn palette_blocks_are_rows_with_chips() {
        let b = parse("```palette\nmain    #A31F34  rgb(163, 31, 52)\n\naccent  #8A8B8C\nno colour here\n```\n");
        let Block::Palette(rows) = &b[0] else { panic!("{b:?}") };
        assert_eq!(rows.len(), 3, "blank lines dropped");
        assert_eq!(plain(&rows[0]), "main    #A31F34  rgb(163, 31, 52)");
        assert_eq!(rows[0].iter().filter_map(|s| s.style.swatch).collect::<Vec<_>>(), [[163, 31, 52]]);
        assert!(rows[2].iter().all(|s| s.style.swatch.is_none()));
        assert!(matches!(parse("```Colours\n#000000\n```")[0], Block::Palette(_)));
        assert!(matches!(parse("```palette\n#00000")[0], Block::Palette(_)), "still streaming");
    }

    #[test]
    fn unfinished_and_hostile_input_is_fine() {
        assert!(matches!(parse("```py\nhalf")[0], Block::Code { .. }));
        let deep = ">".repeat(500) + " x";
        assert!(!parse(&deep).is_empty());
        let many = "- a\n".repeat(20_000);
        assert!(parse(&many).len() <= MAX_BLOCKS);
        assert!(parse("").is_empty());
    }
}
