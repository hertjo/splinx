//! The Touch Type tool: click a character of any type to select it, then drag inside its box to
//! move it, the top-right corner to scale it, the right side to stretch it, the top side to make
//! it taller, or the round handle above it to turn it. The text stays text: each drag previews
//! `type.touch` and commits it as one undo step.

use serde_json::{Value, json};
use splinx_doc::hit::hit_test;
use splinx_doc::{NodeId, NodeKind, TextObject};
use splinx_geom::{BezPath, Point};
use splinx_text::FontDb;

use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext};

/// The handle a drag started on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    Move,
    Scale,
    ScaleX,
    ScaleY,
    Rotate,
}

#[derive(Clone, Debug)]
struct Drag {
    handle: Handle,
    start: Point,
    /// The character's box on the page when the drag started.
    quad: [Point; 4],
    started: bool,
}

#[derive(Default)]
pub struct TouchTypeTool {
    /// The picked character: (text object, byte offset). It counts only while its text object
    /// is selected (`active`), so deselecting hides its box.
    sel: Option<(NodeId, usize)>,
    drag: Option<Drag>,
}

const BLUE: [u8; 3] = [79, 128, 255];

fn text<'a>(cx: &'a ToolContext, id: NodeId) -> Option<&'a TextObject> {
    match &cx.doc.node(id)?.kind {
        NodeKind::Text(t) => Some(t),
        _ => None,
    }
}

/// The box of character `i` of text `id` on the page.
fn quad(cx: &ToolContext, id: NodeId, i: usize) -> Option<[Point; 4]> {
    let t = text(cx, id)?;
    let lay = splinx_text::layout(FontDb::global(), t);
    splinx_text::char_box(t, &lay, i).map(|q| q.map(|p| t.xf * p))
}

