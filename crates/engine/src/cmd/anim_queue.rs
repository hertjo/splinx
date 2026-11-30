//! The render queue (`anim.queue.*`): several outputs of a document's animation, each from a preset, rendered one
//! after another.
//!
//! A preset is a set of export settings: the format (by the file extension), the size, the frame rate,
//! transparency and sound. With a width and a height the output is exactly that size, the artboard fitted inside
//! (its aspect kept) and the rest filled with white (or left transparent); with only a width, the artboard is scaled
//! to it. Built-ins cover the usual
//! deliveries (1080p and 4K video, a 1080 × 1920 vertical cut, a web GIF, Lottie, a PNG sequence with alpha, a
//! transparent WebM); saved presets live as JSON files in the support folder (`render-presets/<name>.json`). The queue
//! belongs to the session; `anim.queue.run` renders every waiting item through `anim.export`, `anim.renderFrames` or
//! `anim.exportLottie` and records each one's result.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::anim_render::RenderWatch;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.queue.add",
            "Add to Render Queue",
            [],
            None,
            "{preset: name (anim.queue.presets), path: file, or folder for a PNG sequence (the extension is the preset's when left out), from?: s, to?: s (the work area, else the whole animation), artboard?: index (0)} queue one output of the document's animation → {id, preset, path, settings}",
            has_doc,
            add
        ),
        cmd!(
            query "anim.queue.list",
            "Render Queue",
            [],
            None,
            "{} the queued outputs in order → {items: [{id, preset, path, status: waiting|rendering|done|failed|cancelled, frame?, frames? (while rendering), result?, error?}], running: true while the queue renders in the background}",
            always,
            list
        ),
        cmd!(
            "anim.queue.remove",
            "Remove from Render Queue",
            [],
            None,
            "{id?: item id | all?: true | done?: true (the finished ones)} take outputs off the queue → {removed, items}",
            always,
            remove
        ),
        cmd!(
            query "anim.queue.run",
            "Render the Queue",
            [],
            None,
            "{background?: true (on its own thread: returns at once; follow it with anim.queue.list, stop it with anim.queue.cancel)} render every waiting output in order (a failure is recorded and the rest still render) → {rendered, failed, seconds, items} | {running: true, items}",
            has_doc,
            run
        ),
        cmd!(
            query "anim.queue.cancel",
            "Cancel Rendering",
            [],
            None,
            "{} stop the queue rendering in the background: the output being rendered is cancelled (a cut-short video is deleted), the rest stay waiting → {cancelled: id | null, items}",
            always,
            cancel
        ),
        cmd!(
            query "anim.queue.presets",
            "Render Presets",
            [],
            None,
            "{} the built-in and saved render presets → {presets: [{name, about, format, width, height, fps?, transparent, audio, builtin}]}",
            always,
            presets
        ),
        cmd!(
            "anim.queue.savePreset",
            "Save Render Preset",
            [],
            None,
            "{name, format: mp4|webm|mov|gif|lottie|png, width?: px, height?: px (the box the artboard is fitted into; neither: 2 px per pt), fps?: (the animation's), transparent?: false, audio?: true, crf?: quality, about?: text} save export settings as a preset in the support folder (a built-in name is refused, a saved one replaced) → {name, path}",
            always,
            save_preset
        ),
    ]
}

/// Export settings under a name.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Preset {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// mp4, webm, mov, gif, lottie or png (a PNG sequence).
    pub format: String,
    /// The box the artboard is fitted into, pixels (none: 2 px per pt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<f64>,
    #[serde(default)]
    pub transparent: bool,
    #[serde(default = "yes")]
    pub audio: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crf: Option<f64>,
}

fn yes() -> bool {
    true
}

/// A queued output.
#[derive(Clone, Debug)]
pub struct QueueItem {
    pub id: u64,
    pub preset: Preset,
    pub path: String,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub artboard: Option<u64>,
    pub status: Status,
}

