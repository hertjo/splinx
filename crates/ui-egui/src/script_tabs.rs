//! A second Python buffer, requested by script.open with tab: true.
//! Move the entire runtime between slots so changing tabs never reruns code
//! or discards an edit, a recorded timeline or a visual comparison.
use crate::script::{Runtime, ScriptState};
use crate::{SplinxApp, icons, theme};
use egui::{Pos2, Rect, Sense, Ui, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The two source buffers persist just like the original single editor.
/// Recordings, output and view state live only for this session.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Partner {
    state: ScriptState,
    second_active: bool,
}

#[derive(Default)]
pub(crate) struct Pair {
    pub doc: Option<u64>,
    other: Option<Box<Buffer>>,
}

#[derive(Default)]
struct Buffer {
    runtime: Runtime,
    view: crate::narration::View,
    doc: Option<u64>,
    resume: bool,
}

pub(crate) fn active(app: &SplinxApp) -> usize {
    usize::from(app.ui.script_partner.as_ref().is_some_and(|b| b.second_active))
}

pub(crate) fn available(app: &SplinxApp) -> bool {
    !app.script.running()
        && !app.script.waiting()
        && app.script.confirm.is_none()
        && app.script.export.job.is_none()
        && !app.script.params.throttle.pending
        && app.script.present.is_none()
}

pub(crate) fn status(app: &SplinxApp) -> Value {
    let entry = |state: &ScriptState, doc: Option<u64>| json!({"name":state.name(), "path":state.path, "dirty":state.dirty, "doc":doc});
    let mut tabs = vec![entry(&app.ui.script, app.script_tabs.doc)];
    if let Some(b) = &app.ui.script_partner {
        let doc = app.script_tabs.other.as_ref().and_then(|other| other.doc);
        tabs.insert(1 - active(app), entry(&b.state, doc));
    }
    json!({"active":active(app), "tabs":tabs, "available":available(app)})
}

pub(crate) fn is_partner(app: &SplinxApp, path: &str) -> bool {
    app.ui.script_partner.as_ref().and_then(|b| b.state.path.as_deref()) == Some(path)
}

pub(crate) fn open(app: &mut SplinxApp, path: String) -> Result<Value, String> {
    if app.ui.script.path.as_ref() == Some(&path) {
        return Ok(status(app));
    }
    if is_partner(app, &path) {
        return switch(app, 1 - active(app));
    }
    if app.ui.script_partner.is_some() {
        return Err("Both script tabs are open. Close one or open the file in the current tab.".into());
    }
    if !available(app) {
        return Err("Finish the current run or dialog before opening a second script.".into());
    }
    let text = crate::script::read_text(app, &path)?;
    let state = ScriptState { path: Some(path), text, wrap: app.ui.script.wrap, output_height: app.ui.script.output_height, ..Default::default() };
    let mut next = Box::<Buffer>::default();
    next.view.height = app.narration.view.height;
    next.runtime.goto = Some((1, false));
    app.ui.script_partner = Some(Box::new(Partner { state, second_active: false }));
    app.script_tabs.other = Some(next);
    switch(app, 1)
}

pub(crate) fn close(app: &mut SplinxApp) -> Result<Value, String> {
    if app.ui.script_partner.is_none() {
        return Err("There is only one script tab".into());
    }
    switch(app, 1 - active(app))?;
    app.ui.script_partner = None;
    app.script_tabs.other = None;
    Ok(status(app))
}

