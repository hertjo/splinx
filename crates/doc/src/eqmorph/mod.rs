//! Equation steps: an equation rewritten into the next one, glyph by glyph.
//!
//! A live equation ([`crate::equation`]) is typeset into one path for drawing, but an equation step needs to know
//! which part of that path is which glyph, and which glyph of one step becomes which glyph of the next. This module
//! holds that knowledge, above the typesetter (the engine's `tex` module) and below the animation:
//!
//! - [`Glyph`]: one glyph (or rule) of a typeset equation: where its outline sits in the merged path, an identity
//!   that is the same for the same glyph of the same font at the same size, its fill and its box. The engine's
//!   typesetter keeps a glyph table next to every result.
//! - [`parse`]: the structure of a source (atoms, roles, places, terms) and the colour-coded source that traces
//!   each glyph of the page back to its atom.
//! - [`correspond`]: which glyph of one equation becomes which glyph of the next.
//! - [`pose`]: the in-between of two equations at any share of the way.
//! - [`steps`]: steps on the timeline ([`crate::animation::Prop::Latex`] keys), posed from the typeset sources the
//!   engine keeps in the [`store`].

pub mod correspond;
pub mod parse;
pub mod pose;
pub mod steps;
pub mod store;

use std::ops::Range;

use serde::Serialize;
use splinx_geom::{BezPath, PathEl, Rect, Shape};

use crate::equation::EqBox;
use parse::Parsed;

/// A source typeset with its structure: the glyphs of what it shows ([`Parsed::display`]), each traced to the atom
/// of the source that drew it. The engine's typesetter makes these (two pages: the shown one and a colour-coded one).
#[derive(Clone, Debug, PartialEq)]
pub struct Spanned {
    /// The source as written (atoms' spans index into it).
    pub latex: String,
    /// The shown page's outlines and box, in typeset space, and its glyph table.
    pub path: BezPath,
    pub bx: EqBox,
    pub glyphs: Vec<Glyph>,
    pub parsed: Parsed,
    /// Per glyph, its atom in `parsed.atoms` (none: a glyph no atom drew, such as a matrix's brackets).
    pub atom_of: Vec<Option<u32>>,
    /// Whether the glyphs were traced: false when the coded page didn't typeset or its glyphs sat elsewhere (then
    /// `atom_of` is all none and `note` says why).
    pub coded: bool,
    pub note: Option<String>,
}

impl Spanned {
    /// The atom glyph `g` was drawn by.
    pub fn atom(&self, g: usize) -> Option<&parse::Atom> {
        let i = (*self.atom_of.get(g)?)?;
        self.parsed.atoms.get(i as usize)
    }

    /// The source text of an atom.
    pub fn text(&self, a: &parse::Atom) -> &str {
        self.latex.get(a.src.start as usize..a.src.end as usize).unwrap_or("")
    }
}

/// What a [`Glyph`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GlyphKind {
    /// A character from a font, placed by the page.
    Glyph,
    /// A rule drawn as a stroke (a fraction bar, the bar over a root): a filled rectangle here.
    Rule,
    /// Any other filled path the page draws (a big delimiter built from pieces, an arrow).
    Path,
}

impl GlyphKind {
    pub fn id(self) -> &'static str {
        match self {
            GlyphKind::Glyph => "glyph",
            GlyphKind::Rule => "rule",
            GlyphKind::Path => "path",
        }
    }
}

/// One glyph of a typeset equation (see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub kind: GlyphKind,
    /// Its elements in the merged path: the outline is `path.elements()[elems]`.
    pub elems: Range<u32>,
    /// Its identity: an outline hash for glyphs and paths (the figure package's `_glyph_id`: the first 12 hex digits
    /// of a SHA-1, as a number), the rule's size for rules ([`Glyph::ident`]).
    pub id: u64,
    /// Its fill as `0xRRGGBB` (rules: the stroke's colour).
    pub fill: u32,
    /// Its bounding box in typeset space.
    pub bbox: Rect,
}

impl Glyph {
    /// Its identity as the figure package writes it (`splinx.tex.render(...)["glyphs"][i]["id"]`): 12 hex digits for a
    /// glyph, `path:` and 12 hex digits for a path, `rule:<width>x<height>` (points at 10 pt) for a rule.
    pub fn ident(&self) -> String {
        match self.kind {
            GlyphKind::Glyph => format!("{:012x}", self.id),
            GlyphKind::Path => format!("path:{:012x}", self.id),
            GlyphKind::Rule => format!(
                "rule:{}.{}x{}.{:02}",
                (self.id >> 32) / 10,
                (self.id >> 32) % 10,
                (self.id & 0xFFFF_FFFF) / 100,
                (self.id & 0xFFFF_FFFF) % 100
            ),
        }
    }

    /// The identity of a rule `w` × `h` points at 10 pt (as [`Glyph::ident`] writes it, rounded as the figure package
    /// rounds: to 0.1 and 0.01 pt).
    pub fn rule_id(w: f64, h: f64) -> u64 {
        let tenths = format!("{:.1}", w.abs()).replace('.', "").parse::<u64>().unwrap_or(0);
        let hundredths = format!("{:.2}", h.abs()).replace('.', "").parse::<u64>().unwrap_or(0);
        (tenths.min(u32::MAX as u64) << 32) | hundredths.min(u32::MAX as u64)
    }

