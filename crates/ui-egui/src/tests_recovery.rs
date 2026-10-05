//! Data Recovery in the app: the timer (driven by a fake clock), copies written in the background,
//! the Recover Documents dialog at launch, closing and quitting leaving no copies behind, and the
//! clean-up of stale copies once the startup question is answered.

use std::sync::Arc;

use serde_json::json;
use splinx_engine::Session;
use splinx_engine::cmd::recovery::{MemoryStore, RecoveryStore};

use crate::{Services, SplinxApp, background, dialogs, recovery, theme};

/// An app keeping its copies in `store`, with a modified document.
fn app_with(store: &Arc<MemoryStore>, services: Services) -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..services });
    app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 20})).unwrap();
    app
}

fn copies(store: &MemoryStore) -> usize {
    store.list().unwrap().iter().filter(|n| n.ends_with(".splinx")).count()
}

/// One headless frame of the dialog layer.
fn frame(app: &mut SplinxApp) {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| dialogs::show(app, ui.ctx()));
    out.textures_delta.clear();
}

#[test]
fn the_timer_writes_modified_documents_every_interval() {
    let store = Arc::new(MemoryStore::default());
    let mut app = app_with(&store, Services::default());
    app.session.prefs.autosave_interval = 2;
    // The first tick starts the clock; nothing before the interval has passed.
    assert_eq!(recovery::tick(&mut app, 10.0), 0);
    assert_eq!(recovery::tick(&mut app, 129.0), 0);
    assert_eq!(copies(&store), 0);
    assert_eq!(recovery::tick(&mut app, 130.0), 1);
    assert_eq!(copies(&store), 1);
    assert_eq!(app.ui.status, "Saved recovery data for Untitled-1");
    // Unchanged: the next round writes nothing.
    assert_eq!(recovery::tick(&mut app, 250.0), 0);
    app.run("shape.ellipse", json!({"x": 100, "y": 10, "width": 20, "height": 20})).unwrap();
    assert_eq!(recovery::tick(&mut app, 300.0), 0, "the interval runs from the last round");
    assert_eq!(recovery::tick(&mut app, 370.0), 1);
    assert_eq!(copies(&store), 1, "the same copy, rewritten");
    // Turned off: no copies, and the clock starts again when turned back on.
    app.session.prefs.autosave_recovery = false;
    app.run("shape.ellipse", json!({"x": 150, "y": 10, "width": 20, "height": 20})).unwrap();
    assert_eq!(recovery::tick(&mut app, 1000.0), 0);
    app.session.prefs.autosave_recovery = true;
    assert_eq!(recovery::tick(&mut app, 1001.0), 0);
    assert_eq!(recovery::tick(&mut app, 1121.0), 1);
    // A clock that goes back restarts the interval instead of writing.
    app.run("shape.ellipse", json!({"x": 10, "y": 50, "width": 20, "height": 20})).unwrap();
    assert_eq!(recovery::tick(&mut app, 5.0), 0);
    assert_eq!(recovery::tick(&mut app, 125.0), 1);
}

#[test]
fn copies_are_written_in_the_background_and_go_on_save() {
    let store = Arc::new(MemoryStore::default());
    let services = Services {
        write: Some(Box::new(|_: &str, _: &[u8]| Ok(()))),
        write_shared: Some(Arc::new(|_: &str, _: &[u8]| Ok(()))),
        ..Default::default()
    };
    let mut app = app_with(&store, services);
    recovery::tick(&mut app, 0.0);
    assert_eq!(recovery::tick(&mut app, 120.0), 1);
    assert_eq!(app.background.jobs.len(), 1, "on the worker");
    assert!(app.ui.status.starts_with("Saving recovery data for Untitled-1"), "{}", app.ui.status);
    background::wait_all(&mut app);
    assert_eq!(copies(&store), 1);
    assert!(app.session.doc().unwrap().recovery.is_some());
    // Saving (in the background too) removes it.
    app.run("file.save", json!({"path": "/docs/a.splinx"})).unwrap();
    background::wait_all(&mut app);
    assert_eq!(copies(&store), 0);
}

