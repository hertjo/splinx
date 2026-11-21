//! Sound on the Timeline: the document's narration, sound effects and music under the keyframe rows, on the same time
//! axis, heard while the Timeline plays and while its playhead is dragged.
//!
//! The sounds are the narration's ([`crate::narration::Assembly`]): the same clips, mix, ducking and loudness target
//! as the tracks view and the export, so what plays here is what the video will carry. While a document without a
//! script timeline plays on the Timeline, **the audio is the clock**: each frame shows the animation at the
//! transport's position (the sample being heard), so a slow frame drops a frame of the picture, never a sample. Past
//! the sound's end, or with no output, the Timeline runs on the wall clock from the last position heard.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use splinx_audio::mix::Track;

use crate::SplinxApp;
use crate::narration::Source;
use crate::theme::Tokens;

/// A sound lane's height.
pub const LANE: f32 = 26.0;

/// Does the Timeline play sound now: the narration belongs to the active document (no script timeline holds it)
/// and it has clips?
pub fn audible(app: &SplinxApp) -> bool {
    !app.script.timeline.ready()
        && !app.narration.asm.clips.is_empty()
        && crate::narration::assemble::doc_uid(app) == app.session.active().map(|d| d.uid)
}

/// The tracks with clips, in lane order (narration, sound, music).
pub fn lanes(app: &SplinxApp) -> Vec<Track> {
    if !audible(app) {
        return vec![];
    }
    Track::ALL.iter().copied().filter(|tr| app.narration.asm.clips.iter().any(|c| c.track == *tr)).collect()
}

/// Start the sound at `t` seconds with the Timeline (none to play: nothing happens).
pub fn start(app: &mut SplinxApp, t: f64) {
    if !audible(app) {
        return;
    }
    let asm = app.narration.asm.clone();
    let open = app.services.open_audio.as_mut();
    let tr = app.narration.audio.ensure_output(open);
    tr.set_loop(None);
    tr.set_speed(1.0);
    app.narration.audio.update_program(&asm);
    tr.play_from(t.max(0.0));
    app.narration.audio.take_ended();
    app.narration.audio.driving = true;
    app.narration.audio.keyframes = true;
}

/// Stop the sound the Timeline started.
pub fn stop(app: &mut SplinxApp) {
    if !app.narration.audio.keyframes {
        return;
    }
    if let Some(tr) = &app.narration.audio.transport {
        tr.pause();
    }
    app.narration.audio.driving = false;
    app.narration.audio.keyframes = false;
}

/// The playhead moved to `t`: playing, the sound goes there too; dragged while paused (`scrub`), a short snippet of
/// the sound there plays.
pub fn seek(app: &mut SplinxApp, t: f64, scrub: bool) {
    if app.narration.audio.keyframes {
        if let Some(tr) = &app.narration.audio.transport {
            tr.seek(t.max(0.0));
        }
    } else if scrub && audible(app) {
        let asm = app.narration.asm.clone();
        let open = app.services.open_audio.as_mut();
        let tr = app.narration.audio.ensure_output(open);
        app.narration.audio.update_program(&asm);
        tr.scrub(t.max(0.0));
    }
}

/// While the Timeline plays with sound: the position being heard (seconds), when the sound still plays.
pub fn position(app: &mut SplinxApp, now: f64) -> Option<f64> {
    if !app.narration.audio.keyframes {
        return None;
    }
    app.narration.audio.pump(now);
    let tr = app.narration.audio.transport.as_ref()?;
    if !tr.playing() {
        // the sound ended before the animation: the wall clock carries on from here
        app.narration.audio.driving = false;
        return None;
    }
    Some(tr.position(now))
}

