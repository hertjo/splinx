//! File › Import TikZ (`file.importTikz`): a TikZ figure compiled with LaTeX ([`crate::tikz`])
//! and placed as one group of editable art at its natural size, 1 TikZ pt to 1 pt.
//!
//! The PDF LaTeX makes is read by the PDF importer (not through an SVG): it keeps the page's paths
//! with their fills, strokes, dashes, caps, joins and widths, colours, opacity and blend modes,
//! clipping and shadings (as gradients), so arrow tips, pgfplots' clipped plots and shaded fills
//! come through as LaTeX draws them. File › Place sends `.tikz` and `.tex` files here.
//!
//! **Labels** (`labels: "text"`, the default): the labels the compile reported
//! ([`crate::tikz::Labels`]) take the place of their glyph outlines. A plain label (words, no
//! macros) becomes point type in the font LaTeX set it in (fetched from tectonic's bundle), at its
//! size, on its baseline; any other label LaTeX can typeset alone (maths, `\textbf{…}`) becomes a
//! live equation whose outlines are LaTeX's own glyphs from the figure, so it looks exactly as it
//! did and can be edited later. Labels made by code (pgfplots' tick numbers, `\foreach` variables)
//! and boxes of several lines stay outlines, as does everything with `labels: "outlines"`.
//!
//! **Edit in place.** The group keeps its source ([`splinx_doc::tikz::TikzFigure`]). `replace: id`
//! compiles new code and puts the figure where that one is: in its place in its layer, with its
//! transform, its centre (or top-left corner, `anchor: "topLeft"`) where it was, as one undo step.

use std::collections::HashMap;

use super::*;
use crate::tikz::{Label, Labels, TikzFailure, TikzOutput, TikzSource};
use splinx_doc::equation::{EqAnchor, EqBox, EqVAlign, Equation};
use splinx_doc::tikz::{TikzFigure, TikzLabels};

pub(super) const IMPORT: &str = "file.importTikz";
const INSPECT: &str = "tikz.inspect";

/// TikZ points per PDF point: TeX's point is 1/72.27 in, PDF's (and Splinx's) 1/72 in.
const TEX_PT: f64 = 72.27 / 72.0;

/// The placed group's name, and its text outlines'.
const NAME: &str = "TikZ figure";
const TEXT_NAME: &str = "Text";

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "file.importTikz",
            "Import TikZ…",
            ["File"],
            None,
            "{code | path (a .tikz or .tex file; its folder is searched for \\input and data files) | name+dataBase64, preamble?: extra preamble lines (\\usepackage…, \\newcommand…), libraries?: [extra TikZ library names], labels?: \"text\" (default: plain labels as editable type in LaTeX's font and size, maths and other LaTeX as live equations with LaTeX's own glyphs; generated labels such as tick numbers stay outlines) | \"outlines\" (all text as glyph outlines), replace?: id of a TikZ figure to compile again in place (same layer and stacking order, same transform, its centre or top-left corner kept; the group keeps its id and name), at?: [x, y] (default: the first artboard's centre), anchor?: \"center\" (default) | \"topLeft\" (what `at` places, or what `replace` keeps), rect?: [x, y, width, height] fit inside (aspect kept; wins over at), width?: pt (scaled to this width, aspect kept), scale?: 1 (factor; 1 TikZ pt = 1 pt), name?: \"TikZ figure\"} compile TikZ code with LaTeX (tectonic) and place the figure as one group of editable paths at its natural size: fills, strokes, dashes, line widths, caps and joins, colours, opacity, arrow tips, clipping and shadings come through. `code` may be a whole document (\\documentclass…, used as it is), a tikzpicture, tikzcd or circuitikz environment, or bare TikZ commands (\\draw…;) put in a tikzpicture; otherwise it is wrapped in a standalone document with amsmath, amssymb, common TikZ libraries (arrows.meta, calc, positioning, shapes, decorations, patterns, fit, backgrounds, matrix, intersections, angles, quotes, 3d, perspective…), and pgfplots (compat 1.18), tikz-cd or circuitikz when the code uses them; \\usepackage/\\usetikzlibrary lines before the picture go to the preamble. The group keeps its source: double-click it or Object › Edit TikZ… to edit, or send `replace`; tikz.inspect reads it. Compiled figures are cached by their source; packages are downloaded the first time a figure uses them. A LaTeX error names the line of `code` (or `preamble line N`) → {ids: [group], id, name, width, height, bounds: [x, y, width, height] (the figure's box: TikZ's bounding box, placed), paths (how many), labels: {text, equations, outlines}, warnings}. One undo step; selects the figure",
            has_doc,
            import
        ),
        cmd!(
            query "tikz.inspect",
            "Inspect TikZ Figure",
            [],
            None,
            "{id?} a TikZ figure (the selected one by default) → {id, code, preamble, libraries, labels, dir, size: [w, h] (TeX pt), center: [x, y], topLeft: [x, y], scale, rotation (degrees)}",
            has_doc,
            inspect
        ),
        cmd!(
            query "tikz.examples",
            "TikZ Examples",
            [],
            None,
            "{} the starting points File › Import TikZ… › Examples offers (clean figures in Splinx's colours: a Transformer encoder–decoder, axes with a function plot, a pgfplots plot with a legend, a tikz-cd diagram, a flowchart, a neural network, a 3D cube, an RC circuit) → [{id, label, code}]; pass a code to file.importTikz",
            always,
            examples
        ),
    ]
}