#[test]
fn launching_after_a_crash_offers_the_copies() {
    let store = Arc::new(MemoryStore::default());
    let mut crashed = app_with(&store, Services::default());
    crashed.run("file.recovery.save", json!({})).unwrap();
    drop(crashed);

    // Restore.
    let mut app = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut app, 0.0);
    let d = app.ui.dialog.clone().expect("the Recover Documents dialog");
    assert_eq!((d.kind.as_str(), d.fields["copies"][0]["title"].as_str()), (recovery::KIND, Some("Untitled-1")));
    frame(&mut app);
    assert!(app.ui.dialog.is_some(), "drawing keeps it open");
    dialogs::confirm(&mut app).unwrap();
    assert!(app.ui.dialog.is_none());
    let st = app.session.doc().unwrap();
    assert_eq!(st.title(), "Untitled-1 [Recovered]");
    assert!(st.is_dirty());
    assert_eq!(app.views.len(), 1);
    // Asked once per launch.
    recovery::frame(&mut app, 1.0);
    assert!(app.ui.dialog.is_none());
    // Closing it discards its copy; nothing is offered next time.
    app.run("file.close", json!({})).unwrap();
    app.ui.dialog.as_mut().unwrap().fields.insert("discard".into(), json!(true));
    dialogs::confirm(&mut app).unwrap();
    assert_eq!(copies(&store), 0);
    let mut next = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut next, 0.0);
    assert!(next.ui.dialog.is_none());
}

#[test]
fn discard_at_launch_deletes_the_copies_and_cancel_keeps_them() {
    let store = Arc::new(MemoryStore::default());
    let mut crashed = app_with(&store, Services::default());
    crashed.run("file.recovery.save", json!({})).unwrap();
    drop(crashed);
    // Cancel: asked again next launch.
    let mut app = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    assert!(recovery::offer(&mut app));
    dialogs::cancel(&mut app);
    assert_eq!(copies(&store), 1);
    // Discard (as agents do: set discard, confirm).
    let mut app = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    assert!(recovery::offer(&mut app));
    app.ui.dialog.as_mut().unwrap().fields.insert("discard".into(), json!(true));
    dialogs::confirm(&mut app).unwrap();
    assert_eq!(copies(&store), 0);
    assert!(app.session.documents().is_empty());
}

#[test]
fn quitting_with_nothing_unsaved_leaves_no_copies() {
    let store = Arc::new(MemoryStore::default());
    let mut app = app_with(&store, Services::default());
    app.run("file.recovery.save", json!({})).unwrap();
    assert_eq!(copies(&store), 1);
    // Undone back to the saved state, then quit: the copy goes.
    app.run("edit.undo", json!({})).unwrap();
    app.run("app.quit", json!({})).unwrap();
    assert_eq!(app.ui.status, "quit");
    assert_eq!(copies(&store), 0);
}

#[test]
fn a_second_app_never_asks_about_a_running_apps_copies() {
    let store = Arc::new(MemoryStore::default());
    let mut a = app_with(&store, Services::default());
    a.run("file.recovery.save", json!({})).unwrap();
    // B launches while A runs: no Recover Documents dialog, A's copy untouched.
    let mut b = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut b, 0.0);
    assert!(b.ui.dialog.is_none());
    assert_eq!(copies(&store), 1);
    // A crashes: the next launch asks.
    drop(a);
    let mut c = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut c, 0.0);
    assert_eq!(c.ui.dialog.as_ref().map(|d| d.kind.as_str()), Some(recovery::KIND));
}

#[test]
fn the_timer_asks_for_frames_while_idle() {
    let store = Arc::new(MemoryStore::without_locks());
    let mut app = app_with(&store, Services::default());
    app.session.prefs.autosave_interval = 2;
    // The interval and the heartbeat each want a frame on time, even with no input.
    let wait = recovery::frame(&mut app, 0.0).unwrap();
    assert!((1.0..=60.0).contains(&wait), "{wait}");
    app.session.prefs.autosave_recovery = false;
    assert!(recovery::frame(&mut app, 1.0).is_none());
}