#[derive(Clone, Debug)]
pub enum Status {
    Waiting,
    /// Being rendered on the queue's own thread.
    Rendering,
    Done(Value),
    Failed(String),
    Cancelled,
}

/// The render queue running on its own thread: a session of its own renders a copy of the document; results come
/// back through `shared` and are taken into [`Session::render_queue`] whenever the queue is read ([`sync`]).
pub struct QueueRun {
    shared: Arc<Mutex<RunState>>,
    watch: Arc<RenderWatch>,
}

#[derive(Default)]
struct RunState {
    /// The item being rendered.
    current: Option<u64>,
    /// Finished items, not yet taken into the session's queue.
    results: Vec<(u64, Status)>,
    finished: bool,
}

const FORMATS: [&str; 6] = ["mp4", "webm", "mov", "gif", "lottie", "png"];

pub fn builtins() -> Vec<Preset> {
    let p = |name: &str, about: &str, format: &str, w: Option<u32>, h: Option<u32>, fps: Option<f64>, transparent: bool| Preset {
        name: name.into(),
        about: about.into(),
        format: format.into(),
        width: w,
        height: h,
        fps,
        transparent,
        audio: !matches!(format, "gif" | "png" | "lottie"),
        crf: None,
    };
    vec![
        p("1080p", "H.264 video, 1920 × 1080", "mp4", Some(1920), Some(1080), None, false),
        p("4k", "H.264 video, 3840 × 2160", "mp4", Some(3840), Some(2160), None, false),
        p("vertical", "H.264 video, 1080 × 1920, for phones", "mp4", Some(1080), Some(1920), None, false),
        p("square", "H.264 video, 1080 × 1080", "mp4", Some(1080), Some(1080), None, false),
        p("gif", "an animated GIF 640 px wide at 15 fps, for the web", "gif", Some(640), None, Some(15.0), false),
        p("lottie", "Lottie JSON for web and app players", "lottie", None, None, None, false),
        p("pngAlpha", "a PNG sequence with transparency, 1920 × 1080, one file per frame", "png", Some(1920), Some(1080), None, true),
        p("webmAlpha", "VP9 video with transparency, 1920 × 1080", "webm", Some(1920), Some(1080), None, true),
    ]
}

fn ext(format: &str) -> &'static str {
    match format {
        "mp4" => "mp4",
        "webm" => "webm",
        "mov" => "mov",
        "gif" => "gif",
        "lottie" => "json",
        _ => "",
    }
}

fn dir(s: &Session) -> Option<PathBuf> {
    s.preset_dir.clone().map(|d| d.join("render")).or_else(|| crate::support_dir().map(|d| d.join("render-presets")))
}

fn saved(s: &Session) -> Vec<Preset> {
    let Some(d) = dir(s) else { return vec![] };
    let Ok(rd) = std::fs::read_dir(&d) else { return vec![] };
    let mut v: Vec<Preset> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str(&t).ok())
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

fn find(s: &Session, name: &str) -> Option<Preset> {
    builtins().into_iter().chain(saved(s)).find(|p| p.name.eq_ignore_ascii_case(name))
}

fn preset_json(p: &Preset, builtin: bool) -> Value {
    json!({"name": p.name, "about": p.about, "format": p.format, "width": p.width, "height": p.height, "fps": p.fps,
        "transparent": p.transparent, "audio": p.audio, "builtin": builtin})
}

fn item_json(it: &QueueItem) -> Value {
    let mut v = json!({"id": it.id, "preset": it.preset.name, "path": it.path});
    match &it.status {
        Status::Waiting => v["status"] = json!("waiting"),
        Status::Rendering => v["status"] = json!("rendering"),
        Status::Cancelled => v["status"] = json!("cancelled"),
        Status::Done(r) => {
            v["status"] = json!("done");
            v["result"] = r.clone();
        }
        Status::Failed(e) => {
            v["status"] = json!("failed");
            v["error"] = json!(e);
        }
    }
    v
}

