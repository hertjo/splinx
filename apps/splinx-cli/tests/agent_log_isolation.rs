//! The agent log records the agent panel's sessions only: a bare `splinx-cli mcp` (what tests and
//! scripts run) leaves the default log folder alone, and a session that opts in writes where
//! `SPLINX_AGENT_LOG_DIR` points.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_splinx-cli");

/// A fresh folder for one test.
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("splinx-agent-log-iso-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Run one tool call through `splinx-cli mcp --headless` with `home` as every default location
/// (HOME, APPDATA, XDG dirs) and the given extra environment.
fn one_call(home: &Path, env: &[(&str, &str)]) {
    let mut c = Command::new(BIN);
    c.args(["mcp", "--headless"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    for k in ["SPLINX_AGENT", "SPLINX_AGENT_LOG", "SPLINX_AGENT_LOG_DIR", "SPLINX_SUPPORT_DIR", "XDG_DATA_HOME", "XDG_CONFIG_HOME"] {
        c.env_remove(k);
    }
    c.env("HOME", home).env("APPDATA", home).env("USERPROFILE", home);
    for (k, v) in env {
        c.env(k, v);
    }
    let mut child = c.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"no_such_tool","arguments":{}}}"#;
    writeln!(stdin, "{call}").unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    assert!(line.contains("\"id\":1"), "{line}");
    drop(stdin);
    child.wait().unwrap();
}

/// Every file under `dir`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.path().is_dir() { stack.push(e.path()) } else { out.push(e.path()) }
        }
    }
    out
}

#[test]
fn a_bare_server_leaves_the_default_location_alone() {
    let home = temp("bare");
    one_call(&home, &[]);
    assert!(files(&home).is_empty(), "a bare `splinx-cli mcp` wrote {:?}", files(&home));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn an_agent_session_writes_only_where_it_is_told() {
    let home = temp("agent-home");
    let log = temp("agent-log");
    one_call(&home, &[("SPLINX_AGENT", "test-client"), ("SPLINX_AGENT_LOG_DIR", log.to_str().unwrap())]);
    assert!(files(&home).is_empty(), "the default location was touched: {:?}", files(&home));
    let written = files(&log);
    assert_eq!(written.len(), 1, "{written:?}");
    let text = std::fs::read_to_string(&written[0]).unwrap();
    assert!(text.contains("\"client\":\"test-client\"") && text.contains("no_such_tool"), "{text}");
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&log);
}

#[test]
fn turning_it_off_wins_over_an_agent_session() {
    let home = temp("off-home");
    let log = temp("off-log");
    one_call(&home, &[("SPLINX_AGENT", "test-client"), ("SPLINX_AGENT_LOG", "0"), ("SPLINX_AGENT_LOG_DIR", log.to_str().unwrap())]);
    assert!(files(&home).is_empty() && files(&log).is_empty());
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&log);
}
