//! File › Import TikZ (`file.importTikz`): a TikZ figure compiled with LaTeX ([`crate::tikz`])
//! and placed as one group of editable art at its natural size, 1 TikZ pt to 1 pt.
//!
//! The PDF LaTeX makes is read by the PDF importer (not through an SVG): it keeps the page's paths
//! with their fills, strokes, dashes, caps, joins and widths, colours, opacity and blend modes,
//! clipping, shadings (as gradients) and glyph outlines (`Text`, one path per run of type), so
//! arrow tips, pgfplots' clipped plots and shaded fills come through as LaTeX draws them. File ›
//! Place sends `.tikz` and `.tex` files here.

use super::*;
use crate::tikz::{TikzFailure, TikzSource};

pub(super) const IMPORT: &str = "file.importTikz";

/// TikZ points per PDF point: TeX's point is 1/72.27 in, PDF's (and Splinx's) 1/72 in.
const TEX_PT: f64 = 72.27 / 72.0;

/// The placed group's name, and its text outlines'.
const NAME: &str = "TikZ figure";
const TEXT_NAME: &str = "Text";

pub(super) fn spec() -> CommandSpec {
    cmd!(
        "file.importTikz",
        "Import TikZ…",
        ["File"],
        None,
        "{code | path (a .tikz or .tex file) | name+dataBase64, preamble?: extra preamble lines (\\usepackage…, \\newcommand…), libraries?: [extra TikZ library names], at?: [x, y] (default: the first artboard's centre), anchor?: \"center\" (default) | \"topLeft\" (what `at` places), rect?: [x, y, width, height] fit inside (aspect kept; wins over at), width?: pt (scaled to this width, aspect kept), scale?: 1, name?: \"TikZ figure\"} compile TikZ code with LaTeX (tectonic) and place the figure as one group of editable paths at its natural size (1 TikZ pt = 1 pt): fills, strokes, dashes, line widths, caps and joins, colours, opacity, arrow tips, clipping and shadings come through, text as glyph outlines (paths named Text). `code` may be a whole document (\\documentclass…, used as it is), a tikzpicture or tikzcd environment, or bare TikZ commands (\\draw…;) put in a tikzpicture; otherwise it is wrapped in a standalone document with amsmath, amssymb, common TikZ libraries (arrows.meta, calc, positioning, shapes, decorations, patterns, fit, backgrounds, matrix, intersections, angles, quotes…), and pgfplots (compat 1.18) or tikz-cd when the code uses them; \\usepackage/\\usetikzlibrary lines before the picture go to the preamble. Compiled figures are cached by their source. A LaTeX error names the line of `code` (or `preamble line N`) → {ids: [group], id, name, width, height, bounds: [x, y, width, height] (the figure's box: TikZ's bounding box, placed), paths (how many), warnings}. One undo step; selects the figure",
        has_doc,
        import
    )
}

