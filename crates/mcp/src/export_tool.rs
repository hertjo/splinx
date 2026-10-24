//! `timeline_export`: export the animation the desktop app's Script panel timeline shows (MP4 1080p
//! or 4K, GIF, WebP, PNG frames, ProRes 4444 or WebM with alpha) without rewriting or re-running the script by hand. The app runs
//! the panel's script again in export mode (`script.export`); the tool follows it
//! (`script.export.status`) until the file is written, handing back an id to keep waiting on when
//! the agent's MCP client gives up on slow tools.

use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::ToolResult;

type Args = Map<String, Value>;

/// How long one call waits by default (seconds), and when the agent's MCP client cancels slow
/// tools (Codex: 60 s).
const LONG_WAIT: f64 = 1800.0;
const SHORT_WAIT: f64 = 50.0;
/// How often the export is looked at.
const POLL: Duration = Duration::from_millis(400);

pub fn definitions() -> Vec<Value> {
    vec![json!({
        "name": "timeline_export",
        "title": "Export the animation",
        "description": "Export the animation shown in the Script panel's timeline to a file: MP4 (preset 1080p or 4k = 3840 px wide), GIF, WebP, PNG frames, or video with transparency (mov: ProRes 4444, webm: VP9 with alpha), at the animation's frame rate unless fps is given. The app renders it from the script as it stands, in the background, with parallel workers: never rewrite or re-run the script just to export, and don't call a.mp4()/a.gif() in it. Default file: ~/Desktop/<animation>.<ext>. Returns the file's path, size, pixel size, frames, fps and duration when it is written (or state \"waiting\" with an id: call again with {\"wait_id\": id}).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "format": {"type": "string", "enum": ["mp4", "gif", "webp", "frames", "mov", "webm"], "description": "The file format (default mp4; frames: a folder of PNG files; mov and webm keep transparency, for overlays in video editors)"},
                "preset": {"type": "string", "enum": ["1080p", "4k"], "description": "Pixel width 1920 or 3840 (default 1080p; GIF: the animation's own size)"},
                "width": {"type": "integer", "minimum": 16, "maximum": 8192, "description": "Pixel width instead of a preset (the height follows the animation's aspect)"},
                "fps": {"type": "number", "minimum": 1, "maximum": 240, "description": "Frames per second (default: the animation's)"},
                "bg": {"type": "string", "description": "document (the artboard's white, the default except for mov and webm), transparent (WebP, PNG frames, mov and webm; the default for mov and webm) or #rrggbb"},
                "path": {"type": "string", "description": "Where to write it (a file; a folder for frames)"},
                "wait_id": {"type": "integer", "description": "Keep waiting for the export of an earlier call that returned state \"waiting\" (don't start another)"},
            },
            "additionalProperties": false,
        },
        "annotations": {"title": "Export the animation", "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
    })]
}

/// Run `timeline_export`; `None` for other tools.
pub fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Option<Result<ToolResult, String>> {
    (name == "timeline_export").then(|| export(b, a, per_call_wait()).map(|v| ToolResult::json(&v)))
}

fn per_call_wait() -> f64 {
    match std::env::var("SPLINX_AGENT").ok().as_deref() {
        Some("claude") | None => LONG_WAIT,
        Some(_) => SHORT_WAIT,
    }
}

fn exec(b: &mut dyn Backend, cmd: &str, params: Value) -> Result<Value, String> {
    b.call("engine.execute", json!({"command": cmd, "params": params}))
}

