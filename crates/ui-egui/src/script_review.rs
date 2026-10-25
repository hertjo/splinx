//! Looking at the Script panel's animation without playing it, for agents reviewing their work:
//! `script.timeline.sheet` (a contact sheet: chosen recorded frames side by side, each with its
//! frame number and time) and `script.timeline.review` (the layout issues the package's check
//! found per frame, frames that flicker for one frame, and the last frame against a reference).
//! Both render the frames' kept layers off screen: the document and the frame shown don't change.

use std::sync::Arc;

use image::{Rgba, RgbaImage};
use serde_json::{Value, json};
use splinx_doc::{Document, Node};

use crate::SplinxApp;

/// Frames a contact sheet shows at most.
pub const MAX_SHEET_FRAMES: usize = 24;
/// A sheet tile's longest side by default (pixels).
const TILE: f64 = 320.0;
/// The longest side frames are rendered at to look for flicker (pixels).
const FLICKER_SIZE: f64 = 128.0;
/// Flicker tiles (pixels a side).
const CELL: u32 = 8;
/// A tile's mean channel difference (0–255) that counts as a change.
const CHANGED: f64 = 10.0;
/// A frame flickers when its neighbours differ in fewer than this share of the tiles it changes
/// (steady motion changes at least as many tiles over two frames as over one).
const SAME: f64 = 0.75;
/// The header over each tile (pixels) and the gap between tiles.
const HEADER: u32 = 18;
const GAP: u32 = 6;

/// A 3 × 5 bitmap font for the headers: digits, `.`, `s`, `|` and space.
fn glyph(c: char) -> Option<[u8; 5]> {
    Some(match c {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        's' => [0b000, 0b011, 0b110, 0b011, 0b110],
        '|' => [0b010, 0b010, 0b010, 0b010, 0b010],
        ' ' => [0; 5],
        _ => return None,
    })
}

/// Write `text` at (x, y) in pixels `k` × the font's.
pub(crate) fn label(img: &mut RgbaImage, x: u32, y: u32, text: &str, k: u32, colour: Rgba<u8>) {
    let mut cx = x;
    for c in text.chars() {
        let Some(rows) = glyph(c) else { continue };
        for (r, bits) in rows.iter().enumerate() {
            for col in 0..3u32 {
                if bits & (0b100 >> col) != 0 {
                    for dy in 0..k {
                        for dx in 0..k {
                            let (px, py) = (cx + col * k + dx, y + r as u32 * k + dy);
                            if px < img.width() && py < img.height() {
                                img.put_pixel(px, py, colour);
                            }
                        }
                    }
                }
            }
        }
        cx += 4 * k;
    }
}

/// The timeline's document with frame `k`'s (0-based) layers.
fn frame_doc(app: &SplinxApp, k: usize) -> Result<Document, String> {
    let tl = &app.script.timeline;
    let uid = tl.doc.ok_or("no animation in the Script panel: run one with script_run first")?;
    let layers: Vec<Arc<Node>> = tl.frames.get(k).cloned().flatten().ok_or_else(|| format!("frame {} isn't recorded", k + 1))?;
    let st = app.session.documents().iter().find(|d| d.uid == uid).ok_or("the animation's document is closed")?;
    let mut doc = (*st.doc).clone();
    doc.layers = layers;
    Ok(doc)
}

/// Frame `k` (0-based) rendered on white at `scale` pixels a point, as straight RGBA.
fn render(app: &mut SplinxApp, k: usize, scale: f64) -> Result<RgbaImage, String> {
    let doc = frame_doc(app, k)?;
    let r = doc.artboards.first().map(|a| a.rect).ok_or("the animation's document has no artboard")?;
    splinx_render::raster_size(r, scale)?;
    let img = app.canvas.renderer.render_region(&doc, r, scale, true);
    RgbaImage::from_raw(img.width, img.height, img.to_straight()).ok_or_else(|| "the frame didn't render".to_string())
}

/// The artboard's size in points.
fn size(app: &SplinxApp) -> Result<(f64, f64), String> {
    let doc = frame_doc(app, recorded(app).first().copied().ok_or("no frame recorded yet")?)?;
    let r = doc.artboards.first().map(|a| a.rect).ok_or("the animation's document has no artboard")?;
    Ok((r.width(), r.height()))
}

/// The recorded frames (0-based), in order.
fn recorded(app: &SplinxApp) -> Vec<usize> {
    app.script.timeline.frames.iter().enumerate().filter(|(_, f)| f.is_some()).map(|(k, _)| k).collect()
}

