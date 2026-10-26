//! UV Map panel (Window › UV Map): the selected solid's mesh laid out flat in UV space, every face's
//! edges at its texture coordinates. The islands (front, back, sides) are side by side, each at its own
//! coordinates, so one sees where art placed on an island (Map Art) lands on the solid.

use egui::{Sense, Ui, pos2, vec2};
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

/// The solid's mesh in UV space: every face's edges at its texture coordinates, over the art mapped onto
/// it. Front and back side by side on top, the sides' strip across below, each island at its own
/// coordinates (art reaching past an island is cut at its edge), drawn by the renderer so art keeps its
/// holes, and kept until the document changes.
fn uv_view(app: &mut SplinxApp, ui: &mut Ui, n: &Node) {
    use splinx_three::Island;
    controls(app, ui, n);
    ui.add_space(4.0);
    let t = Tokens::get(ui.ctx());
    let w = ui.available_width();
    let h = ui.available_height().max(140.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, t.input);
    let key = format!("uvmap:{}:{}:{}", app.session.active().map_or(0, |d| d.uid), app.session.active().map_or(0, |d| d.revision), n.id.0);
    let line = t.text;
    let labels = std::cell::RefCell::new(Vec::new());
    let tex = widgets::doc_preview(ui, &key, rect.size(), |w, h| {
        let map = splinx_effects::uv_map(n)?;
        let layout = layout(&map, w, h)?;
        *labels.borrow_mut() = layout.iter().map(|(i, _, at, _)| (*i, *at)).collect();
        Some(uv_doc(&map, &layout, w, h, line))
    });
    let Some(tex) = tex else {
        dim_label(ui, tl!("No UV map: this solid has no faces."));
        return;
    };
    ui.painter().image(tex.id(), rect, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
    // the islands' names (worked out again when the texture came from the cache)
    let placed = if labels.borrow().is_empty() {
        splinx_effects::uv_map(n)
            .and_then(|m| layout(&m, rect.width() as f64, rect.height() as f64))
            .map(|l| l.iter().map(|(i, _, at, _)| (*i, *at)).collect())
            .unwrap_or_default()
    } else {
        labels.take()
    };
    for (island, at) in placed {
        let name = match island {
            Island::Front => tl!("Front"),
            Island::Back => tl!("Back"),
            Island::Sides => tl!("Sides"),
            Island::Surface => tl!("Surface"),
        };
        painter_text(ui, rect.min + vec2(at[0] as f32, at[1] as f32 - LABEL + 2.0), name, t.text_dim);
    }
}

/// The unwrap method and the UV checker, set on the solid shown (by id: in a scene it isn't selected).
fn controls(app: &mut SplinxApp, ui: &mut Ui, n: &Node) {
    use splinx_three::Unwrap;
    let Some((index, e)) = n.appearance.effects.iter().enumerate().rev().find(|(_, e)| e.visible && splinx_effects::is_three_d(&e.id)) else {
        return;
    };
    let p = &e.params;
    let set = |app: &mut SplinxApp, params: serde_json::Value| {
        app.run("effect.setParams", serde_json::json!({"index": index, "item": null, "ids": [n.id.0], "params": params})).ok();
    };
    let current = p.get("unwrap").and_then(serde_json::Value::as_str).and_then(Unwrap::parse).unwrap_or_default();
    let labels: Vec<&str> = Unwrap::ALL.iter().map(|u| unwrap_label(*u)).collect();
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Unwrap"));
        if let Some(k) = widgets::dropdown(ui, ("uv-unwrap", n.id.0), unwrap_label(current), &labels, 130.0) {
            set(app, serde_json::json!({"unwrap": Unwrap::ALL[k].name()}));
        }
        // the checker: a map of its own, added or taken away (other maps stay)
        let maps: Vec<serde_json::Value> = p.get("maps").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
        let on = maps.iter().any(|m| m.get("checker").is_some());
        if widgets::check(ui, tl!("UV Checker"), on, true) {
            let mut maps: Vec<serde_json::Value> = maps.into_iter().filter(|m| m.get("checker").is_none()).collect();
            if !on {
                // squares about a sixteenth of the layout across
                let size = splinx_effects::uv_map(n)
                    .and_then(|m| {
                        let pts = m.faces.iter().flat_map(|(_, r)| r.iter().flatten());
                        let (lo, hi) = pts.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
                            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
                        });
                        (lo[0] <= hi[0]).then(|| ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 16.0).max(1.0))
                    })
                    .unwrap_or(20.0);
                maps.push(serde_json::json!({"checker": {"size": (size * 10.0).round() / 10.0}}));
            }
            set(app, serde_json::json!({"maps": maps}));
        }
    });
}