pub fn export(b: &mut dyn Backend, a: &Args, wait: f64) -> Result<Value, String> {
    if !b.has_ui() {
        return Err(
            "`timeline_export` needs the desktop app's Script panel: connect to a running app (`splinx-cli mcp --connect 127.0.0.1:<port>`)".into()
        );
    }
    let id = match a.get("wait_id").and_then(Value::as_u64) {
        Some(id) => id,
        None => {
            let mut p = Map::new();
            for k in ["format", "preset", "width", "fps", "bg", "path"] {
                if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
                    p.insert(k.into(), v.clone());
                }
            }
            let started = exec(b, "script.export", Value::Object(p))?;
            started.get("id").and_then(Value::as_u64).ok_or("the app didn't start the export")?
        }
    };
    let since = Instant::now();
    loop {
        let st = exec(b, "script.export.status", json!({"id": id}))?;
        match st.get("state").and_then(Value::as_str).unwrap_or("idle") {
            "running" => {}
            "done" => return Ok(st),
            "idle" => return Err(format!("No export {id}: it ended before (look at script_status) or never started")),
            _ => return Ok(st),
        }
        if crate::call_ctx::cancelled() {
            // Only the waiting stops: the export goes on in the app (its Export button cancels it).
            return Err(format!("cancelled: the export goes on; timeline_export {{\"wait_id\": {id}}} follows it again"));
        }
        if let Some(done) = st.get("frames").and_then(Value::as_f64) {
            let total = st.get("total").and_then(Value::as_f64);
            let of = total.map_or(String::new(), |t| format!(" of {t:.0}"));
            crate::call_ctx::progress(done, total, &format!("rendered {done:.0}{of} frames"));
        }
        if since.elapsed().as_secs_f64() >= wait {
            let mut out = st.clone();
            out["state"] = json!("waiting");
            out["note"] =
                json!(format!("Still rendering. Call timeline_export again with {{\"wait_id\": {id}}} to keep waiting; don't start another export."));
            return Ok(out);
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app whose export finishes after `polls` looks (never with `None`).
    struct App {
        polls: Option<usize>,
        seen: Vec<Value>,
        fail: bool,
    }

    impl Backend for App {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "engine.execute");
            self.seen.push(params.clone());
            match params["command"].as_str().unwrap_or("") {
                "script.export" => {
                    if self.fail {
                        Err("No animation to export: run an animation script in the Script panel first".into())
                    } else {
                        Ok(json!({"id": 3, "path": "/tmp/wave.mp4", "state": "running"}))
                    }
                }
                "script.export.status" => {
                    assert_eq!(params["params"]["id"], 3);
                    match self.polls.as_mut() {
                        Some(0) => Ok(
                            json!({"id": 3, "state": "done", "path": "/tmp/wave.mp4", "width": 3840, "height": 2160, "fps": 30, "frames": 90, "size": 12345, "duration": 3.0}),
                        ),
                        Some(n) => {
                            *n -= 1;
                            Ok(json!({"id": 3, "state": "running", "frames": 10, "total": 90}))
                        }
                        None => Ok(json!({"id": 3, "state": "running", "frames": 10, "total": 90})),
                    }
                }
                other => Err(format!("unexpected {other}")),
            }
        }
        fn has_ui(&self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "test app".into()
        }
    }

    fn args(v: Value) -> Args {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn it_starts_the_export_and_waits_for_the_file() {
        let mut app = App { polls: Some(2), seen: vec![], fail: false };
        let v = export(&mut app, &args(json!({"format": "mp4", "preset": "4k", "fps": 30, "path": "/tmp/wave.mp4"})), 60.0).unwrap();
        assert_eq!((v["state"].as_str(), v["width"].as_u64(), v["frames"].as_u64()), (Some("done"), Some(3840), Some(90)));
        assert_eq!(app.seen[0]["params"], json!({"format": "mp4", "preset": "4k", "fps": 30, "path": "/tmp/wave.mp4"}));
        assert_eq!(app.seen.len(), 4, "start, then three looks");
    }

    #[test]
    fn a_short_wait_hands_back_an_id_and_errors_pass_on() {
        let mut app = App { polls: None, seen: vec![], fail: false };
        let v = export(&mut app, &args(json!({})), 0.0).unwrap();
        assert_eq!((v["state"].as_str(), v["id"].as_u64(), v["total"].as_u64()), (Some("waiting"), Some(3), Some(90)));
        assert!(v["note"].as_str().unwrap().contains("wait_id"));
        let mut app = App { polls: Some(0), seen: vec![], fail: false };
        assert_eq!(export(&mut app, &args(json!({"wait_id": 3})), 60.0).unwrap()["state"], "done");
        assert!(app.seen.iter().all(|c| c["command"] == "script.export.status"), "waiting starts nothing new");
        let mut app = App { polls: Some(0), seen: vec![], fail: true };
        assert!(export(&mut app, &args(json!({})), 1.0).unwrap_err().contains("No animation"));
        let mut headless = crate::Headless::new();
        assert!(export(&mut headless, &args(json!({})), 1.0).unwrap_err().contains("Script panel"));
        assert!(crate::tool_definitions().iter().any(|d| d["name"] == "timeline_export"), "listed with the other tools");
        let desc = definitions()[0]["description"].as_str().unwrap().to_string();
        assert!(desc.contains("never rewrite or re-run the script"), "{desc}");
    }
}
