//! Live equations: create, edit and re-typeset LaTeX that stays editable
//! ([`splinx_doc::equation`], [`crate::tex`]).
//!
//! An equation is a path of glyph outlines carrying its source. `equation.edit` with new source
//! typesets it again and swaps the outlines in place; a new size or anchor moves the outlines it
//! has without typesetting. `equation.preamble` changes the document's font and preamble and
//! typesets every equation again, as one undo step. Typesetting results come from the session's
//! [`crate::tex::Typesetter`]: the desktop app typesets in the background first (see
//! [`Session::tex_needs`]), so these commands never wait for LaTeX there.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::equation::{self, EqAnchor, EqBox, EqVAlign, Equation, TEX_FONTS, TexSettings};
use splinx_doc::{Appearance, Document, Node, NodeId, NodeKind};
use splinx_geom::{Affine, BezPath, PathData, Point};

use super::*;
use crate::tex::{TexKey, Typeset};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "equation.create",
            "Create Equation",
            [],
            None,
            "{latex: LaTeX in text mode (maths between $…$; bare maths such as x^2 + 1 is typeset as if between them), x, y, size?: pt (12), color?: the colour of glyphs the source leaves black (terms in {\\color{…}…} or \\textcolor keep theirs), anchor?: left|center|right (left), valign?: baseline|top|middle|bottom (baseline), preamble?: complete LaTeX preamble (\\documentclass…\\begin{document}; default: the document's), outlines?: {d, width, height, baseline}} a live equation with its anchor point at (x, y), typeset with LaTeX; outlines = the source already typeset at 10 pt (SVG path data, y down, the box's top-left at 0,0) → {id, bounds}",
            has_doc,
            create
        ),
        cmd!(
            "equation.edit",
            "Edit Equation",
            [],
            None,
            "{id?, latex?, size?, color?, anchor?, valign?, outlines?} change an equation (the selected one by default): new source typesets again with the preamble the equation has; size and anchor move its outlines; one undo step. No changes → equation.inspect",
            has_doc,
            edit
        ),
        cmd!(
            "equation.preamble",
            "Equation Settings",
            [],
            None,
            "{font?: latinModern|computerModern|libertinus|stix|times|palatino|euler, preamble?: extra preamble lines (macros, packages)} set the document's equation font and preamble and typeset every equation in the document again (one undo step; nothing changes when one fails). No params → the current settings → {font, preamble, head, fonts: [{id, label}], equations}",
            has_doc,
            preamble
        ),
        cmd!(
            query "equation.inspect",
            "Inspect Equation",
            [],
            None,
            "{id?} an equation (the selected one by default) → {id, latex, size, shownSize, color, colors: the colours the source gives terms (#RRGGBB), anchor, valign, preamble, usesDocumentPreamble, anchorPoint, bounds}",
            has_doc,
            inspect
        ),
        cmd!(query "equation.list", "List Equations", [], None, "{} every equation in the document → [{id, latex, size}]", has_doc, list),
        cmd!(
            query "equation.glyphs",
            "Equation Glyphs",
            [],
            None,
            "{id?, latex?, preamble?, spans?: bool} the glyph table of an equation (the selected one by default) or of any LaTeX source (typeset with the document's preamble unless one is given): one entry per glyph, rule or path in page order → {latex, width, height, baseline, glyphs: [{i, id: the figure package's identity (12 hex digits; rule:WxH; path:…), kind: glyph|rule|path, fill: #RRGGBB, bbox: {x, y, width, height}}]}, all in typeset space (points at 10 pt, y down, the box's top-left at 0,0). spans: also trace each glyph to the source (a second, colour-coded typeset): glyphs get atom; adds display (the source without \\cancel and \\morphid), coded (false: glyphs couldn't be traced, note says why), atoms: [{i, src: [start, end] bytes, text, role: ord|bin|rel|op|open|close|punct|frac|root|word, place: line|num|den|sup|sub|radicand|index, depth, parent, term, tag: the \\morphid name's index, cancel: which \\cancel{…} it is in (numbered) or null}], terms: [{i, row, side, sign, signAtom, atoms: [first, end], norm}], tags",
            has_doc,
            glyphs
        ),
        cmd!(
            query "equation.match",
            "Match Equations",
            [],
            None,
            "{a: LaTeX, b: LaTeX, preamble?, hints?: [{a: text of a, b: text of b, na?, nb?: which occurrence (1)}] parts that become each other (one side empty: the other fades), cancel?: [text of a] parts struck out (besides a's \\cancel{…}), copies?: bool (false; true: leftover glyphs pair with copies of the same symbol), force?: bool (morph even between different statements), stagger?, arc?, strikeColor?: how the step plays (as in equation.steps), sheet?: path of a PNG to write: the in-betweens at 0, ¼, ½, ¾ and 1, one under the other, frames?: [shares 0–1]: those in-betweens as outlines} which glyph of equation a becomes which glyph of b, as an equation step plays it → {pairs: [{a, b: glyph indices (null: none), aText, bText: their atoms' source, motion: move|morph|split|merge|fadeOut|fadeIn|cancel, reason: hint|tag|term|sign|order|symbol|fold|copy|none, arc: degrees, transposed, travel: arcs clear of the line, order: 0–1 start, group: cancel group}], counts: {motion: n}, carry: share of glyphs that keep their order or of variables both have, whichever is more, replace: shown as one statement replacing the other (carry under 0.5 without marks), advice, coded: [a, b] glyphs traced to the source, collisions: how often two solid glyphs of different terms overlap in 30 in-betweens (0 reads cleanly), firstCollisions: [{at, pairs}], frames: [{at, runs: [{d: SVG path data, opacity, color}]}] when frames: [shares 0–1] asks (typeset space, points at 10 pt, baseline at y = 0), sheet}",
            has_doc,
            match_eqs
        ),
    ]
}

/// The typeset result for `key`: remembered, else typeset now where blocking is allowed.
fn typeset(s: &Session, key: &TexKey, cmd: &str) -> Result<Arc<Typeset>> {
    let r = match s.typesetter.cached(key) {
        Some(r) => r,
        None if s.tex_blocking => s.typesetter.typeset(key),
        None => return Err(bad(cmd, format!("`{}` is still being typeset: try again in a moment", short(&key.latex)))),
    };
    r.map_err(|e| EngineError::Other(format!("LaTeX can't typeset `{}`: {e}", short(&key.latex))))
}

/// A source shortened for messages.
fn short(latex: &str) -> String {
    let s: String = latex.chars().take(60).collect();
    if s.len() < latex.len() { format!("{s}…") } else { s }
}

fn latex_param(p: &Value, cmd: &str) -> Result<Option<String>> {
    let Some(v) = p.get("latex") else { return Ok(None) };
    let s = v.as_str().ok_or_else(|| bad(cmd, "`latex` must be a string"))?;
    if s.trim().is_empty() {
        return Err(bad(cmd, "an equation needs LaTeX source"));
    }
    if s.len() > equation::MAX_LATEX {
        return Err(bad(cmd, format!("`latex` is longer than {} bytes", equation::MAX_LATEX)));
    }
    Ok(Some(s.to_string()))
}

fn size_param(p: &Value, cmd: &str) -> Result<Option<f64>> {
    let Some(v) = p.get("size") else { return Ok(None) };
    let s = v.as_f64().ok_or_else(|| bad(cmd, "`size` must be a number"))?;
    if !(equation::MIN_SIZE..=equation::MAX_SIZE).contains(&s) {
        return Err(bad(cmd, format!("`size` must be {}–{} pt", equation::MIN_SIZE, equation::MAX_SIZE)));
    }
    Ok(Some(s))
}

fn anchor_params(p: &Value, cmd: &str) -> Result<(Option<EqAnchor>, Option<EqVAlign>)> {
    let a = match p.get("anchor") {
        None => None,
        Some(v) => Some(v.as_str().and_then(EqAnchor::parse).ok_or_else(|| bad(cmd, "`anchor` is left, center or right"))?),
    };
    let v = match p.get("valign") {
        None => None,
        Some(v) => Some(v.as_str().and_then(EqVAlign::parse).ok_or_else(|| bad(cmd, "`valign` is baseline, top, middle or bottom"))?),
    };
    Ok((a, v))
}

fn color_param(p: &Value, cmd: &str) -> Result<Option<Color>> {
    match p.get("color") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => color_value(v).map(Some).ok_or_else(|| bad(cmd, "unknown `color`")),
    }
}

/// `outlines {d, width, height, baseline}`: source a caller typeset itself (the figure package).
fn outlines_param(p: &Value, cmd: &str) -> Result<Option<Typeset>> {
    let Some(o) = p.get("outlines").filter(|o| !o.is_null()) else { return Ok(None) };
    let num = |k: &str| o.get(k).and_then(Value::as_f64).filter(|v| v.is_finite() && *v >= 0.0 && *v < 1e6);
    let (Some(width), Some(height), Some(baseline)) = (num("width"), num("height"), num("baseline")) else {
        return Err(bad(cmd, "`outlines` needs numbers width, height and baseline"));
    };
    let d = o.get("d").and_then(Value::as_str).ok_or_else(|| bad(cmd, "`outlines` needs path data `d`"))?;
    let path = if d.trim().is_empty() { BezPath::new() } else { BezPath::from_svg(d).map_err(|e| bad(cmd, format!("`outlines.d`: {e}")))? };
    let finite =
        path.elements().iter().all(|e| e.end_point().is_none_or(|q| q.x.is_finite() && q.y.is_finite() && q.x.abs() < 1e6 && q.y.abs() < 1e6));
    if !finite {
        return Err(bad(cmd, "`outlines.d` has coordinates out of range"));
    }
    Ok(Some(Typeset { path, bx: EqBox { width, height, baseline }, glyphs: vec![] }))
}

