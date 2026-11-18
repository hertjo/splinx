//! Type › Optical Margin Alignment (`type.opticalMargin`) and the heights View › Snap to Glyph snaps to
//! (`text.glyphGuides`).

use serde_json::{Value, json};
use splinx_doc::NodeKind;
use splinx_geom::{Point, Shape};
use splinx_text::FontDb;

use super::typecmd::{refresh_bounds, text_targets};
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "type.opticalMargin",
            "Optical Margin Alignment",
            ["Type"],
            None,
            "{on?: bool (default: the opposite of the first selected text's), ids?: [..]} hang punctuation (full stops, commas, hyphens, quotation marks) and the open sides of some letters (A, T, V, W, Y, O…) slightly outside the frame at each line's ends, so the margins look straight; per text object, one undo step → {ids, on}",
            has_selection,
            optical_margin
        ),
        cmd!(
            query "text.glyphGuides",
            "Glyph Guides",
            [],
            None,
            "{id?: a text object (default: the first selected)} what View › Snap to Glyph snaps to, in document points: each line's baseline, xHeight, capHeight, ascender and descender (y; the line runs from x0 to x1), and each glyph's ink box; horizontal type only (none for type on a path, vertical type or turned type) → {lines: [{baseline, xHeight, capHeight, ascender, descender, x0, x1}], glyphs: [{char, line (index into lines), x, y, width, height}]}",
            has_doc,
            glyph_guides
        ),
    ]
}

fn optical_margin(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "type.opticalMargin";
    let ids = text_targets(s, p, C)?;
    let on = match p.get("on") {
        None | Some(Value::Null) => {
            let d = &s.doc()?.doc;
            !ids.first().and_then(|id| d.node(*id)).is_some_and(|n| matches!(&n.kind, NodeKind::Text(t) if t.para.optical_margin))
        }
        Some(v) => v.as_bool().ok_or_else(|| bad(C, "`on` must be true or false"))?,
    };
    s.edit(if on { "Optical Margin Alignment" } else { "No Optical Margin Alignment" }, |d, _| {
        for id in &ids {
            if let Some(NodeKind::Text(t)) = d.node_mut(*id).map(|n| &mut n.kind) {
                t.para.optical_margin = on;
                refresh_bounds(t);
            }
        }
        Ok(())
    })?;
    Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "on": on}))
}

fn glyph_guides(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "text.glyphGuides";
    let st = s.doc()?;
    let id = match p.get("id").and_then(Value::as_u64) {
        Some(i) => splinx_doc::NodeId(i),
        None => *st.selection.objects.first().ok_or_else(|| bad(C, "select a text object or give `id`"))?,
    };
    let Some(NodeKind::Text(t)) = st.doc.node(id).map(|n| &n.kind) else { return Err(bad(C, format!("{} is not a text object", id.0))) };
    let [a, b, c, d, _, _] = t.xf.as_coeffs();
    if b.abs() > 1e-9 || c.abs() > 1e-9 || a <= 0.0 || d <= 0.0 {
        return Ok(json!({"lines": [], "glyphs": []}));
    }
    let db = FontDb::global();
    let layout = splinx_text::layout(db, t);
    let y = |v: f64| (t.xf * Point::new(0.0, v)).y;
    let x = |v: f64| (t.xf * Point::new(v, 0.0)).x;
    let lines: Vec<Value> = splinx_text::line_guides(db, t, &layout)
        .iter()
        .map(|l| {
            json!({
                "baseline": y(l.baseline), "xHeight": y(l.x_height), "capHeight": y(l.cap_height),
                "ascender": y(l.ascender), "descender": y(l.descender), "x0": x(l.x0), "x1": x(l.x1),
            })
        })
        .collect();
    let plain = t.plain_text();
    let glyphs: Vec<Value> = layout
        .glyphs
        .iter()
        .filter(|g| g.marker.is_none())
        .filter_map(|g| {
            let r = g.outline.bounding_box();
            (r.width() > 0.0 && r.height() > 0.0).then(|| {
                let r = t.xf.transform_rect_bbox(r);
                json!({"char": g.source(&plain), "line": g.line, "x": r.x0, "y": r.y0, "width": r.width(), "height": r.height()})
            })
        })
        .collect();
    Ok(json!({"lines": lines, "glyphs": glyphs}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn area_text(s: &mut Session, text: &str) -> u64 {
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let r = s.execute("text.create", &json!({"x": 100, "y": 50, "area": {"width": 200, "height": 200}, "text": text, "size": 20})).unwrap();
        r["id"].as_u64().unwrap()
    }

    fn line_starts(s: &Session, id: u64) -> Vec<f64> {
        let st = s.doc().unwrap();
        let Some(splinx_doc::NodeKind::Text(t)) = st.doc.node(splinx_doc::NodeId(id)).map(|n| &n.kind) else { panic!() };
        let l = splinx_text::layout(splinx_text::FontDb::global(), t);
        l.lines.iter().map(|l| l.x0).collect()
    }

    #[test]
    fn optical_margin_hangs_a_quote_outside_the_frame_and_toggles_in_one_step() {
        let mut s = Session::new();
        let id = area_text(&mut s, "\u{201C}Quoted\nPlain");
        let before = line_starts(&s, id);
        let r = s.execute("type.opticalMargin", &json!({})).unwrap();
        assert_eq!(r["on"], true);
        let after = line_starts(&s, id);
        // the opening quote hangs out by 0.3 of its advance; a line starting with P does not move
        assert!(after[0] < before[0] - 1.0, "{before:?} → {after:?}");
        assert!((after[1] - before[1]).abs() < 1e-9, "{before:?} → {after:?}");
        let r = s.execute("type.opticalMargin", &json!({})).unwrap();
        assert_eq!(r["on"], false);
        assert_eq!(line_starts(&s, id), before);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(line_starts(&s, id), after, "one undo step each");
    }

    #[test]
    fn glyph_guides_stack_the_heights_of_a_line() {
        let mut s = Session::new();
        let id = area_text(&mut s, "Hxg");
        let r = s.execute("text.glyphGuides", &json!({"id": id})).unwrap();
        let l = &r["lines"][0];
        let h = |k: &str| l[k].as_f64().unwrap();
        // y down: ascender above cap height above x-height above the baseline above the descender
        assert!(h("ascender") < h("capHeight") && h("capHeight") < h("xHeight") && h("xHeight") < h("baseline"), "{l}");
        assert!(h("baseline") < h("descender"), "{l}");
        let glyphs = r["glyphs"].as_array().unwrap();
        assert_eq!(glyphs.len(), 3);
        // the H stands on the baseline and reaches its cap height
        let hy = glyphs[0]["y"].as_f64().unwrap() + glyphs[0]["height"].as_f64().unwrap();
        assert!((hy - h("baseline")).abs() < 0.5, "{hy} vs {l}");
        assert!((glyphs[0]["y"].as_f64().unwrap() - h("capHeight")).abs() < 0.8, "{l}");
    }
}
