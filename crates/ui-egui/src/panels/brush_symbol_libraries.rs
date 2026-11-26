//! Brush and symbol libraries in the library panel (Window → Libraries → Brush Libraries, Window → Symbol
//! Libraries, and Open Brush Library / Open Symbol Library in the Brushes and Symbols panel menus).
//! A plain click on a brush adds it and applies it to the selected paths; on a symbol, adds it and
//! places an instance. Engine: `brush.addFromLibrary`, `symbol.addFromLibrary` and the other
//! `brush.*Library*` / `symbol.*Library*` commands.

use std::sync::Arc;

use egui::{Color32, Rect, Ui};
use serde_json::{Value, json};
use splinx_doc::symbol_libs::{LibrarySymbol, SYMBOL_LIBRARIES, SymbolLibrary};
use splinx_doc::{Document, Node};
use splinx_engine::cmd::brushsymlib::{self as lib, BRUSH_LIBRARIES, Brush, BrushLibrary};

use super::library_panel::{self, LibraryKind, LibraryRef, Row};
use crate::menus::Item;
use crate::theme::Tokens;
use crate::widgets::menu_item;
use crate::{SplinxApp, widgets};

/// Brush libraries in the library panel.
pub(crate) struct BrushLibraries;
/// Symbol libraries in the library panel.
pub(crate) struct SymbolLibraries;

/// Run one of this module's UI commands (`menus::UI_COMMANDS`; None: not one of them).
pub fn run_ui_command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let path = || p.get("path").and_then(Value::as_str).map(str::to_string);
    let names =
        || p.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    Some(match id {
        "window.brushLibrary" => library_panel::open_command::<BrushLibraries>(app, p, "brush.libraries", |app, key| {
            lib::brush_library(&app.session, key).map(|(i, l)| (i.id, i.name, l.len()))
        }),
        "window.symbolLibrary" => library_panel::open_command::<SymbolLibraries>(app, p, "symbol.libraries", |app, key| {
            lib::symbol_library(&app.session, key).map(|(i, l)| (i.id, i.name, l.len()))
        }),
        "window.brushLibrary.other" => other(app, path(), "brush.loadLibrary", "window.brushLibrary"),
        "window.symbolLibrary.other" => other(app, path(), "symbol.loadLibrary", "window.symbolLibrary"),
        "ui.saveBrushLibrary" => crate::dialogs::save_brush_symbol_library::open(app, true, names()),
        "ui.saveSymbolLibrary" => crate::dialogs::save_brush_symbol_library::open(app, false, names()),
        _ => return None,
    })
}

/// `load` (`brush.loadLibrary` / `symbol.loadLibrary`) params, then open the library in the panel.
pub(crate) fn load_library(app: &mut SplinxApp, load: &str, open: &str, params: Value) -> Result<Value, String> {
    let r = app.run(load, params)?;
    app.run(open, json!({ "library": r["library"] }))
}

fn other(app: &mut SplinxApp, path: Option<String>, load: &str, open: &str) -> Result<Value, String> {
    match library_panel::pick_library_file(app, path)? {
        Some(path) => load_library(app, load, open, json!({ "path": path })),
        None => Ok(Value::Null),
    }
}

/// Window → Libraries → Brush Libraries.
pub(crate) fn brush_window_menu() -> Vec<Item> {
    let mut items: Vec<Item> = BRUSH_LIBRARIES.iter().map(|b| Item::Cmd(b.name, BrushLibraries::OPEN, json!({ "library": b.id }))).collect();
    items.extend([
        Item::Sep,
        Item::Cmd("Other Library…", "window.brushLibrary.other", Value::Null),
        Item::Cmd("Save Brush Library…", "ui.saveBrushLibrary", Value::Null),
    ]);
    items
}