fn inside(q: &[Point; 4], p: Point) -> bool {
    // Convex quad: p is on the same side of every edge.
    let mut sign = 0.0;
    for k in 0..4 {
        let (a, b) = (q[k], q[(k + 1) % 4]);
        let c = (b - a).cross(p - a);
        if c.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

fn mid(a: Point, b: Point) -> Point {
    a.midpoint(b)
}

/// Where the handles are: (handle, point).
fn handles(q: &[Point; 4], zoom: f64) -> [(Handle, Point); 4] {
    let up = q[3] - q[0];
    let l = up.hypot().max(1e-9);
    let top_mid = mid(q[2], q[3]);
    [
        (Handle::Scale, q[2]),
        (Handle::ScaleX, mid(q[1], q[2])),
        (Handle::ScaleY, top_mid),
        (Handle::Rotate, top_mid + up / l * (14.0 / zoom.max(1e-9))),
    ]
}

impl TouchTypeTool {
    /// The picked character while its text object is still selected: deselecting the text (Select ›
    /// Deselect, a click on empty canvas with another tool, an undo) drops the box and its handles.
    fn active(&self, cx: &ToolContext) -> Option<(NodeId, usize)> {
        self.sel.filter(|(id, _)| cx.selection.contains(*id))
    }

    /// The character under `p`: (text, byte).
    fn char_at(cx: &ToolContext, p: Point) -> Option<(NodeId, usize)> {
        let h = hit_test(cx.doc, p, cx.hit_options())?;
        let t = text(cx, h.leaf)?;
        let lay = splinx_text::layout(FontDb::global(), t);
        let plain = t.plain_text();
        let mut best: Option<(f64, usize)> = None;
        for (i, ch) in plain.char_indices() {
            if ch.is_whitespace() {
                continue;
            }
            let Some(q) = splinx_text::char_box(t, &lay, i).map(|q| q.map(|v| t.xf * v)) else { continue };
            if inside(&q, p) {
                return Some((h.leaf, i));
            }
            let c = Point::new((q[0].x + q[2].x) / 2.0, (q[0].y + q[2].y) / 2.0);
            let d = (c - p).hypot();
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| (h.leaf, i))
    }

    fn params(&self, d: &Drag, p: Point) -> Value {
        let Some((id, i)) = self.sel else { return Value::Null };
        let q = d.quad;
        let mut v = json!({"id": id.0, "index": i});
        match d.handle {
            Handle::Move => {
                v["dx"] = json!(p.x - d.start.x);
                v["dy"] = json!(p.y - d.start.y);
            }
            Handle::Scale => {
                let (a, b) = ((d.start - q[0]).hypot(), (p - q[0]).hypot());
                let k = if a > 1e-9 { (b / a).max(0.05) } else { 1.0 };
                v["scaleX"] = json!(k);
                v["scaleY"] = json!(k);
            }
            Handle::ScaleX | Handle::ScaleY => {
                let axis = if d.handle == Handle::ScaleX { q[1] - q[0] } else { q[3] - q[0] };
                let l = axis.hypot().max(1e-9);
                let u = axis / l;
                let (a, b) = ((d.start - q[0]).dot(u), (p - q[0]).dot(u));
                let k = if a.abs() > 1e-9 { (b / a).max(0.05) } else { 1.0 };
                v[if d.handle == Handle::ScaleX { "scaleX" } else { "scaleY" }] = json!(k);
            }
            Handle::Rotate => {
                let c = Point::new((q[0].x + q[2].x) / 2.0, (q[0].y + q[2].y) / 2.0);
                // Counter-clockwise on the page (y grows down).
                let ang = |r: Point| (-(r.y - c.y)).atan2(r.x - c.x).to_degrees();
                let mut a = ang(p) - ang(d.start);
                if a > 180.0 {
                    a -= 360.0;
                } else if a < -180.0 {
                    a += 360.0;
                }
                v["rotate"] = json!(a);
            }
        }
        v
    }
}

impl Tool for TouchTypeTool {
    fn id(&self) -> &'static str {
        "touchType"
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        let p = ev.pos;
        match ev.kind {
            PointerKind::Down => {
                // A handle or the box of the selected character, else another character.
                if let Some((id, i)) = self.active(cx)
                    && let Some(q) = quad(cx, id, i)
                {
                    let tol = cx.tol(6.0);
                    let on = handles(&q, cx.zoom).into_iter().find(|(_, h)| (*h - p).hypot() <= tol).map(|(k, _)| k);
                    let handle = on.or_else(|| inside(&q, p).then_some(Handle::Move));
                    if let Some(handle) = handle {
                        self.drag = Some(Drag { handle, start: p, quad: q, started: false });
                        return vec![];
                    }
                }
                match Self::char_at(cx, p) {
                    Some((id, i)) => {
                        self.sel = Some((id, i));
                        let q = quad(cx, id, i);
                        self.drag = q.map(|quad| Drag { handle: Handle::Move, start: p, quad, started: false });
                        vec![Action::Exec("select.set".into(), json!({"ids": [id.0]}))]
                    }
                    None => {
                        self.sel = None;
                        vec![]
                    }
                }
            }
            PointerKind::Drag => {
                let Some(mut d) = self.drag.clone() else { return vec![] };
                if !d.started && (p - d.start).hypot() < cx.tol(2.0) {
                    return vec![];
                }
                let mut out = vec![];
                if !d.started {
                    d.started = true;
                    out.push(Action::Begin("Touch Type".into()));
                }
                out.push(Action::Preview("type.touch".into(), self.params(&d, p)));
                self.drag = Some(d);
                out
            }
            PointerKind::Up => match self.drag.take() {
                Some(d) if d.started => vec![Action::Commit],
                _ => vec![],
            },
            _ => vec![],
        }
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let Some((id, i)) = self.active(cx) else { return vec![] };
        let Some(q) = quad(cx, id, i) else { return vec![] };
        let mut box_path = BezPath::new();
        box_path.move_to(q[0]);
        for v in &q[1..] {
            box_path.line_to(*v);
        }
        box_path.close_path();
        let mut o = vec![Overlay::Path { path: box_path, color: BLUE, width: 1.0, dashed: false }];
        let hs = handles(&q, cx.zoom);
        o.push(Overlay::Line { a: mid(q[2], q[3]), b: hs[3].1, color: BLUE, dashed: false });
        for (k, h) in hs {
            match k {
                Handle::Rotate => o.push(Overlay::Handle { p: h, color: BLUE }),
                _ => o.push(Overlay::Anchor { p: h, color: BLUE, filled: false, size: 7.0 }),
            }
        }
        o
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _: Mods) -> Cursor {
        if let Some((id, i)) = self.active(cx)
            && let Some(q) = quad(cx, id, i)
        {
            let tol = cx.tol(6.0);
            match handles(&q, cx.zoom).into_iter().find(|(_, h)| (*h - p).hypot() <= tol).map(|(k, _)| k) {
                Some(Handle::Rotate) => return Cursor::Rotate,
                Some(Handle::ScaleX) => return Cursor::ResizeH,
                Some(Handle::ScaleY) => return Cursor::ResizeV,
                Some(_) => return Cursor::ResizeNeSw,
                None if inside(&q, p) => return Cursor::Move,
                None => {}
            }
        }
        Cursor::Text
    }

    fn options(&self) -> Value {
        match self.sel {
            Some((id, i)) => json!({"text": id.0, "index": i}),
            None => json!({"text": null}),
        }
    }

    /// `select {text, index}`: pick a character as a click would (agents, tests). Its box shows
    /// while the text object is selected (`select.set`).
    fn set_option(&mut self, key: &str, v: &Value) {
        if key == "select" {
            self.sel = match (v.get("text").and_then(Value::as_u64), v.get("index").and_then(Value::as_u64)) {
                (Some(t), Some(i)) => Some((NodeId(t), i as usize)),
                _ => None,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{cx, paint};
    use splinx_doc::{CharStyle, Document, Node, Selection};

    fn doc() -> (Document, NodeId) {
        let mut d = Document::new(500.0, 500.0);
        let l = d.layers[0].id;
        let id = d.alloc_id();
        let t = TextObject::point(Point::new(100.0, 100.0), "Wave", CharStyle { size: 40.0, ..Default::default() });
        d.insert(Some(l), 0, Node::new(id, NodeKind::Text(Box::new(t)))).unwrap();
        (d, id)
    }

    #[test]
    fn click_selects_a_character_and_a_drag_previews_a_move() {
        let (d, id) = doc();
        let (sel, p) = (Selection::default(), paint());
        let c = cx(&d, &sel, &p);
        let mut tool = TouchTypeTool::default();
        // Into the "a" (the second character).
        let q = quad(&c, id, 1).unwrap();
        let at = Point::new((q[0].x + q[2].x) / 2.0, (q[0].y + q[2].y) / 2.0);
        let a = tool.pointer(&c, &PointerEvent::new(PointerKind::Down, at.x, at.y));
        assert_eq!(tool.sel, Some((id, 1)));
        assert!(matches!(&a[0], Action::Exec(cmd, _) if cmd == "select.set"));
        let a = tool.pointer(&c, &PointerEvent::new(PointerKind::Drag, at.x + 5.0, at.y - 8.0));
        assert_eq!(a[0], Action::Begin("Touch Type".into()));
        let Action::Preview(cmd, v) = &a[1] else { panic!("{a:?}") };
        assert_eq!(cmd, "type.touch");
        assert_eq!((v["index"].as_u64(), v["dx"].as_f64(), v["dy"].as_f64()), (Some(1), Some(5.0), Some(-8.0)));
        assert_eq!(tool.pointer(&c, &PointerEvent::new(PointerKind::Up, at.x + 5.0, at.y - 8.0)), vec![Action::Commit]);
        // The click selected the text (select.set): the box and its four handles.
        let mut sel = Selection::default();
        sel.set([id]);
        let c = cx(&d, &sel, &p);
        let o = tool.overlays(&c);
        assert_eq!(o.iter().filter(|o| matches!(o, Overlay::Anchor { .. })).count(), 3);
        assert_eq!(o.iter().filter(|o| matches!(o, Overlay::Handle { .. })).count(), 1);
    }

    /// Deselecting the text hides the character's box, and a press where the box was no longer
    /// grabs it.
    #[test]
    fn deselecting_the_text_drops_the_box() {
        let (d, id) = doc();
        let p = paint();
        let mut tool = TouchTypeTool::default();
        tool.set_option("select", &json!({"text": id.0, "index": 1}));
        let mut sel = Selection::default();
        sel.set([id]);
        assert!(!tool.overlays(&cx(&d, &sel, &p)).is_empty());
        let q = quad(&cx(&d, &sel, &p), id, 1).unwrap();
        let none = Selection::default();
        let c = cx(&d, &none, &p);
        assert!(tool.overlays(&c).is_empty());
        assert_eq!(tool.cursor(&c, q[2], Mods::default()), Cursor::Text);
        // The corner handle is gone: a press there picks a character again instead of scaling.
        let a = tool.pointer(&c, &PointerEvent::new(PointerKind::Down, q[2].x, q[2].y));
        assert!(matches!(a.first(), Some(Action::Exec(cmd, _)) if cmd == "select.set"), "{a:?}");
    }

    #[test]
    fn handles_scale_and_turn() {
        let (d, id) = doc();
        let (mut sel, p) = (Selection::default(), paint());
        sel.set([id]);
        let c = cx(&d, &sel, &p);
        let mut tool = TouchTypeTool::default();
        tool.set_option("select", &json!({"text": id.0, "index": 0}));
        let q = quad(&c, id, 0).unwrap();
        // The top-right corner, dragged outwards: a uniform scale above 1.
        let corner = q[2];
        tool.pointer(&c, &PointerEvent::new(PointerKind::Down, corner.x, corner.y));
        let far = q[0] + (corner - q[0]) * 1.5;
        let a = tool.pointer(&c, &PointerEvent::new(PointerKind::Drag, far.x, far.y));
        let Action::Preview(_, v) = &a[1] else { panic!() };
        assert!((v["scaleX"].as_f64().unwrap() - 1.5).abs() < 1e-9 && v["scaleX"] == v["scaleY"], "{v}");
        tool.pointer(&c, &PointerEvent::new(PointerKind::Up, far.x, far.y));
        // The round handle, dragged a quarter turn round the centre: about 90° clockwise = -90.
        let rot = handles(&q, 1.0)[3].1;
        let cen = Point::new((q[0].x + q[2].x) / 2.0, (q[0].y + q[2].y) / 2.0);
        tool.pointer(&c, &PointerEvent::new(PointerKind::Down, rot.x, rot.y));
        let r = (rot - cen).hypot();
        let a = tool.pointer(&c, &PointerEvent::new(PointerKind::Drag, cen.x + r, cen.y));
        let Action::Preview(_, v) = &a[1] else { panic!() };
        assert!((v["rotate"].as_f64().unwrap() + 90.0).abs() < 1.0, "{v}");
    }
}
