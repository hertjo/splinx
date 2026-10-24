//! `splinx-cli agent-log`: read the agent log back, import past sessions into it, turn it on/off.
//!
//! ```text
//! splinx-cli agent-log report [--since 7d] [--json] [--suggest] [--dir DIR]
//! splinx-cli agent-log import FILE|DIR... [--client NAME] [--dir DIR]
//! splinx-cli agent-log path | on | off
//! ```

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use splinx_mcp::agent_log::{self, Call, Sequencer, report};

pub const USAGE: &str = "\
  splinx-cli agent-log report [--since 7d] [--json] [--suggest] [--dir DIR]
      Summarise the agent log (the agent panel's MCP tool calls, kept on this machine): failure
      clusters with counts, sessions and an example each, python_help topics that don't exist,
      weak find_examples queries, tools by time taken, silent stretches and the run-retry rate per
      session. Markdown by default, --json for the data; --suggest adds a pointer per cluster.

  splinx-cli agent-log import FILE|DIR... [--client NAME] [--dir DIR]
      Add past agent sessions to the log: session transcripts in JSON lines (tool_use /
      tool_result blocks) whose Splinx tool calls are read; calls already in the log are skipped.

  splinx-cli agent-log path | on | off
      Print the log folder, or turn the log on or off (a `disabled` file in it).
";

pub fn run(args: &[String]) -> Result<(), String> {
    let mut dir: Option<PathBuf> = None;
    let mut since = "7d".to_string();
    let (mut as_json, mut suggest) = (false, false);
    let mut client: Option<String> = None;
    let mut rest: Vec<String> = vec![];
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => dir = Some(PathBuf::from(it.next().ok_or("--dir needs a folder")?)),
            "--since" => since = it.next().cloned().ok_or("--since needs a duration such as 7d, 12h or all")?,
            "--json" => as_json = true,
            "--suggest" => suggest = true,
            "--client" => client = Some(it.next().cloned().ok_or("--client needs a name")?),
            other => rest.push(other.to_string()),
        }
    }
    let dir = match dir {
        Some(d) => d,
        None => agent_log::log_dir().ok_or("no data folder for the agent log (set SPLINX_AGENT_LOG_DIR)")?,
    };
    match args.first().map(String::as_str) {
        Some("report") => {
            let since_ms = if since == "all" {
                0
            } else {
                let span = report::parse_since(&since).ok_or_else(|| format!("--since {since}: use e.g. 7d, 12h, 30m, 2w or all"))?;
                agent_log::now_ms().saturating_sub(span)
            };
            let records = report::load(&dir, since_ms);
            let r = report::build(&records, suggest);
            if as_json {
                outln!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            } else {
                out!("{}", report::markdown(&r));
            }
            Ok(())
        }
        Some("import") => {
            if rest.is_empty() {
                return Err("import needs transcript files or folders".into());
            }
            let (calls, sessions, written) = import(&rest, &dir, client.as_deref())?;
            outln!("{calls} Splinx tool calls in {sessions} session(s); {written} new records written to {}", dir.display());
            Ok(())
        }
        Some("path") => {
            outln!("{}", dir.display());
            Ok(())
        }
        Some("off") => {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(agent_log::DISABLED_FILE), "The agent log is off; `splinx-cli agent-log on` turns it back on.\n")
                .map_err(|e| e.to_string())?;
            outln!("agent log off ({})", dir.display());
            Ok(())
        }
        Some("on") => {
            let f = dir.join(agent_log::DISABLED_FILE);
            if f.exists() {
                std::fs::remove_file(&f).map_err(|e| e.to_string())?;
            }
            outln!("agent log on ({})", dir.display());
            Ok(())
        }
        _ => Err(format!("agent-log needs report, import, path, on or off\n\n{USAGE}")),
    }
}

/// The Splinx tool a client-side tool name runs (`mcp__splinx__script_run` → `script_run`).
fn splinx_tool(name: &str) -> Option<&str> {
    ["mcp__splinx__", "splinx__", "splinx/", "splinx."].iter().find_map(|p| name.strip_prefix(p))
}

/// The `.jsonl` files among `paths` (folders are searched, one level of subfolders too).
fn transcript_files(paths: &[String]) -> Vec<PathBuf> {
    let mut out = vec![];
    for p in paths {
        let p = Path::new(p);
        if p.is_dir() {
            let mut stack = vec![(p.to_path_buf(), 0)];
            while let Some((d, depth)) = stack.pop() {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let path = e.path();
                    if path.is_dir() && depth < 1 {
                        stack.push((path, depth + 1));
                    } else if path.extension().is_some_and(|x| x == "jsonl") {
                        out.push(path);
                    }
                }
            }
        } else if p.is_file() {
            out.push(p.to_path_buf());
        }
    }
    out.sort();
    out
}

