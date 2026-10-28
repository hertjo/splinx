//! Render Video: the selected 3D solid or scene turned once round (a turntable), every frame ray traced to the end,
//! as an MP4 and in the Script panel's Timeline (play, scrub, loop at full quality).
//!
//! `threeD.renderVideo {seconds?, fps?, degrees?, samples?, ppi?, path?}` takes the selection's 3D object, renders
//! its frames on a thread of its own (the app stays usable; the status bar counts them), each a copy of the object
//! spun a little further about its own vertical axis (`spin`, so the camera's tilt stays put), traced by the same
//! code an export uses. When they are done, they go into a new document as the frames of its Timeline, and, where
//! `ffmpeg` is installed, into an H.264 MP4 (by default on the Desktop).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use serde_json::{Value, json};
use splinx_doc::Node;

use crate::SplinxApp;

/// At most this many frames in one video.
const MAX_FRAMES: usize = 1000;

/// A render on its way: messages from its thread.
#[derive(Default)]
pub struct Render {
    rx: Option<Receiver<Msg>>,
    /// What it was asked for, to finish with.
    job: Option<Job>,
}

struct Job {
    name: String,
    fps: f64,
    seconds: f64,
    looping: bool,
    path: PathBuf,
    /// The page: its rectangle (x, y, w, h) in document points.
    page: [f64; 4],
    ppi: f64,
}

enum Msg {
    /// Frame k (1-based) of n is done.
    Frame(usize, usize),
    /// All of them: each frame's PNG and where it goes on the page (x, y, w, h).
    Done(Vec<(Arc<Vec<u8>>, [f64; 4])>),
    Failed(String),
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(default)
}

/// The selection's 3D solid or scene (the first selected object that has a 3D effect).
fn selected_three_d(app: &SplinxApp) -> Option<Arc<Node>> {
    let doc = app.session.active()?;
    doc.selection.objects.iter().find_map(|id| doc.doc.node(*id).filter(|n| splinx_effects::has_three_d(n)).map(|n| Arc::new(n.clone())))
}

/// `n` with its 3D effect spun `angle` degrees further (and its samples set, when given): about the page's normal
/// when its solids stand on the page (its shadow falls on the page), else about their vertical axis.
fn spun(n: &Node, angle: f64, samples: Option<u64>) -> Node {
    let mut n = n.clone();
    if let Some(fx) = n.appearance.effects.iter_mut().rev().find(|e| e.visible && splinx_effects::is_three_d(&e.id)) {
        let base = fx.params.get("spin").and_then(Value::as_f64).unwrap_or(0.0);
        let on_page = fx.params.get("shadow").and_then(Value::as_bool).unwrap_or(false);
        if let Some(o) = fx.params.as_object_mut() {
            o.insert("spin".into(), json!(base + angle));
            if on_page && !o.contains_key("spinAxis") {
                o.insert("spinAxis".into(), json!("page"));
            }
            o.insert("render".into(), json!("raytraced"));
            if let Some(s) = samples {
                o.insert("samples".into(), json!(s));
            }
        }
    }
    n
}

/// Handle a Render Video command.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    (id == "threeD.renderVideo").then(|| start(app, p))
}

fn start(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if app.video.rx.is_some() {
        return Err("a video is rendering already".into());
    }
    let node = selected_three_d(app).ok_or("select a 3D solid or scene to render a video of")?;
    let seconds = num(p, "seconds", 6.0).clamp(0.1, 600.0);
    let fps = num(p, "fps", 24.0).clamp(1.0, 120.0);
    let degrees = num(p, "degrees", 360.0);
    let n = ((seconds * fps).round() as usize).clamp(1, MAX_FRAMES);
    let samples = p.get("samples").and_then(Value::as_u64).map(|s| s.clamp(1, 4096));
    let ppi = num(p, "ppi", 144.0).clamp(36.0, 600.0);
    let looping = (degrees % 360.0).abs() < 1e-9;
    let doc = app.session.active().ok_or("no document")?;
    let name = format!("{} video", node.name.clone().unwrap_or_else(|| "3D".into()));
    let page = doc.doc.artboards.first().map_or([0.0, 0.0, 960.0, 540.0], |a| [a.rect.x0, a.rect.y0, a.rect.width(), a.rect.height()]);
    let path = p.get("path").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let desktop = home.join("Desktop");
        let dir = if desktop.is_dir() { desktop } else { home };
        dir.join(format!("{}.mp4", name.replace(' ', "-")))
    });
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut frames = Vec::with_capacity(n);
        for k in 0..n {
            // a loop ends where it began: its frames stop one short of the full turn
            let t = if looping { k as f64 / n as f64 } else { k as f64 / (n - 1).max(1) as f64 };
            let frame = spun(&node, degrees * t, samples);
            let Some((blob, w, h, xf)) = splinx_effects::ray_image(&frame, ppi) else {
                let _ = tx.send(Msg::Failed("the object has no ray-traced picture".into()));
                return;
            };
            let px = xf.as_coeffs()[0];
            let (x0, y0) = (xf.as_coeffs()[4], xf.as_coeffs()[5]);
            frames.push((blob.bytes.clone(), [x0, y0, f64::from(w) * px, f64::from(h) * px]));
            if tx.send(Msg::Frame(k + 1, n)).is_err() {
                return;
            }
        }
        let _ = tx.send(Msg::Done(frames));
    });
    app.video = Render { rx: Some(rx), job: Some(Job { name: name.clone(), fps, seconds, looping, path: path.clone(), page, ppi }) };
    app.status(format!("Rendering {name}: {n} frames…"));
    Ok(json!({"frames": n, "fps": fps, "path": path.to_string_lossy()}))
}

