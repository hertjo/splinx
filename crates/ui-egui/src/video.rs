//! Render Video: the page with its 3D solids and scenes moving, every frame ray traced to the end, as an MP4 and in
//! the Script panel's Timeline (play, scrub, loop at full quality).
//!
//! `threeD.renderVideo {seconds?, fps?, motion?, degrees?, resolution?, ppi?, samples?, gpu?, motionBlur?, blurSamples?, path?}`
//! (motion blur of the keyframes as `anim.export` gives it) animates the
//! selection's 3D objects (all of the page's when none is selected): `motion` "turn" spins each about its own
//! vertical axis (`spin`, so the camera's tilt stays put) by `degrees`, "drift" lets their smoke drift (`smokeTime`
//! runs on with the video's time), "both" does both (default: drift when one has smoke, else turn). Each frame is the
//! whole first artboard rendered as an export renders it, on a thread of its own (the app stays usable; the status
//! bar counts the frames and the time left; `threeD.cancelVideo` stops it), on the GPU where there is one (`gpu`,
//! default on: many times faster than the CPU). `resolution` "720p", "1080p", "1440p" or "4k" sets the frame's width
//! in pixels (else `ppi`, else 1080p). When the frames are done, they go into a new document as the frames of its
//! Timeline and, where `ffmpeg` is installed, into an H.264 MP4 (by default on the Desktop). A video of more than
//! [`TIMELINE_FRAMES`] frames goes straight into the file instead, each frame piped to `ffmpeg` as it is drawn.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use serde_json::{Value, json};
use splinx_doc::{Document, NodeId};

use crate::SplinxApp;

/// At most this many frames go into the new document's Timeline; a longer video goes straight to the file, frame by
/// frame (the frames aren't kept).
const TIMELINE_FRAMES: usize = 1000;
/// At most this many frames in one video (two hours at 30 fps).
const MAX_FRAMES: usize = 216_000;
/// The Timeline's frames are at most this wide (the MP4 keeps the full resolution).
const TIMELINE_WIDTH: u32 = 2560;

/// A render on its way: messages from its thread.
#[derive(Default)]
pub struct Render {
    rx: Option<Receiver<Msg>>,
    /// What it was asked for, to finish with.
    job: Option<Job>,
    /// Set to stop the render after the frame it is on.
    cancel: Arc<AtomicBool>,
}

impl Render {
    /// Is a video rendering?
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
}

struct Job {
    name: String,
    fps: f64,
    seconds: f64,
    looping: bool,
    path: PathBuf,
    /// The page: its rectangle (x, y, w, h) in document points.
    page: [f64; 4],
    /// Where the frames are kept until they are in the Timeline and the file.
    dir: PathBuf,
    /// mp4, gif or webp.
    format: String,
    /// The narration's mix to put under an MP4 of keyframes (a temporary WAV, deleted when muxed).
    sound: Option<PathBuf>,
    /// Too long for the Timeline: the frames went straight to the file as they were drawn.
    streamed: bool,
}

enum Msg {
    /// Frame k (1-based) of n is done, s seconds after the first began.
    Frame(usize, usize, f64),
    /// All of them, as `f-00001.png` … in the job's folder.
    Done(usize),
    Failed(String),
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(default)
}

/// The 3D objects to animate: the selection's, else every one in the document (detail views follow theirs).
fn targets(app: &SplinxApp) -> Vec<NodeId> {
    let turns = |n: &splinx_doc::Node| splinx_effects::has_three_d(n) && !splinx_effects::is_detail(n);
    let Some(doc) = app.session.active() else { return vec![] };
    let chosen: Vec<NodeId> = doc.selection.objects.iter().copied().filter(|id| doc.doc.node(*id).is_some_and(turns)).collect();
    if !chosen.is_empty() {
        return chosen;
    }
    let mut all = vec![];
    doc.doc.walk(|n| {
        if turns(n) {
            all.push(n.id);
        }
    });
    all
}

/// Whether a 3D effect's fog has smoke.
fn smoky(params: &Value) -> bool {
    params.pointer("/fog/smoke").and_then(Value::as_str).is_some_and(|s| s != "none")
}

