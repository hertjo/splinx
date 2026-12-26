//! 3D and Materials panel: the selected object's 3D effect (Effect › 3D and Materials) edited
//! live. The object's kind (Plane, Extrude, Revolve, Inflate) and its options; a trackball that
//! turns it as it is dragged (Shift: about the view axis) with X/Y/Z fields and view presets; and
//! a light ball whose bulb is dragged to move the light, with the light's strength, the ambient
//! light and the highlight. Every drag previews live and is one undo step.

use egui::{Color32, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Map, Value, json};
use splinx_doc::Node;
use splinx_effects::{
    THREE_D_DETAIL, THREE_D_EXTRUDE, THREE_D_INFLATE, THREE_D_MODEL, THREE_D_REVOLVE, THREE_D_ROTATE, THREE_D_SCENE, THREE_D_SPLATS, is_three_d,
    merged_params,
};
use splinx_three::{Camera, Light, Lighting, shade};

use super::{first_selected, live_run};
use crate::SplinxApp;
use crate::theme::Tokens;
use crate::widgets::{self, Live, dim_label, pointer_phase};

/// The panel id (Window › 3D and Materials).
pub const ID: &str = "threeD";

/// The object's kinds, as the panel's buttons show them.
const KINDS: [(&str, &str); 4] =
    [("Plane", THREE_D_ROTATE), ("Extrude", THREE_D_EXTRUDE), ("Revolve", THREE_D_REVOLVE), ("Inflate", THREE_D_INFLATE)];

/// View presets: name and X, Y, Z rotation.
const PRESETS: [(&str, [f64; 3]); 7] = [
    ("Front", [0.0, 0.0, 0.0]),
    ("Off-Axis Front", [-18.0, -26.0, 8.0]),
    ("Isometric Left", [-35.26, -45.0, 0.0]),
    ("Isometric Right", [-35.26, 45.0, 0.0]),
    ("Isometric Top", [-55.0, -45.0, 0.0]),
    ("Left", [0.0, -90.0, 0.0]),
    ("Top", [-90.0, 0.0, 0.0]),
];

/// The view parameters a kind keeps when it changes to another.
const VIEW_KEYS: [&str; 11] = [
    "rotateX",
    "rotateY",
    "rotateZ",
    "perspective",
    "ambient",
    "lightAngle",
    "lightHeight",
    "lightIntensity",
    "highlight",
    "highlightSize",
    "smooth",
];

/// The selected object's 3D effect: its index in the object's effects, id and parameters (with
/// the defaults filled in).
fn target(n: &Node) -> Option<(usize, String, Value)> {
    let (k, e) = n.appearance.effects.iter().enumerate().rev().find(|(_, e)| is_three_d(&e.id))?;
    Some((k, e.id.clone(), merged_params(&e.id, &e.params)))
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p.get(key).and_then(Value::as_f64).unwrap_or(default)
}

/// Merge `params` into the effect at `index` of the selected objects (live while dragging).
fn set(app: &mut SplinxApp, label: &str, index: usize, params: Value, phase: Live) {
    live_run(app, label, "effect.setParams", json!({"index": index, "item": null, "params": params}), phase);
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let Some(n) = first_selected(app) else {
        dim_label(ui, tl!("Select an object to turn it into 3D."));
        return;
    };
    let several = super::selection_len(app) > 1;
    let group = matches!(n.kind, splinx_doc::NodeKind::Group { .. });
    let Some((index, id, p)) = target(&n).filter(|_| !several) else {
        dim_label(ui, tl!("Make the selection 3D:"));
        if !several {
            ui.horizontal_wrapped(|ui| {
                for (label, effect) in KINDS {
                    if widgets::flat_button(ui, tl!(label), 64.0).clicked() {
                        app.run("effect.apply", json!({"effect": effect, "item": null})).ok();
                    }
                }
            });
        }
        // several objects, or a group: one scene that turns and lights them together
        if (several || group) && widgets::flat_button(ui, tl!("Make 3D Scene"), 140.0).clicked() {
            if several {
                app.run("object.group", json!({})).ok();
            }
            app.run("effect.apply", json!({"effect": THREE_D_SCENE, "item": null})).ok();
        }
        // one solid and flat art beside it: print the art onto the solid's front
        if several
            && solids_selected(app) == 1
            && widgets::flat_button(ui, tl!("Map Art onto Solid"), 160.0).clicked()
            && let Err(e) = app.run("threeD.mapArt", json!({}))
        {
            app.status(e);
        }
        // several solids: one solid made of them, live
        if several {
            widgets::divider(ui);
            widgets::section_header(ui, tl!("Combine"));
            ui.horizontal_wrapped(|ui| {
                for (label, op, tip) in BOOLEANS.iter().skip(1) {
                    if widgets::flat_button(ui, tl!(label), 72.0).on_hover_text(tl!(tip)).clicked() {
                        app.run("threeD.boolean", json!({"op": op})).ok();
                    }
                }
            });
        }
        return;
    };
    if id == THREE_D_SCENE {
        // a scene: its members keep their own shapes and materials; the scene turns and lights them all
        let solids = scene_solids(&n);
        dim_label(
            ui,
            &format!(
                "{} {solids} {}",
                tl!("3D scene:"),
                if solids == 1 { tl!("solid, turned and lit together") } else { tl!("solids, turned and lit together") }
            ),
        );
        if solids > 1 {
            widgets::divider(ui);
            widgets::section_header(ui, tl!("Combine"));
            combine(app, ui, &p);
        }
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Rotation"));
        rotation(app, ui, index, &p);
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Lighting"));
        lighting(app, ui, index, &p, false);
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Render"));
        render_mode(app, ui, index, &p);
        follow(app, ui, &n);
        export_button(app, ui);
        return;
    }
    if id == THREE_D_DETAIL {
        detail_view(app, ui, &n, index, &p);
        return;
    }
    if id == THREE_D_SPLATS {
        splats(app, ui, &n, index, &p);
        return;
    }
    if id == THREE_D_MODEL {
        // an imported model: its file stays what it is (no kind to switch to); how finely it is drawn
        dim_label(ui, &format!("{} {}", tl!("3D model:"), n.name.as_deref().unwrap_or(tl!("untitled"))));
        widgets::divider(ui);
        row(app, ui, index, "Detail", "detail", (num(&p, "detail", 8000.0), " ▲", 500.0));
    } else {
        kind_and_options(app, ui, index, &id, &p);
    }
    widgets::divider(ui);
    widgets::section_header(ui, tl!("Rotation"));
    rotation(app, ui, index, &p);
    if id == THREE_D_ROTATE {
        // a plane: the art itself turned (vector), or a lit surface with a material (ray traced); its light and
        // material only show where they do something
        let traced = p.get("render").and_then(Value::as_str) == Some("raytraced");
        if traced {
            widgets::divider(ui);
            widgets::section_header(ui, tl!("Lighting"));
            lighting(app, ui, index, &p, true);
        }
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Render"));
        render_mode(app, ui, index, &p);
        if !traced {
            dim_label(ui, tl!("Vector: the art itself, turned. Ray traced: a lit surface with a material."));
        }
        follow(app, ui, &n);
        export_button(app, ui);
    } else {
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Lighting"));
        lighting(app, ui, index, &p, true);
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Render"));
        render_mode(app, ui, index, &p);
        follow(app, ui, &n);
        export_button(app, ui);
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Map Art"));
        map_art(app, ui, index, &p);
        widgets::divider(ui);
        widgets::section_header(ui, tl!("Simulation"));
        simulation(app, ui, index, &p);
        widgets::divider(ui);
        if widgets::flat_button(ui, tl!("Show UV Map"), 120.0)
            .on_hover_text(tl!("The solid's mesh laid out flat in UV space (Window › Arrange and Shape › UV Map)"))
            .clicked()
        {
            app.run("window.panel", json!({"panel": "UV Map"})).ok();
        }
    }
}

