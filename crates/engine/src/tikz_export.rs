//! The TikZ writer (File › Export › Export As TikZ…, `file.exportTikz`): a figure as TikZ code a
//! person can read and edit.
//!
//! **Coordinates.** TikZ's y axis points up, the document's down: a point `(x, y)` of the
//! document is written as `((x − x₀)·k, (y₁ − y)·k)`, where `(x₀, y₁)` is the bottom-left corner
//! of the region written (the artboard, or the bounds of the art) and `k` turns points into the
//! unit (`1/28.3465` for centimetres; 1 for points, written with `x=1bp, y=1bp`, since the
//! document's points are PostScript points). Line widths and dashes are written in `bp`.
//!
//! **Paths.** Each anchor is a coordinate; a straight segment is `--`, a curved one the cubic
//! Bézier `.. controls (h_out) and (h_in) ..` of its handles, the same curve. Closed subpaths end
//! in `cycle`; a compound path is one path, with `even odd rule` when it fills that way. Untouched
//! rectangles, circles, ellipses and lines are written as TikZ's own `rectangle`, `circle`,
//! `ellipse` and `--`.
//!
//! **Paint.** Colours are `\definecolor`d once, named after their swatch when they have one (or
//! when a named swatch of the document holds exactly that colour), else by hue (`blue1`, `gray2`);
//! black, white and the primary colours keep TikZ's names. Two-colour linear and radial gradients
//! become shadings; other gradients and patterns their middle colour, meshes their average one.
//!
//! **Objects.** Groups are scopes (clip groups clip), text and live equations nodes (`$…$`),
//! images `\includegraphics` of a file written next to the `.tex` file. Symbols, blends and other
//! live objects are written as the art they show.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

use splinx_color::{BlendMode, Color, GradientKind, GradientPaint, Paint};
use splinx_doc::equation::{EqAnchor, EqVAlign, Equation};
use splinx_doc::{
    AppearanceItem, Arrowhead, Document, FillLayer, GradientMesh, ImageObject, Justify, LineCap, LineJoin, LiveShape, Node, NodeKind, StrokeAlign,
    StrokeLayer, TextKind, TextObject,
};
use splinx_geom::{Affine, FillRule, PathData, Point, Rect};

/// Points per centimetre.
pub const PT_PER_CM: f64 = 72.0 / 2.54;

/// The unit coordinates are written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TikzUnit {
    #[default]
    Cm,
    /// PostScript points (TeX's `bp`), the document's own unit.
    Pt,
}

impl TikzUnit {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "cm" => Some(Self::Cm),
            "pt" | "bp" => Some(Self::Pt),
            _ => None,
        }
    }
    /// Units per point.
    fn per_pt(self) -> f64 {
        match self {
            Self::Cm => 1.0 / PT_PER_CM,
            Self::Pt => 1.0,
        }
    }
    fn suffix(self) -> &'static str {
        match self {
            Self::Cm => "cm",
            Self::Pt => "bp",
        }
    }
    /// Decimals that keep coordinates to about a tenth of a point.
    pub fn default_decimals(self) -> u8 {
        match self {
            Self::Cm => 2,
            Self::Pt => 1,
        }
    }
}

/// How a figure is written.
#[derive(Clone, Debug)]
pub struct TikzOptions {
    pub unit: TikzUnit,
    /// Decimals of coordinates and lengths (trailing zeros are dropped).
    pub decimals: u8,
    /// A complete `standalone` document; else the `tikzpicture` alone.
    pub standalone: bool,
    /// The region written, in document space: its bottom-left corner is TikZ's origin.
    pub region: Rect,
    /// The region is an artboard: it becomes the picture's bounding box, and art outside it is
    /// left out.
    pub artboard: bool,
    /// What the header comment calls the region (`artboard "Artboard 1"`).
    pub region_label: String,
}

/// A written figure: the code, the image files it includes and what it approximated.
#[derive(Default)]
pub struct TikzOutput {
    pub text: String,
    /// `(file name, bytes)`, to write next to the `.tex` file.
    pub images: Vec<(String, Arc<Vec<u8>>)>,
    pub warnings: Vec<String>,
}

/// Write `doc` (live effects baked first) as TikZ.
pub fn write(doc: &Document, o: &TikzOptions) -> TikzOutput {
    let baked = splinx_render::effects::bake_document(doc);
    let doc = baked.as_ref().unwrap_or(doc);
    let mut w = Writer::new(doc, o);
    if o.artboard {
        let (x, y) = (w.len(o.region.width()), w.len(o.region.height()));
        w.line(&format!("\\useasboundingbox (0,0) rectangle ({x},{y});"));
    }
    for l in &doc.layers {
        if !o.artboard || touches(l, o.region) {
            w.node(l);
        }
    }
    w.finish()
}

/// Does `n` show anything over `r`?
fn touches(n: &Node, r: Rect) -> bool {
    match n.children() {
        Some(ch) if matches!(n.kind, NodeKind::Layer { .. }) => ch.iter().any(|c| touches(c, r)),
        _ => n.visual_bounds().is_none_or(|b| b.x0 <= r.x1 && b.x1 >= r.x0 && b.y0 <= r.y1 && b.y1 >= r.y0),
    }
}

/// TikZ's own colour names (xcolor's base colours) that a colour keeps when it is exactly one.
const BUILTIN: &[(&str, &str)] = &[
    ("#000000", "black"),
    ("#ffffff", "white"),
    ("#ff0000", "red"),
    ("#00ff00", "green"),
    ("#0000ff", "blue"),
    ("#00ffff", "cyan"),
    ("#ff00ff", "magenta"),
    ("#ffff00", "yellow"),
];

/// Words TikZ reads as options or xcolor as colours: never used as defined colour names.
const RESERVED: &[&str] = &[
    "black",
    "white",
    "red",
    "green",
    "blue",
    "cyan",
    "magenta",
    "yellow",
    "gray",
    "darkgray",
    "lightgray",
    "brown",
    "lime",
    "olive",
    "orange",
    "pink",
    "purple",
    "teal",
    "violet",
    "none",
    "draw",
    "fill",
    "thick",
    "thin",
    "dashed",
    "dotted",
    "text",
    "shade",
];

