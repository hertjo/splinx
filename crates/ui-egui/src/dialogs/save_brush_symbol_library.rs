//! Save Brush Library and Save Symbol Library: a name and where it goes: the user library folder
//! (listed under User Defined in the library panel's menu) or a `.sxbrushes` / `.sxsymbols` file
//! picked in a save dialog. OK runs `brush.saveLibrary` or `symbol.saveLibrary`.
//!
//! Fields as Save Graphic Style Library's: `name`, `user`, `selectedOnly`, `names`, `__user`.

use serde_json::Value;
use splinx_doc::symbol_libs::SYMBOLS_EXT;
use splinx_engine::cmd::brushsymlib::BRUSHES_EXT;

use super::DialogSpec;
use super::save_swatch_library::{destination, fields, name_row, params, save};
use super::swatch_options::grid;
use crate::SplinxApp;
use crate::state::Dialog;

/// The dialog kind of Save Brush Library.
pub const BRUSHES: &str = "saveBrushLibrary";
/// The dialog kind of Save Symbol Library.
pub const SYMBOLS: &str = "saveSymbolLibrary";

pub(super) const BRUSH_SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Save Brush Library").into(),
    body: |_, ui, d| body(ui, d, tl!("Selected Brushes Only")),
    confirm,
    min_width: 360.0,
    ..DialogSpec::FORM
};
pub(super) const SYMBOL_SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Save Symbol Library").into(),
    body: |_, ui, d| body(ui, d, tl!("Selected Symbols Only")),
    confirm,
    min_width: 360.0,
    ..DialogSpec::FORM
};

/// Open Save Brush Library (`brushes`) or Save Symbol Library (`names`: the ones selected).
pub fn open(app: &mut SplinxApp, brushes: bool, names: Vec<String>) -> Result<Value, String> {
    let user = if brushes { app.session.brush_libraries.user_dir() } else { app.session.symbol_libraries.user_dir() }.is_some();
    let fields = fields(app, user, names)?;
    app.ui.dialog = Some(Dialog::new(if brushes { BRUSHES } else { SYMBOLS }, fields));
    Ok(Value::Null)
}

fn body(ui: &mut egui::Ui, d: &mut Dialog, only: &str) -> bool {
    grid(ui, |ui| {
        name_row(ui, d);
        destination(ui, d, only);
    });
    false
}

fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    if d.kind == BRUSHES {
        save(app, d, "brush.saveLibrary", BRUSHES_EXT, params(d))
    } else {
        save(app, d, "symbol.saveLibrary", SYMBOLS_EXT, params(d))
    }
}
