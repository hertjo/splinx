//! Safe Mode in its own test process: it is one switch for the whole process.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use splinx_plugins::safe_mode::{MARKER, crashed, on, set, start_launch, while_loading};
use splinx_plugins::{Error, Limits, Plugin, registry, wat as tpl};

#[test]
fn a_marker_left_behind_starts_the_next_launch_in_safe_mode() {
    let dir = std::env::temp_dir().join(format!("sx-safe-mode-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // A clean launch: no marker, Safe Mode off; a load leaves nothing behind.
    assert_eq!(start_launch(&dir, false), None);
    assert!(!on());
    assert_eq!(while_loading("tidy.wasm", || std::fs::read_to_string(dir.join(MARKER)).unwrap()), "tidy.wasm");
    assert!(!dir.join(MARKER).exists());
    // A launch that stopped while loading leaves it: the next one is in Safe Mode and says why.
    std::fs::write(dir.join(MARKER), "crashy.wasm").unwrap();
    assert_eq!(start_launch(&dir, false).as_deref(), Some("crashy.wasm"));
    assert!(on());
    assert_eq!(crashed().as_deref(), Some("crashy.wasm"));
    // The one after that starts normally; `--safe-mode` forces it.
    assert_eq!(start_launch(&dir, false), None);
    assert!(!on());
    start_launch(&dir, true);
    assert!(on());
    set(false);
    let _ = std::fs::remove_dir_all(&dir);
    nothing_installs_or_runs_in_safe_mode();
}

/// Part of the test above: Safe Mode is one switch for the process, so the two can't run apart.
fn nothing_installs_or_runs_in_safe_mode() {
    let m = r#"{"id":"test.safe","name":"Safe","version":"1","kind":"filter"}"#;
    let bytes = wat::parse_str(tpl::module(m, tpl::ECHO, "", 1)).unwrap();
    let p = registry::install_bytes(&bytes).unwrap();
    set(true);
    assert!(matches!(registry::install_bytes(&bytes), Err(Error::SafeMode)));
    assert!(matches!(registry::run(&p, b"{}", b"{}", &Default::default()), Err(Error::SafeMode)));
    set(false);
    assert!(registry::run(&p, br#"{"objects":[]}"#, b"{}", &Default::default()).is_ok());
    let _ = Plugin::load(&bytes, Limits::default()).unwrap();
}