/// The frames a sheet shows (0-based): `n` evenly spaced over the recorded ones, first and last
/// included, or the 1-based frames listed.
pub fn pick(recorded: &[usize], frames: Option<&Value>) -> Result<Vec<usize>, String> {
    if recorded.is_empty() {
        return Err("no frame recorded yet".into());
    }
    if let Some(list) = frames.and_then(Value::as_array) {
        let mut out = vec![];
        for f in list {
            let k = f.as_u64().filter(|&f| f >= 1).ok_or("frames must be whole numbers from 1")? as usize - 1;
            if !recorded.contains(&k) {
                return Err(format!("frame {} isn't recorded (frames 1 to {})", k + 1, recorded.last().map_or(0, |l| l + 1)));
            }
            out.push(k);
        }
        if out.is_empty() || out.len() > MAX_SHEET_FRAMES {
            return Err(format!("list 1 to {MAX_SHEET_FRAMES} frames"));
        }
        return Ok(out);
    }
    let n = match frames {
        None | Some(Value::Null) => 8,
        Some(v) => v
            .as_u64()
            .filter(|n| (1..=MAX_SHEET_FRAMES as u64).contains(n))
            .ok_or(format!("frames: a count from 1 to {MAX_SHEET_FRAMES}, or a list"))? as usize,
    };
    let n = n.min(recorded.len());
    if n == 1 {
        return Ok(vec![*recorded.last().unwrap_or(&0)]);
    }
    let mut out: Vec<usize> = (0..n).map(|i| recorded[(i * (recorded.len() - 1) + (n - 1) / 2) / (n - 1)]).collect();
    out.dedup();
    Ok(out)
}

/// `script.timeline.sheet {frames?: n | [k…], scale?, cols?}` → `{pngBase64, width, height,
/// frames: [{frame, t, seconds, segment}]}`.
pub fn sheet(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let ks = pick(&recorded(app), p.get("frames"))?;
    let (w, h) = size(app)?;
    let scale = match p.get("scale").and_then(Value::as_f64) {
        Some(s) if s.is_finite() && s > 0.0 => s.min(4.0),
        Some(_) => return Err("scale must be above 0".into()),
        None => (TILE / w.max(h)).min(2.0),
    };
    let cols = p.get("cols").and_then(Value::as_u64).map(|c| c.clamp(1, 12) as usize).unwrap_or(ks.len().min(4));
    let rows = ks.len().div_ceil(cols);
    let tiles: Vec<RgbaImage> = ks.iter().map(|&k| render(app, k, scale)).collect::<Result<_, _>>()?;
    let (tw, th) = (tiles.iter().map(RgbaImage::width).max().unwrap_or(1), tiles.iter().map(RgbaImage::height).max().unwrap_or(1));
    let (sw, sh) = (GAP + cols as u32 * (tw + GAP), GAP + rows as u32 * (th + HEADER + GAP));
    if u64::from(sw) * u64::from(sh) > 40_000_000 {
        return Err("the sheet would be too big: fewer frames or a smaller scale".into());
    }
    let mut img = RgbaImage::from_pixel(sw, sh, Rgba([40, 40, 46, 255]));
    let tl = &app.script.timeline;
    let mut info = vec![];
    for (i, (&k, tile)) in ks.iter().zip(&tiles).enumerate() {
        let (x, y) = (GAP + (i % cols) as u32 * (tw + GAP), GAP + (i / cols) as u32 * (th + HEADER + GAP));
        let seconds = tl.t(k) * tl.duration;
        label(&mut img, x + 2, y + 3, &format!("{} | {seconds:.2}s", k + 1), 2, Rgba([235, 235, 240, 255]));
        image::imageops::overlay(&mut img, tile, i64::from(x), i64::from(y + HEADER));
        info.push(json!({"frame": k + 1, "t": tl.t(k), "seconds": seconds, "segment": tl.segment_at(k).and_then(|s| tl.segments.get(s)).map(|s| s.label.clone())}));
    }
    let mut png = vec![];
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(json!({"pngBase64": splinx_format::base64_encode(&png), "width": sw, "height": sh, "frames": info, "of": tl.len()}))
}

/// How many tiles of `CELL` pixels differ between two images of one size (a tile's mean channel
/// difference above [`CHANGED`]).
fn changed(a: &RgbaImage, b: &RgbaImage) -> usize {
    let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
    let mut n_changed = 0;
    for ty in (0..h).step_by(CELL as usize) {
        for tx in (0..w).step_by(CELL as usize) {
            let (mut sum, mut n) = (0u64, 0u64);
            for y in ty..(ty + CELL).min(h) {
                for x in tx..(tx + CELL).min(w) {
                    let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
                    sum += (0..3).map(|c| u64::from(p[c].abs_diff(q[c]))).sum::<u64>();
                    n += 3;
                }
            }
            if n > 0 && sum as f64 / n as f64 > CHANGED {
                n_changed += 1;
            }
        }
    }
    n_changed
}