/// The text of a tool result's content (a string or a list of text blocks).
fn result_text(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// Read Splinx tool calls out of one transcript: (session, calls in order).
fn read_transcript(path: &Path, client: Option<&str>) -> Vec<Call> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let mut uses: HashMap<String, (String, Value, u64)> = HashMap::new();
    let mut calls = vec![];
    let fallback = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    for line in text.lines() {
        let Ok(o) = serde_json::from_str::<Value>(line) else { continue };
        let at = o.get("timestamp").and_then(Value::as_str).and_then(agent_log::parse_iso);
        let session = o.get("sessionId").and_then(Value::as_str).unwrap_or(&fallback).to_string();
        let Some(blocks) = o.pointer("/message/content").and_then(Value::as_array) else { continue };
        for b in blocks {
            match b.get("type").and_then(Value::as_str) {
                Some("tool_use") => {
                    let (Some(id), Some(name)) = (b.get("id").and_then(Value::as_str), b.get("name").and_then(Value::as_str)) else { continue };
                    if let (Some(tool), Some(at)) = (splinx_tool(name), at) {
                        uses.insert(id.to_string(), (tool.to_string(), b.get("input").cloned().unwrap_or(Value::Null), at));
                    }
                }
                Some("tool_result") => {
                    let Some(id) = b.get("tool_use_id").and_then(Value::as_str) else { continue };
                    let Some((tool, args, started)) = uses.remove(id) else { continue };
                    let end = at.unwrap_or(started);
                    let text = result_text(b.get("content").unwrap_or(&Value::Null));
                    let is_error = b.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                    let mut notes = vec![("src".to_string(), json!("import"))];
                    if tool == "find_examples" && text.starts_with("No example matches") {
                        let q = args.get("query").and_then(Value::as_str).unwrap_or("");
                        notes.push(("weak_search".into(), json!({"query": agent_log::pyerr::cap(q, 120), "hits": 0})));
                    }
                    let keep = is_error || tool == "script_run";
                    calls.push(Call {
                        ts_ms: started,
                        session: session.clone(),
                        client: client.map(str::to_string),
                        tool,
                        args,
                        ms: end.saturating_sub(started) as f64,
                        is_error,
                        text: if keep { text } else { String::new() },
                        notes,
                    });
                }
                _ => {}
            }
        }
    }
    calls.sort_by_key(|c| c.ts_ms);
    calls
}

/// Import transcripts into the log in `dir`: (calls read, sessions, records written).
fn import(paths: &[String], dir: &Path, client: Option<&str>) -> Result<(usize, usize, usize), String> {
    let mut calls: Vec<Call> = transcript_files(paths).iter().flat_map(|p| read_transcript(p, client)).collect();
    calls.sort_by(|a, b| a.session.cmp(&b.session).then(a.ts_ms.cmp(&b.ts_ms)));
    let sessions: HashSet<&str> = calls.iter().map(|c| c.session.as_str()).collect();
    let n_sessions = sessions.len();
    // What the log already has, so importing twice adds nothing.
    let existing: HashSet<(String, String, String)> = report::load(dir, 0)
        .iter()
        .map(|r| {
            let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            (s("session"), s("ts"), s("tool"))
        })
        .collect();
    let mut seq = Sequencer::default();
    let mut by_day: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in &calls {
        let mut rec = agent_log::build_record(c);
        seq.apply(&mut rec);
        let key = (c.session.clone(), agent_log::iso(c.ts_ms), c.tool.clone());
        if existing.contains(&key) {
            continue;
        }
        by_day.entry(agent_log::day_of(c.ts_ms)).or_default().push(rec.to_string());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut written = 0;
    for (day, lines) in by_day {
        let path = dir.join(format!("{day}.jsonl"));
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for l in &lines {
            writeln!(f, "{l}").map_err(|e| format!("{}: {e}", path.display()))?;
        }
        written += lines.len();
    }
    Ok((calls.len(), n_sessions, written))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcripts_import_once_with_failures_parsed() {
        let root = std::env::temp_dir().join(format!("splinx-agent-log-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let tb = "! Traceback (most recent call last):\n!   File \"s.py\", line 4, in <module>\n!     sx.nosuch(1)\n! AttributeError: module 'splinx.draw' has no attribute 'nosuch'";
        let lines = [
            json!({"sessionId": "abc", "timestamp": "2026-10-21T18:00:00.000Z", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "mcp__splinx__script_run", "input": {"code": "from splinx import draw as sx\nsx.nosuch(1)"}}]}}),
            json!({"sessionId": "abc", "timestamp": "2026-10-21T18:00:02.500Z", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": json!({"state": "failed", "output": tb}).to_string()}]}}),
            json!({"sessionId": "abc", "timestamp": "2026-10-21T18:00:10.000Z", "message": {"content": [{"type": "tool_use", "id": "t2", "name": "mcp__splinx__script_run", "input": {"code": "from splinx import draw as sx\nsx.poly([(0,0),(1,1)])"}}]}}),
            json!({"sessionId": "abc", "timestamp": "2026-10-21T18:00:11.000Z", "message": {"content": [{"type": "tool_result", "tool_use_id": "t2", "content": [{"type": "text", "text": "{\"state\": \"finished\"}"}]}]}}),
            json!({"sessionId": "abc", "timestamp": "2026-10-21T18:00:12.000Z", "message": {"content": [{"type": "tool_use", "id": "t3", "name": "Bash", "input": {}}]}}),
        ];
        let file = root.join("t.jsonl");
        std::fs::write(&file, lines.iter().map(Value::to_string).collect::<Vec<_>>().join("\n")).unwrap();
        let log = root.join("log");
        let paths = vec![root.to_string_lossy().into_owned()];
        assert_eq!(import(&paths, &log, Some("x")).unwrap(), (2, 1, 2));
        assert_eq!(import(&paths, &log, Some("x")).unwrap().2, 0, "a second import adds nothing");
        let recs = report::load(&log, 0);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0]["outcome"], "failed_run");
        assert_eq!(recs[0]["error"]["symbol"], "splinx.draw.nosuch");
        assert_eq!(recs[0]["ms"], 2500.0);
        assert_eq!(recs[0]["src"], "import");
        assert_eq!(recs[1]["retry_of"]["seq"], 1);
        assert_eq!(recs[1]["retry_of"]["same_args"], false);
        assert!(!recs[1].to_string().contains("sx.poly"), "only a script's first line is kept: {}", recs[1]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