/// Follow: the 3D object this one takes its rotation, lights, camera or material from, and which of them.
fn follow(app: &mut SplinxApp, ui: &mut Ui, n: &Node) {
    use splinx_doc::three_link;
    let link = three_link::link_of(n);
    let mut others: Vec<(u64, String)> = vec![];
    if let Some(st) = app.session.active() {
        st.doc.walk(|o| {
            if o.id != n.id && three_link::solid_effect(o).is_some() && three_link::refuse_loop(&st.doc, n.id, o.id).is_ok() {
                others.push((o.id.0, format!("{} ({})", o.display_name(), o.id.0)));
            }
        });
    }
    if others.is_empty() && link.is_none() {
        return;
    }
    widgets::divider(ui);
    widgets::section_header(ui, tl!("Follow"));
    let current = link.and_then(|l| others.iter().find(|(id, _)| *id == l.to.0));
    let shown = match (&link, current) {
        (Some(_), Some((_, name))) => name.as_str(),
        (Some(_), None) => tl!("A deleted object"),
        _ => tl!("Nothing"),
    };
    let names: Vec<&str> = std::iter::once(tl!("Nothing")).chain(others.iter().map(|(_, name)| name.as_str())).collect();
    let mut pick = None;
    widgets::label_row(ui, tl!("Object"), 92.0, |ui| {
        pick = widgets::dropdown_names(ui, "3d-follow", shown, &names, 130.0);
    });
    let done = match pick {
        Some(0) if link.is_some() => app.run("threeD.unlink", json!({"ids": [n.id.0]})),
        Some(k) if k > 0 => match others.get(k - 1) {
            Some((id, _)) => app.run("threeD.link", json!({"ids": [n.id.0], "to": id})),
            None => Ok(Value::Null),
        },
        _ => Ok(Value::Null),
    };
    if let Err(e) = done {
        app.status(e);
    }
    let Some(l) = link else { return };
    for (label, key, on) in
        [("Rotation", "rotation", l.rotation), ("Lighting", "lights", l.lights), ("Camera", "camera", l.camera), ("Material", "material", l.material)]
    {
        if widgets::check(ui, tl!(label), on, true)
            && let Err(e) = app.run("threeD.link", json!({"ids": [n.id.0], "to": l.to.0, key: !on}))
        {
            app.status(e);
        }
    }
}

/// A detail view: the object it shows, how it draws it and how much enlarged, whether its region stays on the surface,
/// the marks that join it to its source, and Unlink. Its camera and lights are the source's.
fn detail_view(app: &mut SplinxApp, ui: &mut Ui, n: &Node, index: usize, p: &Value) {
    use splinx_doc::three_link::State;
    let source = n.linked.as_deref().filter(|l| l.state == State::Live).map(|l| (l.node.id.0, l.node.display_name().to_string()));
    match &source {
        Some((id, name)) => {
            dim_label(ui, &format!("{} {name}", tl!("Detail view of")));
            if widgets::flat_button(ui, tl!("Select Source"), 120.0).on_hover_text(tl!("Its handles turn and light both")).clicked() {
                app.run("select.set", json!({"ids": [id]})).ok();
            }
        }
        None => {
            let why = if n.linked.is_some() { tl!("Not linked: it keeps its last look.") } else { tl!("No 3D object to show.") };
            dim_label(ui, why);
        }
    }
    widgets::divider(ui);
    let looks = ["mesh", "shaded", "source"];
    let labels = [tl!("Mesh"), tl!("Shaded"), tl!("As Source")];
    let current = p.get("look").and_then(Value::as_str).and_then(|l| looks.iter().position(|k| *k == l)).unwrap_or(0);
    if let Some(l) = widgets::tab_bar(ui, &labels, current).filter(|i| *i != current).and_then(|i| looks.get(i)) {
        set(app, "Detail Look", index, json!({"look": l}), Live::Released);
    }
    // live: the detail is drawn again at every step of the drag
    let mut zoom = None;
    widgets::label_row(ui, tl!("Zoom"), 92.0, |ui| {
        let mut v = num(p, "zoom", 6.0);
        let r = ui.add(egui::Slider::new(&mut v, 1.0..=40.0).logarithmic(true).suffix("×").max_decimals(1));
        if r.changed() || r.drag_stopped() {
            zoom = Some((v, if r.dragged() { Live::Dragging } else { Live::Released }));
        }
    });
    if let Some((v, phase)) = zoom {
        set(app, "Detail Zoom", index, json!({"zoom": (v * 10.0).round() / 10.0}), phase);
    }
    if current == 0 {
        row(app, ui, index, "Edge Width", "edgeWidth", (num(p, "edgeWidth", 0.75), " pt", 0.25));
    }
    let pinned = p.get("anchor").is_some_and(Value::is_object);
    if source.is_some()
        && widgets::check(ui, tl!("Stay on the surface"), pinned, true)
        && let Err(e) = app.run("threeD.detailRegion", json!({"id": n.id.0, "anchor": !pinned}))
    {
        app.status(e);
    }
    widgets::divider(ui);
    for (label, key) in [("Region outline", "outline"), ("Leader lines", "leaders"), ("White halo", "halo"), ("Scale label", "label")] {
        let on = p.get(key).is_none_or(|v| v.as_bool() != Some(false));
        if widgets::check(ui, tl!(label), on, true) {
            set(app, "Detail View", index, json!({key: !on}), Live::Released);
        }
    }
    if source.is_some() {
        widgets::divider(ui);
        if widgets::flat_button(ui, tl!("Unlink from Source"), 140.0).on_hover_text(tl!("Keep it as it looks now")).clicked()
            && let Err(e) = app.run("threeD.unlink", json!({"ids": [n.id.0]}))
        {
            app.status(e);
        }
    }
}

/// How many of the selected objects carry a 3D effect art can be mapped onto (a solid or a plane).
fn solids_selected(app: &SplinxApp) -> usize {
    let Some(d) = app.session.active() else { return 0 };
    d.selection
        .subjects()
        .iter()
        .filter_map(|id| d.doc.node(*id))
        .filter(|n| target(n).is_some_and(|(_, id, _)| id != THREE_D_SCENE && id != THREE_D_SPLATS))
        .count()
}

/// The faces art can be mapped onto, as `threeD.mapArt` names them, and as the panel shows them.
const ISLANDS: [(&str, &str); 4] = [("front", "Front"), ("back", "Back"), ("sides", "Sides"), ("all", "Whole Surface")];

/// Map Art: a document symbol printed onto the chosen faces (Front, Back, Sides: an extrusion's walls or a
/// revolve's side, wrapped round it; or the whole surface), and the art already mapped, each with its size and
/// turn, and a button that takes it off.
fn map_art(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let id = egui::Id::new("3d-map-island");
    let island = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(ISLANDS.len() - 1);
    let labels: Vec<&str> = ISLANDS.iter().map(|(_, l)| tl!(l)).collect();
    widgets::label_row(ui, tl!("Faces"), 92.0, |ui| {
        if let Some(k) = widgets::dropdown(ui, "3d-map-faces", labels[island], &labels, 110.0) {
            ui.data_mut(|d| d.insert_temp(id, k));
        }
    });
    let symbols: Vec<String> = app.session.active().map(|d| d.doc.symbols.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
    if symbols.is_empty() {
        dim_label(ui, tl!("Make a symbol of some art to map it, or select art with the solid."));
    } else {
        let names: Vec<&str> = symbols.iter().map(String::as_str).collect();
        let mut pick = None;
        widgets::label_row(ui, tl!("Symbol"), 92.0, |ui| {
            pick = widgets::dropdown_names(ui, "3d-map-symbol", tl!("Map a symbol…"), &names, 130.0);
        });
        if let Some(name) = pick.and_then(|k| names.get(k))
            && let Err(e) = app.run("threeD.mapArt", json!({"symbol": name, "island": ISLANDS[island].0}))
        {
            app.status(e);
        }
    }
    let maps: Vec<Value> = p.get("maps").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut remove = None;
    for (k, m) in maps.iter().enumerate() {
        if m.get("art").is_none() {
            continue;
        }
        let face = m.get("island").and_then(Value::as_str).unwrap_or("front");
        let shown = ISLANDS.iter().find(|(i, _)| *i == face).map_or(face, |(_, l)| tl!(l));
        ui.horizontal(|ui| {
            dim_label(ui, &format!("{} {} {shown}", tl!("Art"), tl!("on")));
            if widgets::icon_button(ui, "trash-2", tl!("Take this art off the solid"), false, 20.0).clicked() {
                remove = Some(k);
            }
        });
        for (label, key, default, suffix, step) in [("Scale", "scale", 1.0, "×", 0.05), ("Rotate", "rotate", 0.0, "°", 5.0)] {
            let mut out = None;
            widgets::label_row(ui, tl!(label), 92.0, |ui| {
                out = widgets::spin_plain(ui, ("3d-map", k, key), num(m, key, default), suffix, 2, 64.0, step, f64::MIN, &[]);
            });
            if let Some(v) = out {
                let mut maps = maps.clone();
                maps[k][key] = json!(v);
                app.run("effect.setParams", json!({"index": index, "item": null, "params": {"maps": maps}})).ok();
            }
        }
    }
    if let Some(k) = remove {
        let mut maps = maps;
        maps.remove(k);
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"maps": maps}})).ok();
    }
}

