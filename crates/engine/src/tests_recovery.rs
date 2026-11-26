//! Data Recovery: `file.recovery.save/list/restore/discard`, copies removed on save, revert and
//! close, complex documents skipped, each app's own area (another running app's copies are never
//! offered: locks, heartbeats), and the folder store with real file locks.

use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::cmd::recovery::{FolderStore, MemoryStore, RecoveryStore};

/// A session keeping its copies in `store`, with one modified document.
fn session_in(store: &Arc<MemoryStore>) -> Session {
    let mut s = Session::new();
    s.recovery.set_store(store.clone());
    s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 50, "height": 20})).unwrap();
    s
}

/// A session keeping its copies in memory (the store is returned to look inside), with one
/// modified document.
fn session() -> (Session, Arc<MemoryStore>) {
    let store = Arc::new(MemoryStore::default());
    (session_in(&store), store)
}

/// The copies in the store, without their areas.
fn copies(store: &dyn RecoveryStore) -> Vec<String> {
    let mut v: Vec<String> =
        store.list().unwrap().iter().filter_map(|n| n.strip_suffix(".splinx")).map(|n| n.split_once('/').unwrap().1.to_string()).collect();
    v.sort();
    v
}

/// The titles of the copies `file.recovery.list` offers after a crash (neither open here nor
/// kept by a running app).
fn offered(s: &mut Session) -> Vec<String> {
    let l = s.execute("file.recovery.list", &json!({})).unwrap();
    l["copies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["open"] == false && c["running"] == false)
        .map(|c| c["title"].as_str().unwrap().to_string())
        .collect()
}

/// A crash: a new session over the same store (the copies stay behind; dropping the old session
/// releases its lock, as the system does for a process that ends).
fn relaunch(store: &Arc<MemoryStore>) -> Session {
    let mut s = Session::new();
    s.recovery.set_store(store.clone());
    s
}

fn restored(r: serde_json::Value) -> usize {
    r["restored"].as_array().unwrap().len()
}

#[test]
fn recovery_save_writes_modified_documents_once() {
    let (mut s, store) = session();
    // A clean second document gets no copy.
    s.execute("file.new", &json!({"width": 50, "height": 50})).unwrap();
    let r = s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(r["saved"].as_array().unwrap().len(), 1, "{r}");
    let area = s.recovery.own_area().unwrap().to_string();
    assert_eq!(r["saved"][0]["file"], format!("{area}/Untitled-1-1"));
    assert_eq!(store.list().unwrap(), [format!("{area}/Untitled-1-1.json"), format!("{area}/Untitled-1-1.splinx")]);
    let doc = store.read(&format!("{area}/Untitled-1-1.splinx")).unwrap();
    assert_eq!(splinx_format::load(&doc).unwrap().node_count(), s.documents()[0].doc.node_count());
    // Unchanged since: nothing written again.
    let again = s.execute("file.recovery.save", &json!({})).unwrap();
    assert!(again["saved"].as_array().unwrap().is_empty());
    assert_eq!(again["skipped"][0]["reason"], "unchanged since its last recovery copy");
    // Changed: the same copy is rewritten.
    s.execute("document.activate", &json!({"index": 0})).unwrap();
    s.execute("shape.ellipse", &json!({"x": 100, "y": 10, "width": 20, "height": 20})).unwrap();
    let r = s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(r["saved"][0]["file"], format!("{area}/Untitled-1-1"));
    assert_eq!(copies(store.as_ref()), ["Untitled-1-1"]);
    // The list shows it as the copy of an open document, not one to offer.
    let l = s.execute("file.recovery.list", &json!({})).unwrap();
    assert_eq!((l["copies"][0]["title"].as_str(), l["copies"][0]["open"].as_bool()), (Some("Untitled-1"), Some(true)));
    assert_eq!(l["location"], "memory");
    assert!(offered(&mut s).is_empty());
}

#[test]
fn a_crash_leaves_copies_that_restore_modified_and_titled() {
    let (mut s, store) = session();
    s.doc_mut().unwrap().path = Some("/art/Poster.svg".into());
    s.doc_mut().unwrap().format = "svg";
    s.execute("file.recovery.save", &json!({})).unwrap();
    let nodes = s.doc().unwrap().doc.node_count();
    let crashed = s.recovery.own_area().unwrap().to_string();
    drop(s);

    let mut s = relaunch(&store);
    let l = s.execute("file.recovery.list", &json!({})).unwrap();
    let copy = &l["copies"][0];
    assert_eq!(copy["file"], format!("{crashed}/Poster-1"));
    assert_eq!((copy["path"].as_str(), copy["open"].as_bool(), copy["running"].as_bool()), (Some("/art/Poster.svg"), Some(false), Some(false)));
    let r = s.execute("file.recovery.restore", &json!({})).unwrap();
    assert_eq!(r["restored"][0]["title"], "Poster [Recovered]");
    let st = s.doc().unwrap();
    assert_eq!(st.title(), "Poster [Recovered]");
    assert!(st.is_dirty() && st.recovered, "restored documents are unsaved");
    assert_eq!((st.path.as_deref(), st.format, st.doc.node_count()), (Some("/art/Poster.svg"), "svg", nodes));
    // The copy moved into this session's area; the crashed one's area is gone.
    let mine = s.recovery.own_area().unwrap().to_string();
    assert_eq!(st.recovery.as_ref().unwrap().file, format!("{mine}/Poster-1"));
    assert_eq!(store.areas().unwrap(), std::slice::from_ref(&mine));
    // Save asks for a path (suggesting the original file) rather than overwriting it.
    let saved = s.execute("document.save", &json!({})).unwrap();
    assert!(saved.get("dataBase64").is_some(), "no path: {saved}");
    assert_eq!(saved["name"], "Poster.svg");
    // Restored once: nothing is left to restore.
    assert_eq!(restored(s.execute("file.recovery.restore", &json!({})).unwrap()), 0);
    assert!(s.execute("file.recovery.restore", &json!({"file": format!("{mine}/Poster-1")})).is_err(), "an open document's copy");
}

#[test]
fn another_running_apps_copies_are_never_offered() {
    let store = Arc::new(MemoryStore::default());
    let mut a = session_in(&store);
    a.execute("file.recovery.save", &json!({})).unwrap();
    let a_file = format!("{}/Untitled-1-1", a.recovery.own_area().unwrap());
    // B runs at the same time: A's copy is listed as running, never offered or taken.
    let mut b = session_in(&store);
    b.execute("file.recovery.save", &json!({})).unwrap();
    let l = b.execute("file.recovery.list", &json!({})).unwrap();
    let rows = l["copies"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|c| c["file"] == a_file.as_str() && c["running"] == true));
    assert!(offered(&mut b).is_empty());
    assert_eq!(restored(b.execute("file.recovery.restore", &json!({})).unwrap()), 0);
    assert!(b.execute("file.recovery.discard", &json!({})).unwrap()["discarded"].as_array().unwrap().is_empty());
    let e = b.execute("file.recovery.discard", &json!({"file": a_file})).unwrap_err().to_string();
    assert!(e.contains("running"), "{e}");
    assert_eq!(copies(store.as_ref()).len(), 2, "nothing deleted");
    // A quits normally: its area goes, and B still has nothing to offer.
    a.execute("file.close", &json!({})).unwrap();
    cmd::recovery::forget_all(&mut a);
    assert!(offered(&mut b).is_empty());
    assert_eq!(copies(store.as_ref()), ["Untitled-1-1"], "B's own copy");
}

