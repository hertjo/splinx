//! The structure of a LaTeX source, as much as equation steps need: its atoms (one per thing that draws glyphs),
//! what each is (a relation, a binary operator, a fraction bar…), where it sits (on the line, in a numerator, in an
//! exponent…) and which additive term on which side of which relation it belongs to.
//!
//! [`parse`] also writes two sources typeset from it:
//! - [`Parsed::display`]: what the equation shows (the step marks `\cancel{…}` and `\morphid{name}{…}` taken out);
//! - [`Parsed::coded`]: the same with every atom in a colour of its own ([`atom_colour`]), so each glyph of the
//!   page can be traced back to the atom that drew it ([`atom_of_colour`]).
//!
//! The colours are set with `\color` alone, never with a group around an atom: in maths a group `{+}` turns an
//! operator into an ordinary symbol and changes the spacing, while the colour changes TeX makes are "whatsits" that
//! maths spacing ignores. An argument (a numerator, an exponent) is already a group, and is coded inside.
//!
//! Colours the source gives (`\color[HTML]{E8590C}`, `\color{red}`, `\textcolor[rgb]{1,0,0}{…}`) are presentation,
//! not structure: they are no atoms, their braces don't count, and terms compare equal with or without them
//! ([`strip_colours`]). Both pages keep them as written: the shown one draws its glyphs in them, and on the coded one
//! they change the colour stack exactly where they change it on the shown one (the same whatsits, so the same
//! spacing, even where xcolor's reset lands between a base and its script) while every atom's own colour replaces
//! the top of the stack right before the atom, so a colour the source gives never reaches a glyph there.
//!
//! The parser never fails: anything it doesn't know is an ordinary atom, and unbalanced braces end at the end.

use std::ops::Range;

use serde::Serialize;

/// What an atom is, for spacing and for choreography.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// A letter, digit or ordinary symbol.
    Ord,
    /// A binary operator: `+`, `-`, `\cdot`, `\times`, `\pm`.
    Bin,
    /// A relation: `=`, `<`, `\le`, `\approx`, `\to`.
    Rel,
    /// A big operator or a named function: `\sum`, `\int`, `\lim`, `\sin`.
    Op,
    /// An opening or closing delimiter: `(`, `[`, `\{`, `\left(`; closing: `)`, `\right]`.
    Open,
    Close,
    /// Punctuation: `,`, `;`.
    Punct,
    /// A fraction (its bar; the numerator and denominator are atoms of their own).
    Frac,
    /// A root (its sign and bar; the radicand is atoms of its own).
    Root,
    /// Text, a font command or an accented symbol taken whole (`\text{area}`, `\mathbf{E}`, `\hat{x}`).
    Word,
}

impl Role {
    pub fn id(self) -> &'static str {
        match self {
            Role::Ord => "ord",
            Role::Bin => "bin",
            Role::Rel => "rel",
            Role::Op => "op",
            Role::Open => "open",
            Role::Close => "close",
            Role::Punct => "punct",
            Role::Frac => "frac",
            Role::Root => "root",
            Role::Word => "word",
        }
    }
}

/// Where an atom sits: on the line or inside a structure (the innermost one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    #[default]
    Line,
    /// In a fraction's numerator / denominator.
    Num,
    Den,
    /// In a superscript / subscript.
    Sup,
    Sub,
    /// Under a root sign; in a root's index (`\sqrt[3]`).
    Radicand,
    Index,
}

impl Place {
    pub fn id(self) -> &'static str {
        match self {
            Place::Line => "line",
            Place::Num => "num",
            Place::Den => "den",
            Place::Sup => "sup",
            Place::Sub => "sub",
            Place::Radicand => "radicand",
            Place::Index => "index",
        }
    }

    /// Set smaller than the line (a script or a root's index).
    pub fn is_script(self) -> bool {
        matches!(self, Place::Sup | Place::Sub | Place::Index)
    }
}

/// One atom of a source (see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub struct Atom {
    /// Its bytes in the source (a command with its arguments for words; the command alone for fractions and roots).
    pub src: Range<u32>,
    pub role: Role,
    pub place: Place,
    /// How many structures it is inside (0: on the line).
    pub depth: u8,
    /// The structure (a fraction or root atom) it is inside, if any.
    pub parent: Option<u32>,
    /// Its term ([`Parsed::terms`]), if it is in one (relations and the signs between terms are not).
    pub term: Option<u32>,
    /// The `\morphid` name around it ([`Parsed::tags`]).
    pub tag: Option<u16>,
    /// The `\cancel{…}` around it: they are numbered in order, each struck as one.
    pub cancel: Option<u16>,
    /// Typeset in the colour of the atom before it: a letter after a letter (a digit after a digit) with nothing
    /// between, which TeX may kern together (a colour change between them would stop the kern). Its glyph follows
    /// that atom's on the page.
    pub joined: bool,
}

/// A top-level additive term: what lies between two signs, relations or commas on the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    /// The row (`\\` starts a new one), the side of the row's relations (0: before the first) and its place.
    pub row: u16,
    pub side: u16,
    /// Its sign: -1 after a minus (or a unary minus inside it), 1 otherwise.
    pub sign: i8,
    /// The atom of its sign (`+`, `-`, `\pm`), if it has one of its own.
    pub sign_atom: Option<u32>,
    /// Its atoms, `atoms.start..atoms.end` in [`Parsed::atoms`] (without the sign atom).
    pub atoms: Range<u32>,
    /// Its source without spacing, `\left`/`\right` or braces around single symbols: equal terms compare equal.
    pub norm: String,
}

/// A source parsed (see the module docs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parsed {
    pub atoms: Vec<Atom>,
    pub terms: Vec<Term>,
    /// `\morphid` names, in order of appearance.
    pub tags: Vec<String>,
    pub display: String,
    pub coded: String,
}

/// The colour commands of xcolor a source may colour terms with ([`P::colour`]).
const COLOURS: &[&str] = &["color", "textcolor"];