/// The 3D effects' parameters at time `t` (0–1) of a `seconds`-long video: spun `degrees · t` further (`turn`), their
/// smoke `seconds · t` further on (`drift`), ray traced, with `samples` when given. About the page's normal when a
/// solid stands on the page (its shadow falls on it), else about its vertical axis.
fn at_time(base: &Value, t: f64, (turn, drift): (bool, bool), degrees: f64, seconds: f64, samples: Option<u64>) -> Value {
    let mut p = base.clone();
    if let Some(o) = p.as_object_mut() {
        if turn {
            let spin = o.get("spin").and_then(Value::as_f64).unwrap_or(0.0);
            o.insert("spin".into(), json!(spin + degrees * t));
            if o.get("shadow").and_then(Value::as_bool) == Some(true) && !o.contains_key("spinAxis") {
                o.insert("spinAxis".into(), json!("page"));
            }
        }
        if drift && let Some(f) = o.get_mut("fog").and_then(Value::as_object_mut) {
            let at = f.get("smokeTime").and_then(Value::as_f64).unwrap_or(0.0);
            f.insert("smokeTime".into(), json!(at + seconds * t));
        }
        o.insert("render".into(), json!("raytraced"));
        if let Some(s) = samples {
            o.insert("samples".into(), json!(s));
        }
    }
    p
}

/// The frame's width in pixels a `resolution` asks for.
fn width_of(resolution: &str) -> Option<f64> {
    Some(match resolution.to_ascii_lowercase().as_str() {
        "720p" => 1280.0,
        "1080p" => 1920.0,
        "1440p" => 2560.0,
        "4k" | "2160p" => 3840.0,
        _ => return None,
    })
}

/// Handle the Render Video commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    match id {
        "threeD.renderVideo" => Some(start(app, p)),
        "threeD.cancelVideo" => {
            if !app.video.busy() {
                return Some(Err("no video is rendering".into()));
            }
            app.video.cancel.store(true, Ordering::Relaxed);
            app.status("Stopping the video after this frame…");
            Some(Ok(Value::Null))
        }
        _ => None,
    }
}