/// The pixels per point that fit the artboard `w × h` into the preset's box (2 without one).
pub fn fit_scale(p: &Preset, w: f64, h: f64) -> f64 {
    let sx = p.width.map(|x| f64::from(x) / w.max(1e-6));
    let sy = p.height.map(|y| f64::from(y) / h.max(1e-6));
    match (sx, sy) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => 2.0,
    }
}

/// The output size for preset `p`: a box is the exact frame (`width`, `height`); a width or height alone scales the
/// `w × h` pt artboard to it (each side even for video, which encoders need).
fn size(v: &mut Value, p: &Preset, w: f64, h: f64, even: bool) {
    if let (Some(bw), Some(bh)) = (p.width, p.height) {
        v["width"] = json!(if even { bw & !1 } else { bw });
        v["height"] = json!(if even { bh & !1 } else { bh });
        return;
    }
    let s = fit_scale(p, w, h);
    if even {
        let fit = |px: f64| ((px * s / 2.0).floor() * 2.0).max(2.0) / px;
        v["scale"] = json!(fit(w).min(fit(h)));
    } else {
        v["scale"] = json!(s);
    }
}

/// The command and its parameters that render `it` from a `w × h` pt artboard.
fn command_for(it: &QueueItem, w: f64, h: f64) -> (&'static str, Value) {
    let p = &it.preset;
    let mut v = json!({});
    for (k, x) in [("from", it.from), ("to", it.to), ("fps", p.fps)] {
        if let Some(x) = x {
            v[k] = json!(x);
        }
    }
    if let Some(a) = it.artboard {
        v["artboard"] = json!(a);
    }
    match p.format.as_str() {
        "lottie" => {
            v["path"] = json!(it.path);
            ("anim.exportLottie", v)
        }
        "png" => {
            v["dir"] = json!(it.path);
            v["format"] = json!("png");
            size(&mut v, p, w, h, false);
            if p.transparent {
                v["transparent"] = json!(true);
            }
            ("anim.renderFrames", v)
        }
        _ => {
            v["path"] = json!(it.path);
            size(&mut v, p, w, h, true);
            if p.transparent {
                v["transparent"] = json!(true);
            }
            if p.format != "gif" {
                v["audio"] = json!(p.audio);
            }
            if let Some(c) = p.crf {
                v["crf"] = json!(c);
            }
            ("anim.export", v)
        }
    }
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.queue.add";
    let name = p.get("preset").and_then(Value::as_str).ok_or_else(|| bad(C, "preset: a name from anim.queue.presets"))?;
    let preset = find(s, name).ok_or_else(|| bad(C, format!("no render preset {name:?}")))?;
    let mut path = expand_home(p.get("path").and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or_else(|| bad(C, "path: where to write it"))?);
    let e = ext(&preset.format);
    if !e.is_empty() && std::path::Path::new(&path).extension().is_none() {
        path = format!("{path}.{e}");
    }
    let num = |k: &str| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_f64().filter(|x| x.is_finite() && *x >= 0.0).map(Some).ok_or_else(|| bad(C, format!("{k}: seconds"))),
        }
    };
    let (from, to) = (num("from")?, num("to")?);
    let artboard = p.get("artboard").and_then(Value::as_u64);
    let id = s.render_queue.iter().map(|i| i.id).max().unwrap_or(0) + 1;
    let it = QueueItem { id, preset, path, from, to, artboard, status: Status::Waiting };
    let (w, h) = artboard_size(s, artboard);
    let (cmd, settings) = command_for(&it, w, h);
    let out = json!({"id": id, "preset": it.preset.name, "path": it.path, "settings": {"command": cmd, "params": settings}});
    s.render_queue.push(it);
    Ok(out)
}

/// `path` with a leading `~/` as the home folder.
fn expand_home(path: &str) -> String {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok().filter(|h| !h.is_empty());
    match (path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")), home) {
        (Some(rest), Some(h)) => std::path::Path::new(&h).join(rest).to_string_lossy().into_owned(),
        _ => path.to_string(),
    }
}