struct Writer<'a> {
    doc: &'a Document,
    o: &'a TikzOptions,
    /// Units per point.
    k: f64,
    /// Maps the art being written into the document (symbol instances).
    xf: Affine,
    body: String,
    depth: usize,
    /// `(name, definition)` in first-use order.
    colors: Vec<(String, String)>,
    /// Colour key → name.
    color_names: HashMap<String, String>,
    libraries: BTreeSet<&'static str>,
    packages: Vec<String>,
    images: Vec<(String, Arc<Vec<u8>>)>,
    image_names: HashMap<String, String>,
    warnings: Vec<String>,
    symbol_nest: u32,
}

impl<'a> Writer<'a> {
    fn new(doc: &'a Document, o: &'a TikzOptions) -> Self {
        Self {
            doc,
            o,
            k: o.unit.per_pt(),
            xf: Affine::IDENTITY,
            body: String::new(),
            depth: 0,
            colors: vec![],
            color_names: HashMap::new(),
            libraries: BTreeSet::new(),
            packages: vec![],
            images: vec![],
            image_names: HashMap::new(),
            warnings: vec![],
            symbol_nest: 0,
        }
    }

    fn finish(self) -> TikzOutput {
        let o = self.o;
        let mut out = String::new();
        let title = if self.doc.title.is_empty() { "Untitled" } else { self.doc.title.as_str() };
        let unit = match o.unit {
            TikzUnit::Cm => "1 cm",
            TikzUnit::Pt => "1 pt (bp)",
        };
        let what = if o.artboard { "artboard" } else { "art" };
        let _ = writeln!(out, "% {}, {}: exported from Splinx.", one_line(title), one_line(&o.region_label));
        let _ = writeln!(out, "% 1 unit = {unit}; y points up from the bottom-left corner of the {what}.");
        let libs =
            (!self.libraries.is_empty()).then(|| format!("\\usetikzlibrary{{{}}}", self.libraries.iter().copied().collect::<Vec<_>>().join(", ")));
        let picture_opts = match o.unit {
            TikzUnit::Cm => "",
            TikzUnit::Pt => "[x=1bp, y=1bp]",
        };
        let defs: Vec<String> = self.colors.iter().map(|(n, d)| format!("\\definecolor{{{n}}}{d}")).collect();
        if o.standalone {
            let border = if o.artboard { "0pt" } else { "2pt" };
            let _ = writeln!(out, "\\documentclass[tikz, border={border}]{{standalone}}");
            for l in self.packages.iter().chain(&libs).chain(&defs) {
                let _ = writeln!(out, "{l}");
            }
            out.push_str("\\begin{document}\n");
        } else {
            let needs: Vec<&str> =
                std::iter::once("\\usepackage{tikz}").chain(libs.as_deref()).chain(self.packages.iter().map(String::as_str)).collect();
            let _ = writeln!(out, "% Preamble: {}", needs.join(" "));
        }
        let _ = writeln!(out, "\\begin{{tikzpicture}}{picture_opts}");
        if !o.standalone {
            for d in &defs {
                let _ = writeln!(out, "{d}");
            }
        }
        out.push_str(&self.body);
        out.push_str("\\end{tikzpicture}\n");
        if o.standalone {
            out.push_str("\\end{document}\n");
        }
        TikzOutput { text: out, images: self.images, warnings: self.warnings }
    }

    // ---- numbers and coordinates ----

    fn num(&self, v: f64) -> String {
        fmt_num(v, self.o.decimals)
    }

    /// A length in the unit, as a bare number.
    fn len(&self, pt: f64) -> String {
        self.num(pt * self.k)
    }

    /// A stroke length in `bp`.
    fn bp(&self, pt: f64) -> String {
        format!("{}bp", fmt_num(pt, 2))
    }

    /// A document point in TikZ's space.
    fn map(&self, p: Point) -> (f64, f64) {
        let p = self.xf * p;
        ((p.x - self.o.region.x0) * self.k, (self.o.region.y1 - p.y) * self.k)
    }

    fn pt(&self, p: Point) -> String {
        let (x, y) = self.map(p);
        format!("({},{})", self.num(x), self.num(y))
    }

    /// How much `m` after the current transform scales lengths.
    fn scale(&self, m: Affine) -> f64 {
        let k = (self.xf * m).determinant().abs().sqrt();
        if k.is_finite() && k > 1e-12 { k } else { 1.0 }
    }

    /// The angle (degrees, counter-clockwise as TikZ turns) of `m`'s x axis after the current
    /// transform.
    fn angle(&self, m: Affine) -> f64 {
        let [a, b, ..] = (self.xf * m).as_coeffs();
        let deg = (-b).atan2(a).to_degrees();
        if deg.abs() < 0.05 { 0.0 } else { deg }
    }

    fn line(&mut self, s: &str) {
        for _ in 0..self.depth {
            self.body.push_str("  ");
        }
        self.body.push_str(s);
        self.body.push('\n');
    }

    fn warn(&mut self, w: impl Into<String>) {
        let w = w.into();
        if !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }

    // ---- colours ----

    /// The name of colour `c` (linked to `swatch`), defined on first use.
    fn color(&mut self, c: &Color, swatch: Option<&str>) -> String {
        let hex = c.to_hex();
        let (key, def) = match *c {
            Color::Cmyk { c, m, y, k } => {
                let v = [c, m, y, k].map(|v| fmt_num(f64::from(v.clamp(0.0, 1.0)), 3)).join(",");
                (format!("cmyk:{v}"), format!("{{cmyk}}{{{v}}}"))
            }
            Color::Gray { k } => {
                let v = fmt_num(f64::from(1.0 - k.clamp(0.0, 1.0)), 3);
                (format!("gray:{v}"), format!("{{gray}}{{{v}}}"))
            }
            _ => (hex.clone(), format!("{{HTML}}{{{}}}", hex.trim_start_matches('#').to_ascii_uppercase())),
        };
        if let Some(n) = self.color_names.get(&key) {
            return n.clone();
        }
        let builtin = match c {
            Color::Cmyk { .. } => None,
            Color::Gray { k } if *k > 0.0 && *k < 1.0 => None,
            _ => BUILTIN.iter().find(|(h, _)| *h == hex).map(|(_, n)| n.to_string()),
        };
        let name = match builtin {
            Some(n) => n,
            None => {
                let named = swatch.map(str::to_string).or_else(|| self.swatch_named(c));
                let name = match named.as_deref().and_then(sanitize_name) {
                    Some(b) => self.unique(&b, false),
                    None => self.unique(hue_name(c), true),
                };
                self.colors.push((name.clone(), def));
                name
            }
        };
        self.color_names.insert(key, name.clone());
        name
    }