pub(crate) fn switch(app: &mut SplinxApp, index: usize) -> Result<Value, String> {
    if index == active(app) {
        return Ok(status(app));
    }
    if index > 1 || app.ui.script_partner.is_none() {
        return Err("No script at that tab index".into());
    }
    if !available(app) {
        return Err("Wait for the run to finish or stop it before changing scripts.".into());
    }
    let was_playing = app.script.timeline.playing.is_some();
    if was_playing {
        app.run("script.timeline.play", json!({"on":false}))?;
    }
    let Some(saved) = app.ui.script_partner.as_mut() else { return Err("No second script".into()) };
    let other = app.script_tabs.other.get_or_insert_with(Box::default);
    std::mem::swap(&mut app.ui.script, &mut saved.state);
    std::mem::swap(&mut app.script, &mut other.runtime);
    std::mem::swap(&mut app.narration.view, &mut other.view);
    std::mem::swap(&mut app.script_tabs.doc, &mut other.doc);
    let resume = std::mem::replace(&mut other.resume, was_playing);
    saved.second_active = index == 1;
    app.script.focused = false;
    app.script.source.hovered = None;
    app.narration.view.fit = true;
    if let Some(uid) = app.script_tabs.doc
        && let Some(idx) = app.session.documents().iter().position(|d| d.uid == uid)
    {
        if app.session.active().is_none_or(|d| d.uid != uid) {
            app.run("document.activate", json!({"index":idx}))?;
        }
        if resume && app.script.timeline.doc == Some(uid) {
            app.run("script.timeline.play", json!({"on":true}))?;
        }
    }
    Ok(status(app))
}

/// Follow manual changes to a paired document, including the canvas tab strip.
pub(crate) fn follow(app: &mut SplinxApp) {
    let Some(other) = app.script_tabs.other.as_ref() else { return };
    if other.doc.is_some()
        && app.script_tabs.doc.is_some()
        && app.script_tabs.doc != other.doc
        && app.session.active().map(|d| d.uid) == other.doc
        && available(app)
    {
        let index = 1 - active(app);
        if let Err(error) = app.run("script.switch", json!({"index":index})) {
            app.status(error);
        }
    }
}

