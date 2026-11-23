//! Plug-in API level 2: permissions are asked for in the manifest, granted by the user and
//! enforced by the host. A plug-in without a permission can't use the host calls behind it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::time::Duration;

use splinx_plugins::{Error, Limits, Permission, Plugin, RunControl, RunOptions, storage, wat as tpl};

fn build(src: &str) -> Vec<u8> {
    wat::parse_str(src).unwrap_or_else(|e| panic!("bad test WAT: {e}\n{src}"))
}

fn manifest(id: &str, perms: &str) -> String {
    format!(r#"{{"id":"{id}","name":"Test","version":"1","kind":"filter","api":2,"permissions":[{perms}]}}"#)
}

const SET: &str = r#"(import "splinx" "sx_settings_set" (func $set (param i32 i32 i32 i32) (result i32)))"#;

/// Writes setting `unit` = `mm` (key at 0x9000, value at 0x9010), then echoes its input.
fn settings_writer(id: &str, perms: &str) -> Vec<u8> {
    let extra = format!(r#"{SET} (data (i32.const 0x9000) "unit") (data (i32.const 0x9010) "mm")"#);
    let run = format!("(drop (call $set (i32.const 0x9000) (i32.const 4) (i32.const 0x9010) (i32.const 2))) {}", tpl::ECHO);
    build(&tpl::module(&manifest(id, perms), &run, &extra, 1))
}

#[test]
fn a_host_call_the_manifest_does_not_ask_for_is_refused_at_load() {
    let r = Plugin::load(&settings_writer("t.undeclared", r#""doc.read""#), Limits::default());
    assert!(matches!(&r, Err(Error::Manifest(m)) if m.contains("sx_settings_set") && m.contains("settings")), "{r:?}");
    // A host call that doesn't exist, and any other module, are refused too.
    let other = build(&tpl::module(&manifest("t.net", r#""progress""#), tpl::ECHO, r#"(import "splinx" "sx_fetch" (func (param i32)))"#, 1));
    assert!(matches!(Plugin::load(&other, Limits::default()), Err(Error::Abi(m)) if m.contains("sx_fetch")));
    let wasi = build(&tpl::module(
        &manifest("t.wasi", ""),
        tpl::ECHO,
        r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#,
        1,
    ));
    assert!(matches!(Plugin::load(&wasi, Limits::default()), Err(Error::Abi(_))));
    // Host calls need API level 2.
    let v1 = r#"{"id":"t.v1","name":"Test","version":"1","kind":"filter","permissions":["settings"]}"#;
    assert!(matches!(Plugin::load(&build(&tpl::module(v1, tpl::ECHO, SET, 1)), Limits::default()), Err(Error::Manifest(_))));
}

#[test]
fn a_permission_asked_for_but_not_granted_can_not_be_used() {
    let p = Plugin::load(&settings_writer("t.denied", r#""doc.read","settings""#), Limits::default()).unwrap();
    // Deny by default: the document permission it asks for, none of the host calls.
    assert_eq!(p.granted(), [Permission::DocRead]);
    let r = p.run(br#"{"objects":[]}"#, b"{}");
    assert!(matches!(&r, Err(Error::Permission(m)) if m.contains("settings")), "{r:?}");
    assert_eq!(storage::get("t.denied", storage::Area::Settings, "unit"), None, "nothing was written");
    // Granted, the same call works, and the value is the plug-in's own.
    p.grant(&[Permission::DocRead, Permission::Settings]).unwrap();
    p.run(br#"{"objects":[]}"#, b"{}").unwrap();
    assert_eq!(storage::get("t.denied", storage::Area::Settings, "unit").as_deref(), Some("mm"));
    assert_eq!(storage::get("t.other", storage::Area::Settings, "unit"), None);
    // A grant can't hold more than the manifest asks for.
    assert!(matches!(p.grant(&[Permission::Cache]), Err(Error::Permission(_))));
    // Taken back, the call is refused again.
    p.grant(&[Permission::DocRead]).unwrap();
    assert!(matches!(p.run(br#"{"objects":[]}"#, b"{}"), Err(Error::Permission(_))));
}

#[test]
fn progress_log_and_cancel_reach_the_host() {
    let extra = r#"(import "splinx" "sx_progress" (func $progress (param i32)))
        (import "splinx" "sx_log" (func $log (param i32 i32)))
        (import "splinx" "sx_cancelled" (func $cancelled (result i32)))
        (data (i32.const 0x9000) "half way")"#;
    // Reports 500, logs a line, then spins until the host says stop.
    let run = format!(
        "(call $progress (i32.const 500)) (call $log (i32.const 0x9000) (i32.const 8)) (block $done (loop $spin (br_if $done (call $cancelled)) (br $spin))) {}",
        tpl::ECHO
    );
    let p = Plugin::load(&build(&tpl::module(&manifest("t.progress", r#""progress""#), &run, extra, 1)), Limits::default()).unwrap();
    // Not granted: refused before it runs.
    assert!(matches!(p.run(b"{}", b"{}"), Err(Error::Permission(_))));
    p.grant(&[Permission::Progress]).unwrap();
    let control = Arc::new(RunControl::default());
    let c = control.clone();
    let stop = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        c.cancel();
    });
    let r = p.run_with(br#"{"objects":[]}"#, b"{}", &RunOptions { control: Some(control.clone()), limits: None });
    stop.join().unwrap();
    // Either the plug-in saw Cancel and returned, or the host stopped it between budget slices.
    assert!(r.is_ok() || matches!(r, Err(Error::Cancelled)), "{r:?}");
    assert_eq!(control.progress(), Some(0.5));
    assert_eq!(control.log(), ["half way"]);
}