/// The lanes under the rows, from `top`: each track's clips as blocks with their waveforms, on the rows' time axis
/// (`x_of`); a click on a lane moves the playhead there. Returns the time clicked.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    app: &mut SplinxApp,
    ui: &mut Ui,
    full: Rect,
    area: Rect,
    top: f32,
    x_of: &dyn Fn(f64) -> f32,
    t_of: &dyn Fn(f32) -> f64,
) -> Option<f64> {
    let tracks = lanes(app);
    if tracks.is_empty() {
        return None;
    }
    let tk = Tokens::get(ui.ctx());
    let asm = app.narration.asm.clone();
    let painter = ui.painter_at(full);
    let zoom = f64::from(x_of(1.0) - x_of(0.0)).max(1e-6);
    let mut clicked = None;
    for (i, track) in tracks.iter().enumerate() {
        let lane = Rect::from_min_size(pos2(full.left(), top + LANE * i as f32), vec2(full.width(), LANE));
        let tint = crate::narration::tracks::color(&tk, *track);
        painter.line_segment([lane.left_top(), lane.right_top()], Stroke::new(1.0, tk.border));
        painter.rect_filled(Rect::from_min_size(pos2(full.left() + 10.0, lane.center().y - 4.0), vec2(8.0, 8.0)), CornerRadius::same(2), tint);
        let name = match track {
            Track::Narration => tl!("Narration"),
            Track::Sound => tl!("Sound"),
            Track::Music => tl!("Music"),
        };
        painter.text(pos2(full.left() + 24.0, lane.center().y), Align2::LEFT_CENTER, name, FontId::proportional(11.0), tk.text_dim);
        let strip = Rect::from_min_max(pos2(area.left(), lane.top() + 3.0), pos2(area.right(), lane.bottom() - 3.0));
        let resp = ui.interact(strip, ui.id().with(("sound-lane", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("sound lane {name}")));
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            clicked = Some(t_of(p.x));
        }
        let lp = painter.with_clip_rect(strip);
        for c in asm.clips.iter().filter(|c| c.track == *track) {
            let r = Rect::from_min_max(pos2(x_of(c.start), strip.top()), pos2(x_of(c.end).max(x_of(c.start) + 2.0), strip.bottom()));
            let alpha = if tk.dark { 0.20 } else { 0.12 };
            lp.rect_filled(r, CornerRadius::same(3), tint.gamma_multiply(alpha));
            lp.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.0, tint.gamma_multiply(0.55)), StrokeKind::Inside);
            let visible = r.intersect(strip);
            if let Some(key) = c.key(app.narration.audio.rate())
                && let Some(l) = app.narration.audio.load(&key)
            {
                crate::narration::tracks::waveform(ui, &lp, &visible, r.shrink2(vec2(1.0, 2.0)), r, c, &l, tint, zoom, &tk);
            }
            if r.width() > 40.0 {
                let label = c.label.replace('\n', " ");
                let g = lp.layout_no_wrap(label, FontId::proportional(9.5), tk.text);
                let lr = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 1.0), vec2(g.size().x + 4.0, g.size().y));
                lp.with_clip_rect(r.shrink(1.0).intersect(strip)).rect_filled(lr, CornerRadius::same(2), tk.panel.gamma_multiply(0.8));
                lp.with_clip_rect(r.shrink(1.0).intersect(strip)).galley(pos2(r.left() + 6.0, r.top() + 1.0), g, tk.text);
            }
            if matches!(c.source, Source::Line(_)) && c.status != crate::narration::Status::Made {
                lp.line_segment([pos2(r.left() + 3.0, r.center().y), pos2(r.right() - 3.0, r.center().y)], Stroke::new(1.0, Color32::GRAY));
            }
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_audio::mix::Track;
    use splinx_engine::Session;

    use crate::SplinxApp;
    use crate::narration::tests::settle;

    /// A keyed square and a chime at 1 s on the document's narration.
    fn app() -> SplinxApp {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 4, "value": 100})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
        crate::narration::run(&mut app, "narration.effect.add", json!({"sound": "builtin:chime", "start": 1.0})).unwrap();
        settle(&mut app);
        app
    }

    #[test]
    fn the_timeline_plays_the_documents_sound_and_follows_its_clock() {
        let mut app = app();
        assert_eq!(super::lanes(&app), vec![Track::Sound]);
        let s = app.run("timeline.status", json!({})).unwrap();
        assert_eq!(s["sound"], json!(["sound"]));
        app.run("timeline.seek", json!({"t": 0.5})).unwrap();
        app.run("timeline.play", json!({"on": true})).unwrap();
        assert!(app.narration.audio.keyframes && app.narration.audio.driving);
        let tr = app.narration.audio.transport.clone().unwrap();
        assert!(tr.playing() && (tr.position(0.0) - 0.5).abs() < 1e-9, "the sound starts at the playhead");
        // 0.75 s of sound heard: the playhead is where the sound is, whatever the wall clock says
        let now = crate::now_ms() + 60_000.0;
        let at0 = tr.position(0.0);
        app.narration.audio.take(36_000 - ((at0 - 0.5) * 48_000.0).round() as usize, now).unwrap();
        app.narration.audio.take(0, now).unwrap();
        let heard = tr.position(now);
        super::position(&mut app, now).unwrap();
        crate::timeline::tick(&mut app, &egui::Context::default());
        assert!((app.timeline.t - heard).abs() < 0.05 && (heard - 1.25).abs() < 1e-3, "{} {heard}", app.timeline.t);
        assert_eq!(app.run("timeline.status", json!({})).unwrap()["audioClock"], json!(true));
        // seeking moves the sound too; pausing stops it
        app.run("timeline.seek", json!({"t": 2.0})).unwrap();
        assert!((tr.position(0.0) - 2.0).abs() < 1e-9);
        app.run("timeline.play", json!({"on": false})).unwrap();
        assert!(!tr.playing() && !app.narration.audio.keyframes && !app.narration.audio.driving);
    }

    /// A native export from the app carries the mix the Timeline plays, written for it and removed after.
    #[test]
    fn a_native_export_carries_the_apps_mix() {
        if std::process::Command::new("ffprobe").arg("-version").output().is_err() {
            return;
        }
        let mut app = app();
        let out = std::env::temp_dir().join(format!("splinx-app-export-{}.mp4", std::process::id()));
        let r = app.run("anim.export", json!({"path": out.to_str().unwrap(), "scale": 0.5, "fps": 10})).unwrap();
        assert_eq!(r["audio"]["source"], "narration", "{r}");
        let probe = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"])
            .arg(&out)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&probe.stdout).split_whitespace().collect::<Vec<_>>(), ["video", "audio"]);
        let silent = app.run("anim.export", json!({"path": out.to_str().unwrap(), "scale": 0.5, "fps": 10, "audio": false})).unwrap();
        assert!(silent["audio"].is_null());
        let _ = std::fs::remove_file(&out);
    }

    /// A sound on a marker sits on the Sound lane where the marker is, and moves when the marker is dragged.
    #[test]
    fn a_sound_on_a_marker_moves_on_the_lane_with_it() {
        let mut app = app();
        app.run("anim.marker.set", json!({"name": "pop", "t": 2.0})).unwrap();
        let id = app.run("anim.sound", json!({"sound": "click", "at": "pop", "offset": 0.1})).unwrap()["id"].as_u64().unwrap();
        settle(&mut app);
        let start = |app: &SplinxApp| app.narration.asm.clip(crate::narration::Source::Effect(id)).unwrap().start;
        assert!((start(&app) - 2.1).abs() < 1e-9);
        app.run("anim.marker.set", json!({"name": "pop", "t": 3.0})).unwrap();
        settle(&mut app);
        assert!((start(&app) - 3.1).abs() < 1e-9, "{}", start(&app));
    }

    #[test]
    fn without_sound_or_with_a_script_timeline_the_timeline_stays_silent() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        settle(&mut app);
        assert!(super::lanes(&app).is_empty());
        app.run("timeline.play", json!({"on": true})).unwrap();
        assert!(!app.narration.audio.keyframes, "nothing to hear");
    }

    #[test]
    fn the_sound_lanes_draw_under_the_rows_and_a_click_moves_the_playhead() {
        use egui_kittest::kittest::Queryable;
        let mut app = app();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(900.0, 260.0)).build_ui_state(
            |ui, app: &mut SplinxApp| crate::timeline::show(app, ui),
            app,
        );
        h.run_steps(3);
        let lane = h.get_by_label("sound lane Sound");
        // a click in the middle of the lane of a 4 s timeline goes to 2 s
        lane.click();
        h.run_steps(2);
        assert!((h.state().timeline.t - 2.0).abs() < 0.05, "{}", h.state().timeline.t);
    }
}
