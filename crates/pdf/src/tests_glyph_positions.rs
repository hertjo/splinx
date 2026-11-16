//! Real text lands where the layout put it: every glyph of an exported line, spaces included,
//! sits at the pen position the shaper gave it on the canvas (within 0.01 pt), in the font's own
//! space glyph (no substitute, no word spacing, no justification of the viewer's making).

use std::collections::HashMap;
use std::path::PathBuf;

use kurbo::Shape;
use serde_json::json;
use splinx_color::{Color, Paint};
use splinx_doc::{CharStyle, Document, Justify, Node, NodeKind, TextKind, TextObject};
use splinx_geom::{Affine, PathData, Point, Rect};
use splinx_text::FontDb;

use crate::*;

const PAGE_H: f64 = 300.0;
const TOLERANCE: f64 = 0.01;

const JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// The export of a page holding `t` alone, as real text, its content streams readable.
fn export_real_text(t: TextObject) -> Vec<u8> {
    let mut d = Document::new(400.0, PAGE_H);
    let l = d.layers[0].id;
    let n = Node::new(d.alloc_id(), NodeKind::Text(Box::new(t)));
    d.insert(Some(l), 0, n).unwrap();
    let settings: PdfSettings = serde_json::from_value(json!({"compression": {"compressText": false}, "advanced": {"outlineText": false}})).unwrap();
    let r = export_with_report(&d, &PdfOptions { settings, ..Default::default() }).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    r.bytes
}

/// A glyph of the exported PDF: its code (a CID: the subset's glyph), its origin on the page (PDF
/// space, y up) and the width the font's /W gives it (1/1000 of the font size).
#[derive(Debug)]
struct PdfGlyph {
    cid: u32,
    at: Point,
    width: f64,
}

/// The glyph widths of the one embedded CID font: its /W array (`c [w…]` and `c1 c2 w` forms).
fn cid_widths(pdf: &str) -> HashMap<u32, f64> {
    let at = pdf.find("/W[").or_else(|| pdf.find("/W [")).expect("a /W array");
    let body = &pdf[at + 2..];
    let mut depth = 0;
    let mut end = 0;
    for (i, c) in body.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
            _ => {}
        }
    }
    // Tokens, with the inner arrays' brackets as tokens of their own.
    let body = body[1..end].replace('[', " [ ").replace(']', " ] ");
    let toks: Vec<&str> = body.split_whitespace().collect();
    let mut out = HashMap::new();
    let mut i = 0;
    while i < toks.len() {
        let first: u32 = toks[i].parse().unwrap();
        if toks[i + 1] == "[" {
            let mut k = i + 2;
            let mut c = first;
            while toks[k] != "]" {
                out.insert(c, toks[k].parse().unwrap());
                c += 1;
                k += 1;
            }
            i = k + 1;
        } else {
            let last: u32 = toks[i + 1].parse().unwrap();
            let w: f64 = toks[i + 2].parse().unwrap();
            for c in first..=last {
                out.insert(c, w);
            }
            i += 3;
        }
    }
    out
}

