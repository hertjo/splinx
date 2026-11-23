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
            "{latex: LaTeX in text mode (maths between $…$; bare maths such as x^2 + 1 is typeset as if between them), x, y, size?: pt (12), color?, anchor?: left|center|right (left), valign?: baseline|top|middle|bottom (baseline), preamble?: complete LaTeX preamble (\\documentclass…\\begin{document}; default: the document's), outlines?: {d, width, height, baseline}} a live equation with its anchor point at (x, y), typeset with LaTeX; outlines = the source already typeset at 10 pt (SVG path data, y down, the box's top-left at 0,0) → {id, bounds}",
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
            "{id?} an equation (the selected one by default) → {id, latex, size, shownSize, color, anchor, valign, preamble, usesDocumentPreamble, anchorPoint, bounds}",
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

/// The outlines of `t` placed for `eq`.
fn outlines(eq: &Equation, t: &Typeset) -> PathData {
    PathData::from_bezpath(&t.path).transformed(eq.placement())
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
    let eq = Equation {
        latex,
        size,
        anchor: anchor.unwrap_or_default(),
        valign: valign.unwrap_or_default(),
        preamble: head,
        bx: t.bx,
        xf: Affine::translate((x, y)),
    };
    let parent = s.doc()?.insertion_parent();
    let id = s.edit("Equation", |d, sel| {
        let id = d.alloc_id();
        let mut n = Node::path(id, outlines(&eq, &t), Appearance::basic(Paint::solid(color), Paint::None, 0.0));
        n.equation = Some(Box::new(eq));
        d.insert(parent, usize::MAX, n)?;
        sel.set([id]);
        Ok(id)
    })?;
    let bounds = s.doc()?.doc.node(id).and_then(Node::geometric_bounds);
    Ok(json!({ "id": id.0, "bounds": bounds.map(|r| json!({"x": r.x0, "y": r.y0, "width": r.width(), "height": r.height()})) }))
}

/// The equation `id` names, else the selected one (or the one a selected object is inside).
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
                Some(t) => *path = outlines(&eq, t),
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
            let path = outlines(&eq, &t);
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