    /// A named swatch of the document holding exactly `c` (not one named after its values).
    fn swatch_named(&self, c: &Color) -> Option<String> {
        self.doc
            .swatches
            .iter()
            .find(|s| matches!(&s.paint, Paint::Solid { color, .. } if color == c) && !s.name.contains('=') && !s.name.starts_with('['))
            .map(|s| s.name.clone())
    }

    /// `base`, else `base2`, `base3`… (always numbered with `numbered`: `blue1`).
    fn unique(&self, base: &str, numbered: bool) -> String {
        let taken = |n: &str| RESERVED.iter().any(|r| r.eq_ignore_ascii_case(n)) || self.colors.iter().any(|(m, _)| m == n);
        if !numbered && !taken(base) {
            return base.to_string();
        }
        (if numbered { 1 } else { 2 }..).map(|i| format!("{base}{i}")).find(|n| !taken(n)).unwrap_or_else(|| base.to_string())
    }

    /// A paint as one colour: a solid's own; a gradient's or pattern's middle colour (with a
    /// warning).
    fn paint_color(&mut self, p: &Paint) -> Option<String> {
        match p {
            Paint::None => None,
            Paint::Solid { color, swatch, .. } => Some(self.color(color, swatch.as_deref())),
            Paint::Gradient(g) => {
                self.warn("gradients TikZ doesn't shade (more than two colours, freeform, on strokes or type) are written in their middle colour");
                let (c, _) = g.gradient.sample(0.5);
                Some(self.color(&c, None))
            }
            Paint::Pattern { pattern, .. } => {
                self.warn("pattern fills are written in a colour of the pattern");
                let c = self.doc.pattern(pattern).and_then(|d| d.art.iter().find_map(|n| first_color(n))).unwrap_or(Color::gray(0.5));
                Some(self.color(&c, None))
            }
        }
    }

    /// Shading options for a gradient TikZ shades (two colours, linear or radial) over the
    /// shape's document `bounds`.
    fn shading(&mut self, g: &GradientPaint, bounds: Rect) -> Option<Vec<String>> {
        let stops = g.gradient.expanded_stops();
        let [(_, a, _), (_, b, _)] = stops.as_slice() else { return None };
        let kind = g.gradient.kind;
        if kind == GradientKind::Freeform {
            return None;
        }
        let (a, b) = (self.color(a, None), self.color(b, None));
        if kind == GradientKind::Radial {
            return Some(vec![format!("inner color={a}"), format!("outer color={b}")]);
        }
        let geom = g.resolve(bounds);
        let (s, e) = (self.map(geom.start), self.map(geom.end));
        // TikZ's axis shading runs from bottom to top; `shading angle` turns it counter-clockwise.
        let mut deg = (e.1 - s.1).atan2(e.0 - s.0).to_degrees() - 90.0;
        if deg <= -180.0 {
            deg += 360.0;
        }
        let mut v = vec![format!("bottom color={a}"), format!("top color={b}")];
        if deg.abs() > 0.05 {
            v.push(format!("shading angle={}", fmt_num(deg, 1)));
        }
        Some(v)
    }

    // ---- the tree ----

    fn node(&mut self, n: &Node) {
        if !n.visible {
            return;
        }
        if n.mask.as_deref().is_some_and(|m| !m.disabled) {
            self.warn("opacity masks are left out (the masked art is written whole)");
        }
        if !n.appearance.effects.is_empty() {
            self.warn("effects such as shadows, glows and blurs are left out");
        }
        if let Some(eq) = n.equation.as_deref()
            && matches!(n.kind, NodeKind::Path { .. })
        {
            return self.equation(n, eq);
        }
        match &n.kind {
            NodeKind::Layer { template: true, .. } | NodeKind::Path { guide: true, .. } => {}
            NodeKind::Layer { children, clip, .. } => {
                let name = n.name.clone().unwrap_or_else(|| "Layer".into());
                let opts = self.group_opts(n);
                // On an artboard, the objects that don't reach it are left out (a clipping layer
                // keeps them all: its first object clips the rest).
                let region = self.o.region;
                let kept: Vec<Arc<Node>> = children.iter().filter(|c| *clip || !self.o.artboard || touches(c, region)).cloned().collect();
                if opts.is_empty() && !clip {
                    self.line(&format!("% {}", one_line(&name)));
                    self.children(&kept, false);
                } else {
                    self.scope(&opts, &kept, *clip, Some(&name));
                }
            }
            NodeKind::Group { children, clip } => {
                if !children.is_empty() {
                    let opts = self.group_opts(n);
                    self.scope(&opts, children, *clip, n.name.as_deref());
                }
            }
            NodeKind::Path { path, rule, live, .. } => {
                if path.is_empty() {
                    return;
                }
                let d = live.as_ref().and_then(|l| self.live_shape(l)).unwrap_or_else(|| self.path(path));
                let open = path.subpaths.last().is_some_and(|s| !s.closed);
                self.shape(n, &d, *rule, n.geometric_bounds(), open);
            }
            NodeKind::Compound { children, rule } => {
                let parts: Vec<String> =
                    children.iter().filter(|c| c.visible).filter_map(|c| c.path_data()).filter(|p| !p.is_empty()).map(|p| self.path(p)).collect();
                if !parts.is_empty() {
                    self.shape(n, &parts.join(" "), *rule, n.geometric_bounds(), false);
                }
            }
            NodeKind::Text(t) => self.text(n, t),
            NodeKind::Image(im) => self.image(n, im),
            NodeKind::SymbolInstance { symbol, xf } => {
                let doc = self.doc;
                let Some(sym) = doc.symbols.iter().find(|s| s.name == *symbol) else { return };
                if self.symbol_nest > 8 {
                    return;
                }
                let art = Arc::new(splinx_render::instance_art(&sym.art, n));
                let saved = self.xf;
                self.xf = saved * *xf;
                self.symbol_nest += 1;
                let opts = self.group_opts(n);
                self.scope(&opts, std::slice::from_ref(&art), false, Some(symbol));
                self.symbol_nest -= 1;
                self.xf = saved;
            }
            NodeKind::Mesh(mesh) => self.mesh(n, mesh),
            NodeKind::Blend { .. } | NodeKind::Envelope { .. } | NodeKind::Repeat(_) => {
                let g = splinx_render::effects::expand_live_deep(Some(self.doc), n);
                if !matches!(g.kind, NodeKind::Blend { .. } | NodeKind::Envelope { .. } | NodeKind::Repeat(_)) {
                    self.node(&g);
                }
            }
        }
    }