/// What a scene's solids can be combined into: label, `threeD.boolean` op, what it does.
const BOOLEANS: [(&str, &str, &str); 4] = [
    ("Separate", "none", "Each solid on its own"),
    ("Union", "union", "The solids merged into one"),
    ("Subtract", "subtract", "The front solids cut out of the backmost"),
    ("Intersect", "intersect", "Only what the solids all fill"),
];

/// A scene's boolean: its solids kept apart or combined into one (live: they stay editable).
fn combine(app: &mut SplinxApp, ui: &mut Ui, p: &Value) {
    let op = p.get("boolean").and_then(Value::as_str).unwrap_or("none");
    let current = BOOLEANS.iter().position(|b| b.1 == op).unwrap_or(0);
    let labels: Vec<&str> = BOOLEANS.iter().map(|b| tl!(b.0)).collect();
    if let Some(i) = widgets::tab_bar(ui, &labels, current).filter(|i| *i != current) {
        app.run("threeD.boolean", json!({"op": BOOLEANS[i].1})).ok();
    }
    if current > 0 {
        dim_label(ui, tl!(BOOLEANS[current].2));
    }
}

/// The solid's kind (Plane, Extrude, Revolve, Inflate) and its options; switching keeps the view and
/// the light.
fn kind_and_options(app: &mut SplinxApp, ui: &mut Ui, index: usize, id: &str, p: &Value) {
    let current = KINDS.iter().position(|(_, e)| *e == id).unwrap_or(0);
    let labels: Vec<&str> = KINDS.iter().map(|(l, _)| tl!(l)).collect();
    if let Some((_, effect)) = widgets::tab_bar(ui, &labels, current).filter(|i| *i != current).and_then(|i| KINDS.get(i)) {
        let keep: Map<String, Value> = VIEW_KEYS.iter().filter_map(|k| p.get(*k).map(|v| ((*k).to_string(), v.clone()))).collect();
        app.run("effect.remove", json!({"index": index, "item": null})).ok();
        app.run("effect.apply", json!({"effect": effect, "params": keep, "item": null})).ok();
    }
    widgets::divider(ui);
    object_options(app, ui, index, id, p);
}

/// The solid's simulations: melting into water that falls and pours, and a drop that makes it bounce
/// and wobble; Time scrubs through them (the scripts and the timeline animate it).
fn simulation(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let melt = p.get("melt").and_then(Value::as_bool).unwrap_or_else(|| p.get("material").and_then(Value::as_str) == Some("water"));
    if widgets::check(ui, tl!("Melt into water"), melt, true) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"melt": !melt}})).ok();
    }
    let drop = num(p, "dropHeight", 0.0);
    let dropping = drop > 0.0;
    if widgets::check(ui, tl!("Drop and bounce"), dropping, true) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"dropHeight": if dropping { 0.0 } else { 220.0 }}})).ok();
    }
    if dropping {
        row(app, ui, index, "Drop Height", "dropHeight", (drop, " pt", 10.0));
    }
    if melt || dropping {
        row(app, ui, index, "Time", "time", (num(p, "time", 0.0), " s", 0.1));
    }
    if melt {
        row(app, ui, index, "Gravity", "gravity", (num(p, "gravity", 700.0), "", 50.0));
        // how fast the colours of solids melting together blend where they meet
        row(app, ui, index, "Mixing", "mixing", (num(p, "mixing", 1.0), "", 0.1));
    }
}

/// How many members of a scene group are 3D solids (in nested groups too).
fn scene_solids(n: &Node) -> usize {
    n.children()
        .into_iter()
        .flatten()
        .map(|c| if c.appearance.effects.iter().any(|e| e.visible && is_three_d(&e.id)) { 1 } else { scene_solids(c) })
        .sum()
}

/// A number row: label, field; commits merge `key` into the effect.
/// `field`: the value, its suffix and the arrows' step.
fn row(app: &mut SplinxApp, ui: &mut Ui, index: usize, label: &str, key: &str, field: (f64, &str, f64)) {
    let (value, suffix, step) = field;
    let mut out = None;
    widgets::label_row(ui, tl!(label), 92.0, |ui| {
        out = widgets::spin_plain(ui, ("3d", key), (value * 10.0).round() / 10.0, suffix, 1, 64.0, step, f64::MIN, &[]);
    });
    if let Some(v) = out {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {key: v}})).ok();
    }
}

fn object_options(app: &mut SplinxApp, ui: &mut Ui, index: usize, id: &str, p: &Value) {
    match id {
        THREE_D_EXTRUDE => {
            row(app, ui, index, "Depth", "depth", (num(p, "depth", 50.0), " pt", 1.0));
            let bevels = ["none", "classic", "round", "cove", "steps"];
            let current = p.get("bevel").and_then(Value::as_str).unwrap_or("none");
            let mut pick = None;
            widgets::label_row(ui, tl!("Bevel"), 92.0, |ui| {
                let labels = ["None", "Classic", "Round", "Cove", "Steps"];
                let shown = bevels.iter().position(|b| *b == current).and_then(|i| labels.get(i)).copied().unwrap_or("None");
                pick = widgets::dropdown(ui, "3d-bevel", shown, &labels, 110.0);
            });
            if let Some(b) = pick.and_then(|i| bevels.get(i)) {
                app.run("effect.setParams", json!({"index": index, "item": null, "params": {"bevel": b}})).ok();
            }
            if current != "none" {
                row(app, ui, index, "Bevel Width", "bevelWidth", (num(p, "bevelWidth", 4.0), " pt", 0.5));
                row(app, ui, index, "Bevel Height", "bevelHeight", (num(p, "bevelHeight", 4.0), " pt", 0.5));
            }
            let cap = p.get("cap").and_then(Value::as_bool).unwrap_or(true);
            if widgets::check(ui, tl!("Cap ends"), cap, true) {
                app.run("effect.setParams", json!({"index": index, "item": null, "params": {"cap": !cap}})).ok();
            }
        }
        THREE_D_REVOLVE => {
            row(app, ui, index, "Angle", "angle", (num(p, "angle", 360.0), "°", 5.0));
            row(app, ui, index, "Offset", "offset", (num(p, "offset", 0.0), " pt", 1.0));
            let right = p.get("from").and_then(Value::as_str) == Some("right");
            let mut pick = None;
            widgets::label_row(ui, tl!("Axis"), 92.0, |ui| {
                pick = widgets::dropdown(ui, "3d-axis", if right { "Right Edge" } else { "Left Edge" }, &["Left Edge", "Right Edge"], 110.0);
            });
            if let Some(i) = pick {
                app.run("effect.setParams", json!({"index": index, "item": null, "params": {"from": if i == 1 { "right" } else { "left" }}})).ok();
            }
        }
        THREE_D_INFLATE => {
            row(app, ui, index, "Depth", "depth", (num(p, "depth", 20.0), " pt", 1.0));
            let both = p.get("bothSides").and_then(Value::as_bool).unwrap_or(true);
            if widgets::check(ui, tl!("Inflate both sides"), both, true) {
                app.run("effect.setParams", json!({"index": index, "item": null, "params": {"bothSides": !both}})).ok();
            }
        }
        _ => {
            dim_label(ui, tl!("The art turns in space, keeping its own look."));
        }
    }
}

