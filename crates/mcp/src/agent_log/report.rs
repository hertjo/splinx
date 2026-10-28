//! `splinx-cli agent-log report`: the log read back, grouped so it can be reviewed. Failures
//! cluster by signature (exception, category and API name or normalised message); help topics
//! that don't exist, weak example searches, slow tools, silent stretches and the run-retry rate
//! per session get their own sections. Nothing here acts on the data: it only reads it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use serde_json::{Value, json};

use super::{log_files, parse_iso};

/// A gap between two calls of one session longer than this counts as a silent stretch.
pub const SILENT_MS: u64 = 60_000;

/// Every record in `dir` that started at or after `since_ms`, oldest first.
pub fn load(dir: &Path, since_ms: u64) -> Vec<Value> {
    let since_day = super::day_of(since_ms);
    let mut out: Vec<Value> = log_files(dir)
        .into_iter()
        .filter(|(_, day, _)| *day >= since_day)
        .filter_map(|(p, _, _)| std::fs::read_to_string(p).ok())
        .flat_map(|t| t.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect::<Vec<_>>())
        .filter(|r| ts(r) >= since_ms)
        .collect();
    out.sort_by_key(ts);
    out
}

/// `7d`, `12h`, `30m` → milliseconds.
pub fn parse_since(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit())?);
    let n: u64 = num.parse().ok()?;
    let ms = match unit {
        "d" => 86_400_000,
        "h" => 3_600_000,
        "m" => 60_000,
        "w" => 7 * 86_400_000,
        _ => return None,
    };
    n.checked_mul(ms)
}

fn ts(r: &Value) -> u64 {
    r.get("ts").and_then(Value::as_str).and_then(parse_iso).unwrap_or(0)
}

fn s<'a>(r: &'a Value, path: &str) -> &'a str {
    r.pointer(path).and_then(Value::as_str).unwrap_or("")
}

fn is_failure(r: &Value) -> bool {
    matches!(s(r, "/outcome"), "error" | "failed_run" | "timeout")
}

/// A failure's signature: the record's own, or one made the same way for older records.
pub fn signature(r: &Value) -> String {
    let sig = s(r, "/error/sig");
    if !sig.is_empty() {
        return sig.to_string();
    }
    let e = r.get("error").cloned().unwrap_or(Value::Null);
    super::signature_of(s(&e, "/type"), s(&e, "/category"), e.get("symbol").and_then(Value::as_str), s(&e, "/message"))
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted.get(i).copied().unwrap_or(0.0)
}