    fn children(&mut self, children: &[Arc<Node>], skip_first: bool) {
        for c in children.iter().skip(usize::from(skip_first)) {
            self.node(c);
        }
    }

    /// A container's own options: opacity (as a transparency group) and blend mode.
    fn group_opts(&self, n: &Node) -> Vec<String> {
        let mut v = vec![];
        if n.opacity < 1.0 {
            v.push("transparency group".into());
            v.push(format!("opacity={}", fmt_num(f64::from(n.opacity), 2)));
        }
        if let Some(b) = blend_name(n.blend) {
            v.push(format!("blend mode={b}"));
        }
        v
    }

    /// A scope around `children`; with `clip`, the first child clips the rest.
    fn scope(&mut self, opts: &[String], children: &[Arc<Node>], clip: bool, name: Option<&str>) {
        let o = if opts.is_empty() { String::new() } else { format!("[{}]", opts.join(", ")) };
        let c = name.map(|s| format!(" % {}", one_line(s))).unwrap_or_default();
        self.line(&format!("\\begin{{scope}}{o}{c}"));
        self.depth += 1;
        if clip && let Some(first) = children.first() {
            match splinx_render::effects::clip_outline(first) {
                Some((bp, rule)) => {
                    let d = self.path(&PathData::from_bezpath(&bp));
                    let eo = if rule == FillRule::EvenOdd { "[even odd rule]" } else { "" };
                    self.line(&format!("\\clip{eo} {d};"));
                }
                // Nothing to clip by hides the clipped art.
                None => self.line("\\clip (0,0) rectangle (0,0);"),
            }
        }
        self.children(children, clip);
        self.depth -= 1;
        self.line("\\end{scope}");
    }

    // ---- paths ----

    /// A path in TikZ's syntax: coordinates joined by `--` and `.. controls … ..`, closed by
    /// `cycle`.
    fn path(&self, p: &PathData) -> String {
        let mut parts: Vec<String> = vec![];
        for sp in &p.subpaths {
            let n = sp.anchors.len();
            if n == 0 {
                continue;
            }
            parts.push(self.pt(sp.anchors[0].p));
            for i in 0..sp.segment_count() {
                let (a, b) = (&sp.anchors[i], &sp.anchors[(i + 1) % n]);
                let to = if sp.closed && i == n - 1 { "cycle".to_string() } else { self.pt(b.p) };
                if sp.segment_is_line(i) {
                    parts.push(format!("-- {to}"));
                } else {
                    parts.push(format!(".. controls {} and {} .. {to}", self.pt(a.h_out), self.pt(b.h_in)));
                }
            }
            if sp.closed && n == 1 {
                parts.push("-- cycle".into());
            }
        }
        wrap(&parts, 96, &"  ".repeat(self.depth + 2))
    }

    /// Untouched live shapes as TikZ's own: upright rectangles, circles and ellipses; lines.
    fn live_shape(&self, l: &LiveShape) -> Option<String> {
        let upright = |xf: &Affine| {
            let [a, b, c, d, ..] = (self.xf * *xf).as_coeffs();
            b.abs() < 1e-9 && c.abs() < 1e-9 && a > 0.0 && d > 0.0
        };
        match l {
            LiveShape::Rectangle { w, h, radii, xf } if upright(xf) && radii.iter().all(|r| *r == 0.0) => {
                Some(format!("{} rectangle {}", self.pt(*xf * Point::new(0.0, *h)), self.pt(*xf * Point::new(*w, 0.0))))
            }
            LiveShape::Ellipse { w, h, pie, xf } if upright(xf) && ((pie.1 - pie.0).abs() >= 360.0 || pie.0 == pie.1) => {
                let [a, _, _, d, ..] = (self.xf * *xf).as_coeffs();
                let c = self.pt(*xf * Point::new(w / 2.0, h / 2.0));
                let (rx, ry) = (self.num(w / 2.0 * a * self.k), self.num(h / 2.0 * d * self.k));
                Some(if rx == ry { format!("{c} circle[radius={rx}]") } else { format!("{c} ellipse[x radius={rx}, y radius={ry}]") })
            }
            LiveShape::Line { a, b } => Some(format!("{} -- {}", self.pt(*a), self.pt(*b))),
            _ => None,
        }
    }