fn start(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if app.video.busy() {
        return Err("a video is rendering already".into());
    }
    let ids = targets(app);
    let state = app.session.active().ok_or("no document")?;
    // keyframes ([`splinx_doc::animation`]): every frame is the document at its time
    let keys: Option<splinx_doc::animation::Animation> = state.doc.animation.as_deref().filter(|a| a.moves()).cloned();
    let keyed = keys.is_some();
    if ids.is_empty() && keys.is_none() {
        return Err("there is nothing that moves: add keyframes (Window › Timeline) or a 3D solid or scene".into());
    }
    let mut doc: Document = (*state.doc).clone();
    let bases: Vec<(NodeId, usize, Value)> = ids
        .iter()
        .filter_map(|id| {
            let n = doc.node(*id)?;
            let k = n.appearance.effects.iter().rposition(|e| e.visible && splinx_effects::is_three_d(&e.id))?;
            Some((*id, k, n.appearance.effects[k].params.clone()))
        })
        .collect();
    let seconds = num(p, "seconds", keys.as_ref().map_or(6.0, |a| a.duration)).clamp(0.1, MAX_FRAMES as f64 / 30.0);
    let fps = num(p, "fps", keys.as_ref().map_or(24.0, |a| a.fps)).clamp(1.0, 120.0);
    let degrees = num(p, "degrees", 360.0);
    let motion = p.get("motion").and_then(Value::as_str).map(str::to_ascii_lowercase);
    let has_smoke = bases.iter().any(|(_, _, b)| smoky(b));
    let (turn, drift) = match motion.as_deref() {
        Some("turn") => (true, false),
        Some("drift") => (false, true),
        Some("both") => (true, true),
        Some("keys" | "none") => (false, false),
        Some(m) => return Err(format!("motion `{m}`: keys, turn, drift or both")),
        // keyframes alone when there are some; else the 3D objects turn, or their smoke drifts
        None if keys.is_some() => (false, false),
        None => (!has_smoke, has_smoke),
    };
    let format = match p.get("format").and_then(Value::as_str).map(str::to_ascii_lowercase) {
        Some(f) if ["mp4", "gif", "webp"].contains(&f.as_str()) => f,
        Some(f) => return Err(format!("format `{f}`: mp4, gif or webp")),
        None => p
            .get("path")
            .and_then(Value::as_str)
            .and_then(|path| std::path::Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase))
            .filter(|e| ["gif", "webp"].contains(&e.as_str()))
            .unwrap_or_else(|| "mp4".into()),
    };
    let n = ((seconds * fps).round() as usize).clamp(1, MAX_FRAMES);
    let samples = p.get("samples").and_then(Value::as_u64).map(|s| s.clamp(1, 4096));
    let gpu = p.get("gpu").and_then(Value::as_bool).unwrap_or(true);
    // motion blur of the keyframes, as anim.export: the open shutter as a share of the frame time (0: none)
    let shutter = num(p, "motionBlur", 0.0);
    if !(0.0..=1.0).contains(&shutter) {
        return Err("motionBlur: the open shutter as a share of the time between frames, 0–1 (0.5: a 180° shutter)".into());
    }
    let max_samples = p.get("blurSamples").and_then(Value::as_u64).unwrap_or(16).clamp(2, 64) as usize;
    // a turn that comes back round loops; drifting smoke doesn't; keyframes loop as the Timeline does
    let looping = match &keys {
        Some(a) => a.looping && !turn && !drift,
        None => turn && !drift && (degrees % 360.0).abs() < 1e-9,
    };
    let page_rect = doc.artboards.first().map(|a| a.rect).ok_or("the document has no artboard")?;
    let page = [page_rect.x0, page_rect.y0, page_rect.width(), page_rect.height()];
    let scale = match p.get("resolution").and_then(Value::as_str) {
        Some(r) => width_of(r).ok_or_else(|| format!("resolution `{r}`: 720p, 1080p, 1440p or 4k"))? / page[2].max(1.0),
        None if p.get("ppi").is_some() => num(p, "ppi", 144.0).clamp(36.0, 1200.0) / 72.0,
        None => 1920.0 / page[2].max(1.0),
    };
    let white = doc.setup.background == splinx_doc::Background::White;
    let name = if keys.is_some() {
        format!("{} animation", state.doc.title.clone())
    } else if ids.len() == 1 {
        format!("{} video", doc.node(ids[0]).and_then(|n| n.name.clone()).unwrap_or_else(|| "3D".into()))
    } else {
        format!("{} video", state.doc.title.clone())
    };
    let path = p.get("path").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let desktop = home.join("Desktop");
        let dir = if desktop.is_dir() { desktop } else { home };
        dir.join(format!("{}.{format}", name.replace(' ', "-")))
    });
    // (a folder of its own: two renders in one process never share one)
    static RENDERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("splinx-video-{}-{}", std::process::id(), RENDERS.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // keyframes with narration, effects or music on the Timeline: the MP4 carries that mix, as heard
    let sound = (format == "mp4" && keyed && crate::timeline_sound::audible(app))
        .then(|| std::env::temp_dir().join(format!("splinx-video-sound-{}.wav", crate::now_ms() as u64)))
        .filter(|f| crate::narration::render::write_mixdown_now(app, &f.to_string_lossy()).is_ok());
    // longer than the Timeline takes: the frames are piped to ffmpeg as they are drawn
    let streamed = n > TIMELINE_FRAMES;
    let mut encoder = if streamed {
        let args = Encode { format: format.clone(), looping, sound: sound.clone() };
        Some(
            args.command("pipe", fps, &path)
                .stdin(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| format!("install ffmpeg to write a video this long: {e}"))?,
        )
    } else {
        None
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = channel();
    let (frames_dir, stop) = (dir.clone(), cancel.clone());
    let video = path.clone();
    std::thread::spawn(move || {
        let mut renderer = splinx_render::Renderer::new();
        let opts = splinx_render::RenderOptions {
            background: white.then_some([255, 255, 255, 255]),
            skip_templates: true,
            gpu,
            hidden: splinx_engine::cmd::anim_render::guides(&doc),
            ..Default::default()
        };
        let t0 = Instant::now();
        let mut poses = splinx_doc::posecache::PoseCache::through_camera();
        let mut last_png: Option<Vec<u8>> = None;
        for k in 0..n {
            if stop.load(Ordering::Relaxed) {
                if let Some(mut c) = encoder.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                    // no half a video
                    let _ = std::fs::remove_file(&video);
                }
                let _ = tx.send(Msg::Failed("stopped".into()));
                return;
            }
            // a loop ends where it began: its frames stop one short of the full turn
            let t = if looping { k as f64 / n as f64 } else { k as f64 / (n - 1).max(1) as f64 };
            for (id, fx, base) in &bases {
                if let Some(e) = doc.node_mut(*id).and_then(|nd| nd.appearance.effects.get_mut(*fx)) {
                    e.params = at_time(base, t, (turn, drift), degrees, seconds, samples);
                }
            }
            if !bases.is_empty() {
                splinx_doc::three_link::refresh(&mut doc);
            }
            // keyframes posed sharing what held still: a frame in which nothing changed (and no 3D motion) is the
            // last picture again, written without drawing it
            let moments = match &keys {
                Some(a) => splinx_engine::cmd::anim_render::blur_moments(&doc, a, t * seconds, shutter, 1.0 / fps, scale, max_samples),
                None => 1,
            };
            let picture = match &keys {
                // motion blur: the moments over the open shutter averaged, as anim.export does
                Some(a) if moments > 1 => {
                    let times = splinx_engine::cmd::anim_render::shutter_times(t * seconds, shutter, 1.0 / fps, moments);
                    Some(splinx_engine::cmd::anim_render::render_moments(&mut renderer, &mut poses, a, &doc, &times, (page_rect, scale, &opts)))
                }
                _ => None,
            };
            let (shown, again) = match &keys {
                Some(_) if picture.is_some() => (std::borrow::Cow::Borrowed(&doc), false),
                Some(a) => {
                    let p = poses.pose(a, &doc, t * seconds);
                    (std::borrow::Cow::Owned(p.doc), p.unchanged && bases.is_empty())
                }
                None => (std::borrow::Cow::Borrowed(&doc), false),
            };
            let png = match (&last_png, again, picture) {
                (Some(prev), true, _) => prev.clone(),
                (_, _, Some(img)) => match img.to_png() {
                    Ok(b) => b,
                    Err(e) => {
                        if let Some(mut c) = encoder.take() {
                            let _ = c.kill();
                            let _ = c.wait();
                            // no half a video
                            let _ = std::fs::remove_file(&video);
                        }
                        let _ = tx.send(Msg::Failed(e));
                        return;
                    }
                },
                _ => match renderer.render_region_with(&shown, page_rect, scale, &opts).to_png() {
                    Ok(b) => b,
                    Err(e) => {
                        if let Some(mut c) = encoder.take() {
                            let _ = c.kill();
                            let _ = c.wait();
                            // no half a video
                            let _ = std::fs::remove_file(&video);
                        }
                        let _ = tx.send(Msg::Failed(e));
                        return;
                    }
                },
            };
            last_png = Some(png.clone());
            let written = match encoder.as_mut().and_then(|c| c.stdin.as_mut()) {
                Some(pipe) => pipe.write_all(&png).map_err(|e| format!("ffmpeg stopped reading frames: {e}")),
                None => std::fs::write(frames_dir.join(format!("f-{:05}.png", k + 1)), png).map_err(|e| e.to_string()),
            };
            if let Err(e) = written {
                if let Some(mut c) = encoder.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                    // no half a video
                    let _ = std::fs::remove_file(&video);
                }
                let _ = tx.send(Msg::Failed(e));
                return;
            }
            if tx.send(Msg::Frame(k + 1, n, t0.elapsed().as_secs_f64())).is_err() {
                return;
            }
        }
        // the file finished: ffmpeg encodes what it still holds once its input closes
        if let Some(mut c) = encoder.take() {
            drop(c.stdin.take());
            match c.wait() {
                Ok(st) if st.success() => {}
                _ => {
                    let _ = std::fs::remove_file(&video);
                    let _ = tx.send(Msg::Failed("ffmpeg couldn't write the video".into()));
                    return;
                }
            }
        }
        let _ = tx.send(Msg::Done(n));
    });
    app.video = Render {
        rx: Some(rx),
        job: Some(Job { name: name.clone(), fps, seconds, looping, path: path.clone(), page, dir, format: format.clone(), sound, streamed }),
        cancel,
    };
    let w = (page[2] * scale).round();
    let h = (page[3] * scale).round();
    app.status(format!("Rendering {name}: {n} frames at {w} × {h} px…"));
    Ok(
        json!({"frames": n, "fps": fps, "width": w, "height": h, "gpu": gpu, "motionBlur": shutter, "motion": if turn && drift { "both" } else if drift { "drift" } else if turn { "turn" } else { "keys" }, "path": path.to_string_lossy()}),
    )
}

