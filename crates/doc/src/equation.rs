//! Live equations: LaTeX typeset into glyph outlines that keep their source.
//!
//! An equation is a path (the glyph outlines, filled with the equation's colour) carrying an
//! [`Equation`]: the LaTeX source, the size, the anchor and the preamble it was typeset with.
//! Editing the source typesets it again and replaces the outlines in place; moving, scaling or
//! rotating the path moves the equation's frame ([`Equation::xf`]) with it. Typesetting happens
//! above this crate (the engine's `tex` module); this one only holds the data and the geometry.
//!
//! Outlines are typeset at [`TYPESET_SIZE`] (10 pt) in "typeset space": points, y down, the origin
//! at the top-left corner of the box TeX reports. [`Equation::placement`] maps that space into the
//! document for the equation's size and anchor.

use serde::{Deserialize, Serialize};
use splinx_geom::{Affine, Rect};

/// The size outlines are typeset at; other sizes scale them (as the figure package does, which
/// shares the typesetting cache).
pub const TYPESET_SIZE: f64 = 10.0;
/// Longest LaTeX source an equation takes (bytes).
pub const MAX_LATEX: usize = 16 * 1024;
/// Longest document preamble (bytes).
pub const MAX_PREAMBLE: usize = 64 * 1024;
/// Smallest and largest equation size (pt).
pub const MIN_SIZE: f64 = 0.5;
pub const MAX_SIZE: f64 = 2000.0;

/// Where the anchor point sits horizontally on the equation's box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EqAnchor {
    #[default]
    Left,
    Center,
    Right,
}

impl EqAnchor {
    pub const ALL: [(EqAnchor, &'static str); 3] = [(EqAnchor::Left, "left"), (EqAnchor::Center, "center"), (EqAnchor::Right, "right")];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(s)).map(|(a, _)| *a)
    }
    pub fn id(self) -> &'static str {
        Self::ALL.iter().find(|(a, _)| *a == self).map_or("left", |(_, n)| n)
    }
    /// The anchor's x on a box `w` wide whose left edge is at 0.
    fn x(self, w: f64) -> f64 {
        match self {
            EqAnchor::Left => 0.0,
            EqAnchor::Center => w / 2.0,
            EqAnchor::Right => w,
        }
    }
}

/// Where the anchor point sits vertically on the equation's box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EqVAlign {
    #[default]
    Baseline,
    Top,
    Middle,
    Bottom,
}

impl EqVAlign {
    pub const ALL: [(EqVAlign, &'static str); 4] =
        [(EqVAlign::Baseline, "baseline"), (EqVAlign::Top, "top"), (EqVAlign::Middle, "middle"), (EqVAlign::Bottom, "bottom")];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(s)).map(|(a, _)| *a)
    }
    pub fn id(self) -> &'static str {
        Self::ALL.iter().find(|(a, _)| *a == self).map_or("baseline", |(_, n)| n)
    }
    /// The anchor's y on a box `h` tall with its baseline `baseline` below the top (at 0).
    fn y(self, h: f64, baseline: f64) -> f64 {
        match self {
            EqVAlign::Baseline => baseline,
            EqVAlign::Top => 0.0,
            EqVAlign::Middle => h / 2.0,
            EqVAlign::Bottom => h,
        }
    }
}

/// The box TeX reported for an equation at [`TYPESET_SIZE`], in typeset space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EqBox {
    pub width: f64,
    pub height: f64,
    /// The baseline's distance below the top.
    pub baseline: f64,
}

/// A live equation (see the module docs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Equation {
    /// The LaTeX source, as typed (`$…$` for maths; text outside dollars is text).
    pub latex: String,
    /// Font size in points, before any scale in `xf`.
    pub size: f64,
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub anchor: EqAnchor,
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub valign: EqVAlign,
    /// The complete preamble it was typeset with (`\documentclass` up to `\begin{document}`).
    pub preamble: String,
    /// The box TeX reported for the source.
    #[serde(rename = "box")]
    pub bx: EqBox,
    /// Maps the equation's own frame (points, the anchor point at the origin) into the document:
    /// a move at first, then whatever transforms the object took.
    pub xf: Affine,
    /// Glyphs the source colours (`{\color{…}…}`, `\textcolor{…}{…}`): runs of subpaths of the path, in order.
    /// Glyphs left black take the equation's fill (its `color`). Empty: one colour.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colours: Vec<EqColour>,
    /// How many subpaths the outlines had when [`Equation::colours`] was read: the runs apply while the path has
    /// as many (an edited path draws in its fill).
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub subpaths: u32,
}