/// Frames (0-based indices into `images`) that differ from both neighbours far more than the
/// neighbours differ from each other: a picture that shows for one frame only (steady motion
/// changes the two frames apart at least as much as one frame apart, so it never counts). With
/// the number of tiles that change.
pub fn flickers(images: &[RgbaImage]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for k in 1..images.len().saturating_sub(1) {
        let (before, after) = (changed(&images[k - 1], &images[k]), changed(&images[k], &images[k + 1]));
        let least = before.min(after);
        if least > 0 && (changed(&images[k - 1], &images[k + 1]) as f64) < SAME * least as f64 {
            out.push((k, least));
        }
    }
    out
}

/// `a` against `b` (one size): the largest and mean channel difference (0–255), the share of
/// pixels that differ visibly, and the difference as an image (amplified, at most 320 px wide).
pub fn compare(a: &RgbaImage, b: &RgbaImage) -> Result<Value, String> {
    if a.dimensions() != b.dimensions() {
        return Err(format!("the images differ in size: {}×{} and {}×{}", a.width(), a.height(), b.width(), b.height()));
    }
    let mut diff = RgbaImage::new(a.width(), a.height());
    let (mut max, mut sum, mut visible) = (0u8, 0u64, 0u64);
    for (x, y, p) in a.enumerate_pixels() {
        let q = b.get_pixel(x, y);
        let d = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
        max = max.max(d);
        sum += u64::from(d);
        visible += u64::from(d > 24);
        let v = 255 - d.saturating_mul(4);
        diff.put_pixel(x, y, Rgba([255, v, v, 255]));
    }
    let n = u64::from(a.width()) * u64::from(a.height());
    let diff = if diff.width() > 320 {
        let h = (diff.height() as f64 * 320.0 / diff.width() as f64).round().max(1.0) as u32;
        image::imageops::resize(&diff, 320, h, image::imageops::FilterType::Triangle)
    } else {
        diff
    };
    let mut png = vec![];
    diff.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(json!({
        "max": max,
        "mean": (sum as f64 / n.max(1) as f64 * 100.0).round() / 100.0,
        "differingPixels": (visible as f64 / n.max(1) as f64 * 10_000.0).round() / 100.0,
        "diffPngBase64": splinx_format::base64_encode(&png),
    }))
}