/// "about 3 min" for `s` seconds.
fn about(s: f64) -> String {
    if s < 90.0 {
        format!("about {} s", (s / 5.0).ceil() as u64 * 5)
    } else if s < 5400.0 {
        format!("about {} min", (s / 60.0).round() as u64)
    } else {
        format!("about {:.1} h", s / 3600.0)
    }
}

/// Each frame: take what the render thread sent; when it is done, the Timeline and the MP4.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(rx) = app.video.rx.as_ref() else { return };
    let (mut done, mut progress) = (None, None);
    while let Ok(msg) = rx.try_recv() {
        match msg {
            Msg::Frame(k, n, s) => progress = Some((k, n, s)),
            Msg::Done(n) => done = Some(Ok(n)),
            Msg::Failed(e) => done = Some(Err(e)),
        }
    }
    if let Some((k, n, s)) = progress {
        let left = s / k as f64 * (n - k) as f64;
        app.status(format!("Rendering video: frame {k} of {n}, {} left", about(left)));
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
    let Some(result) = done else { return };
    let job = app.video.job.take();
    app.video.rx = None;
    let Some(job) = job else { return };
    match result.and_then(|n| finish(app, n, &job)) {
        Ok(msg) => app.status(msg),
        Err(e) if e == "stopped" => app.status("Video stopped"),
        Err(e) => app.status(format!("Couldn't render the video: {e}")),
    }
    let _ = std::fs::remove_dir_all(&job.dir);
}