/// A run of an equation's subpaths `from..to` that its source colours `rgb` (`0xRRGGBB`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EqColour {
    pub from: u32,
    pub to: u32,
    pub rgb: u32,
}

/// The colour runs of glyphs given as (subpaths, fill) in path order: black glyphs (`0x000000`, the page's own
/// colour) are the equation's fill and make no run; neighbours of one colour make one.
pub fn colour_runs(glyphs: impl IntoIterator<Item = (u32, u32)>) -> Vec<EqColour> {
    let mut out: Vec<EqColour> = vec![];
    let mut at = 0u32;
    for (n, rgb) in glyphs {
        let to = at.saturating_add(n);
        if rgb != 0 && n > 0 {
            match out.last_mut() {
                Some(r) if r.to == at && r.rgb == rgb => r.to = to,
                _ => out.push(EqColour { from: at, to, rgb }),
            }
        }
        at = to;
    }
    out
}

/// An equation with coloured glyphs as it draws: a group (its opacity, blend, mask, effects and equation) of paths,
/// the glyphs in the equation's fill and one path per coloured run in its colour (the fill swapped, strokes kept).
/// `None` for anything else, and for an equation whose path no longer has the subpaths its colours were read from.
pub fn coloured_parts(n: &crate::Node) -> Option<crate::Node> {
    use crate::{Node, NodeKind};
    use splinx_color::{Color, Paint};
    use splinx_geom::PathData;
    let e = n.equation.as_deref().filter(|e| !e.colours.is_empty())?;
    let NodeKind::Path { path, .. } = &n.kind else { return None };
    let total = path.subpaths.len();
    if total != e.subpaths as usize || e.colours.iter().any(|r| r.from >= r.to || r.to as usize > total) {
        return None;
    }
    let mut look = n.appearance.clone();
    look.effects.clear();
    look.contents_index = None;
    let piece = |subs: Vec<splinx_geom::SubPath>, rgb: Option<u32>| -> Option<std::sync::Arc<Node>> {
        if subs.is_empty() {
            return None;
        }
        let mut kind = n.kind.clone();
        if let NodeKind::Path { path: p, live, .. } = &mut kind {
            *p = PathData::new(subs);
            *live = None;
        }
        let mut c = Node::new(n.id, kind);
        c.appearance = look.clone();
        if let (Some(rgb), Some(f)) = (rgb, c.appearance.fill_mut())
            && !f.paint.is_none()
        {
            let [_, r, g, b] = rgb.to_be_bytes();
            f.paint = Paint::solid(Color::rgb8(r, g, b));
        }
        Some(std::sync::Arc::new(c))
    };
    // The plain glyphs (the gaps between the runs) as one path, then the runs.
    let mut plain = vec![];
    let mut at = 0usize;
    for r in &e.colours {
        plain.extend_from_slice(&path.subpaths[at.min(r.from as usize)..r.from as usize]);
        at = at.max(r.to as usize);
    }
    plain.extend_from_slice(&path.subpaths[at.min(total)..]);
    let mut children: Vec<_> = piece(plain, None).into_iter().collect();
    children.extend(e.colours.iter().filter_map(|r| piece(path.subpaths[r.from as usize..r.to as usize].to_vec(), Some(r.rgb))));
    let mut g = n.clone();
    g.appearance.items.clear();
    g.appearance.contents_index = None;
    g.kind = NodeKind::Group { children, clip: false };
    Some(g)
}

impl Equation {
    /// Maps typeset space (outlines at [`TYPESET_SIZE`]) into the document.
    pub fn placement(&self) -> Affine {
        self.placement_for(self.size, self.anchor, self.valign, self.bx)
    }

    /// [`Equation::placement`] with other settings (to move outlines from one to another).
    pub fn placement_for(&self, size: f64, anchor: EqAnchor, valign: EqVAlign, bx: EqBox) -> Affine {
        let k = size / TYPESET_SIZE;
        let (ax, ay) = (anchor.x(bx.width), valign.y(bx.height, bx.baseline));
        self.xf * Affine::scale(k) * Affine::translate((-ax, -ay))
    }

