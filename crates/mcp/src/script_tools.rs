//! Tools for the desktop app's Script panel: run a Python figure there (the user sees the code,
//! the figure draws into its document, an animation records into the panel's timeline), read its
//! state and code, drive the timeline, read the `splinx` package's API help and time the script's
//! frames headless (`script_profile`).

use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::ToolResult;

type Args = Map<String, Value>;

/// Characters of script accepted, at most.
const MAX_CODE: usize = 1_000_000;
/// Output lines a summary keeps (the last ones).
const OUTPUT_LINES: usize = 40;
/// Characters of help text returned, at most.
const MAX_HELP: usize = 60_000;
/// How long `python_help` waits for Python (uv may fetch packages the first time).
const HELP_TIMEOUT: Duration = Duration::from_secs(120);
/// How long `script_profile` waits (every timed frame is drawn and rendered once, headless).
const PROFILE_TIMEOUT: Duration = Duration::from_secs(600);

/// The Python `python_help` runs: `sx.help()`, a pack's sheet, or one name's signature and docstring,
/// the name found on `sx` or in any pack by `splinx.help.resolve` (e.g. `FoldFunnel`, in chem).
///
/// A name that doesn't exist ends with exit code 3 and one [`MISS`] line: where the lookup
/// stopped, the missing part, the names there and the packs that have that name.
const HELP_CODE: &str = r#"import importlib, sys, types
from splinx import draw as sx
h = importlib.import_module("splinx.help")
t = sys.argv[1] if len(sys.argv) > 1 else None
def miss(at, part, names, packs):
    print("\0MISS", at, part, " ".join(names), " ".join(packs), sep="\t")
    sys.exit(3)
if t is None or t == "all" or t in h.PACK_SHEETS:
    sx.help(t)
elif hasattr(h, "resolve"):
    try:
        o = h.resolve(t)
    except LookupError as e:
        miss(getattr(e, "at", "splinx"), getattr(e, "missing", t), getattr(e, "names", ()), getattr(e, "packs", ()))
    sx.help(o)
else:  # a package from before splinx.help.resolve: names on sx only
    o, at = sx, "splinx.draw"
    for part in t.removeprefix("sx.").removeprefix("splinx.draw.").removeprefix("splinx.").split("."):
        try:
            o = getattr(o, part)
        except AttributeError:
            miss(at, part, dir(o), ())
        at = o.__name__ if isinstance(o, types.ModuleType) else at + "." + part
    sx.help(o)
"#;

/// The line `HELP_CODE` prints for a name that doesn't exist.
const MISS: &str = "\0MISS\t";

/// A friendly answer for a help topic that doesn't exist, from `HELP_CODE`'s [`MISS`] line:
/// the closest names where the lookup stopped and the packs that have the name. `None` when
/// `out` has no such line.
fn help_miss(topic: &str, out: &str) -> Option<(String, Value)> {
    let line = out.lines().find_map(|l| l.strip_prefix(MISS))?;
    let mut f = line.split('\t');
    let (at, part) = (f.next()?, f.next()?);
    let names: Vec<String> = f.next().unwrap_or("").split_whitespace().map(str::to_string).collect();
    let packs: Vec<&str> = f.next().unwrap_or("").split_whitespace().collect();
    let close = crate::agent_log::pyerr::close_names(part, &names, 6);
    let mut text = format!("No `{part}` in {at}.");
    if !close.is_empty() {
        text.push_str(&format!(" Closest: {}.", close.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ")));
    }
    if !packs.is_empty() {
        text.push_str(&format!(
            " `{part}` is in {}.",
            packs.iter().map(|p| format!("splinx.{p} (topic \"{p}.{part}\")")).collect::<Vec<_>>().join(", ")
        ));
    }
    text.push_str(" python_help with one of these names shows its signature; no topic lists the core API.");
    Some((text, json!({"topic": crate::agent_log::pyerr::cap(topic, 80), "at": at, "missing": part, "close": close, "packs": packs})))
}

fn string(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}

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
            "script_run",
            "Run script",
            "Put a Python script in the desktop app's Script panel (the user sees it there) and run it against the app; waits until it ends. Use it for animations, sliders, data-driven, repetitive or iterative figures: `from splinx import draw as sx`. An animation (sx.Anim(...).preview(), or a sequence of sx.play / sx.wait) records into the panel's timeline, which then plays in the app (scrub, loop, speed, segments): never render frames or GIFs yourself. Returns the run's state, its last output lines, errors with their lines, the parameters it declared and the timeline. Before writing a new script, call find_examples and adapt the closest example; python_help has the API. For animations, use quick:true to check layout fast, then one full run.",
            json!({
                "code": string("The whole script (Python 3), e.g. `from splinx import draw as sx` …"),
                "live": {"type": "boolean", "description": "Turn the panel's Live mode on (re-runs on every edit) or off; default: leave it"},
                "play": {"type": "boolean", "description": "Play a recorded animation on a loop when the run ends (default true)"},
                "quick": {"type": "boolean", "description": "Quick preview for this run (SPLINX_QUICK=1): every 3rd frame recorded, rasters at half resolution, marked on the timeline; use it to check layout fast, then one full run (default false)"},
                "timeout": {"type": "number", "description": "Seconds to wait for the run to end (default 180, at most 900); a run still going is reported as running"},
            }),
            &["code"],
            false,
        ),
        tool(
            "script_status",
            "Script status",
            "The Script panel's state: running, finished or failed, the last output lines, errors with their lines, a missing Python module, declared parameters and the animation timeline (frames, fps, duration, playing, loop, segments).",
            json!({}),
            &[],
            true,
        ),
        tool(
            "script_get",
            "Get script",
            "The Script panel's current Python script (the user may have edited it): its text, file name, path and whether it has unsaved changes.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "timeline_control",
            "Timeline control",
            "Drive the Script panel's animation timeline (recorded by script_run): play or pause, loop, speed, or show one moment (a frame, a time 0..1 or a segment of a sequence). Returns the timeline's state.",
            json!({
                "play": {"type": "boolean", "description": "Play (true) or pause (false)"},
                "loop": {"type": "boolean", "description": "Wrap around at the end while playing"},
                "speed": {"type": "number", "description": "Speed × real time, 0.05 to 8 (1: real time)"},
                "seek_frame": {"type": "integer", "description": "Show this frame (1-based) and pause"},
                "seek_t": {"type": "number", "description": "Show the moment at this fraction of the animation (0..1) and pause"},
                "segment": {"type": "integer", "description": "Show where this segment of a sequence starts (1-based) and pause"},
            }),
            &[],
            false,
        ),
        tool(
            "timeline_contact_sheet",
            "Timeline contact sheet",
            "One image of the Script panel's recorded animation: evenly spaced frames side by side (default 8, first and last included; or the frames you list), each under its frame number and time. Rendered from the recorded frames without playing or re-running anything. Use it to review an animation before you finish: does every beat read, is the end right, does anything overlap or jump? Keep frames modest (8–12): every image costs context.",
            json!({
                "frames": {"description": "How many evenly spaced frames (1–24, default 8), or a list of frame numbers (1-based)", "anyOf": [{"type": "integer", "minimum": 1, "maximum": 24}, {"type": "array", "items": {"type": "integer", "minimum": 1}, "maxItems": 24}]},
                "scale": {"type": "number", "description": "Pixels per point of each frame (default: tiles of about 320 px)"},
            }),
            &[],
            true,
        ),
        tool(
            "check_animation",
            "Check animation",
            "A text report on the Script panel's recorded animation: the layout check's issues (overlapping labels, labels off the canvas, lines crossing labels, tiny text) with the frames they occur in, frames that flicker (a frame that differs from both neighbours far more than they differ from each other), and optionally the last frame against a reference image or another frame (max / mean pixel difference and a small difference image). Run it with timeline_contact_sheet before you finish an animation, fix what it finds and check again.",
            json!({
                "compare_to": {
                    "type": "object",
                    "description": "Compare the last frame (or `of`) with a reference: a PNG/JPEG file or another frame",
                    "properties": {"image_path": string("A PNG or JPEG of the expected picture"), "frame": {"type": "integer", "minimum": 1, "description": "Another frame (1-based)"}},
                    "additionalProperties": false,
                },
                "of": {"type": "integer", "minimum": 1, "description": "The frame compared (default the last)"},
            }),
            &[],
            true,
        ),
        tool(
            "script_profile",
            "Profile script",
            "Time the Script panel's animation frame by frame without touching the app: the script runs headless (`python -m splinx profile`) and each frame's time is split into python (the scene building its drawing), engine (requests and commands) and raster (pixels), with the objects it leaves (shapes); returns mean / p50 / p95 / max and the slowest frames. Use it when recording or playback is slow, to see which part and which moments to make cheaper.",
            json!({
                "count": {"type": "integer", "minimum": 1, "maximum": 2000, "description": "How many frames, spread evenly (default 60)"},
                "frames": string("Frames instead of count, 1-based: \"1,120,240\", \"600-720:4\", \"last\""),
                "scale": {"type": "number", "description": "Pixels per point when rendering (default 1)"},
                "raster": {"type": "boolean", "description": "Render pixels too (default true); false times python and engine only"},
            }),
            &[],
            true,
        ),
        tool(
            "python_help",
            "Python API help",
            "Help for the `splinx` Python package scripts use, from the user's Python: no topic → the core drawing API (sx.help()); a pack (\"anim\", \"plot\", \"geo\", \"three\", \"cs\", \"physics\", \"all\") → its sheet; a name (\"Anim\", \"Transform\", \"play\", \"camera\", or a pack's own like \"FoldFunnel\" or \"sm.domain_color\") → its signature and docstring.",
            json!({"topic": string("A pack name, \"all\", or a name in `sx` (e.g. \"anim\", \"Sequence\", \"Transform\")")}),
            &[],
            true,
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
        Err(format!("`{tool}` needs the desktop app's Script panel: connect to a running app (`splinx-cli mcp --connect 127.0.0.1:<port>`)"))
    }
}