/// The frames into a new document's Timeline, and the MP4.
fn finish(app: &mut SplinxApp, n: usize, job: &Job) -> Result<String, String> {
    if job.streamed {
        if let Some(f) = &job.sound {
            let _ = std::fs::remove_file(f);
        }
        return Ok(format!("{}: {n} frames saved as {} (too many for the Timeline)", job.name, job.path.display()));
    }
    let frame = |k: usize| job.dir.join(format!("f-{k:05}.png"));
    app.run("file.new", json!({"name": job.name, "width": job.page[2], "height": job.page[3]}))?;
    app.run("script.timeline.begin", json!({"name": job.name, "frames": n, "fps": job.fps, "duration": job.seconds, "loop": job.looping}))?;
    for k in 1..=n {
        if k > 1 {
            app.run("script.timeline.clear", json!({}))?;
        }
        // the whole page; at most TIMELINE_WIDTH wide (the MP4 keeps every pixel)
        let png = std::fs::read(frame(k)).map_err(|e| e.to_string())?;
        let png = match image::load_from_memory_with_format(&png, image::ImageFormat::Png) {
            Ok(img) if img.width() > TIMELINE_WIDTH => {
                let h = (f64::from(img.height()) * f64::from(TIMELINE_WIDTH) / f64::from(img.width())).round().max(1.0) as u32;
                let small = img.resize_exact(TIMELINE_WIDTH, h, image::imageops::FilterType::Triangle);
                let mut out = std::io::Cursor::new(Vec::new());
                small.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                out.into_inner()
            }
            _ => png,
        };
        let at = [0.0, 0.0, job.page[2], job.page[3]];
        app.run(
            "file.place",
            json!({"name": format!("frame-{k}.png"), "dataBase64": splinx_format::base64_encode(&png), "rect": at, "stretch": true, "link": false}),
        )?;
        app.run("script.timeline.frame", json!({"frame": k}))?;
    }
    app.run("script.timeline.end", json!({}))?;
    app.run("select.none", json!({})).ok();
    app.run("window.panel", json!({"panel": "script"})).ok();
    let made = Encode { format: job.format.clone(), looping: job.looping, sound: job.sound.clone() }
        .command(&job.dir.join("f-%05d.png").to_string_lossy(), job.fps, &job.path)
        .status();
    if let Some(f) = &job.sound {
        let _ = std::fs::remove_file(f);
    }
    let kind = job.format.to_uppercase();
    Ok(match made {
        Ok(s) if s.success() => format!("{}: {n} frames in the Timeline, saved as {}", job.name, job.path.display()),
        Ok(_) => format!("{}: {n} frames in the Timeline (ffmpeg couldn't write the {kind})", job.name),
        Err(_) => format!("{}: {n} frames in the Timeline (install ffmpeg to save it as {kind})", job.name),
    })
}

