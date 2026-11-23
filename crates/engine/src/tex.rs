//! LaTeX typesetting for live equations ([`splinx_doc::equation`]).
//!
//! The pipeline is the figure package's (`clients/python/splinx/tex.py`): tectonic compiles a
//! standalone document, pdftocairo turns its PDF into SVG, and the SVG's glyphs become one path in
//! typeset space (points, y down, the box's top-left at the origin, at 10 pt). The page is scaled
//! up [`PAGE_SCALE`] times (`\scalebox`) and the outlines scaled back: pdftocairo hints glyphs to
//! its unit grid, which at 1 unit = 1 pt moved and resized glyphs by up to half a point (a glyph
//! came out differently in two labels). Results are cached
//! on disk under the same names in the same folder (`$SPLINX_TEX_CACHE`, default `tex` in the
//! cache folder, [`crate::storage`]), so a label a script typeset is ready in the app and back.
//!
//! [`Typesetter`] memoizes results in memory and is shared (`Arc`) with the threads that typeset
//! in the background: the desktop app never runs LaTeX on its UI thread. Commands look results up
//! with [`Typesetter::cached`] and only typeset themselves where blocking is fine (headless
//! sessions, [`crate::Session::tex_blocking`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use splinx_doc::eqmorph::parse::{self as eqparse, Parsed};
use splinx_doc::eqmorph::{self, Glyph, GlyphKind, Spanned};
use splinx_doc::equation::{EqBox, TYPESET_SIZE};
use splinx_geom::{Affine, BezPath, Point};

/// How many times larger the page is typeset than the outlines are read (see the module docs).
pub const PAGE_SCALE: f64 = 10.0;

/// The preamble with `graphicx` (for `\scalebox`) when it doesn't load it.
fn with_graphicx(head: &str) -> String {
    if head.contains("graphicx") {
        return head.to_string();
    }
    match head.rfind("\\begin{document}") {
        Some(i) => format!("{}\\usepackage{{graphicx}}\n{}", &head[..i], &head[i..]),
        None => head.to_string(),
    }
}

/// What to typeset: a preamble (`\documentclass` to `\begin{document}`) and a LaTeX source. Always
/// at [`TYPESET_SIZE`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TexKey {
    pub head: String,
    pub latex: String,
}

impl TexKey {
    pub fn new(head: impl Into<String>, latex: impl Into<String>) -> Self {
        Self { head: head.into(), latex: latex.into() }
    }

    /// The complete LaTeX document. It writes the box's height and depth to the log ([`BOX_LINE`]):
    /// the baseline, which the glyphs alone don't give (an equation may start with a fraction).
    pub fn source(&self) -> String {
        let k = TYPESET_SIZE;
        format!(
            "{}\\fontsize{{{k:.1}}}{{{:.2}}}\\selectfont\n\\sbox0{{\\scalebox{{{PAGE_SCALE:.0}}}{{{}}}}}\\immediate\\write-1{{{BOX_LINE} \\the\\ht0,\\the\\dp0}}\\usebox0\n\\end{{document}}\n",
            with_graphicx(&self.head),
            k * 1.2,
            escape(&math_mode(&self.latex))
        )
    }

    /// The name of its files in the cache: the figure package's (`sha1("head|10.0|x10|latex")[:16]`).
    pub fn cache_name(&self) -> String {
        let s = format!("{}|{:.1}|x{PAGE_SCALE:.0}|{}", self.head, TYPESET_SIZE, escape(&math_mode(&self.latex)));
        sha1_hex(s.as_bytes())[..16].to_string()
    }
}

/// An equation typeset: its glyph outlines in typeset space, the box TeX reported, and which part of the outlines is
/// which glyph (in page order; empty for outlines a caller sent).
#[derive(Clone, Debug, PartialEq)]
pub struct Typeset {
    pub path: BezPath,
    pub bx: EqBox,
    pub glyphs: Vec<Glyph>,
}

impl Typeset {
    /// Outlines, glyph boxes and box scaled by `k` (a page typeset larger, read back at 10 pt).
    pub fn scaled(self, k: f64) -> Self {
        if (k - 1.0).abs() < 1e-12 {
            return self;
        }
        let EqBox { width, height, baseline } = self.bx;
        let glyphs = self.glyphs.into_iter().map(|g| Glyph { bbox: Affine::scale(k).transform_rect_bbox(g.bbox), ..g }).collect();
        Self { path: Affine::scale(k) * self.path, bx: EqBox { width: width * k, height: height * k, baseline: baseline * k }, glyphs }
    }
}

/// Why typesetting failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TexFailure {
    /// LaTeX rejected the source (the first error of its log). The same source fails again, so
    /// this is remembered.
    Latex(String),
    /// The tools are missing or failed to run; trying again later may work.
    Tool(String),
}

impl TexFailure {
    pub fn message(&self) -> &str {
        match self {
            TexFailure::Latex(m) | TexFailure::Tool(m) => m,
        }
    }
}

/// Runs LaTeX (or reads a cache): the SVG pdftocairo makes of `key`'s page. Blocking.
pub trait TexRunner: Send + Sync {
    fn svg(&self, key: &TexKey) -> Result<String, TexFailure>;

    /// How many times larger than typeset space its SVG is ([`PAGE_SCALE`] for real LaTeX).
    fn page_scale(&self) -> f64 {
        1.0
    }
}

/// Most results kept in memory; the oldest half goes when it fills up.
const MEMO_MAX: usize = 4096;

/// Typesets with a [`TexRunner`] and remembers the results (see the module docs).
pub struct Typesetter {
    runner: Option<Arc<dyn TexRunner>>,
    memo: Mutex<Memo>,
}

#[derive(Default)]
struct Memo {
    map: HashMap<TexKey, Result<Arc<Typeset>, String>>,
    order: Vec<TexKey>,
}

impl Default for Typesetter {
    /// Tectonic on the desktop, nothing on the web.
    fn default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::new(Some(Arc::new(TectonicRunner::default())))
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::new(None)
        }
    }
}

impl Typesetter {
    pub fn new(runner: Option<Arc<dyn TexRunner>>) -> Self {
        Self { runner, memo: Mutex::new(Memo::default()) }
    }

    /// Can it typeset at all (false on the web)?
    pub fn available(&self) -> bool {
        self.runner.is_some()
    }

