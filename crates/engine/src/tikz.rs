//! TikZ figures compiled to PDF for `file.importTikz` ([`crate::cmd::place`]).
//!
//! The code is wrapped in a standalone document ([`TikzSource::document`]) unless it is one
//! already, compiled with tectonic and kept on disk as `tikz-<hash>.pdf` in the LaTeX cache folder
//! (the equations' folder, [`crate::storage::TEX`]), named by a hash of the whole document. The PDF
//! is then read by the PDF importer, which keeps what the page draws: fills, strokes, dashes, caps
//! and joins, opacity, blend modes, clipping, shadings and glyph outlines.
//!
//! **Labels.** With [`TikzSource::labels`] the document carries a hook ([`LABEL_HOOK`]) that
//! writes, for every TikZ node of the picture, its source (the text between its braces), its font,
//! size and maths mode, its text box and where that box was put (`figure.splx`, [`Labels`]). The
//! hook only writes a file: the page comes out as it does without it. The importer then turns plain
//! labels into type and maths into live equations, taking their glyphs out of the art.
//!
//! **Speed.** Tectonic first runs on its cache alone (`-C`, with its network turned off: it still
//! asks the bundle server about files it has, which takes seconds). Only a figure that needs a
//! package not downloaded yet runs again online.
//!
//! [`TikzCompiler`] remembers results in memory and is shared (`Arc`) with the threads that compile
//! in the background: the desktop app never runs LaTeX on its UI thread (see
//! [`crate::Session::tex_blocking`]).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use crate::cmd::place::tikz::{figure_art, preview_png};

/// The figure `file.importTikz` params ask for (`code`, or a file's; `preamble`, `libraries`,
/// `labels`).
pub fn source_of(p: &serde_json::Value) -> Result<TikzSource, String> {
    crate::cmd::place::tikz::tikz_source(p, "file.importTikz").map_err(|e| e.to_string())
}

/// The longest TikZ source accepted (bytes).
pub const MAX_CODE: usize = 1 << 20;

/// The packages every wrapped figure loads.
const PACKAGES: &str = "\\usepackage{amsmath,amssymb}";

/// The TikZ libraries every wrapped figure loads: those most figures use, so pasted code works
/// without its preamble. Loading one costs a few milliseconds.
pub const LIBRARIES: &[&str] = &[
    "arrows",
    "arrows.meta",
    "calc",
    "positioning",
    "shapes.geometric",
    "shapes.misc",
    "shapes.arrows",
    "decorations.pathreplacing",
    "decorations.pathmorphing",
    "decorations.markings",
    "patterns",
    "fit",
    "backgrounds",
    "matrix",
    "intersections",
    "angles",
    "quotes",
    "shadows",
    "chains",
    "3d",
    "perspective",
];

/// Preamble commands a pasted snippet may carry before its picture: moved to the preamble.
const PREAMBLE_COMMANDS: &[&str] =
    &["\\usepackage", "\\usetikzlibrary", "\\usepgfplotslibrary", "\\pgfplotsset{compat", "\\tikzset", "\\definecolor", "\\newcommand"];

/// Where a picture starts in the code.
const PICTURES: &[&str] = &["\\begin{tikzpicture}", "\\begin{tikzcd}", "\\begin{circuitikz}"];

/// The labels hook (see the module docs), on one line so it moves no line of the user's code.
///
/// It records, in `\jobname.splx`: `N id depth picture mode size family/series/shape width-flag
/// cell fontname` when a node's text starts (at the end of TikZ's `\tikz@do@fig`, where the text
/// follows), `S id source` (the text, read up to its closing brace and put back unchanged; not in
/// matrix cells, whose text has no braces), `Q id depth wd ht dp {a}{b}{c}{d}{e}{f}` when the text
/// box is put down (`\pgfqboxsynced`, with the transformation that puts it: e, f is its baseline's
/// left end in the picture), `A id x y` for named nodes at the end of the picture (matrix cells
/// move after they are made), and `P picture minx miny maxx maxy`, the picture's bounding box.
pub const LABEL_HOOK: &str = r"\makeatletter\newwrite\splx@out\immediate\openout\splx@out=\jobname.splx\relax\newcount\splx@n\newcount\splx@pic\newcount\splx@depth\newif\ifsplx@cell\newif\ifsplx@grabok\gdef\splx@cur{0}\gdef\splx@names{}\def\splx@doA#1#2{\pgfpointanchor{#2}{text}\splx@w{A #1 \the\pgf@x\space\the\pgf@y}}\def\splx@w#1{\immediate\write\splx@out{#1}}\tikzset{every picture/.append style={execute at begin picture={\global\advance\splx@depth1\relax\ifnum\splx@depth=1\global\advance\splx@pic1\relax\fi},execute at end picture={\ifnum\splx@depth=1{\pgftransformreset\let\splx@do\splx@doA\splx@names}\global\let\splx@names\pgfutil@empty\splx@w{P \the\splx@pic\space\the\pgf@picminx\space\the\pgf@picminy\space\the\pgf@picmaxx\space\the\pgf@picmaxy}\fi\global\advance\splx@depth-1\relax}}}\def\splx@begin{\global\advance\splx@n1\relax\xdef\splx@cur{\the\splx@n}\ifsplx@cell\global\splx@grabokfalse\else\ifx\tikz@text@width\pgfutil@empty\global\splx@graboktrue\else\global\splx@grabokfalse\fi\fi\ifmmode\def\splx@m{m}\else\def\splx@m{t}\fi\splx@w{N \splx@cur\space\the\splx@depth\space\the\splx@pic\space\splx@m\space\f@size\space\f@family/\f@series/\f@shape\space\ifx\tikz@text@width\pgfutil@empty -\else w\fi\space\ifsplx@cell c\the\pgfmatrixcurrentrow,\the\pgfmatrixcurrentcolumn\else -\fi\space\fontname\font}\ifdefined\splx@vars{\let\protect\noexpand\splx@w{V \splx@cur\space\splx@vars}}\fi\global\splx@cellfalse\ifsplx@grabok\expandafter\splx@grab@\fi}\def\splx@v#1{\ifdefined#1\string#1=#1;\fi}\def\splx@grab@{\global\splx@grabokfalse\expandafter\splx@grab@@\expandafter{\iffalse}\fi}\long\def\splx@grab@@#1{\splx@w{S \splx@cur\space\detokenize{#1}}\splx@w{X \splx@cur\space\detokenize\expandafter{#1}}#1\egroup}\expandafter\def\expandafter\tikz@do@fig\expandafter{\tikz@do@fig\splx@begin}\ifdefined\tikz@lib@matrix@normal@start@cell\expandafter\def\expandafter\tikz@lib@matrix@normal@start@cell\expandafter{\expandafter\global\expandafter\splx@celltrue\tikz@lib@matrix@normal@start@cell}\def\splx@tmp|#1|{\global\splx@celltrue\splx@orig@with|#1|}\let\splx@orig@with\tikz@lib@matrix@with@options\let\tikz@lib@matrix@with@options\splx@tmp\fi\let\splx@q\pgfqboxsynced\def\pgfqboxsynced#1{\ifx#1\pgfnodeparttextbox\ifnum\splx@cur>0\relax\ifnum\ifpgfmatrix\ifx\pgf@node@name\pgfutil@empty0\else1\fi\else1\fi=1\relax{\pgfgettransform\splx@t\splx@w{Q \splx@cur\space\the\splx@depth\space\the\wd#1\space\the\ht#1\space\the\dp#1\space\splx@t}\ifx\pgf@node@name\pgfutil@empty\else\xdef\splx@names{\unexpanded\expandafter{\splx@names}\noexpand\splx@do{\splx@cur}{\pgf@node@name}}\fi}\fi\fi\gdef\splx@cur{0}\fi\splx@q{#1}}\makeatother";

