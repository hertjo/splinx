//! The generic parameter dialog (`ui.paramDialog`): edits a command's parameters (`__command`,
//! headed `__label`) and runs it on OK.

use serde_json::Value;

use super::{DialogSpec, form};
use crate::SplinxApp;
use crate::state::Dialog;

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |d| tl!(&d.str("__label")).to_string(),
    body: |app, ui, d| {
        let lengths = lengths(&d.str("__command"));
        form::param_fields(ui, d, &|k| lengths.contains(&k), app.session.general_unit());
        false
    },
    confirm,
    ..DialogSpec::FORM
};

/// The parameters of the commands this dialog edits that are distances.
fn lengths(command: &str) -> &'static [&'static str] {
    match command {
        "graph.create" => &["width", "height"],
        "shape.flare" => &["diameter", "pathLength"],
        "artboard.rearrange" => &["spacing"],
        "perspective.grid.set" => &["cell", "distance"],
        "object.repeat.options" => &["radius", "hSpacing", "vSpacing"],
        "text.areaOptions" => &["width", "height", "gutter", "inset", "firstBaselineMin"],
        "tool.setOption" => &["diameter"],
        _ => &[],
    }
}

/// Closes before running, so a dialog the command opens stays open.
fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let cmd = d.str("__command");
    let params = form::params(d);
    app.ui.dialog = None;
    // A tool's options (`__tool`): set as its values.
    if cmd == "tool.setOption" {
        return app.run(&cmd, serde_json::json!({"tool": d.str("__tool"), "values": params}));
    }
    // A tool's click-to-size shape (Flare) goes on the active perspective plane while the grid shows.
    let at = |x: &str, y: &str| Some(splinx_geom::Point::new(params.get(x)?.as_f64()?, params.get(y)?.as_f64()?));
    if let Some((c, p)) = at("cx", "cy").or_else(|| at("x", "y")).and_then(|pt| splinx_engine::perspective_click(&app.session, &cmd, &params, pt)) {
        return app.run(&c, p);
    }
    app.run(&cmd, params)
}