/// The figure `p` asks for: its code (given, or read from a file), preamble, libraries, labels
/// and the folder of its file.
pub(crate) fn tikz_source(p: &Value, cmd: &str) -> Result<TikzSource> {
    let (code, dir) = match str_param(p, "code") {
        Some(c) => (c.to_string(), str_param(p, "dir").map(std::path::PathBuf::from)),
        None => {
            let src = fileio::source(p, cmd).map_err(|_| bad(cmd, "give code, path, or name and dataBase64"))?;
            let code = String::from_utf8(src.bytes.to_vec()).map_err(|_| bad(cmd, format!("`{}` isn't UTF-8 text", fileio::file_name(src.name))))?;
            let dir =
                str_param(p, "path").and_then(|f| std::path::Path::new(f).parent().map(|d| d.to_path_buf())).filter(|d| !d.as_os_str().is_empty());
            (code, dir)
        }
    };
    if code.trim().is_empty() {
        return Err(bad(cmd, "the TikZ code is empty"));
    }
    if code.len() > crate::tikz::MAX_CODE {
        return Err(bad(cmd, format!("the TikZ code is longer than {} bytes", crate::tikz::MAX_CODE)));
    }
    let preamble = str_param(p, "preamble").unwrap_or_default().to_string();
    let libraries = match p.get("libraries") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) => {
            a.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(cmd, "libraries must be names"))).collect::<Result<_>>()?
        }
        Some(Value::String(s)) => s.split(',').map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        Some(_) => return Err(bad(cmd, "libraries must be a list of TikZ library names")),
    };
    let labels = labels_param(p, cmd)? == TikzLabels::Text;
    let dir_stamp = dir.as_deref().map(crate::tikz::dir_stamp).unwrap_or(0);
    Ok(TikzSource { code, preamble, libraries, labels, dir, dir_stamp })
}

fn labels_param(p: &Value, cmd: &str) -> Result<TikzLabels> {
    match p.get("labels") {
        None | Some(Value::Null) => Ok(TikzLabels::Text),
        Some(v) => v.as_str().and_then(TikzLabels::parse).ok_or_else(|| bad(cmd, "labels must be \"text\" or \"outlines\"")),
    }
}

/// Is `p` a File › Place of a TikZ file (`.tikz`, `.tex`)?
pub(super) fn is_tikz_file(p: &Value) -> bool {
    let name = str_param(p, "path").or_else(|| str_param(p, "name")).unwrap_or_default();
    fileio::TIKZ_EXTS.contains(&fileio::extension(name).as_str())
}

/// The compiled figure: remembered, else compiled now where blocking is allowed (headless
/// sessions; the app compiles in the background first, [`Session::tikz_needs`]).
fn compiled(s: &Session, src: &TikzSource) -> Result<std::sync::Arc<TikzOutput>> {
    let r = match s.tikz.cached(src) {
        Some(Ok(out)) => Ok(out),
        Some(Err(TikzFailure::Latex(m))) => Err(TikzFailure::Latex(m)),
        _ if s.tex_blocking => s.tikz.compile(src),
        Some(Err(f)) => Err(f),
        None => return Err(bad(IMPORT, "the TikZ figure is still being compiled: try again in a moment")),
    };
    r.map_err(|e| match e {
        TikzFailure::Latex(m) => EngineError::Other(format!("LaTeX can't compile the TikZ figure: {m}")),
        TikzFailure::Tool(m) => EngineError::Other(m),
        TikzFailure::Cancelled => EngineError::Other("compiling the TikZ figure was cancelled".into()),
    })
}

/// How far apart (PDF points) glyphs of one label may be along a line, its words included (a word
/// space at 10 pt leaves about 3.9 pt between the glyphs; the lines of a legend are 5 pt apart).
const LABEL_GAP: f64 = 4.2;

/// How far apart (PDF points) glyphs of one label may be across its lines (a superscript sits
/// above the x-height).
const LINE_GAP: f64 = 2.0;

/// Do two glyph boxes belong to one label: next to each other along a line, either way (rotated
/// type runs up)?
fn near(a: Rect, b: Rect) -> bool {
    let h = (a.x0 - b.x1).max(b.x0 - a.x1);
    let v = (a.y0 - b.y1).max(b.y0 - a.y1);
    h.max(v) <= LABEL_GAP && h.min(v) <= LINE_GAP
}

/// Is `n` glyph outlines (the PDF importer's `<Text Outlines>`: glyphs drawn in a row with the same
/// paint)?
fn is_text(n: &Node) -> bool {
    matches!(n.kind, NodeKind::Path { clipping: false, .. }) && n.name.as_deref() == Some("<Text Outlines>")
}