fn rotation(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let t = Tokens::get(ui.ctx());
    let (x, y, z) = (num(p, "rotateX", -18.0), num(p, "rotateY", -26.0), num(p, "rotateZ", 8.0));
    // The trackball: a cube turned like the object. Drag to turn it; Shift-drag turns it about the
    // view axis.
    let size = 132.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::click_and_drag());
    let c = rect.center();
    let r = size * 0.46;
    let painter = ui.painter_at(rect);
    painter.circle_filled(c, r, t.input);
    painter.circle_stroke(c, r, Stroke::new(1.0, t.input_border));
    let cam = Camera { x, y, z, perspective: 0.0 };
    let pr = cam.projector([0.0; 3], 2.0);
    let corner = |i: usize| [if i & 1 == 0 { -0.5 } else { 0.5 }, if i & 2 == 0 { -0.5 } else { 0.5 }, if i & 4 == 0 { -0.5 } else { 0.5 }];
    let at = |v: [f64; 3]| {
        let (q, d) = pr.project(v);
        (pos2(c.x + q[0] as f32 * r * 0.95, c.y + q[1] as f32 * r * 0.95), d)
    };
    for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
        let ((pa, da), (pb, db)) = (at(corner(a)), at(corner(b)));
        let front = da + db > 0.0;
        painter.line_segment([pa, pb], Stroke::new(if front { 1.6 } else { 0.8 }, if front { t.accent } else { t.text_disabled }));
    }
    // the front face's centre: where the art faces
    let (f, _) = at([0.0, 0.0, 0.5]);
    painter.circle_filled(f, 3.0, t.accent);
    if resp.dragged() || resp.drag_stopped() {
        let d = resp.drag_delta();
        let shift = ui.input(|i| i.modifiers.shift);
        let params = if shift {
            json!({"rotateZ": ((z + f64::from(d.x) * 0.4) * 10.0).round() / 10.0})
        } else {
            json!({"rotateX": ((x - f64::from(d.y) * 0.4) * 10.0).round() / 10.0, "rotateY": ((y + f64::from(d.x) * 0.4) * 10.0).round() / 10.0})
        };
        set(app, "3D Rotation", index, params, if resp.drag_stopped() { Live::Released } else { Live::Dragging });
    }
    resp.on_hover_text(tl!("Drag to turn the object; Shift-drag to turn it about the view axis"));
    row(app, ui, index, "X", "rotateX", (x, "°", 1.0));
    row(app, ui, index, "Y", "rotateY", (y, "°", 1.0));
    row(app, ui, index, "Z", "rotateZ", (z, "°", 1.0));
    let mut pick = None;
    widgets::label_row(ui, tl!("View"), 92.0, |ui| {
        let names: Vec<&str> = PRESETS.iter().map(|(n, _)| *n).collect();
        let current =
            PRESETS.iter().find(|(_, v)| (v[0] - x).abs() < 0.05 && (v[1] - y).abs() < 0.05 && (v[2] - z).abs() < 0.05).map_or("Custom", |(n, _)| *n);
        pick = widgets::dropdown(ui, "3d-view", current, &names, 130.0);
    });
    if let Some((_, v)) = pick.and_then(|i| PRESETS.get(i)) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"rotateX": v[0], "rotateY": v[1], "rotateZ": v[2]}})).ok();
    }
    row(app, ui, index, "Perspective", "perspective", (num(p, "perspective", 0.0), "°", 5.0));
}

/// The light's controls: the light ball (drag the bulb), its strength, ambient light, highlight, presets and colour.
fn light_controls(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let t = Tokens::get(ui.ctx());
    let (a, h) = (num(p, "lightAngle", 130.0), num(p, "lightHeight", 45.0));
    // The light ball: a sphere lit as the object is; drag the bulb to move the light (the centre
    // is straight from the viewer, the rim is the light grazing the art plane).
    let size = 120.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::click_and_drag());
    let c = rect.center();
    let r = size * 0.44;
    let (ar, hr) = (a.to_radians(), h.to_radians());
    let lighting = Lighting {
        ambient: num(p, "ambient", 50.0) / 100.0,
        lights: vec![Light {
            dir: [hr.cos() * ar.cos(), -hr.cos() * ar.sin(), hr.sin()],
            intensity: num(p, "lightIntensity", 100.0) / 100.0,
            highlight: num(p, "highlight", 60.0) / 100.0,
            highlight_size: num(p, "highlightSize", 90.0) / 100.0,
            ..Light::default()
        }],
    };
    let base = [f64::from(t.accent.r()) / 255.0, f64::from(t.accent.g()) / 255.0, f64::from(t.accent.b()) / 255.0];
    let mesh = sphere_mesh(c, r, &|n| {
        let s = shade(base, n, [0.0, 0.0, 1.0], &lighting);
        [s[0], s[1], s[2]]
    });
    let painter = ui.painter_at(rect);
    painter.add(mesh);
    painter.circle_stroke(c, r, Stroke::new(1.0, t.input_border));
    let bulb = pos2(c.x + (hr.cos() * ar.cos()) as f32 * r, c.y - (hr.cos() * ar.sin()) as f32 * r);
    let behind = h < 0.0;
    painter.line_segment([c, bulb], Stroke::new(1.0, t.text_disabled));
    if behind {
        painter.circle_stroke(bulb, 6.0, Stroke::new(1.5, t.text));
    } else {
        painter.circle_filled(bulb, 6.0, Color32::from_rgb(255, 244, 200));
        painter.circle_stroke(bulb, 6.0, Stroke::new(1.5, t.text));
    }
    if let Some((pos, phase)) = pointer_phase(&resp) {
        let (u, v) = (f64::from((pos.x - c.x) / r), f64::from((pos.y - c.y) / r));
        let d = (u * u + v * v).sqrt().min(1.0);
        let angle = (-v).atan2(u).to_degrees().rem_euclid(360.0);
        // Alt: move the light behind the object
        let back = ui.input(|i| i.modifiers.alt);
        let height = d.acos().to_degrees() * if back { -1.0 } else { 1.0 };
        set(app, "3D Light", index, json!({"lightAngle": (angle * 10.0).round() / 10.0, "lightHeight": (height * 10.0).round() / 10.0}), phase);
    }
    resp.on_hover_text(tl!("Drag the light; Alt-drag puts it behind the object"));
    row(app, ui, index, "Light", "lightIntensity", (num(p, "lightIntensity", 100.0), "%", 5.0));
    row(app, ui, index, "Ambient", "ambient", (num(p, "ambient", 50.0), "%", 5.0));
    row(app, ui, index, "Highlight", "highlight", (num(p, "highlight", 60.0), "%", 5.0));
    row(app, ui, index, "Highlight Size", "highlightSize", (num(p, "highlightSize", 90.0), "%", 5.0));
    // light presets: the key light (the bulb) plus a fill, a rim or soft top light
    let presets = ["standard", "studio", "soft", "dramatic"];
    let preset_labels = ["Standard", "Studio", "Soft", "Dramatic"];
    let current = p.get("lights").and_then(Value::as_str).unwrap_or("standard");
    let shown = presets.iter().position(|x| *x == current).and_then(|i| preset_labels.get(i)).copied().unwrap_or("Standard");
    let mut pick = None;
    widgets::label_row(ui, tl!("Lights"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-lights", shown, &preset_labels, 110.0);
    });
    if let Some(v) = pick.and_then(|i| presets.get(i)) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"lights": v}})).ok();
    }
    let colors = [("White", "#ffffff"), ("Warm", "#fff1d6"), ("Cool", "#dbe8ff"), ("Sky", "#bfeaff"), ("Violet", "#e2dcff")];
    let current = p.get("lightColor").and_then(Value::as_str).unwrap_or("#ffffff");
    let shown = colors.iter().find(|(_, h)| h.eq_ignore_ascii_case(current)).map_or("Custom", |(n, _)| *n);
    let names: Vec<&str> = colors.iter().map(|(n, _)| *n).collect();
    let mut pick = None;
    widgets::label_row(ui, tl!("Light Colour"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-light-colour", shown, &names, 110.0);
    });
    if let Some((_, h)) = pick.and_then(|i| colors.get(i)) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"lightColor": h}})).ok();
    }
}

