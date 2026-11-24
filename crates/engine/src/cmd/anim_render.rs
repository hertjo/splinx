//! Rendering a document's animation natively: `anim.renderFrames` writes its frames to a folder and `anim.export`
//! encodes them as a video through ffmpeg, both without a script and without a window.
//!
//! Each frame is [`Animation::frame`] (the rest pose with every track applied: keys, then expressions) rendered by
//! [`splinx_render::Renderer`]. Frames are independent, so they render on several threads, each with a renderer and
//! caches of its own and rasterising on its own thread; finished frames are handed on in order. With one thread the
//! renderer instead splits each frame across the cores, unless the threads were capped (`threads`, RAYON_NUM_THREADS).
//! A renderer keeps cached results only for nodes still alive, so memory stays flat however long the animation. A
//! video gets the raw pixels through a pipe, so no frame is ever encoded as an image on the way.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::sync_channel;
use std::time::Instant;

use serde_json::{Value, json};
use splinx_doc::Document;
use splinx_doc::animation::Animation;
use splinx_doc::posecache::PoseCache;
use splinx_geom::Rect;
use splinx_render::{RenderOptions, Rendered, Renderer};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "anim.renderFrames",
            "Render Animation Frames",
            [],
            None,
            "{dir: folder, format?: \"png\"|\"ppm\" (png; ppm writes raw pixels, fastest), from?: s (the work area's start, else 0), to?: s (the work area's end, else the animation's end), fps?: (the animation's), scale?: px per pt (1), width?, height?: px (an exact frame size: the artboard fitted inside, the rest white or transparent; replaces scale), artboard?: index (0), transparent?: false (png only), threads?: the most threads it renders on (RAYON_NUM_THREADS when not given, else about half the cores; 1–16; given, each renders on one core), motionBlur?: open shutter as a share of the time between frames (0; 0.5 is a 180° shutter), blurSamples?: the most moments a frame averages (16, 2–64; each frame takes one per pixel its fastest point travels)} render the document's keyframe animation (keys and expressions), one file per frame f-00001.png …, on several threads; a frame in which nothing changed is a copy of the one before, not drawn again → {frames, drawn, dir, width, height, seconds, fps: frames written per second; with motion blur renders and blurSamples: the moments of each frame}",
            has_doc,
            render_frames
        ),
        cmd!(
            query "anim.export",
            "Export Animation",
            [],
            None,
            "{path: file .mp4|.webm|.gif|.mov (or .json: Lottie, as anim.exportLottie), from?: s (the work area's start, else 0), to?: s (the work area's end, else the animation's end), fps?: (the animation's), scale?: px per pt (2), width?, height?: px (an exact frame size: the artboard fitted inside, the rest white or transparent; replaces scale), artboard?: index (0), crf?: quality, lower is better (mp4 18, webm 30), transparent?: false (webm and mov only), motionBlur?: 0–1, blurSamples?: (16), threads?: the most threads it renders on, the encoder kept to as many (RAYON_NUM_THREADS when not given, else about half the cores; 1–16), audio?: true (the document's sound mixed as anim.soundtrack writes it: recorded narration, effects, music; in the app, its whole narration mix, voices included) | false | a sound file's path (aligned with the animation's 0 s)} render the keyframe animation and encode it with ffmpeg (which must be installed), frames piped straight to the encoder, a frame in which nothing changed sent again without being drawn; the sound is cut or padded with silence to the video's length (GIFs have none) → {path, frames, drawn, width, height, seconds, fps: frames written per second, audio: {source: document|file, seconds} or null}",
            has_doc,
            export
        ),
    ]
}

/// The times of the frames from `from` to `to` at `fps`: a looping animation stops one frame short of its end (that
/// frame is the first again), any other includes it.
pub fn frame_times(a: &Animation, from: f64, to: f64, fps: f64) -> Vec<f64> {
    let span = (to - from).max(0.0);
    let steps = (span * fps + 1e-6).floor() as usize;
    let n = if a.looping && (to - a.duration).abs() < 1e-9 { steps.max(1) } else { steps + 1 };
    (0..n).map(|k| from + k as f64 / fps).collect()
}

/// What to render: the frames' times, the region and scale, and how.
struct Job {
    times: Vec<f64>,
    rect: Rect,
    scale: f64,
    white: bool,
    threads: usize,
    /// The threads were capped (`threads` or RAYON_NUM_THREADS): one thread renders on one core, and the encoder
    /// keeps to the cap too.
    capped: bool,
    /// Motion blur: the open shutter as a share of the time between frames (0: none), and the most moments one
    /// frame may average.
    shutter: f64,
    max_samples: usize,
    /// The time between frames.
    dt: f64,
    /// An exact output size in pixels: the artboard is fitted inside it and the rest filled with the background
    /// (white, or transparent).
    pad: Option<(u32, u32)>,
    /// Progress and a cancel switch for whoever runs this render on another thread ([`Session::render_watch`]).
    watch: Option<std::sync::Arc<RenderWatch>>,
}