    /// The size as it shows: [`Equation::size`] times the mean scale of [`Equation::xf`].
    pub fn shown_size(&self) -> f64 {
        let k = self.xf.determinant().abs().sqrt();
        if k.is_finite() && k > 1e-12 { self.size * k } else { self.size }
    }

    /// The equation's box in the document (its typeset box, placed; bounding box if rotated).
    pub fn bounds(&self) -> Rect {
        self.placement().transform_rect_bbox(Rect::new(0.0, 0.0, self.bx.width, self.bx.height))
    }

    /// The anchor point in the document.
    pub fn anchor_point(&self) -> splinx_geom::Point {
        self.xf * splinx_geom::Point::ZERO
    }
}

/// A font preset for equations: the lines of the preamble that choose the fonts (and load the
/// maths packages that go with them).
pub struct TexFont {
    pub id: &'static str,
    pub label: &'static str,
    pub lines: &'static str,
}

/// The font presets, the default first. Latin Modern and Computer Modern come with every TeX
/// distribution; the others are fetched by the typesetter the first time they're used (offline,
/// a font it hasn't cached yet fails like any other LaTeX error, and the equations keep their
/// current look).
pub const TEX_FONTS: &[TexFont] = &[
    TexFont {
        id: "latinModern",
        label: "Latin Modern",
        lines: "\\usepackage[T1]{fontenc}\n\\usepackage{lmodern}\\usepackage{amsmath,amssymb,graphicx}",
    },
    TexFont { id: "computerModern", label: "Computer Modern", lines: "\\usepackage{amsmath,amssymb,graphicx}" },
    TexFont {
        id: "libertinus",
        label: "Libertinus",
        lines: "\\usepackage[T1]{fontenc}\n\\usepackage{amsmath,amssymb,graphicx}\\usepackage{libertinus}",
    },
    TexFont { id: "stix", label: "STIX Two", lines: "\\usepackage[T1]{fontenc}\n\\usepackage{amsmath,graphicx}\\usepackage{stix2}" },
    TexFont {
        id: "times",
        label: "Times (newtx)",
        lines: "\\usepackage[T1]{fontenc}\n\\usepackage{amsmath,graphicx}\\usepackage{newtxtext,newtxmath}",
    },
    TexFont {
        id: "palatino",
        label: "Palatino (newpx)",
        lines: "\\usepackage[T1]{fontenc}\n\\usepackage{amsmath,graphicx}\\usepackage{newpxtext,newpxmath}",
    },
    TexFont {
        id: "euler",
        label: "Euler maths",
        lines: "\\usepackage[T1]{fontenc}\n\\usepackage{lmodern}\\usepackage{amsmath,amssymb,graphicx}\\usepackage{eulervm}",
    },
];

/// The font preset with this id (any case).
pub fn tex_font(id: &str) -> Option<&'static TexFont> {
    TEX_FONTS.iter().find(|f| f.id.eq_ignore_ascii_case(id))
}

/// The document's equation settings (Type › Equation Settings): a font preset and the user's
/// own preamble lines (macros, packages). New equations are typeset with [`TexSettings::head`];
/// changing the settings typesets every equation in the document again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TexSettings {
    /// A [`TEX_FONTS`] id.
    #[serde(default = "default_font")]
    pub font: String,
    /// Extra preamble lines, e.g. `\newcommand{\R}{\mathbb{R}}`.
    #[serde(default)]
    pub preamble: String,
}

fn default_font() -> String {
    "latinModern".into()
}

impl Default for TexSettings {
    fn default() -> Self {
        Self { font: default_font(), preamble: String::new() }
    }
}

impl TexSettings {
    /// The complete preamble: `\documentclass` to `\begin{document}`. The defaults give exactly
    /// the figure package's preamble, so both share typeset results.
    pub fn head(&self) -> String {
        let font = tex_font(&self.font).unwrap_or(&TEX_FONTS[0]);
        let mut s = String::from("\\documentclass[border=0pt]{standalone}\n");
        s.push_str(font.lines);
        // xcolor for colours the source gives; cancel for `\cancel{…}` (equation steps strike it out)
        s.push_str("\n\\usepackage{xcolor}\n\\usepackage{cancel}\n");
        let extra = self.preamble.trim();
        if !extra.is_empty() {
            s.push_str(extra);
            s.push('\n');
        }
        s.push_str("\\begin{document}\n");
        s
    }
}

