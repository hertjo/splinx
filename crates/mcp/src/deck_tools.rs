//! Tools for the desktop app's Deck view (an `sx.deck` lecture deck shown from its built PDF):
//! open a deck, go to a slide, read where the viewer is, see the slides as one image, rebuild.

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::ToolResult;

type Args = Map<String, Value>;

fn tool(name: &str, title: &str, desc: &str, props: Value, required: &[&str], read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props, "required": required, "additionalProperties": false},
        "annotations": {"title": title, "readOnlyHint": read_only, "openWorldHint": false},
    })
}

/// The tools' definitions, in `tools/list` order.
pub fn definitions() -> Vec<Value> {
    vec![
        tool(
            "deck_open",
            "Open deck",
            "Show a lecture deck (made with sx.deck.new) in the desktop app's Deck view: its slides from the built PDF (build/<slug>.pdf), animations playing in place. Give the deck folder, its deck.json or the built PDF. Returns deck_status.",
            json!({"path": {"type": "string", "description": "The deck folder (with deck.json), its deck.json, or build/<slug>.pdf"}}),
            &["path"],
            true,
        ),
        tool(
            "deck_goto",
            "Go to slide",
            "Show a slide of the open deck in the Deck view (1-based; play: play its animation from the previous stop). Returns deck_status.",
            json!({
                "slide": {"type": "integer", "minimum": 1, "description": "The slide (a page of the PDF), 1-based"},
                "play": {"type": "boolean", "description": "Play the slide's animation (default false: shown as it ends)"},
            }),
            &["slide"],
            true,
        ),
        tool(
            "deck_status",
            "Deck status",
            "The deck open in the Deck view: folder, title, PDF, slide count, the current slide and its frame (title, main.tex line), which slides are animations (base, frames, fps, key frames, script), a rebuild under way and the last build error (LaTeX log excerpt and line).",
            json!({}),
            &[],
            true,
        ),
        tool(
            "deck_sheet",
            "Deck contact sheet",
            "One image of the open deck's slides side by side, each under its number (animation slides name their animation). Use it to review a deck after a build. Keep it modest: at most 48 slides a sheet.",
            json!({
                "first": {"type": "integer", "minimum": 1, "description": "First slide (default 1)"},
                "last": {"type": "integer", "minimum": 1, "description": "Last slide (default the last, at most first + 47)"},
                "cols": {"type": "integer", "minimum": 1, "maximum": 12, "description": "Columns (default up to 4)"},
            }),
            &[],
            true,
        ),
        tool(
            "deck_rebuild",
            "Rebuild deck",
            "Rebuild the open deck in the background: animations whose script changed since their frames (or those named) render again with Anim.beamer, then the PDF (python -m splinx deck build DIR --only pdf). The view keeps its slide and redraws the pages that changed. Check deck_status for the result (building, buildError).",
            json!({"animations": {"type": "array", "items": {"type": "string"}, "description": "Animation bases (figs/<base>-*.pdf) to render again even if their script didn't change"}}),
            &[],
            false,
        ),
    ]
}

fn exec(b: &mut dyn Backend, cmd: &str, params: Value) -> Result<Value, String> {
    b.call("engine.execute", json!({"command": cmd, "params": params}))
}

fn need_ui(b: &dyn Backend, tool: &str) -> Result<(), String> {
    if b.has_ui() {
        Ok(())
    } else {
        Err(format!("`{tool}` needs the desktop app's Deck view: connect to a running app (`splinx-cli mcp --connect 127.0.0.1:<port>`)"))
    }
}

/// A whole number argument, also sent as text ("3").
fn int(a: &Args, k: &str) -> Option<u64> {
    a.get(k).and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}