    /// Paint path `d` with `n`'s appearance: one `\draw`, `\fill`, `\filldraw` or `\shade` when
    /// it has at most one fill under at most one stroke, else one command per fill and stroke,
    /// bottom first.
    fn shape(&mut self, n: &Node, d: &str, rule: FillRule, bounds: Option<Rect>, open: bool) {
        let items: Vec<&AppearanceItem> = n
            .appearance
            .items
            .iter()
            .filter(|i| match i {
                AppearanceItem::Fill(f) => f.visible && !f.paint.is_none(),
                AppearanceItem::Stroke(s) => s.visible && !s.paint.is_none() && s.width > 0.0,
            })
            .collect();
        let fill = items.iter().filter_map(|i| if let AppearanceItem::Fill(f) = i { Some(f) } else { None }).collect::<Vec<_>>();
        let stroke = items.iter().filter_map(|i| if let AppearanceItem::Stroke(s) = i { Some(s) } else { None }).collect::<Vec<_>>();
        let comment = n.name.as_deref().map(|s| format!(" % {}", one_line(s))).unwrap_or_default();
        let stroke_below = matches!(items.first(), Some(AppearanceItem::Stroke(_))) && fill.len() == 1;
        if fill.len() <= 1 && stroke.len() <= 1 && !stroke_below {
            if items.is_empty() {
                return;
            }
            let line = self.command(n, fill.first().copied(), stroke.first().copied(), d, rule, bounds, open);
            self.line(&format!("{line}{comment}"));
            return;
        }
        for (i, it) in items.iter().enumerate() {
            let line = match it {
                AppearanceItem::Fill(f) => self.command(n, Some(f), None, d, rule, bounds, open),
                AppearanceItem::Stroke(s) => self.command(n, None, Some(s), d, rule, bounds, open),
            };
            let c = if i == 0 { comment.as_str() } else { "" };
            self.line(&format!("{line}{c}"));
        }
    }

    /// One drawing command for a fill and/or a stroke.
    #[allow(clippy::too_many_arguments)]
    fn command(
        &mut self,
        n: &Node,
        fill: Option<&FillLayer>,
        stroke: Option<&StrokeLayer>,
        d: &str,
        rule: FillRule,
        bounds: Option<Rect>,
        open: bool,
    ) -> String {
        let mut opts: Vec<String> = vec![];
        let shading = match fill.map(|f| &f.paint) {
            Some(Paint::Gradient(g)) => bounds.and_then(|b| self.shading(g, b)),
            _ => None,
        };
        let fill_color = match (fill, &shading) {
            (Some(f), None) => self.paint_color(&f.paint),
            _ => None,
        };
        let stroke_color = stroke.and_then(|s| self.paint_color(&s.paint));
        // The arrow tips come first, as people write them, then the colour.
        let arrows = stroke.filter(|_| open).and_then(|s| self.arrows(s));
        let cmd = match (fill_color, shading, stroke_color) {
            (_, Some(sh), Some(s)) => {
                opts.extend(sh);
                opts.push(format!("draw={s}"));
                "shadedraw"
            }
            (_, Some(sh), None) => {
                opts.extend(sh);
                "shade"
            }
            (Some(f), None, Some(s)) => {
                opts.push(format!("fill={f}"));
                opts.push(format!("draw={s}"));
                "filldraw"
            }
            (Some(f), None, None) => {
                opts.push(f);
                "fill"
            }
            (None, None, s) => {
                opts.extend(arrows.clone());
                opts.extend(s);
                "draw"
            }
        };
        if cmd != "draw"
            && let Some(a) = arrows
        {
            opts.insert(0, a);
        }
        if let Some(s) = stroke {
            self.stroke_opts(s, &mut opts);
        }
        if rule == FillRule::EvenOdd && fill.is_some() {
            opts.push("even odd rule".into());
        }
        // Opacity: the object's times each layer's.
        let node_op = f64::from(n.opacity);
        let fo = fill.map(|f| node_op * f64::from(f.opacity));
        let so = stroke.map(|s| node_op * f64::from(s.opacity));
        match (fo, so) {
            (Some(a), Some(b)) if (a - b).abs() < 1e-6 && a < 1.0 => opts.push(format!("opacity={}", fmt_num(a, 2))),
            (a, b) => {
                if let Some(a) = a.filter(|a| *a < 1.0) {
                    opts.push(format!("fill opacity={}", fmt_num(a, 2)));
                }
                if let Some(b) = b.filter(|b| *b < 1.0) {
                    opts.push(format!("draw opacity={}", fmt_num(b, 2)));
                }
            }
        }
        let blend = [Some(n.blend), fill.map(|f| f.blend), stroke.map(|s| s.blend)].into_iter().flatten().find_map(blend_name);
        if let Some(b) = blend {
            opts.push(format!("blend mode={b}"));
        }
        let o = if opts.is_empty() { String::new() } else { format!("[{}]", opts.join(", ")) };
        format!("\\{cmd}{o} {d};")
    }

    fn stroke_opts(&mut self, s: &StrokeLayer, opts: &mut Vec<String>) {
        let k = self.scale(Affine::IDENTITY);
        opts.push(format!("line width={}", self.bp(s.width * k)));
        match s.cap {
            LineCap::Butt => {}
            LineCap::Round => opts.push("line cap=round".into()),
            LineCap::Square => opts.push("line cap=rect".into()),
        }
        match s.join {
            LineJoin::Miter if (s.miter_limit - 10.0).abs() > 1e-9 => opts.push(format!("miter limit={}", fmt_num(s.miter_limit, 2))),
            LineJoin::Miter => {}
            LineJoin::Round => opts.push("line join=round".into()),
            LineJoin::Bevel => opts.push("line join=bevel".into()),
        }
        if let Some(d) = s.dash.as_ref().filter(|d| d.is_dashed()) {
            // TikZ pairs on and off lengths: an odd pattern repeats once more, as in SVG.
            let mut pat = d.pattern.clone();
            if pat.len() % 2 == 1 {
                pat.extend(d.pattern.clone());
            }
            let parts: Vec<String> = pat.chunks(2).map(|p| format!("on {} off {}", self.bp(p[0] * k), self.bp(p[1] * k))).collect();
            opts.push(format!("dash pattern={}", parts.join(" ")));
            if d.offset != 0.0 {
                opts.push(format!("dash phase={}", self.bp(d.offset * k)));
            }
        }
        if s.profile.is_some() || s.brush.is_some() || s.align != StrokeAlign::Center {
            self.warn("variable-width, brush and inside or outside strokes are written as plain strokes");
        }
    }