/// What to compile: TikZ code (a picture, a picture's commands or a whole document), extra
/// preamble lines and extra TikZ libraries; whether to find its labels; the folder its files are in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TikzSource {
    pub code: String,
    pub preamble: String,
    pub libraries: Vec<String>,
    /// Record the labels (see the module docs) for editable type and live equations.
    pub labels: bool,
    /// The folder relative `\input` and data files are read from (a file's own).
    pub dir: Option<PathBuf>,
    /// A stamp of that folder's files ([`dir_stamp`]): a changed data file compiles anew.
    pub dir_stamp: u64,
}

/// A document to compile and where the user's code and preamble are in it (for error lines).
#[derive(Clone, Debug, PartialEq)]
pub struct Wrapped {
    pub text: String,
    /// The document line (1-based) of the code's first line.
    pub code_line: usize,
    /// The document lines (1-based, inclusive) of the user's preamble, when it has one.
    pub preamble_lines: Option<(usize, usize)>,
    /// Does it carry the labels hook?
    pub hooked: bool,
}

impl TikzSource {
    pub fn new(code: impl Into<String>) -> Self {
        Self { code: code.into(), ..Default::default() }
    }

    /// Is the code a whole LaTeX document (used as it is)?
    pub fn is_document(&self) -> bool {
        self.code.contains("\\documentclass")
    }

    /// A standalone page whose box is the figure's: wrapped code, or a document of class standalone.
    pub fn is_standalone(&self) -> bool {
        !self.is_document() || self.code.contains("{standalone}")
    }

    /// The same source without the labels hook.
    pub fn without_labels(&self) -> Self {
        Self { labels: false, ..self.clone() }
    }

    /// The document to compile (see the module docs): a whole document as it is (with the labels
    /// hook put just before `\begin{document}`, on its line, when it is a standalone TikZ figure);
    /// otherwise `standalone` with the common packages, the TikZ libraries, pgfplots, tikz-cd and
    /// circuitikz when the code uses them, the preamble lines the code carries, then the user's
    /// preamble; code without a picture is put in a `tikzpicture`.
    pub fn document(&self) -> Wrapped {
        if self.is_document() {
            let at = self.code.find("\\begin{document}");
            let hook = self.labels && self.code.contains("{standalone}") && self.code.contains("tikz");
            return match at {
                Some(at) if hook => {
                    let mut text = String::with_capacity(self.code.len() + LABEL_HOOK.len());
                    text.push_str(&self.code[..at]);
                    text.push_str(LABEL_HOOK);
                    text.push_str(&self.code[at..]);
                    Wrapped { text, code_line: 1, preamble_lines: None, hooked: true }
                }
                _ => Wrapped { text: self.code.clone(), code_line: 1, preamble_lines: None, hooked: false },
            };
        }
        let mut head = vec!["\\documentclass[tikz,border=0pt]{standalone}".to_string(), PACKAGES.to_string()];
        let uses = |s: &str| self.code.contains(s) || self.preamble.contains(s);
        if ["\\begin{axis}", "\\addplot", "pgfplots", "axis}"].iter().any(|s| uses(s)) {
            if !uses("{pgfplots}") {
                head.push("\\usepackage{pgfplots}".into());
            }
            if !uses("compat=") {
                head.push("\\pgfplotsset{compat=1.18}".into());
            }
        }
        if uses("tikzcd") && !uses("{tikz-cd}") {
            head.push("\\usepackage{tikz-cd}".into());
        }
        if uses("circuitikz") && !uses("\\usepackage{circuitikz}") && !uses("]{circuitikz}") {
            head.push("\\usepackage{circuitikz}".into());
        }
        // A circuit is cropped to its box as a picture is.
        if uses("\\begin{circuitikz}") {
            head.push("\\standaloneenv{circuitikz}".into());
        }
        let mut libs: Vec<&str> = LIBRARIES.to_vec();
        for l in &self.libraries {
            let l = l.trim();
            if !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && !libs.contains(&l) {
                libs.push(l);
            }
        }
        head.push(format!("\\usetikzlibrary{{{}}}", libs.join(",")));
        // The code's own preamble lines (before its picture) go to the preamble; blank lines keep
        // their place so error lines still count from the code's start.
        let start = PICTURES.iter().filter_map(|m| self.code.find(m)).min().unwrap_or(self.code.len());
        let mut body = String::with_capacity(self.code.len() + 64);
        let mut offset = 0;
        for line in self.code.split_inclusive('\n') {
            let t = line.trim_start();
            if offset < start && PREAMBLE_COMMANDS.iter().any(|c| t.starts_with(c)) {
                head.push(line.trim_end().to_string());
                body.push_str(if line.ends_with('\n') { "\n" } else { "" });
            } else {
                body.push_str(line);
            }
            offset += line.len();
        }
        let mut preamble_lines = None;
        let user = self.preamble.trim_end();
        if !user.is_empty() {
            let first = head.iter().map(|h| h.lines().count().max(1)).sum::<usize>() + 1;
            head.push(user.to_string());
            preamble_lines = Some((first, first + user.lines().count().max(1) - 1));
        }
        if self.labels {
            let vars = foreach_vars(&self.code);
            if !vars.is_empty() {
                let list: String = vars.iter().map(|v| format!("\\splx@v\\{v}")).collect();
                head.push(format!("\\makeatletter\\def\\splx@vars{{{list}}}\\makeatother"));
            }
            head.push(LABEL_HOOK.to_string());
        }
        let picture = start < self.code.len();
        let mut text = head.join("\n");
        text.push_str("\n\\begin{document}\n");
        if !picture {
            text.push_str("\\begin{tikzpicture}\n");
        }
        let code_line = text.lines().count() + 1;
        text.push_str(body.trim_end_matches(['\n', '\r']));
        text.push('\n');
        if !picture {
            text.push_str("\\end{tikzpicture}\n");
        }
        text.push_str("\\end{document}\n");
        Wrapped { text, code_line, preamble_lines, hooked: self.labels }
    }

    /// The name of its PDF in the cache: a hash of the document compiled (and of its folder).
    pub fn cache_name(&self) -> String {
        let mut key = self.document().text;
        if let Some(d) = &self.dir {
            key.push_str(&format!("\n%dir {} {}", d.display(), self.dir_stamp));
        }
        format!("tikz-{}", &crate::tex::sha1_hex(key.as_bytes())[..16])
    }