/// The report as JSON.
pub fn build(records: &[Value], suggest: bool) -> Value {
    let sessions: BTreeSet<&str> = records.iter().map(|r| s(r, "/session")).collect();
    let failures: Vec<&Value> = records.iter().filter(|r| is_failure(r)).collect();

    // Failure clusters.
    let mut clusters: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for r in &failures {
        clusters.entry(signature(r)).or_default().push(r);
    }
    // Which failures were retried (the next call of the tool links back) and fixed (that retry was ok).
    let mut retried: HashMap<(String, u64), &Value> = HashMap::new();
    for r in records {
        if let Some(of) = r.pointer("/retry_of/seq").and_then(Value::as_u64) {
            retried.insert((s(r, "/session").to_string(), of), r);
        }
    }
    let mut cluster_list: Vec<Value> = clusters
        .iter()
        .map(|(sig, rs)| {
            let sess: BTreeSet<&str> = rs.iter().map(|r| s(r, "/session")).collect();
            let tools: BTreeSet<&str> = rs.iter().map(|r| s(r, "/tool")).collect();
            let (mut n_retried, mut n_fixed) = (0, 0);
            for r in rs {
                if let Some(seq) = r.get("seq").and_then(Value::as_u64)
                    && let Some(next) = retried.get(&(s(r, "/session").to_string(), seq))
                {
                    n_retried += 1;
                    if !is_failure(next) && s(next, "/outcome") != "miss" {
                        n_fixed += 1;
                    }
                }
            }
            let ex = rs.last().map_or(Value::Null, |r| {
                json!({"ts": r["ts"], "session": r["session"], "tool": r["tool"], "message": r.pointer("/error/message"), "frame": r.pointer("/error/frame"), "lib_frame": r.pointer("/error/lib_frame")})
            });
            let e = rs.last().and_then(|r| r.get("error")).cloned().unwrap_or(Value::Null);
            let mut c = json!({
                "signature": sig,
                "type": e.get("type"),
                "category": e.get("category"),
                "symbol": e.get("symbol"),
                "count": rs.len(),
                "sessions": sess.len(),
                "tools": tools,
                "first": rs.first().map(|r| r["ts"].clone()),
                "last": rs.last().map(|r| r["ts"].clone()),
                "retried": n_retried,
                "fixed_by_retry": n_fixed,
                "example": ex,
            });
            if suggest && let Some(h) = suggestion(&e) {
                c["suggestion"] = json!(h);
            }
            c
        })
        .collect();
    cluster_list.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()).then(b["sessions"].as_u64().cmp(&a["sessions"].as_u64())));

    // python_help topics that don't exist.
    let mut misses: BTreeMap<String, (u64, Value)> = BTreeMap::new();
    for r in
        records.iter().filter(|r| r.get("help_miss").is_some() || (s(r, "/tool") == "python_help" && s(r, "/error/category") == "missing_attribute"))
    {
        let topic = r.pointer("/help_miss/topic").or_else(|| r.pointer("/args/topic")).and_then(Value::as_str).unwrap_or("").to_string();
        let close = r.pointer("/help_miss/close").cloned().unwrap_or(Value::Null);
        let e = misses.entry(topic).or_insert((0, Value::Null));
        e.0 += 1;
        if !close.is_null() {
            e.1 = close;
        }
    }
    let mut miss_list: Vec<Value> = misses.into_iter().map(|(t, (n, close))| json!({"topic": t, "count": n, "closest": close})).collect();
    miss_list.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()));

    // find_examples queries that matched badly.
    let mut weak: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for r in records.iter().filter_map(|r| r.get("weak_search")) {
        let e = weak.entry(s(r, "/query").to_string()).or_insert((0, 0));
        e.0 += 1;
        e.1 = r.get("hits").and_then(Value::as_u64).unwrap_or(0);
    }
    let mut weak_list: Vec<Value> = weak.into_iter().map(|(q, (n, hits))| json!({"query": q, "count": n, "hits": hits})).collect();
    weak_list.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()));

    // Tools by time taken. Calls and failures count every call; the times only those logged live: an imported
    // session's time runs from the model asking for a tool to its result, and so takes in the user approving the
    // call (a first call waited over three minutes for that).
    let mut by_tool: BTreeMap<&str, (u64, Vec<f64>)> = BTreeMap::new();
    let mut fails_by_tool: HashMap<&str, u64> = HashMap::new();
    for r in records {
        let e = by_tool.entry(s(r, "/tool")).or_default();
        e.0 += 1;
        if s(r, "/src") != "import" {
            e.1.push(r.get("ms").and_then(Value::as_f64).unwrap_or(0.0));
        }
        if is_failure(r) {
            *fails_by_tool.entry(s(r, "/tool")).or_default() += 1;
        }
    }
    let untimed = records.iter().filter(|r| s(r, "/src") == "import").count();
    let mut tools: Vec<Value> = by_tool
        .into_iter()
        .map(|(t, (calls, mut ms))| {
            ms.sort_by(f64::total_cmp);
            let slow = ms.iter().filter(|m| **m >= super::SLOW_MS).count();
            let time = |v: f64| if ms.is_empty() { Value::Null } else { json!(v.round()) };
            json!({"tool": t, "calls": calls, "timed": ms.len(), "failures": fails_by_tool.get(t).copied().unwrap_or(0), "p50_ms": time(percentile(&ms, 0.5)), "p95_ms": time(percentile(&ms, 0.95)), "max_ms": time(ms.last().copied().unwrap_or(0.0)), "slow": slow})
        })
        .collect();
    tools.sort_by(|a, b| b["p95_ms"].as_f64().unwrap_or(0.0).total_cmp(&a["p95_ms"].as_f64().unwrap_or(0.0)));

    // Sessions: script runs, failed runs, retries and the silent stretches between calls.
    let mut per: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for r in records {
        per.entry(s(r, "/session")).or_default().push(r);
    }
    let mut gaps: Vec<Value> = vec![];
    let session_list: Vec<Value> = per
        .iter()
        .map(|(sess, rs)| {
            let runs: Vec<&&Value> = rs.iter().filter(|r| s(r, "/tool") == "script_run").collect();
            let failed = runs.iter().filter(|r| is_failure(r)).count();
            let retries = rs.iter().filter(|r| r.get("retry_of").is_some()).count();
            let mut longest = 0u64;
            for w in rs.windows(2) {
                let end = ts(w[0]) + w[0].get("ms").and_then(Value::as_f64).unwrap_or(0.0) as u64;
                let gap = ts(w[1]).saturating_sub(end);
                longest = longest.max(gap);
                if gap >= SILENT_MS {
                    gaps.push(json!({"session": sess, "after": w[0]["tool"], "before": w[1]["tool"], "at": w[0]["ts"], "seconds": gap / 1000}));
                }
            }
            json!({
                "session": sess,
                "client": rs.first().and_then(|r| r.get("client")),
                "start": rs.first().map(|r| r["ts"].clone()),
                "calls": rs.len(),
                "script_runs": runs.len(),
                "failed_runs": failed,
                "run_failure_rate": if runs.is_empty() { 0.0 } else { (failed as f64 / runs.len() as f64 * 100.0).round() / 100.0 },
                "retries": retries,
                "longest_silence_s": longest / 1000,
            })
        })
        .collect();
    gaps.sort_by(|a, b| b["seconds"].as_u64().cmp(&a["seconds"].as_u64()));
    gaps.truncate(10);

    json!({
        "from": records.first().map(|r| r["ts"].clone()),
        "to": records.last().map(|r| r["ts"].clone()),
        "calls": records.len(),
        "sessions": sessions.len(),
        "failures": failures.len(),
        "clusters": cluster_list,
        "help_misses": miss_list,
        "weak_searches": weak_list,
        "tools": tools,
        "untimed_imported": untimed,
        "silent_stretches": gaps,
        "per_session": session_list,
    })
}

