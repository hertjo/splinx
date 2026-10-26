//! UV Map panel (Window › UV Map): the selected solid's mesh laid out flat in UV space, every face's
//! edges at its texture coordinates. The islands (front, back, sides) are side by side, each at its own
//! coordinates, so one sees where art placed on an island (Map Art) lands on the solid.

use egui::{Sense, Stroke, Ui, pos2, vec2};
use splinx_doc::Node;

use super::first_selected;
use crate::SplinxApp;
use crate::theme::Tokens;
use crate::widgets::dim_label;

/// The panel id (Window › UV Map).
pub const ID: &str = "uvMap";

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let Some(n) = first_selected(app) else {
        dim_label(ui, tl!("Select a 3D solid to see its UV map."));
        return;
    };
    if splinx_effects::uv_map(&n).is_none() {
        let scene = n.appearance.effects.iter().any(|e| e.visible && e.id == splinx_effects::THREE_D_SCENE);
        dim_label(
            ui,
            if scene {
                tl!("A scene: select one of its solids (Direct Selection) to see its UV map.")
            } else {
                tl!("Select a 3D solid (Extrude, Revolve or Inflate) to see its UV map.")
            },
        );
        return;
    }
    uv_view(app, ui, &n);
}

/// The solid's mesh in UV space: every face's edges at its texture coordinates, the islands (front,
/// back, sides) side by side, each at its own coordinates, so one sees where art placed on an island
/// lands on the solid.
fn uv_view(app: &SplinxApp, ui: &mut Ui, n: &Node) {
    use std::cell::RefCell;
    type Map = Vec<(splinx_three::Island, Vec<Vec<[f64; 2]>>)>;
    type Cached = Option<((u64, u64, u64), std::rc::Rc<Map>)>;
    thread_local! {
        // the last mesh shown, by document, revision and object (rebuilt only after an edit)
        static CACHE: RefCell<Cached> = const { RefCell::new(None) };
    }
    let key = (app.session.active().map_or(0, |d| d.uid), app.session.active().map_or(0, |d| d.revision), n.id.0);
    let map = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        match c.as_ref() {
            Some((k, m)) if *k == key => Some(m.clone()),
            _ => {
                let m = std::rc::Rc::new(splinx_effects::uv_map(n)?);
                *c = Some((key, m.clone()));
                Some(m)
            }
        }
    });
    let Some(map) = map.filter(|m| !m.is_empty()) else {
        dim_label(ui, tl!("No UV map: this solid has no faces."));
        return;
    };
    // each island's bounds, then the islands left to right with a gap
    let islands = [splinx_three::Island::Front, splinx_three::Island::Back, splinx_three::Island::Sides];
    let bounds: Vec<(splinx_three::Island, [f64; 2], [f64; 2])> = islands
        .iter()
        .filter_map(|i| {
            let pts = map.iter().filter(|(j, _)| j == i).flat_map(|(_, r)| r.iter().flatten());
            let (lo, hi) = pts.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
                ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
            });
            (lo[0] <= hi[0]).then_some((*i, lo, hi))
        })
        .collect();
    let tall = bounds.iter().map(|(_, lo, hi)| hi[1] - lo[1]).fold(1.0, f64::max);
    let gap = 0.12 * tall;
    let mut x = 0.0;
    let placed: Vec<(splinx_three::Island, [f64; 2], f64)> = bounds
        .iter()
        .map(|(i, lo, hi)| {
            let at = x;
            x += (hi[0] - lo[0]) + gap;
            (*i, *lo, at)
        })
        .collect();
    let width = (x - gap).max(1.0);
    let t = Tokens::get(ui.ctx());
    // the panel's whole room
    let w = ui.available_width();
    let label_h = 14.0;
    let h = ui.available_height().max(120.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, t.input);
    let inner = rect.shrink2(vec2(8.0, 8.0));
    let area = egui::Rect::from_min_max(pos2(inner.left(), inner.top() + label_h), inner.max);
    let scale = (area.width() as f64 / width).min(area.height() as f64 / tall);
    let stroke = Stroke::new(0.6, t.text);
    for (island, lo, at) in &placed {
        let to = |q: &[f64; 2]| pos2(area.left() + ((at + q[0] - lo[0]) * scale) as f32, area.top() + ((q[1] - lo[1]) * scale) as f32);
        painter.text(pos2(to(lo).x, inner.top()), egui::Align2::LEFT_TOP, tl!(island_label(*island)), egui::FontId::proportional(10.0), t.text_dim);
        for (_, rings) in map.iter().filter(|(j, _)| j == island) {
            for ring in rings {
                let mut pts: Vec<egui::Pos2> = ring.iter().map(to).collect();
                if let Some(first) = pts.first().copied() {
                    pts.push(first);
                }
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
    }
}

fn island_label(i: splinx_three::Island) -> &'static str {
    match i {
        splinx_three::Island::Front => "Front",
        splinx_three::Island::Back => "Back",
        splinx_three::Island::Sides => "Sides",
    }
}