/// A render watched from another thread: the frames handed on so far of how many, and a switch that stops it
/// (the render then fails with "cancelled").
#[derive(Debug, Default)]
pub struct RenderWatch {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub cancel: AtomicBool,
}

impl RenderWatch {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// The error a cancelled render fails with.
pub const CANCELLED: &str = "cancelled";

/// The threads a render may use: `threads`, else RAYON_NUM_THREADS (the usual cap on a process's worker threads),
/// else about half the cores; 1–16. → (threads, whether they were capped).
fn threads_of(p: &Value) -> (usize, bool) {
    let asked = p
        .get("threads")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .or_else(|| std::env::var("RAYON_NUM_THREADS").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| *n > 0));
    let auto = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    (asked.unwrap_or(auto).clamp(1, 16), asked.is_some())
}

fn job(s: &Session, c: &str, p: &Value, scale_default: f64) -> Result<(std::sync::Arc<Document>, Job, f64)> {
    // equation steps need their sources typeset before any frame shows them
    s.sync_steps();
    let st = s.doc()?;
    let doc = st.doc.clone();
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    let num = |k: &str| p.get(k).and_then(Value::as_f64);
    let fps = num("fps").unwrap_or(a.fps);
    if !(1.0..=120.0).contains(&fps) {
        return Err(bad(c, "fps: 1–120"));
    }
    let (from, to) = (num("from").unwrap_or(a.range().0), num("to").unwrap_or(a.range().1));
    if !(from.is_finite() && to.is_finite() && from >= 0.0 && to >= from) {
        return Err(bad(c, "from and to are times in seconds, from ≤ to"));
    }
    let idx = p.get("artboard").and_then(Value::as_u64).unwrap_or(0) as usize;
    let rect = doc.artboards.get(idx).map(|ab| ab.rect).ok_or_else(|| bad(c, format!("no artboard {idx}")))?;
    // an exact size: the artboard fitted inside it (its aspect kept), centred
    let px = |k: &str| {
        p.get(k).map(|v| v.as_u64().filter(|x| (2..=16384).contains(x)).map(|x| x as u32).ok_or_else(|| bad(c, format!("{k}: 2–16384 px"))))
    };
    let pad = match (px("width").transpose()?, px("height").transpose()?) {
        (Some(w), Some(h)) => Some((w, h)),
        (None, None) => None,
        _ => return Err(bad(c, "width and height go together (the exact output size)")),
    };
    let scale = match pad {
        Some((w, h)) => (f64::from(w) / rect.width().max(1e-9)).min(f64::from(h) / rect.height().max(1e-9)),
        None => num("scale").unwrap_or(scale_default),
    };
    splinx_render::raster_size(rect, scale).map_err(|e| bad(c, e))?;
    let times = frame_times(&a, from, to, fps);
    if times.len() > 36_000 {
        return Err(bad(c, format!("{} frames: at most 36000 (20 minutes at 30 fps) in one go", times.len())));
    }
    let white = p.get("transparent").and_then(Value::as_bool) != Some(true);
    let shutter = num("motionBlur").unwrap_or(0.0);
    if !(0.0..=1.0).contains(&shutter) {
        return Err(bad(c, "motionBlur: the open shutter as a share of the time between frames, 0–1 (0.5: a 180° shutter)"));
    }
    let max_samples = p.get("blurSamples").and_then(Value::as_u64).unwrap_or(16).clamp(2, 64) as usize;
    let watch = s.render_watch.clone();
    if let Some(w) = &watch {
        w.done.store(0, Ordering::Relaxed);
        w.total.store(times.len(), Ordering::Relaxed);
    }
    let (threads, capped) = threads_of(p);
    Ok((doc, Job { times, rect, scale, white, threads, capped, shutter, max_samples, dt: 1.0 / fps, pad, watch }, fps))
}

/// The guide paths of `doc` (null objects among them): drawn on the canvas, never in a rendered frame.
pub fn guides(doc: &Document) -> Vec<splinx_doc::NodeId> {
    let mut out = vec![];
    doc.walk(|n| {
        if matches!(n.kind, splinx_doc::NodeKind::Path { guide: true, .. }) {
            out.push(n.id);
        }
    });
    out
}

/// How many moments frame time `t` averages with motion blur: one when nothing moves over its open shutter, else
/// one per pixel the fastest point travels (the corners of every animated object's box, as it moves with its own
/// and its parents' animation), at least 2 and at most `job.max_samples`.
fn blur_samples(doc: &Document, anim: &Animation, job: &Job, t: f64) -> usize {
    blur_moments(doc, anim, t, job.shutter, job.dt, job.scale, job.max_samples)
}