/// `src` without the colours it gives (`\color[model]{spec}`, `\textcolor[model]{spec}{text}` → `text`) and without
/// the braces of a group that only colours (`{\color{red} x}` → `x`): its structure.
pub fn strip_colours(src: &str) -> String {
    if !src.contains("color") {
        return src.to_string();
    }
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    // per open brace: dropped (it only colours) or kept
    let mut braces: Vec<bool> = vec![];
    // the group of `\textcolor`'s text is dropped when it opens
    let mut drop_next = false;
    let skip_space = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    // the end of the balanced group (or one token) at `i`
    let skip_arg = |i: usize| -> usize {
        let i = skip_space(i);
        match b.get(i) {
            None => i,
            Some(b'{') => {
                let mut depth = 0i32;
                let mut j = i;
                while j < b.len() {
                    match b[j] {
                        b'\\' => j += 1,
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                return j + 1;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                b.len()
            }
            Some(b'\\') => {
                let mut j = i + 1;
                while j < b.len() && b[j].is_ascii_alphabetic() {
                    j += 1;
                }
                // a control symbol: one character (whole, beyond ASCII)
                if j == i + 1 { (j + src[j..].chars().next().map_or(0, char::len_utf8)).min(b.len()) } else { j }
            }
            Some(_) => i + src[i..].chars().next().map_or(1, char::len_utf8),
        }
    };
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                let mut j = i + 1;
                while j < b.len() && b[j].is_ascii_alphabetic() {
                    j += 1;
                }
                let name = &src[i + 1..j];
                if j > i + 1 && COLOURS.contains(&name) {
                    // `{\color…` opening a group of its own (not an argument): the group only colours
                    if name == "color" && out.ends_with('{') && braces.last() == Some(&false) && !is_argument(&out[..out.len() - 1]) {
                        out.pop();
                        if let Some(last) = braces.last_mut() {
                            *last = true;
                        }
                    }
                    let mut k = skip_space(j);
                    if b.get(k) == Some(&b'[') {
                        k = src[k..].find(']').map_or(b.len(), |e| k + e + 1);
                    }
                    k = skip_arg(k);
                    if name == "textcolor" {
                        let t = skip_space(k);
                        if b.get(t) == Some(&b'{') {
                            drop_next = true;
                            k = t;
                        }
                    }
                    i = k;
                    continue;
                }
                let end = if j > i + 1 { j } else { (i + 1 + src[i + 1..].chars().next().map_or(0, char::len_utf8)).min(b.len()) };
                out.push_str(&src[i..end]);
                i = end;
            }
            b'{' => {
                braces.push(drop_next);
                if !drop_next {
                    out.push('{');
                }
                drop_next = false;
                i += 1;
            }
            b'}' => {
                if !braces.pop().unwrap_or(false) {
                    out.push('}');
                }
                i += 1;
            }
            _ => {
                let w = src[i..].chars().next().map_or(1, char::len_utf8);
                out.push_str(&src[i..i + w]);
                i += w;
            }
        }
    }
    out
}

/// Is a group written after `before` an argument (of a command, a script, or a second or optional one)?
fn is_argument(before: &str) -> bool {
    let t = before.trim_end();
    let letters = t.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    t.ends_with(['^', '_', '}', ']']) || (letters.len() < t.len() && letters.ends_with('\\'))
}

/// Most atoms coded in one source: the colours stay apart in steps of 4 per channel.
pub const MAX_ATOMS: usize = 64 * 64 * 60;

/// The colour atom `i` is typeset in, `0xRRGGBB`: channels in steps of 4 (the page rounds colours to percentages),
/// blue never below 2 (never black, the colour of everything uncoded).
pub fn atom_colour(i: usize) -> u32 {
    let k = (i + 1) as u32;
    let (r, g, b) = (4 * (k % 64), 4 * ((k / 64) % 64), 4 * (k / 4096) + 2);
    (r << 16) | (g << 8) | b
}

/// The atom a glyph of colour `rgb` was typeset for ([`atom_colour`]), if the colour is one.
pub fn atom_of_colour(rgb: u32) -> Option<usize> {
    let (r, g, b) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
    let near = |v: u32| (v + 2) / 4;
    // b = 4n + 2, off by one at most after rounding
    if !(1..=254).contains(&b) || b % 4 == 0 {
        return None;
    }
    let (kr, kg, kb) = (near(r), near(g), (b - 1) / 4);
    if r.abs_diff(4 * kr) > 1 || g.abs_diff(4 * kg) > 1 || b.abs_diff(4 * kb + 2) > 1 || kr >= 64 || kg >= 64 {
        return None;
    }
    let k = kr + 64 * kg + 4096 * kb;
    (k >= 1).then(|| (k - 1) as usize).filter(|i| *i < MAX_ATOMS)
}

/// The specials that make `rgb` the colour of what follows: the colour on top of the driver's colour stack replaced
/// (see the module docs).
pub fn colour_special(rgb: u32) -> String {
    let ch = |v: u32| f64::from(v & 0xFF) / 255.0;
    format!("\\special{{color pop}}\\special{{color push rgb {:.4} {:.4} {:.4}}}", ch(rgb >> 16), ch(rgb >> 8), ch(rgb))
}

/// The coded source a page is typeset from: `coded` between a colour push and its pop, so the pops before each
/// atom always have a colour to replace.
pub fn coded_page(coded: &str) -> String {
    format!("\\special{{color push rgb 0 0 0}}{coded}\\special{{color pop}}")
}

/// A term's shown source without colours ([`strip_colours`]), spacing, sizing, alignment, unbalanced braces (the term
/// was cut out of a longer source) or braces around a single symbol in a script: equal terms compare equal.
pub fn norm(src: &str) -> String {
    let src = strip_colours(src);
    let mut t = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() || c == '&' {
            continue;
        }
        if c == '\\' {
            let mut name = String::new();
            while let Some(&n) = chars.peek() {
                if n.is_ascii_alphabetic() {
                    name.push(n);
                    chars.next();
                } else {
                    break;
                }
            }
            if name.is_empty() {
                if let Some(n) = chars.next()
                    && !matches!(n, ',' | ';' | '!' | ':' | ' ')
                {
                    t.push('\\');
                    t.push(n);
                }
                continue;
            }
            if SIZED.contains(&name.as_str()) || QUIET.contains(&name.as_str()) {
                continue;
            }
            t.push('\\');
            t.push_str(&name);
            while chars.peek().is_some_and(|n| n.is_whitespace()) {
                chars.next();
            }
            if chars.peek().is_some_and(|n| n.is_ascii_alphanumeric()) {
                t.push(' ');
            }
            continue;
        }
        t.push(c);
    }
    // braces: drop unmatched closing ones, close the open ones
    let mut v: Vec<char> = Vec::with_capacity(t.len() + 4);
    let mut depth = 0usize;
    let mut prev = ' ';
    for c in t.chars() {
        match c {
            '{' if prev != '\\' => depth += 1,
            '}' if prev != '\\' => {
                if depth == 0 {
                    prev = c;
                    continue;
                }
                depth -= 1;
            }
            _ => {}
        }
        v.push(c);
        prev = c;
    }
    v.extend(std::iter::repeat_n('}', depth));
    // x^{2} → x^2
    let mut out = String::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        if matches!(v[i], '^' | '_')
            && v.get(i + 1) == Some(&'{')
            && v.get(i + 3) == Some(&'}')
            && v.get(i + 2).is_some_and(|c| *c != '\\' && *c != '{')
        {
            out.push(v[i]);
            out.push(v[i + 2]);
            i += 4;
            continue;
        }
        out.push(v[i]);
        i += 1;
    }
    out
}