    fn memo(&self) -> std::sync::MutexGuard<'_, Memo> {
        // A thread that panicked while holding the lock left a consistent map: keep using it.
        self.memo.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The result for `key` if it's known (typeset before in this process). Never blocks on LaTeX.
    pub fn cached(&self, key: &TexKey) -> Option<Result<Arc<Typeset>, String>> {
        self.memo().map.get(key).cloned()
    }

    /// Remember a result typeset elsewhere (outlines a script sent along with its source).
    pub fn remember(&self, key: TexKey, t: Arc<Typeset>) {
        self.store(key, Ok(t));
    }

    fn store(&self, key: TexKey, r: Result<Arc<Typeset>, String>) {
        let mut m = self.memo();
        if m.map.len() >= MEMO_MAX {
            let old: Vec<TexKey> = m.order.drain(..MEMO_MAX / 2).collect();
            for k in old {
                m.map.remove(&k);
            }
        }
        if m.map.insert(key.clone(), r).is_none() {
            m.order.push(key);
        }
    }

    /// Typeset `key` (blocking: LaTeX may take seconds), or return what's remembered.
    pub fn typeset(&self, key: &TexKey) -> Result<Arc<Typeset>, String> {
        if let Some(r) = self.cached(key) {
            return r;
        }
        let Some(runner) = &self.runner else { return Err("equations can't be typeset here (LaTeX runs in the desktop app)".into()) };
        let scale = runner.page_scale();
        let r = runner.svg(key).and_then(|svg| parse_svg(&svg).map(|t| t.scaled(1.0 / scale)).map_err(TexFailure::Tool));
        match r {
            Ok(t) => {
                let t = Arc::new(t);
                self.store(key.clone(), Ok(t.clone()));
                Ok(t)
            }
            Err(TexFailure::Latex(m)) => {
                self.store(key.clone(), Err(m.clone()));
                Err(m)
            }
            Err(TexFailure::Tool(m)) => Err(m),
        }
    }
}

/// How far a glyph of the colour-coded page may sit from the plain page's (points at 10 pt): the converter's
/// rounding alone moves glyphs by 0.01.
pub const SPAN_TOLERANCE: f64 = 0.02;

/// What to typeset for a [`Spanned`] source: the shown source's key, the coded source's (none for plain words),
/// and the parse.
pub fn span_keys(head: &str, latex: &str) -> (TexKey, Option<TexKey>, Parsed) {
    let bare = matches!(math_mode(latex), std::borrow::Cow::Owned(_));
    let parsed = eqparse::parse(latex, bare);
    let display = TexKey::new(head, parsed.display.clone());
    let body = if bare { format!("${}$", parsed.coded) } else { parsed.coded.clone() };
    let coded_src = eqparse::coded_page(&body);
    // text without maths would be typeset as maths once the colours make it look like it: no coding
    let words = !bare && matches!(math_mode(&coded_src), std::borrow::Cow::Owned(_));
    let coded = (!words && !parsed.atoms.is_empty()).then(|| TexKey::new(head, coded_src));
    (display, coded, parsed)
}

/// The two pages put together: glyphs traced through the coded page's colours when both pages have the same glyphs
/// in the same places.
fn assemble(latex: &str, plain: &Typeset, coded: Option<Result<Arc<Typeset>, String>>, parsed: Parsed) -> Spanned {
    let n = plain.glyphs.len();
    let mut out = Spanned {
        latex: latex.to_string(),
        path: plain.path.clone(),
        bx: plain.bx,
        glyphs: plain.glyphs.clone(),
        parsed,
        atom_of: vec![None; n],
        coded: false,
        note: None,
    };
    let c = match coded {
        None => return out,
        Some(Err(e)) => {
            out.note = Some(format!("the colour-coded source doesn't typeset ({e}): glyphs pair by shape only"));
            return out;
        }
        Some(Ok(c)) => c,
    };
    if c.glyphs.len() != n {
        out.note = Some(format!("colour coding changed the glyphs ({} instead of {n}): glyphs pair by shape only", c.glyphs.len()));
        return out;
    }
    let moved = plain.glyphs.iter().zip(&c.glyphs).map(|(a, b)| {
        let (p, q) = (a.bbox, b.bbox);
        (p.x0 - q.x0).abs().max((p.y0 - q.y0).abs()).max((p.x1 - q.x1).abs()).max((p.y1 - q.y1).abs())
    });
    let worst = moved.fold(0.0f64, f64::max);
    if worst > SPAN_TOLERANCE {
        out.note = Some(format!("colour coding moved glyphs by up to {worst:.2} pt: glyphs pair by shape only"));
        return out;
    }
    out.atom_of = trace(&c.glyphs, &out.parsed);
    out.coded = true;
    out
}

/// Each glyph's atom from its colour on the coded page. Atoms joined to the one before them share its colour: their
/// glyphs follow in order.
fn trace(glyphs: &[Glyph], parsed: &Parsed) -> Vec<Option<u32>> {
    let atoms = &parsed.atoms;
    let head = |mut j: usize| {
        while j > 0 && atoms.get(j).is_some_and(|a| a.joined) {
            j -= 1;
        }
        j
    };
    let mut last: Option<usize> = None;
    glyphs
        .iter()
        .map(|g| {
            let i = eqparse::atom_of_colour(g.fill).filter(|i| *i < atoms.len())?;
            let at = match last {
                Some(j) if head(j) == i && atoms.get(j + 1).is_some_and(|a| a.joined) => j + 1,
                _ => i,
            };
            last = Some(at);
            Some(at as u32)
        })
        .collect()
}

impl Typesetter {
    /// [`Spanned`] for `latex` if both its pages are known. Never blocks on LaTeX.
    pub fn spanned_cached(&self, head: &str, latex: &str) -> Option<Result<Spanned, String>> {
        let (display, coded, parsed) = span_keys(head, latex);
        let plain = match self.cached(&display)? {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        let coded = match coded {
            Some(k) => Some(self.cached(&k)?),
            None => None,
        };
        Some(Ok(assemble(latex, &plain, coded, parsed)))
    }

    /// [`Spanned`] for `latex`, typesetting what isn't known (blocking).
    pub fn spanned(&self, head: &str, latex: &str) -> Result<Spanned, String> {
        let (display, coded, parsed) = span_keys(head, latex);
        let plain = self.typeset(&display)?;
        let coded = coded.map(|k| self.typeset(&k));
        Ok(assemble(latex, &plain, coded, parsed))
    }
}

/// `latex` as LaTeX typesets it (the page is in text mode): bare maths (`x^2 + 1`, `\frac{a}{b}`) between `$…$`, so
/// it doesn't stop at "Missing $ inserted". Left as it is: a source with its own maths delimiters or environments,
/// and plain words (`Hello world`, set as text).
pub fn math_mode(latex: &str) -> std::borrow::Cow<'_, str> {
    let t = latex.trim();
    let delimited = t.contains('$') || ["\\(", "\\[", "\\begin", "\\ensuremath"].iter().any(|d| t.contains(d));
    if delimited || t.is_empty() || is_words(t) { latex.into() } else { format!("${t}$").into() }
}