fn check_head(head: &str, cmd: &str) -> Result<()> {
    if head.len() > equation::MAX_PREAMBLE {
        return Err(bad(cmd, format!("the preamble is longer than {} bytes", equation::MAX_PREAMBLE)));
    }
    if !head.contains("\\documentclass") || !head.contains("\\begin{document}") {
        return Err(bad(cmd, "`preamble` must be a complete preamble, \\documentclass up to \\begin{document}"));
    }
    Ok(())
}

/// The outlines of `t` placed for `eq`, and `eq`'s colour runs read from `t`'s glyph table
/// ([`Equation::colours`]).
fn outlines(eq: &mut Equation, t: &Typeset) -> PathData {
    let path = PathData::from_bezpath(&t.path).transformed(eq.placement());
    (eq.colours, eq.subpaths) = colours(t, &path);
    path
}

/// The colour runs of `t`'s glyphs in subpaths of `path` (its outlines) and how many subpaths that is: none when
/// no glyph is coloured, or when the glyphs don't add up to the path's subpaths.
fn colours(t: &Typeset, path: &PathData) -> (Vec<equation::EqColour>, u32) {
    let total = u32::try_from(path.subpaths.len()).unwrap_or(u32::MAX);
    if t.glyphs.iter().all(|g| g.fill == 0) {
        return (vec![], 0);
    }
    let els = t.path.elements();
    let counts: Vec<(u32, u32)> = t
        .glyphs
        .iter()
        .map(|g| {
            let r = (g.elems.start as usize).min(els.len())..(g.elems.end as usize).min(els.len());
            let n = PathData::from_bezpath(&BezPath::from_vec(els[r].to_vec())).subpaths.len();
            (u32::try_from(n).unwrap_or(u32::MAX), g.fill)
        })
        .collect();
    if counts.iter().map(|c| c.0 as u64).sum::<u64>() != u64::from(total) {
        return (vec![], 0);
    }
    (equation::colour_runs(counts), total)
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.create";
    let latex = latex_param(p, C)?.ok_or_else(|| bad(C, "missing `latex`"))?;
    let (x, y) = (f64_req(p, "x", C)?, f64_req(p, "y", C)?);
    if !(x.is_finite() && y.is_finite() && x.abs() < 1e7 && y.abs() < 1e7) {
        return Err(bad(C, "`x` and `y` must be finite"));
    }
    let size = size_param(p, C)?.unwrap_or(12.0);
    let (anchor, valign) = anchor_params(p, C)?;
    let color = color_param(p, C)?.unwrap_or(Color::BLACK);
    let head = match str_param(p, "preamble") {
        Some(h) => h.to_string(),
        None => s.doc()?.doc.tex.head(),
    };
    check_head(&head, C)?;
    let t = match outlines_param(p, C)? {
        Some(t) => Arc::new(t),
        None => typeset(s, &TexKey::new(head.clone(), latex.clone()), C)?,
    };
    let mut eq = Equation {
        latex,
        size,
        anchor: anchor.unwrap_or_default(),
        valign: valign.unwrap_or_default(),
        preamble: head,
        bx: t.bx,
        xf: Affine::translate((x, y)),
        colours: vec![],
        subpaths: 0,
    };
    let path = outlines(&mut eq, &t);
    let parent = s.doc()?.insertion_parent();
    let id = s.edit("Equation", |d, sel| {
        let id = d.alloc_id();
        let mut n = Node::path(id, path, Appearance::basic(Paint::solid(color), Paint::None, 0.0));
        n.equation = Some(Box::new(eq));
        d.insert(parent, usize::MAX, n)?;
        sel.set([id]);
        Ok(id)
    })?;
    let bounds = s.doc()?.doc.node(id).and_then(Node::geometric_bounds);
    Ok(json!({ "id": id.0, "bounds": bounds.map(|r| json!({"x": r.x0, "y": r.y0, "width": r.width(), "height": r.height()})) }))
}

/// The equation `id` names, else the selected one (or the one a selected object is inside).
pub(crate) fn target_id(s: &Session, p: &Value, cmd: &str) -> Result<NodeId> {
    target(s, p, cmd)
}

fn target(s: &Session, p: &Value, cmd: &str) -> Result<NodeId> {
    let st = s.doc()?;
    if let Some(id) = id_param(p, "id") {
        return match st.doc.node(id) {
            Some(n) if n.equation.is_some() => Ok(id),
            Some(_) => Err(bad(cmd, format!("{id} isn't an equation"))),
            None => Err(EngineError::NoNode(id)),
        };
    }
    let eqs: Vec<NodeId> = st.selection.objects.iter().copied().filter(|id| st.doc.node(*id).is_some_and(|n| n.equation.is_some())).collect();
    match eqs[..] {
        [one] => Ok(one),
        [] => Err(bad(cmd, "select an equation")),
        _ => Err(bad(cmd, "select one equation")),
    }
}

fn equation_of(d: &Document, id: NodeId) -> Result<Equation> {
    d.node(id).and_then(|n| n.equation.as_deref().cloned()).ok_or(EngineError::NoNode(id))
}

fn edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.edit";
    let id = target(s, p, C)?;
    let old = equation_of(&s.doc()?.doc, id)?;
    let latex = latex_param(p, C)?;
    let size = size_param(p, C)?;
    let (anchor, valign) = anchor_params(p, C)?;
    let color = color_param(p, C)?;
    let given = outlines_param(p, C)?;
    if latex.is_none() && size.is_none() && anchor.is_none() && valign.is_none() && color.is_none() && given.is_none() {
        return inspect(s, &json!({ "id": id.0 }));
    }
    let mut eq = old.clone();
    eq.size = size.unwrap_or(old.size);
    eq.anchor = anchor.unwrap_or(old.anchor);
    eq.valign = valign.unwrap_or(old.valign);
    // New source (or outlines given): typeset again. Else move the outlines it has.
    let new_source = latex.as_ref().is_some_and(|l| *l != old.latex) || given.is_some();
    let fresh = if new_source {
        eq.latex = latex.unwrap_or_else(|| old.latex.clone());
        let t = match given {
            Some(t) => Arc::new(t),
            None => typeset(s, &TexKey::new(eq.preamble.clone(), eq.latex.clone()), C)?,
        };
        eq.bx = t.bx;
        Some(t)
    } else {
        None
    };
    let label = if new_source { "Edit Equation" } else { "Equation Options" };
    s.edit(label, |d, _| {
        let n = d.node_mut(id).ok_or(EngineError::NoNode(id))?;
        if let NodeKind::Path { path, .. } = &mut n.kind {
            match &fresh {
                Some(t) => *path = outlines(&mut eq, t),
                None => {
                    let inv = old.placement();
                    if inv.determinant().abs() < 1e-18 {
                        return Err(bad(C, "the equation is squashed flat: it can't be resized"));
                    }
                    *path = path.transformed(eq.placement() * inv.inverse());
                }
            }
        }
        if let Some(c) = color {
            n.appearance.set_fill(Paint::solid(c));
        }
        n.equation = Some(Box::new(eq));
        Ok(())
    })?;
    inspect(s, &json!({ "id": id.0 }))
}

/// Every equation in the document (ids and copies of their specs), in paint order.
pub(crate) fn equations(d: &Document) -> Vec<(NodeId, Equation)> {
    let mut out = vec![];
    d.walk(|n| {
        if let (Some(e), NodeKind::Path { .. }) = (&n.equation, &n.kind) {
            out.push((n.id, (**e).clone()));
        }
    });
    out
}

/// The settings `p` asks for, from the document's: `None` when it asks for nothing.
fn settings_param(d: &Document, p: &Value, cmd: &str) -> Result<Option<TexSettings>> {
    let font = match p.get("font") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let id = v.as_str().ok_or_else(|| bad(cmd, "`font` must be a string"))?;
            let f = equation::tex_font(id)
                .ok_or_else(|| bad(cmd, format!("unknown font `{id}` (known: {})", TEX_FONTS.iter().map(|f| f.id).collect::<Vec<_>>().join(", "))))?;
            Some(f.id.to_string())
        }
    };
    let pre = match p.get("preamble") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().ok_or_else(|| bad(cmd, "`preamble` must be a string"))?.to_string()),
    };
    if font.is_none() && pre.is_none() {
        return Ok(None);
    }
    let mut t = d.tex.clone();
    if let Some(f) = font {
        t.font = f;
    }
    if let Some(pr) = pre {
        t.preamble = pr;
    }
    check_head(&t.head(), cmd)?;
    if t.preamble.contains("\\begin{document}") {
        return Err(bad(cmd, "the preamble holds the lines before \\begin{document} only"));
    }
    Ok(Some(t))
}

fn settings_json(d: &Document) -> Value {
    json!({
        "font": d.tex.font,
        "preamble": d.tex.preamble,
        "head": d.tex.head(),
        "fonts": TEX_FONTS.iter().map(|f| json!({"id": f.id, "label": f.label})).collect::<Vec<_>>(),
        "equations": equations(d).len(),
    })
}

fn preamble(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.preamble";
    let Some(settings) = settings_param(&s.doc()?.doc, p, C)? else { return Ok(settings_json(&s.doc()?.doc)) };
    let head = settings.head();
    let mut fresh = vec![];
    for (id, eq) in equations(&s.doc()?.doc) {
        let t = typeset(s, &TexKey::new(head.clone(), eq.latex.clone()), C)
            .map_err(|e| EngineError::Other(format!("not applied: an equation doesn't typeset with these settings. {e}")))?;
        fresh.push((id, eq, t));
    }
    s.edit("Equation Settings", |d, _| {
        d.tex = settings;
        for (id, mut eq, t) in fresh {
            eq.preamble = head.clone();
            eq.bx = t.bx;
            let path = outlines(&mut eq, &t);
            if let Some(n) = d.node_mut(id) {
                if let NodeKind::Path { path: p, .. } = &mut n.kind {
                    *p = path;
                }
                n.equation = Some(Box::new(eq));
            }
        }
        Ok(())
    })?;
    Ok(settings_json(&s.doc()?.doc))
}