/// The figure package's default preamble (`splinx.tex.PREAMBLE`).
pub fn default_head() -> String {
    TexSettings::default().head()
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_geom::Point;

    fn eq(anchor: EqAnchor, valign: EqVAlign) -> Equation {
        Equation {
            latex: "$x$".into(),
            size: 20.0,
            anchor,
            valign,
            preamble: default_head(),
            bx: EqBox { width: 10.0, height: 8.0, baseline: 6.0 },
            xf: Affine::translate((100.0, 50.0)),
            colours: vec![],
            subpaths: 0,
        }
    }

    #[test]
    fn the_default_head_is_the_figure_packages_preamble() {
        assert_eq!(
            default_head(),
            "\\documentclass[border=0pt]{standalone}\n\\usepackage[T1]{fontenc}\n\\usepackage{lmodern}\\usepackage{amsmath,amssymb,graphicx}\n\\usepackage{xcolor}\n\\usepackage{cancel}\n\\begin{document}\n"
        );
        let s = TexSettings { font: "stix".into(), preamble: "  \\newcommand{\\R}{\\mathbb{R}}\n".into() };
        assert!(s.head().contains("stix2}\n\\usepackage{xcolor}\n\\usepackage{cancel}\n\\newcommand{\\R}{\\mathbb{R}}\n\\begin{document}\n"));
        // An unknown font falls back to the default.
        assert_eq!(TexSettings { font: "nope".into(), preamble: String::new() }.head(), default_head());
    }

    #[test]
    fn placement_puts_the_anchor_point_at_the_frame_origin() {
        // Box at size 20: 20 × 16, baseline 12 below the top.
        let e = eq(EqAnchor::Left, EqVAlign::Baseline);
        assert_eq!(e.placement() * Point::new(0.0, 6.0), Point::new(100.0, 50.0));
        assert_eq!(e.bounds(), Rect::new(100.0, 38.0, 120.0, 54.0));
        let e = eq(EqAnchor::Center, EqVAlign::Middle);
        assert_eq!(e.placement() * Point::new(5.0, 4.0), Point::new(100.0, 50.0));
        let e = eq(EqAnchor::Right, EqVAlign::Top);
        assert_eq!(e.placement() * Point::new(10.0, 0.0), Point::new(100.0, 50.0));
        let e = eq(EqAnchor::Left, EqVAlign::Bottom);
        assert_eq!(e.placement() * Point::new(0.0, 8.0), Point::new(100.0, 50.0));
    }

    #[test]
    fn shown_size_follows_scaling() {
        let mut e = eq(EqAnchor::Left, EqVAlign::Baseline);
        e.xf = Affine::scale(2.0) * e.xf;
        assert!((e.shown_size() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn names_parse_and_round_trip() {
        for (a, n) in EqAnchor::ALL {
            assert_eq!(EqAnchor::parse(n), Some(a));
            assert_eq!(a.id(), n);
        }
        for (a, n) in EqVAlign::ALL {
            assert_eq!(EqVAlign::parse(n), Some(a));
        }
        assert_eq!(EqAnchor::parse("CENTER"), Some(EqAnchor::Center));
        assert!(EqVAlign::parse("sideways").is_none());
        assert!(tex_font("LIBERTINUS").is_some());
    }

    #[test]
    fn colour_runs_join_neighbours_and_leave_black_out() {
        // glyphs as (subpaths, fill): a, red b (2 subpaths), red c, black d, blue e, an empty red glyph
        let runs = colour_runs([(1, 0), (2, 0xFF0000), (1, 0xFF0000), (1, 0), (1, 0x0000FF), (0, 0xFF0000)]);
        assert_eq!(runs, vec![EqColour { from: 1, to: 4, rgb: 0xFF0000 }, EqColour { from: 5, to: 6, rgb: 0x0000FF }]);
        assert!(colour_runs([(3, 0), (1, 0)]).is_empty());
    }

    #[test]
    fn serde_round_trip_leaves_defaults_out() {
        let e = eq(EqAnchor::Left, EqVAlign::Baseline);
        let v = serde_json::to_value(&e).unwrap();
        assert!(v.get("anchor").is_none() && v.get("valign").is_none() && v.get("box").is_some());
        assert_eq!(serde_json::from_value::<Equation>(v).unwrap(), e);
    }
}