fn artboard_size(s: &Session, artboard: Option<u64>) -> (f64, f64) {
    s.doc()
        .ok()
        .and_then(|st| st.doc.artboards.get(artboard.unwrap_or(0) as usize).map(|a| (a.rect.width(), a.rect.height())))
        .unwrap_or((800.0, 600.0))
}

/// Refuse parameters other than `keys`.
fn known(c: &str, p: &Value, keys: &[&str]) -> Result<()> {
    match p.as_object().and_then(|o| o.keys().find(|k| !keys.contains(&k.as_str()))) {
        Some(k) => Err(bad(c, format!("unknown parameter {k}{}", if keys.is_empty() { String::new() } else { format!(" ({})", keys.join(", ")) }))),
        None => Ok(()),
    }
}

/// Take the background run's results into the queue: finished items get their status, the one being rendered
/// shows as rendering; a finished run is let go.
fn sync(s: &mut Session) {
    let Some(run) = &s.queue_run else { return };
    let cancelled = run.watch.cancelled();
    let (current, results, finished) = {
        let mut st = run.shared.lock().unwrap_or_else(|e| e.into_inner());
        (st.current, std::mem::take(&mut st.results), st.finished)
    };
    for (id, status) in results {
        if let Some(it) = s.render_queue.iter_mut().find(|i| i.id == id) {
            it.status = status;
        }
    }
    for it in &mut s.render_queue {
        if matches!(it.status, Status::Rendering) && Some(it.id) != current {
            it.status = Status::Waiting;
        } else if Some(it.id) == current && matches!(it.status, Status::Waiting) {
            it.status = Status::Rendering;
        }
    }
    if finished {
        // nothing is rendering any more: an item still shown so is final (cancelled if a cancel was asked for)
        for it in &mut s.render_queue {
            if matches!(it.status, Status::Rendering) {
                it.status = if cancelled { Status::Cancelled } else { Status::Waiting };
            }
        }
        s.queue_run = None;
    }
}

/// The queue as JSON, the item being rendered with its frame count.
fn items_json(s: &Session) -> Vec<Value> {
    s.render_queue
        .iter()
        .map(|it| {
            let mut v = item_json(it);
            if let (Status::Rendering, Some(run)) = (&it.status, &s.queue_run) {
                v["frame"] = json!(run.watch.done.load(Ordering::Relaxed));
                v["frames"] = json!(run.watch.total.load(Ordering::Relaxed));
            }
            v
        })
        .collect()
}

fn listing(s: &mut Session) -> Value {
    sync(s);
    let mut out = json!({"items": items_json(s)});
    if s.queue_run.is_some() {
        out["running"] = json!(true);
    }
    out
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    known("anim.queue.list", p, &[])?;
    Ok(listing(s))
}

fn cancel(s: &mut Session, p: &Value) -> Result<Value> {
    known("anim.queue.cancel", p, &[])?;
    sync(s);
    let current = s.queue_run.as_ref().and_then(|run| {
        run.watch.cancel.store(true, Ordering::Relaxed);
        run.shared.lock().unwrap_or_else(|e| e.into_inner()).current
    });
    let mut out = listing(s);
    out["cancelled"] = json!(current);
    Ok(out)
}

/// Render the queue item `it` with session `s` (the item's folder created first) → its status.
fn render_item(s: &mut Session, it: &QueueItem) -> Status {
    let (w, h) = artboard_size(s, it.artboard);
    let (cmd, params) = command_for(it, w, h);
    // the folder it goes in (a PNG sequence: the folder itself)
    let folder = if cmd == "anim.renderFrames" { Some(PathBuf::from(&it.path)) } else { PathBuf::from(&it.path).parent().map(PathBuf::from) };
    if let Some(f) = folder.filter(|f| !f.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(f);
    }
    match s.execute(cmd, &params) {
        Ok(r) => Status::Done(r),
        Err(_) if s.render_watch.as_ref().is_some_and(|w| w.cancelled()) => Status::Cancelled,
        Err(e) => Status::Failed(e.to_string()),
    }
}