/// Commands with two arguments drawn as a fraction.
const FRACS: &[&str] = &["frac", "dfrac", "tfrac", "cfrac", "binom", "dbinom", "tbinom"];
/// Commands taken whole with their one argument (text, fonts, accents).
const WORDS: &[&str] = &[
    "text",
    "textrm",
    "textbf",
    "textit",
    "textsf",
    "texttt",
    "mathrm",
    "mathbf",
    "mathbb",
    "mathcal",
    "mathit",
    "mathsf",
    "mathtt",
    "mathfrak",
    "mathscr",
    "boldsymbol",
    "bm",
    "operatorname",
    "hat",
    "bar",
    "vec",
    "dot",
    "ddot",
    "tilde",
    "check",
    "breve",
    "acute",
    "grave",
    "widehat",
    "widetilde",
    "overline",
    "underline",
    "overrightarrow",
    "overleftarrow",
    "mbox",
];
/// Commands that draw nothing of their own (spacing, style, size).
const QUIET: &[&str] = &[
    ",",
    ";",
    ":",
    "!",
    " ",
    "quad",
    "qquad",
    "enspace",
    "thinspace",
    "medspace",
    "thickspace",
    "negthinspace",
    "limits",
    "nolimits",
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "scriptscriptstyle",
    "nonumber",
    "notag",
    "hfill",
    "relax",
    "strut",
    "mathstrut",
    "phantom",
    "hphantom",
    "vphantom",
];
/// Sized delimiters: the command and the delimiter after it are one atom.
const SIZED: &[&str] = &["left", "right", "middle", "big", "Big", "bigg", "Bigg", "bigl", "bigr", "Bigl", "Bigr", "biggl", "biggr", "Biggl", "Biggr"];
const RELS: &[&str] = &[
    "le",
    "leq",
    "ge",
    "geq",
    "ne",
    "neq",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "cong",
    "propto",
    "to",
    "rightarrow",
    "leftarrow",
    "Rightarrow",
    "Leftarrow",
    "iff",
    "implies",
    "impliedby",
    "mapsto",
    "in",
    "notin",
    "subset",
    "subseteq",
    "supset",
    "supseteq",
    "ll",
    "gg",
    "mid",
    "parallel",
    "perp",
    "leftrightarrow",
    "Leftrightarrow",
    "longrightarrow",
    "coloneqq",
    "lessapprox",
    "doteq",
];
const BINS: &[&str] = &[
    "pm", "mp", "cdot", "times", "div", "cup", "cap", "wedge", "vee", "land", "lor", "setminus", "circ", "oplus", "otimes", "ast", "star", "bullet",
];
const OPS: &[&str] = &[
    "sum",
    "prod",
    "int",
    "iint",
    "iiint",
    "oint",
    "lim",
    "liminf",
    "limsup",
    "max",
    "min",
    "sup",
    "inf",
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "arcsin",
    "arccos",
    "arctan",
    "sinh",
    "cosh",
    "tanh",
    "log",
    "ln",
    "exp",
    "det",
    "dim",
    "ker",
    "deg",
    "gcd",
    "arg",
    "Pr",
    "bigcup",
    "bigcap",
    "coprod",
    "bigoplus",
    "bigotimes",
];
const OPENS: &[&str] = &["{", "langle", "lfloor", "lceil", "lvert", "lVert"];
const CLOSES: &[&str] = &["}", "rangle", "rfloor", "rceil", "rvert", "rVert"];

/// What amsmath's `\rightdelim@` takes for a closing delimiter after dots (besides `)` and `]`).
const RIGHT_DELIMS: &[&str] =
    &["rbrack", "}", "rbrace", "rangle", "rceil", "rfloor", "rgroup", "rmoustache", "right", "bigr", "biggr", "Bigr", "Biggr"];

/// The parser's state: the source, what it writes and where it is.
struct P<'a> {
    s: &'a str,
    b: &'a [u8],
    out: Parsed,
    /// Each `\morphid` name's index.
    tag: Option<u16>,
    cancel: Option<u16>,
    cancels: u16,
    /// Atoms of the current term, the line's state for term splitting.
    row: u16,
    side: u16,
    term_start: Option<u32>,
    term_sign: i8,
    sign_atom: Option<u32>,
    /// Parentheses open on the line (terms split only outside them).
    parens: u32,
    /// The role of the last atom on the line (unary minus detection).
    last_line_role: Option<Role>,
    /// What it writes, and where in `display` the current term starts.
    display: String,
    coded: String,
    term_display: usize,
    /// A colour command came after the last atom: the next doesn't join it (it must have a tracing colour of its own:
    /// the source's colour comes between them).
    colour_break: bool,
}

/// Parse `src` (see the module docs). `bare` is maths without delimiters (typeset between `$…$`); otherwise text
/// mode with maths between `$…$`, `\(…\)`, `\[…\]` or in environments.
pub fn parse(src: &str, bare: bool) -> Parsed {
    let mut p = P {
        s: src,
        b: src.as_bytes(),
        out: Parsed::default(),
        tag: None,
        cancel: None,
        cancels: 0,
        row: 0,
        side: 0,
        term_start: None,
        term_sign: 1,
        sign_atom: None,
        parens: 0,
        last_line_role: None,
        display: String::with_capacity(src.len()),
        coded: String::with_capacity(src.len() * 4),
        term_display: 0,
        colour_break: false,
    };
    p.list(0, src.len(), bare, Ctx { place: Place::Line, depth: 0, parent: None });
    p.end_term();
    p.out.display = std::mem::take(&mut p.display);
    p.out.coded = std::mem::take(&mut p.coded);
    p.out
}

#[derive(Clone, Copy)]
struct Ctx {
    place: Place,
    depth: u8,
    parent: Option<u32>,
}

