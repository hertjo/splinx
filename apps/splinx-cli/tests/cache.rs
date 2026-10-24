// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `splinx-cli cache info|clear` against scratch folders (never the real caches).
use std::process::Command;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_splinx-cli");

/// Removed when the test ends, passed or not.
struct Scratch(std::path::PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn cli(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .env("SPLINX_CACHE_DIR", root.join("cache"))
        .env_remove("SPLINX_TEX_CACHE")
        .env_remove("SPLINX_CHEM_CACHE")
        .env("SPLINX_SUPPORT_DIR", root.join("support"))
        .env("HOME", root.join("home"))
        .env("USERPROFILE", root.join("home"))
        .output()
        .unwrap()
}

#[test]
fn cache_info_and_clear() {
    let s = Scratch(std::env::temp_dir().join(format!("splinx-cli-cache-{}", std::process::id())));
    let root = &s.0;
    std::fs::create_dir_all(root.join("cache/tex")).unwrap();
    std::fs::write(root.join("cache/tex/a.svg"), vec![b'x'; 2048]).unwrap();
    std::fs::create_dir_all(root.join("home/.cache/splinx-venv")).unwrap();
    std::fs::write(root.join("home/.cache/splinx-venv/pyvenv.cfg"), "home = /x\n").unwrap();

    let out = cli(root, &["cache", "info", "--json"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let tex = v.as_array().unwrap().iter().find(|i| i["id"] == "tex").unwrap();
    assert_eq!(tex["bytes"], 2048);
    assert_eq!(tex["cap"], 256 * 1024 * 1024);
    assert!(v.as_array().unwrap().iter().any(|i| i["id"] == "python"));

    let out = cli(root, &["cache", "clear", "all"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(root.join("cache/tex").is_dir() && !root.join("cache/tex/a.svg").exists());

    // Not only a cache: needs --yes.
    let out = cli(root, &["cache", "clear", "python"]);
    assert!(!out.status.success());
    assert!(root.join("home/.cache/splinx-venv/pyvenv.cfg").is_file());
    let out = cli(root, &["cache", "clear", "python", "--yes"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!root.join("home/.cache/splinx-venv").exists());

    assert!(!cli(root, &["cache", "clear", "nonsense"]).status.success());
}