/// The background run: render `todo` one after another with `worker`, reporting into `st`. Each item is claimed
/// (made `current`) and reported (its result in, `current` cleared) under one lock, so a listing never sees an item
/// that is neither. A cancel stops before the next item; the item claimed for it (the first one is claimed before
/// the thread starts) is reported cancelled, so a finished run leaves no item rendering.
fn work(worker: &mut Session, todo: &[QueueItem], st: &Mutex<RunState>, wt: &RenderWatch) {
    let lock = || st.lock().unwrap_or_else(|e| e.into_inner());
    for it in todo {
        {
            let mut g = lock();
            if wt.cancelled() {
                break;
            }
            g.current = Some(it.id);
        }
        let status = crate::guard::catch_panic(|| render_item(worker, it)).unwrap_or_else(|m| Status::Failed(format!("internal error: {m}")));
        let mut g = lock();
        g.results.push((it.id, status));
        g.current = None;
    }
    let mut g = lock();
    if let Some(id) = g.current.take() {
        g.results.push((id, if wt.cancelled() { Status::Cancelled } else { Status::Waiting }));
    }
    g.finished = true;
}

/// Start rendering the waiting items on a thread of their own, from a copy of the document.
fn run_in_background(s: &mut Session) -> Result<Value> {
    const C: &str = "anim.queue.run";
    let doc = s.doc()?.doc.clone();
    let todo: Vec<QueueItem> = s.render_queue.iter().filter(|i| matches!(i.status, Status::Waiting)).cloned().collect();
    let shared = Arc::new(Mutex::new(RunState { current: todo.first().map(|i| i.id), ..Default::default() }));
    let watch = Arc::new(RenderWatch::default());
    let (preset_dir, prefs) = (s.preset_dir.clone(), s.prefs.clone());
    let (st, wt) = (shared.clone(), watch.clone());
    std::thread::Builder::new()
        .name("splinx-render-queue".into())
        .spawn(move || {
            let mut worker = Session::new();
            worker.prefs = prefs;
            worker.preset_dir = preset_dir;
            worker.render_watch = Some(wt.clone());
            worker.add_document((*doc).clone(), None);
            work(&mut worker, &todo, &st, &wt);
        })
        .map_err(|e| bad(C, format!("no thread to render on: {e}")))?;
    s.queue_run = Some(QueueRun { shared, watch });
    Ok(listing(s))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.queue.remove";
    known(C, p, &["id", "all", "done"])?;
    sync(s);
    if s.queue_run.is_some() && p.get("done").and_then(Value::as_bool) != Some(true) {
        return Err(bad(C, "the queue is rendering: cancel it first (anim.queue.cancel)"));
    }
    let before = s.render_queue.len();
    if p.get("all").and_then(Value::as_bool) == Some(true) {
        s.render_queue.clear();
    } else if p.get("done").and_then(Value::as_bool) == Some(true) {
        s.render_queue.retain(|i| matches!(i.status, Status::Waiting | Status::Rendering));
    } else {
        let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(C, "id, all: true or done: true"))?;
        if !s.render_queue.iter().any(|i| i.id == id) {
            return Err(bad(C, format!("no queued output {id}")));
        }
        s.render_queue.retain(|i| i.id != id);
    }
    Ok(json!({"removed": before - s.render_queue.len(), "items": s.render_queue.iter().map(item_json).collect::<Vec<_>>()}))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.queue.run";
    known(C, p, &["background"])?;
    sync(s);
    if s.queue_run.is_some() {
        return Err(bad(C, "the queue is rendering already (anim.queue.cancel stops it)"));
    }
    if p.get("background").and_then(Value::as_bool) == Some(true) && !cfg!(target_arch = "wasm32") {
        return run_in_background(s);
    }
    let t0 = std::time::Instant::now();
    let (mut rendered, mut failed) = (0, 0);
    for i in 0..s.render_queue.len() {
        if !matches!(s.render_queue[i].status, Status::Waiting) {
            continue;
        }
        let it = s.render_queue[i].clone();
        let status = render_item(s, &it);
        match status {
            Status::Done(_) => rendered += 1,
            _ => failed += 1,
        }
        s.render_queue[i].status = status;
    }
    Ok(json!({"rendered": rendered, "failed": failed, "seconds": (t0.elapsed().as_secs_f64() * 1000.0).round() / 1000.0,
        "items": s.render_queue.iter().map(item_json).collect::<Vec<_>>()}))
}