/// How many moments frame time `t` averages with an open shutter of `shutter` (a share of the frame time `dt`),
/// at `scale` px per pt and at most `max_samples` (see `blur_samples`); also the in-app Render Video's.
pub fn blur_moments(doc: &Document, anim: &Animation, t: f64, shutter: f64, dt: f64, scale: f64, max_samples: usize) -> usize {
    if shutter <= 0.0 {
        return 1;
    }
    let t0 = t - shutter * dt;
    let mut travel = 0.0f64;
    for id in anim.nodes() {
        let Some(b) = doc.node(id).and_then(|n| n.geometric_bounds()) else { continue };
        let (a, z) = (anim.world_transform_at(doc, id, t0), anim.world_transform_at(doc, id, t));
        for c in [b.origin(), splinx_geom::Point::new(b.x1, b.y0), splinx_geom::Point::new(b.x0, b.y1), splinx_geom::Point::new(b.x1, b.y1)] {
            travel = travel.max((a * c - z * c).hypot());
        }
    }
    let px = travel * scale;
    if px < 0.5 { 1 } else { (px.ceil() as usize).clamp(2, max_samples.max(2)) }
}

/// The picture of `times` (one frame's moments) averaged in premultiplied colour: each colour weighted by its
/// opacity, so the edges of a moving shape get no dark fringe; one moment is simply that moment's picture. `view`:
/// the region, px per pt and render options.
pub fn render_moments(
    renderer: &mut Renderer,
    poses: &mut PoseCache,
    anim: &Animation,
    doc: &Document,
    times: &[f64],
    (rect, scale, opts): (Rect, f64, &RenderOptions),
) -> Rendered {
    if let [t] = times {
        let posed = poses.pose(anim, doc, *t).doc;
        return renderer.render_region_with(&posed, rect, scale, opts);
    }
    let mut sum: Vec<u32> = vec![];
    let (mut w, mut h) = (0, 0);
    for t in times {
        let posed = poses.pose(anim, doc, *t).doc;
        let img = renderer.render_region_with(&posed, rect, scale, opts);
        if sum.is_empty() {
            sum = vec![0; img.pixels.len()];
            (w, h) = (img.width, img.height);
        }
        for (a, b) in sum.iter_mut().zip(&img.pixels) {
            *a += u32::from(*b);
        }
    }
    let m = times.len().max(1) as u32;
    Rendered { width: w, height: h, pixels: sum.iter().map(|v| ((v + m / 2) / m) as u8).collect() }
}

/// The moments frame time `t` averages: `m` of them evenly over the open shutter, which closes at `t`.
pub fn shutter_times(t: f64, shutter: f64, dt: f64, m: usize) -> Vec<f64> {
    if m <= 1 {
        return vec![t];
    }
    (0..m).map(|j| t - shutter * dt * (1.0 - (j as f64 + 0.5) / m as f64)).collect()
}

/// What the posing thread hands the rendering threads: a frame posed already (in order, sharing whatever held still
/// with the frame before), or a blurred frame's moments to pose and average.
enum Work {
    Posed(usize, Box<Document>),
    Moments(usize),
}

/// What comes back to be handed on in frame order: a frame's result, or a frame that is the one before again.
enum Done<T> {
    Drawn(usize, std::result::Result<T, String>),
    Again(usize),
}