/// Run one of these tools; `None` for other tools.
pub fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Option<Result<ToolResult, String>> {
    let j = |r: Result<Value, String>| r.map(|v| ToolResult::json(&v));
    Some(match name {
        "script_run" => j(run(b, a)),
        "script_status" => j(need_ui(b, name).and_then(|()| Ok(summary(&exec(b, "script.status", json!({}))?)))),
        "script_get" => j(need_ui(b, name).and_then(|()| exec(b, "script.text", json!({})))),
        "timeline_control" => j(timeline(b, a)),
        "timeline_contact_sheet" => need_ui(b, name).and_then(|()| contact_sheet(b, a)),
        "check_animation" => need_ui(b, name).and_then(|()| check_animation(b, a)),
        "python_help" => help(b, a).map(ToolResult::text),
        "script_profile" => need_ui(b, name).and_then(|()| profile(b, a)).map(ToolResult::text),
        _ => return None,
    })
}

fn run(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    need_ui(b, "script_run")?;
    let code = a.get("code").and_then(Value::as_str).filter(|c| !c.trim().is_empty()).ok_or("missing string argument `code`")?;
    if code.len() > MAX_CODE {
        return Err(format!("the script is too long ({} characters, at most {MAX_CODE})", code.len()));
    }
    let timeout = a.get("timeout").and_then(Value::as_f64).filter(|t| t.is_finite()).unwrap_or(180.0).clamp(5.0, 900.0);
    // The user sees the script: the panel shows, holding it.
    exec(b, "window.panel", json!({"panel": "script"}))?;
    if let Some(live) = a.get("live").and_then(Value::as_bool) {
        exec(b, "script.live", json!({"on": live}))?;
    }
    exec(b, "script.setText", json!({"text": code}))?;
    let quick = a.get("quick").and_then(Value::as_bool) == Some(true);
    exec(b, "script.run", if quick { json!({"quick": true}) } else { json!({}) })?;
    let started = Instant::now();
    let mut status = loop {
        std::thread::sleep(Duration::from_millis(200));
        let st = exec(b, "script.status", json!({}))?;
        let state = st.get("state").and_then(Value::as_str).unwrap_or("");
        if !matches!(state, "running" | "findingPython") {
            break st;
        }
        if crate::call_ctx::cancelled() {
            // The client gave up on the call (the user stopped the turn): so does the run.
            exec(b, "script.stop", json!({}))?;
            return Err("cancelled: the run was stopped".into());
        }
        run_progress(&st, started.elapsed().as_secs_f64());
        if started.elapsed().as_secs_f64() > timeout {
            let mut s = summary(&st);
            s["note"] = json!("Still running: check again with script_status (script.stop stops it).");
            return Ok(s);
        }
    };
    let frames = status.pointer("/timeline/frames").and_then(Value::as_u64).unwrap_or(0);
    let mut unplayed = false;
    if frames > 1 && a.get("play").and_then(Value::as_bool) != Some(false) {
        unplayed = !play_when_ready(b);
        status = exec(b, "script.status", json!({}))?;
    }
    if matches!(status.get("state").and_then(Value::as_str), Some("failed" | "error")) && crate::agent_log::enabled() {
        // The agent log reads the whole traceback (the reply keeps only the last lines).
        crate::agent_log::note("traceback", json!(output_text(&status, 400)));
    }
    let mut s = summary(&status);
    s["note"] = json!(match status.get("state").and_then(Value::as_str) {
        Some("finished") if frames > 1 =>
            "The animation is in the Script panel's timeline and plays in the app (timeline_control drives it). Before you finish, review it: timeline_contact_sheet (the frames side by side) and check_animation (layout issues, flicker); fix what they show and check again.",
        Some("finished") => "The figure is drawn in its document in the app. Look at it with screenshot.",
        _ => "The run failed: read `output` and `errors` (line numbers are the script's), fix the script and run it again.",
    });
    if unplayed {
        s["note"] = json!(format!("{} It didn't start playing on its own: play it with timeline_control.", s["note"].as_str().unwrap_or("")));
    }
    if quick && frames > 1 {
        s["quick"] = json!(true);
        s["note"] = json!(format!(
            "{} This was a quick preview (every 3rd frame, half resolution): once the layout is right, run once more without quick.",
            s["note"].as_str().unwrap_or("")
        ));
    }
    Ok(s)
}

/// Play the timeline a finished run recorded, looping. The run is done, but the timeline can take a moment to close
/// its recording, and until then the app answers "no animation to play": try again for up to three seconds. Playing
/// is a courtesy, so it never turns a finished run into an error (a model reran an unchanged, working script three
/// times over it). Whether it plays.
fn play_when_ready(b: &mut dyn Backend) -> bool {
    let _ = exec(b, "script.timeline.loop", json!({"on": true}));
    for _ in 0..15 {
        match exec(b, "script.timeline.play", json!({"on": true})) {
            Ok(_) => return true,
            Err(e) if e.contains("no animation to play") => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => return false,
        }
    }
    false
}