fn unwrap_label(u: splinx_three::Unwrap) -> &'static str {
    use splinx_three::Unwrap;
    match u {
        Unwrap::Auto => tl!("Automatic"),
        Unwrap::Smart => tl!("Smart (conformal)"),
        Unwrap::Box => tl!("Box"),
        Unwrap::Spherical => tl!("Spherical"),
        Unwrap::Cylindrical => tl!("Cylindrical"),
        Unwrap::Planar => tl!("Planar"),
    }
}

fn painter_text(ui: &Ui, at: egui::Pos2, text: &str, color: egui::Color32) {
    ui.painter().text(at, egui::Align2::LEFT_TOP, text, egui::FontId::proportional(10.0), color);
}

/// Room for an island's name above it (points).
const LABEL: f32 = 13.0;

/// Where each island goes in a `w` × `h` view: (island, its UV bounds' top-left, where that lands in the
/// view, the scale). Front and back side by side on top, the sides below, the whole fitted with margins.
type Placed = (splinx_three::Island, [f64; 2], [f64; 2], f64);

fn layout(map: &splinx_effects::UvMap, w: f64, h: f64) -> Option<Vec<Placed>> {
    use splinx_three::Island;
    let bounds = |i: Island| {
        let pts = map.faces.iter().filter(|(j, _)| *j == i).flat_map(|(_, r)| r.iter().flatten());
        let (lo, hi) = pts.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
        });
        (lo[0] <= hi[0]).then_some((lo, hi))
    };
    let top: Vec<(Island, [f64; 2], [f64; 2])> =
        [Island::Front, Island::Back].into_iter().filter_map(|i| bounds(i).map(|(lo, hi)| (i, lo, hi))).collect();
    // the long islands, one row each: the sides' strip, a whole surface's packed charts
    let below: Vec<(Island, [f64; 2], [f64; 2])> =
        [Island::Sides, Island::Surface].into_iter().filter_map(|i| bounds(i).map(|(lo, hi)| (i, lo, hi))).collect();
    if top.is_empty() && below.is_empty() {
        return None;
    }
    let size = |lo: [f64; 2], hi: [f64; 2]| [(hi[0] - lo[0]).max(1e-6), (hi[1] - lo[1]).max(1e-6)];
    let top_w: f64 = top.iter().map(|(_, lo, hi)| size(*lo, *hi)[0]).sum();
    let top_h = top.iter().map(|(_, lo, hi)| size(*lo, *hi)[1]).fold(0.0, f64::max);
    let below_w = below.iter().map(|(_, lo, hi)| size(*lo, *hi)[0]).fold(0.0, f64::max);
    let below_h: f64 = below.iter().map(|(_, lo, hi)| size(*lo, *hi)[1]).sum();
    // gaps and labels are in view points, so the scale solves around them
    let (margin, gap, label) = (10.0, 14.0, f64::from(LABEL));
    let rows = usize::from(!top.is_empty()) + below.len();
    let room_w = (w - 2.0 * margin).max(1.0);
    let room_h = (h - 2.0 * margin - rows as f64 * label - (rows.saturating_sub(1)) as f64 * gap).max(1.0);
    let top_room = room_w - gap * (top.len().saturating_sub(1)) as f64;
    let scale = [top_room / top_w.max(1e-6), room_w / below_w.max(1e-6), room_h / (top_h + below_h).max(1e-6)]
        .into_iter()
        .filter(|s| s.is_finite() && *s > 0.0)
        .fold(f64::INFINITY, f64::min);
    let mut out = vec![];
    let mut y = margin + label;
    let mut x = margin;
    for (i, lo, hi) in &top {
        out.push((*i, *lo, [x, y], scale));
        x += size(*lo, *hi)[0] * scale + gap;
    }
    if !top.is_empty() {
        y += top_h * scale + gap + label;
    }
    for (i, lo, hi) in &below {
        out.push((*i, *lo, [margin, y], scale));
        y += size(*lo, *hi)[1] * scale + gap + label;
    }
    Some(out)
}