/// The art with its glyph outlines regrouped into one path per label, named [`TEXT_NAME`]:
/// neighbouring outline paths painted alike are joined, then split into the glyphs that lie close
/// together ([`near`]); groups are searched through. Other art is kept as it is.
fn regroup(nodes: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::with_capacity(nodes.len());
    let mut run: Option<Node> = None;
    for mut n in nodes {
        if let Some(children) = n.children_mut() {
            let kids = regroup(std::mem::take(children).into_iter().map(Arc::unwrap_or_clone).collect());
            *children = kids.into_iter().map(Arc::new).collect();
        }
        if is_text(&n) {
            if let Some(r) = &mut run
                && r.appearance == n.appearance
                && r.opacity == n.opacity
                && r.blend == n.blend
                && let (NodeKind::Path { path: a, rule: ra, .. }, NodeKind::Path { path: b, rule: rb, .. }) = (&mut r.kind, &n.kind)
                && ra == rb
            {
                a.subpaths.extend(b.subpaths.iter().cloned());
                continue;
            }
            out.extend(run.take().map(split_label).into_iter().flatten());
            run = Some(n);
            continue;
        }
        out.extend(run.take().map(split_label).into_iter().flatten());
        out.push(n);
    }
    out.extend(run.take().map(split_label).into_iter().flatten());
    out
}

/// The bounding box of a subpath's points (handles included).
fn sub_box(sp: &splinx_geom::SubPath) -> Option<Rect> {
    let pts = sp.anchors.iter().flat_map(|a| [a.p, a.h_in, a.h_out]);
    pts.fold(None, |acc: Option<Rect>, p| Some(acc.map_or(Rect::from_points(p, p), |r| r.union_pt(p))))
}

/// Glyph outlines split into one path per label (see [`regroup`]).
fn split_label(mut n: Node) -> Vec<Node> {
    n.name = Some(TEXT_NAME.into());
    let NodeKind::Path { path, .. } = &n.kind else { return vec![n] };
    let boxes: Vec<Option<Rect>> = path.subpaths.iter().map(sub_box).collect();
    let count = boxes.len();
    if count < 2 {
        return vec![n];
    }
    // Union–find over the glyphs' contours, joining those [`near`] each other.
    let mut parent: Vec<usize> = (0..count).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for i in 0..count {
        for j in i + 1..count {
            if let (Some(a), Some(b)) = (boxes[i], boxes[j])
                && near(a, b)
            {
                let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
                parent[ri] = rj;
            }
        }
    }
    let mut clusters: Vec<(usize, Vec<usize>)> = vec![];
    for i in 0..count {
        let r = root(&mut parent, i);
        match clusters.iter_mut().find(|(k, _)| *k == r) {
            Some((_, v)) => v.push(i),
            None => clusters.push((r, vec![i])),
        }
    }
    if clusters.len() < 2 {
        return vec![n];
    }
    clusters
        .into_iter()
        .map(|(_, members)| {
            let mut part = n.clone();
            if let NodeKind::Path { path: p, .. } = &mut part.kind {
                p.subpaths = members.iter().map(|&i| path.subpaths[i].clone()).collect();
            }
            part
        })
        .collect()
}

// ---------- labels as type and live equations ----------

/// What became of a figure's labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LabelCounts {
    pub text: usize,
    pub equations: usize,
    pub outlines: usize,
}

/// How far (TeX pt) a glyph's centre may lie outside its label's box and still be its.
const BOX_SLACK: f64 = 0.8;