/// Plain words: two or more, each with a letter or digit, of those and sentence punctuation only (no maths signs,
/// no commands).
fn is_words(t: &str) -> bool {
    let word = |w: &str| w.chars().any(char::is_alphanumeric) && w.chars().all(|c| c.is_alphanumeric() || ".,;:!?'\"()-".contains(c));
    t.split_whitespace().count() > 1 && t.split_whitespace().all(word)
}

/// Escape what silently breaks a one-line label: `%` (a comment: the rest is cut off) and `#` (a
/// macro parameter), unless escaped already. As the figure package does.
pub fn escape(tex: &str) -> String {
    let mut out = String::with_capacity(tex.len() + 4);
    let mut prev = None;
    for ch in tex.chars() {
        if (ch == '%' || ch == '#') && prev != Some('\\') {
            out.push('\\');
        }
        out.push(ch);
        prev = Some(ch);
    }
    out
}

/// The `! …` line of a TeX log with the `l.N …` context line after it, else the last line.
pub fn first_error(log: &str) -> String {
    let lines: Vec<&str> = log.lines().map(str::trim_end).collect();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with('!') || l.contains("error:") {
            let mut msg = l.trim_start_matches(['!', ' ']).replace("error: ", "");
            // "file.tex:3: " prefixes name a temporary file.
            if let Some(p) = msg.find(".tex:") {
                let rest = &msg[p + 5..];
                if let Some(c) = rest.find(": ")
                    && rest[..c].chars().all(|ch| ch.is_ascii_digit())
                {
                    msg = rest[c + 2..].to_string();
                }
            }
            let msg = msg.trim_start_matches(['!', ' ']).to_string();
            let ctx = lines.iter().skip(i + 1).take(2).map(|x| x.trim()).find(|x| x.starts_with("l."));
            return match ctx {
                Some(c) => format!("{msg} ({c})"),
                None => msg,
            };
        }
    }
    lines.iter().rev().find(|l| !l.trim().is_empty()).map_or_else(|| "unknown error".into(), |l| l.trim().to_string())
}

/// The log line the document writes: `splinx-box <height>pt,<depth>pt` (the page's box).
pub const BOX_LINE: &str = "splinx-box";

/// The baseline (the box's height, in SVG units: PDF points) from a LaTeX log's [`BOX_LINE`].
pub fn baseline_from_log(log: &str) -> Option<f64> {
    let line = log.lines().find_map(|l| l.trim().strip_prefix(BOX_LINE))?;
    let ht: f64 = line.trim().split(',').next()?.strip_suffix("pt")?.parse().ok()?;
    // TeX points (1/72.27 in) → PDF points (1/72 in)
    Some(ht * 72.0 / 72.27).filter(|b| b.is_finite())
}

/// The page's SVG with its baseline recorded on the root (`data-baseline`), read by [`parse_svg`]
/// and by the figure package.
pub fn with_baseline(svg: &str, baseline: f64) -> String {
    svg.replacen("<svg ", &format!("<svg data-baseline=\"{baseline:.4}\" "), 1)
}

/// Numbers in an attribute (`matrix(1, 0, 0, -1, 2, 3)`, `0 0 20 10`).
fn numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .filter(|t| !t.is_empty())
        .filter_map(|t| t.parse().ok())
        .collect()
}

/// Most glyph references one page may have (a guard against hostile SVG in the cache folder).
const MAX_ITEMS: usize = 200_000;

/// A colour of a page (`rgb(10%, 20.5%, 0%)`) as `0xRRGGBB`, rounded as the figure package rounds.
fn page_colour(s: &str) -> Option<u32> {
    let inner = s.trim().strip_prefix("rgb(")?.strip_suffix(')')?;
    let mut out = 0u32;
    let mut n = 0;
    for part in inner.split(',') {
        let v: f64 = part.trim().strip_suffix('%')?.parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        // Python's round(): halves to even
        let c = (v * 2.55).round_ties_even().clamp(0.0, 255.0) as u32;
        out = (out << 8) | c;
        n += 1;
    }
    (n == 3).then_some(out)
}

