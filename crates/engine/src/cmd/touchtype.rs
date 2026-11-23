//! The Touch Type tool's command: move, scale and turn one character while the text stays text.
//!
//! A character is changed through attributes every exporter already writes, kept per character in
//! the text model: a move across the line adds kerning after the character before it and takes the
//! same back after the character itself, so it moves alone; a move up or down is a baseline shift;
//! scaling sets its horizontal and vertical scale, and turning its rotation.

use serde_json::{Value, json};
use splinx_doc::{CharStyle, NodeId, NodeKind, TextObject};
use splinx_geom::{Point, Vec2};
use splinx_text::{FontDb, edit};

use super::typecmd::refresh_bounds;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "type.touch",
            "Touch Type",
            [],
            None,
            "{id, index: the character's byte offset in the plain text, dx?, dy? (pt, on the page), scaleX?, scaleY? (factors: 1.2 = 20 % larger), rotate?: degrees counter-clockwise (added)} move, scale or turn one character, which stays editable text: across the line as kerning before and after it (so the rest stays put; the first character of a line can't move across, as nothing comes before it on the line), up and down as baseline shift, scale as horizontal and vertical scale, turn as character rotation → {id, index, kerning, baselineShift, hScale, vScale, rotation, movedAcross}",
            has_doc,
            touch
        ),
        cmd!(
            query "type.touchInfo",
            "Touch Type Character",
            [],
            None,
            "{id, index?} the characters of a text object with their boxes on the page (or the one at `index`) → {characters: [{index, char, quad: [[x,y]×4] (bottom left, bottom right, top right, top left), baselineShift, hScale, vScale, rotation, kerning, lineStart}]}",
            has_doc,
            info
        ),
    ]
}

fn text_of(s: &Session, id: NodeId, cmd: &str) -> Result<TextObject> {
    match s.doc()?.doc.node(id).map(|n| &n.kind) {
        Some(NodeKind::Text(t)) => Ok((**t).clone()),
        Some(_) => Err(bad(cmd, format!("object {} is not text", id.0))),
        None => Err(EngineError::NoNode(id)),
    }
}

/// The style of the character starting at byte `i`.
fn style_at(t: &TextObject, i: usize) -> Option<CharStyle> {
    let mut at = 0;
    for r in &t.runs {
        if i < at + r.text.len() {
            return Some(r.style.clone());
        }
        at += r.text.len();
    }
    None
}

/// The character before byte `i` on the same line (its byte offset), if any.
fn prev_on_line(t: &TextObject, lay: &splinx_text::TextLayout, i: usize) -> Option<usize> {
    let line = lay.lines.iter().find(|l| l.start <= i && i < l.end.max(l.start + 1))?;
    if i <= line.start {
        return None;
    }
    let plain = t.plain_text();
    plain.get(line.start..i)?.char_indices().last().map(|(k, _)| line.start + k)
}

/// The character's box on the page ([`splinx_text::char_box`]).
fn quad(t: &TextObject, lay: &splinx_text::TextLayout, i: usize) -> Option<[Point; 4]> {
    splinx_text::char_box(t, lay, i).map(|q| q.map(|p| t.xf * p))
}