/// An equation as `equation.inspect` reports it.
pub fn equation_json(n: &Node, doc_head: &str) -> Option<Value> {
    let e = n.equation.as_deref()?;
    let b = n.geometric_bounds();
    let a = e.anchor_point();
    Some(json!({
        "id": n.id.0,
        "latex": e.latex,
        "size": e.size,
        "shownSize": e.shown_size(),
        "color": n.appearance.fill_paint().label(),
        "colors": e.colours.iter().map(|c| format!("#{:06X}", c.rgb)).collect::<Vec<_>>(),
        "anchor": e.anchor.id(),
        "valign": e.valign.id(),
        "preamble": e.preamble,
        "usesDocumentPreamble": e.preamble == doc_head,
        "anchorPoint": [a.x, a.y],
        "bounds": b.map(|r| json!({"x": r.x0, "y": r.y0, "width": r.width(), "height": r.height()})),
    }))
}

fn inspect(s: &mut Session, p: &Value) -> Result<Value> {
    let id = target(s, p, "equation.inspect")?;
    let d = &s.doc()?.doc;
    let n = d.node(id).ok_or(EngineError::NoNode(id))?;
    equation_json(n, &d.tex.head()).ok_or(EngineError::NoNode(id))
}

/// The source `equation.glyphs` asks about: `latex` (with `preamble` or the document's), else an equation's own.
fn glyphs_key(s: &Session, p: &Value, cmd: &str) -> Result<TexKey> {
    if let Some(latex) = latex_param(p, cmd)? {
        let head = match str_param(p, "preamble") {
            Some(h) => h.to_string(),
            None => s.doc()?.doc.tex.head(),
        };
        check_head(&head, cmd)?;
        return Ok(TexKey::new(head, latex));
    }
    let eq = equation_of(&s.doc()?.doc, target(s, p, cmd)?)?;
    Ok(TexKey::new(eq.preamble, eq.latex))
}

/// `latex` typeset with its structure ([`crate::tex::Spanned`]): remembered, else typeset now where blocking is allowed.
fn spanned(s: &Session, key: &TexKey, cmd: &str) -> Result<splinx_doc::eqmorph::Spanned> {
    let r = match s.typesetter.spanned_cached(&key.head, &key.latex) {
        Some(r) => r,
        None if s.tex_blocking => s.typesetter.spanned(&key.head, &key.latex),
        None => return Err(bad(cmd, format!("`{}` is still being typeset: try again in a moment", short(&key.latex)))),
    };
    r.map_err(|e| EngineError::Other(format!("LaTeX can't typeset `{}`: {e}", short(&key.latex))))
}

fn rect_json(r: splinx_geom::Rect) -> Value {
    json!({"x": r.x0, "y": r.y0, "width": r.width(), "height": r.height()})
}

fn glyph_json(i: usize, g: &splinx_doc::eqmorph::Glyph) -> Value {
    json!({"i": i, "id": g.ident(), "kind": g.kind.id(), "fill": format!("#{:06X}", g.fill), "bbox": rect_json(g.bbox)})
}

fn glyphs(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.glyphs";
    let key = glyphs_key(s, p, C)?;
    if !bool_or(p, "spans", false) {
        let t = typeset(s, &key, C)?;
        let list: Vec<Value> = t.glyphs.iter().enumerate().map(|(i, g)| glyph_json(i, g)).collect();
        return Ok(json!({"latex": key.latex, "width": t.bx.width, "height": t.bx.height, "baseline": t.bx.baseline, "glyphs": list}));
    }
    let sp = spanned(s, &key, C)?;
    let ps = &sp.parsed;
    let text = |r: &std::ops::Range<u32>| key.latex.get(r.start as usize..r.end as usize).unwrap_or_default().to_string();
    let list: Vec<Value> = sp
        .glyphs
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let mut v = glyph_json(i, g);
            v["atom"] = json!(sp.atom_of.get(i).copied().flatten());
            v
        })
        .collect();
    let atoms: Vec<Value> = ps
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| {
            json!({"i": i, "src": [a.src.start, a.src.end], "text": text(&a.src), "role": a.role.id(), "place": a.place.id(), "depth": a.depth,
                   "parent": a.parent, "term": a.term, "tag": a.tag, "cancel": a.cancel})
        })
        .collect();
    let terms: Vec<Value> = ps
        .terms
        .iter()
        .enumerate()
        .map(|(i, t)| json!({"i": i, "row": t.row, "side": t.side, "sign": t.sign, "signAtom": t.sign_atom, "atoms": [t.atoms.start, t.atoms.end], "norm": t.norm}))
        .collect();
    Ok(json!({"latex": key.latex, "display": ps.display, "width": sp.bx.width, "height": sp.bx.height, "baseline": sp.bx.baseline,
              "coded": sp.coded, "note": sp.note, "glyphs": list, "atoms": atoms, "terms": terms, "tags": ps.tags}))
}

/// `p[key]`: a list of strings.
pub(crate) fn strings_param(p: &Value, key: &str, cmd: &str) -> Result<Vec<String>> {
    strings(p, key, cmd)
}

fn strings(p: &Value, key: &str, cmd: &str) -> Result<Vec<String>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(v)) if v.len() <= 256 => {
            v.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(|| bad(cmd, format!("`{key}` holds strings")))).collect()
        }
        Some(_) => Err(bad(cmd, format!("`{key}` must be a list of up to 256 strings"))),
    }
}

/// `hints: [{a, b}]`.
pub(crate) fn hints_param(p: &Value, cmd: &str) -> Result<Vec<splinx_doc::eqmorph::correspond::Hint>> {
    match p.get("hints") {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(v)) if v.len() <= 256 => v
            .iter()
            .map(|h| {
                let n = |k: &str| -> Result<Option<u32>> {
                    match h.get(k) {
                        None | Some(Value::Null) => Ok(None),
                        Some(v) => v
                            .as_u64()
                            .filter(|n| (1..=10_000).contains(n))
                            .map(|n| Some(n as u32))
                            .ok_or_else(|| bad(cmd, format!("a hint's `{k}` is which occurrence: 1, 2, …"))),
                    }
                };
                match (h.get("a").and_then(Value::as_str), h.get("b").and_then(Value::as_str)) {
                    (Some(a), Some(b)) if !(a.is_empty() && b.is_empty()) => {
                        Ok(splinx_doc::eqmorph::correspond::Hint { a: a.into(), b: b.into(), na: n("na")?, nb: n("nb")? })
                    }
                    _ => Err(bad(cmd, "each hint is {a: text of the first source, b: text of the second, na?, nb?: which occurrence} (one side empty: the other fades)")),
                }
            })
            .collect(),
        Some(_) => Err(bad(cmd, "`hints` must be a list of up to 256 {a, b}")),
    }
}

/// The two sources of `equation.match` and their preamble.
fn match_keys(s: &Session, p: &Value, cmd: &str) -> Result<(String, String, String)> {
    let get = |k: &str| -> Result<String> {
        let v = p.get(k).and_then(Value::as_str).ok_or_else(|| bad(cmd, format!("`{k}` (LaTeX) is required")))?;
        if v.trim().is_empty() || v.len() > equation::MAX_LATEX {
            return Err(bad(cmd, format!("`{k}` must be LaTeX of 1 to {} bytes", equation::MAX_LATEX)));
        }
        Ok(v.to_string())
    };
    let head = match str_param(p, "preamble") {
        Some(h) => h.to_string(),
        None => s.doc()?.doc.tex.head(),
    };
    check_head(&head, cmd)?;
    Ok((head, get("a")?, get("b")?))
}