/// Progress of a run for a client that asked for it: the seconds so far, and the frames an
/// animation recorded (its progress then, out of its length when known).
fn run_progress(st: &Value, seconds: f64) {
    // The animation being recorded: a new one, or the next take of the one shown.
    let tl = st.get("timeline").filter(|t| t.is_object());
    let tl = tl.and_then(|t| t.get("rerecording").filter(|r| r.is_object())).or_else(|| tl.filter(|t| t["recording"] == true));
    let recorded = tl.and_then(|t| t.get("recorded")).and_then(Value::as_f64);
    let total = tl.and_then(|t| t.get("frames")).and_then(Value::as_f64).filter(|t| *t > 0.0);
    let message = match (st.get("state").and_then(Value::as_str), recorded) {
        (Some("findingPython"), _) => format!("finding Python ({seconds:.0} s)"),
        (_, Some(r)) if r > 0.0 => format!("running {seconds:.0} s, {r:.0} frames recorded"),
        _ => format!("running {seconds:.0} s"),
    };
    // Seconds keep it increasing before any frame; frames take over once they come.
    match recorded.filter(|r| *r > 0.0) {
        Some(r) => crate::call_ctx::progress(r, total, &message),
        None => crate::call_ctx::progress(seconds.floor(), None, &message),
    }
}

/// The last `n` output lines of a run, stderr lines marked `! `.
fn output_text(st: &Value, n: usize) -> String {
    let output = st.get("output").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let skip = output.len().saturating_sub(n);
    output
        .iter()
        .skip(skip)
        .map(|l| {
            let t = l.get("text").and_then(Value::as_str).unwrap_or("");
            if l.get("stderr").and_then(Value::as_bool) == Some(true) { format!("! {t}") } else { t.to_string() }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The useful part of `script.status`, small enough to read.
pub fn summary(st: &Value) -> Value {
    let output: Vec<&Value> = st.get("output").and_then(Value::as_array).map(|o| o.iter().collect()).unwrap_or_default();
    let skipped = output.len().saturating_sub(OUTPUT_LINES);
    let mut text: Vec<String> = output
        .iter()
        .skip(skipped)
        .map(|l| {
            let t = l.get("text").and_then(Value::as_str).unwrap_or("");
            if l.get("stderr").and_then(Value::as_bool) == Some(true) { format!("! {t}") } else { t.to_string() }
        })
        .collect();
    if skipped > 0 {
        text.insert(0, format!("({skipped} earlier lines)"));
    }
    let errors: Vec<Value> = st
        .get("markers")
        .and_then(Value::as_array)
        .map(|m| m.iter().filter(|m| m.get("error").and_then(Value::as_bool) == Some(true)).filter_map(|m| m.get("line").cloned()).collect())
        .unwrap_or_default();
    let params: Vec<Value> = st
        .get("params")
        .and_then(Value::as_array)
        .map(|p| p.iter().map(|p| json!({"name": p["name"], "kind": p["kind"], "value": p["value"], "min": p["min"], "max": p["max"]})).collect())
        .unwrap_or_default();
    let mut out = json!({
        "state": st.get("state"),
        "seconds": st.get("seconds"),
        "exitCode": st.get("exitCode"),
        "output": text.join("\n"),
    });
    for (k, v) in [
        ("error", st.get("error").cloned().unwrap_or(Value::Null)),
        ("errorLines", if errors.is_empty() { Value::Null } else { Value::Array(errors) }),
        ("missingModule", st.get("missingModule").cloned().unwrap_or(Value::Null)),
        ("params", if params.is_empty() { Value::Null } else { Value::Array(params) }),
        ("timeline", timeline_summary(st.get("timeline"))),
        ("document", st.pointer("/changes/document").cloned().unwrap_or(Value::Null)),
        ("python", st.pointer("/python/label").cloned().unwrap_or(Value::Null)),
    ] {
        if !v.is_null() {
            out[k] = v;
        }
    }
    out
}

fn timeline_summary(t: Option<&Value>) -> Value {
    let Some(t) = t.filter(|t| t.is_object()) else { return Value::Null };
    let mut out = Map::new();
    for k in ["name", "frames", "recorded", "frame", "t", "fps", "duration", "loop", "playing", "speed", "segment"] {
        if let Some(v) = t.get(k).filter(|v| !v.is_null()) {
            out.insert(k.into(), v.clone());
        }
    }
    if let Some(segs) = t.get("segments").and_then(Value::as_array).filter(|s| !s.is_empty()) {
        out.insert("segments".into(), json!(segs.iter().map(|s| s.get("label").cloned().unwrap_or(Value::Null)).collect::<Vec<_>>()));
    }
    Value::Object(out)
}

fn timeline(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    need_ui(b, "timeline_control")?;
    let num = |k: &str| a.get(k).filter(|v| !v.is_null());
    if let Some(s) = num("segment") {
        exec(b, "script.timeline.seek", json!({"segment": s}))?;
    } else if let Some(f) = num("seek_frame") {
        exec(b, "script.timeline.seek", json!({"frame": f}))?;
    } else if let Some(t) = num("seek_t") {
        exec(b, "script.timeline.seek", json!({"t": t}))?;
    }
    if let Some(s) = num("speed") {
        exec(b, "script.timeline.speed", json!({"speed": s}))?;
    }
    if let Some(l) = a.get("loop").and_then(Value::as_bool) {
        exec(b, "script.timeline.loop", json!({"on": l}))?;
    }
    if let Some(p) = a.get("play").and_then(Value::as_bool) {
        exec(b, "script.timeline.play", json!({"on": p}))?;
    }
    let st = exec(b, "script.status", json!({}))?;
    match timeline_summary(st.get("timeline")) {
        Value::Null => Err("no animation in the Script panel: run one with script_run first".into()),
        t => Ok(json!({"timeline": t})),
    }
}

fn image(b64: &str) -> Value {
    json!({"type": "image", "data": b64, "mimeType": "image/png"})
}

fn contact_sheet(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let mut p = json!({});
    for k in ["frames", "scale"] {
        if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
            // A count sent as text ("8") is read as the number.
            p[k] = v.as_str().and_then(|s| s.trim().parse::<f64>().ok()).map_or_else(|| v.clone(), |n| json!(n));
        }
    }
    if let Some(n) = p["frames"].as_f64().filter(|n| n.fract() == 0.0 && *n >= 0.0) {
        p["frames"] = json!(n as u64);
    }
    let r = exec(b, "script.timeline.sheet", p)?;
    let png = r.get("pngBase64").and_then(Value::as_str).ok_or("the app returned no image")?;
    let info = json!({"frames": r.get("frames"), "of": r.get("of"), "width": r.get("width"), "height": r.get("height")});
    Ok(ToolResult { content: vec![image(png), json!({"type": "text", "text": info.to_string()})], is_error: false })
}

fn check_animation(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let mut p = json!({});
    if let Some(c) = a.get("compare_to").and_then(Value::as_object) {
        p["compareTo"] = match (c.get("image_path").and_then(Value::as_str), c.get("frame").and_then(Value::as_u64)) {
            (Some(path), _) => json!({"path": path}),
            (None, Some(f)) => json!({"frame": f}),
            _ => return Err("compare_to: give image_path or frame".into()),
        };
    }
    if let Some(of) = a.get("of").filter(|v| !v.is_null()) {
        p["of"] = of.clone();
    }
    let r = exec(b, "script.timeline.review", p)?;
    let (text, diff) = review_text(&r);
    let mut content = vec![json!({"type": "text", "text": text})];
    if let Some(d) = diff {
        content.push(image(&d));
    }
    Ok(ToolResult { content, is_error: false })
}

/// `script.timeline.review`'s result as a short report, and the difference image when there is one.
pub fn review_text(r: &Value) -> (String, Option<String>) {
    let mut out = format!(
        "Animation \"{}\": {} frames at {} fps ({:.2} s), {} recorded.\n",
        r["name"].as_str().unwrap_or(""),
        r["frames"],
        r["fps"].as_f64().map_or("?".into(), |f| format!("{f:.0}")),
        r["duration"].as_f64().unwrap_or(0.0),
        r["recorded"],
    );
    let mut problems = 0;
    match r.get("check").filter(|c| c.is_object()) {
        None => out.push_str("Layout: no report (the package didn't send one: an older package, or a scene not drawn with sx).\n"),
        Some(c) => {
            let issues = c["issues"].as_array().cloned().unwrap_or_default();
            if issues.is_empty() {
                out.push_str("Layout: clean (no overlaps, nothing off the canvas, no crossed or tiny labels).\n");
            } else {
                problems += issues.len();
                out.push_str(&format!("Layout: {} issue(s):\n", issues.len()));
                for i in issues.iter().take(40) {
                    out.push_str(&format!("  [frames {}] {}\n", i["frames"].as_str().unwrap_or("?"), i["message"].as_str().unwrap_or("")));
                }
                let more = issues.len().saturating_sub(40) as u64 + c["more"].as_u64().unwrap_or(0);
                if more > 0 {
                    out.push_str(&format!("  … {more} more\n"));
                }
            }
        }
    }
    let flicker = r["flicker"].as_array().cloned().unwrap_or_default();
    if flicker.is_empty() {
        out.push_str("Flicker: none (no frame shows something for one frame only).\n");
    } else {
        problems += flicker.len();
        let frames: Vec<String> = flicker.iter().map(|f| f["frame"].to_string()).collect();
        out.push_str(&format!(
            "Flicker: frame(s) {} differ from both neighbours far more than those differ from each other: something shows for one frame only (look at them with timeline_contact_sheet {{frames: [...]}}).\n",
            frames.join(", ")
        ));
    }
    let mut diff = None;
    if let Some(c) = r.get("compare").filter(|c| c.is_object()) {
        let against = match (c["reference"]["path"].as_str(), c["reference"]["frame"].as_u64()) {
            (Some(p), _) => p.to_string(),
            (_, Some(f)) => format!("frame {f}"),
            _ => "the reference".into(),
        };
        let pct = c["differingPixels"].as_f64().unwrap_or(0.0);
        out.push_str(&format!(
            "Compare: frame {} against {against}: max difference {} / 255, mean {}, {pct}% of pixels differ visibly{}.\n",
            c["of"],
            c["max"],
            c["mean"],
            if pct > 0.0 { " (difference image attached: red where they differ)" } else { "" }
        ));
        if pct > 0.0 {
            diff = c["diffPngBase64"].as_str().map(str::to_string);
        }
    }
    out.push_str(if problems == 0 {
        "Nothing to fix from the checks; look at the contact sheet too."
    } else {
        "Fix these in the script, run it again with script_run, then check again."
    });
    (out, diff)
}

/// Whether `topic` is a pack or a (dotted) Python name: nothing else reaches Python.
fn valid_topic(topic: &str) -> bool {
    topic.len() <= 80 && topic.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

fn help_cache() -> &'static Mutex<HashMap<String, String>> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn help(b: &mut dyn Backend, a: &Args) -> Result<String, String> {
    let topic = a.get("topic").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty());
    if let Some(t) = topic
        && !valid_topic(t)
    {
        return Err(format!("`{t}` isn't a pack or a name (letters, digits, `_` and dots)"));
    }
    let (program, args, env) = python(b);
    let key = format!("{program}\u{0}{args:?}\u{0}{env:?}\u{0}{}", topic.unwrap_or(""));
    if let Some(text) = help_cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return Ok(text);
    }
    let mut c = Command::new(&program);
    c.args(&args).arg("-c").arg(HELP_CODE).args(topic).envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let (code, out, err) = run_captured(c, HELP_TIMEOUT).map_err(|e| format!("can't run {program}: {e}"))?;
    if code == Some(3)
        && let Some((text, miss)) = help_miss(topic.unwrap_or(""), &out)
    {
        crate::agent_log::note("help_miss", miss);
        return Ok(text);
    }
    if code != Some(0) {
        let last: Vec<&str> = err.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
        return Err(format!("{program} couldn't print the help: {}", last.join("\n")));
    }
    let mut text = out;
    if text.chars().count() > MAX_HELP {
        text = text.chars().take(MAX_HELP).collect::<String>() + "\n… (cut)";
    }
    if let Ok(mut c) = help_cache().lock() {
        c.insert(key, text.clone());
    }
    Ok(text)
}