    /// Its outline, cut out of the merged `path`.
    pub fn outline(&self, path: &BezPath) -> BezPath {
        let els = path.elements();
        let (a, b) = (self.elems.start as usize, (self.elems.end as usize).min(els.len()));
        BezPath::from_vec(els.get(a..b).map(<[PathEl]>::to_vec).unwrap_or_default())
    }
}

/// The bounding box of `els` (empty: a zero rect at the origin).
pub fn bbox_of(els: &[PathEl]) -> Rect {
    if els.is_empty() {
        return Rect::ZERO;
    }
    BezPath::from_vec(els.to_vec()).bounding_box()
}

/// How many subpaths [`splinx_geom::PathData::from_bezpath`] makes of `els` (without building them): one per move,
/// and one for drawing that starts without a move. Outlines that each start with a move add up.
pub fn subpath_count(els: &[PathEl]) -> u32 {
    let mut n = 0u32;
    let mut open = false;
    for el in els {
        match el {
            PathEl::MoveTo(_) => {
                n += u32::from(open);
                open = true;
            }
            PathEl::ClosePath => {
                n += u32::from(open);
                open = false;
            }
            _ => open = true,
        }
    }
    n + u32::from(open)
}

/// The figure package's outline hash (`splinx.tex._glyph_id`): SHA-1 of the path data with its numbers taken out,
/// `|`, and the numbers rounded to 0.01 and joined by commas; the first 12 hex digits. `sha1` is the hex digest.
pub fn outline_id(d: &str, sha1: impl Fn(&[u8]) -> String) -> u64 {
    let mut shape = String::with_capacity(d.len() / 2);
    let mut nums: Vec<String> = vec![];
    let b = d.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match number_at(b, i) {
            Some(end) => {
                let v: f64 = d.get(i..end).and_then(|s| s.parse().ok()).unwrap_or(0.0);
                nums.push(format!("{v:.2}"));
                i = end;
            }
            None => {
                // Not a number here: keep the character (whole, for anything beyond ASCII).
                let ch = d.get(i..).and_then(|s| s.chars().next()).unwrap_or(' ');
                shape.push(ch);
                i += ch.len_utf8().max(1);
            }
        }
    }
    shape.push('|');
    shape.push_str(&nums.join(","));
    u64::from_str_radix(sha1(shape.as_bytes()).get(..12).unwrap_or("0"), 16).unwrap_or(0)
}

/// Where a number (the figure package's `NUM`: `[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?`) starting at `i` ends.
fn number_at(b: &[u8], i: usize) -> Option<usize> {
    let digit = |k: usize| b.get(k).is_some_and(u8::is_ascii_digit);
    let mut j = i;
    if matches!(b.get(j), Some(b'+' | b'-')) {
        j += 1;
    }
    let mut k = j;
    while digit(k) {
        k += 1;
    }
    let mut end = if b.get(k) == Some(&b'.') && digit(k + 1) {
        let mut e = k + 1;
        while digit(e) {
            e += 1;
        }
        e
    } else if k > j {
        if b.get(k) == Some(&b'.') { k + 1 } else { k }
    } else {
        return None;
    };
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let mut e = end + 1;
        if matches!(b.get(e), Some(b'+' | b'-')) {
            e += 1;
        }
        if digit(e) {
            while digit(e) {
                e += 1;
            }
            end = e;
        }
    }
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts(s: &str) -> Vec<&str> {
        let b = s.as_bytes();
        let mut out = vec![];
        let mut i = 0;
        while i < b.len() {
            match number_at(b, i) {
                Some(e) => {
                    out.push(&s[i..e]);
                    i = e;
                }
                None => i += 1,
            }
        }
        out
    }

    #[test]
    fn numbers_are_found_as_the_figure_package_finds_them() {
        // re.findall(NUM, ...) in clients/python/splinx/tex.py
        assert_eq!(starts("M 1.5 -2 L .25 3. C 1e3 -4.5E-2 +7 1.e2"), ["1.5", "-2", ".25", "3.", "1e3", "-4.5E-2", "+7", "1.e2"]);
        assert_eq!(starts("M-1-2"), ["-1", "-2"]);
        assert_eq!(starts("e-.x 2e"), ["2"]);
    }

    #[test]
    fn subpaths_are_counted_as_path_data_makes_them() {
        for d in [
            "M 0 0 L 1 0 L 1 1 Z M 2 0 L 3 0 Z",
            "M 0 0 L 1 1 M 2 2 M 3 3 L 4 4",
            "M 0 0 L 1 0 Z L 2 2 Z Z",
            "",
            "M 1 1",
            "M 0 0 Q 1 1 2 0 C 3 1 4 1 5 0 Z",
        ] {
            let p = BezPath::from_svg(d).unwrap();
            assert_eq!(subpath_count(p.elements()) as usize, splinx_geom::PathData::from_bezpath(&p).subpaths.len(), "{d}");
        }
    }

    #[test]
    fn rule_identities_round_like_the_figure_package() {
        let g = Glyph { kind: GlyphKind::Rule, elems: 0..5, id: Glyph::rule_id(12.34, 0.398), fill: 0, bbox: Rect::ZERO };
        assert_eq!(g.ident(), "rule:12.3x0.40");
        let g = Glyph { id: Glyph::rule_id(0.04, 1.0), ..g };
        assert_eq!(g.ident(), "rule:0.0x1.00");
    }
}