    /// The arrow tips of `s` (`-{Latex}`, `{Stealth}-{Stealth}`), arrows.meta's.
    fn arrows(&mut self, s: &StrokeLayer) -> Option<String> {
        if s.start_arrow.is_none() && s.end_arrow.is_none() {
            return None;
        }
        self.libraries.insert("arrows.meta");
        let a = self.tip(s.start_arrow, s.arrow_scale.0);
        let b = self.tip(s.end_arrow, s.arrow_scale.1);
        Some(format!("{a}-{b}"))
    }

    fn tip(&mut self, a: Option<Arrowhead>, scale: f64) -> String {
        let Some(a) = a else { return String::new() };
        let (name, exact) = tip_name(a);
        if !exact {
            self.warn(format!("the {} arrowhead is written as the nearest TikZ tip", words(&format!("{a:?}"))));
        }
        let k = scale / 100.0;
        if (k - 1.0).abs() < 1e-3 {
            return format!("{{{name}}}");
        }
        // The scale goes on each tip of a double one (`Latex[]Latex`).
        let scaled: Vec<String> = name
            .split("[]")
            .map(|t| match t.strip_suffix(']') {
                Some(open) => format!("{open}, scale={}]", fmt_num(k, 2)),
                None => format!("{t}[scale={}]", fmt_num(k, 2)),
            })
            .collect();
        format!("{{{}}}", scaled.join(""))
    }

    // ---- type ----

    fn text(&mut self, n: &Node, t: &TextObject) {
        let plain = t.plain_text();
        if plain.trim().is_empty() {
            return;
        }
        let st = t.first_style();
        let k = self.scale(t.xf);
        let mut opts: Vec<String> = vec![];
        let (at, anchor) = match &t.kind {
            TextKind::Area { frame } => {
                let b = frame.bounds().unwrap_or_default();
                let w = b.width() * self.scale(Affine::IDENTITY) * self.k;
                opts.push(format!("text width={}{}", self.num(w), self.o.unit.suffix()));
                (self.pt(Point::new(b.x0, b.y0)), "north west")
            }
            TextKind::OnPath { path, .. } => {
                self.warn("type on a path is written as a straight line of type at the path's start");
                let p = path.subpaths.first().and_then(|s| s.anchors.first()).map_or(Point::ZERO, |a| a.p);
                (self.pt(p), "base west")
            }
            TextKind::Point => {
                let anchor = match t.para.justify {
                    Justify::Center | Justify::JustifyCenter => "base",
                    Justify::Right | Justify::JustifyRight => "base east",
                    _ => "base west",
                };
                (self.pt(t.xf * Point::ZERO), anchor)
            }
        };
        if t.vertical {
            self.warn("vertical type is written horizontally");
        }
        opts.insert(0, format!("anchor={anchor}"));
        opts.insert(1, "inner sep=0".into());
        let (size, lead) = (st.size * k, st.leading.unwrap_or(st.size * 1.2) * k);
        opts.push(format!(
            "font=\\fontsize{{{}}}{{{}}}\\selectfont{}",
            fmt_num(size, 1),
            fmt_num(lead, 1),
            font_switches(&st.font_family, &st.font_style)
        ));
        let base = self.paint_color(&st.fill);
        if let Some(c) = base.as_deref().filter(|c| *c != "black") {
            opts.push(format!("text={c}"));
        }
        if plain.trim_end().contains('\n') || matches!(t.kind, TextKind::Area { .. }) {
            opts.push(
                match t.para.justify {
                    Justify::Center | Justify::JustifyCenter => "align=center",
                    Justify::Right | Justify::JustifyRight => "align=right",
                    Justify::JustifyAll | Justify::JustifyLeft => "align=justify",
                    Justify::Left => "align=left",
                }
                .into(),
            );
        }
        let rot = self.angle(t.xf);
        if rot != 0.0 {
            opts.push(format!("rotate={}", fmt_num(rot, 1)));
        }
        if n.opacity < 1.0 {
            opts.push(format!("opacity={}", fmt_num(f64::from(n.opacity), 2)));
        }
        // The runs: colour, weight and slant where they differ from the first.
        let mut body = String::new();
        for r in &t.runs {
            let lines: Vec<String> = r.text.split('\n').map(escape).collect();
            let wrap_run = |s: String, w: &mut Self| {
                if s.is_empty() {
                    return s;
                }
                let mut s = s;
                if is_bold(&r.style.font_style) && !is_bold(&st.font_style) {
                    s = format!("\\textbf{{{s}}}");
                }
                if is_italic(&r.style.font_style) && !is_italic(&st.font_style) {
                    s = format!("\\textit{{{s}}}");
                }
                if r.style.fill != st.fill
                    && let Some(c) = w.paint_color(&r.style.fill)
                {
                    s = format!("\\textcolor{{{c}}}{{{s}}}");
                }
                s
            };
            let parts: Vec<String> = lines.into_iter().map(|l| wrap_run(l, self)).collect();
            body.push_str(&parts.join("\\\\ "));
        }
        let body = body.trim_end_matches("\\\\ ").to_string();
        self.line(&format!("\\node[{}] at {at} {{{body}}};", opts.join(", ")));
    }