/// A Python to run: the program, the arguments before the script or `-c code`, the environment
/// it adds.
type PythonCommand = (String, Vec<String>, Vec<(String, String)>);

/// The Python the app runs scripts with (program, arguments before the script, environment);
/// without the app, the one the Script panel would find ([`detached_python`]).
pub(crate) fn python(b: &mut dyn Backend) -> PythonCommand {
    let mut cmd = if b.has_ui() { exec(b, "script.python", json!({})).ok() } else { None };
    if cmd.is_none() {
        return detached_python().clone();
    }
    // The app is still looking for the Python its scripts run with (the first time): wait for it.
    let asked = Instant::now();
    while cmd.as_ref().and_then(|c| c.get("findingPython")).and_then(Value::as_bool) == Some(true) && asked.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(250));
        cmd = exec(b, "script.python", json!({})).ok();
    }
    let program = cmd.as_ref().and_then(|c| c.get("program")).and_then(Value::as_str).unwrap_or("python3").to_string();
    let args: Vec<String> = cmd
        .as_ref()
        .and_then(|c| c.get("args"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let env: Vec<(String, String)> = cmd
        .as_ref()
        .and_then(|c| c.get("env"))
        .and_then(Value::as_object)
        .map(|e| e.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    (program, args, env)
}

/// Whether `frames` is a frame list `python -m splinx` reads ("1,120,240", "600-720:4", "last").
fn valid_frames(frames: &str) -> bool {
    !frames.is_empty()
        && frames.len() <= 200
        && frames.split(',').all(|p| {
            let p = p.trim();
            !p.is_empty()
                && (p == "last"
                    || p.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | ':'))
                    || p.strip_suffix("last").is_some_and(|r| r.ends_with('-') && r.chars().all(|c| c.is_ascii_digit() || c == '-')))
        })
}

