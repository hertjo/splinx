//! The cutting and construction tools in the UI: toolbar entries, icons and Control bar options.

use serde_json::json;
use splinx_engine::Session;

use crate::{SplinxApp, chrome, icons, tests_labels::painted_text};

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
    app
}

#[test]
fn the_cut_tools_have_their_own_icons_and_toolbar_slot() {
    for (tool, icon) in [("mirrorCut", "dt-mirror-cut"), ("lineCut", "dt-line-cut"), ("rectCut", "dt-rect-cut")] {
        let info = splinx_tools::tool_info(tool).unwrap();
        assert_eq!(icons::tool_icon(info.icon), icon);
        assert!(icons::exists(icon), "{icon}");
        assert!(crate::toolbar::BASIC.iter().flat_map(|(_, slots)| slots.iter()).any(|s| s.contains(&tool) && s.contains(&"knife")));
    }
}

#[test]
fn the_control_bar_shows_mirror_and_cut_options() {
    let mut app = app();
    app.run("tool.select", json!({"tool": "lineCut"})).unwrap();
    assert!(!painted_text(&mut app, chrome::control_bar).contains("Axis:"), "only Mirror & Cut has options");
    app.run("tool.select", json!({"tool": "mirrorCut"})).unwrap();
    let text = painted_text(&mut app, chrome::control_bar);
    for s in ["Axis:", "Free", "Keep:", "Left"] {
        assert!(text.lines().any(|l| l == s), "{s} in {text}");
    }
    app.run("tool.setOption", json!({"key": "axis", "value": "horizontal"})).unwrap();
    app.run("tool.setOption", json!({"key": "keep", "value": "bottom"})).unwrap();
    let text = painted_text(&mut app, chrome::control_bar);
    assert!(text.lines().any(|l| l == "Horizontal") && text.lines().any(|l| l == "Bottom"), "{text}");
}

/// The construction tools: their own icons, their dock slots, and the Control bar options of the two tangent tools.
#[test]
fn the_construction_tools_have_icons_slots_and_options() {
    for (tool, icon, beside) in [
        ("trimAtCrossings", "dt-trim-crossings", "knife"),
        ("tangentCircle", "dt-tangent-circle", "ellipse"),
        ("commonTangents", "dt-common-tangents", "ellipse"),
    ] {
        let info = splinx_tools::tool_info(tool).unwrap();
        assert_eq!(icons::tool_icon(info.icon), icon);
        assert!(icons::exists(icon), "{icon}");
        assert!(crate::toolbar::BASIC.iter().flat_map(|(_, slots)| slots.iter()).any(|s| s.contains(&tool) && s.contains(&beside)));
    }
    let mut app = app();
    app.run("tool.select", json!({"tool": "tangentCircle"})).unwrap();
    assert!(painted_text(&mut app, chrome::control_bar).lines().any(|l| l == "Radius:"));
    app.run("tool.select", json!({"tool": "commonTangents"})).unwrap();
    let text = painted_text(&mut app, chrome::control_bar);
    for s in ["Tangents:", "All", "Centre Line"] {
        assert!(text.lines().any(|l| l == s), "{s} in {text}");
    }
    app.run("tool.setOption", json!({"key": "tangents", "value": "internal"})).unwrap();
    assert!(painted_text(&mut app, chrome::control_bar).lines().any(|l| l == "Inner"));
}