/// A label's text as plain type: words and punctuation, TeX's ligatures and escapes resolved.
/// `None` when it holds macros, maths or groups.
pub fn plain_text(src: &str) -> Option<String> {
    const ESCAPES: [&str; 7] = ["\\%", "\\&", "\\_", "\\#", "\\$", "\\,", "\\ "];
    let probe = ESCAPES.iter().fold(src.to_string(), |s, e| s.replace(e, ""));
    if probe.chars().any(|c| matches!(c, '\\' | '$' | '{' | '}' | '^' | '_' | '&' | '#' | '%')) {
        return None;
    }
    let mut s = src.trim().to_string();
    for (from, to) in [
        ("\\%", "%"),
        ("\\&", "&"),
        ("\\_", "_"),
        ("\\#", "#"),
        ("\\$", "$"),
        ("---", "\u{2014}"),
        ("--", "\u{2013}"),
        ("``", "\u{201c}"),
        ("''", "\u{201d}"),
        ("\\ ", " "),
    ] {
        s = s.replace(from, to);
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ").replace('~', "\u{a0}").replace("\\,", "\u{2009}");
    (!s.is_empty()).then_some(s)
}

/// Can a label's source be typeset alone as a live equation (no TikZ or pgf internals, no line
/// breaks)?
fn equation_safe(src: &str) -> bool {
    let s = src.trim();
    !s.is_empty()
        && s.len() <= splinx_doc::equation::MAX_LATEX
        && !s.contains('@')
        && !s.contains('#')
        && !s.contains("\\\\")
        && !s.contains("\\par")
        && ["\\pgf", "\\tikz", "\\csname", "\\tick", "\\node", "\\draw", "\\foreach", "\\the", "\\arrow", "\\pgfplots"].iter().all(|m| !s.contains(m))
        && s.matches('{').count() == s.matches('}').count()
}

/// The font switches that set type in a label's family, series and shape (none for the default
/// Latin Modern roman).
fn font_switches(l: &Label) -> String {
    let mut s = String::new();
    match l.family.as_str() {
        "" | "lmr" | "cmr" => {}
        "lmss" | "cmss" => s.push_str("\\sffamily"),
        "lmtt" | "cmtt" => s.push_str("\\ttfamily"),
        f if f.chars().all(|c| c.is_ascii_alphanumeric()) => s.push_str(&format!("\\fontfamily{{{f}}}\\selectfont")),
        _ => {}
    }
    if matches!(l.series.as_str(), "b" | "bx" | "sb" | "eb") {
        s.push_str("\\bfseries");
    }
    match l.shape.as_str() {
        "it" => s.push_str("\\itshape"),
        "sl" => s.push_str("\\slshape"),
        "sc" => s.push_str("\\scshape"),
        _ => {}
    }
    if !s.is_empty() {
        s.push(' ');
    }
    s
}

/// The cells of the figure's one tikz-cd diagram: (row, column), 1-based → the cell's LaTeX, its
/// arrows and options taken out.
pub fn tikzcd_cells(code: &str) -> HashMap<(u32, u32), String> {
    let mut out = HashMap::new();
    if code.matches("\\begin{tikzcd}").count() != 1 || code.contains("matrix of") {
        return out;
    }
    let Some(start) = code.find("\\begin{tikzcd}").map(|i| i + "\\begin{tikzcd}".len()) else { return out };
    let Some(end) = code[start..].find("\\end{tikzcd}").map(|i| start + i) else { return out };
    let mut body = &code[start..end];
    // The diagram's options.
    if body.trim_start().starts_with('[') {
        let t = body.trim_start();
        if let Some(close) = balanced(t, '[', ']') {
            body = &t[close + 1..];
        }
    }
    let mut row = 1u32;
    let mut col = 1u32;
    let mut cell = String::new();
    let mut depth = 0i32;
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    let flush = |row: u32, col: u32, cell: &mut String, out: &mut HashMap<(u32, u32), String>| {
        let c = strip_arrows(cell);
        if !c.is_empty() {
            out.insert((row, col), c);
        }
        cell.clear();
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '%' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            _ => {}
        }
        if depth == 0 && c == '&' {
            flush(row, col, &mut cell, &mut out);
            col += 1;
        } else if depth == 0 && c == '\\' && chars.get(i + 1) == Some(&'\\') {
            flush(row, col, &mut cell, &mut out);
            row += 1;
            col = 1;
            i += 2;
            // `\\[2em]`: extra row space.
            let rest: String = chars[i..].iter().collect();
            let t = rest.trim_start();
            if t.starts_with('[')
                && let Some(close) = balanced(t, '[', ']')
            {
                i += rest.len() - t.len() + close + 1;
            }
            continue;
        } else {
            cell.push(c);
        }
        i += 1;
    }
    flush(row, col, &mut cell, &mut out);
    out
}