/// The `python -m splinx profile` arguments for the tool's arguments.
fn profile_args(a: &Args) -> Result<Vec<String>, String> {
    let mut out = vec![];
    if let Some(f) = a.get("frames").and_then(Value::as_str).map(str::trim).filter(|f| !f.is_empty()) {
        if !valid_frames(f) {
            return Err(format!("`frames` takes frame numbers, ranges a-b[:step] and `last`, not `{f}`"));
        }
        out.push(format!("--frames={}", f.replace(' ', "")));
    } else {
        let n = a.get("count").and_then(Value::as_u64).unwrap_or(60);
        if !(1..=2000).contains(&n) {
            return Err(format!("`count` is 1 to 2000, not {n}"));
        }
        out.extend(["--count".into(), n.to_string()]);
    }
    if let Some(sc) = a.get("scale").and_then(Value::as_f64) {
        if !(sc > 0.0 && sc <= 8.0) {
            return Err(format!("`scale` is above 0 and at most 8, not {sc}"));
        }
        out.extend(["--scale".into(), sc.to_string()]);
    }
    if a.get("raster").and_then(Value::as_bool) == Some(false) {
        out.push("--no-raster".into());
    }
    Ok(out)
}

/// `script_profile`: the Script panel's script timed headless (its saved file when it has no
/// unsaved changes, so files next to it are found; else a copy of its text).
fn profile(b: &mut dyn Backend, a: &Args) -> Result<String, String> {
    let extra = profile_args(a)?;
    let st = exec(b, "script.text", json!({}))?;
    let text = st
        .get("text")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .ok_or("the Script panel has no script: run one with script_run first")?;
    let saved = st
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| st.get("dirty").and_then(Value::as_bool) != Some(true) && std::path::Path::new(p).is_file());
    let copy = std::env::temp_dir().join(format!("splinx-profile-{}.py", std::process::id()));
    let path = match saved {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            std::fs::write(&copy, text).map_err(|e| format!("can't write {}: {e}", copy.display()))?;
            copy.clone()
        }
    };
    let (program, args, env) = python(b);
    let mut c = Command::new(&program);
    // The frames are drawn by a headless engine: the `splinx-cli` next to this program, unless one is named.
    if std::env::var_os("SPLINX_CLI").is_none() && !env.iter().any(|(k, _)| k == "SPLINX_CLI") {
        let exe = if cfg!(windows) { "splinx-cli.exe" } else { "splinx-cli" };
        if let Some(cli) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(exe))).filter(|c| c.is_file()) {
            c.env("SPLINX_CLI", cli);
        }
    }
    c.args(&args).args(["-m", "splinx", "profile"]).arg(&path).args(&extra).envs(env);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let r = run_captured(c, PROFILE_TIMEOUT);
    if saved.is_none() {
        let _ = std::fs::remove_file(&copy);
    }
    let (code, out, err) = r.map_err(|e| format!("can't profile with {program}: {e}"))?;
    if code != Some(0) {
        let all = format!("{out}\n{err}");
        let last: Vec<&str> = all.lines().filter(|l| !l.trim().is_empty()).rev().take(12).collect::<Vec<_>>().into_iter().rev().collect();
        return Err(format!("the profile failed:\n{}", last.join("\n")));
    }
    // The table comes last (the script's own output before it).
    let table = out.find("profile of ").map_or(out.as_str(), |i| &out[i..]);
    Ok(table.trim_end().to_string())
}

/// Without the app (`splinx-cli mcp --headless`): the Python and the `splinx` package the
/// Script panel finds (the desktop app's `python_finder` and `scripts::package_dir`), looked for
/// once. `$SPLINX_PYTHON` wins; else the first of an active virtualenv, `~/.cache/splinx-venv`,
/// uv (it provides numpy and Pillow), `python3` on the PATH and the usual install folders that
/// imports numpy and Pillow (uv as soon as it is found); else the first that exists. The package
/// goes on the `PYTHONPATH`: the one the installers bundle beside this binary, else the
/// repository's.
fn detached_python() -> &'static PythonCommand {
    static FOUND: OnceLock<PythonCommand> = OnceLock::new();
    FOUND.get_or_init(|| {
        let path = splinx_engine::search_path::child_path();
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(std::path::PathBuf::from);
        let venv = std::env::var_os("VIRTUAL_ENV").map(std::path::PathBuf::from);
        let (program, args) = match std::env::var("SPLINX_PYTHON").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            Some(p) => (p, vec![]),
            None => {
                let mut fixed: Vec<std::path::PathBuf> = home.iter().flat_map(|h| [h.join(".local/bin/uv"), h.join(".cargo/bin/uv")]).collect();
                let pythons: &[&str] = if cfg!(windows) { &[] } else { &["/opt/homebrew/bin/python3", "/usr/local/bin/python3", "/usr/bin/python3"] };
                if !cfg!(windows) {
                    fixed.extend(["/opt/homebrew/bin/uv", "/usr/local/bin/uv"].map(std::path::PathBuf::from));
                }
                let pythons: Vec<std::path::PathBuf> = pythons.iter().map(std::path::PathBuf::from).collect();
                find_python(home.as_deref(), venv.as_deref(), &path, (&fixed, &pythons), |p| has_modules(p, &path))
            }
        };
        let mut env = vec![
            ("PATH".to_string(), path.to_string_lossy().into_owned()),
            (splinx_engine::search_path::NO_LOGIN_PATH.to_string(), "1".to_string()),
            ("PYTHONIOENCODING".to_string(), "utf-8".to_string()),
        ];
        let exe = std::env::current_exe().ok();
        if let Some(pp) = package_dir(exe.as_deref()).and_then(|p| python_path(&p, std::env::var_os("PYTHONPATH"))) {
            env.push(("PYTHONPATH".to_string(), pp));
        }
        (program, args, env)
    })
}

/// The Python [`detached_python`] picks (`fixed`: where uv, then Python, are looked for besides
/// the PATH), `ready` telling whether one imports numpy and Pillow.
fn find_python(
    home: Option<&std::path::Path>,
    venv: Option<&std::path::Path>,
    path: &std::ffi::OsStr,
    (uv_fixed, fixed): (&[std::path::PathBuf], &[std::path::PathBuf]),
    ready: impl Fn(&std::path::Path) -> bool,
) -> (String, Vec<String>) {
    use std::path::{Path, PathBuf};
    let venv_python = |v: &Path| if cfg!(windows) { v.join("Scripts").join("python.exe") } else { v.join("bin").join("python3") };
    let find = splinx_engine::search_path::find_in;
    let uv_run = |uv: PathBuf| {
        let args = ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python"].map(str::to_string).to_vec();
        (uv.to_string_lossy().into_owned(), args)
    };
    let mut first: Option<PathBuf> = None;
    let pythons = [venv.map(venv_python), home.map(|h| venv_python(&h.join(".cache").join("splinx-venv")))];
    for p in pythons.into_iter().flatten().filter(|p| p.is_file()) {
        if ready(&p) {
            return (p.to_string_lossy().into_owned(), vec![]);
        }
        first.get_or_insert(p);
    }
    if let Some(uv) = find("uv", path).or_else(|| uv_fixed.iter().find(|f| f.is_file()).cloned()) {
        return uv_run(uv);
    }
    let on_path = find(if cfg!(windows) { "python" } else { "python3" }, path);
    for p in on_path.into_iter().chain(fixed.iter().cloned()).filter(|p| p.is_file()) {
        if ready(&p) {
            return (p.to_string_lossy().into_owned(), vec![]);
        }
        first.get_or_insert(p);
    }
    (first.map_or_else(|| if cfg!(windows) { "python".into() } else { "python3".into() }, |p| p.to_string_lossy().into_owned()), vec![])
}