    /// The preamble lines a label's live equation can use: the user's own (packages and macros),
    /// without those only TikZ understands.
    pub fn equation_lines(&self) -> String {
        let tikz_only = ["\\usetikzlibrary", "\\tikzset", "\\pgfplotsset", "\\usepgfplotslibrary", "\\tikzcdset", "\\ctikzset"];
        let tikz_packages = ["{tikz}", "{pgfplots}", "{tikz-cd}", "{circuitikz}", "{pgf}"];
        let mut out = String::new();
        let lines = self.preamble.lines().chain(self.code.lines().take_while(|l| !PICTURES.iter().any(|p| l.contains(p))));
        for l in lines {
            let t = l.trim();
            let keep = !t.is_empty()
                && !t.starts_with('%')
                && !tikz_only.iter().any(|c| t.starts_with(c))
                && !(t.starts_with("\\usepackage") && tikz_packages.iter().any(|p| t.contains(p)))
                && (t.starts_with("\\usepackage")
                    || t.starts_with("\\newcommand")
                    || t.starts_with("\\renewcommand")
                    || t.starts_with("\\DeclareMathOperator")
                    || t.starts_with("\\definecolor")
                    || t.starts_with("\\def\\"));
            if keep {
                out.push_str(t);
                out.push('\n');
            }
        }
        out
    }
}

/// The variables of the code's `\\foreach` loops (`\\foreach \\x/\\y in …` → `x`, `y`): a label that
/// uses one gets its value for that node.
pub fn foreach_vars(code: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (at, _) in code.match_indices("\\foreach") {
        let mut rest = code[at + "\\foreach".len()..].trim_start();
        // `\foreach [count=\n] \x in`: options first.
        if rest.starts_with('[')
            && let Some(end) = rest.find(']')
        {
            let opts = &rest[..end];
            for (i, _) in opts.match_indices("count=\\").chain(opts.match_indices("evaluate=\\")) {
                let name: String = opts[i..].split('\\').nth(1).unwrap_or_default().chars().take_while(char::is_ascii_alphabetic).collect();
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
            rest = rest[end + 1..].trim_start();
        }
        while let Some(r) = rest.strip_prefix('\\') {
            let name: String = r.chars().take_while(char::is_ascii_alphabetic).collect();
            if name.is_empty() || name == "in" {
                break;
            }
            if !out.contains(&name) && out.len() < 16 {
                out.push(name.clone());
            }
            rest = r[name.len()..].trim_start();
            match rest.strip_prefix('/') {
                Some(r) => rest = r.trim_start(),
                None => break,
            }
        }
    }
    out
}

/// `source` with the loop variables in `vars` (`(\"i\", \"2\")`) replaced by their values.
fn substitute(source: &str, vars: &[(String, String)]) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name: String = after.chars().take_while(char::is_ascii_alphabetic).collect();
        match vars.iter().find(|(n, _)| !name.is_empty() && *n == name) {
            Some((_, v)) => {
                out.push_str(v);
                // \detokenize puts a space after a control word.
                rest = after[name.len()..].strip_prefix(' ').unwrap_or(&after[name.len()..]);
            }
            None => {
                out.push('\\');
                out.push_str(&name);
                rest = &after[name.len()..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A stamp of the files directly in `dir` (their names, sizes and modification times), so a figure
/// that reads them compiles again when one changes. 0 when the folder can't be read.
#[cfg(not(target_arch = "wasm32"))]
pub fn dir_stamp(dir: &std::path::Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut entries: Vec<(String, u64, u128)> = rd
        .flatten()
        .take(512)
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
            m.is_file().then(|| (e.file_name().to_string_lossy().into_owned(), m.len(), t))
        })
        .collect();
    entries.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    entries.hash(&mut h);
    h.finish()
}

#[cfg(target_arch = "wasm32")]
pub fn dir_stamp(_dir: &std::path::Path) -> u64 {
    0
}

/// Why a figure didn't compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TikzFailure {
    /// LaTeX rejected the code (its first error, on the user's line). The same code fails again.
    Latex(String),
    /// The tools are missing or failed to run; trying again later may work.
    Tool(String),
    /// Stopped because nobody waits for it any more (a preview of code typed over).
    Cancelled,
}

impl TikzFailure {
    pub fn message(&self) -> &str {
        match self {
            TikzFailure::Latex(m) | TikzFailure::Tool(m) => m,
            TikzFailure::Cancelled => "cancelled",
        }
    }
}

/// One node's text, as the labels hook reported it (lengths in TeX points).
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// Typeset in maths mode (`execute at begin node=$`, tikz-cd's cells).
    pub math: bool,
    /// The font size (`\f@size`).
    pub size: f64,
    /// LaTeX's font family, series and shape (`lmr`, `m`, `n`).
    pub family: String,
    pub series: String,
    pub shape: String,
    /// Set in a box of fixed width (`text width`): several lines.
    pub block: bool,
    /// A matrix cell (row, column), 1-based.
    pub cell: Option<(u32, u32)>,
    /// The font file of the text font (`lmroman10-regular`), when it is an OpenType font.
    pub font_file: Option<String>,
    /// The text between the node's braces.
    pub source: Option<String>,
    /// The text box: width, height above the baseline and depth below it.
    pub wd: f64,
    pub ht: f64,
    pub dp: f64,
    /// The box's transformation in the picture: `[a, b, c, d, e, f]` (TeX's y up; e, f is the
    /// left end of the baseline).
    pub m: [f64; 6],
}

/// The labels of a figure's first picture (see the module docs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Labels {
    /// The picture's bounding box: min x, min y, max x, max y (TeX points, y up).
    pub bbox: [f64; 4],
    pub labels: Vec<Label>,
    /// Font files fetched for type: file name (as in [`Label::font_file`]) → its path in the cache.
    pub fonts: HashMap<String, PathBuf>,
}

/// A compiled figure: its PDF, its labels when they were asked for and found, and notes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TikzOutput {
    pub pdf: Vec<u8>,
    pub labels: Option<Labels>,
    pub notes: Vec<String>,
}

/// TeX points from `12.5pt`.
fn pt(s: &str) -> Option<f64> {
    s.trim().trim_end_matches("pt").parse::<f64>().ok().filter(|v| v.is_finite())
}

/// `{1.0}{0.0}{0.0}{1.0}{-3.75pt}{0.0pt}` → its six numbers.
fn matrix(s: &str) -> Option<[f64; 6]> {
    let parts: Vec<f64> = s.split('}').map(|p| p.trim().trim_start_matches('{')).filter(|p| !p.is_empty()).filter_map(pt).collect();
    parts.try_into().ok()
}