fn lighting(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value, materials: bool) {
    // lit by its environment alone: the lights change nothing, so their controls are shown inactive (Keep lights
    // brings them back on top of the environment)
    let replaced = splinx_effects::three_d_lights_replaced(p);
    if replaced {
        dim_label(ui, tl!("Lit by the environment: the lights are off."));
        if widgets::check(ui, tl!("Keep lights"), false, true) {
            let mut env = p.get("environment").cloned().unwrap_or_else(|| json!({}));
            env["keepLights"] = json!(true);
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {"environment": env}})).ok();
        }
    }
    ui.add_enabled_ui(!replaced, |ui| light_controls(app, ui, index, p));
    // shadows: a scene's solids shadow its main face (on by default); a single solid its wall (off)
    let key = if materials { "shadow" } else { "shadows" };
    let on = p.get(key).and_then(Value::as_bool).unwrap_or(!materials);
    if widgets::check(ui, tl!("Cast shadows"), on, true) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {key: !on}})).ok();
    }
    if on {
        row(app, ui, index, "Shadow", "shadowDarkness", (num(p, "shadowDarkness", 45.0), "%", 5.0));
        // the key light's softness blurs the shadow's edge (off: the blur follows the height above the plane)
        let soft = p.get("lightSoftness").and_then(Value::as_f64);
        if widgets::check(ui, tl!("Light softness"), soft.is_some(), true) {
            let v = if soft.is_some() { Value::Null } else { json!(50) };
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {"lightSoftness": v}})).ok();
        }
        if let Some(soft) = soft {
            row(app, ui, index, "Softness", "lightSoftness", (soft, "%", 5.0));
        }
        if materials {
            // where it falls: the wall behind or the floor below, how far off, and where the plane ends
            let positions = ["behind", "below"];
            let labels = ["Behind", "Below"];
            let current = p.get("shadowPosition").and_then(Value::as_str).unwrap_or("behind");
            let shown = positions.iter().position(|x| *x == current).and_then(|i| labels.get(i)).copied().unwrap_or("Behind");
            let mut pick = None;
            widgets::label_row(ui, tl!("Position"), 92.0, |ui| {
                pick = widgets::dropdown(ui, "3d-shadow-position", shown, &labels, 110.0);
            });
            if let Some(v) = pick.and_then(|i| positions.get(i)) {
                app.run("effect.setParams", json!({"index": index, "item": null, "params": {"shadowPosition": v}})).ok();
            }
            row(app, ui, index, "Distance", "shadowDistance", (num(p, "shadowDistance", 30.0), " pt", 5.0));
            row(app, ui, index, "Bounds", "shadowBounds", (num(p, "shadowBounds", 100.0), "%", 10.0));
        }
    }
    if !materials {
        return;
    }
    // Effect › 3D and Materials › Materials…: bring the material rows into view once
    if std::mem::take(&mut app.ui.three_d_materials) {
        ui.scroll_to_cursor(Some(egui::Align::TOP));
    }
    preset_row(app, ui, p);
    let materials = ["plastic", "matte", "metal", "glass", "jelly", "water"];
    let labels = ["Plastic", "Matte", "Metal", "Glass", "Jelly", "Water"];
    let current = p.get("material").and_then(Value::as_str).unwrap_or("plastic");
    let shown = materials.iter().position(|m| *m == current).and_then(|i| labels.get(i)).copied().unwrap_or("Plastic");
    let mut pick = None;
    widgets::label_row(ui, tl!("Material"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-material", shown, &labels, 110.0);
    });
    if let Some(m) = pick.and_then(|i| materials.get(i)) {
        // a new material starts at its own opacity
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"material": m, "opacity": null}})).ok();
    }
    if matches!(current, "glass" | "jelly" | "water") {
        let default = match current {
            "glass" => 14.0,
            "water" => 22.0,
            _ => 72.0,
        };
        row(app, ui, index, "Opacity", "opacity", (num(p, "opacity", default), "%", 2.0));
        // white light split into its colours (rainbow edges and caustics, ray traced)
        row(app, ui, index, "Dispersion", "dispersion", (num(p, "dispersion", 0.0), "%", 1.0));
    } else {
        // an opaque material faded: the drawn solid shows what is behind it, its far faces too
        row(app, ui, index, "Opacity", "opacity", (num(p, "opacity", 100.0), "%", 2.0));
    }
    // how rough the surface is: frosted glass, brushed metal, matt plastic (matte is rough already)
    if current != "matte" {
        let default = match current {
            "plastic" => 30.0,
            "metal" => 20.0,
            _ => 0.0,
        };
        row(app, ui, index, "Roughness", "roughness", (num(p, "roughness", default), "%", 1.0));
    }
    // light scattered inside the body (wax, jade, skin, milk)
    if matches!(current, "plastic" | "matte") {
        let sss = num(p, "subsurface", 0.0);
        row(app, ui, index, "Subsurface", "subsurface", (sss, "%", 1.0));
        if sss > 0.0 {
            row(app, ui, index, "Scatter distance", "scatterDistance", (num(p, "scatterDistance", 10.0), "pt", 0.5));
        }
    }
    // glowing in its own colour (ray traced, it lights the scene)
    row(app, ui, index, "Glow", "emission", (num(p, "emission", 0.0), "", 0.1));
    detail_rows(app, ui, index, p);
    let smooth = p.get("smooth").and_then(Value::as_bool).unwrap_or(true);
    if widgets::check(ui, tl!("Smooth shading"), smooth, true) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"smooth": !smooth}})).ok();
    }
}

/// Haze in the air (ray traced): on or off, and how dense and how forward-scattering it is.
fn fog_rows(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let fog = p.get("fog").filter(|v| v.is_object()).cloned();
    let on = fog.is_some();
    if widgets::check(ui, tl!("Fog"), on, true) {
        let value = if on { Value::Null } else { json!({"density": 30, "forward": 30}) };
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"fog": value}})).ok();
    }
    let Some(fog) = fog else { return };
    let field = |app: &mut SplinxApp, ui: &mut Ui, label: &str, key: &str, default: f64| {
        let value = num(&fog, key, default);
        let mut out = None;
        widgets::label_row(ui, tl!(label), 92.0, |ui| {
            out = widgets::spin_plain(ui, ("3d-fog", key), value.round(), "%", 0, 64.0, 5.0, 0.0, &[]);
        });
        if let Some(v) = out {
            let mut f = fog.clone();
            f[key] = json!(v.clamp(0.0, 99.0));
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {"fog": f}})).ok();
        }
    };
    field(app, ui, "Fog density", "density", 30.0);
    field(app, ui, "Light rays", "forward", 30.0);
    // held inside the solids standing on the floor (smoke or fog in a glass tank), or filling the air round them
    let held = fog.get("inside").and_then(Value::as_bool).unwrap_or(false);
    if widgets::check(ui, tl!("Inside the solids"), held, true) {
        let mut f = fog.clone();
        f["inside"] = json!(!held);
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"fog": f}})).ok();
    }
    // smoke: the density varying through the air (a haze, wisps, a rising plume, mist lying low)
    let shapes = ["none", "wisps", "plume", "layers"];
    let labels = ["Even haze", "Wisps", "Plume", "Low mist"];
    let current = fog.get("smoke").and_then(Value::as_str).unwrap_or("none");
    let mut pick = None;
    widgets::label_row(ui, tl!("Smoke"), 92.0, |ui| {
        let shown = shapes.iter().position(|k| *k == current).and_then(|i| labels.get(i)).copied().unwrap_or("Even haze");
        pick = widgets::dropdown(ui, "3d-smoke", tl!(shown), &labels.map(|l| tl!(l)), 120.0);
    });
    if let Some(k) = pick.and_then(|i| shapes.get(i)) {
        let mut f = fog.clone();
        f["smoke"] = json!(k);
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"fog": f}})).ok();
    }
    if current == "none" {
        return;
    }
    // live sliders: dragging one is one undo step, the render following on the canvas
    let slider = |app: &mut SplinxApp, ui: &mut Ui, (label, key, tip): (&str, &str, &str), default: f64, range: (f64, f64), suffix: &str| {
        let mut out = None;
        widgets::label_row(ui, tl!(label), 92.0, |ui| {
            let mut v = num(&fog, key, default);
            let r = ui.add(egui::Slider::new(&mut v, range.0..=range.1).suffix(suffix).max_decimals(1)).on_hover_text(tl!(tip));
            if r.changed() || r.drag_stopped() {
                out = Some((v, if r.dragged() { Live::Dragging } else { Live::Released }));
            }
        });
        if let Some((v, phase)) = out {
            let mut f = fog.clone();
            f[key] = json!((v * 10.0).round() / 10.0);
            set(app, label, index, json!({"fog": f}), phase);
        }
    };
    slider(app, ui, ("Smoke cover", "smokeCover", "How much of the air it fills"), 50.0, (0.0, 100.0), "%");
    slider(app, ui, ("Smoke size", "smokeScale", "The size of its swirls, a share of the scene's size"), 30.0, (5.0, 100.0), "%");
    slider(app, ui, ("Smoke detail", "smokeDetail", "Octaves of noise: more, finer wisps"), 4.0, (1.0, 6.0), "");
    slider(app, ui, ("Smoke drift", "smokeTime", "How far it has drifted: animate it from a script to make it move"), 0.0, (0.0, 20.0), " s");
}