/// Render every frame of `job` on its threads, each distinct picture once. One thread poses the frames in order
/// with a [`PoseCache`] (which hands back the previous frame's objects for everything that holds still, so a frame
/// in which nothing changed is known without drawing it, and the renderers' caches, keyed by object, hit across
/// frames); the others draw them. `each` runs on the rendering thread (writing a frame's own file needs no order);
/// what it gives back goes to `sink` in frame order (a video's pipe), with `true` for a frame that repeats the one
/// before (`sink` gets the previous result again). Either may stop the work with an error. → how many frames were
/// drawn.
fn render_all<T: Send + Clone>(
    doc: &Document,
    job: &Job,
    each: impl Fn(usize, Rendered) -> std::result::Result<T, String> + Sync,
    mut sink: impl FnMut(usize, T, bool) -> std::result::Result<(), String>,
) -> std::result::Result<usize, String> {
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let samples: Vec<usize> = job.times.iter().map(|t| blur_samples(doc, &anim, job, *t)).collect();
    let opts =
        RenderOptions { background: job.white.then_some([255, 255, 255, 255]), skip_templates: true, hidden: guides(doc), ..Default::default() };
    let stop = AtomicBool::new(false);
    let threads = job.threads.min(job.times.len()).max(1);
    // at most two frames per thread wait to be drawn or handed on: memory stays bounded however long the animation is
    let (work_tx, work_rx) = sync_channel::<Work>(threads * 2);
    // shared by the rendering threads alone: when the last one stops, the poser's next frame finds nobody to take it
    let work_rx = std::sync::Arc::new(std::sync::Mutex::new(work_rx));
    let (tx, rx) = sync_channel::<Done<T>>(threads * 2);
    let cancelled = || job.watch.as_ref().is_some_and(|w| w.cancelled());
    std::thread::scope(|scope| {
        // the poser: every frame in order (a blurred one's moments are posed where it is drawn)
        {
            let (tx, stop, anim, samples) = (tx.clone(), &stop, &anim, &samples);
            scope.spawn(move || {
                let mut poses = PoseCache::through_camera();
                for (k, t) in job.times.iter().enumerate() {
                    if stop.load(Ordering::Relaxed) || cancelled() {
                        return;
                    }
                    let posed = poses.pose(anim, doc, *t);
                    // a frame is the one before again only when neither is blurred
                    let again = posed.unchanged && samples[k] == 1 && (k == 0 || samples[k - 1] == 1);
                    let sent = if again {
                        tx.send(Done::Again(k)).is_ok()
                    } else if samples[k] == 1 {
                        work_tx.send(Work::Posed(k, Box::new(posed.doc))).is_ok()
                    } else {
                        work_tx.send(Work::Moments(k)).is_ok()
                    };
                    if !sent {
                        return;
                    }
                }
            });
        }
        for _ in 0..threads {
            let tx = tx.clone();
            let (stop, anim, opts, each, samples, work_rx) = (&stop, &anim, &opts, &each, &samples, work_rx.clone());
            scope.spawn(move || {
                let mut renderer = Renderer::new();
                // a blurred frame's moments, posed sharing whatever held still since this thread's last one
                let mut poses = PoseCache::through_camera();
                // one frame per thread: each rasterises on its own thread (the renderer otherwise splits one
                // frame across the cores, and the two kinds of parallelism would compete); capped to one thread,
                // one core
                if threads > 1 || job.capped {
                    renderer.threads = 0;
                }
                loop {
                    let Ok(work) = work_rx.lock().unwrap_or_else(|e| e.into_inner()).recv() else { return };
                    if stop.load(Ordering::Relaxed) || cancelled() {
                        return;
                    }
                    let (k, mut img) = match work {
                        Work::Posed(k, posed) => (k, renderer.render_region_with(&posed, job.rect, job.scale, opts)),
                        Work::Moments(k) => {
                            let times = shutter_times(job.times[k], job.shutter, job.dt, samples[k]);
                            (k, render_moments(&mut renderer, &mut poses, anim, doc, &times, (job.rect, job.scale, opts)))
                        }
                    };
                    if let Some((w, h)) = job.pad {
                        img = padded(&img, w, h, job.white);
                    }
                    if tx.send(Done::Drawn(k, each(k, img))).is_err() {
                        return;
                    }
                }
            });
        }
        drop((tx, work_rx));
        // what is due next: drawn results, and frames that repeat the one before
        let mut waiting: BTreeMap<usize, Option<T>> = BTreeMap::new();
        let mut due = 0;
        let mut drawn = 0;
        let mut last: Option<T> = None;
        let mut result = Ok(());
        for done in rx.iter() {
            if result.is_err() {
                continue;
            }
            match done {
                Done::Drawn(k, Ok(v)) => {
                    waiting.insert(k, Some(v));
                }
                Done::Again(k) => {
                    waiting.insert(k, None);
                }
                Done::Drawn(_, Err(e)) => {
                    stop.store(true, Ordering::Relaxed);
                    result = Err(e);
                    continue;
                }
            }
            // hand on every frame now due: drawn ones as they arrive, repeats from the frame before
            loop {
                if cancelled() {
                    stop.store(true, Ordering::Relaxed);
                    result = Err(CANCELLED.to_string());
                    break;
                }
                let (v, again) = match waiting.remove(&due) {
                    Some(Some(v)) => {
                        drawn += 1;
                        (v, false)
                    }
                    Some(None) => match last.clone() {
                        Some(v) => (v, true),
                        None => break,
                    },
                    None => break,
                };
                last = Some(v.clone());
                if let Err(e) = sink(due, v, again) {
                    stop.store(true, Ordering::Relaxed);
                    result = Err(e);
                    break;
                }
                due += 1;
                if let Some(w) = &job.watch {
                    w.done.store(due, Ordering::Relaxed);
                }
            }
        }
        // the frames stopped short: cancelled from another thread
        if result.is_ok() && due < job.times.len() && cancelled() {
            return Err(CANCELLED.to_string());
        }
        // a worker or the poser gone without a word (a panic is passed on when the scope ends)
        if result.is_ok() && due < job.times.len() {
            return Err(format!("only {due} of {} frames were made", job.times.len()));
        }
        result.map(|()| drawn)
    })
}