/// `script.timeline.review {compareTo?: {path} | {frame}, of?: frame}` → `{name, frames, recorded,
/// fps, duration, check, flicker: [{frame, tiles}], compare?}`.
pub fn review(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let ks = recorded(app);
    if ks.is_empty() {
        return Err("no animation in the Script panel: run one with script_run first".into());
    }
    let (w, h) = size(app)?;
    let small = (FLICKER_SIZE / w.max(h)).min(1.0);
    // Flicker among consecutive recorded frames.
    let mut images = vec![];
    for &k in &ks {
        images.push(render(app, k, small)?);
    }
    let flicker: Vec<Value> = flickers(&images).into_iter().map(|(i, d)| json!({"frame": ks[i] + 1, "tiles": d})).collect();
    let tl = &app.script.timeline;
    let mut out = json!({
        "name": tl.name,
        "frames": tl.len(),
        "recorded": ks.len(),
        "fps": tl.fps,
        "duration": tl.duration,
        "check": tl.check.clone().unwrap_or(Value::Null),
        "flicker": flicker,
    });
    if let Some(c) = p.get("compareTo").filter(|c| !c.is_null()) {
        let of = match p.get("of").and_then(Value::as_u64) {
            Some(f) => usize::try_from(f).ok().and_then(|f| f.checked_sub(1)).filter(|k| ks.contains(k)).ok_or("of: a recorded frame (1-based)")?,
            None => *ks.last().unwrap_or(&0),
        };
        let (reference, against) = if let Some(path) = c.get("path").and_then(Value::as_str) {
            let r = image::open(path).map_err(|e| format!("can't read {path}: {e}"))?.to_rgba8();
            // The frame at the reference's size.
            let frame = render(app, of, f64::from(r.width()) / w)?;
            if frame.height().abs_diff(r.height()) > 1 {
                return Err(format!(
                    "{path} is {}×{} and the frame {}×{}: another aspect ratio",
                    r.width(),
                    r.height(),
                    frame.width(),
                    frame.height()
                ));
            }
            let r = if frame.dimensions() == r.dimensions() {
                r
            } else {
                image::imageops::resize(&r, frame.width(), frame.height(), image::imageops::FilterType::Triangle)
            };
            ((r, frame), json!({"path": path}))
        } else if let Some(f) = c.get("frame").and_then(Value::as_u64) {
            let k = usize::try_from(f)
                .ok()
                .and_then(|f| f.checked_sub(1))
                .filter(|k| ks.contains(k))
                .ok_or("compareTo.frame: a recorded frame (1-based)")?;
            let scale = (TILE * 2.0 / w.max(h)).min(2.0);
            ((render(app, k, scale)?, render(app, of, scale)?), json!({"frame": k + 1}))
        } else {
            return Err("compareTo: {path: a PNG or JPEG} or {frame: n}".into());
        };
        let mut cmp = compare(&reference.0, &reference.1)?;
        cmp["reference"] = against;
        cmp["of"] = json!(of + 1);
        out["compare"] = cmp;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(v: u8) -> RgbaImage {
        RgbaImage::from_pixel(32, 32, Rgba([v, v, v, 255]))
    }

    #[test]
    fn frames_are_picked_evenly_with_the_ends() {
        let all: Vec<usize> = (0..120).collect();
        let p = pick(&all, None).unwrap();
        assert_eq!(p.len(), 8);
        assert_eq!((p[0], p[7]), (0, 119));
        assert_eq!(pick(&all, Some(&json!(2))).unwrap(), vec![0, 119]);
        assert_eq!(pick(&all, Some(&json!([1, 60]))).unwrap(), vec![0, 59]);
        assert_eq!(pick(&[0, 1, 2], Some(&json!(8))).unwrap(), vec![0, 1, 2]);
        assert!(pick(&all, Some(&json!([0]))).is_err());
        assert!(pick(&all, Some(&json!(99))).is_err());
        assert!(pick(&[], None).is_err());
    }

    #[test]
    fn one_frame_flickers_are_found_and_motion_is_not() {
        let frames = [solid(0), solid(0), solid(200), solid(0), solid(0)];
        assert_eq!(flickers(&frames).iter().map(|f| f.0).collect::<Vec<_>>(), vec![2]);
        // Steady change (a fade) isn't flicker.
        let fade: Vec<RgbaImage> = (0..6).map(|i| solid(i * 40)).collect();
        assert!(flickers(&fade).is_empty());
    }

    #[test]
    fn comparing_reports_the_difference() {
        let a = solid(10);
        let mut b = solid(10);
        b.put_pixel(3, 3, Rgba([200, 10, 10, 255]));
        let c = compare(&a, &b).unwrap();
        assert_eq!(c["max"], 190);
        assert!(c["differingPixels"].as_f64().unwrap() > 0.0);
        assert!(c["diffPngBase64"].as_str().is_some_and(|s| !s.is_empty()));
        assert_eq!(compare(&a, &a).unwrap()["max"], 0);
        assert!(compare(&a, &RgbaImage::new(3, 3)).is_err());
    }

    /// End to end on a recorded animation: the sheet shows the frames, the review finds the flicker.
    #[test]
    fn sheet_and_review_of_a_recording() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 100, "height": 60})).unwrap();
        let n = 6;
        app.run("script.timeline.begin", json!({"name": "blink", "frames": n, "fps": 10, "loop": false})).unwrap();
        for k in 1..=n {
            // A square moving right; frame 4 shows it far away for one frame.
            let x = if k == 4 { 80 } else { 5 + k * 3 };
            app.run("shape.rectangle", json!({"x": x, "y": 20, "width": 16, "height": 16})).unwrap();
            app.run("script.timeline.frame", json!({"frame": k, "clear": k < n})).unwrap();
        }
        app.run("script.timeline.end", json!({"check": {"issues": [{"message": "overlap: a and b", "frames": "2-3"}]}})).unwrap();
        let s = app.run("script.timeline.sheet", json!({"frames": 3})).unwrap();
        assert_eq!(s["frames"].as_array().unwrap().iter().map(|f| f["frame"].as_u64().unwrap()).collect::<Vec<_>>(), vec![1, 4, 6]);
        let png = splinx_format::base64_decode(s["pngBase64"].as_str().unwrap()).unwrap();
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (s["width"].as_u64().unwrap() as u32, s["height"].as_u64().unwrap() as u32));
        let r = app.run("script.timeline.review", json!({"compareTo": {"frame": 1}})).unwrap();
        assert_eq!(r["flicker"].as_array().unwrap().iter().map(|f| f["frame"].as_u64().unwrap()).collect::<Vec<_>>(), vec![4], "{r}");
        assert_eq!(r["check"]["issues"][0]["frames"], "2-3");
        assert!(r["compare"]["max"].as_u64().unwrap() > 100, "{r}");
        // The frame shown didn't change.
        assert_eq!(app.script.timeline.current + 1, app.run("script.status", json!({})).unwrap()["timeline"]["frame"].as_u64().unwrap() as usize);
    }
}