fn match_eqs(s: &mut Session, p: &Value) -> Result<Value> {
    use splinx_doc::eqmorph::correspond::{MatchOptions, correspond};
    const C: &str = "equation.match";
    let (head, la, lb) = match_keys(s, p, C)?;
    let hints = hints_param(p, C)?;
    let cancel = strings(p, "cancel", C)?;
    let a = spanned(s, &TexKey::new(head.clone(), la), C)?;
    let b = spanned(s, &TexKey::new(head, lb), C)?;
    let o = MatchOptions { hints: &hints, cancel: &cancel, copies: bool_or(p, "copies", false), force: bool_or(p, "force", false), replace: false };
    let c = correspond(&a, &b, &o);
    // how the step plays (for collisions, frames and the sheet): the step options that shape it
    let opts = super::eqsteps::options(p, C, splinx_doc::eqmorph::steps::StepOptions::default())?;
    let po = opts.pose_options();
    let text = |e: &splinx_doc::eqmorph::Spanned, g: Option<u32>| g.and_then(|g| e.atom(g as usize)).map(|at| e.text(at).to_string());
    let pairs: Vec<Value> = c
        .pairs
        .iter()
        .map(|q| {
            json!({"a": q.a, "b": q.b, "aText": text(&a, q.a), "bText": text(&b, q.b), "motion": q.motion.id(), "reason": q.reason.id(),
                   "arc": (q.arc * 10.0).round() / 10.0, "transposed": q.transposed, "travel": q.travel, "order": (q.order * 1000.0).round() / 1000.0, "group": q.group})
        })
        .collect();
    let mut counts = serde_json::Map::new();
    for (m, n) in c.counts() {
        counts.insert(m.id().to_string(), json!(n));
    }
    // glyphs of different terms that run into each other on the way (30 in-betweens, at 10 pt)
    let (xa, xb) = splinx_doc::eqmorph::pose::aligned(&a, &b);
    let hits = splinx_doc::eqmorph::pose::collisions(&a, &b, &c, xa, xb, &po, 30);
    let collisions: Vec<Value> = hits.iter().take(8).map(|(s, i, j)| json!({"at": (s * 100.0).round() / 100.0, "pairs": [i, j]})).collect();
    let mut out = json!({"pairs": pairs, "counts": counts, "carry": c.carry, "replace": c.replace, "advice": c.advice, "coded": [a.coded, b.coded],
                         "collisions": hits.len(), "firstCollisions": collisions});
    // in-betweens as outlines (typeset space: points at 10 pt, the baseline at y = 0), for figures and checks
    if let Some(Value::Array(shares)) = p.get("frames") {
        if shares.len() > 64 {
            return Err(bad(C, "`frames` holds up to 64 shares"));
        }
        let mut frames = vec![];
        for v in shares {
            let u = v.as_f64().filter(|u| (0.0..=1.0).contains(u)).ok_or_else(|| bad(C, "`frames` holds shares 0–1"))?;
            let runs = splinx_doc::eqmorph::pose::pose(&a, &b, &c, u, xa, xb, &po);
            let runs: Vec<Value> = runs
                .iter()
                .map(|r| json!({"d": r.path.to_svg(), "opacity": (r.opacity * 1000.0).round() / 1000.0, "pair": r.pair, "color": r.color.map(|c| format!("#{c:06X}"))}))
                .collect();
            frames.push(json!({"at": u, "runs": runs}));
        }
        out["frames"] = json!(frames);
    }
    if let Some(path) = str_param(p, "sheet") {
        let png = contact_sheet(&a, &b, &c, &po)?;
        std::fs::write(path, png).map_err(|e| bad(C, format!("{path}: {e}")))?;
        out["sheet"] = json!(path);
    }
    Ok(out)
}

/// The in-betweens of a step at 0, ¼, ½, ¾ and 1, one under the other at 30 pt, as a PNG.
fn contact_sheet(
    a: &splinx_doc::eqmorph::Spanned,
    b: &splinx_doc::eqmorph::Spanned,
    c: &splinx_doc::eqmorph::correspond::Correspondence,
    po: &splinx_doc::eqmorph::pose::PoseOptions,
) -> Result<Vec<u8>> {
    use splinx_doc::eqmorph::pose::{banded, pose};
    const K: f64 = 3.0;
    const M: f64 = 24.0;
    let (_, xb0) = splinx_doc::eqmorph::pose::aligned(a, b);
    let w = (a.bx.width.max(b.bx.width) + xb0.as_coeffs()[4].abs()) * K + 2.0 * M;
    // room for glyphs travelling over and under the line
    let row = (a.bx.height.max(b.bx.height) + 2.0 * splinx_doc::eqmorph::correspond::CLEAR * 10.0) * K + M;
    let mut doc = Document::new(w.max(60.0), row * 5.0 + M);
    let layer = doc.default_layer();
    const INK: u32 = 0x16143C;
    let ink = Paint::solid(Color::rgb8(0x16, 0x14, 0x3C));
    // glyphs the sources colour turn from or into the ink
    let po = &splinx_doc::eqmorph::pose::PoseOptions { base: Some(INK), ..*po };
    for (k, u) in [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let base = M + row * k as f64 + (a.bx.baseline.max(b.bx.baseline) + splinx_doc::eqmorph::correspond::CLEAR * 10.0) * K;
        let (xa, xb) = splinx_doc::eqmorph::pose::aligned(a, b);
        // room on the left for a step whose relation moves right
        let shift = -(xb.as_coeffs()[4].min(0.0));
        let page = Affine::translate((M, base)) * Affine::scale(K) * Affine::translate((shift, 0.0));
        for r in banded(pose(a, b, c, u, page * xa, page * xb, po), 32) {
            let id = doc.alloc_id();
            let paint = match r.color {
                Some(c) => {
                    let ch = |v: u32| ((v & 0xFF) as f32) / 255.0;
                    Paint::solid(Color::rgb(ch(c >> 16), ch(c >> 8), ch(c)))
                }
                None => ink.clone(),
            };
            let mut n = Node::path(id, PathData::from_bezpath(&r.path), Appearance::basic(paint, Paint::None, 0.0));
            n.opacity = r.opacity as f32;
            doc.insert(layer, usize::MAX, n).map_err(|e| EngineError::Other(format!("contact sheet: {e:?}")))?;
        }
    }
    super::fileio::encode(&doc, "png", &json!({"scale": 2.0, "background": "white"}))
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    Ok(Value::Array(equations(&s.doc()?.doc).into_iter().map(|(id, e)| json!({"id": id.0, "latex": e.latex, "size": e.size})).collect()))
}

impl Session {
    /// The typesetting a command would wait for: the sources it would typeset that aren't known
    /// yet. The desktop app typesets these in the background before it runs the command, so
    /// the command finds them ready (`tex_blocking` off). Empty for other commands, and when the
    /// params are wrong (the command then reports the error itself).
    pub fn tex_needs(&self, command: &str, p: &Value) -> Vec<crate::tex::TexKey> {
        self.tex_needs_with(command, p, None)
    }

    /// [`Session::tex_needs`] as if the document's preamble were `head` (a batch that set it
    /// earlier).
    pub fn tex_needs_with(&self, command: &str, p: &Value, head: Option<&str>) -> Vec<crate::tex::TexKey> {
        let Some(st) = self.active() else { return vec![] };
        let d = &st.doc;
        let doc_head = || head.map_or_else(|| d.tex.head(), str::to_string);
        let keys: Vec<TexKey> = match command {
            "equation.create" if p.get("outlines").is_none_or(Value::is_null) => {
                let Ok(Some(latex)) = latex_param(p, command) else { return vec![] };
                let head = str_param(p, "preamble").map_or_else(doc_head, str::to_string);
                vec![TexKey::new(head, latex)]
            }
            "equation.edit" if p.get("outlines").is_none_or(Value::is_null) => {
                let (Ok(Some(latex)), Ok(id)) = (latex_param(p, command), target(self, p, command)) else { return vec![] };
                let Ok(eq) = equation_of(d, id) else { return vec![] };
                if eq.latex == latex {
                    return vec![];
                }
                vec![TexKey::new(eq.preamble, latex)]
            }
            "equation.glyphs" => match glyphs_key(self, p, command) {
                Ok(k) if bool_or(p, "spans", false) => {
                    let (display, coded, _) = crate::tex::span_keys(&k.head, &k.latex);
                    std::iter::once(display).chain(coded).collect()
                }
                Ok(k) => vec![k],
                Err(_) => return vec![],
            },
            "equation.match" => match match_keys(self, p, command) {
                Ok((head, a, b)) => [a, b]
                    .iter()
                    .flat_map(|l| {
                        let (display, coded, _) = crate::tex::span_keys(&head, l);
                        std::iter::once(display).chain(coded)
                    })
                    .collect(),
                Err(_) => return vec![],
            },
            "equation.preamble" => {
                let Ok(Some(t)) = settings_param(d, p, command) else { return vec![] };
                let head = t.head();
                equations(d).into_iter().map(|(_, e)| TexKey::new(head.clone(), e.latex)).collect()
            }
            _ => vec![],
        };
        let mut out: Vec<TexKey> = vec![];
        for k in keys {
            if self.typesetter.cached(&k).is_none() && !out.contains(&k) {
                out.push(k);
            }
        }
        out
    }

    /// The document preamble after `equation.preamble` with `p` (for [`Session::tex_needs_with`]
    /// over a batch).
    pub fn tex_head_after(&self, p: &Value) -> Option<String> {
        let d = &self.active()?.doc;
        settings_param(d, p, "equation.preamble").ok().flatten().map(|t| t.head())
    }
}