fn touch(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "type.touch";
    let id = id_param(p, "id").ok_or_else(|| bad(C, "missing `id`"))?;
    let i = p.get("index").and_then(Value::as_u64).ok_or_else(|| bad(C, "missing `index` (the character's byte offset)"))? as usize;
    let t = text_of(s, id, C)?;
    let plain = t.plain_text();
    let ch = plain
        .get(i..)
        .and_then(|r| r.chars().next())
        .filter(|_| plain.is_char_boundary(i))
        .ok_or_else(|| bad(C, "no character starts at that index"))?;
    let len = ch.len_utf8();
    let num = |k: &str, d: f64| -> Result<f64> {
        let v = f64_or(p, k, d);
        if v.is_finite() { Ok(v) } else { Err(bad(C, format!("`{k}` must be a number"))) }
    };
    let (dx, dy, sx, sy, rot) = (num("dx", 0.0)?, num("dy", 0.0)?, num("scaleX", 1.0)?, num("scaleY", 1.0)?, num("rotate", 0.0)?);
    if sx <= 0.0 || sy <= 0.0 {
        return Err(bad(C, "scale factors must be above 0"));
    }
    // The move in the text's own frame (it may be rotated or scaled on the page).
    let lin = splinx_geom::Affine::new({
        let c = t.xf.as_coeffs();
        [c[0], c[1], c[2], c[3], 0.0, 0.0]
    });
    if lin.determinant().abs() < 1e-12 {
        return Err(bad(C, "the text is squashed flat"));
    }
    let local: Vec2 = (lin.inverse() * Point::new(dx, dy)).to_vec2();
    let lay = splinx_text::layout(FontDb::global(), &t);
    let prev = prev_on_line(&t, &lay, i);
    let moved_across = prev.is_some() && local.x.abs() > 1e-12;
    // Work on a copy: manual kerning replaces the font's pair kerning, so measure where the
    // characters land and take the difference back.
    let mut t2 = t.clone();
    let x_of = |t: &TextObject, at: usize| {
        let lay = splinx_text::layout(FontDb::global(), t);
        lay.glyphs.iter().find(|g| g.byte == at && g.marker.is_none()).map(|g| g.origin.x)
    };
    let next = plain.get(i + len..).and_then(|r| r.chars().next()).filter(|c| *c != '\n' && *c != '\u{2029}').map(|_| i + len);
    let kern = |t: &mut TextObject, at: usize, pts: f64| {
        let l = plain.get(at..).and_then(|r| r.chars().next()).map_or(1, char::len_utf8);
        edit::style_range(&mut t.runs, at, at + l, |st| st.kerning = Some(st.kerning.unwrap_or(0.0) + pts / st.size.max(0.1) * 1000.0));
    };
    if let Some(pi) = prev.filter(|_| moved_across) {
        let (x0, n0) = (x_of(&t2, i), next.and_then(|n| x_of(&t2, n)));
        kern(&mut t2, pi, local.x);
        kern(&mut t2, i, -local.x);
        // The character itself lands `local.x` further, the next one where it was.
        if let (Some(a), Some(b)) = (x0, x_of(&t2, i)) {
            let err = b - a - local.x;
            if err.abs() > 1e-9 {
                kern(&mut t2, pi, -err);
                kern(&mut t2, i, err);
            }
        }
        if let (Some(a), Some(n)) = (n0, next)
            && let Some(b) = x_of(&t2, n)
            && (b - a).abs() > 1e-9
        {
            kern(&mut t2, i, a - b);
        }
    }
    edit::style_range(&mut t2.runs, i, i + len, |st| {
        // y grows down on the page; a baseline shift up is positive.
        st.baseline_shift = (st.baseline_shift - local.y).clamp(-1296.0, 1296.0);
        st.h_scale = (st.h_scale * sx).clamp(1.0, 10000.0);
        st.v_scale = (st.v_scale * sy).clamp(1.0, 10000.0);
        st.rotation = (st.rotation + rot).rem_euclid(360.0);
        if st.rotation > 180.0 {
            st.rotation -= 360.0;
        }
    });
    let runs = t2.runs;
    let out = s.edit("Touch Type", |d, _| {
        let NodeKind::Text(t) = &mut d.node_mut(id).ok_or(EngineError::NoNode(id))?.kind else { return Err(bad(C, "not text")) };
        t.runs = runs;
        edit::normalize(&mut t.runs);
        refresh_bounds(t);
        let st = style_at(t, i).unwrap_or_default();
        Ok(json!({"id": id.0, "index": i, "kerning": st.kerning, "baselineShift": st.baseline_shift, "hScale": st.h_scale,
                  "vScale": st.v_scale, "rotation": st.rotation, "movedAcross": moved_across}))
    })?;
    Ok(out)
}

fn info(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "type.touchInfo";
    let id = id_param(p, "id").ok_or_else(|| bad(C, "missing `id`"))?;
    let t = text_of(s, id, C)?;
    let lay = splinx_text::layout(FontDb::global(), &t);
    let plain = t.plain_text();
    let only = p.get("index").and_then(Value::as_u64).map(|v| v as usize);
    let mut out = vec![];
    for (i, ch) in plain.char_indices() {
        if only.is_some_and(|o| o != i) || ch.is_whitespace() {
            continue;
        }
        let Some(q) = quad(&t, &lay, i) else { continue };
        let st = style_at(&t, i).unwrap_or_default();
        out.push(json!({
            "index": i, "char": ch.to_string(), "quad": q.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
            "baselineShift": st.baseline_shift, "hScale": st.h_scale, "vScale": st.v_scale, "rotation": st.rotation,
            "kerning": st.kerning, "lineStart": prev_on_line(&t, &lay, i).is_none(),
        }));
    }
    Ok(json!({"characters": out}))
}

#[cfg(test)]
#[path = "tests_touchtype.rs"]
mod tests;