/// pdftocairo's SVG of a typeset page → its outlines, glyph table and box (the figure package's reader):
/// glyphs are `<g id="glyph…"><path d/></g>` in `<defs>`, placed by `<use xlink:href x y>`; rules
/// are paths, filled or (fraction bars) stroked, which become filled rectangles. Each glyph, rule and
/// path is a [`Glyph`] (its identity as the figure package gives it, its fill as inherited from the
/// groups around it). The baseline is the one TeX reported (`data-baseline`, [`with_baseline`]);
/// pages without it fall back to the first glyph's.
pub fn parse_svg(svg: &str) -> Result<Typeset, String> {
    let opts = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(svg, opts).map_err(|e| format!("unreadable typeset SVG: {e}"))?;
    let root = doc.root_element();
    let vb = numbers(root.attribute("viewBox").unwrap_or_default());
    let (Some(&w), Some(&h)) = (vb.get(2), vb.get(3)) else { return Err("typeset SVG without a viewBox".into()) };
    if !(w.is_finite() && h.is_finite()) {
        return Err("typeset SVG with a bad viewBox".into());
    }
    // glyph name → (outline, identity), the identity hashed once per glyph of the font
    let mut defs: HashMap<&str, (BezPath, u64)> = HashMap::new();
    for g in root.descendants().filter(|n| n.has_tag_name("g") || n.has_tag_name("symbol")) {
        if let Some(id) = g.attribute("id").filter(|id| id.starts_with("glyph")) {
            let d = g.children().find(|c| c.has_tag_name("path")).and_then(|p| p.attribute("d")).unwrap_or_default();
            let path = BezPath::from_svg(d).unwrap_or_default();
            let ident = if path.elements().is_empty() { 0 } else { eqmorph::outline_id(d, sha1_hex) };
            defs.insert(id, (path, ident));
        }
    }
    let mut out = BezPath::new();
    let mut glyphs: Vec<Glyph> = vec![];
    let mut baselines = vec![];
    let mut items = 0usize;
    // (node, the fill it inherits)
    let mut stack = vec![(root, 0u32)];
    let push = |out: &mut BezPath, glyphs: &mut Vec<Glyph>, p: BezPath, kind: GlyphKind, id: u64, fill: u32| {
        let start = out.elements().len();
        out.extend(p.elements().iter().copied());
        let end = out.elements().len();
        if end > start {
            let bbox = eqmorph::bbox_of(&out.elements()[start..end]);
            let r = u32::try_from(start).unwrap_or(u32::MAX)..u32::try_from(end).unwrap_or(u32::MAX);
            glyphs.push(Glyph { kind, elems: r, id, fill, bbox });
        }
    };
    while let Some((node, inherited)) = stack.pop() {
        items += 1;
        if items > MAX_ITEMS {
            return Err("typeset SVG too large".into());
        }
        let tag = node.tag_name().name();
        if tag == "defs" || tag == "clipPath" || tag == "mask" {
            continue;
        }
        let fill = node.attribute("fill").and_then(page_colour).unwrap_or(inherited);
        if tag == "use" {
            let href = node.attribute(("http://www.w3.org/1999/xlink", "href")).or_else(|| node.attribute("href")).unwrap_or_default();
            let x = node.attribute("x").and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let y = node.attribute("y").and_then(|v| v.parse().ok()).unwrap_or(0.0);
            baselines.push(y);
            if let Some((g, ident)) = defs.get(href.trim_start_matches('#')) {
                push(&mut out, &mut glyphs, Affine::translate((x, y)) * g.clone(), GlyphKind::Glyph, *ident, fill);
            }
        } else if tag == "path"
            && let Some(d) = node.attribute("d")
        {
            let m = numbers(node.attribute("transform").unwrap_or_default());
            let m = if m.len() == 6 { Affine::new([m[0], m[1], m[2], m[3], m[4], m[5]]) } else { Affine::IDENTITY };
            let stroke = node.attribute("stroke").filter(|s| *s != "none");
            if let Some(stroke) = stroke {
                // A rule (fraction bar): a horizontal stroked segment → a filled rectangle.
                let p = numbers(d);
                if let [x1, y1, x2, y2, ..] = p[..] {
                    let sw = node.attribute("stroke-width").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.4);
                    let hw = sw / 2.0;
                    let mut r = BezPath::new();
                    r.move_to(Point::new(x1, y1 - hw));
                    r.line_to(Point::new(x2, y2 - hw));
                    r.line_to(Point::new(x2, y2 + hw));
                    r.line_to(Point::new(x1, y1 + hw));
                    r.close_path();
                    let c = m.as_coeffs();
                    let id = Glyph::rule_id((x2 - x1).abs() * c[0] / PAGE_SCALE, sw * c[3] / PAGE_SCALE);
                    push(&mut out, &mut glyphs, m * r, GlyphKind::Rule, id, page_colour(stroke).unwrap_or(fill));
                }
            } else if let Ok(p) = BezPath::from_svg(d) {
                push(&mut out, &mut glyphs, m * p, GlyphKind::Path, eqmorph::outline_id(d, sha1_hex), fill);
            }
        }
        // Children in document order (the stack is last in, first out).
        let kids: Vec<_> = node.children().filter(|c| c.is_element()).map(|c| (c, fill)).collect();
        stack.extend(kids.into_iter().rev());
    }
    let reported = root.attribute("data-baseline").and_then(|v| v.parse::<f64>().ok()).filter(|b| b.is_finite());
    let baseline = reported.or_else(|| baselines.first().copied().filter(|b| b.is_finite())).unwrap_or(h);
    Ok(Typeset { path: out, bx: EqBox { width: w, height: h, baseline }, glyphs })
}

/// SHA-1 of `data` as lowercase hex (cache file names shared with the figure package; not for
/// security).
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// Typesets with the `tectonic` and `pdftocairo` commands, caching their SVG on disk (desktop).
#[cfg(not(target_arch = "wasm32"))]
pub struct TectonicRunner {
    pub cache: std::path::PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for TectonicRunner {
    fn default() -> Self {
        // No home folder at all: the temporary folder (still a cache shared with scripts).
        let cache = crate::storage::cache_dir(crate::storage::TEX).unwrap_or_else(|| std::env::temp_dir().join("splinx-tex"));
        Self { cache }
    }
}

/// A cache entry's text and metadata, read through one open file.
#[cfg(not(target_arch = "wasm32"))]
fn read_entry(path: &std::path::Path) -> Option<(String, std::fs::Metadata)> {
    use std::io::Read as _;
    let mut f = std::fs::File::open(path).ok()?;
    let meta = f.metadata().ok()?;
    let mut s = String::with_capacity(usize::try_from(meta.len()).unwrap_or(0).saturating_add(1));
    f.read_to_string(&mut s).ok()?;
    Some((s, meta))
}

/// A command-line tool: `$SPLINX_<NAME>`, else on the PATH child processes get
/// ([`crate::search_path::child_path`]: the inherited PATH plus Homebrew, TeX and per-user tool
/// folders, since an app opened from the Finder has a short PATH).
#[cfg(not(target_arch = "wasm32"))]
pub fn find_tool(name: &str) -> Option<std::path::PathBuf> {
    crate::search_path::find_tool(name).ok()
}

#[cfg(not(target_arch = "wasm32"))]
impl TexRunner for TectonicRunner {
    fn page_scale(&self) -> f64 {
        PAGE_SCALE
    }

