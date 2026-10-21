//! The agent log end to end (its own process, so turning it on reaches no other test): tool calls
//! through the MCP server land as JSON lines in the log folder, and recording costs the call next
//! to nothing.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use splinx_mcp::{Headless, Server, ToolResult, agent_log};

fn call(s: &mut Server, id: u64, tool: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string();
    serde_json::from_str(&s.handle_line(&line).unwrap()).unwrap()
}

fn records(dir: &std::path::Path) -> Vec<Value> {
    agent_log::log_files(dir)
        .iter()
        .flat_map(|(p, _, _)| std::fs::read_to_string(p).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect::<Vec<Value>>())
        .collect()
}

#[test]
fn calls_are_logged_and_cost_the_caller_almost_nothing() {
    let dir = std::env::temp_dir().join(format!("splinx-agent-log-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    agent_log::start(dir.clone());
    assert!(agent_log::enabled());

    let mut s = Server::new(Box::new(Headless::with_document()));
    call(&mut s, 1, "draw_shape", json!({"shape": "rect", "x": 0, "y": 0, "width": 10, "height": 10}));
    call(&mut s, 2, "no_such_tool", json!({}));
    call(&mut s, 3, "find_examples", json!({"query": "zzqx florbish wibblequark"}));
    agent_log::flush(Duration::from_secs(5));

    let recs = records(&dir);
    assert_eq!(recs.len(), 3, "{recs:#?}");
    assert_eq!(recs[0]["tool"], "draw_shape");
    assert_eq!(recs[0]["outcome"], "ok");
    assert_eq!(recs[0]["session"], agent_log::session());
    assert_eq!(recs[1]["outcome"], "error");
    assert!(recs[1]["error"]["message"].as_str().unwrap().contains("no_such_tool"), "{}", recs[1]);
    assert_eq!(recs[2]["weak_search"]["hits"], 0, "{}", recs[2]);

    // The cost on the call's thread: a typical script_run (a 6 kB script and its reply) recorded
    // many times over. The budget is 0.1 ms per call.
    let code = "from splinx import draw as sx\n".repeat(200);
    let args = json!({"code": code, "timeout": 120});
    let reply = ToolResult::text(json!({"state": "finished", "output": "done", "seconds": 1.5}).to_string());
    let n = 2000;
    let t = Instant::now();
    for _ in 0..n {
        agent_log::record("script_run", &args, agent_log::now_ms(), Duration::from_millis(5), &reply);
    }
    let per_call_ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    agent_log::flush(Duration::from_secs(30));
    eprintln!("agent log: {per_call_ms:.4} ms per recorded call");
    assert!(per_call_ms < 0.1, "recording took {per_call_ms} ms per call");
    let recs = records(&dir);
    assert_eq!(recs.len(), 3 + n);
    assert!(!recs.last().unwrap().to_string().contains("from splinx import draw as sx\nfrom"), "scripts aren't stored");
    let _ = std::fs::remove_dir_all(&dir);
}