/// Window → Libraries → Symbol Libraries.
pub(crate) fn symbol_window_menu() -> Vec<Item> {
    let mut items: Vec<Item> = SYMBOL_LIBRARIES.iter().map(|b| Item::Cmd(b.name, SymbolLibraries::OPEN, json!({ "library": b.id }))).collect();
    items.extend([
        Item::Sep,
        Item::Cmd("Other Library…", "window.symbolLibrary.other", Value::Null),
        Item::Cmd("Save Symbol Library…", "ui.saveSymbolLibrary", Value::Null),
    ]);
    items
}

fn run(app: &mut SplinxApp, cmd: &str, params: Value) {
    if let Err(e) = app.run(cmd, params) {
        app.status(e);
    }
}

fn outline(ui: &Ui, r: Rect, on: bool, hovered: bool) {
    let t = Tokens::get(ui.ctx());
    let color = if on {
        t.accent
    } else if hovered {
        t.text
    } else {
        t.border
    };
    ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(if on { 2.0 } else { 1.0 }, color), egui::StrokeKind::Inside);
}

/// A library brush with its definition as JSON (the preview's key).
pub(crate) struct LibBrush {
    brush: Brush,
    def: Value,
}

impl LibraryKind for BrushLibraries {
    const KIND: &'static str = "brushes";
    const OPEN: &'static str = "window.brushLibrary";
    const MENU: &'static str = "Brush Libraries Menu";
    const ADD: &'static str = "Add to Brushes";
    const VIEW: super::swatches::View = super::swatches::View::LargeThumb;
    type Lib = Arc<Vec<LibBrush>>;
    type Item = LibBrush;

    fn list(app: &SplinxApp) -> Vec<LibraryRef> {
        lib::brush_library_infos(&app.session)
            .into_iter()
            .map(|l| LibraryRef { submenu: library_panel::submenu(l.category), id: l.id, name: l.name })
            .collect()
    }
    fn get(app: &SplinxApp, id: &str) -> Option<(String, Self::Lib)> {
        lib::brush_library(&app.session, id).map(|(info, l)| (info.name, shown_brushes(&l)))
    }
    fn rows<'a>(lib: &'a Self::Lib, query: &str) -> Vec<Row<'a, LibBrush>> {
        lib.iter()
            .filter(|b| query.is_empty() || b.brush.name.to_lowercase().contains(query))
            .map(|b| Row { name: &b.brush.name, item: Some(b) })
            .collect()
    }
    fn draw(_: &SplinxApp, ui: &Ui, r: Rect, b: &LibBrush, selected: bool, hovered: bool) {
        super::brushes::chip(ui, r, &b.def);
        outline(ui, r, selected, hovered);
    }
    fn row_icons(_: &Ui, _: Rect, _: &LibBrush) {}
    fn describe(b: &LibBrush) -> String {
        format!("{} ({} brush)", b.brush.name, b.brush.kind.label())
    }
    fn click(app: &mut SplinxApp, _: &Ui, id: &str, name: &str) {
        run(app, "brush.addFromLibrary", json!({"library": id, "name": name, "apply": true}));
    }
    fn add(app: &mut SplinxApp, id: &str, names: Vec<String>) {
        run(app, "brush.addFromLibrary", json!({"library": id, "names": names}));
    }
    fn menu_tail(app: &mut SplinxApp, ui: &mut Ui) {
        ui.separator();
        if menu_item(ui, tl!("Other Library…"), true, false) {
            run(app, "window.brushLibrary.other", json!({}));
        }
        if menu_item(ui, tl!("Save Brush Library…"), app.session.active().is_some(), false) {
            run(app, "ui.saveBrushLibrary", json!({}));
        }
    }
}

/// A library the panel showed, with its brushes ready to draw.
type Shown = (*const BrushLibrary, Arc<Vec<LibBrush>>);

fn shown_brushes(l: &BrushLibrary) -> Arc<Vec<LibBrush>> {
    // Kept per library (the definitions' JSON is made once, not every frame).
    thread_local! {
        static SHOWN: std::cell::RefCell<Vec<Shown>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let key = l as *const BrushLibrary;
    if let Some(v) = SHOWN.with(|s| s.borrow().iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return v;
    }
    let v = Arc::new(l.brushes.iter().map(|b| LibBrush { brush: b.clone(), def: serde_json::to_value(b).unwrap_or_default() }).collect::<Vec<_>>());
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 32 {
            s.clear();
        }
        s.push((key, v.clone()));
    });
    v
}