/// The view as a document: per island, the art mapped onto it (cut at the island's bounds) under its
/// faces' edges.
fn uv_doc(map: &splinx_effects::UvMap, layout: &[Placed], w: f64, h: f64, line: egui::Color32) -> splinx_doc::Document {
    use splinx_doc::color::{Color, Paint};
    use splinx_doc::{Appearance, Document, NodeKind};
    use splinx_geom::{FillRule, PathData, Point, SubPath};
    use std::sync::Arc;
    let mut doc = Document::new(w, h);
    let layer = doc.layers[0].id;
    let poly = |rings: &[Vec<[f64; 2]>], to: &dyn Fn([f64; 2]) -> Point| {
        PathData::new(rings.iter().map(|r| SubPath::polyline(&r.iter().map(|q| to(*q)).collect::<Vec<_>>(), true)).collect())
    };
    let edge = Color::rgb(f32::from(line.r()) / 255.0, f32::from(line.g()) / 255.0, f32::from(line.b()) / 255.0);
    for (island, lo, at, scale) in layout {
        let to = |q: [f64; 2]| Point::new(at[0] + (q[0] - lo[0]) * scale, at[1] + (q[1] - lo[1]) * scale);
        let faces: Vec<&Vec<Vec<[f64; 2]>>> = map.faces.iter().filter(|(i, _)| i == island).map(|(_, r)| r).collect();
        let (blo, bhi) = faces.iter().flat_map(|r| r.iter().flatten()).fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
            ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
        });
        // the art, cut at the island's bounds
        let mut art: Vec<Arc<splinx_doc::Node>> = vec![];
        let mut clip =
            splinx_doc::Node::path(doc.alloc_id(), poly(&[vec![blo, [bhi[0], blo[1]], bhi, [blo[0], bhi[1]]]], &to), Appearance::default());
        if let NodeKind::Path { clipping, .. } = &mut clip.kind {
            *clipping = true;
        }
        art.push(Arc::new(clip));
        for (_, shapes) in map.art.iter().filter(|(i, _)| i.is_none_or(|i| i == *island)) {
            for s in shapes {
                let mut ap = Appearance::basic(Paint::solid(Color::rgb(s.rgb[0] as f32, s.rgb[1] as f32, s.rgb[2] as f32)), Paint::None, 0.0);
                if let Some(f) = ap.fill_mut() {
                    f.opacity = s.alpha as f32;
                }
                let mut node = splinx_doc::Node::path(doc.alloc_id(), poly(&s.contours, &to), ap);
                if let NodeKind::Path { rule, .. } = &mut node.kind {
                    *rule = FillRule::EvenOdd;
                }
                art.push(Arc::new(node));
            }
        }
        if art.len() > 1 {
            let mut g = splinx_doc::Node::group(doc.alloc_id(), art);
            if let NodeKind::Group { clip, .. } = &mut g.kind {
                *clip = true;
            }
            let _ = doc.insert(Some(layer), usize::MAX, g);
        }
        // the faces' edges on top
        for rings in faces {
            let ap = Appearance::basic(Paint::None, Paint::solid(edge), 0.6);
            let id = doc.alloc_id();
            let _ = doc.insert(Some(layer), usize::MAX, splinx_doc::Node::path(id, poly(rings, &to), ap));
        }
    }
    doc
}

#[cfg(test)]
pub(crate) fn layout_for_tests(map: &splinx_effects::UvMap, w: f64, h: f64) -> Option<Vec<Placed>> {
    layout(map, w, h)
}

#[cfg(test)]
pub(crate) fn doc_for_tests(map: &splinx_effects::UvMap, placed: &[Placed], w: f64, h: f64) -> splinx_doc::Document {
    uv_doc(map, placed, w, h, egui::Color32::WHITE)
}
