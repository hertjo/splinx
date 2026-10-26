//! UV Map panel (Window › UV Map): the selected solid's mesh laid out flat in UV space, every face's
//! edges at its texture coordinates. The islands (front, back, sides) are side by side, each at its own
//! coordinates, so one sees where art placed on an island (Map Art) lands on the solid.

use egui::{Sense, Stroke, Ui, pos2, vec2};
use splinx_doc::Node;

use super::first_selected;
use crate::SplinxApp;
use crate::theme::Tokens;
use crate::widgets::{self, dim_label};

/// The panel id (Window › UV Map).
pub const ID: &str = "uvMap";

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let Some(n) = first_selected(app) else {
        dim_label(ui, tl!("Select a 3D solid to see its UV map."));
        return;
    };
    if splinx_effects::uv_map(&n).is_some() {
        uv_view(app, ui, &n);
        return;
    }
    // a scene: its solids as tabs (clicking one on the canvas selects the whole scene)
    let solids = solids_in(&n);
    if solids.is_empty() {
        dim_label(ui, tl!("Select a 3D solid (Extrude, Revolve or Inflate) to see its UV map."));
        return;
    }
    let id = egui::Id::new(("uv-map-member", n.id.0));
    let current = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(solids.len() - 1);
    let labels: Vec<String> = solids.iter().enumerate().map(|(k, s)| label(s, k)).collect();
    let chosen = if solids.len() <= 4 {
        widgets::tab_bar(ui, &labels.iter().map(String::as_str).collect::<Vec<_>>(), current)
    } else {
        let mut pick = None;
        egui::ComboBox::from_id_salt(id).selected_text(&labels[current]).show_ui(ui, |ui| {
            for (k, l) in labels.iter().enumerate() {
                if ui.selectable_label(k == current, l).clicked() {
                    pick = Some(k);
                }
            }
        });
        pick
    };
    let current = chosen.unwrap_or(current);
    ui.data_mut(|d| d.insert_temp(id, current));
    ui.add_space(4.0);
    uv_view(app, ui, &solids[current]);
}

/// The solids in a scene (its members with a 3D solid, in nested groups too), in paint order.
fn solids_in(n: &Node) -> Vec<Node> {
    let mut out = vec![];
    for c in n.children().into_iter().flatten() {
        if splinx_effects::uv_map(c).is_some() {
            out.push((**c).clone());
        } else if c.children().is_some() {
            out.extend(solids_in(c));
        }
    }
    out
}

/// A solid's tab: its name, else its kind and number.
fn label(n: &Node, k: usize) -> String {
    if let Some(name) = n.name.as_deref().filter(|s| !s.trim().is_empty()) {
        return name.to_string();
    }
    let kind = n.appearance.effects.iter().rev().find(|e| e.visible && splinx_effects::is_three_d(&e.id)).map_or("Solid", |e| match e.id.as_str() {
        splinx_effects::THREE_D_EXTRUDE => "Extrude",
        splinx_effects::THREE_D_REVOLVE => "Revolve",
        splinx_effects::THREE_D_INFLATE => "Inflate",
        _ => "Solid",
    });
    format!("{} {}", tl!(kind), k + 1)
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