/// The surrounding that lights a ray-traced render: none (the lights), or a studio, sunset, day, overcast sky or
/// night, turned and as strong as set.
fn environment_rows(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let env = p.get("environment").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    let presets = ["none", "studio", "sunset", "day", "overcast", "night"];
    let labels = ["Lights only", "Studio", "Sunset", "Day", "Overcast", "Night"];
    let current = if env.get("file").is_some() { "file" } else { env.get("preset").and_then(Value::as_str).unwrap_or("none") };
    let shown = if current == "file" {
        "HDR file"
    } else {
        presets.iter().position(|q| *q == current).and_then(|i| labels.get(i)).copied().unwrap_or("Lights only")
    };
    let mut pick = None;
    widgets::label_row(ui, tl!("Environment"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-environment", shown, &labels, 110.0);
    });
    if let Some(q) = pick.and_then(|i| presets.get(i)) {
        let value = if *q == "none" {
            Value::Null
        } else {
            let mut e = env.clone();
            if let Some(o) = e.as_object_mut() {
                o.remove("file");
            }
            e["preset"] = json!(q);
            e
        };
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"environment": value}})).ok();
    }
    if current == "none" {
        return;
    }
    let field = |app: &mut SplinxApp, ui: &mut Ui, label: &str, key: &str, default: f64, suffix: &str, step: f64, min: f64| {
        let value = num(&env, key, default);
        let mut out = None;
        widgets::label_row(ui, tl!(label), 92.0, |ui| {
            out = widgets::spin_plain(ui, ("3d-environment", key), value.round(), suffix, 0, 64.0, step, min, &[]);
        });
        if let Some(v) = out {
            let mut e = env.clone();
            e[key] = json!(v);
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {"environment": e}})).ok();
        }
    };
    field(app, ui, "Turn", "rotate", 0.0, "°", 15.0, f64::MIN);
    field(app, ui, "Strength", "strength", 100.0, "%", 10.0, 0.0);
}

/// The surface's fine detail (ray traced): a pattern, and its size, bump, roughness and colour variation.
fn detail_rows(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let detail = p.get("detail").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    let patterns = ["none", "noise", "brushed", "hammered", "wood"];
    let labels = ["None", "Noise", "Brushed", "Hammered", "Wood"];
    let current = detail.get("pattern").and_then(Value::as_str).unwrap_or("none");
    let shown = patterns.iter().position(|q| *q == current).and_then(|i| labels.get(i)).copied().unwrap_or("None");
    let mut pick = None;
    widgets::label_row(ui, tl!("Detail"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-detail", shown, &labels, 110.0);
    });
    if let Some(q) = pick.and_then(|i| patterns.get(i)) {
        let value = if *q == "none" {
            Value::Null
        } else {
            let mut d = detail.clone();
            d["pattern"] = json!(q);
            d
        };
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"detail": value}})).ok();
    }
    if current == "none" {
        return;
    }
    // one of the detail's numbers, set within the detail object
    let field = |app: &mut SplinxApp, ui: &mut Ui, label: &str, key: &str, default: f64, suffix: &str, step: f64| {
        let value = num(&detail, key, default);
        let mut out = None;
        widgets::label_row(ui, tl!(label), 92.0, |ui| {
            out = widgets::spin_plain(ui, ("3d-detail", key), (value * 10.0).round() / 10.0, suffix, 1, 64.0, step, 0.0, &[]);
        });
        if let Some(v) = out {
            let mut d = detail.clone();
            d[key] = json!(v);
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {"detail": d}})).ok();
        }
    };
    field(app, ui, "Detail size", "scale", 6.0, "pt", 0.5);
    field(app, ui, "Bump", "bump", 50.0, "%", 5.0);
    field(app, ui, "Rough variation", "roughness", 0.0, "%", 5.0);
    field(app, ui, "Colour variation", "color", 0.0, "%", 5.0);
}

/// How the solid or scene is drawn: as vector faces (editable, exact at any zoom) or ray traced (a photographic
/// render with real shadows, reflections and refraction, as pixels that sharpen while the view is still), and a
/// ray-traced render's quality (how long it refines).
fn render_mode(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let modes = ["vector", "wireframe", "raytraced"];
    let labels = ["Vector", "Wireframe", "Ray traced"];
    let current = p.get("render").and_then(Value::as_str).unwrap_or("vector");
    let shown = modes.iter().position(|m| *m == current).and_then(|i| labels.get(i)).copied().unwrap_or("Vector");
    let mut pick = None;
    widgets::label_row(ui, tl!("Render"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-render", shown, &labels, 110.0);
    });
    if let Some(m) = pick.and_then(|i| modes.get(i)) {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"render": m}})).ok();
    }
    if current == "wireframe" {
        wire_rows(app, ui, index, p);
    }
    if current != "raytraced" {
        return;
    }
    let qualities = ["draft", "good", "best"];
    let labels = ["Draft", "Good", "Best"];
    let current = p.get("quality").and_then(Value::as_str).unwrap_or("good");
    let shown = qualities.iter().position(|q| *q == current).and_then(|i| labels.get(i)).copied().unwrap_or("Good");
    let mut pick = None;
    widgets::label_row(ui, tl!("Quality"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-quality", shown, &labels, 110.0);
    });
    if let Some(q) = pick.and_then(|i| qualities.get(i)) {
        // a quality sets the samples (an exact count set before gives way)
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"quality": q, "samples": null}})).ok();
    }
    // the samples per pixel the render refines to: the quality's, or an exact count (more is smoother and slower;
    // frosted glass, translucent bodies and dispersion want more)
    let by_quality = match current {
        "draft" => 16.0,
        "best" => 512.0,
        _ => 96.0,
    };
    let samples = num(p, "samples", by_quality);
    let mut out = None;
    widgets::label_row(ui, tl!("Samples"), 92.0, |ui| {
        out =
            widgets::spin_plain(ui, ("3d", "samples"), samples.round(), "", 0, 64.0, 32.0, 1.0, &[64.0, 128.0, 256.0, 512.0, 1024.0, 2048.0, 4096.0]);
    });
    if let Some(v) = out {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"samples": v.round().clamp(1.0, 4096.0)}})).ok();
    }
    environment_rows(app, ui, index, p);
    fog_rows(app, ui, index, p);
    // depth of field: the lens's size, and the depth that stays sharp
    row(app, ui, index, "Aperture", "aperture", (num(p, "aperture", 0.0), "pt", 1.0));
    if num(p, "aperture", 0.0) > 0.0 {
        row(app, ui, index, "Focus", "focus", (num(p, "focus", 0.0), "pt", 5.0));
        row(app, ui, index, "Blades", "blades", (num(p, "blades", 0.0), "", 1.0));
    }
    // a video of the page with it moving (turned round, its smoke drifting): every frame ray traced, into the
    // Timeline and an MP4; while one renders, a button stops it
    if app.video.busy() {
        if widgets::secondary_button(ui, tl!("Stop Video")).clicked()
            && let Err(e) = app.run("threeD.cancelVideo", json!({}))
        {
            app.status(e);
        }
    } else if widgets::secondary_button(ui, tl!("Render Video…")).clicked()
        && let Err(e) = app.run("ui.renderVideoDialog", json!({}))
    {
        app.status(e);
    }
    dim_label(ui, tl!("Ray traced: real shadows, reflections and refraction. Exports as an image."));
}