/// The labels the hook wrote (`figure.splx`), those of the first picture that were put down.
pub fn parse_labels(text: &str) -> Option<Labels> {
    #[derive(Default)]
    struct Rec {
        math: bool,
        size: f64,
        fss: [String; 3],
        block: bool,
        cell: Option<(u32, u32)>,
        font: Option<String>,
        pic: u32,
        source: Option<String>,
        vars: Vec<(String, String)>,
        q: Option<(f64, f64, f64, [f64; 6])>,
        a: Option<(f64, f64)>,
    }
    let mut recs: Vec<(u32, Rec)> = vec![];
    let mut bbox = None;
    let find = |recs: &mut Vec<(u32, Rec)>, id: u32| recs.iter().position(|(i, _)| *i == id);
    for line in text.lines().take(100_000) {
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (id, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let Ok(id) = id.parse::<u32>() else { continue };
        match kind {
            "N" => {
                let f: Vec<&str> = rest.splitn(8, ' ').collect();
                let [_depth, pic, mode, size, fss, width, cell, ..] = f[..] else { continue };
                let mut fs = fss.split('/').map(str::to_string);
                let cell = cell.strip_prefix('c').and_then(|c| c.split_once(',')).and_then(|(r, c)| Some((r.parse().ok()?, c.parse().ok()?)));
                let fontname = f.get(7).copied().unwrap_or_default();
                let font = fontname.split_once('[').and_then(|(_, r)| r.split_once(']')).map(|(f, _)| f.to_string()).filter(|f| !f.is_empty());
                let rec = Rec {
                    math: mode == "m",
                    size: pt(size).unwrap_or(10.0),
                    fss: [fs.next().unwrap_or_default(), fs.next().unwrap_or_default(), fs.next().unwrap_or_default()],
                    block: width == "w",
                    cell,
                    font,
                    pic: pic.parse().unwrap_or(0),
                    ..Default::default()
                };
                match find(&mut recs, id) {
                    Some(i) => recs[i].1 = rec,
                    None => recs.push((id, rec)),
                }
            }
            "V" => {
                if let Some(i) = find(&mut recs, id) {
                    recs[i].1.vars = rest
                        .split(';')
                        .filter_map(|kv| kv.trim().strip_prefix('\\')?.split_once('='))
                        .map(|(k, v)| (k.trim().to_string(), v.trim().trim_start_matches('{').trim_end_matches('}').to_string()))
                        .filter(|(k, v)| !k.is_empty() && !v.contains('\\'))
                        .collect();
                }
            }
            "S" => {
                if let Some(i) = find(&mut recs, id) {
                    recs[i].1.source = Some(rest.to_string());
                }
            }
            // The source expanded once: a pgfplots axis label's text (its source is a macro).
            "X" => {
                if let Some(i) = find(&mut recs, id)
                    && recs[i].1.source.as_deref().is_some_and(|s| s.trim() == "\\pgfplots@label@")
                {
                    recs[i].1.source = Some(rest.to_string());
                }
            }
            "Q" => {
                let f: Vec<&str> = rest.splitn(5, ' ').collect();
                if let [_depth, wd, ht, dp, m] = f[..]
                    && let (Some(wd), Some(ht), Some(dp), Some(m)) = (pt(wd), pt(ht), pt(dp), matrix(m))
                    && let Some(i) = find(&mut recs, id)
                {
                    recs[i].1.q = Some((wd, ht, dp, m));
                }
            }
            "A" => {
                if let Some((x, y)) = rest.split_once(' ')
                    && let (Some(x), Some(y)) = (pt(x), pt(y))
                    && let Some(i) = find(&mut recs, id)
                {
                    recs[i].1.a = Some((x, y));
                }
            }
            // `P 1 minx miny maxx maxy`: `id` is the picture's number.
            "P" if id == 1 => {
                let v: Vec<f64> = rest.split(' ').filter_map(pt).collect();
                if let [a, b, c, d] = v[..] {
                    bbox = Some([a, b, c, d]);
                }
            }
            _ => {}
        }
    }
    let bbox = bbox?;
    let labels = recs
        .into_iter()
        .filter(|(_, r)| r.pic == 1)
        .filter_map(|(_, r)| {
            let (wd, ht, dp, mut m) = r.q?;
            if let Some((x, y)) = r.a {
                m[4] = x;
                m[5] = y;
            }
            let [f, s, sh] = r.fss;
            Some(Label {
                math: r.math,
                size: r.size,
                family: f,
                series: s,
                shape: sh,
                block: r.block,
                cell: r.cell,
                font_file: r.font,
                source: r.source.map(|s| if r.vars.is_empty() { s } else { substitute(&s, &r.vars) }),
                wd,
                ht,
                dp,
                m,
            })
        })
        .collect();
    Some(Labels { bbox, labels, fonts: HashMap::new() })
}

/// LaTeX's first error, its line counted in the user's code (or preamble): `line 3: Undefined
/// control sequence (\drw (0,0) circle (1);)`. A missing package says so.
pub fn tikz_error(output: &str, src: &TikzSource, wrapped: &Wrapped) -> String {
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    // `error: name.tex:5: Undefined control sequence` (tectonic) or `! …` with `l.5 …` (a TeX log).
    let mut found: Option<(Option<usize>, String)> = None;
    for (i, l) in lines.iter().enumerate() {
        if let Some(rest) = l.strip_prefix("error: ")
            && let Some(p) = rest.find(".tex:")
        {
            let after = &rest[p + 5..];
            if let Some(c) = after.find(": ")
                && let Ok(n) = after[..c].parse::<usize>()
            {
                let mut msg = after[c + 2..].trim().trim_start_matches(['!', ' ']).trim_end_matches('.').to_string();
                // tectonic splits a long message over lines: keep the rest of its sentence.
                for more in lines.iter().skip(i + 1).take(3) {
                    if more.trim().is_empty() || more.starts_with("error:") || more.starts_with("note:") || more.starts_with("warning:") {
                        break;
                    }
                    msg.push(' ');
                    msg.push_str(more.trim().trim_end_matches('.'));
                }
                found = Some((Some(n), msg));
                break;
            }
        }
        if let Some(msg) = l.strip_prefix("! ") {
            let n = lines.iter().skip(i + 1).take(8).find_map(|x| x.trim().strip_prefix("l.")).and_then(|x| {
                let d: String = x.chars().take_while(char::is_ascii_digit).collect();
                d.parse().ok()
            });
            found = Some((n, msg.trim().trim_end_matches('.').to_string()));
            break;
        }
    }
    let Some((n, msg)) = found else { return crate::tex::first_error(output) };
    let msg = missing_package(&msg).unwrap_or(msg);
    let Some(n) = n else { return msg };
    let doc_line = wrapped.text.lines().nth(n.saturating_sub(1)).unwrap_or_default().trim();
    let quote = |s: &str| {
        let short: String = s.chars().take(80).collect();
        if short.is_empty() || s.len() > 400 {
            String::new()
        } else if short.len() < s.len() {
            format!(" ({short}…)")
        } else {
            format!(" ({short})")
        }
    };
    // TeX may report a preamble line's error (a missing package) on the line after it.
    if let Some((a, b)) = wrapped.preamble_lines
        && (a..wrapped.code_line).contains(&n)
    {
        let k = n.min(b);
        let line = wrapped.text.lines().nth(k - 1).unwrap_or_default().trim();
        return format!("preamble line {}: {msg}{}", k - a + 1, quote(line));
    }
    let code_lines = src.code.lines().count().max(1);
    if n >= wrapped.code_line && n < wrapped.code_line + code_lines {
        return format!("line {}: {msg}{}", n - wrapped.code_line + 1, quote(doc_line));
    }
    if n > wrapped.code_line {
        // Reported after the code (a path left open runs into the closing `\end{tikzpicture}`).
        return format!("line {code_lines}: {msg}");
    }
    msg
}

/// `LaTeX Error: File `nosuch.sty' not found` → a message that says what happened.
fn missing_package(msg: &str) -> Option<String> {
    let (_, rest) = msg.split_once("File `")?;
    let (file, _) = rest.split_once('\'')?;
    if !msg.contains("not found") {
        return None;
    }
    let kind = if file.ends_with(".sty") {
        "package"
    } else if file.starts_with("tikzlibrary") || file.starts_with("pgflibrary") {
        "TikZ library"
    } else {
        "file"
    };
    let name = file.trim_end_matches(".sty").trim_start_matches("tikzlibrary").trim_end_matches(".code.tex");
    Some(format!(
        "the {kind} `{name}` isn't available. Packages are downloaded the first time a figure uses them, and this one isn't in the TeX Live bundle: check its name"
    ))
}

/// Compiles a figure to PDF (and its labels). Blocking; `cancelled` is asked while LaTeX runs.
pub trait TikzRunner: Send + Sync {
    fn run(&self, src: &TikzSource, cancelled: &dyn Fn() -> bool) -> Result<TikzOutput, TikzFailure>;
}

/// Most results kept in memory; the oldest half goes when it fills up.
const MEMO_MAX: usize = 128;

/// A compiled figure or why it didn't compile.
pub type Compiled = Result<Arc<TikzOutput>, TikzFailure>;

type Memo = (HashMap<TikzSource, Compiled>, Vec<TikzSource>);

/// Compiles with a [`TikzRunner`] and remembers the results (see the module docs).
pub struct TikzCompiler {
    runner: Option<Arc<dyn TikzRunner>>,
    memo: Mutex<Memo>,
}

impl Default for TikzCompiler {
    /// Tectonic on the desktop, nothing on the web.
    fn default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::new(Some(Arc::new(TectonicTikz::default())))
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::new(None)
        }
    }
}