/// Each frame: take what the render thread sent; when it is done, the Timeline and the MP4.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(rx) = app.video.rx.as_ref() else { return };
    let (mut done, mut progress) = (None, None);
    while let Ok(msg) = rx.try_recv() {
        match msg {
            Msg::Frame(k, n) => progress = Some((k, n)),
            Msg::Done(frames) => done = Some(Ok(frames)),
            Msg::Failed(e) => done = Some(Err(e)),
        }
    }
    if let Some((k, n)) = progress {
        app.status(format!("Rendering video: frame {k} of {n}"));
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
    let Some(result) = done else { return };
    let job = app.video.job.take();
    app.video.rx = None;
    let (frames, job) = match (result, job) {
        (Ok(f), Some(j)) => (f, j),
        (Err(e), _) => {
            app.status(format!("Couldn't render the video: {e}"));
            return;
        }
        (Ok(_), None) => return,
    };
    match finish(app, &frames, &job) {
        Ok(msg) => app.status(msg),
        Err(e) => app.status(format!("Couldn't finish the video: {e}")),
    }
}

/// The frames into a new document's Timeline, and the MP4.
fn finish(app: &mut SplinxApp, frames: &[(Arc<Vec<u8>>, [f64; 4])], job: &Job) -> Result<String, String> {
    let n = frames.len();
    app.run("file.new", json!({"name": job.name, "width": job.page[2], "height": job.page[3]}))?;
    app.run("script.timeline.begin", json!({"name": job.name, "frames": n, "fps": job.fps, "duration": job.seconds, "loop": job.looping}))?;
    for (k, (png, rect)) in frames.iter().enumerate() {
        if k > 0 {
            app.run("script.timeline.clear", json!({}))?;
        }
        // where it goes on the new page (the same place as on the page it came from)
        let at = [rect[0] - job.page[0], rect[1] - job.page[1], rect[2], rect[3]];
        app.run("file.place", json!({"name": format!("frame-{}.png", k + 1), "dataBase64": splinx_format::base64_encode(png.as_slice()), "rect": at, "stretch": true, "link": false}))?;
        app.run("script.timeline.frame", json!({"frame": k + 1}))?;
    }
    app.run("script.timeline.end", json!({}))?;
    app.run("select.none", json!({})).ok();
    app.run("window.panel", json!({"panel": "script"})).ok();
    // the MP4: the frames over white, H.264
    let dir = std::env::temp_dir().join(format!("splinx-video-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // each frame over the whole page, white, where it lies on it: every frame the same size, its shadows (shown as
    // coverage) darkening the page as they do on the canvas
    let k = job.ppi / 72.0;
    let (w, h) = (((job.page[2] * k).ceil() as u32).max(2) / 2 * 2, ((job.page[3] * k).ceil() as u32).max(2) / 2 * 2);
    for (i, (png, rect)) in frames.iter().enumerate() {
        let mut page = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
        let shot = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_rgba8();
        let (x, y) = (((rect[0] - job.page[0]) * k).round() as i64, ((rect[1] - job.page[1]) * k).round() as i64);
        image::imageops::overlay(&mut page, &shot, x, y);
        page.save(dir.join(format!("f-{:05}.png", i + 1))).map_err(|e| e.to_string())?;
    }
    let made = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-framerate"])
        .arg(format!("{}", job.fps))
        .arg("-i")
        .arg(dir.join("f-%05d.png"))
        .args(["-vf", "format=yuv420p", "-c:v", "libx264", "-crf", "18", "-movflags", "+faststart"])
        .arg(&job.path)
        .status();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(match made {
        Ok(s) if s.success() => format!("{}: {n} frames in the Timeline, saved as {}", job.name, job.path.display()),
        Ok(_) => format!("{}: {n} frames in the Timeline (ffmpeg couldn't write the MP4)", job.name),
        Err(_) => format!("{}: {n} frames in the Timeline (install ffmpeg to save it as an MP4)", job.name),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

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

    fn which_ffmpeg() -> bool {
        std::process::Command::new("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success())
    }
}