    fn equation(&mut self, n: &Node, eq: &Equation) {
        let anchor = match (eq.anchor, eq.valign) {
            (EqAnchor::Left, EqVAlign::Baseline) => "base west",
            (EqAnchor::Center, EqVAlign::Baseline) => "base",
            (EqAnchor::Right, EqVAlign::Baseline) => "base east",
            (EqAnchor::Left, EqVAlign::Top) => "north west",
            (EqAnchor::Center, EqVAlign::Top) => "north",
            (EqAnchor::Right, EqVAlign::Top) => "north east",
            (EqAnchor::Left, EqVAlign::Middle) => "west",
            (EqAnchor::Center, EqVAlign::Middle) => "center",
            (EqAnchor::Right, EqVAlign::Middle) => "east",
            (EqAnchor::Left, EqVAlign::Bottom) => "south west",
            (EqAnchor::Center, EqVAlign::Bottom) => "south",
            (EqAnchor::Right, EqVAlign::Bottom) => "south east",
        };
        self.preamble_from(&eq.preamble);
        let size = eq.size * self.scale(eq.xf);
        let mut opts = vec![format!("anchor={anchor}"), "inner sep=0".into()];
        opts.push(format!("font=\\fontsize{{{}}}{{{}}}\\selectfont", fmt_num(size, 1), fmt_num(size * 1.2, 1)));
        if let Some(c) = self.paint_color(&n.appearance.fill_paint()).filter(|c| c != "black") {
            opts.push(format!("text={c}"));
        }
        let latex = eq.latex.trim();
        if latex.contains("\\\\") {
            opts.push("align=center".into());
        }
        let rot = self.angle(eq.xf);
        if rot != 0.0 {
            opts.push(format!("rotate={}", fmt_num(rot, 1)));
        }
        if n.opacity < 1.0 {
            opts.push(format!("opacity={}", fmt_num(f64::from(n.opacity), 2)));
        }
        let at = self.pt(eq.xf * Point::ZERO);
        self.line(&format!("\\node[{}] at {at} {{{latex}}};", opts.join(", ")));
    }

    /// The packages and macro definitions of an equation's preamble, one per line and once each;
    /// amsmath first when the preamble doesn't load it.
    fn preamble_from(&mut self, preamble: &str) {
        let split = preamble.replace("}\\usepackage", "}\n\\usepackage");
        for l in split.lines().map(str::trim) {
            let keep = ["\\usepackage", "\\newcommand", "\\renewcommand", "\\DeclareMathOperator"].iter().any(|k| l.starts_with(k));
            // TikZ loads xcolor and graphicx itself.
            let loaded = ["{tikz}", "{xcolor}", "{graphicx}"].iter().any(|p| l.ends_with(p));
            if keep && !loaded && !self.packages.iter().any(|p| p == l) {
                self.packages.push(l.to_string());
            }
        }
        if !self.packages.iter().any(|p| p.contains("amsmath")) {
            self.packages.insert(0, "\\usepackage{amsmath}".into());
        }
    }

    // ---- images and meshes ----

    fn image(&mut self, n: &Node, im: &ImageObject) {
        let Some(blob) = self.doc.images.get(&im.key) else { return };
        let name = match self.image_names.get(&im.key) {
            Some(name) => name.clone(),
            None => {
                let (bytes, ext) = match blob.mime.as_str() {
                    "image/png" => (blob.bytes.clone(), "png"),
                    "image/jpeg" | "image/jpg" => (blob.bytes.clone(), "jpg"),
                    _ => match reencode_png(&blob.bytes) {
                        Some(b) => (Arc::new(b), "png"),
                        None => {
                            self.warn("images LaTeX can't read and Splinx can't convert are left out");
                            return;
                        }
                    },
                };
                let name = format!("image-{:08x}.{ext}", fnv1a(&bytes) as u32);
                self.images.push((name.clone(), bytes));
                self.image_names.insert(im.key.clone(), name.clone());
                name
            }
        };
        let m = self.xf * im.xf;
        let [a, b, c, d, ..] = m.as_coeffs();
        if m.determinant() < 0.0 {
            self.warn("reflected images are written unreflected");
        }
        let (w, h) = (f64::from(im.width) * a.hypot(b) * self.k, f64::from(im.height) * c.hypot(d) * self.k);
        // The bottom-left corner of the pixels, where the node's south west anchor goes.
        let at = self.pt(im.xf * Point::new(0.0, f64::from(im.height)));
        let mut opts = vec!["anchor=south west".to_string(), "inner sep=0".into()];
        let rot = self.angle(im.xf);
        if rot != 0.0 {
            opts.push(format!("rotate={}", fmt_num(rot, 1)));
        }
        if n.opacity < 1.0 {
            opts.push(format!("opacity={}", fmt_num(f64::from(n.opacity), 2)));
        }
        let u = self.o.unit.suffix();
        let (w, h) = (self.num(w), self.num(h));
        self.line(&format!("\\node[{}] at {at} {{\\includegraphics[width={w}{u}, height={h}{u}]{{{name}}}}};", opts.join(", ")));
    }

    /// A gradient mesh as its outline in its average colour.
    fn mesh(&mut self, n: &Node, mesh: &GradientMesh) {
        if !mesh.is_valid() || mesh.points.is_empty() {
            return;
        }
        self.warn("gradient meshes are written as their outline in their average colour");
        let (rows, cols) = (mesh.rows as usize, mesh.cols as usize);
        let at = |r: usize, c: usize| mesh.points[mesh.idx(r, c)].p;
        let mut ring: Vec<Point> = (0..=cols).map(|c| at(0, c)).collect();
        ring.extend((1..=rows).map(|r| at(r, cols)));
        ring.extend((0..cols).rev().map(|c| at(rows, c)));
        ring.extend((1..rows).rev().map(|r| at(r, 0)));
        let sum = mesh.points.iter().map(|p| p.color.to_rgb()).fold([0.0f32; 3], |a, c| [a[0] + c[0], a[1] + c[1], a[2] + c[2]]);
        let count = mesh.points.len() as f32;
        let name = self.color(&Color::rgb(sum[0] / count, sum[1] / count, sum[2] / count), None);
        let mut parts: Vec<String> = ring.iter().enumerate().map(|(i, p)| if i == 0 { self.pt(*p) } else { format!("-- {}", self.pt(*p)) }).collect();
        parts.push("-- cycle".into());
        let d = wrap(&parts, 96, &"  ".repeat(self.depth + 2));
        let op = if n.opacity < 1.0 { format!(", opacity={}", fmt_num(f64::from(n.opacity), 2)) } else { String::new() };
        self.line(&format!("\\fill[{name}{op}] {d}; % gradient mesh"));
    }
}