/// A short pointer for a cluster, from its category (a reading aid; nothing is changed).
fn suggestion(e: &Value) -> Option<String> {
    let sym = e.get("symbol").and_then(Value::as_str)?;
    let close: Vec<&str> = e.get("close").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    Some(match s(e, "/category") {
        "missing_attribute" if !close.is_empty() => {
            format!("`{sym}` doesn't exist; closest: {}. An alias or a mention in the docs may help.", close.join(", "))
        }
        "missing_attribute" => format!("`{sym}` doesn't exist: consider adding it or naming the right call in the docs."),
        "method_not_called" => format!("`{sym}` was used as a value but is a method: say so in its doc (or make it a property)."),
        "not_callable" => format!("`{sym}` was called but is a value or property: say so in its doc."),
        "unexpected_kwarg" | "missing_argument" | "wrong_arguments" => {
            format!("`{sym}`: the model guessed the parameters wrong; check its signature in python_help.")
        }
        _ => return None,
    })
}

fn cell(v: &Value) -> String {
    match v {
        Value::String(s) => s.replace('|', "\\|").replace('\n', " "),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The report as Markdown, for reading.
pub fn markdown(r: &Value) -> String {
    let mut o = String::new();
    o.push_str("# Agent log report\n\n");
    o.push_str(&format!(
        "{} calls in {} sessions, {} failures ({} to {}).\n",
        r["calls"],
        r["sessions"],
        r["failures"],
        cell(&r["from"]),
        cell(&r["to"])
    ));
    let list = |k: &str| r.get(k).and_then(Value::as_array).cloned().unwrap_or_default();

    o.push_str("\n## Failure clusters\n\n");
    let clusters = list("clusters");
    if clusters.is_empty() {
        o.push_str("None.\n");
    }
    for (i, c) in clusters.iter().enumerate() {
        o.push_str(&format!(
            "{}. **`{}`** ×{} in {} session(s), tools {}; first {}, last {}; retried {}, fixed by the retry {}\n",
            i + 1,
            c["signature"].as_str().unwrap_or(""),
            c["count"],
            c["sessions"],
            c["tools"].as_array().map(|t| t.iter().map(cell).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
            cell(&c["first"]),
            cell(&c["last"]),
            c["retried"],
            c["fixed_by_retry"]
        ));
        let ex = &c["example"];
        o.push_str(&format!("   - e.g. `{}`", cell(&ex["message"])));
        if !ex["frame"].is_null() {
            o.push_str(&format!(" at `{}`", cell(&ex["frame"])));
        }
        if !ex["lib_frame"].is_null() {
            o.push_str(&format!(" (in `{}`)", cell(&ex["lib_frame"])));
        }
        o.push('\n');
        if let Some(sg) = c.get("suggestion").and_then(Value::as_str) {
            o.push_str(&format!("   - suggestion: {sg}\n"));
        }
    }

    let misses = list("help_misses");
    o.push_str("\n## python_help topics that don't exist\n\n");
    if misses.is_empty() {
        o.push_str("None.\n");
    }
    for m in &misses {
        let close = m["closest"].as_array().map(|a| a.iter().map(cell).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        o.push_str(&format!(
            "- `{}` ×{}{}\n",
            cell(&m["topic"]),
            m["count"],
            if close.is_empty() { String::new() } else { format!(" (closest: {close})") }
        ));
    }

    let weak = list("weak_searches");
    o.push_str("\n## find_examples queries with weak or no matches\n\n");
    if weak.is_empty() {
        o.push_str("None.\n");
    }
    for w in &weak {
        o.push_str(&format!("- \"{}\" ×{} ({} hits)\n", cell(&w["query"]), w["count"], w["hits"]));
    }

    o.push_str("\n## Tools by time taken\n\n");
    if let Some(n) = r["untimed_imported"].as_u64().filter(|n| *n > 0) {
        o.push_str(&format!(
            "Times from calls logged live only: {n} imported calls count as calls but aren't timed (their times take in the user approving each call).\n\n"
        ));
    }
    o.push_str("| tool | calls | failures | p50 ms | p95 ms | max ms | slow |\n|---|---|---|---|---|---|---|\n");
    let ms = |v: &Value| if v.is_null() { "–".to_string() } else { v.to_string() };
    for t in list("tools") {
        o.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            cell(&t["tool"]),
            t["calls"],
            t["failures"],
            ms(&t["p50_ms"]),
            ms(&t["p95_ms"]),
            ms(&t["max_ms"]),
            t["slow"]
        ));
    }

    let gaps = list("silent_stretches");
    o.push_str(&format!("\n## Silent stretches (no tool call for over {} s)\n\n", SILENT_MS / 1000));
    if gaps.is_empty() {
        o.push_str("None.\n");
    }
    for g in &gaps {
        o.push_str(&format!(
            "- {} s after `{}`, before `{}` ({}, session {})\n",
            g["seconds"],
            cell(&g["after"]),
            cell(&g["before"]),
            cell(&g["at"]),
            cell(&g["session"])
        ));
    }

    o.push_str("\n## Sessions\n\n| session | start | calls | script runs | failed | failure rate | retries | longest silence s |\n|---|---|---|---|---|---|---|---|\n");
    for p in list("per_session") {
        o.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            cell(&p["session"]),
            cell(&p["start"]),
            p["calls"],
            p["script_runs"],
            p["failed_runs"],
            p["run_failure_rate"],
            p["retries"],
            p["longest_silence_s"]
        ));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(seq: u64, ts: &str, tool: &str, outcome: &str, extra: Value) -> Value {
        let mut r = json!({"v": 1, "ts": ts, "session": "s1", "seq": seq, "tool": tool, "ms": 100.0, "outcome": outcome});
        if let (Some(o), Some(e)) = (r.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        r
    }

    #[test]
    fn failures_cluster_and_retries_are_counted() {
        let err = json!({"error": {"type": "AttributeError", "category": "missing_attribute", "symbol": "splinx.draw.line", "message": "module 'splinx.draw' has no attribute 'line'", "sig": "AttributeError|missing_attribute|splinx.draw.line"}});
        let records = vec![
            rec(1, "2026-10-21T18:00:00.000Z", "script_run", "failed_run", err.clone()),
            rec(2, "2026-10-21T18:00:05.000Z", "script_run", "failed_run", {
                let mut e = err.clone();
                e["retry_of"] = json!({"seq": 1});
                e
            }),
            rec(3, "2026-10-21T18:03:00.000Z", "script_run", "ok", json!({"retry_of": {"seq": 2}})),
            rec(4, "2026-10-21T18:03:01.000Z", "python_help", "miss", json!({"help_miss": {"topic": "polyline", "close": ["poly"]}})),
            rec(5, "2026-10-21T18:03:02.000Z", "find_examples", "ok", json!({"weak_search": {"query": "zebra", "hits": 0}})),
        ];
        let r = build(&records, true);
        assert_eq!(r["failures"], 2);
        let c = &r["clusters"][0];
        assert_eq!((c["count"].as_u64(), c["retried"].as_u64(), c["fixed_by_retry"].as_u64()), (Some(2), Some(2), Some(1)));
        assert!(c["suggestion"].as_str().unwrap().contains("splinx.draw.line"));
        assert_eq!(r["help_misses"][0]["topic"], "polyline");
        assert_eq!(r["weak_searches"][0]["query"], "zebra");
        assert_eq!(r["silent_stretches"][0]["seconds"], 174);
        assert_eq!(r["per_session"][0]["run_failure_rate"], 0.67);
        let md = markdown(&r);
        assert!(md.contains("**`AttributeError|missing_attribute|splinx.draw.line`** ×2"), "{md}");
        assert!(md.contains("`polyline` ×1 (closest: poly)"), "{md}");
    }

    #[test]
    fn imported_calls_count_but_only_live_ones_are_timed() {
        // an imported first call waited 194 s for the user to approve it; two live calls took 100 ms
        let records = vec![
            rec(1, "2026-10-21T18:00:00.000Z", "find_examples", "ok", json!({"ms": 194_000.0, "src": "import"})),
            rec(2, "2026-10-22T18:00:00.000Z", "find_examples", "ok", json!({})),
            rec(3, "2026-10-22T18:00:01.000Z", "find_examples", "ok", json!({})),
            rec(4, "2026-10-21T18:00:02.000Z", "open_panel", "ok", json!({"ms": 193_000.0, "src": "import"})),
        ];
        let r = build(&records, false);
        let tool = |name: &str| r["tools"].as_array().unwrap().iter().find(|t| t["tool"] == name).unwrap().clone();
        let fe = tool("find_examples");
        assert_eq!((fe["calls"].as_u64(), fe["timed"].as_u64()), (Some(3), Some(2)));
        assert_eq!(fe["max_ms"], 100.0);
        assert_eq!(fe["slow"], 0);
        // only imported: counted, not timed
        let op = tool("open_panel");
        assert_eq!(op["calls"], 1);
        assert!(op["p95_ms"].is_null());
        assert_eq!(r["untimed_imported"], 2);
        let md = markdown(&r);
        assert!(md.contains("2 imported calls count as calls but aren't timed"), "{md}");
        assert!(md.contains("| open_panel | 1 | 0 | – | – | – | 0 |"), "{md}");
    }

    #[test]
    fn since_durations() {
        assert_eq!(parse_since("7d"), Some(7 * 86_400_000));
        assert_eq!(parse_since("12h"), Some(12 * 3_600_000));
        assert_eq!(parse_since("x"), None);
        assert_eq!(parse_since("5y"), None);
    }
}