/// How the frames become the file: its format, whether it loops, the sound under an MP4.
struct Encode {
    format: String,
    looping: bool,
    sound: Option<PathBuf>,
}

impl Encode {
    /// ffmpeg reading PNG frames from `input` (a numbered file pattern, or "pipe": one after another on its input) at
    /// `fps` and writing `path`: over white where a frame is see-through, an H.264 MP4 (its size made even), a GIF
    /// with a palette of its own, or an animated WebP; looping where the animation loops; the sound under an MP4,
    /// padded with silence or cut to the video's length.
    fn command(&self, input: &str, fps: f64, path: &std::path::Path) -> std::process::Command {
        let white = "[0:v]split[a][b];[b]drawbox=c=white:t=fill[w];[w][a]overlay=format=auto";
        let (filter, codec): (String, Vec<&str>) = match self.format.as_str() {
            "gif" => (
                format!("{white},split[p][q];[p]palettegen=stats_mode=diff[pal];[q][pal]paletteuse=dither=sierra2_4a"),
                vec!["-loop", if self.looping { "0" } else { "-1" }],
            ),
            "webp" => (white.to_string(), vec!["-c:v", "libwebp", "-quality", "90", "-loop", if self.looping { "0" } else { "1" }]),
            _ => (
                format!("{white},scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p"),
                vec!["-c:v", "libx264", "-crf", "16", "-preset", "slow", "-movflags", "+faststart"],
            ),
        };
        let (filter, sound): (String, Vec<String>) = match &self.sound {
            Some(f) if self.format == "mp4" => (
                format!("{filter}[v]"),
                ["-i", &f.to_string_lossy(), "-map", "[v]", "-map", "1:a", "-af", "apad", "-shortest", "-c:a", "aac", "-b:a", "192k"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            ),
            _ => (filter, vec![]),
        };
        let (inputs, outputs) = sound.split_at(sound.len().min(2));
        let mut c = std::process::Command::new("ffmpeg");
        c.args(["-y", "-loglevel", "error"]);
        if input == "pipe" {
            c.args(["-f", "image2pipe", "-c:v", "png"]);
        }
        c.arg("-framerate").arg(format!("{fps}")).arg("-i").arg(if input == "pipe" { "-" } else { input });
        c.args(inputs).arg("-filter_complex").arg(&filter).args(outputs).args(&codec).arg(path);
        c
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    /// A video longer than the Timeline takes goes straight to the file, frame by frame: no new document, no frames
    /// kept, every frame in the file.
    #[test]
    fn a_long_video_streams_to_the_file() {
        if !which_ffmpeg() {
            return;
        }
        let mut app = SplinxApp::new(Session::new(), Default::default());
        for (id, p) in [
            ("file.new", json!({"width": 40, "height": 30})),
            ("shape.rectangle", json!({"x": 5, "y": 5, "width": 10, "height": 10})),
            ("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})),
            ("anim.setKey", json!({"prop": "x", "t": 42, "value": 20})),
            ("anim.settings", json!({"duration": 42, "fps": 24})),
        ] {
            app.session.execute(id, &p).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        let uid = app.session.active().unwrap().uid;
        let out = std::env::temp_dir().join(format!("splinx-video-long-{}.mp4", std::process::id()));
        let r = app.run("threeD.renderVideo", json!({"ppi": 72, "path": out})).unwrap();
        let n = r["frames"].as_u64().unwrap() as usize;
        assert!(n > super::TIMELINE_FRAMES, "{r}");
        let ctx = egui::Context::default();
        let t0 = std::time::Instant::now();
        while app.video.rx.is_some() && t0.elapsed().as_secs() < 300 {
            super::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(app.video.rx.is_none(), "the render finished");
        assert!(app.ui.status.contains("too many for the Timeline"), "{}", app.ui.status);
        assert!(std::fs::metadata(&out).is_ok_and(|m| m.len() > 1000), "the video at {}", out.display());
        assert_eq!(app.session.active().unwrap().uid, uid, "no new document for the frames");
        let count = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0"])
            .arg(&out)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        if let Ok(c) = count.as_deref()
            && !c.is_empty()
        {
            assert_eq!(c.parse::<usize>().ok(), Some(n), "every frame in the file");
        }
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn render_video_fills_the_timeline_with_the_traced_frames_and_writes_an_mp4() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        for (id, p) in [
            ("file.new", json!({"width": 200, "height": 150})),
            ("shape.rectangle", json!({"x": 70, "y": 50, "width": 60, "height": 40})),
            ("effect.apply", json!({"effect": "threeD.extrude"})),
        ] {
            app.session.execute(id, &p).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        let out = std::env::temp_dir().join(format!("splinx-video-test-{}.mp4", std::process::id()));
        let r = app.run("threeD.renderVideo", json!({"seconds": 0.5, "fps": 4, "samples": 2, "ppi": 36, "path": out})).unwrap();
        assert_eq!(r["frames"], 2);
        // the render runs on its own thread: poll as the app's frames would until it is done
        let ctx = egui::Context::default();
        let t0 = std::time::Instant::now();
        while app.video.rx.is_some() && t0.elapsed().as_secs() < 120 {
            super::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(app.video.rx.is_none(), "the render finished");
        // a new document whose Timeline holds both frames
        let tl = crate::script_timeline::status(&app);
        assert_eq!(tl["recorded"], 2, "{tl}");
        if which_ffmpeg() {
            assert!(std::fs::metadata(&out).is_ok_and(|m| m.len() > 500), "the MP4 at {}", out.display());
            // its first frame: the whole page (200 × 150 pt at 36 ppi: 100 × 74 px, even), white where nothing is
            let still = out.with_extension("png");
            let ok = std::process::Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-i"])
                .arg(&out)
                .args(["-frames:v", "1"])
                .arg(&still)
                .status()
                .is_ok_and(|s| s.success());
            assert!(ok);
            let img = image::open(&still).unwrap().to_rgba8();
            assert_eq!(img.dimensions(), (100, 74));
            let corner = img.get_pixel(2, 2);
            assert!(corner[0] > 240 && corner[1] > 240 && corner[2] > 240, "a white page, not black: {corner:?}");
            let _ = std::fs::remove_file(&out);
            let _ = std::fs::remove_file(&still);
        }
    }

    #[test]
    fn a_page_with_smoke_drifts_by_default_and_every_3d_object_moves() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        for x in [20, 120] {
            app.session.execute("shape.rectangle", &json!({"x": x, "y": 30, "width": 50, "height": 40})).unwrap();
            app.session.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"fog": {"density": 60, "smoke": "plume"}}})).unwrap();
        }
        app.session.execute("select.none", &json!({})).unwrap();
        assert_eq!(super::targets(&app).len(), 2, "with nothing selected, every 3D object on the page");
        let out = std::env::temp_dir().join(format!("splinx-video-drift-{}.mp4", std::process::id()));
        let r = app.run("threeD.renderVideo", json!({"seconds": 0.25, "fps": 8, "samples": 1, "ppi": 36, "gpu": false, "path": out})).unwrap();
        assert_eq!(r["motion"], "drift");
        assert_eq!(r["frames"], 2);
        assert!(app.run("threeD.renderVideo", json!({})).is_err(), "one video at a time");
        let ctx = egui::Context::default();
        let t0 = std::time::Instant::now();
        while app.video.rx.is_some() && t0.elapsed().as_secs() < 120 {
            super::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(crate::script_timeline::status(&app)["recorded"], 2);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn keyframes_render_with_motion_blur_as_the_export_does() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        app.session.execute("shape.rectangle", &json!({"x": 10, "y": 30, "width": 40, "height": 40})).unwrap();
        app.session.execute("anim.setKey", &json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.session.execute("anim.setKey", &json!({"prop": "x", "t": 0.5, "value": 140})).unwrap();
        app.session.execute("anim.settings", &json!({"duration": 0.5})).unwrap();
        assert!(app.run("threeD.renderVideo", json!({"motionBlur": 2})).is_err(), "the shutter is 0–1");
        // half way, the square travels about 9 pt over a half-open shutter at 8 frames a second: several moments
        let doc = app.session.active().unwrap().doc.clone();
        let anim = doc.animation.as_deref().cloned().unwrap_or_default();
        let n = splinx_engine::cmd::anim_render::blur_moments(&doc, &anim, 0.25, 0.5, 1.0 / 8.0, 1.0, 16);
        assert!(n > 2, "{n} moments");
        let out = std::env::temp_dir().join(format!("splinx-keys-blur-{}.gif", std::process::id()));
        let r = app.run("threeD.renderVideo", json!({"fps": 8, "ppi": 72, "gpu": false, "motionBlur": 0.5, "path": out})).unwrap();
        assert_eq!(r["motionBlur"], 0.5);
        let ctx = egui::Context::default();
        let t0 = std::time::Instant::now();
        while app.video.rx.is_some() && t0.elapsed().as_secs() < 120 {
            super::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(crate::script_timeline::status(&app)["recorded"], 4);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn keyframes_render_into_a_gif_without_any_3d() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.session.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        app.session.execute("shape.rectangle", &json!({"x": 10, "y": 30, "width": 40, "height": 40})).unwrap();
        app.session.execute("anim.setKey", &json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.session.execute("anim.setKey", &json!({"prop": "x", "t": 0.5, "value": 140})).unwrap();
        app.session.execute("anim.settings", &json!({"duration": 0.5})).unwrap();
        let out = std::env::temp_dir().join(format!("splinx-keys-{}.gif", std::process::id()));
        let r = app.run("threeD.renderVideo", json!({"fps": 8, "ppi": 36, "gpu": false, "path": out})).unwrap();
        assert_eq!((r["motion"].as_str(), r["frames"].as_u64()), (Some("keys"), Some(4)), "{r}");
        let ctx = egui::Context::default();
        let t0 = std::time::Instant::now();
        while app.video.rx.is_some() && t0.elapsed().as_secs() < 120 {
            super::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(crate::script_timeline::status(&app)["recorded"], 4);
        if which_ffmpeg() {
            let bytes = std::fs::read(&out).unwrap();
            assert!(bytes.starts_with(b"GIF89a"), "a GIF");
        }
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn smoke_drifts_on_with_the_video_and_a_turn_spins() {
        let base = json!({"spin": 10, "fog": {"smoke": "wisps", "smokeTime": 2}});
        let p = super::at_time(&base, 0.5, (true, true), 360.0, 6.0, Some(32));
        assert_eq!(p["spin"], 190.0);
        assert_eq!(p["fog"]["smokeTime"], 5.0);
        assert_eq!(p["samples"], 32);
        assert_eq!(p["render"], "raytraced");
        let still = super::at_time(&base, 0.5, (false, false), 360.0, 6.0, None);
        assert_eq!((still["spin"].as_f64(), still["fog"]["smokeTime"].as_f64()), (Some(10.0), Some(2.0)));
    }

    fn which_ffmpeg() -> bool {
        std::process::Command::new("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success())
    }
}