#[test]
fn a_crashed_apps_copies_are_offered_once_its_lock_is_released() {
    let store = Arc::new(MemoryStore::default());
    let mut a = session_in(&store);
    a.execute("file.recovery.save", &json!({})).unwrap();
    let mut b = relaunch(&store);
    assert!(offered(&mut b).is_empty(), "A still runs");
    drop(a);
    assert_eq!(offered(&mut b), ["Untitled-1"]);
    // Restored by B, the copy is B's: C, launched at the same time, can't take it.
    let mut c = relaunch(&store);
    assert_eq!(restored(b.execute("file.recovery.restore", &json!({})).unwrap()), 1);
    assert!(offered(&mut c).is_empty(), "B owns the copy now");
    assert_eq!(restored(c.execute("file.recovery.restore", &json!({})).unwrap()), 0);
}

#[test]
fn heartbeats_hold_areas_where_the_store_has_no_locks() {
    let store = Arc::new(MemoryStore::without_locks());
    store.set_now(10_000);
    let mut a = session_in(&store);
    a.execute("file.recovery.save", &json!({})).unwrap();
    let mut b = relaunch(&store);
    b.prefs.autosave_interval = 2;
    // Three intervals (6 minutes) without a heartbeat: until then A counts as running.
    store.set_now(10_000 + 359);
    assert!(offered(&mut b).is_empty());
    // A beats (as the app does every minute): fresh again.
    cmd::recovery::heartbeat(&a);
    store.set_now(10_000 + 359 + 300);
    assert!(offered(&mut b).is_empty());
    assert_eq!(restored(b.execute("file.recovery.restore", &json!({})).unwrap()), 0);
    // A stops beating (it crashed): its copies are offered once three intervals have passed.
    drop(a);
    store.set_now(10_000 + 359 + 361);
    assert_eq!(offered(&mut b), ["Untitled-1"]);
    let mut c = relaunch(&store);
    // B restores the copies one by one (as the dialog does): its own heartbeat on A's area doesn't
    // stop it, and C sees the area taken.
    let file = b.execute("file.recovery.list", &json!({})).unwrap()["copies"][0]["file"].as_str().unwrap().to_string();
    b.execute("file.recovery.restore", &json!({"file": file})).unwrap();
    assert!(offered(&mut c).is_empty());
    assert_eq!(b.doc().unwrap().title(), "Untitled-1 [Recovered]");
    // Never under three minutes, whatever the interval.
    let store = Arc::new(MemoryStore::without_locks());
    let mut a = session_in(&store);
    a.execute("file.recovery.save", &json!({})).unwrap();
    drop(a);
    let mut b = relaunch(&store);
    b.prefs.autosave_interval = 1;
    store.set_now(1_000_000 + 179);
    assert!(offered(&mut b).is_empty());
    store.set_now(1_000_000 + 181);
    assert_eq!(offered(&mut b), ["Untitled-1"]);
}