/// The index of the bracket closing the one `s` starts with.
fn balanced(s: &str, open: char, close: char) -> Option<usize> {
    let mut d = 0;
    for (i, c) in s.char_indices() {
        if c == open {
            d += 1;
        } else if c == close {
            d -= 1;
            if d == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// A tikz-cd cell without its arrows (`\arrow[…]`, `\ar[…]{…}{…}`, `\rar…`) and `|[…]|` options.
fn strip_arrows(cell: &str) -> String {
    let mut s = cell.trim().to_string();
    if s.starts_with('|')
        && let Some(end) = s[1..].find('|')
    {
        s = s[end + 2..].to_string();
    }
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name: String = after.chars().take_while(char::is_ascii_alphabetic).collect();
        if matches!(name.as_str(), "arrow" | "ar" | "rar" | "lar" | "dar" | "uar" | "drar" | "dlar" | "urar" | "ular") {
            let mut tail = &after[name.len()..];
            loop {
                let t = tail.trim_start();
                let (o, c) = match t.chars().next() {
                    Some('[') => ('[', ']'),
                    Some('{') => ('{', '}'),
                    _ => break,
                };
                match balanced(t, o, c) {
                    Some(end) => tail = &t[end + 1..],
                    None => {
                        tail = "";
                        break;
                    }
                }
            }
            rest = tail;
        } else {
            out.push('\\');
            out.push_str(&name);
            rest = &after[name.len()..];
            if name.is_empty()
                && let Some(ch) = rest.chars().next()
            {
                out.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// A label taking the place of its glyphs: type or a live equation.
enum Replacement {
    Type { text: String, family: String, style: String },
    Equation { latex: String },
}

/// The labels' glyphs taken out of `nodes` and put back as type or live equations (see the module
/// docs), in the figure's page space (PDF points). `page` is the figure's page; `alloc` makes ids.
fn convert_labels(nodes: &mut Vec<Node>, data: &Labels, page: Rect, src: &TikzSource, alloc: &mut dyn FnMut() -> NodeId) -> LabelCounts {
    let k = 1.0 / TEX_PT;
    let [minx, miny, maxx, maxy] = data.bbox;
    let mut counts = LabelCounts::default();
    // The page must be the picture's box, or the positions mean nothing.
    if ((maxy - miny) * k - page.height()).abs() > 1.0 || ((maxx - minx) * k - page.width()).abs() > 1.0 {
        return counts;
    }
    let cells = tikzcd_cells(&src.code);
    let head = format!(
        "\\documentclass[border=0pt]{{standalone}}\n\\usepackage{{amsmath,amssymb,graphicx}}\n\\usepackage{{xcolor}}\n{}\\begin{{document}}\n",
        src.equation_lines()
    );
    // Each label's frame (TeX pt, y down, the origin at its baseline's left end) into page space.
    let frames: Vec<Option<Affine>> = data
        .labels
        .iter()
        .map(|l| {
            let [a, b, c, d, e, f] = l.m;
            let m = Affine::new([k * a, -k * b, -k * c, k * d, page.x0 + (e - minx) * k, page.y0 + (maxy - f) * k]);
            let det = m.determinant();
            (det.is_finite() && det.abs() > 1e-9 && l.wd > 0.0).then_some(m)
        })
        .collect();
    let inverses: Vec<Option<Affine>> = frames.iter().map(|m| m.map(|m| m.inverse())).collect();
    let owner = |p: Point| -> Option<usize> {
        data.labels.iter().enumerate().position(|(i, l)| {
            inverses[i].is_some_and(|inv| {
                let q = inv * p;
                q.x >= -BOX_SLACK && q.x <= l.wd + BOX_SLACK && q.y >= -l.ht - BOX_SLACK && q.y <= l.dp + BOX_SLACK
            })
        })
    };
    // Which label each glyph contour belongs to, and each label's paints.
    let mut paints: Vec<Vec<Node>> = vec![vec![]; data.labels.len()];
    fn visit(n: &Node, f: &mut dyn FnMut(&Node)) {
        f(n);
        for c in n.children().into_iter().flatten() {
            visit(c, f);
        }
    }
    for n in nodes.iter() {
        visit(n, &mut |n| {
            if is_text(n)
                && let NodeKind::Path { path, .. } = &n.kind
            {
                let mut seen: Vec<usize> = vec![];
                for sp in &path.subpaths {
                    if let Some(i) = sub_box(sp).and_then(|b| owner(b.center()))
                        && !seen.contains(&i)
                    {
                        seen.push(i);
                        paints[i].push(n.clone());
                    }
                }
            }
        });
    }
    // What each label becomes.
    let plan: Vec<Option<Replacement>> = data
        .labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let first = paints[i].first()?;
            let same = paints[i].iter().all(|n| n.appearance == first.appearance && n.opacity == first.opacity && n.blend == first.blend);
            if !same || l.block || frames[i].is_none() {
                return None;
            }
            let source = match (&l.source, l.cell) {
                (Some(s), _) => s.trim().to_string(),
                (None, Some(rc)) => cells.get(&rc)?.clone(),
                (None, None) => return None,
            };
            if !l.math
                && let Some(text) = plain_text(&source)
                && let Some(path) = l.font_file.as_ref().and_then(|f| data.fonts.get(f))
                && let Some((family, style)) = crate::tikz::register_font(path)
            {
                return Some(Replacement::Type { text, family, style });
            }
            if !equation_safe(&source) {
                return None;
            }
            let latex = if l.math { format!("${source}$") } else { format!("{}{source}", font_switches(l)) };
            Some(Replacement::Equation { latex })
        })
        .collect();
    // Take the glyphs of the labels that change out of the art.
    let mut glyphs: Vec<Vec<splinx_geom::SubPath>> = vec![vec![]; data.labels.len()];
    fn take(nodes: &mut Vec<Node>, f: &mut dyn FnMut(&splinx_geom::SubPath) -> Option<usize>, glyphs: &mut Vec<Vec<splinx_geom::SubPath>>) {
        nodes.retain_mut(|n| {
            if let Some(children) = n.children_mut() {
                let mut kids: Vec<Node> = std::mem::take(children).into_iter().map(Arc::unwrap_or_clone).collect();
                take(&mut kids, f, glyphs);
                *children = kids.into_iter().map(Arc::new).collect();
                return true;
            }
            if !is_text(n) {
                return true;
            }
            let NodeKind::Path { path, .. } = &mut n.kind else { return true };
            path.subpaths.retain(|sp| match f(sp) {
                Some(i) => {
                    glyphs[i].push(sp.clone());
                    false
                }
                None => true,
            });
            !path.subpaths.is_empty()
        });
    }
    let mut which = |sp: &splinx_geom::SubPath| sub_box(sp).and_then(|b| owner(b.center())).filter(|&i| plan[i].is_some());
    take(nodes, &mut which, &mut glyphs);
    for (i, r) in plan.into_iter().enumerate() {
        let l = &data.labels[i];
        let (Some(r), Some(frame), Some(look)) = (r, frames[i], paints[i].first()) else {
            if !paints[i].is_empty() {
                counts.outlines += 1;
            }
            continue;
        };
        let paint = look.appearance.fill_paint();
        let mut node = match r {
            Replacement::Type { text, family, style } => {
                let cs = splinx_doc::CharStyle { font_family: family, font_style: style, size: l.size, fill: paint, ..Default::default() };
                let mut t = splinx_doc::TextObject::point(Point::ZERO, &text, cs);
                t.cached_bounds = Some(splinx_text::layout(splinx_text::FontDb::global(), &t).bounds);
                t.transform(frame);
                counts.text += 1;
                Node::new(alloc(), NodeKind::Text(Box::new(t)))
            }
            Replacement::Equation { latex } => {
                let size = l.size.clamp(splinx_doc::equation::MIN_SIZE, splinx_doc::equation::MAX_SIZE);
                let ts = splinx_doc::equation::TYPESET_SIZE / size;
                let eq = Equation {
                    latex,
                    size,
                    anchor: EqAnchor::Left,
                    valign: EqVAlign::Baseline,
                    preamble: head.clone(),
                    bx: EqBox { width: l.wd * ts, height: (l.ht + l.dp) * ts, baseline: l.ht * ts },
                    xf: frame,
                    colours: vec![],
                    subpaths: 0,
                };
                let mut n =
                    Node::path(alloc(), splinx_geom::PathData::new(std::mem::take(&mut glyphs[i])), Appearance::basic(paint, Paint::None, 0.0));
                if let NodeKind::Path { rule, .. } = &mut n.kind
                    && let NodeKind::Path { rule: r, .. } = &look.kind
                {
                    *rule = *r;
                }
                n.equation = Some(Box::new(eq));
                counts.equations += 1;
                n
            }
        };
        node.opacity = look.opacity;
        node.blend = look.blend;
        nodes.push(node);
    }
    counts
}

/// [`figure_art`]: the source document, the nodes, the figure's box, the notes and the label counts.
pub type FigureArt = (Document, Vec<Node>, Rect, Vec<String>, LabelCounts);

/// A compiled figure as art: its nodes (glyph outlines regrouped per label, named [`TEXT_NAME`];
/// with `labels`, plain labels as type and others as live equations), its box (a standalone page:
/// TikZ's bounding box; another page: the art's bounds), in PDF points, the import notes and what
/// became of the labels.
pub fn figure_art(out: &TikzOutput, src: &TikzSource) -> Result<FigureArt> {
    let whole_page = src.is_standalone();
    let crop = if whole_page { CropTo::Crop } else { CropTo::Bounding };
    let (mut doc, warnings) = fileio::page_document(&out.pdf, 0, &fileio::LoadOptions { crop, ..Default::default() })?;
    doc.drop_edit_modes();
    let layers = std::mem::take(&mut doc.layers);
    let mut nodes = art_of(layers.iter().filter(|l| placeable(l)).flat_map(|l| l.children().into_iter().flatten()));
    let page = doc.artboards.first().map(|a| a.rect);
    let mut counts = LabelCounts::default();
    if src.labels
        && whole_page
        && let (Some(data), Some(page)) = (&out.labels, page)
    {
        let mut alloc = || doc.alloc_id();
        counts = convert_labels(&mut nodes, data, page, src, &mut alloc);
    }
    let nodes = regroup(nodes);
    let art = nodes.iter().fold(None, |acc, n| splinx_geom::union_opt(acc, n.visual_bounds()));
    let natural = if whole_page { page.or(art) } else { art.or(page) };
    let natural = natural.filter(|r| r.width() > 0.0 || r.height() > 0.0).ok_or_else(|| bad(IMPORT, "the TikZ figure draws nothing"))?;
    let mut notes = warnings;
    notes.extend(out.notes.iter().cloned());
    Ok((doc, nodes, natural, notes, counts))
}

/// A compiled figure rendered as a PNG at most `px` pixels on its longer side (the Import TikZ
/// dialog's preview), as the PDF draws it.
pub fn preview_png(pdf: &[u8], px: f64) -> Result<Vec<u8>> {
    let out = TikzOutput { pdf: pdf.to_vec(), ..Default::default() };
    let (src, nodes, natural, _, _) = figure_art(&out, &TikzSource::default())?;
    let l = Loaded {
        name: NAME.into(),
        format: &FORMAT,
        art: Art::Vector { src: Box::new(src), nodes, clip: None },
        natural,
        warnings: vec![],
        link: None,
        board: None,
    };
    let mut d = Document::new(natural.width().max(1.0), natural.height().max(1.0));
    let layer = d.layers.first().map(|l| l.id);
    let node = build(&mut d, l, None);
    d.insert(layer, 0, node)?;
    let k = px.clamp(1.0, 2048.0) / natural.width().max(natural.height()).max(1e-9);
    splinx_render::Renderer::new().render_region(&d, natural, k, true).to_png().map_err(EngineError::Other)
}

const FORMAT: fileio::Format = fileio::Format {
    id: "tikz",
    label: "TikZ",
    extensions: fileio::TIKZ_EXTS,
    mime: "text/x-tex",
    read: true,
    write: false,
    raster: false,
    options: &[],
};

/// Positive finite number param.
fn positive(p: &Value, key: &str) -> Result<Option<f64>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite() && *x > 0.0 && *x < 1e6)
            .map(Some)
            .ok_or_else(|| bad(IMPORT, format!("{key} must be a positive number"))),
    }
}

/// The TikZ figure `id` names (it must be one).
fn figure_of(d: &Document, id: NodeId, cmd: &str) -> Result<TikzFigure> {
    match d.node(id) {
        Some(n) => n.tikz.as_deref().cloned().ok_or_else(|| bad(cmd, format!("{id} isn't a TikZ figure"))),
        None => Err(EngineError::NoNode(id)),
    }
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    let src = tikz_source(p, IMPORT)?;
    let at = point_param(p, "at");
    let rect = rect_param(p, IMPORT)?;
    let width = positive(p, "width")?;
    let scale = positive(p, "scale")?;
    let top_left = match str_param(p, "anchor") {
        None | Some("center") => false,
        Some("topLeft") => true,
        Some(a) => return Err(bad(IMPORT, format!("anchor must be center or topLeft, not `{a}`"))),
    };
    let corners = [at, rect.map(|r| r.origin()), rect.map(|r| Point::new(r.x1, r.y1))];
    if corners.iter().flatten().any(|c| !(c.x.abs() <= MAX_COORD && c.y.abs() <= MAX_COORD)) {
        return Err(bad(IMPORT, "at/rect lie outside the canvas"));
    }
    let replace = match p.get("replace") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let id = v.as_u64().map(NodeId).ok_or_else(|| bad(IMPORT, "replace must be the id of a TikZ figure"))?;
            Some((id, figure_of(&s.doc()?.doc, id, IMPORT)?))
        }
    };
    s.doc()?;
    crate::tikz::register_cached_fonts();
    let out = compiled(s, &src)?;
    let (doc, nodes, natural, mut warnings, counts) = figure_art(&out, &src)?;
    // Text as outlines is what an import of a figure means: not worth a note.
    warnings.retain(|w| !w.contains("converted to outlines"));
    let paths = nodes.iter().map(count_paths).sum::<usize>();
    let name = str_param(p, "name").map(str::to_string).or_else(|| str_param(p, "path").filter(|_| p.get("code").is_none()).map(fileio::file_stem));
    // The figure's own space (TeX pt from its top-left corner) and its natural size there.
    let size = (natural.width() * TEX_PT, natural.height() * TEX_PT);
    let page_from_fig = Affine::translate(natural.origin().to_vec2()) * Affine::scale(1.0 / TEX_PT);
    let st = s.doc()?;
    // Where the figure goes: figure space → document.
    let xf = match &replace {
        Some((_, old)) => {
            let k_old = old.linear().determinant().abs().sqrt();
            let mut lin = old.linear();
            if let Some(w) = width {
                lin = Affine::scale(w / (size.0 * k_old).max(1e-9)) * lin;
            } else if let Some(k) = scale {
                lin = Affine::scale(k / k_old.max(1e-9)) * lin;
            }
            let (pin, local) = if top_left {
                (at.unwrap_or_else(|| old.top_left()), Point::ZERO)
            } else {
                (at.unwrap_or_else(|| old.center()), Point::new(size.0 / 2.0, size.1 / 2.0))
            };
            Affine::translate(pin - lin * local) * lin
        }
        None => {
            let base = scale.unwrap_or(1.0);
            let mut sz = splinx_geom::Size::new(size.0 * base, size.1 * base);
            if let Some(w) = width {
                sz = sz * (w / sz.width.max(1e-9));
            }
            let placed = match rect {
                Some(r) => {
                    let k = (r.width() / sz.width.max(1e-9)).min(r.height() / sz.height.max(1e-9));
                    Rect::from_center_size(r.center(), sz * k)
                }
                None => {
                    let c = at.or_else(|| st.doc.artboards.first().map(|a| a.rect.center())).unwrap_or_default();
                    if top_left { Rect::from_origin_size(c, sz) } else { Rect::from_center_size(c, sz) }
                }
            };
            Affine::translate(placed.origin().to_vec2()) * Affine::scale(placed.width() / size.0.max(1e-9))
        }
    };
    let m = xf * page_from_fig.inverse();
    let meta = TikzFigure {
        code: src.code.clone(),
        preamble: src.preamble.clone(),
        libraries: src.libraries.clone(),
        dir: src.dir.as_ref().map(|d| d.to_string_lossy().into_owned()),
        labels: if src.labels { TikzLabels::Text } else { TikzLabels::Outlines },
        size,
        xf,
    };
    let parent = st.insertion_parent();
    let loaded = Loaded {
        name: name.clone().unwrap_or_else(|| NAME.into()),
        format: &FORMAT,
        art: Art::Vector { src: Box::new(doc), nodes, clip: None },
        natural,
        warnings: vec![],
        link: None,
        board: None,
    };
    let label = if replace.is_some() { "Edit TikZ" } else { "Import TikZ" };
    let (id, final_name) = s.edit(label, |d, sel| {
        let mut node = transformed(build(d, loaded, None), m);
        node.tikz = Some(Box::new(meta));
        let id = match &replace {
            Some((id, _)) => {
                let old = d.node_mut(*id).ok_or(EngineError::NoNode(*id))?;
                // The group keeps what the user gave it: its id, name, visibility, lock and look.
                node.id = *id;
                if name.is_none() {
                    node.name = old.name.clone();
                }
                node.visible = old.visible;
                node.locked = old.locked;
                node.opacity = old.opacity;
                node.blend = old.blend;
                *old = node;
                *id
            }
            None => d.insert(parent, usize::MAX, node)?,
        };
        sel.set([id]);
        let final_name = d.node(id).and_then(|n| n.name.clone()).unwrap_or_default();
        Ok((id, final_name))
    })?;
    let bounds = s.doc()?.doc.node(id).and_then(|n| n.tikz.as_ref().map(|t| t.xf.transform_rect_bbox(Rect::new(0.0, 0.0, t.size.0, t.size.1))));
    let b = bounds.unwrap_or_default();
    Ok(json!({
        "ids": [id.0], "id": id.0, "name": final_name, "width": b.width(), "height": b.height(),
        "bounds": [b.x0, b.y0, b.width(), b.height()], "paths": paths,
        "labels": {"text": counts.text, "equations": counts.equations, "outlines": counts.outlines},
        "warnings": warnings,
    }))
}