impl TikzCompiler {
    pub fn new(runner: Option<Arc<dyn TikzRunner>>) -> Self {
        Self { runner, memo: Mutex::default() }
    }

    /// Can it compile at all (false on the web)?
    pub fn available(&self) -> bool {
        self.runner.is_some()
    }

    fn memo(&self) -> std::sync::MutexGuard<'_, Memo> {
        // A thread that panicked while holding the lock left a consistent map: keep using it.
        self.memo.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The last result for `src` in this process, a tool failure included. Never runs LaTeX.
    pub fn cached(&self, src: &TikzSource) -> Option<Compiled> {
        self.memo().0.get(src).cloned()
    }

    /// Compile `src` (blocking: LaTeX takes a moment), or return what's remembered. A tool
    /// failure is remembered for [`TikzCompiler::cached`] but tried again here.
    pub fn compile(&self, src: &TikzSource) -> Compiled {
        self.compile_with(src, &|| false)
    }

    /// [`TikzCompiler::compile`] that stops when `cancelled` says so (nothing is remembered then).
    pub fn compile_with(&self, src: &TikzSource, cancelled: &dyn Fn() -> bool) -> Compiled {
        if let Some(r) = self.cached(src).filter(|r| !matches!(r, Err(TikzFailure::Tool(_)))) {
            return r;
        }
        let r = match &self.runner {
            Some(runner) => runner.run(src, cancelled).map(Arc::new),
            None => Err(TikzFailure::Tool("TikZ figures can't be compiled here (LaTeX runs in the desktop app)".into())),
        };
        if r == Err(TikzFailure::Cancelled) {
            return r;
        }
        let mut m = self.memo();
        if m.0.len() >= MEMO_MAX {
            let old: Vec<TikzSource> = m.1.drain(..MEMO_MAX / 2).collect();
            for k in old {
                m.0.remove(&k);
            }
        }
        if m.0.insert(src.clone(), r.clone()).is_none() {
            m.1.push(src.clone());
        }
        r
    }
}

/// The font files fetched for type and registered with the font list: path → family and style.
/// A font file and the family and style it holds (None: not a font).
type FontEntry = (PathBuf, Option<(String, String)>);

static FONTS: Mutex<Vec<FontEntry>> = Mutex::new(Vec::new());

/// The family and style of the font file at `path`, added to the app's fonts (once per file).
pub fn register_font(path: &std::path::Path) -> Option<(String, String)> {
    let mut known = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, named)) = known.iter().find(|(p, _)| p == path) {
        return named.clone();
    }
    let named = std::fs::read(path).ok().and_then(|b| splinx_text::FontDb::global().add_font_named(b));
    known.push((path.to_path_buf(), named.clone()));
    named
}

/// The folder TeX's fonts are kept in for type that came from a figure.
#[cfg(not(target_arch = "wasm32"))]
pub fn fonts_dir() -> PathBuf {
    let tex = crate::storage::cache_dir(crate::storage::TEX).unwrap_or_else(|| std::env::temp_dir().join("splinx-tex"));
    tex.join("fonts")
}

/// The fonts fetched for earlier figures, added to the app's fonts so their type shows in its font
/// (once per process; a no-op on the web).
pub fn register_cached_fonts() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static DONE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        DONE.get_or_init(|| {
            let Ok(rd) = std::fs::read_dir(fonts_dir()) else { return };
            for e in rd.flatten().take(64) {
                let p = e.path();
                if matches!(p.extension().and_then(|x| x.to_str()), Some("otf" | "ttf")) {
                    register_font(&p);
                }
            }
        });
    }
}

/// Compiles with the `tectonic` command, caching the PDF on disk (desktop).
#[cfg(not(target_arch = "wasm32"))]
pub struct TectonicTikz {
    pub cache: std::path::PathBuf,
    /// The longest a compilation may take before it is stopped.
    pub timeout: std::time::Duration,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for TectonicTikz {
    fn default() -> Self {
        // No home folder at all: the temporary folder (still a cache shared with scripts).
        let cache = crate::storage::cache_dir(crate::storage::TEX).unwrap_or_else(|| std::env::temp_dir().join("splinx-tex"));
        Self { cache, timeout: std::time::Duration::from_secs(120) }
    }
}

/// A child's output pipe read to the end on a thread of its own.
#[cfg(not(target_arch = "wasm32"))]
fn drain(r: Option<impl std::io::Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(mut r) = r {
            let _ = r.read_to_end(&mut s);
        }
        s
    })
}

/// A proxy nothing listens on: tectonic's network calls fail at once in an offline run.
#[cfg(not(target_arch = "wasm32"))]
const NO_NETWORK: &str = "http://127.0.0.1:9";

/// How a tectonic run ended.
#[cfg(not(target_arch = "wasm32"))]
enum Ran {
    Done { ok: bool, stdout: Vec<u8>, output: String },
    Failed(TikzFailure),
}