/// The regular single-script layout is unchanged until a second file is opened.
pub(crate) fn show(app: &mut SplinxApp, ui: &mut Ui, mut area: Rect) -> Rect {
    let Some(saved) = app.ui.script_partner.as_ref() else { return area };
    if area.height() < 110.0 {
        return area;
    }
    let mut selected = None;
    let tokens = theme::Tokens::get(ui.ctx());
    let can_switch = available(app);
    let strip = Rect::from_min_size(area.min, vec2(area.width(), 32.0));
    ui.painter().rect_filled(strip, 0., tokens.tab_strip);
    for index in 0..2 {
        let current = active(app) == index;
        let state = if current { &app.ui.script } else { &saved.state };
        let recorded = if current {
            app.script.timeline.doc.is_some()
        } else {
            app.script_tabs.other.as_ref().is_some_and(|b| b.runtime.timeline.doc.is_some())
        };
        let width = strip.width() / 2.;
        let rect = Rect::from_min_size(strip.min + vec2(index as f32 * width, 0.), vec2(width, strip.height()));
        let resp = ui.interact(rect, ui.id().with(("script-tab", index)), Sense::click());
        let name = state.name();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, can_switch, current, name.as_str()));
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if current || (can_switch && resp.hovered()) {
            p.rect_filled(rect, 0., if current { tokens.panel } else { tokens.hover });
        }
        let fg = if current { tokens.text_strong } else { tokens.text_dim };
        let title = name.strip_suffix(".py").unwrap_or(&name);
        let mid = rect.center();
        let label = p.layout_no_wrap(title.to_owned(), theme::semibold(13.0), fg);
        let left = (mid.x - (label.size().x + 22.) / 2.).max(rect.left() + 7.);
        let icon = if recorded { "dt-play" } else { "sx-fx" };
        icons::paint(ui, icon, Rect::from_center_size(Pos2::new(left + 7., mid.y), vec2(14., 14.)), if current { tokens.accent } else { fg });
        p.galley(Pos2::new(left + 22., mid.y - label.size().y / 2.), label, fg);
        if state.dirty {
            p.circle_filled(rect.right_center() - vec2(13., 0.), 3.3, tokens.accent);
        }
        if current {
            p.rect_filled(Rect::from_min_size(rect.left_bottom() - vec2(0., 2.), vec2(width, 2.)), 0., tokens.accent);
        } else if resp.clicked() && can_switch {
            selected = Some(index);
        }
        let tip = if !current && !can_switch {
            "Finish the current run or dialog to switch scripts".to_string()
        } else {
            state.path.clone().unwrap_or(name)
        };
        resp.on_hover_text(tip);
    }
    if let Some(index) = selected {
        crate::menus::invoke(app, "script.switch", json!({"index":index}));
        ui.ctx().request_repaint();
    }
    area.min.y = strip.bottom();
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_engine::Session;
    #[test]
    fn tabs_keep_edits_and_timelines_separate() {
        let mut app = SplinxApp::new(Session::new(), crate::Services::default());
        app.services.read = Some(Box::new(|p| Ok(p.as_bytes().to_vec())));
        app.run("script.open", json!({"path":"Animated.py"})).unwrap();
        app.run("script.setText", json!({"text":"edited animation"})).unwrap();
        app.script.timeline.name = "recorded".to_owned();
        app.run("script.open", json!({"path":"Static.py","tab":true})).unwrap();
        assert_eq!(app.ui.script.text, "Static.py");
        assert!(app.script.timeline.name.is_empty());
        app.run("script.setText", json!({"text":"k = 5"})).unwrap();
        app.run("script.switch", json!({"index":0})).unwrap();
        assert_eq!(app.ui.script.text, "edited animation");
        assert!(app.ui.script.dirty);
        assert_eq!(app.script.timeline.name, "recorded");
        assert!(app.run("script.switch", json!({"index":42})).is_err());
        assert!(app.run("script.open", json!({"path":"Another.py","tab":true})).is_err());
        app.run("script.switch", json!({"index":1})).unwrap();
        assert_eq!(app.ui.script.text, "k = 5");
        assert!(app.ui.script.dirty);
    }

    #[test]
    fn opening_and_closing_respect_both_unsaved_buffers() {
        let mut app = SplinxApp::new(Session::new(), crate::Services::default());
        app.services.read = Some(Box::new(|p| if p == "bad.py" { Err("missing".into()) } else { Ok(p.as_bytes().to_vec()) }));
        app.run("script.open", json!({"path":"first.py"})).unwrap();
        app.run("script.setText", json!({"text":"first edit"})).unwrap();
        assert!(app.run("script.open", json!({"path":"bad.py","tab":true})).is_err());
        assert_eq!(app.run("script.tabs", json!({})).unwrap()["tabs"].as_array().unwrap().len(), 1);
        app.services.pick_open = Some(Box::new(|_| Some("second.py".to_string())));
        app.run("script.open", json!({"tab":true})).unwrap();
        assert_eq!(active(&app), 1);
        app.run("script.setText", json!({"text":"second edit"})).unwrap();
        let saved = serde_json::to_vec(&app.ui).unwrap();
        let mut restored = SplinxApp::new(Session::new(), crate::Services::default());
        restored.ui = serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored.ui.script.text, "second edit");
        assert!(restored.run("script.closeTab", json!({})).unwrap()["confirm"].is_string());
        assert!(restored.run("script.switch", json!({"index":0})).is_err());
        restored.run("script.closeTab", json!({"discard":true})).unwrap();
        assert_eq!(restored.ui.script.text, "first edit");
        assert!(restored.ui.script.dirty);
        assert!(restored.ui.script_partner.is_none());
    }

    #[test]
    fn paired_figures_switch_in_either_direction() {
        let mut app = SplinxApp::new(Session::new(), crate::Services::default());
        app.services.read = Some(Box::new(|_| Ok(b"pass".to_vec())));
        app.run("file.new", json!({"name":"A"})).unwrap();
        let a = app.session.active().unwrap().uid;
        app.script_tabs.doc = Some(a);
        app.run("script.open", json!({"path":"B.py","tab":true})).unwrap();
        app.run("file.new", json!({"name":"B"})).unwrap();
        let b = app.session.active().unwrap().uid;
        app.script_tabs.doc = Some(b);
        app.run("script.switch", json!({"index":0})).unwrap();
        assert_eq!(app.session.active().unwrap().uid, a);
        let index = app.session.documents().iter().position(|d| d.uid == b).unwrap();
        app.run("document.activate", json!({"index":index})).unwrap();
        follow(&mut app);
        assert_eq!(active(&app), 1);
        assert_eq!(app.ui.script.name(), "B.py");
    }
}