/// The bytes of a PDF literal string's body, its escapes undone.
fn literal(s: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            out.push(s[i]);
            i += 1;
            continue;
        }
        i += 1;
        match s[i] {
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'0'..=b'7' => {
                let mut v = 0u32;
                let mut k = 0;
                while k < 3 && i < s.len() && (b'0'..=b'7').contains(&s[i]) {
                    v = v * 8 + u32::from(s[i] - b'0');
                    i += 1;
                    k += 1;
                }
                out.push(v as u8);
                continue;
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// Where a viewer draws each glyph of the page's one line of text: the content stream's `cm`s,
/// `Tf`, `Tm` and `TJ` read back, each glyph advanced by its /W width and the TJ adjustments.
/// Spacing operators (`Tc`, `Tw`, `Tz`, `Ts`) must not appear: they would move glyphs the layout
/// didn't.
fn pdf_glyphs(bytes: &[u8]) -> Vec<PdfGlyph> {
    // ASCII, byte for byte (binary streams' other bytes as `?`), so offsets index `bytes` too.
    let pdf: String = bytes.iter().map(|&b| if b.is_ascii() { b as char } else { '?' }).collect();
    let widths = cid_widths(&pdf);
    let start = pdf.find("\nBT ").expect("a text object") + 1;
    let before = &pdf[..start];
    let stream = &before[before.rfind("stream").unwrap() + 6..];
    let mut ctm = Affine::IDENTITY;
    let mut toks: Vec<&str> = vec![];
    for tok in stream.split_whitespace() {
        if tok == "cm" {
            let n: Vec<f64> = toks[toks.len() - 6..].iter().map(|t| t.parse().unwrap()).collect();
            ctm *= Affine::new([n[0], n[1], n[2], n[3], n[4], n[5]]);
        }
        toks.push(tok);
    }
    let end = start + pdf[start..].find("\nET").unwrap();
    let text = &bytes[start..end];
    let shown = &pdf[start..end];
    let ops: Vec<&str> = shown.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    for op in ["Tc", "Tw", "Tz", "Ts"] {
        assert!(!ops.contains(&op), "no {op}: {shown}");
    }
    assert_eq!(shown.matches("TJ").count(), 1, "one line, one TJ: {shown}");
    let operands = |op: &str, n: usize| -> Vec<f64> {
        let at = shown.find(op).unwrap();
        let mut v: Vec<f64> = shown[..at].split(|c: char| c.is_whitespace() || c == '/').rev().take(n).map(|t| t.parse().unwrap()).collect();
        v.reverse();
        v
    };
    let size = operands(" Tf", 1)[0];
    let m = operands(" Tm", 6);
    let tm = Affine::new([m[0], m[1], m[2], m[3], m[4], m[5]]);
    let mut out = vec![];
    let mut x = 0.0;
    let mut place = |cid: u32, x: &mut f64| {
        let width = widths[&cid];
        out.push(PdfGlyph { cid, at: ctm * tm * Point::new(*x, 0.0), width });
        *x += width / 1000.0 * size;
    };
    let mut i = text.iter().position(|&b| b == b'[').unwrap() + 1;
    while text[i] != b']' {
        match text[i] {
            b'(' => {
                let mut j = i + 1;
                let mut depth = 1;
                while depth > 0 {
                    match text[j] {
                        b'\\' => j += 1,
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                for pair in literal(&text[i + 1..j - 1]).chunks(2) {
                    place(u32::from(pair[0]) << 8 | u32::from(pair[1]), &mut x);
                }
                i = j;
            }
            b'<' => {
                let j = i + text[i..].iter().position(|&b| b == b'>').unwrap();
                let hex: String = String::from_utf8_lossy(&text[i + 1..j]).split_whitespace().collect();
                for k in (0..hex.len()).step_by(4) {
                    place(u32::from_str_radix(&hex[k..k + 4], 16).unwrap(), &mut x);
                }
                i = j + 1;
            }
            c if c == b'-' || c == b'.' || c.is_ascii_digit() => {
                let j = i + text[i..].iter().position(|b| !(b.is_ascii_digit() || *b == b'.' || *b == b'-')).unwrap();
                let adjust: f64 = std::str::from_utf8(&text[i..j]).unwrap().parse().unwrap();
                x -= adjust / 1000.0 * size;
                i = j;
            }
            _ => i += 1,
        }
    }
    out
}

/// The layout's glyphs of `t`: each one's character, pen position on the page (PDF space, y up)
/// and advance (pt).
fn layout_glyphs(t: &TextObject) -> Vec<(char, Point, f64)> {
    let text = t.plain_text();
    let lay = splinx_text::layout(FontDb::global(), t);
    lay.glyphs
        .iter()
        .map(|g| {
            let p = t.xf * (g.xf * Point::ZERO);
            (text[g.byte..].chars().next().unwrap(), Point::new(p.x, PAGE_H - p.y), g.advance)
        })
        .collect()
}

/// Exported as real text, `t`'s glyphs lie where the layout drew them, spaces included, and each
/// space is the font's own space glyph, as wide in the PDF as the shaper made it. → The largest
/// offset (pt).
fn assert_positions_match(t: &TextObject, what: &str) -> f64 {
    let want = layout_glyphs(t);
    let got = pdf_glyphs(&export_real_text(t.clone()));
    assert_eq!(got.len(), want.len(), "{what}: one PDF glyph per laid-out glyph, spaces too: {got:?}");
    let mut worst = 0.0f64;
    for (i, (g, (ch, at, _))) in got.iter().zip(&want).enumerate() {
        let off = (g.at - *at).hypot();
        worst = worst.max(off);
        assert!(off < TOLERANCE, "{what}: glyph {i} {ch:?} (cid {}) at {:?}, the layout has {at:?} ({off:.4} pt off)", g.cid, g.at);
    }
    let spaces: Vec<usize> = want.iter().enumerate().filter(|(_, w)| w.0 == ' ').map(|(i, _)| i).collect();
    assert!(!spaces.is_empty(), "{what}: has spaces");
    let st = t.first_style();
    if st.tracking == 0.0 && st.h_scale == 100.0 && t.para.justify != Justify::JustifyAll {
        for &i in &spaces {
            let pdf_space = got[i].width / 1000.0 * st.size;
            assert!((pdf_space - want[i].2).abs() < TOLERANCE, "{what}: space {i} is {pdf_space} pt wide in the PDF, {} pt in the layout", want[i].2);
        }
    }
    worst
}

fn style(family: &str, size: f64) -> CharStyle {
    CharStyle { font_family: family.into(), font_style: "Regular".into(), size, fill: Paint::solid(Color::BLACK), ..Default::default() }
}

#[test]
fn word_spaces_in_the_default_font_land_where_the_layout_put_them() {
    let t = TextObject::point(Point::new(20.0, 60.0), "Multi-Head Attention", style("Source Sans 3", 9.0));
    assert_positions_match(&t, "Source Sans 3");
    // Tracking, kerning pairs and a squeezed, turned frame: still the layout's positions.
    let mut t =
        TextObject::point(Point::new(40.0, 160.0), "AV Wave To You", CharStyle { tracking: 75.0, h_scale: 80.0, ..style("Source Sans 3", 18.0) });
    t.xf *= Affine::rotate(-0.3);
    assert_positions_match(&t, "Source Sans 3, tracked and turned");
}

#[test]
fn a_monospaced_fonts_wide_space_lands_where_the_layout_put_it() {
    // JetBrains Mono's space is 600/1000 em, nearly twice a proportional font's.
    let (family, _) = FontDb::global().add_font_named(JETBRAINS_MONO.to_vec()).unwrap();
    let t = TextObject::point(Point::new(20.0, 60.0), "let x = a + b;", style(&family, 11.0));
    assert_positions_match(&t, "JetBrains Mono");
}

#[test]
fn justified_word_spaces_land_where_the_layout_put_them() {
    // The layout widens a justified line's spaces; the PDF writes the widened positions.
    let mut t = TextObject::point(Point::ZERO, "Ink and paper", style("Source Serif 4", 12.0));
    t.kind = TextKind::Area { frame: PathData::from_bezpath(&Rect::new(0.0, 0.0, 160.0, 40.0).to_path(0.1)) };
    t.para.justify = Justify::JustifyAll;
    t.xf = Affine::translate((30.0, 40.0));
    let lay = layout_glyphs(&t);
    let span = lay.last().unwrap().1.x + lay.last().unwrap().2 - lay[0].1.x;
    assert!(span > 150.0, "justified to the frame: {span}");
    assert_positions_match(&t, "Source Serif 4, justified");
}

/// Latin Modern Sans (what TikZ labels are set in), from `$SPLINX_TEST_LM_FONT` or Tectonic's
/// bundle cache (macOS, Linux, Windows). It isn't committed; without it the test is skipped with a
/// note.
fn latin_modern_sans() -> Option<Vec<u8>> {
    if let Some(p) = std::env::var_os("SPLINX_TEST_LM_FONT") {
        return std::fs::read(p).ok();
    }
    let mut roots: Vec<PathBuf> = vec![];
    if let Some(h) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from) {
        roots.push(h.join("Library/Caches/Tectonic"));
        roots.push(h.join(".cache/Tectonic"));
    }
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME") {
        roots.push(PathBuf::from(x).join("Tectonic"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(l).join("TectonicProject").join("Tectonic"));
    }
    roots
        .iter()
        .filter_map(|r| std::fs::read_dir(r.join("bundles").join("data")).ok())
        .flat_map(|d| d.flatten())
        .find_map(|b| std::fs::read(b.path().join("lmsans9-regular.otf")).ok())
}

#[test]
fn latin_modern_word_spaces_land_where_the_layout_put_them() {
    let Some(bytes) = latin_modern_sans() else {
        eprintln!("skipped: no Latin Modern Sans in the TeX font cache (set SPLINX_TEST_LM_FONT)");
        return;
    };
    let (family, font_style) = FontDb::global().add_font_named(bytes).unwrap();
    let st = CharStyle { font_style, ..style(&family, 9.0) };
    for text in ["Multi-Head Attention", "Add & Norm", "Masked Multi-Head Attention"] {
        let worst = assert_positions_match(&TextObject::point(Point::new(20.0, 60.0), text, st.clone()), text);
        eprintln!("{family}: {text:?} largest glyph offset {worst:.5} pt");
    }
}