/// `img` centred in a `w` × `h` picture, the rest white (or transparent), cut where it is larger.
fn padded(img: &Rendered, w: u32, h: u32, white: bool) -> Rendered {
    if img.width == w && img.height == h {
        return Rendered { width: w, height: h, pixels: img.pixels.clone() };
    }
    let fill: [u8; 4] = if white { [255; 4] } else { [0; 4] };
    let mut pixels: Vec<u8> = fill.iter().copied().cycle().take(w as usize * h as usize * 4).collect();
    let (ox, oy) = ((i64::from(w) - i64::from(img.width)) / 2, (i64::from(h) - i64::from(img.height)) / 2);
    for y in 0..img.height as i64 {
        let ty = y + oy;
        if !(0..i64::from(h)).contains(&ty) {
            continue;
        }
        let x0 = 0.max(-ox);
        let x1 = (img.width as i64).min(i64::from(w) - ox);
        if x1 <= x0 {
            continue;
        }
        let src = ((y * img.width as i64 + x0) * 4) as usize..((y * img.width as i64 + x1) * 4) as usize;
        let dst = ((ty * i64::from(w) + x0 + ox) * 4) as usize;
        pixels[dst..dst + src.len()].copy_from_slice(&img.pixels[src]);
    }
    Rendered { width: w, height: h, pixels }
}

/// Raw RGB on white (premultiplied RGBA composited over white).
fn rgb_on_white(img: &Rendered) -> Vec<u8> {
    let mut out = Vec::with_capacity(img.pixels.len() / 4 * 3);
    for px in img.pixels.as_chunks::<4>().0 {
        let back = 255 - u32::from(px[3]);
        for c in &px[..3] {
            out.push((u32::from(*c) + back).min(255) as u8);
        }
    }
    out
}

/// With motion blur: the moments each frame averaged, and how many renders that took.
fn blur_summary(out: &mut Value, doc: &Document, job: &Job) {
    if job.shutter <= 0.0 {
        return;
    }
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let m: Vec<usize> = job.times.iter().map(|t| blur_samples(doc, &anim, job, *t)).collect();
    out["renders"] = json!(m.iter().sum::<usize>());
    out["blurSamples"] = json!(m);
}

fn summary(frames: usize, w: u32, h: u32, t0: Instant) -> Value {
    let secs = t0.elapsed().as_secs_f64();
    json!({"frames": frames, "width": w, "height": h, "seconds": (secs * 1000.0).round() / 1000.0, "fps": ((frames as f64 / secs.max(1e-9)) * 10.0).round() / 10.0})
}