    fn svg(&self, key: &TexKey) -> Result<String, TexFailure> {
        use std::process::Command;
        use std::sync::atomic::{AtomicU64, Ordering};
        static RUN: AtomicU64 = AtomicU64::new(0);
        let tool = |e: std::io::Error| TexFailure::Tool(e.to_string());
        let name = key.cache_name();
        let svg = self.cache.join(format!("{name}.svg"));
        // An entry that isn't a whole page (a writer that crashed, a full disk, a cache from before
        // entries were published atomically) or that lacks TeX's baseline is typeset again and replaced.
        if let Some((s, meta)) = read_entry(&svg)
            && s.contains("data-baseline=")
            && parse_svg(&s).is_ok()
        {
            // Recently used, for the size cap's eviction (no extra lookup; a write at most once a day).
            crate::storage::touch_with(&svg, &meta);
            return Ok(s);
        }
        let tectonic = crate::search_path::find_tool("tectonic")
            .map_err(|e| TexFailure::Tool(format!("LaTeX isn't installed: equations need tectonic and pdftocairo. {e}")))?;
        let pdftocairo = crate::search_path::find_tool("pdftocairo")
            .map_err(|e| TexFailure::Tool(format!("equations need pdftocairo (poppler) besides tectonic. {e}")))?;
        // Tectonic and pdftocairo get the same PATH they were found on.
        let path = crate::search_path::child_path();
        std::fs::create_dir_all(&self.cache).map_err(tool)?;
        // A name of its own per run: another process (a script) may typeset the same source now.
        let stem = format!("{name}-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed));
        let tex = self.cache.join(format!("{stem}.tex"));
        let pdf = self.cache.join(format!("{stem}.pdf"));
        let tmp = self.cache.join(format!("{stem}.svg"));
        let log = self.cache.join(format!("{stem}.log"));
        let cleanup = || {
            // Leftovers only cost disk space: ignore failures.
            let _ = std::fs::remove_file(&tex);
            let _ = std::fs::remove_file(&pdf);
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&log);
        };
        std::fs::write(&tex, key.source()).map_err(tool)?;
        let out = Command::new(&tectonic).args(["-X", "compile", "--keep-logs"]).arg(&tex).current_dir(&self.cache).env("PATH", &path).output();
        let out = match out {
            Ok(o) => o,
            Err(e) => {
                cleanup();
                return Err(TexFailure::Tool(format!("couldn't run tectonic: {e}")));
            }
        };
        if !out.status.success() {
            cleanup();
            let log = format!("{}\n{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
            return Err(TexFailure::Latex(first_error(&log)));
        }
        let conv = Command::new(&pdftocairo).arg("-svg").arg(&pdf).arg(&tmp).env("PATH", &path).output();
        if !conv.as_ref().is_ok_and(|o| o.status.success()) {
            cleanup();
            return Err(TexFailure::Tool(match conv {
                Ok(o) => format!("pdftocairo failed: {}", String::from_utf8_lossy(&o.stderr).trim()),
                Err(e) => format!("couldn't run pdftocairo: {e}"),
            }));
        }
        let s = std::fs::read_to_string(&tmp).map_err(tool).map(|s| {
            // TeX's baseline goes into the page, so cache hits have it too.
            match std::fs::read_to_string(&log).ok().as_deref().and_then(baseline_from_log) {
                Some(b) => {
                    let s = with_baseline(&s, b);
                    let _ = std::fs::write(&tmp, &s);
                    s
                }
                None => s,
            }
        });
        // Keep a whole page for next time (and for the figure package), published with one rename in
        // the cache folder so readers in other processes see all of it or nothing. A failed rename
        // (Windows, while another process reads the entry) only loses that.
        if s.as_ref().is_ok_and(|s| parse_svg(s).is_ok()) && std::fs::rename(&tmp, &svg).is_ok() {
            // Keeps the folder under its cap (a counter; now and then a sweep on another thread).
            crate::storage::note_write(&self.cache, crate::storage::cap(crate::storage::TEX));
        }
        cleanup();
        s
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One glyph (a 4 × 6 box) per character of the source, 5 pt apart; `\bad` fails like LaTeX.
    pub struct FakeRunner {
        pub runs: Mutex<Vec<TexKey>>,
    }

    impl FakeRunner {
        pub fn new() -> Arc<Self> {
            Arc::new(Self { runs: Mutex::new(vec![]) })
        }
    }

    impl TexRunner for FakeRunner {
        fn svg(&self, key: &TexKey) -> Result<String, TexFailure> {
            self.runs.lock().unwrap().push(key.clone());
            if key.latex.contains("\\bad") || key.head.contains("\\bad") {
                return Err(TexFailure::Latex("Undefined control sequence. (l.6 \\bad)".into()));
            }
            // Fonts make glyphs wider: "stix2" in the head doubles the advance.
            let adv = if key.head.contains("stix2") { 10.0 } else { 5.0 };
            let n = key.latex.chars().count().max(1);
            let w = adv * n as f64;
            // `§` is a glyph the source colours red (`{\\color{red}…}`)
            let uses: String = key
                .latex
                .chars()
                .chain(std::iter::repeat(' '))
                .take(n)
                .enumerate()
                .map(|(i, c)| {
                    let u = format!("<use xlink:href=\"#glyph-0-0\" x=\"{}\" y=\"7\"/>", i as f64 * adv);
                    if c == '§' { format!("<g fill=\"rgb(100%, 0%, 0%)\">{u}</g>") } else { u }
                })
                .collect();
            Ok(format!(
                "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 {w} 9\">\
                 <defs><g><g id=\"glyph-0-0\"><path d=\"M 0 0 L 4 0 L 4 -6 L 0 -6 Z\"/></g></g></defs>\
                 <g fill=\"rgb(0%, 0%, 0%)\">{uses}</g></svg>"
            ))
        }
    }

    /// Disk cache hit latency of the desktop runner (`cargo test --release -p splinx-engine
    /// bench_disk_hits -- --ignored --nocapture`): reads, parses and (now) marks an entry used.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore]
    fn bench_disk_hits() {
        let dir = std::env::temp_dir().join(format!("splinx-tex-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let runner = TectonicRunner { cache: dir.clone() };
        let keys: Vec<TexKey> = (0..40).map(|i| TexKey::new("\\documentclass{standalone}\\begin{document}", format!("x^{i}"))).collect();
        for k in &keys {
            let svg = with_baseline(&FakeRunner::new().svg(k).ok().unwrap(), 7.0);
            std::fs::write(dir.join(format!("{}.svg", k.cache_name())), svg).unwrap();
        }
        let mut t: Vec<f64> = vec![];
        for _ in 0..50 {
            for k in &keys {
                let t0 = std::time::Instant::now();
                assert!(runner.svg(k).is_ok());
                t.push(t0.elapsed().as_secs_f64() * 1e6);
            }
        }
        t.sort_by(f64::total_cmp);
        println!("tex disk hit: median {:.1} us, p95 {:.1} us", t[t.len() / 2], t[t.len() * 95 / 100]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sha1_matches_the_reference() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let long = vec![b'a'; 1000];
        assert_eq!(sha1_hex(&long), "291e9a6c66994949b57ba5e650361e98fc36b1ba");
    }

    #[test]
    fn cache_names_are_the_figure_packages() {
        // hashlib.sha1(f"{PREAMBLE}|10.0|x10|$x$".encode()).hexdigest()[:16] in clients/python.
        let k = TexKey::new(splinx_doc::equation::default_head(), "$x$");
        assert_eq!(k.cache_name(), sha1_hex(format!("{}|10.0|x10|$x$", k.head).as_bytes())[..16]);
        assert!(k.source().ends_with(
            "\\fontsize{10.0}{12.00}\\selectfont\n\\sbox0{\\scalebox{10}{$x$}}\\immediate\\write-1{splinx-box \\the\\ht0,\\the\\dp0}\\usebox0\n\\end{document}\n"
        ));
        let bare = TexKey::new("\\documentclass{standalone}\n\\begin{document}\n", "$x$");
        assert!(bare.source().starts_with("\\documentclass{standalone}\n\\usepackage{graphicx}\n\\begin{document}\n"));
    }

    #[test]
    fn bare_maths_goes_between_dollars() {
        assert_eq!(math_mode("x^2 + 1"), "$x^2 + 1$");
        assert_eq!(math_mode(" \\frac{a}{b} "), "$\\frac{a}{b}$");
        assert_eq!(math_mode("x"), "$x$");
        assert_eq!(math_mode("x - y"), "$x - y$");
        for kept in ["$x$", "a $b$", "\\(x\\)", "\\[x\\]", "\\begin{align}a\\end{align}", "Hello world", "Step 2, again."] {
            assert_eq!(math_mode(kept), kept);
        }
        let head = "\\documentclass{standalone}\\begin{document}";
        assert_eq!(TexKey::new(head, "x^2").cache_name(), TexKey::new(head, "$x^2$").cache_name(), "the same page");
    }

    #[test]
    fn escape_only_unescaped_percent_and_hash() {
        assert_eq!(escape(r"50% of #3"), r"50\% of \#3");
        assert_eq!(escape(r"already 50\% and \#"), r"already 50\% and \#");
        assert_eq!(escape(r"$a & b$"), r"$a & b$");
    }

    #[test]
    fn first_error_is_short() {
        let log = "note: Running TeX ...\nerror: abc-1-2.tex:6: Undefined control sequence\nl.6 $\\nosuch\n";
        assert_eq!(first_error(log), "Undefined control sequence (l.6 $\\nosuch)");
        assert_eq!(first_error("! Missing $ inserted.\n<inserted text>\nl.6 x^2"), "Missing $ inserted. (l.6 x^2)");
        assert_eq!(first_error("\n\nsomething odd\n"), "something odd");
        assert_eq!(first_error(""), "unknown error");
    }

    #[test]
    fn reads_pdftocairo_svg() {
        let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="20pt" height="10pt" viewBox="0 0 20 10">
<defs><g><g id="glyph-0-0"><path d="M 0 0 L 2 0 L 2 -5 Z"/></g><g id="glyph-0-1"></g></g>
<clipPath id="clip-0"><path d="M 0 0 L 20 0 L 20 10 Z"/></clipPath></defs>
<g fill="rgb(0%, 0%, 0%)" fill-opacity="1">
<use xlink:href="#glyph-0-0" x="1" y="8"/><use xlink:href="#glyph-0-1" x="5" y="8"/><use xlink:href="#glyph-0-0" x="10" y="8"/>
</g>
<path fill="none" stroke-width="0.4" stroke="rgb(0%, 0%, 0%)" d="M 0 0 L 10 0 " transform="matrix(1, 0, 0, -1, 2, 4)"/>
<path fill-rule="nonzero" fill="rgb(0%, 0%, 0%)" d="M 15 1 L 18 1 L 18 2 Z"/>
</svg>"##;
        let t = parse_svg(svg).unwrap();
        assert_eq!(t.bx, EqBox { width: 20.0, height: 10.0, baseline: 8.0 });
        let b = splinx_geom::Shape::bounding_box(&t.path);
        assert!((b.x0 - 1.0).abs() < 1e-9 && (b.x1 - 18.0).abs() < 1e-9, "{b:?}");
        assert!((b.y0 - 1.0).abs() < 1e-9 && (b.y1 - 8.0).abs() < 1e-9, "{b:?}");
        // Two glyphs, the rule as a rectangle and the filled path: four subpaths.
        assert_eq!(t.path.elements().iter().filter(|e| matches!(e, splinx_geom::PathEl::MoveTo(_))).count(), 4);
        // ... and four entries in the glyph table, which cut the merged path into consecutive runs.
        let ids: Vec<String> = t.glyphs.iter().map(Glyph::ident).collect();
        // splinx.tex._glyph_id("M 0 0 L 2 0 L 2 -5 Z") in clients/python
        assert_eq!(ids[..2], ["55c906b8393f", "55c906b8393f"]);
        assert_eq!(ids[2], "rule:1.0x0.04", "10 × 0.4 on a page ten times larger");
        assert!(ids[3].starts_with("path:"));
        assert_eq!(t.glyphs.iter().map(|g| g.kind).collect::<Vec<_>>(), [GlyphKind::Glyph, GlyphKind::Glyph, GlyphKind::Rule, GlyphKind::Path]);
        let mut at = 0;
        for g in &t.glyphs {
            assert_eq!(g.elems.start, at);
            at = g.elems.end;
        }
        assert_eq!(at as usize, t.path.elements().len());
        let b0 = t.glyphs[2].bbox;
        assert!((b0.x0 - 2.0).abs() < 1e-9 && (b0.x1 - 12.0).abs() < 1e-9 && (b0.height() - 0.4).abs() < 1e-9, "{b0:?}");
        assert!((t.glyphs[1].bbox.x0 - 10.0).abs() < 1e-9);
        assert!(parse_svg("<svg/>").is_err());
        assert!(parse_svg("not xml").is_err());
    }

    /// Fills are inherited from the groups around a glyph (a part coloured in the source keeps its colour), and
    /// rules take their stroke's.
    #[test]
    fn glyphs_keep_their_fills() {
        let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 20 10">
<defs><g><g id="glyph-0-0"><path d="M 0 0 L 2 0 L 2 -5 Z"/></g></g></defs>
<g fill="rgb(0%, 0%, 0%)"><use xlink:href="#glyph-0-0" x="1" y="8"/>
<g fill="rgb(1.568627%, 0%, 3.137255%)"><use xlink:href="#glyph-0-0" x="5" y="8"/></g>
<use xlink:href="#glyph-0-0" x="9" y="8"/></g>
<path fill="none" stroke-width="0.4" stroke="rgb(100%, 50%, 0%)" d="M 0 0 L 10 0 " transform="matrix(1, 0, 0, -1, 2, 4)"/>
</svg>"##;
        let t = parse_svg(svg).unwrap();
        let fills: Vec<u32> = t.glyphs.iter().map(|g| g.fill).collect();
        // round(1.568627 * 2.55) = 4, round(3.137255 * 2.55) = 8, round(50 * 2.55) = 127 (2.55 is a little under), as in Python
        assert_eq!(fills, [0x000000, 0x040008, 0x000000, 0xFF7F00]);
        assert_eq!(page_colour("rgb(10%,20%,30%)"), Some(0x1A334C));
        assert_eq!(page_colour("none"), None);
        // Scaling back from the page scales the glyph boxes too.
        let s = t.scaled(0.1);
        assert!((s.glyphs[1].bbox.x0 - 0.5).abs() < 1e-12);
    }

    /// The glyph identities are the figure package's, glyph for glyph, on a corpus typeset by both (skipped without
    /// the tools). `tests/data/glyph_ids.json` holds `splinx.tex.render(src)["glyphs"][i]["id"]`.
    #[test]
    fn glyph_ids_match_the_figure_package() {
        if find_tool("tectonic").is_none() || find_tool("pdftocairo").is_none() {
            return;
        }
        let want: std::collections::BTreeMap<String, Vec<String>> = serde_json::from_str(include_str!("../tests/data/glyph_ids.json")).unwrap();
        let ts = Typesetter::default();
        for (src, ids) in &want {
            let t = ts.typeset(&TexKey::new(splinx_doc::equation::default_head(), src.as_str())).unwrap();
            let got: Vec<String> = t.glyphs.iter().map(Glyph::ident).collect();
            assert_eq!(&got, ids, "{src}");
            assert_eq!(t.glyphs.last().map_or(0, |g| g.elems.end as usize), t.path.elements().len(), "{src}: the runs cover the path");
        }
    }

    /// Every glyph of `src` traced to an atom (glyphs of environments' brackets aside), on the real tools.
    fn check_spans(ts: &Typesetter, src: &str) -> usize {
        // between dollars: environments aren't bare maths (as for any equation)
        let sp = ts.spanned(&splinx_doc::equation::default_head(), &format!("${src}$")).unwrap();
        assert!(sp.coded, "{src}: {:?}", sp.note);
        let untraced = sp.atom_of.iter().filter(|a| a.is_none()).count();
        let allowed = if src.contains("\\begin{pmatrix}") || src.contains("\\begin{cases}") { 2 } else { 0 };
        assert!(untraced <= allowed, "{src}: {untraced} glyphs without an atom");
        sp.glyphs.len()
    }

    /// Glyphs are traced to their atoms through the colour-coded page (skipped without the tools).
    #[test]
    fn glyphs_trace_back_to_their_atoms() {
        if find_tool("tectonic").is_none() || find_tool("pdftocairo").is_none() {
            return;
        }
        let ts = Typesetter::default();
        let head = splinx_doc::equation::default_head();
        let sp = ts.spanned(&head, "x = \\frac{4}{2}").unwrap();
        assert!(sp.coded);
        let text = |g: usize| {
            let a = &sp.parsed.atoms[sp.atom_of[g].unwrap() as usize];
            ("x = \\frac{4}{2}".get(a.src.start as usize..a.src.end as usize).unwrap(), a.role, a.place)
        };
        use splinx_doc::eqmorph::parse::{Place, Role};
        let kinds: Vec<_> = sp.glyphs.iter().map(|g| g.kind).collect();
        let bar = kinds.iter().position(|k| *k == GlyphKind::Rule).unwrap();
        assert_eq!(text(bar), ("\\frac", Role::Frac, Place::Line), "the bar is the fraction's");
        assert_eq!(text(0), ("x", Role::Ord, Place::Line));
        let four = (0..kinds.len()).find(|g| text(*g).0 == "4").unwrap();
        assert_eq!(text(four).2, Place::Num);
        // The shown page is the one the plain source has: one cache entry for both.
        let plain = ts.typeset(&TexKey::new(head.clone(), "x = \\frac{4}{2}")).unwrap();
        assert_eq!(plain.path, sp.path);
        // Scripts after a group, sized delimiters with scripts, dots and primes: the cases a colour group would move.
        for src in [
            "\\sum_{k=1}^{n} k = \\frac{n(n+1)}{2}",
            "\\left(x + \\frac{b}{2a}\\right)^2",
            "a_1 + \\dots + a_n",
            "f'(x)",
            "\\sqrt[3]{x}",
            "\\int_0^1 x^2\\,dx",
            "\\frac{\\cancel{3}x}{\\cancel{3}}",
            "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        ] {
            check_spans(&ts, src);
        }
        // Text without maths isn't coded (it would be typeset as maths), and says nothing is wrong.
        let sp = ts.spanned(&head, "Hello world").unwrap();
        assert!(!sp.coded && sp.note.is_none());
    }

    /// The whole corpus (`tests/data/eq_corpus.txt`, 206 sources; minutes the first time, then cached):
    /// `cargo test -p splinx-engine --lib spans_on_the_corpus -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn spans_on_the_corpus() {
        let ts = Typesetter::default();
        let mut glyphs = 0;
        let mut failed = vec![];
        for src in include_str!("../tests/data/eq_corpus.txt").lines().filter(|l| !l.trim().is_empty()) {
            match std::panic::catch_unwind(|| check_spans(&Typesetter::default(), src)) {
                Ok(n) => glyphs += n,
                Err(_) => failed.push(src),
            }
        }
        let _ = ts;
        println!("{glyphs} glyphs traced");
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// A coded page that doesn't match the plain one (the fake typesets one glyph per character of the source, so
    /// the coded source has many more) leaves the glyphs untraced, with a note.
    #[test]
    fn a_coded_page_that_differs_is_not_used() {
        let ts = Typesetter::new(Some(FakeRunner::new()));
        let sp = ts.spanned("head", "x+1").unwrap();
        assert!(!sp.coded);
        assert!(sp.note.as_deref().unwrap().contains("colour coding changed the glyphs"), "{:?}", sp.note);
        assert!(sp.atom_of.iter().all(Option::is_none));
        assert_eq!(sp.parsed.atoms.len(), 3, "the structure is there all the same");
        assert!(ts.spanned_cached("head", "x+1").is_some(), "both pages remembered");
        assert!(ts.spanned_cached("head", "x+2").is_none());
    }

    /// The baseline is TeX's (from the log, kept on the page), not the first glyph's: a fraction
    /// at the start puts its numerator first, far above the baseline.
    #[test]
    fn the_baseline_is_the_one_tex_reported() {
        let log = "(./x.tex\nLaTeX2e <2023>\nsplinx-box 84.48318pt,34.4841pt\n)\n";
        let b = baseline_from_log(log).unwrap();
        assert!((b - 84.167).abs() < 1e-3, "{b}");
        assert_eq!(baseline_from_log("no box here"), None);
        // \frac{1}{2}x: the numerator's 1 comes first, at y ≈ 44.76; the x sits on the baseline.
        let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="120.56pt" height="118.52pt" viewBox="0 0 120.56 118.52">
<defs><g><g id="glyph-0-0"><path d="M 0 0 L 2 0 L 2 -5 Z"/></g></g></defs>
<g fill="rgb(0%, 0%, 0%)"><use xlink:href="#glyph-0-0" x="11.93" y="44.757435"/><use xlink:href="#glyph-0-0" x="11.93" y="118.041737"/>
<use xlink:href="#glyph-0-0" x="63.39" y="83.825212"/></g>
</svg>"##;
        assert!((parse_svg(svg).unwrap().bx.baseline - 44.757435).abs() < 1e-9, "without TeX's baseline: the first glyph's");
        let t = parse_svg(&with_baseline(svg, b)).unwrap();
        assert!((t.bx.baseline - b).abs() < 1e-3, "{:?}", t.bx);
        assert!((t.bx.baseline - 83.825212).abs() < 0.5, "on the x: {:?}", t.bx);
    }

    #[test]
    fn remembers_results_and_latex_errors_but_not_tool_failures() {
        let fake = FakeRunner::new();
        let ts = Typesetter::new(Some(fake.clone()));
        let k = TexKey::new("head", "$ab$");
        assert!(ts.cached(&k).is_none());
        let t = ts.typeset(&k).unwrap();
        assert_eq!(t.bx.width, 20.0);
        ts.typeset(&k).unwrap();
        let bad = TexKey::new("head", "$\\bad$");
        assert!(ts.typeset(&bad).unwrap_err().contains("Undefined control sequence"));
        assert!(ts.typeset(&bad).is_err());
        assert_eq!(fake.runs.lock().unwrap().len(), 2, "both remembered");
        assert!(Typesetter::new(None).typeset(&k).is_err());
    }

    /// A broken cache entry (cut short, empty) is typeset again and replaced (skipped without the
    /// tools).
    #[test]
    fn a_broken_cache_entry_is_typeset_again() {
        if find_tool("tectonic").is_none() || find_tool("pdftocairo").is_none() {
            return;
        }
        let tmp = splinx_testkit::temp_dir("tex-cache");
        let dir = tmp.join("cache");
        let runner = TectonicRunner { cache: dir.clone() };
        let key = TexKey::new(splinx_doc::equation::default_head(), "$x^2$");
        let good = runner.svg(&key).unwrap();
        let entry = dir.join(format!("{}.svg", key.cache_name()));
        for broken in [&good.as_bytes()[..good.len() / 2], b"".as_slice()] {
            std::fs::write(&entry, broken).unwrap();
            let again = runner.svg(&key).unwrap();
            assert!(parse_svg(&again).is_ok());
            assert!(parse_svg(&std::fs::read_to_string(&entry).unwrap()).is_ok(), "the entry was repaired");
        }
        // Only the entry is left: no scratch files.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The real tools, when installed (skipped otherwise).
    #[test]
    fn tectonic_typesets_when_installed() {
        if find_tool("tectonic").is_none() || find_tool("pdftocairo").is_none() {
            return;
        }
        let ts = Typesetter::default();
        let t = ts.typeset(&TexKey::new(splinx_doc::equation::default_head(), "$f(x)=\\sin x$")).unwrap();
        assert!(t.bx.width > 20.0 && t.bx.height > 5.0 && t.bx.baseline > 0.0 && t.bx.baseline <= t.bx.height, "{:?}", t.bx);
        assert!(!t.path.elements().is_empty());
        // A glyph is the same in every label: the a of (a+b)^2 and of a^2+2ab+b^2 have the same width.
        let width_of_first = |latex: &str| {
            let t = ts.typeset(&TexKey::new(splinx_doc::equation::default_head(), latex)).unwrap();
            let mut first = BezPath::new();
            for (i, el) in t.path.elements().iter().enumerate() {
                if i > 0 && matches!(el, splinx_geom::PathEl::MoveTo(_)) && first.elements().len() > 4 {
                    break;
                }
                first.push(*el);
            }
            splinx_geom::Shape::bounding_box(&first).width()
        };
        // The baseline doesn't depend on what comes first (a fraction's numerator is far above it).
        let base = |latex: &str| ts.typeset(&TexKey::new(splinx_doc::equation::default_head(), latex)).unwrap().bx.baseline;
        let (b1, b2) = (base("$\\frac{1}{2}x$"), base("$x\\frac{1}{2}$"));
        assert!((b1 - b2).abs() < 0.2, "{b1} vs {b2}");
        let (b3, b4) = (base("$\\sqrt{x}y$"), base("$y\\sqrt{x}$"));
        assert!((b3 - b4).abs() < 0.2, "{b3} vs {b4}");
        let (a1, a2) = (width_of_first("$a+b$"), width_of_first("$a^2+2ab+b^2$"));
        assert!((a1 - a2).abs() < 0.02, "{a1} vs {a2}");
        let e = ts.typeset(&TexKey::new(splinx_doc::equation::default_head(), "$\\frac{1}{$")).unwrap_err();
        assert!(!e.is_empty() && e.len() < 400, "{e}");
    }
}