/// Render › Wireframe: which edges are drawn, how hidden ones look, the lines' weight, and Expand as
/// Wireframes, which makes them plain paths.
fn wire_rows(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let pick_row = |app: &mut SplinxApp, ui: &mut Ui, (label, key, id): (&str, &str, &str), values: &[&str], labels: &[&str]| {
        let current = p.get(key).and_then(Value::as_str).unwrap_or(values[0]);
        let shown = values.iter().position(|v| *v == current).and_then(|i| labels.get(i)).copied().unwrap_or(labels[0]);
        let mut pick = None;
        widgets::label_row(ui, tl!(label), 92.0, |ui| {
            pick = widgets::dropdown(ui, id, shown, labels, 110.0);
        });
        if let Some(v) = pick.and_then(|i| values.get(i)) {
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {key: v}})).ok();
        }
    };
    pick_row(app, ui, ("Edges", "wireEdges", "3d-wire-edges"), &["all", "outline"], &["All", "Outline"]);
    pick_row(app, ui, ("Hidden", "wireHidden", "3d-wire-hidden"), &["show", "hide", "dash"], &["Show", "Hide", "Dashed"]);
    row(app, ui, index, "Line Weight", "wireWidth", (num(p, "wireWidth", 0.5), " pt", 0.25));
    if p.get("wireEdges").and_then(Value::as_str) == Some("outline") {
        row(app, ui, index, "Crease", "wireCrease", (num(p, "wireCrease", 30.0), "°", 5.0));
    }
    if widgets::secondary_button(ui, tl!("Expand as Wireframes")).on_hover_text(tl!("Replace the selection with its edges as plain paths")).clicked()
        && let Err(e) = app.run("threeD.expandWireframes", json!({}))
    {
        app.status(e);
    }
}

/// Preset: a named material (chrome, hammered copper, frosted glass, oak, marble, neon…) in one pick: its options and,
/// where it has one, its colour (`threeD.applyMaterial`). Shows the preset the solid matches, else Custom.
fn preset_row(app: &mut SplinxApp, ui: &mut Ui, p: &Value) {
    let presets = splinx_effects::material_presets();
    let matches = |preset: &splinx_effects::MaterialPreset| {
        let want = splinx_effects::preset_params(preset);
        want.as_object().is_some_and(|w| w.iter().all(|(k, v)| p.get(k).unwrap_or(&Value::Null) == v || (v.is_null() && k == "material")))
    };
    let shown = presets.iter().find(|q| matches(q)).map_or("Custom", |q| q.name);
    let names: Vec<&str> = presets.iter().map(|q| q.name).collect();
    let mut pick = None;
    widgets::label_row(ui, tl!("Preset"), 92.0, |ui| {
        pick = widgets::dropdown(ui, "3d-material-preset", shown, &names, 130.0);
    });
    if let Some(q) = pick.and_then(|i| presets.get(i))
        && let Err(e) = app.run("threeD.applyMaterial", json!({"preset": q.id}))
    {
        app.status(e);
    }
}

/// Export 3D…: the selection as a glTF or OBJ file for other 3D apps.
fn export_button(app: &mut SplinxApp, ui: &mut Ui) {
    if widgets::secondary_button(ui, tl!("Export 3D…"))
        .on_hover_text(tl!("Save the 3D solids as a glTF (.glb, .gltf) or OBJ file for other 3D apps"))
        .clicked()
        && let Err(e) = app.run("threeD.exportFile", json!({}))
        && e != "cancelled"
    {
        app.status(e);
    }
    if widgets::secondary_button(ui, tl!("Add Detail View"))
        .on_hover_text(tl!("A frame showing part of it enlarged, turned and lit with it"))
        .clicked()
        && let Err(e) = app.run("threeD.detail", json!({}))
    {
        app.status(e);
    }
}

/// A lit sphere of radius `r` at `c` as one smooth mesh: rings packed towards the rim (where the
/// shading changes fastest) times 128 slices, a colour at every vertex from `color_at(normal)`
/// blended across the triangles, the outer ring exactly on the circle and a one-pixel feathered
/// edge for anti-aliasing.
fn sphere_mesh(c: egui::Pos2, r: f32, color_at: &dyn Fn([f64; 3]) -> [f64; 3]) -> egui::Shape {
    const RINGS: u32 = 48;
    const SLICES: u32 = 128;
    let rgb = |v: [f64; 3], a: u8| {
        let q = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(q(v[0]), q(v[1]), q(v[2]), a)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, rgb(color_at([0.0, 0.0, 1.0]), 255));
    let ring_r = |k: u32| {
        // even steps in the sphere's polar angle: dense near the rim
        let t = f64::from(k) / f64::from(RINGS) * std::f64::consts::FRAC_PI_2;
        t.sin()
    };
    for k in 1..=RINGS {
        let rho = ring_r(k);
        for j in 0..SLICES {
            let a = f64::from(j) / f64::from(SLICES) * std::f64::consts::TAU;
            let (x, y) = (rho * a.cos(), rho * a.sin());
            let z = (1.0 - rho * rho).max(0.0).sqrt();
            mesh.colored_vertex(egui::pos2(c.x + x as f32 * r, c.y + y as f32 * r), rgb(color_at([x, y, z]), 255));
        }
    }
    // the feather: the rim's colours fading to nothing one pixel further out
    let rim = 1 + (RINGS - 1) * SLICES;
    for j in 0..SLICES {
        let a = f64::from(j) / f64::from(SLICES) * std::f64::consts::TAU;
        let v = mesh.vertices[(rim + j) as usize].color;
        let p = egui::pos2(c.x + a.cos() as f32 * (r + 1.0), c.y + a.sin() as f32 * (r + 1.0));
        mesh.colored_vertex(p, Color32::from_rgba_unmultiplied(v.r(), v.g(), v.b(), 0));
    }
    let at = |k: u32, j: u32| 1 + (k - 1) * SLICES + (j % SLICES);
    for j in 0..SLICES {
        mesh.add_triangle(0, at(1, j), at(1, j + 1));
    }
    for k in 1..=RINGS {
        for j in 0..SLICES {
            let (a, b) = (at(k, j), at(k, j + 1));
            let (c2, d) = if k < RINGS { (at(k + 1, j), at(k + 1, j + 1)) } else { (rim + SLICES + j, rim + SLICES + (j + 1) % SLICES) };
            mesh.add_triangle(a, b, c2);
            mesh.add_triangle(b, d, c2);
        }
    }
    egui::Shape::mesh(mesh)
}