fn render_frames(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.renderFrames";
    let dir = PathBuf::from(p.get("dir").and_then(Value::as_str).ok_or_else(|| bad(C, "dir (a folder) is required"))?);
    let ppm = match p.get("format").and_then(Value::as_str).unwrap_or("png") {
        "png" => false,
        "ppm" => true,
        f => return Err(bad(C, format!("format `{f}`: png or ppm"))),
    };
    let (doc, job, _) = job(s, C, p, 1.0)?;
    if ppm && !job.white {
        return Err(bad(C, "ppm frames have no alpha: use png for transparent frames"));
    }
    std::fs::create_dir_all(&dir).map_err(|e| bad(C, format!("{}: {e}", dir.display())))?;
    let t0 = Instant::now();
    let mut size = (0, 0);
    // each thread encodes and writes its own frames; only their sizes come back
    let write = |k: usize, img: Rendered| {
        let path = dir.join(format!("f-{:05}.{}", k + 1, if ppm { "ppm" } else { "png" }));
        let bytes = if ppm {
            let mut b = format!("P6\n{} {}\n255\n", img.width, img.height).into_bytes();
            b.extend(rgb_on_white(&img));
            b
        } else {
            img.to_png()?
        };
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((img.width, img.height))
    };
    let ext = if ppm { "ppm" } else { "png" };
    let drawn = render_all(&doc, &job, write, |k, wh, again| {
        size = wh;
        if again {
            // the frame before, again: a copy of its file
            let (from, to) = (dir.join(format!("f-{k:05}.{ext}")), dir.join(format!("f-{:05}.{ext}", k + 1)));
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        Ok(())
    })
    .map_err(|e| bad(C, e))?;
    let mut out = summary(job.times.len(), size.0, size.1, t0);
    out["drawn"] = json!(drawn);
    blur_summary(&mut out, &doc, &job);
    out["dir"] = json!(dir.display().to_string());
    Ok(out)
}

/// ffmpeg's arguments after the input for a container, and whether it keeps alpha.
fn codec(c: &str, ext: &str, crf: Option<f64>, transparent: bool) -> Result<Vec<String>> {
    let even = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    let v: Vec<String> = match ext {
        "mp4" => {
            if transparent {
                return Err(bad(c, "MP4 has no transparency: export .webm or .mov for that"));
            }
            let crf = crf.unwrap_or(18.0);
            vec![
                "-vf".into(),
                even.into(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "medium".into(),
                "-crf".into(),
                format!("{crf}"),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-movflags".into(),
                "+faststart".into(),
            ]
        }
        "webm" => {
            let crf = crf.unwrap_or(30.0);
            let pix = if transparent { "yuva420p" } else { "yuv420p" };
            vec![
                "-vf".into(),
                even.into(),
                "-c:v".into(),
                "libvpx-vp9".into(),
                "-b:v".into(),
                "0".into(),
                "-crf".into(),
                format!("{crf}"),
                "-row-mt".into(),
                "1".into(),
                "-pix_fmt".into(),
                pix.into(),
            ]
        }
        "mov" => {
            let pix = if transparent { "yuva444p10le" } else { "yuv422p10le" };
            vec![
                "-c:v".into(),
                "prores_ks".into(),
                "-profile:v".into(),
                if transparent { "4444".into() } else { "3".into() },
                "-pix_fmt".into(),
                pix.into(),
            ]
        }
        "gif" => {
            if transparent {
                return Err(bad(c, "GIF transparency is one colour only: export .webm or .mov for that"));
            }
            vec![
                "-filter_complex".into(),
                "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a".into(),
                "-loop".into(),
                "0".into(),
            ]
        }
        e => return Err(bad(c, format!("`.{e}`: the path ends in .mp4, .webm, .gif or .mov"))),
    };
    Ok(v)
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.export";
    let path = PathBuf::from(p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "path (the video file) is required"))?);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "json" {
        return super::anim_lottie::export_lottie(s, p);
    }
    let (doc, job, fps) = job(s, C, p, 2.0)?;
    let args = codec(C, &ext, p.get("crf").and_then(Value::as_f64), !job.white)?;
    let (w, h) = match job.pad {
        Some(wh) => wh,
        None => splinx_render::raster_size(job.rect, job.scale).map_err(|e| bad(C, e))?,
    };
    // the sound: the document's effects mixed, or the file given, from the first frame's time to the last's
    let (from, to) = (job.times.first().copied().unwrap_or(0.0), job.times.last().copied().unwrap_or(0.0) + job.dt);
    let dir = s.doc()?.path.as_deref().and_then(|f| std::path::Path::new(f).parent()).map(std::path::Path::to_path_buf);
    let sound = super::anim_sound::for_export(C, &doc, p, &ext, (from, to), dir.as_deref())?;
    let (sound_in, sound_out) = sound.as_ref().map(|st| super::anim_sound::ffmpeg_args(st, &ext)).unwrap_or_default();
    let mut child = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{w}x{h}"))
        .arg("-r")
        .arg(format!("{fps}"))
        .args(["-i", "-"])
        .args(&sound_in)
        .args(&args)
        .args(if job.capped { vec!["-threads".to_string(), job.threads.to_string()] } else { vec![] })
        .args(&sound_out)
        .arg(&path)
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| bad(C, format!("ffmpeg could not start ({e}): install ffmpeg, or render frames with anim.renderFrames")))?;
    let t0 = Instant::now();
    let mut stdin = child.stdin.take().ok_or_else(|| bad(C, "ffmpeg has no input"))?;
    // ffmpeg reads straight (not premultiplied) RGBA; un-premultiplying runs on the rendering threads
    let white = job.white;
    let rendered = render_all(
        &doc,
        &job,
        |_, img| Ok(if white { img.pixels } else { img.to_straight() }),
        |_, px: Vec<u8>, _| stdin.write_all(&px).map_err(|e| format!("ffmpeg stopped reading frames: {e}")),
    );
    drop(stdin);
    if matches!(&rendered, Err(e) if e == CANCELLED) {
        // cancelled: no waiting for ffmpeg to encode the frames it still holds
        let _ = child.kill();
    }
    let done = child.wait_with_output().map_err(|e| bad(C, format!("ffmpeg: {e}")));
    if let Some(st) = sound.as_ref().filter(|st| st.temporary) {
        let _ = std::fs::remove_file(&st.path);
    }
    if matches!(&rendered, Err(e) if e == CANCELLED) {
        // a cancelled video is cut short: no file rather than half of one
        let _ = std::fs::remove_file(&path);
        return Err(bad(C, CANCELLED));
    }
    let done = done?;
    if !done.status.success() {
        let err = String::from_utf8_lossy(&done.stderr);
        return Err(bad(C, format!("ffmpeg failed: {}", err.lines().last().unwrap_or("no message"))));
    }
    let drawn = rendered.map_err(|e| bad(C, e))?;
    let mut out = summary(job.times.len(), w, h, t0);
    out["drawn"] = json!(drawn);
    blur_summary(&mut out, &doc, &job);
    out["path"] = json!(path.display().to_string());
    out["audio"] = sound.map_or(Value::Null, |st| json!({"source": st.source, "seconds": to - from}));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn ball(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        let id = s
            .execute("shape.ellipse", &json!({"x": 0, "y": 8, "width": 16, "height": 16, "appearance": {"fill": "#000000", "stroke": null}}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 48})).unwrap();
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "y", "expr": "-4 * sin(tau * t)"})).unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 8, "loop": false})).unwrap();
        id
    }

    /// Where the ball's darkest column is in a PPM frame.
    fn ball_x(ppm: &[u8]) -> usize {
        let body = &ppm[ppm.len() - 64 * 32 * 3..];
        (0..64).min_by_key(|x| (0..32).map(|y| u32::from(body[(y * 64 + x) * 3])).sum::<u32>()).unwrap()
    }

    /// Motion blur averages moments over the open shutter: as many as pixels the ball travels in it (here 48 pt a
    /// second at 8 fps and scale 1: 6 px over a full shutter, 3 over half), none for the first frame (the shutter
    /// before the start sees it at rest) and none once it holds; a blurred frame smears the ball into grey.
    #[test]
    fn motion_blur_takes_moments_by_how_far_things_move() {
        let mut s = Session::new();
        let id = ball(&mut s);
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "y", "expr": null})).unwrap();
        s.execute("anim.settings", &json!({"duration": 1.5})).unwrap();
        let dir = std::env::temp_dir().join(format!("splinx-anim-blur-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "motionBlur": 0.5})).unwrap();
        let m: Vec<u64> = r["blurSamples"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        assert_eq!(m[0], 1, "at rest before the start");
        assert!(m[1..=8].iter().all(|k| *k == 3), "{m:?}");
        assert!(m[10..].iter().all(|k| *k == 1), "holding: {m:?}");
        assert_eq!(r["renders"].as_u64().unwrap(), m.iter().sum::<u64>());
        // a blurred frame has grey (part-covered) pixels where a sharp one has black and white only
        let grey = |ppm: &[u8]| ppm[ppm.len() - 64 * 32 * 3..].iter().filter(|v| (40..215).contains(*v)).count();
        let sharp_dir = dir.join("sharp");
        s.execute("anim.renderFrames", &json!({"dir": sharp_dir.to_str().unwrap(), "format": "ppm"})).unwrap();
        let (blurred, sharp) = (std::fs::read(dir.join("f-00005.ppm")).unwrap(), std::fs::read(sharp_dir.join("f-00005.ppm")).unwrap());
        assert!(grey(&blurred) > 2 * grey(&sharp), "{} vs {}", grey(&blurred), grey(&sharp));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(s.execute("anim.renderFrames", &json!({"dir": "/tmp/x", "motionBlur": 2})).is_err());
    }

    #[test]
    fn shutter_moments_are_spread_evenly_and_close_at_the_frame() {
        let t = super::shutter_times(1.0, 0.5, 0.1, 4);
        let want = [0.95625, 0.96875, 0.98125, 0.99375];
        assert!(t.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12), "{t:?}");
        assert_eq!(super::shutter_times(2.0, 0.5, 0.1, 1), vec![2.0]);
    }

    #[test]
    fn frames_render_in_order_on_any_number_of_threads() {
        let mut s = Session::new();
        ball(&mut s);
        let base = std::env::temp_dir().join(format!("splinx-anim-frames-{}", std::process::id()));
        let mut runs = vec![];
        for threads in [1, 3] {
            let dir = base.join(format!("t{threads}"));
            let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": threads})).unwrap();
            assert_eq!((r["frames"].as_u64(), r["width"].as_u64(), r["height"].as_u64()), (Some(9), Some(64), Some(32)), "0, 1/8 … 1 s");
            let frames: Vec<Vec<u8>> = (1..=9).map(|k| std::fs::read(dir.join(format!("f-{k:05}.ppm"))).unwrap()).collect();
            runs.push(frames);
        }
        assert_eq!(runs[0], runs[1], "the same pixels on one thread and on three");
        let xs: Vec<usize> = runs[0].iter().map(|f| ball_x(f)).collect();
        assert!(xs.windows(2).all(|w| w[1] > w[0]), "the ball moves right frame by frame: {xs:?}");
        // png keeps transparency; ppm refuses it
        let dir = base.join("png");
        s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "from": 0.5, "to": 0.5, "transparent": true})).unwrap();
        assert!(dir.join("f-00001.png").exists());
        assert!(s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "transparent": true})).is_err());
        assert!(s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "from": 2, "to": 1})).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A null object is a guide: the canvas shows its crosshair, a rendered frame never does.
    /// The work area is what renders when no from/to is given; settings check it and null clears it.
    #[test]
    fn the_work_area_is_the_default_stretch_to_render() {
        let mut s = Session::new();
        ball(&mut s);
        let r = s.execute("anim.settings", &json!({"workArea": [0.25, 0.5]})).unwrap();
        assert_eq!(r["workArea"], json!([0.25, 0.5]));
        assert!(s.execute("anim.settings", &json!({"workArea": [0.5, 0.25]})).is_err());
        assert!(s.execute("anim.settings", &json!({"workArea": "all"})).is_err());
        let dir = std::env::temp_dir().join(format!("splinx-anim-work-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1})).unwrap();
        let fps = s.execute("anim.settings", &json!({})).unwrap()["fps"].as_f64().unwrap();
        let n = |span: f64| (span * fps + 1e-6).floor() as u64 + 1;
        assert_eq!(r["frames"].as_u64(), Some(n(0.25)), "only the work area");
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1, "from": 0, "to": 0.1})).unwrap();
        assert_eq!(r["frames"].as_u64(), Some(n(0.1)), "from and to win");
        s.execute("anim.settings", &json!({"workArea": null})).unwrap();
        assert!(s.execute("anim.settings", &json!({})).unwrap()["workArea"].is_null());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn null_objects_are_not_drawn_in_frames() {
        let mut s = Session::new();
        let id = ball(&mut s);
        s.execute("select.none", &json!({})).unwrap();
        let pivot = s.execute("anim.null", &json!({"x": 32, "y": 16})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.parent", &json!({"ids": [id], "parent": pivot})).unwrap();
        let dir = std::env::temp_dir().join(format!("splinx-anim-nulls-{}", std::process::id()));
        s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1, "to": 0})).unwrap();
        let px = std::fs::read(dir.join("f-00001.ppm")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        // the guide colour, anywhere in the pixels
        assert!(!px.windows(3).any(|w| w == [0x4a, 0xd8, 0xff]), "no guide crosshair in the frame");
    }

    #[test]
    fn frames_in_which_nothing_moves_are_written_without_being_drawn() {
        let mut s = Session::new();
        let id = ball(&mut s);
        // the ball moves in the first half second, then holds (the expression ends at 0.5 s too)
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "y", "expr": null})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0.5, "value": 48})).unwrap();
        s.execute("anim.removeKey", &json!({"ids": [id], "prop": "x", "t": 1})).unwrap();
        let dir = std::env::temp_dir().join(format!("splinx-anim-holds-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 2})).unwrap();
        // 9 frames at 0, 1/8 … 1 s: 0 … 0.5 s differ (5), the 4 after are the last again
        assert_eq!((r["frames"].as_u64(), r["drawn"].as_u64()), (Some(9), Some(5)), "{r}");
        let f = |k: usize| std::fs::read(dir.join(format!("f-{k:05}.ppm"))).unwrap();
        assert_eq!(f(5), f(9), "the held frames are the last drawn one");
        assert_ne!(f(1), f(5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_loop_stops_one_frame_short_and_a_clip_includes_its_end() {
        use splinx_doc::animation::Animation;
        let a = Animation { duration: 2.0, fps: 10.0, looping: true, ..Default::default() };
        assert_eq!(super::frame_times(&a, 0.0, 2.0, 10.0).len(), 20);
        let b = Animation { looping: false, ..a.clone() };
        assert_eq!(super::frame_times(&b, 0.0, 2.0, 10.0).len(), 21);
        assert_eq!(super::frame_times(&a, 0.5, 1.0, 10.0).len(), 6, "a part of a loop includes its end");
    }

    #[test]
    fn export_pipes_frames_to_ffmpeg() {
        if std::process::Command::new("ffmpeg").arg("-version").output().is_err() {
            return; // no ffmpeg on this machine: nothing to check
        }
        let mut s = Session::new();
        ball(&mut s);
        let path = std::env::temp_dir().join(format!("splinx-anim-export-{}.mp4", std::process::id()));
        let r = s.execute("anim.export", &json!({"path": path.to_str().unwrap(), "scale": 2})).unwrap();
        assert_eq!((r["frames"].as_u64(), r["width"].as_u64()), (Some(9), Some(128)));
        assert!(std::fs::metadata(&path).unwrap().len() > 500);
        assert!(s.execute("anim.export", &json!({"path": path.to_str().unwrap(), "transparent": true})).is_err(), "mp4 has no alpha");
        assert!(s.execute("anim.export", &json!({"path": "/tmp/x.avi"})).is_err());
        let _ = std::fs::remove_file(&path);
    }

    /// An exact size pads the artboard's picture, centred: the page's own pixels in the middle, white around it.
    #[test]
    fn an_exact_size_letterboxes_the_artboard() {
        let img = splinx_render::Rendered { width: 4, height: 2, pixels: vec![10; 4 * 2 * 4] };
        let p = super::padded(&img, 4, 6, true);
        assert_eq!((p.width, p.height), (4, 6));
        let row = |y: usize| &p.pixels[y * 16..y * 16 + 16];
        assert!(row(0).iter().all(|v| *v == 255) && row(1).iter().all(|v| *v == 255), "white above");
        assert!(row(2).iter().all(|v| *v == 10) && row(3).iter().all(|v| *v == 10), "the page in the middle");
        assert!(row(5).iter().all(|v| *v == 255), "white below");
        let t = super::padded(&img, 6, 2, false);
        assert_eq!(&t.pixels[0..4], &[0, 0, 0, 0], "transparent at the sides");
        assert_eq!(&t.pixels[4..8], &[10, 10, 10, 10]);
    }
}
