//! File → Render Queue…: several outputs of the animation, each from a render preset (1080p, vertical, GIF, Lottie,
//! a PNG sequence with alpha …), queued and rendered one after another (`anim.queue.*`).

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::SplinxApp;
use crate::state::Dialog;
use crate::theme::Tokens;

/// The dialog kind of the render queue.
pub const KIND: &str = "renderQueue";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Render Queue").into(),
    body,
    confirm,
    ok: Some("Render"),
    min_width: 520.0,
    max_width: Some(620.0),
    ..DialogSpec::FORM
};

/// The document's name for file names (else "animation").
fn stem(app: &SplinxApp) -> String {
    app.session
        .active()
        .and_then(|d| d.path.as_ref().and_then(|p| std::path::Path::new(p).file_stem()).map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "animation".into())
}

pub fn open(app: &mut SplinxApp) {
    // shown with ~ for the home folder (the engine expands it)
    let desktop = crate::script_export::desktop();
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    let shown = match desktop.strip_prefix(&home) {
        Some(rest) if !home.is_empty() => format!("~{rest}"),
        _ => desktop,
    };
    let path = format!("{shown}/{}-1080p", stem(app));
    app.ui.dialog = Some(Dialog::new(KIND, json!({"preset": "1080p", "path": path})));
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let presets = app.run("anim.queue.presets", json!({})).ok().and_then(|v| v["presets"].as_array().cloned()).unwrap_or_default();
    let options: Vec<(String, String)> = presets
        .iter()
        .filter_map(|p| Some((p["name"].as_str()?.to_string(), format!("{} — {}", p["name"].as_str()?, p["about"].as_str().unwrap_or("")))))
        .collect();
    let refs: Vec<(&str, &str)> = options.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let before = d.str("preset");
    form::choice(ui, d, "preset", tl!("Preset:"), (90.0, 400.0), &refs);
    // a new preset renames the file to match, unless it was typed
    let now = d.str("preset");
    if now != before {
        let p = d.str("path");
        if let Some(rest) = p.strip_suffix(&format!("-{before}")) {
            d.fields.insert("path".into(), json!(format!("{rest}-{now}")));
        }
    }
    egui::Grid::new("render-queue-path").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        form::field_w(ui, d, "path", "Save to:", 400.0);
    });
    ui.horizontal(|ui| {
        ui.add_space(90.0);
        if ui.button(tl!("Add to Queue")).on_hover_text(tl!("Queue this output; the file extension follows the preset")).clicked() {
            let _ = app.run("anim.queue.add", json!({"preset": now, "path": d.str("path")}));
        }
    });
    ui.add_space(8.0);
    ui.separator();
    let listed = app.run("anim.queue.list", json!({})).unwrap_or_default();
    let items = listed["items"].as_array().cloned().unwrap_or_default();
    let running = listed["running"] == true;
    if running {
        // the queue renders on its own thread: follow its progress
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    if items.is_empty() {
        ui.label(egui::RichText::new(tl!("Nothing queued yet: choose a preset and add it.")).color(t.text_dim));
    }
    let mut remove: Option<u64> = None;
    egui::Grid::new("render-queue-items").num_columns(4).spacing([14.0, 6.0]).show(ui, |ui| {
        for it in &items {
            ui.label(egui::RichText::new(it["preset"].as_str().unwrap_or("")).strong());
            let path = it["path"].as_str().unwrap_or("");
            let name = std::path::Path::new(path).file_name().map_or(path.to_string(), |n| n.to_string_lossy().into_owned());
            ui.label(name).on_hover_text(path);
            if it["status"] == "rendering" {
                let (k, n) = (it["frame"].as_u64().unwrap_or(0), it["frames"].as_u64().unwrap_or(0));
                let share = if n > 0 { k as f32 / n as f32 } else { 0.0 };
                ui.add(egui::ProgressBar::new(share).desired_width(150.0).text(format!("{k} / {n}")));
            } else {
                let (text, col) = match it["status"].as_str() {
                    Some("done") => {
                        (format!("done · {} frames", it["result"]["frames"].as_u64().unwrap_or(0)), egui::Color32::from_rgb(0x2B, 0x8A, 0x3E))
                    }
                    Some("failed") => (tl!("failed").to_string(), t.error),
                    Some("cancelled") => (tl!("cancelled").to_string(), t.text_dim),
                    _ => (tl!("waiting").to_string(), t.text_dim),
                };
                let st = ui.label(egui::RichText::new(text).color(col));
                if let Some(e) = it["error"].as_str() {
                    st.on_hover_text(e);
                }
            }
            let id = it["id"].as_u64().unwrap_or(0);
            let b = ui.add_enabled(!running, egui::Button::new("✕").small()).on_hover_text(tl!("Take it off the queue"));
            b.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("remove output {id}")));
            if b.clicked() {
                remove = Some(id);
            }
            ui.end_row();
        }
    });
    if let Some(id) = remove {
        let _ = app.run("anim.queue.remove", json!({"id": id}));
    }
    let waiting = items.iter().filter(|i| i["status"] == "waiting").count();
    ui.add_space(4.0);
    if running {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Rendering · {waiting} waiting · you can keep working")).color(t.text_dim));
            if ui.button(tl!("Cancel Rendering")).on_hover_text(tl!("Stop the output being rendered; the rest stay queued")).clicked() {
                let _ = app.run("anim.queue.cancel", json!({}));
            }
        });
    } else {
        ui.label(egui::RichText::new(format!("{waiting} waiting · Render renders them one after another")).color(t.text_dim));
    }
    false
}

