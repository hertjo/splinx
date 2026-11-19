//! Blend widgets: two round handles beside the spine of one selected blend, at the point halfway
//! along it, 16 screen pixels above and below. The upper one sets the blend's colour shift
//! (`colorShift`, -100 to 100), the lower one the strength of its easing (`ramp`, 0 to 100).
//! Dragging along the spine's direction changes the value by one per screen pixel from its value
//! at the press; each drag previews `object.blend.options` live and is one undo step, and a click
//! changes nothing. The Selection tool hits the widgets and the canvas draws them from the same
//! geometry.

use serde_json::json;
use splinx_doc::live::{Spine, blend_spine};
use splinx_doc::{Document, NodeId, NodeKind, Selection};
use splinx_geom::{Point, Vec2};

use crate::{Action, Overlay, ToolContext};

/// How far (screen px) a widget's centre sits above or below the spine's halfway point.
pub const OFFSET_PX: f64 = 16.0;
/// The widget's radius (screen px), as the canvas draws it.
pub const RADIUS_PX: f32 = 4.0;
/// How near (screen px) the pointer must be to hit a widget.
const HIT_PX: f64 = 5.0;

/// What a blend widget sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendControl {
    /// The upper widget: the colour shift.
    ColorShift,
    /// The lower widget: the easing strength.
    Easing,
}

impl BlendControl {
    /// The `object.blend.options` param this widget sets.
    pub fn key(self) -> &'static str {
        match self {
            Self::ColorShift => "colorShift",
            Self::Easing => "ramp",
        }
    }

    fn range(self) -> (f64, f64) {
        match self {
            Self::ColorShift => (-100.0, 100.0),
            Self::Easing => (0.0, 100.0),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::ColorShift => "Color Shift",
            Self::Easing => "Easing",
        }
    }
}

/// One widget of the selected blend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendWidget {
    pub id: NodeId,
    pub control: BlendControl,
    /// The spine's halfway point.
    pub on: Point,
    /// The widget's centre.
    pub at: Point,
    /// The spine's direction at `on` (unit length).
    pub along: Vec2,
    /// The value it sets, as it is now.
    pub value: f64,
}

impl BlendWidget {
    /// The widgets of the selection at `zoom` (screen px per point), `up` the document direction of
    /// the screen's up: the colour shift widget, then the easing widget. Empty unless the selection
    /// is one editable blend with two or more keys and a spine with length.
    pub fn of(doc: &Document, selection: &Selection, zoom: f64, up: Vec2) -> Vec<Self> {
        let usable = |v: f64| v.is_finite() && v > 0.0;
        let up_len = up.hypot();
        if !usable(zoom) || !usable(up_len) {
            return vec![];
        }
        let [id] = selection.objects[..] else { return vec![] };
        let Some(NodeKind::Blend { children, spec }) = doc.node(id).map(|n| &n.kind) else { return vec![] };
        if children.len() < 2 || !doc.is_editable(id) {
            return vec![];
        }
        let Some(spine) = blend_spine(children, spec).and_then(|(path, _)| Spine::new(&path)) else { return vec![] };
        if !usable(spine.length()) {
            return vec![];
        }
        let (on, angle) = spine.at(0.5);
        let along = Vec2::new(angle.cos(), angle.sin());
        if !(on.x.is_finite() && on.y.is_finite()) {
            return vec![];
        }
        let lift = up * (OFFSET_PX / zoom / up_len);
        let clamp = |v: f64, c: BlendControl| {
            let (lo, hi) = c.range();
            if v.is_finite() { v.clamp(lo, hi) } else { 0.0 }
        };
        vec![
            Self { id, control: BlendControl::ColorShift, on, at: on + lift, along, value: clamp(spec.color_shift, BlendControl::ColorShift) },
            Self { id, control: BlendControl::Easing, on, at: on - lift, along, value: clamp(spec.ease.ramp * 100.0, BlendControl::Easing) },
        ]
    }

    /// The widgets the tool in `cx` can drag.
    pub fn for_tool(cx: &ToolContext) -> Vec<Self> {
        Self::of(cx.doc, cx.selection, cx.zoom, screen_up(cx))
    }

    fn at_point(cx: &ToolContext, p: Point) -> Option<Self> {
        let d = |w: &Self| w.at.distance(p);
        Self::for_tool(cx).into_iter().filter(|w| d(w) <= cx.tol(HIT_PX)).min_by(|a, b| d(a).total_cmp(&d(b)))
    }
}

/// The document direction of the screen's up (the page's up without a window).
pub fn screen_up(cx: &ToolContext) -> Vec2 {
    cx.screen.map(|s| -s.down).filter(|v| v.x.is_finite() && v.y.is_finite() && v.hypot() > 0.0).unwrap_or(Vec2::new(0.0, -1.0))
}

/// Is `p` over a blend widget?
pub fn over_widget(cx: &ToolContext, p: Point) -> bool {
    BlendWidget::at_point(cx, p).is_some()
}

/// Dragging a blend widget: its value follows the pointer along the spine.
#[derive(Clone, Copy, Debug)]
pub struct BlendWidgetDrag {
    widget: BlendWidget,
    start: Point,
    at: Point,
    began: bool,
    value: f64,
}