impl<'a> P<'a> {
    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }

    fn text(&self, r: Range<usize>) -> &'a str {
        self.s.get(r).unwrap_or("")
    }

    /// The command name at `i` (a backslash): (name, the index after it).
    fn command(&self, i: usize) -> (&'a str, usize) {
        let mut j = i + 1;
        if self.at(j).is_ascii_alphabetic() {
            while self.at(j).is_ascii_alphabetic() {
                j += 1;
            }
            (self.text(i + 1..j), j)
        } else {
            // a control symbol: one character (whole, beyond ASCII)
            let w = self.s.get(j..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
            (self.text(i + 1..(j + w).min(self.b.len())), (j + w).min(self.b.len()))
        }
    }

    fn skip_space(&self, mut i: usize, end: usize) -> usize {
        while i < end && self.at(i).is_ascii_whitespace() {
            i += 1;
        }
        i
    }

    /// The balanced group `{…}` at `i`: the inside's range and the index after the group (the end when unbalanced).
    fn group(&self, i: usize, end: usize) -> (Range<usize>, usize) {
        let mut depth = 0i32;
        let mut j = i;
        while j < end {
            match self.at(j) {
                b'\\' => {
                    j += 2;
                    continue;
                }
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (i + 1..j, j + 1);
                    }
                }
                _ => {}
            }
            j += 1;
        }
        (i + 1..end, end)
    }

    /// One argument at `i`: a group's inside, or one token. (its range, the index after it, braced?)
    fn arg(&self, i: usize, end: usize) -> (Range<usize>, usize) {
        let i = self.skip_space(i, end);
        match self.at(i) {
            _ if i >= end => (i..i, i),
            b'{' => self.group(i, end),
            b'\\' => {
                let (_, j) = self.command(i);
                (i..j, j)
            }
            _ => {
                let w = self.s.get(i..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
                (i..i + w, i + w)
            }
        }
    }

    /// An optional argument `[…]` at `i` (skipping spaces): its inside and the index after it.
    fn optional(&self, i: usize, end: usize) -> Option<(Range<usize>, usize)> {
        let i = self.skip_space(i, end);
        if self.at(i) != b'[' {
            return None;
        }
        let mut depth = 0;
        for j in i..end {
            match self.at(j) {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                b']' if depth == 0 => return Some((i + 1..j, j + 1)),
                _ => {}
            }
        }
        None
    }

    /// A new atom; on the line it joins (or starts, or ends) a term.
    fn atom(&mut self, src: Range<usize>, role: Role, cx: Ctx) -> u32 {
        let i = self.out.atoms.len() as u32;
        let joined = self.joins(&src);
        self.colour_break = false;
        if self.out.atoms.len() < MAX_ATOMS && !joined {
            self.coded.push_str(&colour_special(atom_colour(i as usize)));
        }
        let mut term = None;
        if cx.depth == 0 {
            let opens = matches!(role, Role::Open) && !src.is_empty();
            let closes = matches!(role, Role::Close);
            let splits = self.parens == 0
                && match role {
                    Role::Rel | Role::Punct => true,
                    // a binary + or - between terms; after a relation, an opening or at the start it is unary
                    Role::Bin => {
                        self.is_sign(&src) && self.last_line_role.is_some_and(|r| !matches!(r, Role::Rel | Role::Bin | Role::Open | Role::Punct))
                    }
                    _ => false,
                };
            if splits {
                self.end_term();
                match role {
                    Role::Rel => self.side += 1,
                    Role::Bin => {
                        self.term_sign = if self.text(src.clone()).contains('-') || self.text(src.clone()).contains("mp") { -1 } else { 1 };
                        self.sign_atom = Some(i);
                    }
                    _ => {}
                }
            } else {
                if role == Role::Bin && self.is_sign(&src) && self.term_start.is_none() && self.text(src.clone()) == "-" {
                    // a unary minus starts the term with a negative sign
                    self.term_sign = -self.term_sign;
                    self.sign_atom = Some(i);
                } else {
                    if self.term_start.is_none() {
                        self.term_start = Some(i);
                        self.term_display = self.display.len();
                    }
                    term = Some(self.out.terms.len() as u32);
                }
                if opens {
                    self.parens += 1;
                }
                if closes {
                    self.parens = self.parens.saturating_sub(1);
                }
            }
            self.last_line_role = Some(role);
        } else {
            term = self.term_start.map(|_| self.out.terms.len() as u32);
        }
        self.out.atoms.push(Atom {
            src: src.start as u32..src.end as u32,
            role,
            place: cx.place,
            depth: cx.depth,
            parent: cx.parent,
            term,
            tag: self.tag,
            cancel: self.cancel,
            joined,
        });
        i
    }

    /// Does an atom at `src` join the atom before it ([`Atom::joined`])?
    fn joins(&self, src: &Range<usize>) -> bool {
        let Some(prev) = self.out.atoms.last() else { return false };
        if self.colour_break {
            return false;
        }
        let kind = |t: &str| match t.as_bytes() {
            [c] if c.is_ascii_alphabetic() => 1,
            [c] if c.is_ascii_digit() => 2,
            _ => 0,
        };
        let (k0, k1) = (kind(self.text(prev.src.start as usize..prev.src.end as usize)), kind(self.text(src.clone())));
        k0 != 0
            && k0 == k1
            && self.text(prev.src.end as usize..src.start).bytes().all(|b| b.is_ascii_whitespace())
            // the same list: not across a script, a group or a mark
            && self.coded.trim_end().ends_with(self.text(prev.src.start as usize..prev.src.end as usize))
    }

    fn is_sign(&self, src: &Range<usize>) -> bool {
        matches!(self.text(src.clone()), "+" | "-" | "\\pm" | "\\mp")
    }

    /// Maths opens or closes (`$`, `\(`, `\)`, `\[`, `\]`): the term being read ends there, so its text (and its
    /// normalised form) doesn't take in the delimiter. Otherwise the last term of `$a - b = c$` reads `c$`, and `b` in `$a = c + b$` doesn't
    /// match the `b` of `$a - b = c$`.
    fn maths_edge(&mut self, cx: Ctx) {
        if cx.depth == 0 {
            self.end_term();
            self.last_line_role = None;
        }
    }

    /// Close the term being read (if any) and start afresh.
    fn end_term(&mut self) {
        if let Some(start) = self.term_start.take() {
            let end = self.out.atoms.len() as u32;
            let norm = norm(self.display.get(self.term_display..).unwrap_or(""));
            self.out.terms.push(Term { row: self.row, side: self.side, sign: self.term_sign, sign_atom: self.sign_atom, atoms: start..end, norm });
        }
        self.term_sign = 1;
        self.sign_atom = None;
        self.parens = 0;
    }

    /// The list `start..end` in maths (`math`) or text mode, written to `display` and `coded`.
    fn list(&mut self, start: usize, end: usize, math: bool, cx: Ctx) {
        let mut i = start;
        let mut math = math;
        while i < end {
            let c = self.at(i);
            // maths delimiters switch the mode
            if c == b'$' {
                let n = if self.at(i + 1) == b'$' { 2 } else { 1 };
                self.maths_edge(cx);
                math = !math;
                let t = self.text(i..i + n);
                self.display.push_str(t);
                self.coded.push_str(t);
                i += n;
                continue;
            }
            // `\)` and `\]` close inline and display maths
            if math && c == b'\\' && matches!(self.at(i + 1), b')' | b']') {
                self.maths_edge(cx);
                math = false;
                let t = self.text(i..i + 2);
                self.display.push_str(t);
                self.coded.push_str(t);
                i += 2;
                continue;
            }
            if c.is_ascii_whitespace() || c == b'&' || c == b'~' {
                let t = self.text(i..i + 1);
                self.display.push_str(t);
                self.coded.push_str(t);
                i += 1;
                continue;
            }
            if !math {
                if c == b'\\' {
                    let (name, j) = self.command(i);
                    if COLOURS.contains(&name) {
                        i = self.colour(name == "textcolor", i, j, end, false, cx);
                        continue;
                    }
                    if matches!(name, "(" | "[") {
                        self.maths_edge(cx);
                        math = true;
                    } else if matches!(name, ")" | "]") {
                        math = false;
                    } else if name == "begin" || name == "end" {
                        let (env, k) = self.group(self.skip_space(j, end), end);
                        let env = self.text(env).trim_end_matches('*');
                        if matches!(env, "equation" | "align" | "gather" | "multline" | "eqnarray" | "displaymath" | "math") {
                            math = name == "begin";
                        }
                        let t = self.text(i..k);
                        self.display.push_str(t);
                        self.coded.push_str(t);
                        i = k;
                        continue;
                    }
                    let t = self.text(i..j);
                    self.display.push_str(t);
                    self.coded.push_str(t);
                    i = j;
                    continue;
                }
                // a character of text: an atom of its own
                let w = self.s.get(i..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
                let t = self.text(i..i + w).to_string();
                self.atom(i..i + w, Role::Word, cx);
                self.display.push_str(&t);
                self.coded.push_str(&t);
                i += w;
                continue;
            }
            i = self.math_item(i, end, cx);
        }
    }

    /// One item of a maths list at `i`; the index after it.
    fn math_item(&mut self, i: usize, end: usize, cx: Ctx) -> usize {
        let c = self.at(i);
        let inner = |place: Place, parent: Option<u32>| Ctx { place, depth: cx.depth.saturating_add(1), parent };
        match c {
            b'^' | b'_' => {
                let braced = self.at(self.skip_space(i + 1, end)) == b'{';
                let (r, j) = self.arg(i + 1, end);
                let place = if c == b'^' { Place::Sup } else { Place::Sub };
                let mark = if c == b'^' { "^{" } else { "_{" };
                // shown as written (`x^2` stays: the same page as the plain source); coded always in braces
                self.display.push_str(if braced { mark } else { &mark[..1] });
                self.coded.push_str(mark);
                let parent = self.out.atoms.len().checked_sub(1).map(|k| k as u32);
                self.list(r.start, r.end, true, inner(place, parent));
                if braced {
                    self.display.push('}');
                }
                self.coded.push('}');
                j
            }
            b'{' => {
                let (r, j) = self.group(i, end);
                self.display.push('{');
                self.coded.push('{');
                self.list(r.start, r.end, true, cx);
                self.display.push('}');
                self.coded.push('}');
                j
            }
            b'}' => {
                // unbalanced: kept as written
                self.display.push('}');
                self.coded.push('}');
                i + 1
            }
            b'\\' => self.math_command(i, end, cx),
            _ => {
                let w = self.s.get(i..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
                let t = self.text(i..i + w).to_string();
                let role = match c {
                    b'+' | b'-' | b'*' => Role::Bin,
                    b'=' | b'<' | b'>' => Role::Rel,
                    b'(' | b'[' => Role::Open,
                    b')' | b']' => Role::Close,
                    b',' | b';' => Role::Punct,
                    b'|' => Role::Ord,
                    _ => Role::Ord,
                };
                if c == b'\'' {
                    // a prime is a superscript of what comes before: nothing may come between (it stays that atom's)
                    self.display.push_str(&t);
                    self.coded.push_str(&t);
                    return i + w;
                }
                self.atom(i..i + w, role, cx);
                self.display.push_str(&t);
                self.coded.push_str(&t);
                i + w
            }
        }
    }

    fn math_command(&mut self, i: usize, end: usize, cx: Ctx) -> usize {
        let (name, j) = self.command(i);
        let name = name.to_string();
        let inner = |place: Place, parent: Option<u32>| Ctx { place, depth: cx.depth.saturating_add(1), parent };
        let n = name.as_str();
        if n == "\\" || n == "cr" {
            // a new row: terms start afresh
            self.end_term();
            self.row = self.row.saturating_add(1);
            self.side = 0;
            self.last_line_role = None;
            let t = self.text(i..j).to_string();
            self.display.push_str(&t);
            self.coded.push_str(&t);
            // an optional [length] after \\ stays as it is
            if let Some((_, k)) = self.optional(j, end) {
                let t = self.text(j..k).to_string();
                self.display.push_str(&t);
                self.coded.push_str(&t);
                return k;
            }
            return j;
        }
        if n == "begin" || n == "end" {
            let (env, mut k) = self.group(self.skip_space(j, end), end);
            let env = self.text(env).to_string();
            if n == "begin" && matches!(env.as_str(), "array" | "tabular") {
                let (_, k2) = self.group(self.skip_space(k, end), end);
                k = k2;
            }
            if cx.depth == 0 {
                self.end_term();
                self.last_line_role = None;
            }
            let t = self.text(i..k);
            self.display.push_str(t);
            self.coded.push_str(t);
            return k;
        }
        if COLOURS.contains(&n) {
            return self.colour(n == "textcolor", i, j, end, true, cx);
        }
        if n == "morphid" {
            let (name_r, k) = self.arg(j, end);
            let (body, k) = self.arg(k, end);
            let tag_name = self.text(name_r).trim().to_string();
            let idx = match self.out.tags.iter().position(|t| *t == tag_name) {
                Some(p) => p,
                None => {
                    self.out.tags.push(tag_name);
                    self.out.tags.len() - 1
                }
            };
            let saved = self.tag;
            self.tag = u16::try_from(idx).ok();
            self.list(body.start, body.end, true, cx);
            self.tag = saved;
            return k;
        }
        if n == "cancel" {
            let (body, k) = self.arg(j, end);
            let saved = self.cancel;
            self.cancel = Some(self.cancels);
            self.cancels = self.cancels.saturating_add(1);
            self.list(body.start, body.end, true, cx);
            self.cancel = saved;
            return k;
        }
        if QUIET.contains(&n) {
            // phantoms take their argument along, unseen
            let k = if matches!(n, "phantom" | "hphantom" | "vphantom") { self.arg(j, end).1 } else { j };
            let t = self.text(i..k).to_string();
            self.display.push_str(&t);
            self.coded.push_str(&t);
            return k;
        }
        if SIZED.contains(&n) {
            // the delimiter after it belongs to it
            let k = self.skip_space(j, end);
            let k = if self.at(k) == b'\\' { self.command(k).1 } else { (k + 1).min(end) };
            let role = if n.starts_with("left") || n.ends_with('l') {
                Role::Open
            } else if n == "right" || n.ends_with('r') {
                Role::Close
            } else {
                Role::Ord
            };
            let t = self.text(i..k).to_string();
            // `\left.` draws nothing
            if !t.ends_with('.') {
                self.atom(i..k, role, cx);
            } else if role == Role::Open && cx.depth == 0 {
                self.parens += 1;
            } else if role == Role::Close && cx.depth == 0 {
                self.parens = self.parens.saturating_sub(1);
            }
            self.display.push_str(&t);
            self.coded.push_str(&t);
            return k;
        }
        if FRACS.contains(&n) {
            let me = self.atom(i..j, Role::Frac, cx);
            let (a, k) = self.arg(j, end);
            let (b, k) = self.arg(k, end);
            let head = format!("\\{n}{{");
            self.display.push_str(&head);
            self.coded.push_str(&head);
            self.list(a.start, a.end, true, inner(Place::Num, Some(me)));
            // the bar is drawn after the numerator: back to the fraction's colour
            self.coded.push_str(&colour_special(atom_colour(me as usize)));
            self.display.push_str("}{");
            self.coded.push_str("}{");
            self.list(b.start, b.end, true, inner(Place::Den, Some(me)));
            self.display.push('}');
            self.coded.push('}');
            return k;
        }
        if n == "sqrt" {
            let me = self.atom(i..j, Role::Root, cx);
            self.display.push_str("\\sqrt");
            self.coded.push_str("\\sqrt");
            let mut k = j;
            if let Some((idx, after)) = self.optional(j, end) {
                self.display.push('[');
                self.coded.push('[');
                self.list(idx.start, idx.end, true, inner(Place::Index, Some(me)));
                // the sign is drawn after the index
                self.coded.push_str(&colour_special(atom_colour(me as usize)));
                self.display.push(']');
                self.coded.push(']');
                k = after;
            }
            let (a, k) = self.arg(k, end);
            self.display.push('{');
            self.coded.push('{');
            self.list(a.start, a.end, true, inner(Place::Radicand, Some(me)));
            self.display.push('}');
            self.coded.push('}');
            return k;
        }
        if WORDS.contains(&n) {
            let (_, k) = self.arg(j, end);
            let t = self.text(i..k).to_string();
            let role = if n == "operatorname" { Role::Op } else { Role::Word };
            self.atom(i..k, role, cx);
            self.display.push_str(&t);
            self.coded.push_str(&t);
            return k;
        }
        let role = if RELS.contains(&n) {
            Role::Rel
        } else if BINS.contains(&n) {
            Role::Bin
        } else if OPS.contains(&n) {
            Role::Op
        } else if OPENS.contains(&n) {
            Role::Open
        } else if CLOSES.contains(&n) {
            Role::Close
        } else {
            Role::Ord
        };
        let t = self.text(i..j).to_string();
        self.atom(i..j, role, cx);
        self.display.push_str(&t);
        // `\dots` looks at what follows to choose its dots, which in the coded source is a colour: choose for it.
        if n == "dots" {
            self.coded.push_str(self.dots(j, end))
        } else {
            self.coded.push_str(&t)
        }
        // amsmath's dots put a thin space after themselves before a closing bracket (and the dots of a sum or product,
        // or the ones `\dotso` sets, before `,` `;` `.`), which in the coded source is a colour: put it there for them
        if self.dots_space(n, j) {
            self.coded.push_str("\\,");
        }
        j
    }

    /// Whether amsmath's dots command `\n` ending at `j` puts a thin space after itself (`\extrap@`, `\extra@`): before
    /// a closing bracket, `\right`, a `\bigr`-sized one or the end of the maths; `\cdots`, `\dotsb`, `\dotsm` and
    /// `\dotso` also before `,` `;` `.`, `\dotsc` before `;` `.`.
    fn dots_space(&self, n: &str, j: usize) -> bool {
        let k = self.skip_space(j, self.b.len());
        let closes = match self.at(k) {
            0 => k >= self.b.len(),
            b')' | b']' | b'$' => true,
            b'\\' => {
                let (name, _) = self.command(k);
                RIGHT_DELIMS.contains(&name)
            }
            _ => false,
        };
        let punct = |set: &[u8]| set.contains(&self.at(k));
        match n {
            "cdots" | "dotsb" | "dotsm" | "dotso" => closes || punct(b",;."),
            "dotsc" => closes || punct(b";."),
            // `\dots` before a bracket sets `\dotso`'s low dots, the thin space after them
            "dots" => closes,
            _ => false,
        }
    }

    /// A colour command at `i` (its name ends at `j`; `text`: `\textcolor` with its text) in maths (`math`) or text
    /// mode: written to both pages as it is, no atom (see the module docs); the index after it.
    fn colour(&mut self, text: bool, i: usize, j: usize, end: usize, math: bool, cx: Ctx) -> usize {
        let k = self.optional(j, end).map_or(j, |(_, after)| after);
        let (_, k) = self.arg(k, end);
        let head = self.text(i..k);
        self.display.push_str(head);
        self.coded.push_str(head);
        self.colour_break = true;
        if !text {
            return k;
        }
        // its text, atoms of their own
        let (body, after) = self.arg(k, end);
        self.display.push('{');
        self.coded.push('{');
        self.list(body.start, body.end, math, cx);
        self.display.push('}');
        self.coded.push('}');
        self.colour_break = true;
        after
    }

    /// The dots amsmath's `\dots` sets before what follows `i`: centred before an operator or relation, low otherwise.
    fn dots(&self, i: usize, end: usize) -> &'static str {
        let k = self.skip_space(i, end);
        let centred = match self.at(k) {
            b'+' | b'-' | b'=' | b'<' | b'>' | b'*' => true,
            b'\\' => {
                let (name, _) = self.command(k);
                BINS.contains(&name) || RELS.contains(&name) || matches!(name, "int" | "oint" | "iint" | "cdot")
            }
            _ => false,
        };
        if centred { "\\cdots" } else { "\\ldots" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles(p: &Parsed) -> Vec<&'static str> {
        p.atoms.iter().map(|a| a.role.id()).collect()
    }

    fn texts<'a>(src: &'a str, p: &Parsed) -> Vec<&'a str> {
        p.atoms.iter().map(|a| &src[a.src.start as usize..a.src.end as usize]).collect()
    }

    #[test]
    fn a_linear_equation_has_terms_on_two_sides() {
        let s = "2x + 3 = 7";
        let p = parse(s, true);
        assert_eq!(texts(s, &p), ["2", "x", "+", "3", "=", "7"]);
        assert_eq!(roles(&p), ["ord", "ord", "bin", "ord", "rel", "ord"]);
        let t: Vec<(&str, u16, i8)> = p.terms.iter().map(|t| (t.norm.as_str(), t.side, t.sign)).collect();
        assert_eq!(t, [("2x", 0, 1), ("3", 0, 1), ("7", 1, 1)]);
        assert_eq!(p.terms[1].sign_atom, Some(2));
        assert_eq!(p.atoms[2].term, None, "the sign between terms belongs to none");
        assert_eq!(p.atoms[3].term, Some(1));
        assert_eq!(p.display, s);
    }

    #[test]
    fn signs_and_unary_minus() {
        let p = parse("-x = 5 - 3", true);
        let t: Vec<(&str, u16, i8)> = p.terms.iter().map(|t| (t.norm.as_str(), t.side, t.sign)).collect();
        assert_eq!(t, [("x", 0, -1), ("5", 1, 1), ("3", 1, -1)]);
        assert_eq!(p.terms[0].sign_atom, Some(0));
        let p = parse("x = -3 \\pm 2", true);
        let t: Vec<(&str, i8)> = p.terms.iter().map(|t| (t.norm.as_str(), t.sign)).collect();
        assert_eq!(t, [("x", 1), ("3", -1), ("2", 1)]);
        let p = parse("a \\mp b", true);
        assert_eq!(p.terms[1].sign, -1);
    }

    #[test]
    fn brackets_keep_their_terms_together() {
        let p = parse("3(x - 1) = \\left(x + \\frac{b}{2a}\\right)^2", true);
        let t: Vec<&str> = p.terms.iter().map(|t| t.norm.as_str()).collect();
        assert_eq!(t, ["3(x-1)", "(x+\\frac{b}{2a})^2"]);
        assert_eq!(p.terms[1].side, 1);
    }

    #[test]
    fn structures_give_places_and_parents() {
        let s = "\\frac{a}{b} + x^2 + \\sqrt[3]{y}";
        let p = parse(s, true);
        assert_eq!(texts(s, &p), ["\\frac", "a", "b", "+", "x", "2", "+", "\\sqrt", "3", "y"]);
        let places: Vec<&str> = p.atoms.iter().map(|a| a.place.id()).collect();
        assert_eq!(places, ["line", "num", "den", "line", "line", "sup", "line", "line", "index", "radicand"]);
        assert_eq!(p.atoms[1].parent, Some(0));
        assert_eq!(p.atoms[5].parent, Some(4), "a script's parent is its base");
        assert_eq!(p.atoms[9].parent, Some(7));
        assert_eq!(p.atoms[1].depth, 1);
        assert_eq!(p.atoms[1].term, Some(0), "inside a structure: the term of the structure");
        assert_eq!(p.terms.len(), 3);
    }

    #[test]
    fn cancel_and_morphid_mark_atoms_and_leave_the_display() {
        let s = "\\frac{\\cancel{3}x}{\\cancel{3}} = \\morphid{r}{y + 1}";
        let p = parse(s, true);
        assert_eq!(p.display, "\\frac{3x}{3} = y + 1");
        let cancelled: Vec<&str> = p.atoms.iter().filter(|a| a.cancel.is_some()).map(|a| &s[a.src.start as usize..a.src.end as usize]).collect();
        assert_eq!(cancelled, ["3", "3"]);
        let groups: Vec<u16> = p.atoms.iter().filter_map(|a| a.cancel).collect();
        assert_eq!(groups, [0, 1], "each \\cancel is struck as one");
        assert_eq!(p.tags, ["r"]);
        assert_eq!(p.atoms.iter().filter(|a| a.tag == Some(0)).count(), 3);
        assert!(!p.coded.contains("cancel") && !p.coded.contains("morphid"));
    }

    #[test]
    fn rows_restart_the_sides() {
        let p = parse("\\begin{aligned} y &= mx + c \\\\ y - c &= mx \\end{aligned}", true);
        let t: Vec<(&str, u16, u16)> = p.terms.iter().map(|t| (t.norm.as_str(), t.row, t.side)).collect();
        assert_eq!(t, [("y", 0, 0), ("mx", 0, 1), ("c", 0, 1), ("y", 1, 0), ("c", 1, 0), ("mx", 1, 1)]);
    }

    #[test]
    fn text_mode_codes_characters_and_maths() {
        let s = "Hello $x^2$";
        let p = parse(s, false);
        assert_eq!(texts(s, &p), ["H", "e", "l", "l", "o", "x", "2"]);
        assert_eq!(p.display, s);
    }

    #[test]
    fn terms_end_where_maths_ends() {
        // inline maths: the closing delimiter isn't part of the last term, so terms compare as in bare maths
        let bare = parse("a - b = c", true);
        let want: Vec<(&str, i8, u16)> = bare.terms.iter().map(|t| (t.norm.as_str(), t.sign, t.side)).collect();
        assert_eq!(want, vec![("a", 1, 0), ("b", -1, 0), ("c", 1, 1)]);
        for src in ["$a - b = c$", "$$a - b = c$$", "\\(a - b = c\\)", "\\[a - b = c\\]", "$a - {\\color[HTML]{C8643F}b} = c$"] {
            let p = parse(src, false);
            let got: Vec<(&str, i8, u16)> = p.terms.iter().map(|t| (t.norm.as_str(), t.sign, t.side)).collect();
            assert_eq!(got, want, "{src}");
            assert!(p.terms[1].sign_atom.is_some(), "{src}: the minus is the sign of b");
        }
        // two pieces of maths in one source: each ends its own term
        let p = parse("$x + 1$ and $y$", false);
        assert!(p.terms.iter().all(|t| !t.norm.contains('$')), "{:?}", p.terms);
    }

    #[test]
    fn norms_ignore_spacing_sizing_and_braces() {
        let a = parse("\\left( x \\right) + {y}^{2} + a\\,b", true);
        let b = parse("(x) + y^2 + ab", true);
        let na: Vec<&str> = a.terms.iter().map(|t| t.norm.as_str()).collect();
        let nb: Vec<&str> = b.terms.iter().map(|t| t.norm.as_str()).collect();
        assert_eq!(na, nb);
        assert_eq!(parse("\\sin x", true).terms[0].norm, "\\sin x");
    }

    #[test]
    fn the_coded_source_colours_every_atom_without_groups() {
        let p = parse("x^2 + 1", true);
        assert_eq!(p.coded.matches("color push").count(), 4);
        assert!(!p.coded.contains("\\color"), "no \\color: its reset would come between a base and its script");
        assert!(p.coded.contains("^{"));
        // the fraction's colour comes back after the numerator, for the bar
        let p = parse("\\frac{a}{b}", true);
        let c = colour_special(atom_colour(0));
        assert_eq!(p.coded.matches(c.as_str()).count(), 2);
        // letters next to letters (digits next to digits) share a colour: TeX may kern them
        let p = parse("mx + 12", true);
        let joined: Vec<bool> = p.atoms.iter().map(|a| a.joined).collect();
        assert_eq!(joined, [false, true, false, false, true]);
        assert_eq!(p.coded.matches("color push").count(), 3);
        assert!(!parse("m^2x", true).atoms[2].joined, "not across a script");
        assert!(parse("d f", true).atoms[1].joined, "spaces don't count in maths");
        // primes are not coded apart from what they follow
        assert_eq!(parse("f'(x)", true).atoms.len(), 4);
        // \dots chooses its dots before the colour of what follows comes between
        assert!(parse("a + \\dots + b", true).coded.contains("\\cdots"));
        assert!(parse("a, \\dots, b", true).coded.contains("\\ldots"));
        // before a closing bracket amsmath's dots add a thin space, which the colour before the bracket would hide
        assert!(parse("(a + \\cdots)", true).coded.contains("\\cdots\\,"));
        assert!(parse("\\Bigl(a + \\cdots \\Bigr)", true).coded.contains("\\cdots\\,"));
        assert!(parse("(a, \\dots)", true).coded.contains("\\ldots\\,"));
        assert!(parse("a + \\cdots", true).coded.ends_with("\\cdots\\,"), "the end of the maths");
        assert!(!parse("a + \\cdots + b", true).coded.contains("\\cdots\\,"));
        assert!(!parse("(a + \\ldots)", true).coded.contains("\\ldots\\,"), "\\ldots looks at nothing");
    }

    /// Colours the source gives are no atoms and change no structure: the same atoms, places and terms as without.
    #[test]
    fn colours_are_presentation_not_structure() {
        let plain = parse("x^2 + 1 = y", true);
        let terms = |p: &Parsed| p.terms.iter().map(|t| (t.norm.clone(), t.side, t.sign)).collect::<Vec<_>>();
        let places = |p: &Parsed| p.atoms.iter().map(|a| (a.place, a.depth, a.parent, a.term)).collect::<Vec<_>>();
        for s in [
            "{\\color[HTML]{E8590C} x^2} + 1 = y",
            "\\textcolor[HTML]{E8590C}{x^2} + 1 = y",
            "\\textcolor{red}{x^2} + 1 = y",
            "{\\color{red}x}^2 + 1 = y",
            "x^{\\color[rgb]{1,0,0}2} + 1 = \\color{teal} y",
            "{\\color{red} x^2 + 1} = y",
        ] {
            let p = parse(s, true);
            assert_eq!(texts(s, &p), ["x", "2", "+", "1", "=", "y"], "{s}");
            assert_eq!(roles(&p), roles(&plain), "{s}");
            assert_eq!(places(&p), places(&plain), "{s}");
            assert_eq!(terms(&p), terms(&plain), "{s}");
            assert_eq!(p.display, s, "shown as written");
            // both pages keep the colours; each atom still has its own tracing colour
            assert!(p.coded.contains(if s.contains("textcolor") { "\\textcolor" } else { "\\color" }), "{s}: {}", p.coded);
            assert_eq!(p.coded.matches("color push").count(), 6, "{s}: {}", p.coded);
        }
        // a colour between two letters keeps them apart (each its own tracing colour)
        assert!(!parse("m\\color{red}x", true).atoms[1].joined);
        // a part named for steps, coloured
        let s = "\\morphid{q}{\\textcolor[HTML]{E8590C}{x^2}} = y - 1";
        let p = parse(s, true);
        assert_eq!(p.tags, ["q"]);
        assert_eq!(p.atoms.iter().filter(|a| a.tag == Some(0)).map(|a| &s[a.src.start as usize..a.src.end as usize]).collect::<Vec<_>>(), ["x", "2"]);
        assert_eq!(p.display, "\\textcolor[HTML]{E8590C}{x^2} = y - 1");
        assert!(p.coded.contains("\\textcolor[HTML]{E8590C}{") && !p.coded.contains("morphid"), "{}", p.coded);
        // in text
        let s = "Area \\textcolor{red}{big}";
        assert_eq!(texts(s, &parse(s, false)), ["A", "r", "e", "a", "b", "i", "g"]);
    }

    #[test]
    fn stripping_colours_leaves_the_structure() {
        assert_eq!(strip_colours("{\\color[HTML]{E8590C} x^2} + 1"), " x^2 + 1");
        assert_eq!(strip_colours("2{\\color{red}x}"), "2x");
        assert_eq!(strip_colours("\\frac{\\color{red}a}{b}"), "\\frac{a}{b}", "an argument keeps its braces");
        assert_eq!(strip_colours("x^{\\color{red}2}"), "x^{2}");
        assert_eq!(strip_colours("\\textcolor[rgb]{1,0,0}{x} + \\textcolor{red}{\\frac{a}{b}}"), "x + \\frac{a}{b}");
        assert_eq!(strip_colours("a + \\color{teal} b"), "a +  b");
        assert_eq!(strip_colours("\\colorbox{red}{x} \\{y\\}"), "\\colorbox{red}{x} \\{y\\}", "only colours go");
        assert_eq!(norm("{\\color[HTML]{E8590C} x^2}"), "x^2");
        assert_eq!(norm("2\\textcolor{red}{x}"), "2x");
        assert_eq!(norm("x^{\\color{red}2}"), "x^2");
        for s in ["\\color", "\\textcolor{", "{\\color[", "\\textcolor[a]{b}", "}{\\color{x}"] {
            let _ = strip_colours(s);
        }
    }

    #[test]
    fn colours_round_trip_through_page_rounding() {
        for i in (0..MAX_ATOMS).step_by(97).chain([0, 1, 63, 64, 4095, 4096]) {
            let c = atom_colour(i);
            assert_ne!(c, 0);
            assert_eq!(atom_of_colour(c), Some(i), "{i}");
            // a channel off by one after the page's percentages
            for shift in [16, 8, 0] {
                let ch = (c >> shift) & 0xFF;
                if ch < 255 {
                    assert_eq!(atom_of_colour(c + (1 << shift)), Some(i), "{i} +1 at {shift}");
                }
                if ch > 0 {
                    assert_eq!(atom_of_colour(c - (1 << shift)), Some(i), "{i} -1 at {shift}");
                }
            }
        }
        assert_eq!(atom_of_colour(0), None, "black is uncoded");
        assert_eq!(atom_of_colour(0xFF0000), None);
    }

    #[test]
    fn anything_parses_without_panicking() {
        let pieces = [
            "\\frac",
            "{",
            "}",
            "^",
            "_",
            "\\left(",
            "\\right",
            "x",
            "+",
            "=",
            "\\sqrt[",
            "]",
            "$",
            "\\",
            "é",
            "\\cancel",
            "\\morphid{",
            "&",
            "\\\\",
            "\\text{",
            "'",
            "\\dots",
            "\\color[",
            "\\textcolor{",
            "{\\color{red}",
            "\\textcolor{red}\\é",
        ];
        let mut seed = 7u64;
        for _ in 0..3000 {
            let mut s = String::new();
            for _ in 0..(seed % 12) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                s.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
            }
            for bare in [true, false] {
                let p = parse(&s, bare);
                for a in &p.atoms {
                    assert!(
                        a.src.end as usize <= s.len() && s.is_char_boundary(a.src.start as usize) && s.is_char_boundary(a.src.end as usize),
                        "{s}"
                    );
                }
                for t in &p.terms {
                    assert!(t.atoms.end as usize <= p.atoms.len());
                }
            }
        }
    }
}