/// The anchor point of an equation, for callers placing editors next to it.
pub fn anchor_point(n: &Node) -> Option<Point> {
    n.equation.as_ref().map(|e| e.anchor_point())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tex::Typesetter;
    use crate::tex::tests::FakeRunner;

    fn session() -> (Session, Arc<FakeRunner>) {
        let fake = FakeRunner::new();
        let mut s = Session::new();
        s.typesetter = Arc::new(Typesetter::new(Some(fake.clone())));
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        (s, fake)
    }

    fn eq(s: &Session, id: u64) -> Value {
        s.doc().unwrap().doc.node(NodeId(id)).and_then(|n| equation_json(n, "")).unwrap()
    }

    fn bounds(s: &Session, id: u64) -> splinx_geom::Rect {
        s.doc().unwrap().doc.node(NodeId(id)).unwrap().geometric_bounds().unwrap()
    }

    #[test]
    fn glyphs_lists_the_glyph_table() {
        let (mut s, _) = session();
        let id = s.execute("equation.create", &json!({"latex": "$abc$", "x": 10, "y": 10})).unwrap()["id"].as_u64().unwrap();
        // The fake typesetter sets one 4 × 6 glyph per character, 5 pt apart.
        let r = s.execute("equation.glyphs", &json!({"id": id})).unwrap();
        let g = r["glyphs"].as_array().unwrap();
        assert_eq!(g.len(), 5);
        assert_eq!(g[1]["kind"], "glyph");
        assert_eq!(g[1]["fill"], "#000000");
        assert_eq!(g[1]["bbox"]["x"], 5.0);
        assert_eq!(g[0]["id"], g[1]["id"], "the same outline, the same identity");
        assert_eq!(g[0]["id"].as_str().unwrap().len(), 12);
        // Any source, without an equation in the document.
        let r = s.execute("equation.glyphs", &json!({"latex": "$ab$"})).unwrap();
        assert_eq!(r["glyphs"].as_array().unwrap().len(), 4);
        assert!(s.execute("equation.glyphs", &json!({"latex": "$\\bad$"})).is_err());
        assert!(s.execute("equation.glyphs", &json!({"latex": "$x$", "preamble": "nope"})).is_err());
        assert!(s.tex_needs("equation.glyphs", &json!({"latex": "$new$"})).len() == 1);
        // With spans: the structure, and both pages typeset in the background first.
        assert_eq!(s.tex_needs("equation.glyphs", &json!({"latex": "2x + 3 = 7", "spans": true})).len(), 2);
        let r = s.execute("equation.glyphs", &json!({"latex": "2x + 3 = 7", "spans": true})).unwrap();
        let atoms = r["atoms"].as_array().unwrap();
        assert_eq!(atoms.len(), 6);
        assert_eq!(atoms[4]["role"], "rel");
        assert_eq!(atoms[3]["text"], "3");
        assert_eq!(r["terms"][1]["norm"], "3");
        assert_eq!(r["terms"][2]["side"], 1);
        assert_eq!(r["display"], "2x + 3 = 7");
        // the fake typesetter can't colour glyphs: untraced, and said so
        assert_eq!(r["coded"], false);
        assert!(r["note"].is_string());
        assert!(r["glyphs"][0]["atom"].is_null());
    }

    #[test]
    fn match_reports_pairs_and_writes_a_contact_sheet() {
        let (mut s, _) = session();
        let dir = splinx_testkit::temp_dir("eq-match");
        let sheet = dir.join("sheet.png");
        let r = s.execute("equation.match", &json!({"a": "ab", "b": "ba", "sheet": sheet.to_string_lossy()})).unwrap();
        // the fake typesetter can't trace glyphs: they pair by shape (all its glyphs look alike)
        assert_eq!(r["coded"], json!([false, false]));
        assert_eq!(r["pairs"].as_array().unwrap().len(), 2);
        assert_eq!(r["counts"]["move"], 2);
        let png = std::fs::read(&sheet).unwrap();
        assert_eq!(&png[..4], b"\x89PNG");
        assert!(s.execute("equation.match", &json!({"a": "x"})).is_err(), "b is required");
        assert!(s.execute("equation.match", &json!({"a": "x", "b": "y", "hints": [{"a": 1}]})).is_err());
        assert_eq!(s.tex_needs("equation.match", &json!({"a": "p+1", "b": "q+1"})).len(), 4, "both pages of both");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Forty classic steps with the real tools (skipped without them): what each must do. Set
    /// `SPLINX_EQ_MATCH_PRINT=1` to print every pair.
    #[test]
    fn classic_steps_correspond() {
        use splinx_doc::eqmorph::correspond::{MatchOptions, Motion::*, correspond};
        if crate::tex::find_tool("tectonic").is_none() || crate::tex::find_tool("pdftocairo").is_none() {
            return;
        }
        let ts = crate::tex::Typesetter::default();
        let head = splinx_doc::equation::default_head();
        let print = std::env::var_os("SPLINX_EQ_MATCH_PRINT").is_some();
        type Want = &'static [(&'static str, &'static str, splinx_doc::eqmorph::correspond::Motion)];
        let cases: &[(&str, &str, Want)] = &[
            ("2x + 3 = 7", "2x = 7 - 3", &[("+", "-", Morph), ("3", "3", Move), ("7", "7", Move), ("=", "=", Move)]),
            ("2x = 7 - 3", "2x = 4", &[("2", "2", Move), ("=", "=", Move), ("", "4", FadeIn)]),
            ("2x = 4", "x = \\frac{4}{2}", &[("x", "x", Move), ("4", "4", Move), ("2", "2", Move)]),
            ("x = \\frac{4}{2}", "x = 2", &[("x", "x", Move), ("=", "=", Move), ("\\frac", "", FadeOut)]),
            ("x + 5 = 12", "x = 12 - 5", &[("+", "-", Morph), ("5", "5", Move)]),
            ("x - 4 = 10", "x = 10 + 4", &[("-", "+", Morph), ("4", "4", Move)]),
            ("3x = 2x + 5", "3x - 2x = 5", &[("", "-", FadeIn), ("+", "", FadeOut), ("5", "5", Move)]),
            ("5x + 2 = 3x + 10", "5x - 3x = 10 - 2", &[("5", "5", Move), ("3", "3", Move)]),
            ("\\frac{x}{2} = 6", "x = 6 \\cdot 2", &[("x", "x", Move), ("2", "2", Move), ("6", "6", Move)]),
            ("\\frac{x}{3} + 1 = 5", "\\frac{x}{3} = 5 - 1", &[("+", "-", Morph), ("1", "1", Move), ("\\frac", "\\frac", Move)]),
            ("4x = 12", "x = \\frac{12}{4}", &[("4", "4", Move), ("x", "x", Move)]),
            ("x = \\frac{12}{4}", "x = 3", &[("x", "x", Move), ("=", "=", Move)]),
            ("2(x + 3) = 10", "2x + 6 = 10", &[("x", "x", Move), ("=", "=", Move)]),
            ("2(x + 3) = 10", "x + 3 = 5", &[("x", "x", Move), ("3", "3", Move)]),
            ("\\frac{\\cancel{3}x}{\\cancel{3}} = 5", "x = 5", &[("3", "", Cancel), ("x", "x", Move), ("5", "5", Move)]),
            (
                "\\frac{\\cancel{2}(x+1)}{\\cancel{2}y}",
                "\\frac{x+1}{y}",
                &[("2", "", Cancel), ("x", "x", Move), ("y", "y", Move), ("\\frac", "\\frac", Move)],
            ),
            ("\\frac{6x}{3}", "2x", &[("x", "x", Move)]),
            ("x^2 = 9", "x = \\pm 3", &[("x", "x", Move), ("=", "=", Move)]),
            ("x^2 + 6x + 5 = 0", "x^2 + 6x = -5", &[("+", "-", Morph), ("5", "5", Move)]),
            ("x^2 + 6x = -5", "x^2 + 6x + 9 = -5 + 9", &[("", "9", FadeIn), ("5", "5", Move)]),
            ("(x+3)^2 = 4", "x + 3 = \\pm 2", &[("x", "x", Move), ("3", "3", Move)]),
            ("x + 3 = \\pm 2", "x = -3 \\pm 2", &[("+", "-", Morph), ("3", "3", Move), ("\\pm", "\\pm", Move)]),
            ("a^2 - b^2", "(a-b)(a+b)", &[("a", "a", Move), ("b", "b", Move)]),
            ("(a+b)^2", "a^2 + 2ab + b^2", &[("a", "a", Move), ("b", "b", Move)]),
            ("y = mx + b", "y - b = mx", &[("+", "-", Morph), ("b", "b", Move), ("m", "m", Move)]),
            ("y - b = mx", "\\frac{y - b}{m} = x", &[("m", "m", Move), ("b", "b", Move), ("", "\\frac", FadeIn)]),
            ("\\frac{a}{b} = \\frac{c}{d}", "ad = bc", &[("a", "a", Move), ("d", "d", Move), ("b", "b", Move), ("c", "c", Move)]),
            ("e^{i\\pi} + 1 = 0", "e^{i\\pi} = -1", &[("+", "-", Morph), ("1", "1", Move), ("\\pi", "\\pi", Move)]),
            ("\\sin^2\\theta + \\cos^2\\theta = 1", "\\sin^2\\theta = 1 - \\cos^2\\theta", &[("+", "-", Morph), ("1", "1", Move)]),
            ("a \\cdot b = c", "b = \\frac{c}{a}", &[("a", "a", Move), ("b", "b", Move), ("c", "c", Move)]),
            ("\\sqrt{x} = 4", "x = 16", &[("x", "x", Move), ("=", "=", Move)]),
            ("a/b", "\\frac{a}{b}", &[("/", "\\frac", Morph), ("a", "a", Move), ("b", "b", Move)]),
            ("\\frac{a}{b}", "a/b", &[("\\frac", "/", Morph)]),
            ("x + x", "2x", &[("x", "x", Merge)]),
            ("2x + 3x", "5x", &[("x", "x", Move), ("x", "x", Merge)]),
            ("a + b = c", "c = a + b", &[("a", "a", Move), ("b", "b", Move), ("c", "c", Move)]),
            ("x^2 + 2x + 1", "(x + 1)^2", &[("x", "x", Move), ("1", "1", Move)]),
            ("-x = 5", "x = -5", &[("-", "-", Move), ("x", "x", Move), ("5", "5", Move)]),
            ("4x \\le 12", "x \\le 3", &[("\\le", "\\le", Move), ("x", "x", Move)]),
            ("-2x > 6", "x < -3", &[(">", "<", Morph), ("x", "x", Move)]),
        ];
        assert_eq!(cases.len(), 40);
        let mut failures = vec![];
        let mut times = vec![];
        for (la, lb, want) in cases {
            let a = ts.spanned(&head, la).unwrap();
            let b = ts.spanned(&head, lb).unwrap();
            assert!(a.coded && b.coded, "{la} / {lb}");
            // copies (off by default) where the step is a copy or a collection
            let copies = want.iter().any(|w| matches!(w.2, Split | Merge));
            let t0 = std::time::Instant::now();
            let c = correspond(&a, &b, &MatchOptions { copies, ..Default::default() });
            times.push(t0.elapsed().as_secs_f64() * 1e6);
            let text = |e: &splinx_doc::eqmorph::Spanned, g: Option<u32>| {
                g.and_then(|g| e.atom(g as usize)).map_or(String::new(), |at| e.text(at).to_string())
            };
            let got: Vec<(String, String, splinx_doc::eqmorph::correspond::Motion)> =
                c.pairs.iter().map(|p| (text(&a, p.a), text(&b, p.b), p.motion)).collect();
            if print {
                println!("{la}  →  {lb}  carry {:?} replace {}\n  {got:?}", c.carry, c.replace);
            }
            for (x, y, m) in *want {
                if !got.iter().any(|(p, q, n)| p == x && q == y && n == m) {
                    failures.push(format!("{la} → {lb}: no ({x}, {y}, {m:?}) in {got:?}"));
                }
            }
            // nothing runs into anything else on the way
            let (xa, xb) = splinx_doc::eqmorph::pose::aligned(&a, &b);
            let hits = splinx_doc::eqmorph::pose::collisions(&a, &b, &c, xa, xb, &Default::default(), 30);
            if !hits.is_empty() {
                let what: Vec<String> = hits
                    .iter()
                    .take(4)
                    .map(|(s, i, j)| {
                        let d = |k: u32| got.get(k as usize).map_or(String::new(), |(x, y, _)| format!("{x}→{y}"));
                        format!("{s:.2}: {} × {}", d(*i), d(*j))
                    })
                    .collect();
                failures.push(format!("{la} → {lb}: {} collisions, {}", hits.len(), what.join(", ")));
            }
            if c.replace && !la.contains("cancel") {
                failures.push(format!("{la} → {lb}: replaced (carry {:?})", c.carry));
            }
            // every glyph of both sides takes part exactly once as a source of a move, morph or fade
            let used_b: usize = c.pairs.iter().filter(|p| p.b.is_some() && p.motion != splinx_doc::eqmorph::correspond::Motion::Merge).count();
            assert_eq!(used_b, b.glyphs.len(), "{la} → {lb}: every glyph of b arrives once");
        }
        times.sort_by(f64::total_cmp);
        println!("correspond: median {:.1} us, max {:.1} us per pair of equations", times[times.len() / 2], times[times.len() - 1]);
        // colour-coded: the first letter or digit of both sources in a colour of their own pairs exactly as plain
        for (la, lb, want) in cases {
            let copies = want.iter().any(|w| matches!(w.2, Split | Merge));
            let plain = describe(&ts, &head, la, lb, copies);
            for style in 0..2 {
                let (ca, cb) = (colour_first(la, style), colour_first(lb, style));
                let got = describe(&ts, &head, &ca, &cb, copies);
                if got != plain {
                    failures.push(format!("{ca} → {cb}: pairs as\n  {got:?}\nnot as plain\n  {plain:?}"));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Sources written as inline maths (`$…$`) pair like bare ones (real tools, skipped without them): the minus of a
    /// term that changes side travels with it and turns into a plus, rather than fading where it stood.
    #[test]
    fn inline_maths_keeps_the_sign_with_its_term() {
        if crate::tex::find_tool("tectonic").is_none() || crate::tex::find_tool("pdftocairo").is_none() {
            return;
        }
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 120})).unwrap();
        let rows = |r: &Value| {
            r["pairs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| (q["aText"].clone(), q["bText"].clone(), q["motion"].clone(), q["reason"].clone(), q["transposed"].clone()))
                .collect::<Vec<_>>()
        };
        let bare = s.execute("equation.match", &json!({"a": "a - b = c", "b": "a = c + b"})).unwrap();
        assert!(rows(&bare).iter().any(|r| r.0 == "-" && r.1 == "+" && r.2 == "morph" && r.4 == true), "{:?}", rows(&bare));
        for (la, lb) in [
            ("$a - b = c$", "$a = c + b$"),
            (r"\(a - b = c\)", r"\(a = c + b\)"),
            (r"$a - {\color[HTML]{C8643F}b} = c$", r"$a = c + {\color[HTML]{C8643F}b}$"),
        ] {
            let r = s.execute("equation.match", &json!({"a": la, "b": lb})).unwrap();
            assert_eq!(rows(&r), rows(&bare), "{la} → {lb}");
        }
    }

    /// The zeta showcase's step from `Γ(s/2)ζ(s) = π^{s-1/2}…` to `π^{-s/2}Γ(s/2)ζ(s) = π^{-(1-s)/2}…` (real tools,
    /// skipped without them): the minus of `s - 1/2` becomes the leading minus of `-(1-s)/2` one place to its left
    /// and slides there, while the `s` it changes places with passes over. It used to loop 220° over the short hop.
    #[test]
    fn a_sign_hopping_one_place_slides_while_the_far_glyph_passes_over() {
        use splinx_doc::eqmorph::correspond::{MatchOptions, correspond};
        if crate::tex::find_tool("tectonic").is_none() || crate::tex::find_tool("pdftocairo").is_none() {
            return;
        }
        let ts = crate::tex::Typesetter::default();
        let head = splinx_doc::equation::default_head();
        let g1 = r"\morphid{g1}{\Gamma\Bigl(\frac{1-s}{2}\Bigr)}";
        let z1 = r"\morphid{z1}{\zeta(1-s)}";
        let gs = r"\morphid{gs}{\Gamma(s/2)}";
        let f4 = format!(r"{gs}\zeta(s) = \pi^{{s-1/2}}\,{g1}{z1}");
        let f5 = format!(r"\pi^{{-s/2}}\,{gs}\zeta(s) = \pi^{{-(1-s)/2}}\,{g1}{z1}");
        let a = ts.spanned(&head, &f4).unwrap();
        let b = ts.spanned(&head, &f5).unwrap();
        assert!(a.coded && b.coded);
        let c = correspond(&a, &b, &MatchOptions::default());
        fn text(e: &splinx_doc::eqmorph::Spanned, g: u32) -> &str {
            e.atom(g as usize).map_or("", |at| e.text(at))
        }
        // the exponent's minus is a's leftmost minus right of the equals sign
        let eq_x = (0..a.glyphs.len()).find(|g| text(&a, *g as u32) == "=").map(|g| a.glyphs[g].bbox.x0).unwrap();
        let minus = (0..a.glyphs.len() as u32)
            .filter(|g| text(&a, *g) == "-" && a.glyphs[*g as usize].bbox.x0 > eq_x)
            .min_by(|x, y| a.glyphs[*x as usize].bbox.x0.total_cmp(&a.glyphs[*y as usize].bbox.x0))
            .unwrap();
        let p = c.pairs.iter().find(|p| p.a == Some(minus)).unwrap();
        assert_eq!(p.b.map(|j| text(&b, j)), Some("-"), "{p:?}");
        assert!(!p.travel && p.arc.abs() < 90.0, "the minus slides: {p:?}");
        // the s of s - 1/2 passes over instead
        let s_pair = c
            .pairs
            .iter()
            .find(|q| {
                q.a.is_some_and(|g| {
                    text(&a, g) == "s" && a.glyphs[g as usize].bbox.x0 > eq_x && a.glyphs[g as usize].bbox.x0 < a.glyphs[minus as usize].bbox.x0
                })
            })
            .unwrap();
        assert!(s_pair.travel, "{s_pair:?}");
        // no sign loops
        for q in &c.pairs {
            if q.a.is_some_and(|g| matches!(text(&a, g), "-" | "+")) {
                assert!(q.arc.abs() < 180.0, "{q:?}");
            }
        }
        let (xa, xb) = splinx_doc::eqmorph::pose::aligned(&a, &b);
        assert!(splinx_doc::eqmorph::pose::collisions(&a, &b, &c, xa, xb, &Default::default(), 30).is_empty());
    }

    /// `src` with its first letter or digit (outside command names) coloured: `{\color[HTML]{E8590C}x}` (style 0) or
    /// `\textcolor{teal}{x}`.
    fn colour_first(src: &str, style: usize) -> String {
        let b = src.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'\\' {
                i += 1;
                let from = i;
                while i < b.len() && b[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if i == from {
                    i += 1;
                }
                continue;
            }
            if b[i].is_ascii_alphanumeric() {
                let ch = &src[i..i + 1];
                let w = if style == 0 { format!("{{\\color[HTML]{{E8590C}}{ch}}}") } else { format!("\\textcolor{{teal}}{{{ch}}}") };
                // a script takes one argument: `x^\\textcolor{…}{2}` would not typeset
                let w = if i > 0 && matches!(b[i - 1], b'^' | b'_') { format!("{{{w}}}") } else { w };
                return format!("{}{w}{}", &src[..i], &src[i + 1..]);
            }
            i += 1;
        }
        src.to_string()
    }

    /// How `a` becomes `b`: (text in a, text in b, motion, reason, transposed) per pair, both traced.
    fn describe(
        ts: &crate::tex::Typesetter,
        head: &str,
        la: &str,
        lb: &str,
        copies: bool,
    ) -> Vec<(String, String, &'static str, &'static str, bool)> {
        use splinx_doc::eqmorph::correspond::{MatchOptions, correspond};
        let a = ts.spanned(head, la).unwrap();
        let b = ts.spanned(head, lb).unwrap();
        assert!(a.coded && b.coded, "{la} / {lb}: {:?} {:?}", a.note, b.note);
        let c = correspond(&a, &b, &MatchOptions { copies, ..Default::default() });
        let text =
            |e: &splinx_doc::eqmorph::Spanned, g: Option<u32>| g.and_then(|g| e.atom(g as usize)).map_or(String::new(), |at| e.text(at).to_string());
        c.pairs.iter().map(|p| (text(&a, p.a), text(&b, p.b), p.motion.id(), p.reason.id(), p.transposed)).collect()
    }

    /// The coloured cases that broke (skipped without the tools): a coloured term still crosses the equals sign with
    /// its sign flipped, coloured \morphid parts typeset and pair, and \cancel typesets in a plain equation.
    #[test]
    fn coloured_steps_trace_and_pair_like_plain_ones() {
        if crate::tex::find_tool("tectonic").is_none() || crate::tex::find_tool("pdftocairo").is_none() {
            return;
        }
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 120})).unwrap();
        let plain = s.execute("equation.match", &json!({"a": "x^2 + 1 = y", "b": "x^2 = y - 1"})).unwrap();
        let col =
            s.execute("equation.match", &json!({"a": r"{\color[HTML]{E8590C} x^2} + 1 = y", "b": r"{\color[HTML]{E8590C} x^2} = y - 1"})).unwrap();
        assert_eq!(col["coded"], json!([true, true]));
        let rows = |r: &Value| {
            r["pairs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| (q["aText"].clone(), q["bText"].clone(), q["motion"].clone(), q["reason"].clone(), q["transposed"].clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(&col), rows(&plain));
        assert!(rows(&col).iter().any(|r| r.0 == "+" && r.1 == "-" && r.2 == "morph"), "{:?}", rows(&col));
        assert!(rows(&col).iter().any(|r| r.0 == "1" && r.4 == true), "the 1 is transposed: {:?}", rows(&col));
        assert_eq!(col["collisions"], 0);
        // \morphid around coloured text
        let r = s
            .execute(
                "equation.match",
                &json!({"a": r"\morphid{q}{\textcolor[HTML]{E8590C}{x^2}} + 1 = y", "b": r"\morphid{q}{\textcolor[HTML]{E8590C}{x^2}} = y - 1"}),
            )
            .unwrap();
        assert_eq!(r["coded"], json!([true, true]));
        assert!(r["pairs"].as_array().unwrap().iter().any(|q| q["aText"] == "x" && q["reason"] == "tag"), "{r}");
        // \cancel in an equation's own source: the default preamble loads the cancel package
        let id =
            s.execute("equation.create", &json!({"latex": r"\frac{\cancel{3}x}{\cancel{3}} = 5", "x": 10, "y": 60})).unwrap()["id"].as_u64().unwrap();
        s.execute(
            "equation.steps",
            &json!({"id": id, "steps": [{"latex": r"\frac{\cancel{3}x}{\cancel{3}} = 5", "t": 0}, {"latex": "x = 5", "t": 2}]}),
        )
        .unwrap();
        // a coloured step shows its colour, the one that is the equation's own source too
        let id = s
            .execute("equation.create", &json!({"latex": r"{\color[HTML]{E8590C} x^2} + 1 = y", "x": 10, "y": 100, "color": "#16143C"}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        s.execute(
            "equation.steps",
            &json!({"id": id, "steps": [{"latex": r"{\color[HTML]{E8590C} x^2} + 1 = y", "t": 0}, {"latex": r"{\color[HTML]{E8590C} x^2} = y - 1", "t": 2}]}),
        )
        .unwrap();
        let doc = s.doc().unwrap().doc.clone();
        for t in [0.0, 1.4, 3.0] {
            let f = doc.animation.as_ref().unwrap().frame(&doc, t);
            let colours = &f.node(NodeId(id)).unwrap().equation.as_ref().unwrap().colours;
            assert!(colours.iter().any(|c| c.rgb == 0xE8590C), "at {t}: {colours:?}");
        }
    }

    #[test]
    fn bare_maths_is_typeset_in_maths_mode() {
        let (mut s, fake) = session();
        let id = s.execute("equation.create", &json!({"latex": "E = mc^2", "x": 10, "y": 10})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(eq(&s, id)["latex"], "E = mc^2", "the source stays as typed");
        let src = fake.runs.lock().unwrap().last().unwrap().source();
        assert!(src.contains("{$E = mc^2$}"), "{src}");
        s.execute("equation.edit", &json!({"id": id, "latex": "$x$"})).unwrap();
        assert!(fake.runs.lock().unwrap().last().unwrap().source().contains("{$x$}"), "explicit dollars stay single");
    }

    #[test]
    fn create_places_the_anchor_point_and_keeps_the_source() {
        let (mut s, _) = session();
        let r = s.execute("equation.create", &json!({"latex": "$ab$", "x": 100, "y": 50, "size": 20, "color": "#ff0000"})).unwrap();
        let id = r["id"].as_u64().unwrap();
        let e = eq(&s, id);
        assert_eq!(e["latex"], "$ab$");
        assert_eq!(e["size"], 20.0);
        assert_eq!(e["anchor"], "left");
        assert_eq!(e["anchorPoint"], json!([100.0, 50.0]));
        // Fake glyphs: 4 × 6 boxes sitting on the baseline (y 7 of 9), 5 pt apart, at 10 pt; here
        // doubled. The baseline sits at y = 50.
        let b = bounds(&s, id);
        assert!((b.x0 - 100.0).abs() < 1e-6 && (b.y1 - 50.0).abs() < 1e-6 && (b.height() - 12.0).abs() < 1e-6, "{b:?}");
        let st = s.doc().unwrap();
        let n = st.doc.node(NodeId(id)).unwrap();
        assert_eq!(n.kind_label(), "Equation");
        assert_eq!(n.display_name(), "$ab$");
        assert_eq!(n.appearance.fill_paint().label(), Paint::solid(Color::from_hex("#ff0000").unwrap()).label());
        assert_eq!(st.selection.objects, vec![NodeId(id)]);
        assert_eq!(st.history.undo.last().unwrap().label, "Equation");
        assert!(n.equation.as_ref().unwrap().preamble.contains("lmodern"), "the document's preamble");
    }

    #[test]
    fn anchors_and_valigns() {
        let (mut s, _) = session();
        let r = s.execute("equation.create", &json!({"latex": "$ab$", "x": 100, "y": 50, "anchor": "center", "valign": "top"})).unwrap();
        // 12 pt: the box ("$ab$", four fake glyphs) is 24 wide.
        let b = bounds(&s, r["id"].as_u64().unwrap());
        assert!((b.x0 - 88.0).abs() < 1e-6, "{b:?}");
        let r =
            s.execute("equation.create", &json!({"latex": "$ab$", "x": 100, "y": 50, "anchor": "right", "valign": "bottom", "size": 10})).unwrap();
        let b = bounds(&s, r["id"].as_u64().unwrap());
        assert!((b.x0 - 80.0).abs() < 1e-6 && (b.y1 - 48.0).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn editing_the_source_typesets_again_as_one_undo_step() {
        let (mut s, _) = session();
        let id = s.execute("equation.create", &json!({"latex": "$a$", "x": 10, "y": 40, "size": 10})).unwrap()["id"].as_u64().unwrap();
        let w0 = bounds(&s, id).width();
        let undo = s.doc().unwrap().history.undo.len();
        let r = s.execute("equation.edit", &json!({"latex": "$abc$"})).unwrap();
        assert_eq!(r["latex"], "$abc$");
        assert!((bounds(&s, id).width() - (w0 + 10.0)).abs() < 1e-6);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Edit Equation");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(eq(&s, id)["latex"], "$a$");
        assert!((bounds(&s, id).width() - w0).abs() < 1e-6);
    }

    #[test]
    fn a_latex_error_keeps_the_last_good_render() {
        let (mut s, _) = session();
        let id = s.execute("equation.create", &json!({"latex": "$a$", "x": 10, "y": 40})).unwrap()["id"].as_u64().unwrap();
        let before = s.doc().unwrap().doc.clone();
        let e = s.execute("equation.edit", &json!({"id": id, "latex": "$\\bad$"})).unwrap_err().to_string();
        assert!(e.contains("Undefined control sequence") && e.contains("\\bad"), "{e}");
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc), "unchanged");
        let e = s.execute("equation.create", &json!({"latex": "$\\bad$", "x": 10, "y": 40})).unwrap_err().to_string();
        assert!(e.contains("LaTeX can't typeset"), "{e}");
    }

    #[test]
    fn size_and_anchor_move_the_outlines_without_typesetting() {
        let (mut s, fake) = session();
        let id = s.execute("equation.create", &json!({"latex": "$ab$", "x": 100, "y": 50, "size": 10})).unwrap()["id"].as_u64().unwrap();
        let runs = fake.runs.lock().unwrap().len();
        s.execute("equation.edit", &json!({"size": 30})).unwrap();
        let b = bounds(&s, id);
        assert!((b.height() - 18.0).abs() < 1e-6 && (b.x0 - 100.0).abs() < 1e-6 && (b.y1 - 50.0).abs() < 1e-6, "{b:?}");
        s.execute("equation.edit", &json!({"anchor": "right"})).unwrap();
        // The box is 30 wide at 30 pt; the glyphs end 1 pt (at 10 pt: 3 pt) before it.
        assert!((bounds(&s, id).x1 - 97.0).abs() < 1e-6, "{:?}", bounds(&s, id));
        s.execute("equation.edit", &json!({"color": "#00ff00"})).unwrap();
        assert_eq!(fake.runs.lock().unwrap().len(), runs);
        assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Equation Options");
    }

    /// Terms the source colours keep their colour; the rest take the equation's `color`. The colours survive moves
    /// and new sizes, and draw as a group of one path per colour.
    #[test]
    fn inline_colours_colour_their_glyphs_and_color_the_rest() {
        let (mut s, _) = session();
        let r = s.execute("equation.create", &json!({"latex": "a§b§§c", "x": 10, "y": 50, "color": "#1A1714"})).unwrap();
        let id = r["id"].as_u64().unwrap();
        assert_eq!(eq(&s, id)["colors"], json!(["#FF0000", "#FF0000"]));
        let parts = |s: &Session| {
            let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
            let g = splinx_doc::equation::coloured_parts(&n).expect("drawn as parts");
            g.children()
                .unwrap()
                .iter()
                .map(|c| {
                    let NodeKind::Path { path, .. } = &c.kind else { panic!() };
                    let [r, g, b] = c.appearance.fill_paint().color().unwrap().to_rgb().map(|v| (v * 255.0).round() as u8);
                    (path.subpaths.len(), format!("#{r:02X}{g:02X}{b:02X}"))
                })
                .collect::<Vec<_>>()
        };
        // a, b, c in the equation's colour; one glyph, then two, in red
        assert_eq!(parts(&s), vec![(3, "#1A1714".to_string()), (1, "#FF0000".to_string()), (2, "#FF0000".to_string())]);
        s.execute("equation.edit", &json!({"id": id, "size": 30, "color": "#336699"})).unwrap();
        s.execute("object.move", &json!({"ids": [id], "dx": 20, "dy": 5})).unwrap();
        assert_eq!(parts(&s), vec![(3, "#336699".to_string()), (1, "#FF0000".to_string()), (2, "#FF0000".to_string())]);
        // a path edited by hand no longer has the subpaths the colours were read from: one colour
        s.edit("cut", |d, _| {
            if let Some(NodeKind::Path { path, .. }) = d.node_mut(NodeId(id)).map(|n| &mut n.kind) {
                path.subpaths.pop();
            }
            Ok(())
        })
        .unwrap();
        assert!(splinx_doc::equation::coloured_parts(s.doc().unwrap().doc.node(NodeId(id)).unwrap()).is_none());
        // a source without colours: nothing stored, drawn as one path
        let r = s.execute("equation.create", &json!({"latex": "abc", "x": 10, "y": 90})).unwrap();
        let n = s.doc().unwrap().doc.node(NodeId(r["id"].as_u64().unwrap())).unwrap().clone();
        assert!(n.equation.as_ref().unwrap().colours.is_empty() && splinx_doc::equation::coloured_parts(&n).is_none());
    }

    #[test]
    fn transforms_carry_the_equation_frame() {
        let (mut s, _) = session();
        let id = s.execute("equation.create", &json!({"latex": "$ab$", "x": 100, "y": 50, "size": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.move", &json!({"dx": 20, "dy": 5})).unwrap();
        assert_eq!(eq(&s, id)["anchorPoint"], json!([120.0, 55.0]));
        s.execute("object.scale", &json!({"sx": 200, "sy": 200})).unwrap();
        assert!((eq(&s, id)["shownSize"].as_f64().unwrap() - 20.0).abs() < 1e-6);
        // New source keeps the place and the scale.
        let b0 = bounds(&s, id);
        s.execute("equation.edit", &json!({"latex": "$abcd$"})).unwrap();
        let b1 = bounds(&s, id);
        assert!((b1.x0 - b0.x0).abs() < 1e-6 && (b1.y1 - b0.y1).abs() < 1e-6 && (b1.width() - b0.width() - 20.0).abs() < 1e-6, "{b0:?} {b1:?}");
    }

    #[test]
    fn outlines_from_the_caller_skip_typesetting() {
        let (mut s, fake) = session();
        let r = s
            .execute(
                "equation.create",
                &json!({"latex": "$x$", "x": 0, "y": 20, "size": 20, "outlines": {"d": "M0,6 L10,6 L10,1 Z", "width": 10, "height": 8, "baseline": 6}}),
            )
            .unwrap();
        assert!(fake.runs.lock().unwrap().is_empty());
        let b = bounds(&s, r["id"].as_u64().unwrap());
        assert!((b.width() - 20.0).abs() < 1e-6 && (b.y1 - 20.0).abs() < 1e-6, "{b:?}");
        for bad in [
            json!({"d": "M0 0", "width": 1}),
            json!({"d": "M 1e300 0", "width": 1, "height": 1, "baseline": 1}),
            json!({"d": 5, "width": 1, "height": 1, "baseline": 1}),
        ] {
            assert!(s.execute("equation.create", &json!({"latex": "$x$", "x": 0, "y": 0, "outlines": bad})).is_err(), "{bad}");
        }
    }

    #[test]
    fn preamble_changes_typeset_every_equation_as_one_step() {
        let (mut s, _) = session();
        let a = s.execute("equation.create", &json!({"latex": "$ab$", "x": 10, "y": 40, "size": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.none", &json!({})).unwrap();
        let b = s.execute("equation.create", &json!({"latex": "$abc$", "x": 10, "y": 80, "size": 10})).unwrap()["id"].as_u64().unwrap();
        let (wa, wb) = (bounds(&s, a).width(), bounds(&s, b).width());
        let undo = s.doc().unwrap().history.undo.len();
        let r = s.execute("equation.preamble", &json!({"font": "stix", "preamble": "\\newcommand{\\R}{\\mathbb{R}}"})).unwrap();
        assert_eq!(r["font"], "stix");
        assert_eq!(r["equations"], 2);
        assert!(r["head"].as_str().unwrap().contains("\\newcommand{\\R}"));
        // The fake doubles advances under stix2.
        assert!(bounds(&s, a).width() > wa + 5.0 && bounds(&s, b).width() > wb + 5.0);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Equation Settings");
        assert!(s.execute("equation.inspect", &json!({"id": a})).unwrap()["usesDocumentPreamble"].as_bool().unwrap());
        // A failing preamble changes nothing.
        let before = s.doc().unwrap().doc.clone();
        let e = s.execute("equation.preamble", &json!({"preamble": "\\bad"})).unwrap_err().to_string();
        assert!(e.contains("not applied"), "{e}");
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        assert!(s.execute("equation.preamble", &json!({"font": "comic"})).is_err());
        assert!(s.execute("equation.preamble", &json!({"preamble": "\\begin{document}"})).is_err());
        // Getter.
        let g = s.execute("equation.preamble", &json!({})).unwrap();
        assert_eq!(g["font"], "stix");
        assert!(g["fonts"].as_array().unwrap().len() >= 5);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("equation.preamble", &json!({})).unwrap()["font"], "latinModern");
    }

    #[test]
    fn needs_list_what_is_not_typeset_yet() {
        let (mut s, _) = session();
        assert_eq!(s.tex_needs("equation.create", &json!({"latex": "$q$", "x": 0, "y": 0})).len(), 1);
        assert!(s.tex_needs("equation.create", &json!({"latex": "$q$", "x": 0, "y": 0, "outlines": {}})).is_empty());
        assert!(s.tex_needs("shape.rectangle", &json!({})).is_empty());
        let id = s.execute("equation.create", &json!({"latex": "$q$", "x": 0, "y": 0})).unwrap()["id"].as_u64().unwrap();
        assert!(s.tex_needs("equation.create", &json!({"latex": "$q$", "x": 5, "y": 0})).is_empty(), "known now");
        assert_eq!(s.tex_needs("equation.edit", &json!({"id": id, "latex": "$r$"})).len(), 1);
        assert!(s.tex_needs("equation.edit", &json!({"id": id, "latex": "$q$"})).is_empty());
        let n = s.tex_needs("equation.preamble", &json!({"font": "stix"}));
        assert_eq!(n.len(), 1);
        assert!(n[0].head.contains("stix2"));
        // Non-blocking: what isn't typeset yet fails at once.
        s.tex_blocking = false;
        let e = s.execute("equation.edit", &json!({"id": id, "latex": "$zz$"})).unwrap_err().to_string();
        assert!(e.contains("still being typeset"), "{e}");
        s.typesetter.typeset(&s.tex_needs("equation.edit", &json!({"id": id, "latex": "$zz$"}))[0]).unwrap();
        s.execute("equation.edit", &json!({"id": id, "latex": "$zz$"})).unwrap();
    }

    #[test]
    fn saved_and_loaded_with_the_document() {
        let (mut s, _) = session();
        let id = s.execute("equation.create", &json!({"latex": "$ab$", "x": 100, "y": 50, "anchor": "center"})).unwrap()["id"].as_u64().unwrap();
        s.execute("equation.preamble", &json!({"preamble": "\\newcommand{\\R}{\\mathbb{R}}"})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let bytes = splinx_format::save(&doc, false);
        let back = splinx_format::load(&bytes).unwrap();
        assert_eq!(back.tex, doc.tex);
        assert_eq!(back.node(NodeId(id)), doc.node(NodeId(id)));
        // A document from before equations opens with default settings.
        let mut v: Value = serde_json::from_slice(&bytes).unwrap();
        v["document"].as_object_mut().unwrap().remove("tex");
        let old = splinx_format::load(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(old.tex, TexSettings::default());
    }

    #[test]
    fn svg_export_keeps_the_source() {
        let (mut s, _) = session();
        s.execute("equation.create", &json!({"latex": "$a<b$", "x": 1, "y": 20})).unwrap();
        let svg = splinx_svg::export(&s.doc().unwrap().doc, &Default::default());
        assert!(svg.contains("data-latex=\"$a&lt;b$\""), "{svg}");
        assert!(svg.contains("<path"));
    }

    #[test]
    fn inspect_and_list() {
        let (mut s, _) = session();
        assert!(s.execute("equation.inspect", &json!({})).is_err());
        let r = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
        assert!(s.execute("equation.inspect", &json!({"id": r["id"]})).unwrap_err().to_string().contains("isn't an equation"));
        let id = s.execute("equation.create", &json!({"latex": "$ab$", "x": 1, "y": 2})).unwrap()["id"].as_u64().unwrap();
        let l = s.execute("equation.list", &json!({})).unwrap();
        assert_eq!(l, json!([{"id": id, "latex": "$ab$", "size": 12.0}]));
        let d = crate::inspect::document(&s);
        let kids = d["layers"][0]["children"].as_array().unwrap();
        assert_eq!(kids[0]["kind"], "Equation");
        assert_eq!(kids[0]["equation"]["latex"], "$ab$");
    }
}