/// Run one of these tools; `None` for other tools.
pub fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Option<Result<ToolResult, String>> {
    if !name.starts_with("deck_") {
        return None;
    }
    let j = |r: Result<Value, String>| r.map(|v| ToolResult::json(&v));
    Some(need_ui(b, name).and_then(|()| match name {
        "deck_open" => {
            let path = a.get("path").and_then(Value::as_str).filter(|p| !p.trim().is_empty()).ok_or("missing string argument `path`")?;
            j(exec(b, "deck.open", json!({"path": path})))
        }
        "deck_goto" => {
            let slide = int(a, "slide").ok_or("missing integer argument `slide`")?;
            let play = a.get("play").and_then(Value::as_bool).unwrap_or(false);
            j(exec(b, "deck.goto", json!({"slide": slide, "play": play})))
        }
        "deck_status" => j(exec(b, "deck.status", json!({}))),
        "deck_sheet" => {
            let mut p = json!({});
            if int(a, "first").is_some() || int(a, "last").is_some() {
                p["slides"] = json!([int(a, "first").unwrap_or(1), int(a, "last").unwrap_or(u64::from(u32::MAX))]);
            }
            if let Some(c) = int(a, "cols") {
                p["cols"] = json!(c);
            }
            let r = exec(b, "deck.sheet", p)?;
            let png = r.get("pngBase64").and_then(Value::as_str).ok_or("the app returned no image")?;
            let info = json!({"slides": r.get("slides"), "of": r.get("of"), "width": r.get("width"), "height": r.get("height")});
            Ok(ToolResult {
                content: vec![json!({"type": "image", "data": png, "mimeType": "image/png"}), json!({"type": "text", "text": info.to_string()})],
                is_error: false,
            })
        }
        "deck_rebuild" => {
            let anims: Vec<&str> =
                a.get("animations").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            j(exec(b, "deck.rebuild", json!({"animations": anims})))
        }
        _ => Err(format!("unknown tool {name}")),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeApp {
        calls: Vec<(String, Value)>,
    }

    impl Backend for FakeApp {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "engine.execute");
            let cmd = params["command"].as_str().unwrap_or("").to_string();
            self.calls.push((cmd.clone(), params["params"].clone()));
            Ok(match cmd.as_str() {
                "deck.sheet" => {
                    json!({"pngBase64": "iVBORw0KGgo=", "width": 10, "height": 10, "of": 16, "slides": [{"slide": 1, "title": "", "animation": null}]})
                }
                _ => json!({"open": true, "slides": 16, "current": 3}),
            })
        }
        fn has_ui(&self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "fake".into()
        }
    }

    fn args(v: Value) -> Args {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn the_schemas_are_strict_and_only_rebuild_changes_files() {
        let defs = definitions();
        let names: Vec<&str> = defs.iter().filter_map(|d| d["name"].as_str()).collect();
        assert_eq!(names, ["deck_open", "deck_goto", "deck_status", "deck_sheet", "deck_rebuild"]);
        for d in &defs {
            assert_eq!(d["inputSchema"]["type"], "object");
            assert_eq!(d["inputSchema"]["additionalProperties"], false, "{}", d["name"]);
            assert_eq!(d["annotations"]["readOnlyHint"], d["name"] != "deck_rebuild", "{}", d["name"]);
            assert!(d["description"].as_str().unwrap().len() > 60);
        }
        assert_eq!(defs[0]["inputSchema"]["required"], json!(["path"]));
        assert_eq!(defs[1]["inputSchema"]["required"], json!(["slide"]));
        assert!(crate::tools::tool_definitions().iter().any(|t| t["name"] == "deck_sheet"), "listed with the other tools");
    }

    #[test]
    fn the_tools_drive_the_deck_view() {
        let mut app = FakeApp::default();
        dispatch(&mut app, "deck_open", &args(json!({"path": "~/talk"}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap(), &("deck.open".to_string(), json!({"path": "~/talk"})));
        dispatch(&mut app, "deck_goto", &args(json!({"slide": "4"}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap().1, json!({"slide": 4, "play": false}), "a number as text");
        let r = dispatch(&mut app, "deck_sheet", &args(json!({"first": 2, "cols": 3}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap().1, json!({"slides": [2, u32::MAX], "cols": 3}));
        assert_eq!(r.content[0]["type"], "image");
        dispatch(&mut app, "deck_rebuild", &args(json!({"animations": ["step1"]}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap(), &("deck.rebuild".to_string(), json!({"animations": ["step1"]})));
        dispatch(&mut app, "deck_status", &Args::new()).unwrap().unwrap();
        assert!(dispatch(&mut app, "deck_open", &Args::new()).unwrap().is_err());
        assert!(dispatch(&mut app, "deck_goto", &Args::new()).unwrap().is_err());
        assert!(dispatch(&mut app, "draw_shape", &Args::new()).is_none());
        let mut h = crate::Headless::with_document();
        assert!(dispatch(&mut h, "deck_status", &Args::new()).unwrap().unwrap_err().contains("desktop app"));
    }
}