/// The first solid colour in `n`'s art.
fn first_color(n: &Node) -> Option<Color> {
    let own = n.appearance.items.iter().find_map(|i| i.paint().color());
    own.or_else(|| n.children().and_then(|ch| ch.iter().find_map(|c| first_color(c))))
}

/// `v` rounded to `decimals`, without trailing zeros or a negative zero.
pub fn fmt_num(v: f64, decimals: u8) -> String {
    let s = format!("{:.*}", usize::from(decimals), v);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}

/// `parts` joined by spaces, a line broken before it grows past `width` characters.
fn wrap(parts: &[String], width: usize, indent: &str) -> String {
    let mut out = String::new();
    let mut col = 0;
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            if col + 1 + p.len() > width {
                out.push('\n');
                out.push_str(indent);
                col = indent.len();
            } else {
                out.push(' ');
                col += 1;
            }
        }
        out.push_str(p);
        col += p.len();
    }
    out
}

/// A colour name xcolor accepts: the letters and digits of `s` (`Deep Blue` → `DeepBlue`).
fn sanitize_name(s: &str) -> Option<String> {
    let n: String = s.chars().filter(char::is_ascii_alphanumeric).collect();
    match n.chars().next() {
        None => None,
        Some(c) if c.is_ascii_digit() => Some(format!("c{n}")),
        Some(_) => Some(n),
    }
}

/// A colour's hue family, which names colours without a swatch.
fn hue_name(c: &Color) -> &'static str {
    let [h, s, v] = c.to_hsb();
    if s < 0.15 || v < 0.08 {
        return "gray";
    }
    match h {
        h if !(15.0..345.0).contains(&h) => "red",
        h if h < 45.0 => "orange",
        h if h < 70.0 => "yellow",
        h if h < 165.0 => "green",
        h if h < 195.0 => "cyan",
        h if h < 255.0 => "blue",
        h if h < 290.0 => "purple",
        _ => "magenta",
    }
}

/// TikZ's name of a blend mode (`None`: normal).
fn blend_name(b: BlendMode) -> Option<&'static str> {
    Some(match b {
        BlendMode::Normal => return None,
        BlendMode::Darken => "darken",
        BlendMode::Multiply => "multiply",
        BlendMode::ColorBurn => "color burn",
        BlendMode::Lighten => "lighten",
        BlendMode::Screen => "screen",
        BlendMode::ColorDodge => "color dodge",
        BlendMode::Overlay => "overlay",
        BlendMode::SoftLight => "soft light",
        BlendMode::HardLight => "hard light",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
    })
}

/// The arrows.meta tip of an arrowhead, and whether it is the same shape (else the nearest).
pub fn tip_name(a: Arrowhead) -> (&'static str, bool) {
    use Arrowhead::*;
    match a {
        Triangle => ("Triangle", true),
        TriangleOpen => ("Triangle[open]", true),
        TriangleReverse => ("Triangle[reversed]", true),
        Arrow => ("Latex", true),
        ArrowOpen => ("Latex[open]", true),
        Concave => ("Stealth", true),
        Barbed => ("Straight Barb", true),
        HalfArrowLeft => ("Straight Barb[left]", true),
        HalfArrowRight => ("Straight Barb[right]", true),
        DoubleArrow => ("Latex[]Latex", true),
        Circle => ("Circle", true),
        CircleOpen => ("Circle[open]", true),
        Oval => ("Ellipse", true),
        Square => ("Square", true),
        SquareOpen => ("Square[open]", true),
        Diamond => ("Turned Square", true),
        DiamondOpen => ("Turned Square[open]", true),
        Kite => ("Kite", true),
        Bar => ("Bar", true),
        DoubleBar => ("Bar[]Bar", true),
        Bracket => ("Bracket", true),
        TriangleBar => ("Triangle[]Bar", true),
        Chevron => ("Straight Barb[angle=90:4pt]", false),
        Swallowtail => ("Stealth[inset=2pt]", false),
        Feather | Leaf | Drop => ("Kite", false),
        HalfCircle | Target | DotOnBar => ("Circle[open]", false),
        Tag | Hexagon => ("Square", false),
        TagOpen | HexagonOpen => ("Square[open]", false),
        Star | Cross | Plus => ("Rays", false),
        Slash | DoubleSlash => ("Bar", false),
        Fork => ("Tee Barb", false),
    }
}

/// `TriangleOpen` → `triangle open`.
fn words(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push(' ');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn is_bold(style: &str) -> bool {
    let s = style.to_ascii_lowercase();
    ["bold", "black", "heavy"].iter().any(|w| s.contains(w))
}

fn is_italic(style: &str) -> bool {
    let s = style.to_ascii_lowercase();
    s.contains("italic") || s.contains("oblique")
}

/// The LaTeX switches nearest a font: its family (sans serif, typewriter, or LaTeX's serif),
/// weight and slant.
fn font_switches(family: &str, style: &str) -> String {
    let f = family.to_ascii_lowercase();
    let serif = ["serif", "times", "georgia", "garamond", "palatino", "roman", "modern", "baskerville", "charter", "cambria", "tinos"];
    let mut s = String::new();
    if ["mono", "courier", "code", "consol", "menlo"].iter().any(|w| f.contains(w)) {
        s.push_str("\\ttfamily");
    } else if f.contains("sans") || !serif.iter().any(|w| f.contains(w)) {
        s.push_str("\\sffamily");
    }
    if is_bold(style) {
        s.push_str("\\bfseries");
    }
    if is_italic(style) {
        s.push_str("\\itshape");
    }
    s
}

/// Text with LaTeX's special characters escaped.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' | '}' | '$' | '&' | '#' | '%' | '_' => {
                out.push('\\');
                out.push(c);
            }
            '^' => out.push_str("\\^{}"),
            '~' => out.push_str("\\~{}"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// A name for a comment: on one line.
fn one_line(s: &str) -> String {
    s.replace(['\n', '\r'], " ")
}

fn fnv1a(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ u64::from(*x)).wrapping_mul(0x0100_0000_01b3))
}

/// Image bytes LaTeX can't read (WebP, TIFF…) as a PNG.
fn reencode_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}