/// Wait until `area`'s lock is free again after its app let it go. The lock (flock) belongs to the open lock file,
/// and a child process another test starts at that moment gets a copy of every open file until its program is
/// loaded and the close-on-exec files are closed. On a busy machine loading the program takes a while, and until then
/// the lock is still held, so the gone app reads as running. A real app offers the copies at the next list; the test
/// waits for the lock (up to 10 s) instead of failing.
fn released(store: &FolderStore, area: &str) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while matches!(store.lock(area), Ok(cmd::recovery::Lock::Busy)) {
        assert!(std::time::Instant::now() < end, "{area} is still locked 10 s after its app let it go");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn folder_areas_are_locked_by_running_apps() {
    let tmp = splinx_testkit::temp_dir("recovery-locks");
    let dir = tmp.join("recovery-locks");
    let folder = dir.to_string_lossy().to_string();
    let app = |dirty: bool| {
        let mut s = Session::new();
        s.prefs.recovery_folder = folder.clone();
        s.execute("file.new", &json!({"width": 50, "height": 50})).unwrap();
        if dirty {
            s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
        }
        s
    };
    let mut a = app(true);
    a.execute("file.recovery.save", &json!({})).unwrap();
    let area = a.recovery.own_area().unwrap().to_string();
    assert!(dir.join(&area).join(".lock").is_file() && dir.join(&area).join("Untitled-1-1.splinx").is_file());
    // The lock file is held: another app (another handle) can't take it.
    let store = FolderStore::new(&dir);
    assert!(matches!(store.lock(&area), Ok(cmd::recovery::Lock::Busy)));
    let mut b = app(false);
    assert!(offered(&mut b).is_empty());
    assert!(b.execute("file.recovery.discard", &json!({})).unwrap()["discarded"].as_array().unwrap().is_empty());
    assert!(dir.join(&area).join("Untitled-1-1.splinx").is_file());
    // A crashes (its handle closes): B offers its copy, and restoring it tidies A's folder away.
    drop(a);
    released(&store, &area);
    assert_eq!(offered(&mut b), ["Untitled-1"]);
    b.execute("file.recovery.restore", &json!({})).unwrap();
    assert!(!dir.join(&area).exists(), "the crashed app's folder is removed");
    let mine = b.recovery.own_area().unwrap().to_string();
    assert!(dir.join(&mine).join("Untitled-1-1.splinx").is_file());
    // An empty folder a crash left (no copies) is tidied by the next list.
    std::fs::create_dir_all(dir.join("123-1")).unwrap();
    std::fs::write(dir.join("123-1").join(".lock"), b"").unwrap();
    b.execute("file.recovery.list", &json!({})).unwrap();
    assert!(!dir.join("123-1").exists());
    // B quits with nothing unsaved: its folder goes too.
    b.execute("file.close", &json!({})).unwrap();
    b.execute("file.close", &json!({})).unwrap();
    cmd::recovery::forget_all(&mut b);
    assert!(!dir.join(&mine).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_reverting_or_closing_removes_the_copy() {
    let dir = splinx_testkit::temp_dir("recovery-save");
    let path = dir.join("doc.splinx").to_string_lossy().to_string();
    // Save to a file.
    let (mut s, store) = session();
    s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(copies(store.as_ref()).len(), 1);
    s.execute("document.save", &json!({"path": path})).unwrap();
    assert!(copies(store.as_ref()).is_empty(), "saved: the copy goes");
    assert!(s.doc().unwrap().recovery.is_none());
    // Revert.
    s.execute("shape.ellipse", &json!({"x": 100, "y": 10, "width": 20, "height": 20})).unwrap();
    s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(copies(store.as_ref()).len(), 1);
    s.execute("file.revert", &json!({})).unwrap();
    assert!(copies(store.as_ref()).is_empty(), "reverted: the copy goes");
    // Close (discarding the changes).
    s.execute("shape.ellipse", &json!({"x": 100, "y": 10, "width": 20, "height": 20})).unwrap();
    s.execute("file.recovery.save", &json!({})).unwrap();
    s.execute("file.close", &json!({})).unwrap();
    assert!(copies(store.as_ref()).is_empty(), "closed: the copy goes");
    // A restored document's copy goes once it is saved.
    let (mut s, store) = session();
    s.execute("file.recovery.save", &json!({})).unwrap();
    drop(s);
    let mut s2 = relaunch(&store);
    assert_eq!(restored(s2.execute("file.recovery.restore", &json!({})).unwrap()), 1);
    s2.execute("document.save", &json!({"path": path})).unwrap();
    assert!(copies(store.as_ref()).is_empty());
    let st = s2.doc().unwrap();
    assert!(!st.recovered && !st.is_dirty());
    assert_eq!(st.title(), "doc.splinx");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undoing_back_to_the_saved_state_drops_the_copy() {
    let (mut s, store) = session();
    s.execute("file.recovery.save", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(!s.doc().unwrap().is_dirty());
    let r = s.execute("file.recovery.save", &json!({})).unwrap();
    assert!(r["saved"].as_array().unwrap().is_empty() && r["skipped"].as_array().unwrap().is_empty(), "{r}");
    assert!(copies(store.as_ref()).is_empty());
}

#[test]
fn complex_documents_are_skipped_when_the_preference_says() {
    let store = Arc::new(MemoryStore::default());
    let mut s = Session::new();
    s.recovery.set_store(store.clone());
    let mut d = splinx_doc::Document::new(1000.0, 1000.0);
    let layer = d.layers[0].id;
    for i in 0..cmd::recovery::COMPLEX_OBJECTS {
        let id = d.alloc_id();
        let r = splinx_geom::Rect::new((i % 200) as f64, (i / 200) as f64, (i % 200) as f64 + 1.0, (i / 200) as f64 + 1.0);
        let n = splinx_doc::Node::path(id, splinx_geom::shapes::rectangle(r), splinx_doc::Appearance::default_art());
        d.insert(Some(layer), i, n).unwrap();
    }
    s.add_document(d, None);
    // One more object makes it complex (and modified).
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
    s.prefs.recovery_off_for_complex = true;
    let r = s.execute("file.recovery.save", &json!({})).unwrap();
    assert!(r["saved"].as_array().unwrap().is_empty());
    assert!(r["skipped"][0]["reason"].as_str().unwrap().starts_with("complex document"), "{r}");
    assert!(store.list().unwrap().is_empty(), "no copy, no area");
    s.prefs.recovery_off_for_complex = false;
    assert_eq!(s.execute("file.recovery.save", &json!({})).unwrap()["saved"].as_array().unwrap().len(), 1);
}

#[test]
fn discard_deletes_copies_left_behind_only() {
    let (mut s, store) = session();
    s.execute("file.recovery.save", &json!({})).unwrap();
    let crashed = s.recovery.own_area().unwrap().to_string();
    drop(s);
    let mut s = relaunch(&store);
    s.execute("file.new", &json!({"width": 50, "height": 50})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
    s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(copies(store.as_ref()).len(), 2);
    assert!(s.execute("file.recovery.discard", &json!({"file": "nope"})).is_err());
    // The open document's copy stays.
    let r = s.execute("file.recovery.discard", &json!({})).unwrap();
    assert_eq!(r["discarded"], json!([format!("{crashed}/Untitled-1-1")]));
    let mine = s.recovery.own_area().unwrap();
    assert_eq!(store.list().unwrap(), [format!("{mine}/Untitled-1-1.json"), format!("{mine}/Untitled-1-1.splinx")]);
}

#[test]
fn without_a_store_the_commands_say_where_to_set_one() {
    let mut s = Session::new();
    let e = s.execute("file.recovery.list", &json!({})).unwrap_err().to_string();
    assert!(e.contains("recoveryFolder"), "{e}");
    // The preference names a folder: copies go there.
    let tmp = splinx_testkit::temp_dir("recovery-folder");
    let dir = tmp.join("recovery-folder");
    s.prefs.recovery_folder = dir.to_string_lossy().to_string();
    assert!(s.execute("file.recovery.list", &json!({})).unwrap()["copies"].as_array().unwrap().is_empty(), "no folder yet: no copies");
    s.execute("file.new", &json!({"width": 50, "height": 50})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
    s.execute("file.recovery.save", &json!({})).unwrap();
    let area = dir.join(s.recovery.own_area().unwrap());
    assert!(area.join("Untitled-1-1.splinx").is_file() && area.join("Untitled-1-1.json").is_file());
    s.execute("file.close", &json!({})).unwrap();
    assert!(!area.join("Untitled-1-1.splinx").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stale_copies_are_picked_by_age_then_size_oldest_first() {
    use cmd::recovery::pick_stale;
    const DAY: i64 = 86_400;
    let now = Some(100 * DAY);
    // (saved, bytes): 10 days old, 1 day old, undated, 3 days old.
    let left = [(Some(90 * DAY), 50), (Some(99 * DAY), 50), (None, 50), (Some(97 * DAY), 50)];
    // Keep 7 days and 1000 bytes: only the old one goes.
    assert_eq!(pick_stale(&left, now, 7 * DAY, 1000, false), vec![(0, "age")]);
    // At most 100 bytes: the undated one counts as oldest, then by date.
    assert_eq!(pick_stale(&left, now, 7 * DAY, 100, false), vec![(2, "size"), (0, "age")]);
    assert_eq!(pick_stale(&left, now, 30 * DAY, 60, false), vec![(2, "size"), (0, "size"), (3, "size")]);
    // Without a clock nothing is too old; all takes every one.
    assert!(pick_stale(&left, None, DAY, 1000, false).is_empty());
    assert_eq!(pick_stale(&left, now, 7 * DAY, 1000, true).len(), 4);
    assert!(pick_stale(&[], now, DAY, 0, false).is_empty());
}

#[test]
fn clean_removes_stale_copies_left_behind_only() {
    const DAY: i64 = 86_400;
    let store = Arc::new(MemoryStore::default());
    // A crash a week and a half ago, and one an hour ago.
    let mut old = session_in(&store);
    old.execute("file.recovery.save", &json!({})).unwrap();
    let old_area = old.recovery.own_area().unwrap().to_string();
    drop(old);
    store.set_now(1_000_000 + 10 * DAY);
    let mut recent = session_in(&store);
    recent.execute("file.recovery.save", &json!({})).unwrap();
    drop(recent);
    store.set_now(1_000_000 + 10 * DAY + 3600);
    // This app has a modified document of its own, and another app runs with one.
    let mut s = session_in(&store);
    s.execute("file.recovery.save", &json!({})).unwrap();
    let mut running = session_in(&store);
    running.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(copies(store.as_ref()).len(), 4);
    // Defaults (7 days, 2 GB): only the old crash's copy goes, with its area.
    let r = s.execute("file.recovery.clean", &json!({})).unwrap();
    assert_eq!(r["removed"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["removed"][0]["file"], json!(format!("{old_area}/Untitled-1-1")));
    assert_eq!((r["removed"][0]["reason"].as_str(), r["kept"].as_u64()), (Some("age"), Some(1)));
    assert!(r["message"].as_str().unwrap().starts_with("Removed 1 recovery copy"), "{r}");
    assert!(!store.list().unwrap().iter().any(|n| n.starts_with(&old_area)), "the old area is tidied away");
    assert_eq!(copies(store.as_ref()).len(), 3);
    // Nothing more to do.
    let r = s.execute("file.recovery.clean", &json!({})).unwrap();
    assert_eq!((r["removed"].as_array().unwrap().len(), r["message"].as_str()), (0, Some("No recovery data to clean up")));
    // all: every copy left behind goes; this app's and the running app's stay.
    let r = s.execute("file.recovery.clean", &json!({"all": true})).unwrap();
    assert_eq!(r["removed"].as_array().unwrap().len(), 1, "{r}");
    assert!(r["removed"].as_array().unwrap().iter().all(|c| c["reason"] == "all"));
    assert_eq!(copies(store.as_ref()).len(), 2);
    assert!(s.doc().unwrap().recovery.is_some() && running.doc().unwrap().recovery.is_some());
    // Bad params fail cleanly.
    assert!(s.execute("file.recovery.clean", &json!({"all": "yes"})).is_err());
}

#[test]
fn clean_enforces_the_size_cap_oldest_first() {
    const DAY: i64 = 86_400;
    let store = Arc::new(MemoryStore::default());
    let mut files = vec![];
    for i in 0..3 {
        store.set_now(1_000_000 + i * 60);
        let mut s = session_in(&store);
        s.execute("file.recovery.save", &json!({})).unwrap();
        files.push(format!("{}/Untitled-1-1", s.recovery.own_area().unwrap()));
    }
    store.set_now(1_000_000 + DAY);
    let mut s = relaunch(&store);
    let each = store.read(&format!("{}.splinx", files[0])).unwrap().len() as u64;
    // A 1 MB cap: three small copies fit.
    s.prefs.recovery_max_size = 1;
    assert!(each < 1_048_576);
    let r = s.execute("file.recovery.clean", &json!({})).unwrap();
    assert!(r["removed"].as_array().unwrap().is_empty(), "three small copies fit in 1 MB: {r}");
    // Fake big copies: pad the documents' entries past the cap.
    for f in &files {
        store.write(&format!("{f}.splinx"), &vec![b' '; 600_000]).unwrap();
    }
    let r = s.execute("file.recovery.clean", &json!({})).unwrap();
    let gone: Vec<&str> = r["removed"].as_array().unwrap().iter().map(|c| c["file"].as_str().unwrap()).collect();
    assert_eq!(gone, [files[0].as_str(), files[1].as_str()], "the oldest go until the rest fit: {r}");
    assert!(r["removed"].as_array().unwrap().iter().all(|c| c["reason"] == "size"));
    assert_eq!(copies(store.as_ref()).len(), 1);
}

#[test]
fn closing_a_saved_or_discarded_document_leaves_no_copy() {
    let dir = splinx_testkit::temp_dir("recovery-close");
    let path = dir.join("doc.splinx").to_string_lossy().to_string();
    let (mut s, store) = session();
    s.execute("file.recovery.save", &json!({})).unwrap();
    // Saved, edited again (a new copy while modified), saved, closed.
    s.execute("document.save", &json!({"path": path})).unwrap();
    s.execute("shape.ellipse", &json!({"x": 100, "y": 10, "width": 20, "height": 20})).unwrap();
    s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(copies(store.as_ref()).len(), 1, "modified again: a new copy");
    s.execute("document.save", &json!({})).unwrap();
    assert!(copies(store.as_ref()).is_empty());
    s.execute("file.close", &json!({})).unwrap();
    assert!(store.list().unwrap().iter().all(|n| !n.ends_with(".splinx")));
    // Discarded: closed with unsaved changes.
    s.execute("file.new", &json!({"width": 50, "height": 50})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
    s.execute("file.recovery.save", &json!({})).unwrap();
    assert_eq!(copies(store.as_ref()).len(), 1);
    s.execute("file.close", &json!({})).unwrap();
    assert!(copies(store.as_ref()).is_empty());
    // Nothing is offered after a relaunch.
    drop(s);
    assert!(offered(&mut relaunch(&store)).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_area_left_by_interrupted_writes_is_cleaned_up() {
    let tmp = splinx_testkit::temp_dir("recovery-sweep");
    let dir = tmp.join("recovery-sweep");
    let area = dir.join("123-1");
    std::fs::create_dir_all(&area).unwrap();
    std::fs::write(area.join(".lock"), b"").unwrap();
    std::fs::write(area.join(".Poster-1.splinx.999-0.tmp"), vec![0u8; 4096]).unwrap();
    std::fs::write(area.join("Poster-1.splinx"), b"not a document").unwrap();
    let mut s = Session::new();
    s.prefs.recovery_folder = dir.to_string_lossy().to_string();
    let r = s.execute("file.recovery.clean", &json!({"all": true})).unwrap();
    assert_eq!(r["removed"][0]["file"], json!("123-1/Poster-1"), "{r}");
    assert!(r["bytes"].as_u64().unwrap() >= 4096, "{r}");
    assert!(!area.exists(), "the area folder goes with its leftovers");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_with_data_recovery_off_writes_no_copies() {
    let tmp = splinx_testkit::temp_dir("recovery-off");
    let dir = tmp.join("recovery-off");
    let mut s = Session::new();
    s.recovery.turn_off();
    s.prefs.recovery_folder = dir.to_string_lossy().to_string();
    s.execute("file.new", &json!({"width": 50, "height": 50})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
    for id in ["file.recovery.save", "file.recovery.list", "file.recovery.clean"] {
        let e = s.execute(id, &json!({})).unwrap_err().to_string();
        assert!(e.contains("headless"), "{id}: {e}");
    }
    assert!(cmd::recovery::store(&s).is_none());
    assert!(!dir.exists());
}
