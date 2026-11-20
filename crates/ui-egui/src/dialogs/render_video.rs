//! File → Render 3D Video…: the page with its 3D solids and scenes moving (turned round, their smoke drifting),
//! every frame ray traced into the Timeline and an MP4 (`threeD.renderVideo`).
//!
//! Fields: `seconds`, `fps`, `motion` (turn, drift, both), `resolution` (720p … 4k), `quality` (draft, good, scene:
//! the scenes' own samples), `gpu` and `blur` (motion blur of the keyframes: off, or the open shutter as a share of
//! the frame time, as `anim.export`'s `motionBlur`).

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::SplinxApp;
use crate::state::Dialog;
use crate::theme::Tokens;

/// The dialog kind of Render 3D Video.
pub const KIND: &str = "renderVideo";

pub(super) const SPEC: DialogSpec = DialogSpec { heading: |_| tl!("Render 3D Video").into(), body, confirm, min_width: 400.0, ..DialogSpec::FORM };

/// Whether any 3D effect in the document has smoke in its fog.
fn has_smoke(app: &SplinxApp) -> bool {
    let Some(doc) = app.session.active() else { return false };
    let mut any = false;
    doc.doc.walk(|n| {
        any |= n.appearance.effects.iter().any(|e| {
            e.visible && splinx_effects::is_three_d(&e.id) && e.params.pointer("/fog/smoke").and_then(Value::as_str).is_some_and(|s| s != "none")
        });
    });
    any
}

pub fn open(app: &mut SplinxApp) {
    // keyframes: their length and frame rate, nothing else moving
    let keys = app.session.active().and_then(|d| d.doc.animation.as_deref().filter(|a| !a.tracks.is_empty()).map(|a| (a.duration, a.fps)));
    let motion = if keys.is_some() {
        "keys"
    } else if has_smoke(app) {
        "drift"
    } else {
        "turn"
    };
    let (seconds, fps) = keys.unwrap_or((6.0, 24.0));
    app.ui.dialog = Some(Dialog::new(
        KIND,
        json!({"seconds": seconds, "fps": fps, "motion": motion, "resolution": "1080p", "quality": "scene", "gpu": true, "format": "mp4", "blur": "0"}),
    ));
}

/// The frame's size in pixels for the first artboard at `resolution`.
fn size(app: &SplinxApp, resolution: &str) -> (f64, f64) {
    let w = match resolution {
        "720p" => 1280.0,
        "1440p" => 2560.0,
        "4k" => 3840.0,
        _ => 1920.0,
    };
    let page = app.session.active().and_then(|d| d.doc.artboards.first().map(|a| (a.rect.width(), a.rect.height()))).unwrap_or((16.0, 9.0));
    (w, (w * page.1 / page.0.max(1.0)).round())
}

fn params(d: &Dialog) -> Value {
    let mut p = json!({
        "seconds": d.f64("seconds", 6.0).clamp(0.1, 600.0),
        "fps": d.f64("fps", 24.0).clamp(1.0, 120.0),
        "motion": d.str("motion"),
        "resolution": d.str("resolution"),
        "format": d.str("format"),
        "gpu": d.bool("gpu"),
    });
    // motion blur (keyframes only), off by default as in anim.export
    let blur: f64 = d.str("blur").parse().unwrap_or(0.0);
    if blur > 0.0 && d.str("motion") == "keys" {
        p["motionBlur"] = json!(blur);
    }
    match d.str("quality").as_str() {
        "draft" => p["samples"] = json!(64),
        "good" => p["samples"] = json!(256),
        _ => {}
    }
    p
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    egui::Grid::new("render-video").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        form::field(ui, d, "seconds", "Length (s):");
        form::field(ui, d, "fps", "Frames per second:");
    });
    ui.add_space(4.0);
    form::choice(
        ui,
        d,
        "motion",
        tl!("Motion:"),
        (124.0, 200.0),
        &[("keys", tl!("Keyframes (the Timeline)")), ("turn", tl!("Turn round")), ("drift", tl!("Smoke drifts")), ("both", tl!("Turn and drift"))],
    );
    form::choice(ui, d, "format", tl!("Format:"), (124.0, 200.0), &[("mp4", "MP4 (H.264)"), ("gif", "GIF"), ("webp", "Animated WebP")]);
    form::choice(
        ui,
        d,
        "resolution",
        tl!("Resolution:"),
        (124.0, 200.0),
        &[("720p", "720p (1280 px wide)"), ("1080p", "1080p (1920 px wide)"), ("1440p", "1440p (2560 px wide)"), ("4k", "4K (3840 px wide)")],
    );
    form::choice(
        ui,
        d,
        "quality",
        tl!("Quality:"),
        (124.0, 200.0),
        &[("draft", tl!("Draft (64 samples)")), ("good", tl!("Good (256 samples)")), ("scene", tl!("As set in each scene"))],
    );
    if d.str("motion") == "keys" {
        form::choice(
            ui,
            d,
            "blur",
            tl!("Motion blur:"),
            (124.0, 200.0),
            &[("0", tl!("Off")), ("0.25", tl!("Light (90° shutter)")), ("0.5", tl!("Film (180° shutter)")), ("1", tl!("Strong (360° shutter)"))],
        );
    }
    ui.add_space(4.0);
    form::check(ui, d, "gpu", "Render on the GPU (many times faster)");
    let frames = (d.f64("seconds", 6.0) * d.f64("fps", 24.0)).round().clamp(1.0, 1000.0);
    let (w, h) = size(app, &d.str("resolution"));
    ui.add_space(6.0);
    ui.label(egui::RichText::new(format!("{frames} frames of {w} × {h} px, the whole page, with its keyframes and the selected 3D objects' motion. The status bar shows the time left.")).color(t.text_dim));
    false
}

fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    app.run("threeD.renderVideo", params(d))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;
    use crate::state::Dialog;

    #[test]
    fn motion_blur_goes_to_the_render_for_keyframes_only() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 40, "width": 20, "height": 20})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1, "value": 150})).unwrap();
        super::open(&mut app);
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!((d.str("motion"), d.str("blur")), ("keys".into(), "0".into()), "keyframes, no blur by default");
        assert!(super::params(d).get("motionBlur").is_none());
        let mut d: Dialog = d.clone();
        d.fields.insert("blur".into(), json!("0.5"));
        assert_eq!(super::params(&d)["motionBlur"], json!(0.5));
        d.fields.insert("motion".into(), json!("turn"));
        assert!(super::params(&d).get("motionBlur").is_none(), "a 3D turn has no keyframes to blur");
    }
}