fn inspect(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let id = match id_param(p, "id") {
        Some(id) => id,
        None => {
            let figs: Vec<NodeId> = st.selection.objects.iter().copied().filter(|id| st.doc.node(*id).is_some_and(|n| n.tikz.is_some())).collect();
            match figs[..] {
                [one] => one,
                [] => return Err(bad(INSPECT, "select a TikZ figure")),
                _ => return Err(bad(INSPECT, "select one TikZ figure")),
            }
        }
    };
    let t = figure_of(&st.doc, id, INSPECT)?;
    let [a, b, ..] = t.xf.as_coeffs();
    let (c, tl) = (t.center(), t.top_left());
    Ok(json!({
        "id": id.0, "code": t.code, "preamble": t.preamble, "libraries": t.libraries, "labels": t.labels.id(), "dir": t.dir,
        "size": [t.size.0, t.size.1], "center": [c.x, c.y], "topLeft": [tl.x, tl.y],
        "scale": t.linear().determinant().abs().sqrt(), "rotation": b.atan2(a).to_degrees(),
    }))
}

/// A TikZ file as placeable art at its natural size (the place cursor's thumbnail, File › Place
/// info): compiled, or remembered from the background compile in the app.
pub(super) fn loaded(s: &Session, p: &Value, cmd: &str) -> Result<Loaded> {
    let src = tikz_source(p, cmd)?;
    let out = compiled(s, &src)?;
    let (doc, nodes, natural, warnings, _) = figure_art(&out, &src)?;
    let natural_pt = Rect::from_origin_size(natural.origin(), (natural.width() * TEX_PT, natural.height() * TEX_PT));
    let name = str_param(p, "path").or_else(|| str_param(p, "name")).map(fileio::file_name).unwrap_or_else(|| NAME.into());
    // Placed at 100%, 1 TikZ pt to 1 pt: the art scaled into its natural box in points.
    let k = TEX_PT;
    let nodes = nodes
        .into_iter()
        .map(|n| transformed(n, Affine::translate(natural.origin().to_vec2()) * Affine::scale(k) * Affine::translate(-natural.origin().to_vec2())))
        .collect();
    Ok(Loaded {
        name,
        format: &FORMAT,
        art: Art::Vector { src: Box::new(doc), nodes, clip: None },
        natural: natural_pt,
        warnings,
        link: None,
        board: None,
    })
}

fn examples(_: &mut Session, _: &Value) -> Result<Value> {
    Ok(Value::Array(crate::tikz_examples::EXAMPLES.iter().map(|e| json!({"id": e.id, "label": e.label, "code": e.code})).collect()))
}

fn count_paths(n: &Node) -> usize {
    match &n.kind {
        NodeKind::Path { clipping: true, .. } => 0,
        NodeKind::Path { .. } | NodeKind::Text(_) => 1,
        _ => n.children().into_iter().flatten().map(|c| count_paths(c)).sum(),
    }
}

impl Session {
    /// The TikZ figures a command would wait for: those it would compile that aren't known yet.
    /// The desktop app compiles these in the background before it runs the command, so the
    /// command finds them ready (`tex_blocking` off). Empty for other commands, and when the
    /// params are wrong (the command then reports the error itself).
    pub fn tikz_needs(&self, command: &str, p: &Value) -> Vec<TikzSource> {
        let wanted = match command {
            IMPORT => true,
            "file.place" => is_tikz_file(p),
            _ => false,
        };
        if !wanted {
            return vec![];
        }
        match tikz_source(p, command) {
            Ok(src) if self.tikz.cached(&src).is_none() => vec![src],
            _ => vec![],
        }
    }
}
