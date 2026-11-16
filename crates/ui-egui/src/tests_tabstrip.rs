//! The document tab strip with more tabs than fit: it scrolls with the wheel and trackpad, the
//! current tab scrolls into view, and the overflow button lists every document.

use egui::{Event, Modifiers, MouseWheelUnit, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::SplinxApp;
use crate::tab_strip::{clamp, reveal, wheel_step};

const WIDTH: f32 = 900.0;

fn app_with_docs(n: usize, quiet: bool) -> SplinxApp {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
    app.ui.quiet_chrome = quiet;
    for _ in 0..n {
        app.run("file.new", json!({})).unwrap();
    }
    app
}

fn harness(app: SplinxApp) -> Harness<'static, SplinxApp> {
    let mut fonts = false;
    let mut h = Harness::builder().with_size(vec2(WIDTH, 700.0)).build_ui_state(
        move |ui, app: &mut SplinxApp| {
            if !fonts {
                // The UI fonts take effect from the next frame.
                crate::theme::install_fonts(ui.ctx());
                fonts = true;
                return;
            }
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| crate::chrome::doc_tabs(app, ui));
        },
        app,
    );
    h.run_steps(3);
    h
}

fn title(h: &Harness<'_, SplinxApp>, i: usize) -> String {
    h.state().session.documents()[i].title()
}

/// Tab `i`'s span in the strip's content, from the strip's own layout (the visible range is
/// `offset..offset + viewport`).
fn visible(h: &Harness<'_, SplinxApp>, i: usize) -> bool {
    let label = title(h, i);
    h.query_all_by_label(&label).any(|n| {
        let r = n.rect();
        let s = &h.state().ui.tab_strip;
        r.min.x >= s.left - 0.5 && r.max.x <= s.left + s.viewport + 0.5 && r.min.y < 48.0
    })
}

fn wheel(h: &mut Harness<'_, SplinxApp>, delta: egui::Vec2) {
    h.hover_at(pos2(300.0, 15.0));
    h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta, phase: TouchPhase::Move, modifiers: Modifiers::NONE });
    // The wheel's motion is smoothed over a few frames.
    h.run_steps(20);
}

#[test]
fn reveal_moves_as_little_as_needed() {
    // Already visible: no change.
    assert_eq!(reveal(100.0, 150.0, 250.0, 400.0, 20.0), 100.0);
    // Off to the right: its right end lands at the viewport's right, less the margin.
    assert_eq!(reveal(0.0, 900.0, 1000.0, 400.0, 20.0), 620.0);
    // Off to the left: its left end lands at the margin.
    assert_eq!(reveal(800.0, 300.0, 400.0, 400.0, 20.0), 280.0);
    // A tab wider than the view shows its start.
    assert_eq!(reveal(0.0, 500.0, 1000.0, 400.0, 20.0), 500.0);
    assert_eq!(clamp(-5.0, 1000.0, 400.0), 0.0);
    assert_eq!(clamp(900.0, 1000.0, 400.0), 600.0);
    assert_eq!(clamp(f32::NAN, 1000.0, 400.0), 0.0);
    assert_eq!(clamp(50.0, 300.0, 400.0), 0.0, "tabs that fit don't scroll");
    // Down the wheel or swipe left: later tabs; Shift+wheel arrives sideways.
    assert!(wheel_step(vec2(0.0, -40.0)) > 0.0);
    assert!(wheel_step(vec2(-40.0, 3.0)) > 0.0);
    assert!(wheel_step(vec2(40.0, 0.0)) < 0.0);
}

#[test]
fn many_tabs_overflow_and_the_newest_tab_shows() {
    for quiet in [false, true] {
        let mut h = harness(app_with_docs(30, quiet));
        let s = h.state().ui.tab_strip.clone();
        assert!(s.overflows(), "{s:?}");
        let min = if quiet { 84.0 } else { 120.0 };
        assert!(s.content >= 30.0 * min, "tabs keep their minimum width: {s:?}");
        // The newest document is the current one, at the far right.
        assert!((s.offset - (s.content - s.viewport)).abs() < 0.5, "{s:?}");
        assert!(visible(&h, 29));
        assert!(!visible(&h, 0));
        // Fewer documents fit without scrolling and without the overflow button.
        let mut few = harness(app_with_docs(2, quiet));
        assert!(!few.state().ui.tab_strip.overflows());
        assert_eq!(few.state().ui.tab_strip.offset, 0.0);
        assert!(few.query_by_label("All open documents (2)").is_none());
        few.run_steps(1);
        h.run_steps(1);
    }
}

#[test]
fn the_wheel_and_a_sideways_swipe_scroll_the_tabs() {
    let mut h = harness(app_with_docs(30, false));
    h.state_mut().run("document.activate", json!({"index": 0})).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().ui.tab_strip.offset, 0.0);
    assert!(visible(&h, 0));
    wheel(&mut h, vec2(0.0, -300.0));
    let after_wheel = h.state().ui.tab_strip.offset;
    assert!(after_wheel > 100.0, "{after_wheel}");
    // A trackpad's swipe to the left shows later tabs too, to the right earlier ones.
    wheel(&mut h, vec2(-200.0, 0.0));
    let after_swipe = h.state().ui.tab_strip.offset;
    assert!(after_swipe > after_wheel + 100.0, "{after_wheel} → {after_swipe}");
    wheel(&mut h, vec2(5000.0, 0.0));
    assert_eq!(h.state().ui.tab_strip.offset, 0.0, "scrolling stops at the first tab");
    // Scrolling leaves the current document alone, and doesn't bring it back into view.
    wheel(&mut h, vec2(0.0, -400.0));
    assert_eq!(h.state().session.active_index(), Some(0));
    assert!(!visible(&h, 0));
}