/// Whether `program` imports numpy and Pillow (within a few seconds).
fn has_modules(program: &std::path::Path, path: &std::ffi::OsStr) -> bool {
    let mut c = Command::new(program);
    c.args(["-c", "import numpy, PIL"]).env("PATH", path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    matches!(run_captured(c, Duration::from_secs(8)), Ok((Some(0), _, _)))
}

/// The folder holding the `splinx` package, as the desktop app finds it: the one the installers
/// bundle beside `exe` (macOS `Splinx.app/Contents/Resources/python`, Linux
/// `<prefix>/share/splinx/python`, beside the Windows `.exe`; a repository build's
/// `clients/python` two folders up), else the repository this was built from.
fn package_dir(exe: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let has_package = |p: &PathBuf| p.join("splinx").is_dir();
    let installed = |e: &std::path::Path| {
        let d = e.parent()?;
        [d.join("../../clients/python"), d.join("../Resources/python"), d.join("../share/splinx/python"), d.join("python")]
            .into_iter()
            .find(has_package)
    };
    let built = Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python"))).filter(has_package);
    exe.and_then(installed).or(built).map(|p| p.canonicalize().unwrap_or(p))
}

/// `PYTHONPATH`: the package, then what it was.
fn python_path(package: &std::path::Path, old: Option<std::ffi::OsString>) -> Option<String> {
    let mut parts = vec![package.to_path_buf()];
    parts.extend(old.iter().flat_map(std::env::split_paths));
    std::env::join_paths(parts).ok().map(|p| p.to_string_lossy().into_owned())
}

/// Run `c` to its end (killed after `timeout`): its exit code, stdout and stderr.
pub(crate) fn run_captured(mut c: Command, timeout: Duration) -> Result<(Option<i32>, String, String), String> {
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    // Both pipes are read while it runs: a long sheet must not fill a pipe and stall it.
    let read = |s: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = vec![];
            if let Some(mut s) = s {
                // What was read before an error is all there is.
                let _ = s.by_ref().take(4 << 20).read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let started = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.code(),
            Ok(None) if started.elapsed() > timeout => {
                // Already ended (a race with the timeout): nothing to kill.
                let _ = child.kill();
                return Err(format!("timed out after {} s", timeout.as_secs()));
            }
            Ok(None) if crate::call_ctx::cancelled() => {
                // Already ended (a race with the cancellation): nothing to kill.
                let _ = child.kill();
                return Err("cancelled".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    Ok((code, out, err))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A desktop app whose Script panel finishes every run with a recorded animation.
    #[derive(Default)]
    struct FakeApp {
        calls: Vec<(String, Value)>,
        text: String,
        playing: bool,
        /// plays refused ("no animation to play") before the timeline is ready
        not_ready: u32,
    }

    impl Backend for FakeApp {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "engine.execute");
            let cmd = params["command"].as_str().unwrap_or("").to_string();
            self.calls.push((cmd.clone(), params["params"].clone()));
            match cmd.as_str() {
                "script.setText" => {
                    self.text = params["params"]["text"].as_str().unwrap_or("").to_string();
                    Ok(json!({"lines": 1}))
                }
                "script.text" => Ok(json!({"text": self.text})),
                "script.timeline.sheet" => Ok(json!({"pngBase64": "iVBORw0KGgo=", "width": 10, "height": 10, "of": 120,
                                                    "frames": [{"frame": 1, "t": 0.0, "seconds": 0.0, "segment": "grow"}]})),
                "script.timeline.review" => Ok(json!({
                    "name": "sunflower", "frames": 120, "recorded": 120, "fps": 30.0, "duration": 4.0,
                    "check": {"issues": [{"message": "overlap: text 'a' and 'b' overlap by 2 pt (s.py:4)", "frames": "3-5"}], "clean": false},
                    "flicker": [{"frame": 17, "tiles": 12}],
                    "compare": if params["params"].get("compareTo").is_some() {
                        json!({"max": 200, "mean": 1.5, "differingPixels": 2.5, "diffPngBase64": "AAAA", "reference": {"frame": 1}, "of": 120})
                    } else { Value::Null },
                })),
                "script.timeline.play" => {
                    if self.not_ready > 0 {
                        self.not_ready -= 1;
                        return Err("no animation to play: run a script that draws an sx.Anim".into());
                    }
                    self.playing = params["params"]["on"].as_bool().unwrap_or(false);
                    Ok(json!({"playing": self.playing}))
                }
                "script.status" => Ok(json!({
                    "state": "finished", "seconds": 1.5, "exitCode": 0,
                    "output": (0..50).map(|i| json!({"text": format!("line {i}"), "stderr": false, "lines": []})).collect::<Vec<_>>(),
                    "markers": [],
                    "params": [],
                    "timeline": {"name": "sunflower", "frames": 120, "recorded": 120, "fps": 30, "duration": 4, "loop": true, "playing": self.playing,
                                 "segments": [{"label": "grow", "start": 0, "end": 3}, {"label": "wait", "start": 3, "end": 4}]},
                    "changes": {"document": "sunflower"},
                    "python": {"label": "uv"},
                })),
                _ => Ok(Value::Null),
            }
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
    fn a_timeline_not_ready_yet_never_fails_a_finished_run() {
        // ready after two refusals: it plays
        let mut app = FakeApp { not_ready: 2, ..Default::default() };
        let r = dispatch(&mut app, "script_run", &args(json!({"code": "x = 1"}))).unwrap().unwrap();
        assert!(app.playing);
        assert_eq!(app.calls.iter().filter(|(c, _)| c == "script.timeline.play").count(), 3);
        let v: Value = serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["state"], "finished");
        assert!(!v["note"].as_str().unwrap().contains("timeline_control."), "{v}");
        // never ready: still the finished run, with a pointer to timeline_control instead of an error
        let mut app = FakeApp { not_ready: 1000, ..Default::default() };
        let r = dispatch(&mut app, "script_run", &args(json!({"code": "x = 1"}))).unwrap().unwrap();
        assert!(!app.playing);
        let v: Value = serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["state"], "finished");
        assert!(v["note"].as_str().unwrap().ends_with("play it with timeline_control."), "{v}");
    }

    #[test]
    fn script_run_shows_the_code_runs_it_and_plays_the_timeline() {
        let mut app = FakeApp::default();
        let r = dispatch(&mut app, "script_run", &args(json!({"code": "from splinx import draw as sx\n"}))).unwrap().unwrap();
        let cmds: Vec<&str> = app.calls.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(&cmds[..3], ["window.panel", "script.setText", "script.run"]);
        assert_eq!(app.calls[0].1, json!({"panel": "script"}));
        assert!(cmds.contains(&"script.timeline.play") && app.playing, "{cmds:?}");
        assert_eq!(app.calls[2].1, json!({}), "a full run unless asked");
        let v: Value = serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["state"], "finished");
        assert_eq!(v["timeline"]["frames"], 120);
        assert_eq!(v["timeline"]["segments"], json!(["grow", "wait"]));
        let out = v["output"].as_str().unwrap();
        assert!(out.starts_with("(10 earlier lines)") && out.ends_with("line 49"), "{out}");
        assert!(v["note"].as_str().unwrap().contains("timeline"));
        // Not asked to play: it doesn't.
        let mut app = FakeApp::default();
        dispatch(&mut app, "script_run", &args(json!({"code": "x = 1", "play": false, "live": true}))).unwrap().unwrap();
        assert!(app.calls.iter().any(|(c, p)| c == "script.live" && p["on"] == true));
        assert!(!app.playing);
        // A quick preview: the app runs it with SPLINX_QUICK and the reply says to finish with a full run.
        let mut app = FakeApp::default();
        let r = dispatch(&mut app, "script_run", &args(json!({"code": "x = 1", "quick": true}))).unwrap().unwrap();
        assert!(app.calls.iter().any(|(c, p)| c == "script.run" && p == &json!({"quick": true})), "{:?}", app.calls);
        let v: Value = serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["quick"], true);
        assert!(v["note"].as_str().unwrap().contains("without quick"), "{v}");
        let d = definitions().into_iter().find(|t| t["name"] == "script_run").unwrap();
        assert!(d["description"].as_str().unwrap().contains("quick:true to check layout fast, then one full run"));
        assert_eq!(d["inputSchema"]["properties"]["quick"]["type"], "boolean");
    }

    #[test]
    fn script_get_and_timeline_control() {
        let mut app = FakeApp::default();
        dispatch(&mut app, "script_run", &args(json!({"code": "print(1)", "play": false}))).unwrap().unwrap();
        let r = dispatch(&mut app, "script_get", &Args::new()).unwrap().unwrap();
        assert!(r.content[0]["text"].as_str().unwrap().contains("print(1)"));
        app.calls.clear();
        let r = dispatch(&mut app, "timeline_control", &args(json!({"segment": 2, "speed": 0.5, "play": true}))).unwrap().unwrap();
        let cmds: Vec<(&str, &Value)> = app.calls.iter().map(|(c, p)| (c.as_str(), p)).collect();
        assert_eq!(cmds[0], ("script.timeline.seek", &json!({"segment": 2})));
        assert_eq!(cmds[1], ("script.timeline.speed", &json!({"speed": 0.5})));
        assert_eq!(cmds[2], ("script.timeline.play", &json!({"on": true})));
        assert!(r.content[0]["text"].as_str().unwrap().contains("\"playing\": true"));
    }

    #[test]
    fn contact_sheet_and_check_report_what_the_app_found() {
        let mut app = FakeApp::default();
        let r = dispatch(&mut app, "timeline_contact_sheet", &args(json!({"frames": [1, 60], "scale": 0.5}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap(), &("script.timeline.sheet".to_string(), json!({"frames": [1, 60], "scale": 0.5})));
        assert_eq!(r.content[0]["type"], "image");
        assert!(r.content[1]["text"].as_str().unwrap().contains("\"segment\":\"grow\""));
        dispatch(&mut app, "timeline_contact_sheet", &args(json!({"frames": "6"}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap().1, json!({"frames": 6}), "a count as text is a count");
        let r = dispatch(&mut app, "check_animation", &Args::new()).unwrap().unwrap();
        let text = r.content[0]["text"].as_str().unwrap();
        assert!(text.contains("[frames 3-5] overlap") && text.contains("Flicker: frame(s) 17") && text.contains("Fix these"), "{text}");
        assert_eq!(r.content.len(), 1, "no comparison asked: no image");
        let r = dispatch(&mut app, "check_animation", &args(json!({"compare_to": {"frame": 1}}))).unwrap().unwrap();
        assert_eq!(app.calls.last().unwrap().1, json!({"compareTo": {"frame": 1}}));
        assert!(r.content[0]["text"].as_str().unwrap().contains("frame 120 against frame 1: max difference 200"));
        assert_eq!(r.content[1]["type"], "image");
        assert!(dispatch(&mut app, "check_animation", &args(json!({"compare_to": {}}))).unwrap().is_err());
        // A clean report says so.
        let (text, diff) =
            review_text(&json!({"name": "x", "frames": 2, "recorded": 2, "fps": 30, "duration": 1, "check": {"issues": []}, "flicker": []}));
        assert!(text.contains("Layout: clean") && text.contains("Nothing to fix") && diff.is_none(), "{text}");
        // Both are read-only tools.
        for name in ["timeline_contact_sheet", "check_animation"] {
            let d = definitions().into_iter().find(|t| t["name"] == name).unwrap();
            assert_eq!(d["annotations"]["readOnlyHint"], true, "{name}");
        }
    }

    #[test]
    fn script_tools_need_the_desktop_app() {
        let mut h = crate::Headless::with_document();
        for name in ["script_run", "script_status", "script_get", "timeline_control", "timeline_contact_sheet", "check_animation", "script_profile"] {
            let r = dispatch(&mut h, name, &args(json!({"code": "x = 1"}))).unwrap();
            assert!(r.unwrap_err().contains("desktop app"), "{name}");
        }
        assert!(dispatch(&mut h, "draw_shape", &Args::new()).is_none());
    }

    #[test]
    fn profile_arguments_are_checked() {
        let p = |v: Value| profile_args(&args(v));
        assert_eq!(p(json!({})).unwrap(), ["--count", "60"]);
        assert_eq!(
            p(json!({"frames": "1, 600-720:4,last", "scale": 0.5, "raster": false})).unwrap(),
            ["--frames=1,600-720:4,last", "--scale", "0.5", "--no-raster"]
        );
        assert_eq!(p(json!({"frames": "100-last"})).unwrap(), ["--frames=100-last"]);
        for bad in [json!({"frames": "1; rm"}), json!({"frames": "--count"}), json!({"count": 0}), json!({"count": 5000}), json!({"scale": -1})] {
            assert!(p(bad.clone()).is_err(), "{bad}");
        }
        let mut app = FakeApp::default();
        assert!(dispatch(&mut app, "script_profile", &Args::new()).unwrap().unwrap_err().contains("no script"));
        let d = definitions().into_iter().find(|t| t["name"] == "script_profile").unwrap();
        assert_eq!(d["annotations"]["readOnlyHint"], true);
    }

    /// The panel's script, profiled by the real package through the Python on the PATH (skipped
    /// without one, numpy or a built `splinx-cli`).
    #[test]
    fn script_profile_times_the_panels_script() {
        struct App(String);
        impl Backend for App {
            fn call(&mut self, _: &str, params: Value) -> Result<Value, String> {
                let package = concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python");
                Ok(match params["command"].as_str() {
                    Some("script.text") => json!({"text": self.0, "dirty": true}),
                    Some("script.python") => json!({"program": "python3", "args": [], "env": {"PYTHONPATH": package}}),
                    _ => Value::Null,
                })
            }
            fn has_ui(&self) -> bool {
                true
            }
            fn describe(&self) -> String {
                "profile test".into()
            }
        }
        let code = "from splinx import draw as sx\nsx.Anim('dot', 60, 30, lambda t: sx.circle(10 + 40 * t, 15, 4), duration=1, fps=10).preview()\n";
        let r = dispatch(&mut App(code.into()), "script_profile", &args(json!({"count": 3}))).unwrap();
        match r {
            Ok(t) => {
                let text = t.content[0]["text"].as_str().unwrap().to_string();
                assert!(text.starts_with("profile of dot: 3 of 10 frames") && text.contains("worst frames"), "{text}");
            }
            Err(e) if ["No module named", "splinx-cli not found", "No such file", "can't profile"].iter().any(|n| e.contains(n)) => {}
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn an_unknown_help_topic_gets_the_closest_names() {
        let out = "\0MISS\tsplinx.draw\tpolyline\tpoly polygon path arrow live _x\tchem\n";
        let (text, miss) = help_miss("polyline", out).unwrap();
        assert!(text.starts_with("No `polyline` in splinx.draw. Closest: `poly`, `path`, `polygon`"), "{text}");
        assert!(text.contains("splinx.chem (topic \"chem.polyline\")"), "{text}");
        assert!(!text.contains("Traceback"));
        assert_eq!(miss["missing"], "polyline");
        assert!(help_miss("x", "plain help text").is_none());
    }

    /// `HELP_CODE` for `topic` with the real package, through `$SPLINX_TEST_PYTHON` or the Python
    /// on the PATH: exit code, stdout, stderr; none without a Python that has numpy.
    fn real_help(topic: &str) -> Option<(Option<i32>, String, String)> {
        let package = concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python");
        let python = std::env::var("SPLINX_TEST_PYTHON").unwrap_or_else(|_| "python3".into());
        let mut c = Command::new(python);
        c.args(["-c", HELP_CODE, topic]).env("PYTHONPATH", package).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        let (code, out, err) = run_captured(c, HELP_TIMEOUT).ok()?;
        // numpy missing for this Python: nothing to check here.
        (code == Some(0) || code == Some(3) || !err.contains("No module named")).then_some((code, out, err))
    }

    /// The real package through the Python on the PATH (skipped without one).
    #[test]
    fn python_help_answers_an_unknown_name_without_a_traceback() {
        let Some((code, out, err)) = real_help("nosuchshape") else { return };
        assert_eq!(code, Some(3), "{err}");
        let (text, _) = help_miss("nosuchshape", &out).unwrap();
        assert!(text.starts_with("No `nosuchshape` in splinx (sx or any pack)."), "{text}");
        // Where the lookup stopped, the close names there and the pack that has the name.
        let Some((code, out, err)) = real_help("sm.FoldFunnel") else { return };
        assert_eq!(code, Some(3), "{err}");
        let (text, miss) = help_miss("sm.FoldFunnel", &out).unwrap();
        assert!(text.starts_with("No `FoldFunnel` in splinx.math."), "{text}");
        assert!(text.contains("splinx.chem (topic \"chem.FoldFunnel\")"), "{text}");
        assert_eq!(miss["packs"], json!(["chem"]));
        let Some((code, out, _)) = real_help("FoldFunel") else { return };
        assert_eq!(code, Some(3));
        let (text, miss) = help_miss("FoldFunel", &out).unwrap();
        assert!(miss["close"].as_array().unwrap().contains(&json!("FoldFunnel")), "{text}");
    }

    /// Names from any pack resolve, not only those on `sx` (FoldFunnel is in chem).
    #[test]
    fn python_help_finds_names_in_any_pack() {
        for (topic, start) in
            [("FoldFunnel", "FoldFunnel("), ("chem.FoldFunnel", "FoldFunnel("), ("sm.domain_color", "domain_color("), ("Transform", "Transform")]
        {
            let Some((code, out, err)) = real_help(topic) else { return };
            assert_eq!(code, Some(0), "{topic}: {err}");
            assert!(out.starts_with(start), "{topic}: {out}");
        }
    }

    /// Without the app the package the installers bundle beside the binary (else the
    /// repository's) goes on the `PYTHONPATH`: `python3` alone has no `splinx` to import.
    #[test]
    fn detached_python_finds_the_package_and_a_python_with_numpy() {
        let root = std::env::temp_dir().join(format!("splinx-detached-{}", std::process::id()));
        let bundle = root.join("Splinx.app/Contents");
        std::fs::create_dir_all(bundle.join("Resources/python/splinx")).unwrap();
        std::fs::create_dir_all(bundle.join("MacOS")).unwrap();
        let found = package_dir(Some(&bundle.join("MacOS/splinx-cli"))).unwrap();
        assert_eq!(found, bundle.join("Resources/python").canonicalize().unwrap());
        // Elsewhere: the repository's package.
        let repo = package_dir(Some(&root.join("nowhere/splinx-cli"))).unwrap();
        assert!(repo.join("splinx/draw.py").is_file(), "{}", repo.display());
        let pp = python_path(&found, Some(std::env::join_paths(["/old"]).unwrap())).unwrap();
        assert_eq!(std::env::split_paths(&pp).collect::<Vec<_>>(), [found.clone(), "/old".into()]);

        // The splinx venv with numpy wins over a virtualenv without; none ready: the first that exists.
        let (home, venv) = (root.join("home"), root.join("venv"));
        // one component per join: the paths are compared as text, and Windows separates with `\`
        let py = |v: &std::path::Path| if cfg!(windows) { v.join("Scripts").join("python.exe") } else { v.join("bin").join("python3") };
        let splinx_venv = py(&home.join(".cache").join("splinx-venv"));
        for p in [py(&venv), splinx_venv.clone()] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "").unwrap();
        }
        let empty = std::ffi::OsString::new();
        let (program, args) = find_python(Some(&home), Some(&venv), &empty, (&[], &[]), |p| p == splinx_venv);
        assert_eq!((program, args), (splinx_venv.to_string_lossy().into_owned(), vec![]));
        let (program, _) = find_python(Some(&home), Some(&venv), &empty, (&[], &[]), |_| false);
        assert_eq!(program, py(&venv).to_string_lossy());
        // uv provides numpy and Pillow itself: it runs the code when no venv has them.
        let uv = root.join("uv");
        std::fs::write(&uv, "").unwrap();
        let (program, args) = find_python(Some(&home), Some(&venv), &empty, (std::slice::from_ref(&uv), &[]), |_| false);
        assert_eq!(program, uv.to_string_lossy());
        assert_eq!(args, ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python"]);
        let _ = std::fs::remove_dir_all(&root);

        // The env a detached run gets has the package on it.
        let (_, _, env) = detached_python();
        let pp = &env.iter().find(|(k, _)| k == "PYTHONPATH").unwrap().1;
        assert!(std::env::split_paths(pp).any(|p| p.join("splinx").is_dir()), "{pp}");
    }

    /// `python_help` without the app (`mcp --headless`) runs the real package (skipped without
    /// a Python that has numpy).
    #[test]
    fn python_help_works_without_the_app() {
        let (program, pre, env) = detached_python();
        let mut c = Command::new(program);
        c.args(pre).args(["-c", "import numpy, PIL"]).envs(env.iter().cloned()).stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null());
        if !matches!(run_captured(c, HELP_TIMEOUT), Ok((Some(0), _, _))) {
            return;
        }
        let text = help(&mut crate::backend::Detached, &args(json!({"topic": "anim"}))).unwrap();
        assert!(text.to_lowercase().contains("anim") && !text.contains("No module named"), "{text}");
    }

    #[test]
    fn help_topics_are_names_only() {
        assert!(valid_topic("anim") && valid_topic("Transform") && valid_topic("sx.Anim.preview"));
        assert!(!valid_topic("x; import os") && !valid_topic("a..b") && !valid_topic("") && !valid_topic(&"a".repeat(81)));
        let mut h = crate::Headless::with_document();
        let r = help(&mut h, &args(json!({"topic": "__import__('os')"})));
        assert!(r.unwrap_err().contains("isn't a pack"));
    }

    /// The real package's help, through the Python on the PATH (skipped without one).
    #[test]
    fn python_help_prints_the_packages_sheets() {
        let package = concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python");
        let mut c = Command::new("python3");
        c.args(["-c", HELP_CODE, "anim"]).env("PYTHONPATH", package).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        let Ok((code, out, err)) = run_captured(c, HELP_TIMEOUT) else { return };
        if code != Some(0) && err.contains("No module named") {
            return; // numpy missing for this Python: nothing to check here.
        }
        assert_eq!(code, Some(0), "{err}");
        assert!(out.to_lowercase().contains("anim"), "{out}");
    }
}