impl LibraryKind for SymbolLibraries {
    const KIND: &'static str = "symbols";
    const OPEN: &'static str = "window.symbolLibrary";
    const MENU: &'static str = "Symbol Libraries Menu";
    const ADD: &'static str = "Add to Symbols";
    const VIEW: super::swatches::View = super::swatches::View::LargeThumb;
    type Lib = Arc<SymbolLibrary>;
    type Item = LibrarySymbol;

    fn list(app: &SplinxApp) -> Vec<LibraryRef> {
        lib::symbol_library_infos(&app.session)
            .into_iter()
            .map(|l| LibraryRef { submenu: library_panel::submenu(l.category), id: l.id, name: l.name })
            .collect()
    }
    fn get(app: &SplinxApp, id: &str) -> Option<(String, Self::Lib)> {
        lib::symbol_library(&app.session, id).map(|(info, l)| (info.name, l))
    }
    fn rows<'a>(lib: &'a Self::Lib, query: &str) -> Vec<Row<'a, LibrarySymbol>> {
        lib.symbols
            .iter()
            .filter(|y| query.is_empty() || y.name.to_lowercase().contains(query))
            .map(|y| Row { name: &y.name, item: Some(y) })
            .collect()
    }
    fn draw(_: &SplinxApp, ui: &Ui, r: Rect, y: &LibrarySymbol, selected: bool, hovered: bool) {
        ui.painter().rect_filled(r, 0.0, Color32::WHITE);
        let key = format!("libsym:{}:{:p}", y.name, y as *const LibrarySymbol);
        if let Some(tex) = widgets::doc_preview(ui, &key, r.size(), |w, h| symbol_preview(&y.art, w, h)) {
            ui.painter().image(tex.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        outline(ui, r, selected, hovered);
    }
    fn row_icons(_: &Ui, _: Rect, _: &LibrarySymbol) {}
    fn describe(y: &LibrarySymbol) -> String {
        match y.art.geometric_bounds() {
            Some(b) => format!("{} ({:.0} × {:.0} pt)", y.name, b.width(), b.height()),
            None => y.name.clone(),
        }
    }
    fn click(app: &mut SplinxApp, _: &Ui, id: &str, name: &str) {
        run(app, "symbol.addFromLibrary", json!({"library": id, "name": name, "place": true}));
    }
    fn add(app: &mut SplinxApp, id: &str, names: Vec<String>) {
        run(app, "symbol.addFromLibrary", json!({"library": id, "names": names}));
    }
    fn menu_tail(app: &mut SplinxApp, ui: &mut Ui) {
        ui.separator();
        if menu_item(ui, tl!("Other Library…"), true, false) {
            run(app, "window.symbolLibrary.other", json!({}));
        }
        if menu_item(ui, tl!("Save Symbol Library…"), app.session.active().is_some(), false) {
            run(app, "ui.saveSymbolLibrary", json!({}));
        }
    }
}

/// A document of `w` × `h` with `art` scaled to fit, centred, with a margin.
fn symbol_preview(art: &Node, w: f64, h: f64) -> Option<Document> {
    let b = art.geometric_bounds()?;
    let k = (0.72 * w / b.width().max(1e-6)).min(0.72 * h / b.height().max(1e-6));
    let mut a = art.clone();
    a.transform(
        splinx_geom::Affine::translate((w / 2.0, h / 2.0)) * splinx_geom::Affine::scale(k) * splinx_geom::Affine::translate(-b.center().to_vec2()),
        true,
    );
    let mut d = Document::new(w, h);
    let a = d.reid(&a);
    let l = d.layers.first()?.id;
    d.insert(Some(l), 0, a).ok()?;
    Some(d)
}