/// The figure `p` asks for: its code (given, or read from a file), preamble and libraries.
pub(crate) fn tikz_source(p: &Value, cmd: &str) -> Result<TikzSource> {
    let code = match str_param(p, "code") {
        Some(c) => c.to_string(),
        None => {
            let src = fileio::source(p, cmd).map_err(|_| bad(cmd, "give code, path, or name and dataBase64"))?;
            String::from_utf8(src.bytes.to_vec()).map_err(|_| bad(cmd, format!("`{}` isn't UTF-8 text", fileio::file_name(src.name))))?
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
    Ok(TikzSource { code, preamble, libraries })
}

/// Is `p` a File › Place of a TikZ file (`.tikz`, `.tex`)?
pub(super) fn is_tikz_file(p: &Value) -> bool {
    let name = str_param(p, "path").or_else(|| str_param(p, "name")).unwrap_or_default();
    fileio::TIKZ_EXTS.contains(&fileio::extension(name).as_str())
}

/// The compiled figure: remembered, else compiled now where blocking is allowed (headless
/// sessions; the app compiles in the background first, [`Session::tikz_needs`]).
fn compiled(s: &Session, src: &TikzSource) -> Result<std::sync::Arc<Vec<u8>>> {
    let r = match s.tikz.cached(src) {
        Some(Ok(pdf)) => Ok(pdf),
        Some(Err(TikzFailure::Latex(m))) => Err(TikzFailure::Latex(m)),
        _ if s.tex_blocking => s.tikz.compile(src),
        Some(Err(f)) => Err(f),
        None => return Err(bad(IMPORT, "the TikZ figure is still being compiled: try again in a moment")),
    };
    r.map_err(|e| match e {
        TikzFailure::Latex(m) => EngineError::Other(format!("LaTeX can't compile the TikZ figure: {m}")),
        TikzFailure::Tool(m) => EngineError::Other(m),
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
fn labels(nodes: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::with_capacity(nodes.len());
    let mut run: Option<Node> = None;
    for mut n in nodes {
        if let Some(children) = n.children_mut() {
            let kids = labels(std::mem::take(children).into_iter().map(Arc::unwrap_or_clone).collect());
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

/// Glyph outlines split into one path per label (see [`labels`]).
fn split_label(mut n: Node) -> Vec<Node> {
    n.name = Some(TEXT_NAME.into());
    let NodeKind::Path { path, .. } = &n.kind else { return vec![n] };
    let boxes: Vec<Option<Rect>> = path
        .subpaths
        .iter()
        .map(|sp| {
            let pts = sp.anchors.iter().flat_map(|a| [a.p, a.h_in, a.h_out]);
            pts.fold(None, |acc: Option<Rect>, p| Some(acc.map_or(Rect::from_points(p, p), |r| r.union_pt(p))))
        })
        .collect();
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

/// A compiled figure's PDF as art: its nodes (text outlines named [`TEXT_NAME`]) and its box (a
/// standalone page: TikZ's bounding box; another page: the art's bounds), in PDF points, and the
/// import notes.
pub fn figure_art(pdf: &[u8], whole_page: bool) -> Result<(Document, Vec<Node>, Rect, Vec<String>)> {
    let crop = if whole_page { CropTo::Crop } else { CropTo::Bounding };
    let (mut doc, warnings) = fileio::page_document(pdf, 0, &fileio::LoadOptions { crop, ..Default::default() })?;
    doc.drop_edit_modes();
    let layers = std::mem::take(&mut doc.layers);
    let nodes = art_of(layers.iter().filter(|l| placeable(l)).flat_map(|l| l.children().into_iter().flatten()));
    let nodes = labels(nodes);
    let page = doc.artboards.first().map(|a| a.rect);
    let art = nodes.iter().fold(None, |acc, n| splinx_geom::union_opt(acc, n.visual_bounds()));
    let natural = if whole_page { page.or(art) } else { art.or(page) };
    let natural = natural.filter(|r| r.width() > 0.0 || r.height() > 0.0).ok_or_else(|| bad(IMPORT, "the TikZ figure draws nothing"))?;
    Ok((doc, nodes, natural, warnings))
}

/// A compiled figure rendered as a PNG at most `px` pixels on its longer side (the Import TikZ
/// dialog's preview), at the size it is placed.
pub fn preview_png(pdf: &[u8], px: f64) -> Result<Vec<u8>> {
    let (src, nodes, natural, _) = figure_art(pdf, true)?;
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
        Some(v) => v.as_f64().filter(|x| x.is_finite() && *x > 0.0).map(Some).ok_or_else(|| bad(IMPORT, format!("{key} must be a positive number"))),
    }
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    let src = tikz_source(p, IMPORT)?;
    let at = point_param(p, "at");
    let rect = rect_param(p, IMPORT)?;
    let width = positive(p, "width")?;
    let scale = positive(p, "scale")?.unwrap_or(1.0);
    let top_left = match str_param(p, "anchor") {
        None | Some("center") => false,
        Some("topLeft") => true,
        Some(a) => return Err(bad(IMPORT, format!("anchor must be center or topLeft, not `{a}`"))),
    };
    let corners = [at, rect.map(|r| r.origin()), rect.map(|r| Point::new(r.x1, r.y1))];
    if corners.iter().flatten().any(|c| !(c.x.abs() <= MAX_COORD && c.y.abs() <= MAX_COORD)) {
        return Err(bad(IMPORT, "at/rect lie outside the canvas"));
    }
    s.doc()?;
    let pdf = compiled(s, &src)?;
    // A standalone figure's page is its box (TikZ's bounding box); another class's page is a sheet
    // with the figure somewhere on it: its art's bounds.
    let whole_page = !src.is_document() || src.code.contains("{standalone}");
    let (doc, nodes, natural, mut warnings) = figure_art(&pdf, whole_page)?;
    // Text as outlines is what an import of a figure means: not worth a note.
    warnings.retain(|w| !w.contains("converted to outlines"));
    let paths = nodes.iter().map(count_paths).sum::<usize>();
    let name = str_param(p, "name")
        .map(str::to_string)
        .or_else(|| str_param(p, "path").filter(|_| p.get("code").is_none()).map(fileio::file_stem))
        .unwrap_or_else(|| NAME.into());
    let natural_pt = Rect::from_origin_size(Point::ORIGIN, (natural.width() * TEX_PT * scale, natural.height() * TEX_PT * scale));
    let size = match width {
        Some(w) => natural_pt.size() * (w / natural_pt.width().max(1e-9)),
        None => natural_pt.size(),
    };
    let st = s.doc()?;
    let placed = match rect {
        Some(r) => {
            let k = (r.width() / size.width.max(1e-9)).min(r.height() / size.height.max(1e-9));
            Rect::from_center_size(r.center(), size * k)
        }
        None => {
            let c = at.or_else(|| st.doc.artboards.first().map(|a| a.rect.center())).unwrap_or_default();
            if top_left { Rect::from_origin_size(c, size) } else { Rect::from_center_size(c, size) }
        }
    };
    let m = fill(natural, placed);
    let parent = st.insertion_parent();
    let loaded = Loaded {
        name: name.clone(),
        format: &FORMAT,
        art: Art::Vector { src: Box::new(doc), nodes, clip: None },
        natural,
        warnings: vec![],
        link: None,
        board: None,
    };
    let id = s.edit("Import TikZ", |d, sel| {
        let node = transformed(build(d, loaded, None), m);
        let id = d.insert(parent, usize::MAX, node)?;
        sel.set([id]);
        Ok(id)
    })?;
    let bounds = json!([placed.x0, placed.y0, placed.width(), placed.height()]);
    Ok(
        json!({ "ids": [id.0], "id": id.0, "name": name, "width": placed.width(), "height": placed.height(), "bounds": bounds, "paths": paths, "warnings": warnings }),
    )
}

fn count_paths(n: &Node) -> usize {
    match &n.kind {
        NodeKind::Path { clipping: true, .. } => 0,
        NodeKind::Path { .. } => 1,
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