impl BlendWidgetDrag {
    /// Start a drag when `p` is on a widget of the selection.
    pub fn hit(cx: &ToolContext, p: Point) -> Option<Self> {
        let widget = BlendWidget::at_point(cx, p)?;
        Some(Self { widget, start: p, at: p, began: false, value: widget.value })
    }

    pub fn drag(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        let mut out = vec![];
        if !self.began {
            if p.distance(self.start) < cx.tol(3.0) {
                return out;
            }
            self.began = true;
            out.push(Action::Begin("Blend Options".into()));
        }
        self.at = p;
        let w = &self.widget;
        let (lo, hi) = w.control.range();
        let px = (p - self.start).dot(w.along) * cx.zoom;
        self.value = (w.value + px).round().clamp(lo, hi);
        let mut params = json!({});
        params[w.control.key()] = json!(self.value);
        out.push(Action::Preview("object.blend.options".into(), params));
        out
    }

    pub fn finish(self) -> Vec<Action> {
        if self.began { vec![Action::Commit] } else { vec![] }
    }

    /// The value next to the pointer.
    pub fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        if !self.began {
            return vec![];
        }
        vec![Overlay::Measure { p: self.at, text: format!("{}: {}", self.widget.control.label(), self.value) }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use crate::{PointerEvent, PointerKind};
    use splinx_doc::live::BlendSpec;
    use splinx_doc::{Appearance, Node};
    use splinx_geom::{Rect, shapes};
    use std::sync::Arc;

    /// A blend of two 10 pt squares centred at (100, 200) and (300, 200).
    fn doc(spec: BlendSpec) -> (Document, NodeId) {
        let mut d = Document::new(500.0, 400.0);
        let l = d.layers[0].id;
        let (a, b, g) = (d.alloc_id(), d.alloc_id(), d.alloc_id());
        let sq = |id, x: f64| Arc::new(Node::path(id, shapes::rectangle(Rect::new(x - 5.0, 195.0, x + 5.0, 205.0)), Appearance::default_art()));
        d.insert(Some(l), 0, Node::new(g, NodeKind::Blend { children: vec![sq(a, 100.0), sq(b, 300.0)], spec })).unwrap();
        (d, g)
    }

    fn selected(id: NodeId) -> Selection {
        let mut s = Selection::default();
        s.add(id);
        s
    }

    #[test]
    fn widgets_sit_above_and_below_the_middle_of_the_spine() {
        let (d, g) = doc(BlendSpec { color_shift: 20.0, ..Default::default() });
        let w = BlendWidget::of(&d, &selected(g), 2.0, Vec2::new(0.0, -1.0));
        assert_eq!(w.len(), 2);
        assert_eq!((w[0].control, w[0].at, w[0].value), (BlendControl::ColorShift, Point::new(200.0, 192.0), 20.0));
        assert_eq!((w[1].control, w[1].at, w[1].value), (BlendControl::Easing, Point::new(200.0, 208.0), 0.0));
        assert!(BlendWidget::of(&d, &Selection::default(), 2.0, Vec2::new(0.0, -1.0)).is_empty());
    }

    #[test]
    fn dragging_along_the_spine_sets_the_value_in_one_step() {
        let (d, g) = doc(BlendSpec::default());
        let s = selected(g);
        let p = paint();
        let cx = cx(&d, &s, &p);
        let mut t = crate::create("selection");
        // The colour shift widget, 16 px above the middle at zoom 1.
        assert!(over_widget(&cx, Point::new(200.0, 184.0)));
        assert!(t.pointer(&cx, &PointerEvent::new(PointerKind::Down, 200.0, 184.0)).is_empty());
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 230.0, 190.0));
        assert_eq!(a[0], Action::Begin("Blend Options".into()));
        assert_eq!(a[1], Action::Preview("object.blend.options".into(), json!({"colorShift": 30.0})));
        assert!(t.overlays(&cx).iter().any(|o| matches!(o, Overlay::Measure { text, .. } if text == "Color Shift: 30")));
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 500.0, 190.0));
        assert_eq!(a[0], Action::Preview("object.blend.options".into(), json!({"colorShift": 100.0})), "clamped");
        assert_eq!(t.pointer(&cx, &PointerEvent::new(PointerKind::Up, 500.0, 190.0)), vec![Action::Commit]);
        // The easing widget below, dragged back past 0, stays at 0.
        let mut t = crate::create("selection");
        t.pointer(&cx, &PointerEvent::new(PointerKind::Down, 200.0, 216.0));
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 170.0, 216.0));
        assert_eq!(a[1], Action::Preview("object.blend.options".into(), json!({"ramp": 0.0})));
        let a = t.pointer(&cx, &PointerEvent::new(PointerKind::Drag, 260.0, 216.0));
        assert_eq!(a[0], Action::Preview("object.blend.options".into(), json!({"ramp": 60.0})));
        // A click changes nothing.
        let mut t = crate::create("selection");
        t.pointer(&cx, &PointerEvent::new(PointerKind::Down, 200.0, 216.0));
        assert!(t.pointer(&cx, &PointerEvent::new(PointerKind::Up, 200.0, 216.0)).is_empty());
    }
}