fn presets(s: &mut Session, _p: &Value) -> Result<Value> {
    let b = builtins();
    let mut v: Vec<Value> = b.iter().map(|p| preset_json(p, true)).collect();
    v.extend(saved(s).iter().filter(|p| !b.iter().any(|x| x.name.eq_ignore_ascii_case(&p.name))).map(|p| preset_json(p, false)));
    Ok(json!({"presets": v}))
}

fn save_preset(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.queue.savePreset";
    let name = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(C, "name"))?;
    if name.contains(['/', '\\', '.']) {
        return Err(bad(C, "a name without / \\ or ."));
    }
    if builtins().iter().any(|b| b.name.eq_ignore_ascii_case(name)) {
        return Err(bad(C, format!("{name} is a built-in preset")));
    }
    let format = p
        .get("format")
        .and_then(Value::as_str)
        .filter(|f| FORMATS.contains(f))
        .ok_or_else(|| bad(C, "format: mp4, webm, mov, gif, lottie or png"))?;
    let px = |k: &str| -> Result<Option<u32>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_u64().filter(|x| (16..=16384).contains(x)).map(|x| Some(x as u32)).ok_or_else(|| bad(C, format!("{k}: 16–16384 px"))),
        }
    };
    let preset = Preset {
        name: name.into(),
        about: p.get("about").and_then(Value::as_str).unwrap_or("").into(),
        format: format.into(),
        width: px("width")?,
        height: px("height")?,
        fps: p.get("fps").and_then(Value::as_f64).filter(|f| (1.0..=120.0).contains(f)),
        transparent: p.get("transparent").and_then(Value::as_bool).unwrap_or(false),
        audio: p.get("audio").and_then(Value::as_bool).unwrap_or(true),
        crf: p.get("crf").and_then(Value::as_f64),
    };
    let folder = dir(s).ok_or_else(|| bad(C, "no support folder to save presets in"))?;
    std::fs::create_dir_all(&folder).map_err(|e| bad(C, e.to_string()))?;
    let path = folder.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(&preset).unwrap_or_default()).map_err(|e| bad(C, e.to_string()))?;
    Ok(json!({"name": name, "path": path.to_string_lossy()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_fit_the_artboard_and_the_queue_renders_in_order() {
        let mut s = Session::new();
        let tmp = std::env::temp_dir().join(format!("sx-queue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        s.preset_dir = Some(tmp.join("presets"));
        s.execute("file.new", &json!({"width": 320, "height": 180})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 40, "height": 40})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0.5, "value": 100})).unwrap();
        // 1080p fits a 320 × 180 artboard at 6 px per pt; vertical at 3.375 (its width)
        let p = |n: &str| builtins().into_iter().find(|p| p.name == n).unwrap();
        assert!((fit_scale(&p("1080p"), 320.0, 180.0) - 6.0).abs() < 1e-9);
        assert!((fit_scale(&p("vertical"), 320.0, 180.0) - 3.375).abs() < 1e-9);
        s.execute("anim.queue.savePreset", &json!({"name": "tiny", "format": "png", "width": 64})).unwrap();
        assert!(s.execute("anim.queue.savePreset", &json!({"name": "gif", "format": "gif"})).is_err(), "built-in names are taken");
        let names: Vec<String> = s.execute("anim.queue.presets", &json!({})).unwrap()["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"tiny".to_string()) && names.contains(&"lottie".to_string()));
        // every preset with a box renders exactly that box
        for b in builtins().iter().filter(|b| b.height.is_some()) {
            let q = s.execute("anim.queue.add", &json!({"preset": b.name, "path": tmp.join(&b.name).to_string_lossy()})).unwrap();
            let pr = &q["settings"]["params"];
            assert_eq!((pr["width"].as_u64(), pr["height"].as_u64()), (b.width.map(u64::from), b.height.map(u64::from)), "{q}");
        }
        s.execute("anim.queue.remove", &json!({"all": true})).unwrap();
        // a wide artboard in the vertical box: 1080 × 1920 frames, the page centred, white above and below
        let r = s
            .execute("anim.renderFrames", &json!({"dir": tmp.join("v").to_string_lossy(), "width": 1080, "height": 1920, "from": 0, "to": 0}))
            .unwrap();
        assert_eq!((r["width"].as_u64(), r["height"].as_u64()), (Some(1080), Some(1920)), "{r}");
        let a = s.execute("anim.queue.add", &json!({"preset": "tiny", "path": tmp.join("seq").to_string_lossy()})).unwrap();
        assert_eq!(a["settings"]["command"], "anim.renderFrames");
        assert!((a["settings"]["params"]["scale"].as_f64().unwrap() - 0.2).abs() < 1e-9);
        let b = s.execute("anim.queue.add", &json!({"preset": "lottie", "path": tmp.join("web").to_string_lossy()})).unwrap();
        assert!(b["path"].as_str().unwrap().ends_with("web.json"), "{b}");
        // a folder inside a file can't be made on any system (a root folder can on Windows)
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("file"), "").unwrap();
        s.execute("anim.queue.add", &json!({"preset": "tiny", "path": tmp.join("file").join("x").to_string_lossy()})).unwrap();
        let r = s.execute("anim.queue.run", &json!({})).unwrap();
        assert_eq!(r["rendered"], 2, "{r}");
        assert_eq!(r["failed"], 1, "a failure is recorded, the rest render: {r}");
        assert!(tmp.join("web.json").exists() && tmp.join("seq").join("f-00001.png").exists());
        assert_eq!(s.execute("anim.queue.remove", &json!({"done": true})).unwrap()["items"].as_array().unwrap().len(), 0);
        assert!(s.execute("anim.queue.add", &json!({"preset": "nope", "path": "x"})).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Waits (at most a minute) until the background run is over → the last listing.
    fn settle(s: &mut Session) -> Value {
        let t0 = std::time::Instant::now();
        loop {
            let l = s.execute("anim.queue.list", &json!({})).unwrap();
            if l.get("running").is_none() || t0.elapsed().as_secs() > 60 {
                return l;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// A cancel that lands before the worker thread starts the first item (claimed when the run began, so already
    /// listed as rendering) leaves that item cancelled, not rendering, once the run is over; the rest stay waiting.
    #[test]
    fn a_cancel_before_the_worker_starts_leaves_no_item_rendering() {
        let mut s = Session::new();
        let tmp = std::env::temp_dir().join(format!("sx-queue-early-{}", std::process::id()));
        s.execute("file.new", &json!({"width": 160, "height": 90})).unwrap();
        for n in ["a", "b"] {
            s.execute("anim.queue.add", &json!({"preset": "lottie", "path": tmp.join(n).to_string_lossy()})).unwrap();
        }
        let todo: Vec<QueueItem> = s.render_queue.clone();
        // the state run_in_background starts with, its thread not yet going
        let shared = Arc::new(Mutex::new(RunState { current: Some(todo[0].id), ..Default::default() }));
        let watch = Arc::new(RenderWatch::default());
        s.queue_run = Some(QueueRun { shared: shared.clone(), watch: watch.clone() });
        let l = s.execute("anim.queue.list", &json!({})).unwrap();
        assert_eq!((l["items"][0]["status"].as_str(), l["running"].as_bool()), (Some("rendering"), Some(true)), "{l}");
        let c = s.execute("anim.queue.cancel", &json!({})).unwrap();
        assert_eq!(c["cancelled"], todo[0].id, "{c}");
        // now the worker gets to run: it sees the cancel before rendering anything
        work(&mut Session::new(), &todo, &shared, &watch);
        let l = s.execute("anim.queue.list", &json!({})).unwrap();
        assert!(l.get("running").is_none(), "{l}");
        let st: Vec<&str> = l["items"].as_array().unwrap().iter().map(|i| i["status"].as_str().unwrap()).collect();
        assert_eq!(st, ["cancelled", "waiting"], "{l}");
        assert!(!tmp.join("a.json").exists(), "nothing rendered");
    }

    /// In the background the queue renders on its own thread: run returns at once with the first item rendering,
    /// the list follows it frame by frame, and cancel stops the item being rendered and leaves the rest waiting.
    #[test]
    fn the_queue_renders_in_the_background_with_progress_and_cancel() {
        let mut s = Session::new();
        let tmp = std::env::temp_dir().join(format!("sx-queue-bg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        s.preset_dir = Some(tmp.join("presets"));
        s.execute("file.new", &json!({"width": 160, "height": 90})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 40, "height": 40})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0.5, "value": 100})).unwrap();
        s.execute("anim.settings", &json!({"duration": 0.5, "fps": 30})).unwrap();
        s.execute("anim.queue.savePreset", &json!({"name": "tiny", "format": "png", "width": 64})).unwrap();
        for n in ["a", "b"] {
            s.execute("anim.queue.add", &json!({"preset": "tiny", "path": tmp.join(n).to_string_lossy()})).unwrap();
        }
        assert!(s.execute("anim.queue.run", &json!({"later": true})).is_err(), "unknown parameters are refused");
        let r = s.execute("anim.queue.run", &json!({"background": true})).unwrap();
        assert_eq!(r["running"], true, "{r}");
        assert!(s.execute("anim.queue.run", &json!({"background": true})).is_err(), "one run at a time");
        assert!(s.execute("anim.queue.remove", &json!({"all": true})).is_err(), "not while rendering");
        let l = settle(&mut s);
        let st: Vec<&str> = l["items"].as_array().unwrap().iter().map(|i| i["status"].as_str().unwrap()).collect();
        assert_eq!(st, ["done", "done"], "{l}");
        assert!(tmp.join("a").join("f-00016.png").exists() && tmp.join("b").join("f-00016.png").exists());
        // a long render, cancelled once it has begun
        s.execute("anim.queue.remove", &json!({"all": true})).unwrap();
        s.execute("anim.settings", &json!({"duration": 300, "fps": 60})).unwrap();
        // the box holds still after 0.5 s: frames after that are repeats, handed on without drawing
        for n in ["long", "next"] {
            s.execute("anim.queue.add", &json!({"preset": "tiny", "path": tmp.join(n).to_string_lossy()})).unwrap();
        }
        s.execute("anim.queue.run", &json!({"background": true})).unwrap();
        let t0 = std::time::Instant::now();
        let first = loop {
            let l = s.execute("anim.queue.list", &json!({})).unwrap();
            let it = l["items"][0].clone();
            if it["frame"].as_u64().unwrap_or(0) > 0 || t0.elapsed().as_secs() > 30 {
                break it;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!((first["status"].as_str(), first["frames"].as_u64()), (Some("rendering"), Some(18001)), "{first}");
        let c = s.execute("anim.queue.cancel", &json!({})).unwrap();
        assert_eq!(c["cancelled"], first["id"], "{c}");
        let l = settle(&mut s);
        let st: Vec<&str> = l["items"].as_array().unwrap().iter().map(|i| i["status"].as_str().unwrap()).collect();
        assert_eq!(st, ["cancelled", "waiting"], "{l}");
        assert!(!tmp.join("long").join("f-18001.png").exists(), "stopped short");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
