//! Connector tool (Shift+C): press on an object, drag to another and let go: a connector joins them
//! (`connector.create`) and follows both from then on. While dragging, a line runs from the first object to the
//! pointer and the object it would join is outlined. Options: `route` (straight, elbow, curved) and `arrow` (end,
//! start, both, none).

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::hit::{HitOptions, hit_test};
use splinx_geom::{Point, Rect};

use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext};

const BLUE: [u8; 3] = [59, 91, 219];

/// Create the connector tool by id.
pub fn create(id: &str) -> Option<Box<dyn Tool>> {
    (id == "connector").then(|| Box::new(ConnectorTool::default()) as Box<dyn Tool>)
}

#[derive(Default)]
pub struct ConnectorTool {
    /// The object the drag started on.
    from: Option<NodeId>,
    /// The pointer while dragging.
    at: Option<Point>,
    /// The object under the pointer (not a connector).
    hover: Option<NodeId>,
    route: Option<String>,
    arrow: Option<String>,
}

/// The object a click at `p` means: the top-level object (outside any layer) under it, not a connector.
fn object_at(cx: &ToolContext, p: Point) -> Option<NodeId> {
    let hit = hit_test(cx.doc, p, HitOptions { tol: 4.0 / cx.zoom, outline: cx.outline, ..Default::default() })?;
    let id = hit.ancestry.get(hit.layers).copied().unwrap_or(hit.leaf);
    cx.doc.node(id).filter(|n| n.connector.is_none() && n.geometric_bounds().is_some()).map(|_| id)
}

fn bounds(cx: &ToolContext, id: NodeId) -> Option<Rect> {
    cx.doc.node(id).and_then(|n| n.geometric_bounds())
}

impl Tool for ConnectorTool {
    fn id(&self) -> &'static str {
        "connector"
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        match ev.kind {
            PointerKind::Down => {
                self.from = object_at(cx, ev.pos);
                self.at = self.from.map(|_| ev.pos);
                vec![]
            }
            PointerKind::Drag => {
                if self.from.is_some() {
                    self.at = Some(ev.pos);
                    self.hover = object_at(cx, ev.pos).filter(|id| Some(*id) != self.from);
                }
                vec![]
            }
            PointerKind::Move => {
                self.hover = object_at(cx, ev.pos);
                vec![]
            }
            PointerKind::Up => {
                let (from, to) = (self.from.take(), object_at(cx, ev.pos));
                self.at = None;
                self.hover = to;
                match (from, to) {
                    (Some(a), Some(b)) if a != b => {
                        let mut p = json!({"from": a.0, "to": b.0});
                        if let Some(r) = &self.route {
                            p["route"] = json!(r);
                        }
                        if let Some(a) = &self.arrow {
                            p["arrow"] = json!(a);
                        }
                        vec![Action::Exec("connector.create".into(), p)]
                    }
                    _ => vec![],
                }
            }
            _ => vec![],
        }
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let mut out = vec![];
        let outline = |r: Rect, out: &mut Vec<Overlay>| {
            let c = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)];
            for i in 0..4 {
                out.push(Overlay::Line { a: c[i], b: c[(i + 1) % 4], color: BLUE, dashed: false });
            }
        };
        if let Some(r) = self.hover.and_then(|id| bounds(cx, id)) {
            outline(r.inflate(3.0, 3.0), &mut out);
        }
        if let (Some(r), Some(at)) = (self.from.and_then(|id| bounds(cx, id)), self.at) {
            outline(r.inflate(3.0, 3.0), &mut out);
            out.push(Overlay::Line { a: r.center(), b: at, color: BLUE, dashed: true });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    fn options(&self) -> Value {
        json!({"route": self.route.as_deref().unwrap_or("straight"), "arrow": self.arrow.as_deref().unwrap_or("end")})
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let v = value.as_str().map(str::to_string);
        match key {
            "route" => self.route = v,
            "arrow" => self.arrow = v,
            _ => {}
        }
    }

    fn busy(&self) -> bool {
        self.from.is_some()
    }
}