#[test]
fn the_chevrons_scroll_by_a_page() {
    let mut h = harness(app_with_docs(30, true));
    h.state_mut().run("document.activate", json!({"index": 0})).unwrap();
    h.run_steps(2);
    assert!(h.query_by_label("Scroll tabs left").is_none(), "nothing hidden on the left");
    h.get_by_label("Scroll tabs right").click();
    h.run_steps(2);
    let o = h.state().ui.tab_strip.offset;
    assert!(o > 300.0, "{o}");
    h.get_by_label("Scroll tabs left").click();
    h.run_steps(2);
    assert_eq!(h.state().ui.tab_strip.offset, 0.0);
}

#[test]
fn a_document_made_current_elsewhere_scrolls_into_view() {
    let mut h = harness(app_with_docs(30, false));
    // A script or the agent switching documents.
    h.state_mut().run("document.activate", json!({"index": 12})).unwrap();
    h.run_steps(2);
    assert!(visible(&h, 12));
    h.state_mut().run("document.activate", json!({"index": 2})).unwrap();
    h.run_steps(2);
    assert!(visible(&h, 2));
    // A new document opens at the far right.
    h.state_mut().run("file.new", json!({})).unwrap();
    h.run_steps(2);
    assert!(visible(&h, 30));
    // Closing documents never leaves the strip scrolled past its end.
    for _ in 0..28 {
        let i = h.state().session.active_index().unwrap();
        crate::unsaved::close(h.state_mut(), i).unwrap();
        h.run_steps(1);
    }
    h.run_steps(1);
    let s = h.state().ui.tab_strip.clone();
    assert!(!s.overflows() && s.offset == 0.0, "{s:?}");
}

#[test]
fn next_and_previous_document_wrap_and_stay_in_view() {
    assert_eq!(crate::shortcut_editor::command_for_key("Cmd+Alt+Right"), Some("window.nextDocument"));
    assert_eq!(crate::shortcut_editor::command_for_key("Cmd+Alt+Left"), Some("window.previousDocument"));
    let mut h = harness(app_with_docs(30, true));
    // From the last document, Next wraps to the first.
    assert_eq!(h.state_mut().run("window.nextDocument", json!({})).unwrap(), json!({"index": 0}));
    h.run_steps(2);
    assert!(visible(&h, 0));
    assert_eq!(h.state_mut().run("window.previousDocument", json!({})).unwrap(), json!({"index": 29}));
    h.run_steps(2);
    assert!(visible(&h, 29));
    // The keys, through the app's shortcut handling.
    let mut app = app_with_docs(3, true);
    let ctx = egui::Context::default();
    let press = |app: &mut SplinxApp, key| {
        let m = Modifiers::COMMAND | Modifiers::ALT;
        let events = vec![Event::ModifiersChanged(m), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }];
        let raw = egui::RawInput { events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| crate::shortcuts::handle(app, ui.ctx()));
        out.textures_delta.clear();
    };
    press(&mut app, egui::Key::ArrowLeft);
    assert_eq!(app.session.active_index(), Some(1));
    press(&mut app, egui::Key::ArrowRight);
    press(&mut app, egui::Key::ArrowRight);
    assert_eq!(app.session.active_index(), Some(0));
}

#[test]
fn the_overflow_menu_lists_every_document() {
    let mut h = harness(app_with_docs(30, false));
    // A document whose tab is scrolled out of sight (the list opens around the current one).
    let hidden = title(&h, 22);
    assert!(!visible(&h, 22));
    h.get_by_label("All open documents (30)").click();
    // The list opens scrolled to the current document.
    h.run_steps(5);
    // Every document is listed, the current one selected.
    for i in [0, 22, 29] {
        assert!(h.query_all_by_label(&title(&h, i)).count() >= 1, "{i}");
    }
    // Choosing one makes it current, closes the list and scrolls its tab into view.
    h.get_by_label(&hidden).click();
    h.run_steps(3);
    assert_eq!(h.state().session.active_index(), Some(22));
    assert!(h.query_by_label(&format!("Close {}", title(&h, 29))).is_none(), "the list closed");
    assert!(visible(&h, 22));
    // Its × closes a document and leaves the list open.
    h.get_by_label("All open documents (30)").click();
    // The list opens scrolled to the current document.
    h.run_steps(5);
    let gone = title(&h, 28);
    let close = format!("Close {gone}");
    h.get_by_label(&close).click();
    h.run_steps(2);
    assert_eq!(h.state().session.documents().len(), 29);
    assert!(h.state().session.documents().iter().all(|d| d.title() != gone));
    assert!(h.query_by_label("All open documents (29)").is_some());
    assert!(h.query_by_label(&format!("Close {}", title(&h, 0))).is_some(), "the list stays open");
}

/// User Interface › Large Tabs: a taller tab strip.
#[test]
fn large_tabs_make_the_tab_strip_taller() {
    let height = |large: bool| {
        let mut app = app_with_docs(2, false);
        app.session.prefs.large_tabs = large;
        let h = harness(app);
        let label = title(&h, 0);
        h.query_all_by_label(&label).map(|n| n.rect().height()).fold(0.0f32, f32::max)
    };
    let (small, large) = (height(false), height(true));
    assert!(small > 0.0 && (large - small - crate::tab_strip::LARGE_EXTRA).abs() < 0.5, "{small} → {large}");
}