#[test]
fn closing_a_saved_or_discarded_document_leaves_no_copy() {
    let store = Arc::new(MemoryStore::default());
    let services = Services {
        pick_save: Some(Box::new(|_: &crate::FilePick| Some("out.splinx".to_string()))),
        write: Some(Box::new(|_: &str, _: &[u8]| Ok(()))),
        ..Default::default()
    };
    let mut app = app_with(&store, services);
    // Discarded: File → Close, Don't Save.
    app.run("file.recovery.save", json!({})).unwrap();
    assert_eq!(copies(&store), 1);
    app.run("file.close", json!({})).unwrap();
    app.ui.dialog.as_mut().unwrap().fields.insert("discard".into(), json!(true));
    dialogs::confirm(&mut app).unwrap();
    assert_eq!((app.session.documents().len(), copies(&store)), (0, 0));
    // Saved: File → Close, Save.
    app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 20})).unwrap();
    app.run("file.recovery.save", json!({})).unwrap();
    assert_eq!(copies(&store), 1);
    app.run("file.close", json!({})).unwrap();
    dialogs::confirm(&mut app).unwrap();
    assert_eq!((app.session.documents().len(), copies(&store)), (0, 0));
    // Nothing is offered at the next launch.
    drop(app);
    let mut next = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut next, 0.0);
    assert!(next.ui.dialog.is_none());
}

#[test]
fn stale_copies_are_cleaned_up_only_after_the_startup_question_is_answered() {
    const DAY: i64 = 86_400;
    let store = Arc::new(MemoryStore::default());
    // A crash eight days ago, and one an hour ago.
    let mut old = app_with(&store, Services::default());
    old.run("file.recovery.save", json!({})).unwrap();
    drop(old);
    store.set_now(1_000_000 + 8 * DAY);
    let mut recent = app_with(&store, Services::default());
    recent.run("file.recovery.save", json!({})).unwrap();
    drop(recent);
    store.set_now(1_000_000 + 8 * DAY + 3600);
    // Launch: both are offered, and nothing is removed while the question is open.
    let mut app = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut app, 0.0);
    let d = app.ui.dialog.clone().expect("the Recover Documents dialog");
    assert_eq!(d.fields["copies"].as_array().unwrap().len(), 2);
    frame(&mut app);
    recovery::frame(&mut app, 1.0);
    assert_eq!(copies(&store), 2, "offered copies stay until the user decides");
    // Cancel (ask again next launch): the stale one goes, the recent one is kept.
    dialogs::cancel(&mut app);
    recovery::frame(&mut app, 2.0);
    assert_eq!(copies(&store), 1);
    assert!(app.ui.status.starts_with("Removed 1 recovery copy"), "{}", app.ui.status);
    // The next launch offers the recent one; Restore moves it into the app's own area, where the
    // clean-up never looks.
    let mut next = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    recovery::frame(&mut next, 0.0);
    store.set_now(1_000_000 + 30 * DAY);
    dialogs::confirm(&mut next).unwrap();
    recovery::frame(&mut next, 1.0);
    assert_eq!((next.session.documents().len(), copies(&store)), (1, 1));
}

#[test]
fn clean_up_recovery_data_reports_what_it_removed() {
    let store = Arc::new(MemoryStore::default());
    let mut crashed = app_with(&store, Services::default());
    crashed.run("file.recovery.save", json!({})).unwrap();
    drop(crashed);
    let mut app = SplinxApp::new(Session::new(), Services { recovery_store: Some(store.clone()), ..Default::default() });
    let r = app.run("file.recovery.clean", json!({})).unwrap();
    assert_eq!((r["removed"].as_array().unwrap().len(), app.ui.status.as_str()), (0, "No recovery data to clean up"));
    let r = app.run("file.recovery.clean", json!({"all": true})).unwrap();
    assert_eq!(r["removed"].as_array().unwrap().len(), 1);
    assert!(app.ui.status.starts_with("Removed 1 recovery copy"), "{}", app.ui.status);
    assert_eq!(copies(&store), 0);
}