fn confirm(app: &mut SplinxApp, _d: &Dialog) -> Result<Value, String> {
    // on the queue's own thread: the dialog stays open, showing each output's progress and result
    app.run("anim.queue.run", json!({"background": true}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    /// Add to Queue in the dialog queues the chosen preset; Render renders it.
    #[test]
    fn the_dialog_queues_and_renders() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 160, "height": 90})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0.3, "value": 100})).unwrap();
        let dir = std::env::temp_dir().join(format!("sx-rq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::open(&mut app);
        let d = app.ui.dialog.as_mut().unwrap();
        d.fields.insert("preset".into(), json!("lottie"));
        d.fields.insert("path".into(), json!(dir.join("web").to_string_lossy()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Add to Queue").click();
        h.run_steps(3);
        let items = h.state_mut().run("anim.queue.list", json!({})).unwrap();
        assert_eq!(items["items"][0]["preset"], "lottie", "{items}");
        h.get_by_label("Render").click();
        h.run_steps(3);
        // the queue renders on its own thread; the dialog follows it
        let l = settle(&mut h);
        assert_eq!(l["items"][0]["status"], "done", "{l}");
        h.run_steps(2);
        assert!(dir.join("web.json").exists(), "rendered");
        assert!(h.query_by_label("Cancel Rendering").is_none(), "done: no Cancel");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Runs UI frames until the background run is over and the first item has a final status (at most 30 s) → the
    /// last listing.
    fn settle(h: &mut egui_kittest::Harness<'_, SplinxApp>) -> serde_json::Value {
        let t0 = std::time::Instant::now();
        loop {
            h.run_steps(1);
            let l = h.state_mut().run("anim.queue.list", json!({})).unwrap();
            let fin = !matches!(l["items"][0]["status"].as_str(), Some("waiting" | "rendering"));
            if (l.get("running").is_none() && fin) || t0.elapsed().as_secs() >= 30 {
                return l;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Render returns at once: the UI keeps running while the queue renders, the item shows its progress, and
    /// Cancel Rendering stops it.
    #[test]
    fn rendering_runs_in_the_background_and_cancels() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 160, "height": 90})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 30, "value": 100})).unwrap();
        app.run("anim.settings", json!({"duration": 30, "fps": 60})).unwrap();
        let dir = std::env::temp_dir().join(format!("sx-rq-bg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::open(&mut app);
        let d = app.ui.dialog.as_mut().unwrap();
        d.fields.insert("preset".into(), json!("pngAlpha"));
        d.fields.insert("path".into(), json!(dir.join("seq").to_string_lossy()));
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Add to Queue").click();
        h.run_steps(3);
        let t0 = std::time::Instant::now();
        h.get_by_label("Render").click();
        h.run_steps(3);
        assert!(t0.elapsed().as_secs_f64() < 5.0, "the UI isn't held up by 1801 frames");
        assert!(h.query_by_label("Cancel Rendering").is_some(), "rendering: Cancel shows");
        // a pointer click, as a person makes it (the dialog repaints with the progress meanwhile)
        let at = h.get_by_label("Cancel Rendering").rect().center();
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(1);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(1);
        }
        h.run_steps(2);
        let l = settle(&mut h);
        assert_eq!(l["items"][0]["status"], "cancelled", "{l}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