/// A live Gaussian splat scene: its camera (an orbit about what it looks at) and its clean-up.
fn splats(app: &mut SplinxApp, ui: &mut Ui, n: &Node, index: usize, p: &Value) {
    let key = p.get("key").and_then(Value::as_str).unwrap_or("");
    let count = splinx_effects::splats_of(key).map(|s| s.len());
    let shown = splinx_effects::splat_job(n).map(|j| j.splats.len());
    dim_label(ui, &format!("{} {}", tl!("Gaussian splats:"), n.name.as_deref().unwrap_or(tl!("untitled")).trim_start_matches("Gaussian Splats ")));
    match (count, shown) {
        (Some(all), Some(kept)) => {
            dim_label(ui, &format!("{} {} · {} {}", group_digits(kept), tl!("drawn"), group_digits(all), tl!("in the scene")));
        }
        _ => {
            dim_label(ui, tl!("The scene's file isn't loaded."));
        }
    }
    widgets::divider(ui);
    widgets::section_header(ui, tl!("Camera"));
    orbit_pad(app, ui, index, p);
    row(app, ui, index, "Elevation", "rotateX", (num(p, "rotateX", 0.0), "°", 1.0));
    row(app, ui, index, "Azimuth", "rotateY", (num(p, "rotateY", 0.0), "°", 1.0));
    let d = num(p, "distance", 5.0);
    let mut zoom = None;
    widgets::label_row(ui, tl!("Distance"), 92.0, |ui| {
        if let Some(v) = widgets::spin_plain(ui, ("3d", "distance"), (d * 100.0).round() / 100.0, "", 2, 64.0, (d * 0.1).max(0.01), 0.001, &[]) {
            zoom = Some(v.max(0.001));
        }
        if ui.small_button("−").on_hover_text(tl!("Closer")).clicked() {
            zoom = Some(d / 1.25);
        }
        if ui.small_button("+").on_hover_text(tl!("Farther")).clicked() {
            zoom = Some(d * 1.25);
        }
    });
    if let Some(v) = zoom {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": {"distance": v}})).ok();
    }
    row(app, ui, index, "Field of View", "fov", (num(p, "fov", 50.0), "°", 1.0));
    if p.get("captureView").is_some_and(Value::is_object)
        && widgets::flat_button(ui, tl!("Reset to Captured View"), 170.0)
            .on_hover_text(tl!("Back to the view the scene was placed with: where its photos were taken from"))
            .clicked()
        && let Some(view) = splinx_effects::splat_reset_view(n)
    {
        app.run("effect.setParams", json!({"index": index, "item": null, "params": view})).ok();
    }
    dim_label(
        ui,
        tl!("Drag the puck on the canvas or the pad above to orbit. Far from where the photos were taken, a scene breaks up into streaks."),
    );
    widgets::divider(ui);
    widgets::section_header(ui, tl!("Clean Up"));
    slider(app, ui, index, ("Faint Splats", "minOpacity"), num(p, "minOpacity", 0.0), (0.0, 60.0), "Drop splats fainter than this: haze and noise");
    slider(
        app,
        ui,
        index,
        ("Big Blobs", "dropLargest"),
        num(p, "dropLargest", 0.0),
        (0.0, 20.0),
        "Drop this share of the splats, the biggest: the soft blobs a capture leaves in the sky and at its edges (0: keep all)",
    );
    let core = p.get("captureCrop").filter(|v| v.is_object());
    let cropped = p.get("crop").is_some_and(Value::is_object);
    if let Some(core) = core {
        if widgets::check(ui, tl!("Crop to the scene"), cropped, true) {
            let crop = if cropped { Value::Null } else { core.clone() };
            app.run("effect.setParams", json!({"index": index, "item": null, "params": {"crop": crop}})).ok();
        }
        if cropped {
            // the crop box scaled about the scene's core box: smaller cuts away more of the surroundings
            let scale = crop_scale(p.get("crop"), core).unwrap_or(1.0) * 100.0;
            let mut out = None;
            widgets::label_row(ui, tl!("Crop Size"), 92.0, |ui| {
                let mut v = scale;
                let r = ui.add(egui::Slider::new(&mut v, 20.0..=200.0).suffix("%").show_value(true));
                let r = r.on_hover_text(tl!("How much of the scene round its core to keep"));
                if r.changed() || r.drag_stopped() {
                    out = Some((v, if r.dragged() { Live::Dragging } else { Live::Released }));
                }
            });
            if let Some((v, phase)) = out
                && let Some(b) = scaled_box(core, v / 100.0)
            {
                set(app, "Crop Size", index, json!({"crop": b}), phase);
            }
        }
    }
}

/// `n` with thousands grouped (1 026 508).
fn group_digits(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn box_of(v: &Value) -> Option<([f64; 3], [f64; 3])> {
    let f = |k: &str| -> Option<[f64; 3]> {
        let a = v.get(k)?.as_array()?;
        Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
    };
    Some((f("min")?, f("max")?))
}

/// The box `core` scaled by `k` about its centre.
fn scaled_box(core: &Value, k: f64) -> Option<Value> {
    let (lo, hi) = box_of(core)?;
    let c = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
    let h = [0, 1, 2].map(|i| (hi[i] - lo[i]) / 2.0 * k);
    Some(json!({"min": [c[0] - h[0], c[1] - h[1], c[2] - h[2]], "max": [c[0] + h[0], c[1] + h[1], c[2] + h[2]]}))
}

/// How `crop` compares with `core` in size (their x extents).
fn crop_scale(crop: Option<&Value>, core: &Value) -> Option<f64> {
    let (a, b) = (box_of(crop?)?, box_of(core)?);
    let (wa, wb) = (a.1[0] - a.0[0], b.1[0] - b.0[0]);
    (wb.abs() > 1e-12).then_some(wa / wb)
}

/// A labelled slider of a percentage `key`, live while dragged (one undo step).
fn slider(app: &mut SplinxApp, ui: &mut Ui, index: usize, (label, key): (&str, &str), value: f64, range: (f64, f64), tip: &str) {
    let mut out = None;
    widgets::label_row(ui, tl!(label), 92.0, |ui| {
        let mut v = value;
        let r = ui.add(egui::Slider::new(&mut v, range.0..=range.1).suffix("%").show_value(true).max_decimals(1)).on_hover_text(tl!(tip));
        if r.changed() || r.drag_stopped() {
            out = Some((v, if r.dragged() { Live::Dragging } else { Live::Released }));
        }
    });
    if let Some((v, phase)) = out {
        set(app, label, index, json!({key: (v * 10.0).round() / 10.0}), phase);
    }
}

/// A pad to orbit a splat scene's camera: drag sideways to go round (azimuth), up and down to rise and sink
/// (elevation); a dot shows where the camera is on its sphere.
fn orbit_pad(app: &mut SplinxApp, ui: &mut Ui, index: usize, p: &Value) {
    let t = Tokens::get(ui.ctx());
    let (el, az) = (num(p, "rotateX", 0.0), num(p, "rotateY", 0.0));
    let size = 112.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::click_and_drag());
    let c = rect.center();
    let r = size * 0.44;
    let painter = ui.painter_at(rect);
    painter.circle_filled(c, r, t.input);
    painter.circle_stroke(c, r, Stroke::new(1.0, t.input_border));
    // the horizon and the meridian the camera is on, seen from slightly above
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], Stroke::new(0.8, t.text_disabled));
    let (a, e) = (az.to_radians() as f32, el.to_radians() as f32);
    let dot = pos2(c.x + r * 0.9 * a.sin() * e.cos(), c.y - r * 0.9 * e.sin());
    let front = a.cos() >= 0.0;
    painter.line_segment([c, dot], Stroke::new(1.0, t.accent));
    painter.circle_filled(dot, 5.0, if front { t.accent } else { t.text_disabled });
    painter.circle_filled(c, 2.5, t.text_disabled);
    if resp.dragged() || resp.drag_stopped() {
        let d = resp.drag_delta();
        let params = json!({
            "rotateX": ((el - f64::from(d.y) * 0.4).clamp(-89.0, 89.0) * 10.0).round() / 10.0,
            "rotateY": ((az + f64::from(d.x) * 0.4) * 10.0).round() / 10.0,
        });
        set(app, "Orbit", index, params, if resp.drag_stopped() { Live::Released } else { Live::Dragging });
    }
    resp.on_hover_text(tl!("Drag to orbit: sideways goes round, up and down rises and sinks"));
}