/// Did an offline run fail for want of a file the cache doesn't hold (so an online run may work)?
#[cfg(not(target_arch = "wasm32"))]
fn wants_download(output: &str) -> bool {
    output.contains("not found") || output.contains("only cached") || output.contains("not cached") || output.contains("No such file")
}

/// Did an online run fail to reach the bundle server?
#[cfg(not(target_arch = "wasm32"))]
fn network_failed(output: &str) -> bool {
    let o = output.to_ascii_lowercase();
    ["failed to download", "error sending request", "dns error", "connection refused", "network is unreachable", "timed out"]
        .iter()
        .any(|s| o.contains(s))
}

#[cfg(not(target_arch = "wasm32"))]
impl TectonicTikz {
    /// Run tectonic with `args` in `dir`, offline (its cache only) or online, stopping it at the
    /// deadline or when `cancelled` says so.
    fn tectonic(&self, args: &[std::ffi::OsString], dir: &std::path::Path, offline: bool, cancelled: &dyn Fn() -> bool) -> Ran {
        use std::process::{Command, Stdio};
        let tectonic = match crate::search_path::find_tool("tectonic") {
            Ok(t) => t,
            Err(e) => return Ran::Failed(TikzFailure::Tool(format!("LaTeX isn't installed: TikZ figures need tectonic. {e}"))),
        };
        let mut cmd = Command::new(&tectonic);
        cmd.args(args)
            .current_dir(dir)
            .env("PATH", crate::search_path::child_path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if offline {
            for v in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
                cmd.env(v, NO_NETWORK);
            }
            cmd.env_remove("NO_PROXY").env_remove("no_proxy");
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return Ran::Failed(TikzFailure::Tool(format!("couldn't run tectonic: {e}"))),
        };
        // The output is read on threads (a full pipe would stall LaTeX) while this waits with a deadline.
        let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let start = std::time::Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Ok(s),
                Ok(None) if cancelled() => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(TikzFailure::Cancelled);
                }
                Ok(None) if start.elapsed() > self.timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(TikzFailure::Tool(format!(
                        "LaTeX took longer than {} s and was stopped. The figure may never finish (check \\foreach ranges and recursive macros), or packages took too long to download",
                        self.timeout.as_secs()
                    )));
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
                Err(e) => break Err(TikzFailure::Tool(format!("couldn't run tectonic: {e}"))),
            }
        };
        let stdout = out.join().unwrap_or_default();
        let stderr = err.join().unwrap_or_default();
        match status {
            Ok(s) => {
                Ran::Done { ok: s.success(), output: format!("{}\n{}", String::from_utf8_lossy(&stderr), String::from_utf8_lossy(&stdout)), stdout }
            }
            Err(f) => Ran::Failed(f),
        }
    }

    /// Run `args` offline first, then online when the cache lacks a file. Returns the run and
    /// whether it went online.
    fn offline_first(&self, args: &[std::ffi::OsString], dir: &std::path::Path, cancelled: &dyn Fn() -> bool) -> (Ran, bool) {
        // One tectonic at a time in this process: runs side by side (one downloading into the cache
        // another reads) can fail to load a font.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut offline = args.to_vec();
        if args.first().is_some_and(|a| a == "-X") && args.get(1).is_some_and(|a| a == "compile") {
            offline.insert(2, "-C".into());
        }
        let first = self.tectonic(&offline, dir, true, cancelled);
        match &first {
            Ran::Done { ok: false, output, .. } if wants_download(output) => {
                if std::env::var_os("SPLX_DEBUG").is_some() {
                    eprintln!("OFFLINE FAILED: {output}");
                }
                (self.tectonic(args, dir, false, cancelled), true)
            }
            _ => (first, false),
        }
    }

    /// The font file `file` (`lmroman10-regular`) from tectonic's bundle, kept in [`fonts_dir`].
    fn font(&self, file: &str) -> Option<PathBuf> {
        if file.is_empty() || !file.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
            return None;
        }
        let dir = fonts_dir();
        let names: Vec<String> = if file.ends_with(".otf") || file.ends_with(".ttf") {
            vec![file.to_string()]
        } else {
            vec![format!("{file}.otf"), format!("{file}.ttf")]
        };
        for name in &names {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
        std::fs::create_dir_all(&dir).ok()?;
        for name in names {
            let args: Vec<std::ffi::OsString> = vec!["-X".into(), "bundle".into(), "cat".into(), name.clone().into()];
            let (ran, _) = self.offline_first(&args, &dir, &|| false);
            let ran = match ran {
                Ran::Done { ok: false, .. } => self.tectonic(&args, &dir, false, &|| false),
                r => r,
            };
            if let Ran::Done { ok: true, stdout, .. } = ran
                && stdout.len() > 1024
                && (stdout.starts_with(b"OTTO") || stdout.starts_with(&[0, 1, 0, 0]) || stdout.starts_with(b"true"))
            {
                let path = dir.join(&name);
                let tmp = dir.join(format!("{name}.{}.part", std::process::id()));
                if std::fs::write(&tmp, &stdout).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                    return Some(path);
                }
                let _ = std::fs::remove_file(&tmp);
            }
        }
        None
    }

    /// Compile `src` (the hooked document when it asks for labels). A failure says whether the
    /// labels hook was in the way (TeX's log names its macros).
    fn compile(&self, src: &TikzSource, cancelled: &dyn Fn() -> bool) -> Result<TikzOutput, (TikzFailure, bool)> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static RUN: AtomicU64 = AtomicU64::new(0);
        let tool = |e: std::io::Error| TikzFailure::Tool(e.to_string());
        let wrapped = src.document();
        let name = src.cache_name();
        let pdf = self.cache.join(format!("{name}.pdf"));
        let splx = self.cache.join(format!("{name}.splx"));
        // A whole PDF only (a writer that crashed leaves none: entries are published by renaming).
        // A cached figure with a folder is compiled again (its files may have changed since).
        if let Ok(bytes) = std::fs::read(&pdf)
            && bytes.starts_with(b"%PDF")
            && bytes[bytes.len().saturating_sub(64)..].windows(5).any(|w| w == b"%%EOF")
            && (!wrapped.hooked || splx.is_file())
        {
            crate::storage::touch(&pdf);
            let labels = if wrapped.hooked { std::fs::read_to_string(&splx).ok().and_then(|t| parse_labels(&t)) } else { None };
            return Ok(TikzOutput { pdf: bytes, labels, notes: vec![] });
        }
        // A folder of its own per run: another process may compile the same figure now.
        let dir = self.cache.join(format!("{name}-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).map_err(|e| (tool(e), false))?;
        let cleanup = || {
            // Leftovers only cost disk space: ignore failures.
            let _ = std::fs::remove_dir_all(&dir);
        };
        let tex = dir.join("figure.tex");
        if let Err(e) = std::fs::write(&tex, &wrapped.text) {
            cleanup();
            return Err((tool(e), false));
        }
        let mut args: Vec<std::ffi::OsString> = vec!["-X".into(), "compile".into()];
        match &src.dir {
            // The user's own file: its folder is searched for \input and data files (which an
            // untrusted run doesn't allow; shell escape stays off either way).
            Some(d) => {
                let mut z = std::ffi::OsString::from("search-path=");
                z.push(d.as_os_str());
                args.extend(["-Z".into(), z]);
            }
            None => args.push("--untrusted".into()),
        }
        if wrapped.hooked {
            args.extend(["-k".into(), "--keep-logs".into()]);
        }
        args.push(tex.clone().into_os_string());
        let (ran, online) = self.offline_first(&args, &dir, cancelled);
        let (ok, output) = match ran {
            Ran::Done { ok, output, .. } => (ok, output),
            Ran::Failed(f) => {
                cleanup();
                return Err((f, false));
            }
        };
        let made = dir.join("figure.pdf");
        if !ok || !made.is_file() {
            let hook = wrapped.hooked && std::fs::read_to_string(dir.join("figure.log")).is_ok_and(|l| l.contains("splx@"));
            cleanup();
            if online && network_failed(&output) {
                return Err((
                    TikzFailure::Tool(
                        "LaTeX downloads the packages a figure needs the first time it uses them, and the download failed: check the internet connection and try again".into(),
                    ),
                    false,
                ));
            }
            return Err((TikzFailure::Latex(tikz_error(&output, src, &wrapped)), hook));
        }
        let bytes = std::fs::read(&made).map_err(tool);
        let labels_text = if wrapped.hooked { std::fs::read_to_string(dir.join("figure.splx")).ok() } else { None };
        // Kept for next time (and other processes), published with one rename so readers see all of
        // it or nothing (the labels first: a PDF without them isn't taken). A failed rename
        // (Windows, while another process reads the entry) only loses that.
        if bytes.is_ok() && src.dir.is_none() {
            let labels_kept = labels_text.as_ref().is_none_or(|_| std::fs::rename(dir.join("figure.splx"), &splx).is_ok());
            if labels_kept && std::fs::rename(&made, &pdf).is_ok() {
                crate::storage::note_write(&self.cache, crate::storage::cap(crate::storage::TEX));
            }
        }
        cleanup();
        let mut notes = vec![];
        if online {
            notes.push("LaTeX downloaded the packages this figure uses (once: later figures compile offline)".into());
        }
        Ok(TikzOutput { pdf: bytes.map_err(|e| (e, false))?, labels: labels_text.as_deref().and_then(parse_labels), notes })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl TikzRunner for TectonicTikz {
    fn run(&self, src: &TikzSource, cancelled: &dyn Fn() -> bool) -> Result<TikzOutput, TikzFailure> {
        let mut out = match self.compile(src, cancelled) {
            Ok(o) => o,
            // The hook met code it doesn't know: the figure without editable labels, if it compiles.
            Err((TikzFailure::Latex(e), true)) => match self.compile(&src.without_labels(), cancelled) {
                Ok(mut o) => {
                    o.notes.push("the labels came in as outlines (they couldn't be read from this figure)".into());
                    o
                }
                Err((TikzFailure::Latex(_), _)) => return Err(TikzFailure::Latex(e)),
                Err((f, _)) => return Err(f),
            },
            Err((f, _)) => return Err(f),
        };
        // The fonts plain labels are set in, for type in the same font.
        if let Some(l) = &mut out.labels {
            let files: Vec<String> = l.labels.iter().filter(|x| !x.math && x.source.is_some()).filter_map(|x| x.font_file.clone()).collect();
            for f in files {
                if !l.fonts.contains_key(&f)
                    && let Some(p) = self.font(&f)
                {
                    l.fonts.insert(f, p);
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_a_picture_its_commands_and_keeps_a_document() {
        let pic = TikzSource::new("\\begin{tikzpicture}\n\\draw (0,0) -- (1,1);\n\\end{tikzpicture}");
        let w = pic.document();
        assert!(w.text.starts_with("\\documentclass[tikz,border=0pt]{standalone}\n"));
        assert!(w.text.contains("\\usetikzlibrary{arrows,arrows.meta,calc,"));
        assert!(!w.text.contains("pgfplots") && !w.text.contains("tikz-cd") && !w.hooked && !w.text.contains("splx"));
        assert_eq!(w.text.lines().nth(w.code_line - 1), Some("\\begin{tikzpicture}"));
        assert_eq!(w.text.matches("\\begin{tikzpicture}").count(), 1);
        // Bare commands get a picture.
        let bare = TikzSource::new("\\draw (0,0) circle (1);").document();
        assert_eq!(bare.text.lines().nth(bare.code_line - 2), Some("\\begin{tikzpicture}"));
        assert_eq!(bare.text.lines().nth(bare.code_line - 1), Some("\\draw (0,0) circle (1);"));
        // A whole document is used as it is.
        let doc = TikzSource::new("\\documentclass{standalone}\n\\begin{document}x\\end{document}");
        assert_eq!(doc.document().text, doc.code);
        assert_eq!(doc.document().code_line, 1);
        // pgfplots and tikz-cd when used; preamble lines of the snippet move up, keeping the line count.
        let plot = TikzSource {
            code: "\\usetikzlibrary{3d}\n\\begin{tikzpicture}\\begin{axis}\\addplot {x};\\end{axis}\\end{tikzpicture}".into(),
            preamble: "\\newcommand{\\R}{\\mathbb{R}}".into(),
            libraries: vec!["spy".into(), "bad}lib".into()],
            ..Default::default()
        };
        let w = plot.document();
        assert!(w.text.contains("\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}"));
        assert!(w.text.contains(",spy}") && !w.text.contains("bad}lib"));
        let head = w.text.split("\\begin{document}").next().unwrap();
        assert!(head.contains("\\usetikzlibrary{3d}") && head.contains("\\newcommand{\\R}"));
        assert_eq!(w.text.lines().nth(w.code_line), Some("\\begin{tikzpicture}\\begin{axis}\\addplot {x};\\end{axis}\\end{tikzpicture}"));
        let (a, b) = w.preamble_lines.unwrap();
        assert_eq!(a, b);
        assert_eq!(w.text.lines().nth(a - 1), Some("\\newcommand{\\R}{\\mathbb{R}}"));
        assert!(TikzSource::new("\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}").document().text.contains("\\usepackage{tikz-cd}"));
        assert!(
            TikzSource::new("\\begin{circuitikz}\\draw (0,0) to[R] (2,0);\\end{circuitikz}").document().text.contains("\\usepackage{circuitikz}")
        );
        assert_ne!(pic.cache_name(), plot.cache_name());
        assert!(pic.cache_name().starts_with("tikz-") && pic.cache_name().len() == 21);
        // The labels hook: one more preamble line (the code's lines don't move), its own cache entry.
        let hooked = TikzSource { labels: true, ..pic.clone() };
        let h = hooked.document();
        assert!(h.hooked && h.text.contains(LABEL_HOOK) && !LABEL_HOOK.contains('\n'));
        assert_eq!(h.text.lines().nth(h.code_line - 1), Some("\\begin{tikzpicture}"));
        assert_ne!(hooked.cache_name(), pic.cache_name());
        // A standalone document gets it on the line of \begin{document}; another class doesn't.
        let sa =
            TikzSource { labels: true, ..TikzSource::new("\\documentclass{standalone}\n\\usepackage{tikz}\n\\begin{document}\nx\n\\end{document}") };
        let w = sa.document();
        assert!(w.hooked && w.text.lines().count() == sa.code.lines().count());
        let art = TikzSource { labels: true, ..TikzSource::new("\\documentclass{article}\n\\usepackage{tikz}\n\\begin{document}x\\end{document}") };
        assert!(!art.document().hooked);
        // A folder changes the cache name.
        let dir = TikzSource { dir: Some("/tmp/x".into()), dir_stamp: 3, ..pic.clone() };
        assert_ne!(dir.cache_name(), pic.cache_name());
        // The preamble lines a live equation can use.
        let eq = TikzSource {
            code: "\\usepackage{xcolor}\n\\usetikzlibrary{calc}\n\\begin{tikzpicture}\\end{tikzpicture}".into(),
            preamble: "\\usepackage{pgfplots}\n\\newcommand{\\R}{\\mathbb{R}}\n\\tikzset{x=1cm}".into(),
            ..Default::default()
        };
        assert_eq!(eq.equation_lines(), "\\newcommand{\\R}{\\mathbb{R}}\n\\usepackage{xcolor}\n");
    }

    #[test]
    fn errors_name_the_users_line() {
        let src = TikzSource::new("\\begin{tikzpicture}\n\\drw (0,0) circle (1);\n\\end{tikzpicture}");
        let w = src.document();
        let n = w.code_line + 1;
        let out =
            format!("note: Running TeX ...\nerror: figure.tex:{n}: Undefined control sequence\nerror: halted on potentially-recoverable error\n");
        assert_eq!(tikz_error(&out, &src, &w), "line 2: Undefined control sequence (\\drw (0,0) circle (1);)");
        let log =
            format!("! Package tikz Error: Giving up on this path. Did you forget a semicolon?.\n\nl.{} \\end{{tikzpicture}}\n", w.code_line + 2);
        assert_eq!(
            tikz_error(&log, &src, &w),
            "line 3: Package tikz Error: Giving up on this path. Did you forget a semicolon? (\\end{tikzpicture})"
        );
        let with_pre = TikzSource { preamble: "\\usepackage{nosuch}".into(), ..src.clone() };
        let w = with_pre.document();
        let (a, _) = w.preamble_lines.unwrap();
        let out = format!("error: figure.tex:{}: ! LaTeX Error: File `nosuch.sty' not found.", a + 1);
        let e = tikz_error(&out, &with_pre, &w);
        assert!(e.starts_with("preamble line 1: the package `nosuch` isn't available. Packages are downloaded the first time"), "{e}");
        assert!(e.ends_with("(\\usepackage{nosuch})"), "{e}");
    }

    #[test]
    fn reads_the_labels_the_hook_wrote() {
        let text = "N 1 1 1 t 10 lmr/m/n - - \"[lmroman10-regular]:mapping=tex-text;\" at 10.0pt\nS 1 input layer\nQ 1 1 30.0pt 6.8pt 0.1pt {1.0}{0.0}{0.0}{1.0}{-15.0pt}{20.0pt}\n\
N 2 1 1 m 10 lmr/m/n - c1,2 \"[lmroman10-regular]:mapping=tex-text;\" at 10.0pt\nQ 2 1 8.0pt 6.8pt 0.0pt {0.0}{1.0}{-1.0}{0.0}{-4.0pt}{0.0pt}\nA 2 22.0pt 17.0pt\n\
N 3 1 1 t 10 lmr/m/n w - cmr10\nS 3 never put down\nN 4 2 2 t 10 lmr/m/n - - x\nQ 4 2 1pt 1pt 0pt {1}{0}{0}{1}{0pt}{0pt}\nP 2 0pt 0pt 1pt 1pt\nP 1 -35.0pt -29.0pt 35.0pt 30.0pt\n";
        let l = parse_labels(text).unwrap();
        assert_eq!(l.bbox, [-35.0, -29.0, 35.0, 30.0]);
        assert_eq!(l.labels.len(), 2, "{l:?}");
        let a = &l.labels[0];
        assert_eq!((a.source.as_deref(), a.math, a.size, a.font_file.as_deref()), (Some("input layer"), false, 10.0, Some("lmroman10-regular")));
        assert_eq!((a.wd, a.ht, a.dp, a.m), (30.0, 6.8, 0.1, [1.0, 0.0, 0.0, 1.0, -15.0, 20.0]));
        let b = &l.labels[1];
        assert_eq!((b.math, b.cell, b.source.as_deref()), (true, Some((1, 2)), None));
        assert_eq!(b.m, [0.0, 1.0, -1.0, 0.0, 22.0, 17.0], "a named node's final place");
        assert!(parse_labels("N 1 1 1 t 10 lmr/m/n - - x\n").is_none(), "no picture");
        // Loop variables take their values.
        let l = parse_labels("N 1 1 1 m 10 lmr/m/n - - x\nV 1 \\i=3;\\j={b};\\k=\\k ;\nS 1 x_\\i ^\\j \\in\\k \nQ 1 1 1pt 1pt 0pt {1}{0}{0}{1}{0pt}{0pt}\nP 1 0pt 0pt 1pt 1pt\n").unwrap();
        assert_eq!(l.labels[0].source.as_deref(), Some("x_3^b\\in\\k "));
        assert_eq!(foreach_vars("\\foreach \\x/\\y in {1/2} {}\n\\foreach[count=\\n] \\i in {a} \\foreach \\x in {}"), ["x", "y", "n", "i"]);
    }

    struct Fake;
    impl TikzRunner for Fake {
        fn run(&self, src: &TikzSource, cancelled: &dyn Fn() -> bool) -> Result<TikzOutput, TikzFailure> {
            match src.code.as_str() {
                "bad" => Err(TikzFailure::Latex("line 1: no".into())),
                "tool" => Err(TikzFailure::Tool("missing".into())),
                _ if cancelled() => Err(TikzFailure::Cancelled),
                _ => Ok(TikzOutput { pdf: b"%PDF".to_vec(), ..Default::default() }),
            }
        }
    }

    #[test]
    fn remembers_results_and_retries_tool_failures() {
        let c = TikzCompiler::new(Some(Arc::new(Fake)));
        let ok = TikzSource::new("ok");
        assert!(c.cached(&ok).is_none());
        // A cancelled compile isn't remembered.
        assert_eq!(c.compile_with(&ok, &|| true), Err(TikzFailure::Cancelled));
        assert!(c.cached(&ok).is_none());
        assert!(c.compile(&ok).is_ok());
        assert!(c.cached(&ok).is_some_and(|r| r.is_ok()));
        let bad = TikzSource::new("bad");
        assert!(c.compile(&bad).is_err() && matches!(c.cached(&bad), Some(Err(TikzFailure::Latex(_)))));
        let tool = TikzSource::new("tool");
        assert!(c.compile(&tool).is_err());
        assert!(matches!(c.cached(&tool), Some(Err(TikzFailure::Tool(_)))));
        assert!(TikzCompiler::new(None).compile(&ok).is_err());
    }
}
