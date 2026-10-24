//! The agent log: one compact line per MCP tool call, kept on this machine so that failed calls,
//! help topics that don't exist, searches that found nothing and slow tools can be reviewed
//! (`splinx-cli agent-log report`) and turned into better descriptions, aliases and examples.
//!
//! - **What:** the time, the session (one MCP server process), the tool, a short summary of its
//!   arguments (a script's length, hash and first line, never the script), the duration, the
//!   outcome and, for failures, the exception, its message, the frame and the `splinx` name involved.
//! - **Where:** `<data dir>/agent-log/YYYY-MM-DD.jsonl` (UTC days; see [`log_dir`]). Files older
//!   than [`KEEP_DAYS`] days go, then the oldest until the folder is under [`MAX_TOTAL`] bytes.
//! - **Cost:** the call's thread only copies the arguments and hands them over; a background thread
//!   summarises, parses and writes.
//! - **Who:** the agent panel's sessions (the app sets `SPLINX_AGENT` for the server it starts);
//!   another client opts in with `SPLINX_AGENT_LOG=1`. A bare `splinx-cli mcp` (tests, scripts)
//!   records nothing.
//! - **Off:** `SPLINX_AGENT_LOG=0` (or `off`), or a `disabled` file in the folder
//!   (`splinx-cli agent-log off`). Nothing is ever sent anywhere.
//!
//! The binary turns it on ([`install`]); the library on its own records nothing, so tests and
//! embedders don't write into the user's folder.

pub mod pyerr;
pub mod report;

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::tools::ToolResult;

/// The record schema's version (`v`), raised when a field changes meaning or goes away.
pub const SCHEMA: u64 = 1;
/// Days of logs kept.
pub const KEEP_DAYS: u64 = 30;
/// Bytes of logs kept, all days together.
pub const MAX_TOTAL: u64 = 50 * 1024 * 1024;
/// Bytes one day's file may grow to; later calls that day aren't written.
pub const MAX_DAY: u64 = 10 * 1024 * 1024;
/// A call slower than this is marked `slow` (override: `SPLINX_AGENT_LOG_SLOW_MS`).
pub const SLOW_MS: f64 = 30_000.0;
/// The file whose presence turns the log off.
pub const DISABLED_FILE: &str = "disabled";
/// Result text kept for parsing a failure, at most.
const MAX_TEXT: usize = 64 * 1024;

/// One tool call, as handed to the writer.
#[derive(Clone, Debug, Default)]
pub struct Call {
    /// Start, milliseconds since the Unix epoch.
    pub ts_ms: u64,
    pub session: String,
    /// The client that runs the session, as the app names it (`SPLINX_AGENT`).
    pub client: Option<String>,
    pub tool: String,
    pub args: Value,
    pub ms: f64,
    pub is_error: bool,
    /// The result's text when it may hold a failure (errors, `script_run`); else empty.
    pub text: String,
    /// What the tool itself noted ([`note`]): a help miss, a weak search, a run's traceback.
    pub notes: Vec<(String, Value)>,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static WRITER: OnceLock<Option<Sender<Msg>>> = OnceLock::new();
static SESSION: OnceLock<String> = OnceLock::new();

thread_local! {
    static NOTES: RefCell<Vec<(String, Value)>> = const { RefCell::new(Vec::new()) };
}

enum Msg {
    Call(Box<Call>),
    Flush(Sender<()>),
}

/// The folder the log lives in: `$SPLINX_AGENT_LOG_DIR` when set; else `agent-log` in Splinx's
/// data folder (`~/Library/Application Support/Splinx` on macOS, `%APPDATA%\Splinx` on Windows,
/// `$XDG_DATA_HOME/splinx` or `~/.local/share/splinx` elsewhere).
pub fn log_dir() -> Option<PathBuf> {
    splinx_engine::storage::agent_log_dir()
}

/// Whether the environment turns the log off (`SPLINX_AGENT_LOG=0|off|false|no`).
pub fn env_disabled() -> bool {
    std::env::var("SPLINX_AGENT_LOG").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Whether this process should record: the agent panel's sessions (it sets `SPLINX_AGENT`), or
/// any server run with `SPLINX_AGENT_LOG=1`. A bare `splinx-cli mcp` (a test, a script) records
/// nothing, so test runs never reach the user's log.
pub fn env_wanted() -> bool {
    if env_disabled() {
        return false;
    }
    let explicit = std::env::var("SPLINX_AGENT_LOG").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    explicit || std::env::var("SPLINX_AGENT").is_ok_and(|v| !v.trim().is_empty())
}

/// Whether the log is off in `dir` (its `disabled` file).
pub fn dir_disabled(dir: &Path) -> bool {
    dir.join(DISABLED_FILE).exists()
}

/// Start recording for this process, unless the log is turned off. The binary calls this once.
pub fn install() {
    if !env_wanted() {
        return;
    }
    let Some(dir) = log_dir() else { return };
    if dir_disabled(&dir) {
        return;
    }
    start(dir);
}

/// Start the writer on `dir` (tests use their own folder).
pub fn start(dir: PathBuf) {
    let sender = WRITER.get_or_init(|| {
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("agent-log".into()).spawn(move || writer(&dir, &rx));
        spawned.is_ok().then_some(tx)
    });
    ENABLED.store(sender.is_some(), Ordering::Relaxed);
}

/// Whether calls are being recorded.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Note something about the call in progress (only kept when recording): a help topic that
/// doesn't exist, a search that matched badly, the full traceback of a failed run.
pub fn note(key: &str, value: Value) {
    if enabled() {
        NOTES.with(|n| n.borrow_mut().push((key.to_string(), value)));
    }
}

fn take_notes() -> Vec<(String, Value)> {
    NOTES.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// This process's session id: its start time and process id, in hex.
pub fn session() -> &'static str {
    SESSION.get_or_init(|| format!("{:x}-{:x}", now_ms(), std::process::id()))
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Record one finished tool call (a no-op unless recording).
pub fn record(tool: &str, args: &Value, started_ms: u64, took: Duration, result: &ToolResult) {
    if !enabled() {
        take_notes();
        return;
    }
    let notes = take_notes();
    let text = if result.is_error || tool == "script_run" { first_text(result, MAX_TEXT) } else { String::new() };
    let call = Call {
        ts_ms: started_ms,
        session: session().to_string(),
        client: std::env::var("SPLINX_AGENT").ok().filter(|s| !s.is_empty()),
        tool: tool.to_string(),
        args: args.clone(),
        ms: took.as_secs_f64() * 1000.0,
        is_error: result.is_error,
        text,
        notes,
    };
    if let Some(Some(tx)) = WRITER.get() {
        // The writer gone (it failed to start a file) only means nothing is recorded.
        let _ = tx.send(Msg::Call(Box::new(call)));
    }
}

/// The first text block of a result, cut to `max` bytes (on a character boundary).
fn first_text(r: &ToolResult, max: usize) -> String {
    let t = r.content.iter().find_map(|c| c.get("text").and_then(Value::as_str)).unwrap_or("");
    if t.len() <= max {
        return t.to_string();
    }
    let mut end = max;
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    t[..end].to_string()
}

/// Wait (at most `timeout`) until everything recorded so far is written.
pub fn flush(timeout: Duration) {
    if let Some(Some(tx)) = WRITER.get() {
        let (done, wait) = channel();
        if tx.send(Msg::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(timeout);
        }
    }
}

fn writer(dir: &Path, rx: &Receiver<Msg>) {
    let _ = std::fs::create_dir_all(dir);
    prune(dir, now_ms(), KEEP_DAYS, MAX_TOTAL);
    let mut open: Option<(String, File, u64)> = None;
    let mut seq = Sequencer::default();
    for msg in rx {
        let call = match msg {
            Msg::Call(c) => c,
            Msg::Flush(done) => {
                if let Some((_, f, _)) = open.as_mut() {
                    let _ = f.flush();
                }
                let _ = done.send(());
                continue;
            }
        };
        let mut rec = build_record(&call);
        seq.apply(&mut rec);
        let day = day_of(call.ts_ms);
        if open.as_ref().is_none_or(|(d, _, _)| *d != day) {
            let path = dir.join(format!("{day}.jsonl"));
            open = OpenOptions::new().create(true).append(true).open(&path).ok().map(|f| {
                let len = f.metadata().map_or(0, |m| m.len());
                (day.clone(), f, len)
            });
        }
        let Some((_, file, len)) = open.as_mut() else { continue };
        let mut line = rec.to_string();
        line.push('\n');
        if *len + line.len() as u64 > MAX_DAY {
            continue;
        }
        // One write per line: sessions running at once append to the same file without tearing lines.
        if file.write_all(line.as_bytes()).is_ok() {
            *len += line.len() as u64;
        }
    }
}

/// The log files in `dir`, oldest first: (path, day, size).
pub fn log_files(dir: &Path) -> Vec<(PathBuf, String, u64)> {
    let mut out: Vec<(PathBuf, String, u64)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let day = name.strip_suffix(".jsonl")?;
            (day.len() == 10 && day.chars().all(|c| c.is_ascii_digit() || c == '-'))
                .then(|| (e.path(), day.to_string(), e.metadata().map_or(0, |m| m.len())))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Delete days older than `keep_days`, then the oldest days until the rest fit in `max_total`.
pub fn prune(dir: &Path, now: u64, keep_days: u64, max_total: u64) {
    let oldest = day_of(now.saturating_sub(keep_days * 86_400_000));
    let mut files = log_files(dir);
    files.retain(|(path, day, _)| {
        if *day < oldest {
            let _ = std::fs::remove_file(path);
            false
        } else {
            true
        }
    });
    let mut total: u64 = files.iter().map(|f| f.2).sum();
    for (path, _, size) in files {
        if total <= max_total {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

/// Days since 1970-01-01 → (year, month, day), proleptic Gregorian.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `YYYY-MM-DD` (UTC) of a time in Unix milliseconds.
pub fn day_of(ms: u64) -> String {
    let (y, m, d) = civil((ms / 86_400_000) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ` of a time in Unix milliseconds.
pub fn iso(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}T{:02}:{:02}:{:02}.{:03}Z", day_of(ms), (s / 3600) % 24, (s / 60) % 60, s % 60, ms % 1000)
}

/// Unix milliseconds of an ISO 8601 UTC time (`2026-10-21T18:09:15.762Z`); `None` if it isn't one.
pub fn parse_iso(s: &str) -> Option<u64> {
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, sec) = (num(11, 13).unwrap_or(0), num(14, 16).unwrap_or(0), num(17, 19).unwrap_or(0));
    let frac = s.get(19..).and_then(|r| r.strip_prefix('.')).map_or(0, |r| {
        let digits: String = r.chars().take_while(char::is_ascii_digit).take(3).collect();
        format!("{digits:0<3}").parse::<i64>().unwrap_or(0)
    });
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from civil (inverse of `civil`).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let mp = if mo > 2 { mo - 3 } else { mo + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(((days * 24 + h) * 60 + mi) * 60 * 1000 + sec * 1000 + frac).ok()
}

/// FNV-1a, 64-bit: a script's fingerprint, to tell reruns of the same script apart from new ones.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// A short, content-free summary of a tool's arguments: numbers and flags as they are, short
/// strings as they are, long strings as their length, hash and the start of their first line,
/// lists and objects by size. A script (`code`) is never kept, only its length, hash and first line.
pub fn summarise_args(args: &Value) -> Value {
    let Some(o) = args.as_object() else { return Value::Null };
    let mut out = Map::new();
    for (k, v) in o.iter().take(16) {
        let s = match v {
            Value::String(s) if k == "code" || s.chars().count() > 80 => {
                let first = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                json!({"len": s.len(), "lines": s.lines().count(), "hash": format!("{:016x}", fnv1a(s.as_bytes())), "head": pyerr::cap(first, 60)})
            }
            Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null => v.clone(),
            Value::Array(a) if a.len() <= 4 && a.iter().all(|x| x.is_number()) => v.clone(),
            Value::Array(a) => json!(format!("[{} items]", a.len())),
            Value::Object(m) => json!(format!("{{{} keys}}", m.len())),
        };
        out.insert(pyerr::cap(k, 40), s);
    }
    Value::Object(out)
}

fn slow_ms() -> f64 {
    static SLOW: OnceLock<f64> = OnceLock::new();
    *SLOW.get_or_init(|| {
        std::env::var("SPLINX_AGENT_LOG_SLOW_MS").ok().and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite()).unwrap_or(SLOW_MS)
    })
}

/// `$HOME` written as `~` in a path that leaked into a message.
fn tilde(s: &str) -> String {
    match std::env::var("HOME").ok().filter(|h| h.len() > 1) {
        Some(home) => s.replace(&home, "~"),
        None => s.to_string(),
    }
}

/// The JSON line for one call.
pub fn build_record(c: &Call) -> Value {
    let mut r = Map::new();
    r.insert("v".into(), json!(SCHEMA));
    r.insert("ts".into(), json!(iso(c.ts_ms)));
    r.insert("session".into(), json!(c.session));
    if let Some(client) = &c.client {
        r.insert("client".into(), json!(client));
    }
    r.insert("tool".into(), json!(c.tool));
    r.insert("args".into(), summarise_args(&c.args));
    r.insert("ms".into(), json!((c.ms * 10.0).round() / 10.0));
    if c.ms >= slow_ms() {
        r.insert("slow".into(), json!(true));
    }
    let mut outcome = if c.is_error { "error" } else { "ok" };
    // A script_run reply is JSON with the run's state; a failed run is a "failed run", not an error.
    let run: Option<Value> = (c.tool == "script_run" && !c.is_error).then(|| serde_json::from_str(&c.text).ok()).flatten();
    if let Some(run) = &run {
        match run.get("state").and_then(Value::as_str) {
            Some("failed" | "error") => outcome = "failed_run",
            Some("running" | "findingPython") => outcome = "timeout",
            Some("stopped") => outcome = "stopped",
            _ => {}
        }
    }
    // A help topic that doesn't exist was answered, but it is still a miss worth reviewing.
    if outcome == "ok" && c.notes.iter().any(|(k, _)| k == "help_miss") {
        outcome = "miss";
    }
    r.insert("outcome".into(), json!(outcome));
    let mut notes: Map<String, Value> = c.notes.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let traceback = notes.remove("traceback").and_then(|v| v.as_str().map(str::to_string));
    if !matches!(outcome, "ok" | "miss") {
        let source = traceback
            .or_else(|| run.as_ref().and_then(|r| r.get("output")).and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| c.text.clone());
        let mut err = match pyerr::parse(&source) {
            Some(e) => e.to_value(),
            None => {
                // a run's own error, else the last line it printed (a reply that is JSON has nothing to read in its
                // first line, which is only "{"), else the reply's first line
                let last_output = run
                    .as_ref()
                    .and_then(|r| r.get("output"))
                    .and_then(Value::as_str)
                    .and_then(|o| o.lines().map(|l| l.trim_start_matches('!').trim()).rfind(|l| !l.is_empty()).map(str::to_string));
                let msg =
                    run.as_ref().and_then(|r| r.get("error")).and_then(Value::as_str).map(str::to_string).or(last_output).unwrap_or_else(|| {
                        let t = c.text.trim();
                        if run.is_some() {
                            return format!("the run {}", run.as_ref().and_then(|r| r.get("state")).and_then(Value::as_str).unwrap_or("failed"));
                        }
                        t.strip_prefix(&format!("{}: ", c.tool)).unwrap_or(t).lines().next().unwrap_or("").to_string()
                    });
                json!({"type": if outcome == "error" { "ToolError" } else { "RunFailed" }, "message": pyerr::cap(&msg, 300), "category": "tool_error"})
            }
        };
        if let Some(close) = notes.remove("close") {
            err["close"] = close;
        }
        if let Some(m) = err.get_mut("message").and_then(|m| m.as_str().map(tilde)) {
            err["message"] = json!(m);
        }
        let text = |k: &str| err.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let message = text("message");
        let sig = signature_of(&text("type"), &text("category"), err.get("symbol").and_then(Value::as_str), &message);
        err["norm"] = json!(pyerr::normalise(&message));
        err["sig"] = json!(sig);
        r.insert("error".into(), err);
    }
    for (k, v) in notes {
        r.insert(k, v);
    }
    Value::Object(r)
}

/// A failure's signature, the key failures group by: `type|category|symbol`, or the normalised
/// message in place of the symbol when there is none
/// (`AttributeError|missing_attribute|splinx.draw.line`).
pub fn signature_of(kind: &str, category: &str, symbol: Option<&str>, message: &str) -> String {
    let what = symbol.filter(|s| !s.is_empty()).map_or_else(|| pyerr::normalise(message), str::to_string);
    format!("{kind}|{category}|{what}")
}

/// The last unanswered failure of one tool in a session: its `seq`, signature, end and argument hash.
struct Failed {
    seq: u64,
    sig: String,
    end_ms: u64,
    args: u64,
}

/// Numbers the calls of each session (`seq`, from 1) and links a call to the failure it retries
/// (`retry_of`: the previous call of the same tool failed or missed), so what the model did next
/// after a failure can be read back.
#[derive(Default)]
pub struct Sequencer {
    sessions: HashMap<String, (u64, HashMap<String, Failed>)>,
}

impl Sequencer {
    /// Add `seq` and, for a retry, `retry_of` to a record from [`build_record`].
    pub fn apply(&mut self, rec: &mut Value) {
        let get = |k: &str| rec.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let (session, tool, outcome) = (get("session"), get("tool"), get("outcome"));
        let start = parse_iso(&get("ts")).unwrap_or(0);
        let end = start + rec.get("ms").and_then(Value::as_f64).filter(|m| m.is_finite() && *m >= 0.0).unwrap_or(0.0) as u64;
        let args = fnv1a(rec.get("args").map(Value::to_string).unwrap_or_default().as_bytes());
        let (count, failed) = self.sessions.entry(session).or_default();
        *count += 1;
        rec["seq"] = json!(*count);
        if let Some(f) = failed.get(&tool) {
            rec["retry_of"] = json!({"seq": f.seq, "sig": f.sig, "after_ms": start.saturating_sub(f.end_ms), "same_args": f.args == args});
        }
        if matches!(outcome.as_str(), "error" | "failed_run" | "timeout" | "miss") {
            let sig = rec.pointer("/error/sig").and_then(Value::as_str).map_or_else(|| format!("{tool}|{outcome}"), str::to_string);
            failed.insert(tool, Failed { seq: *count, sig, end_ms: end, args });
        } else {
            failed.remove(&tool);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_numbered_and_retries_link_back() {
        let mut seq = Sequencer::default();
        let mut recs: Vec<Value> = [
            ("script_run", "failed_run", "a"),
            ("python_help", "ok", "b"),
            ("script_run", "failed_run", "a"),
            ("script_run", "ok", "c"),
            ("script_run", "ok", "c"),
        ]
        .iter()
        .enumerate()
        .map(|(i, (tool, outcome, args))| {
            let mut r = json!({"session": "s", "tool": tool, "outcome": outcome, "args": {"code": args}, "ts": iso(1000 * i as u64), "ms": 100.0});
            if outcome != &"ok" {
                r["error"] = json!({"sig": "TypeError|x|y"});
            }
            r
        })
        .collect();
        for r in &mut recs {
            seq.apply(r);
        }
        assert_eq!(recs.iter().map(|r| r["seq"].as_u64().unwrap()).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
        assert!(recs[1].get("retry_of").is_none());
        assert_eq!(recs[2]["retry_of"], json!({"seq": 1, "sig": "TypeError|x|y", "after_ms": 1900, "same_args": true}));
        assert_eq!(recs[3]["retry_of"]["seq"], 3);
        assert_eq!(recs[3]["retry_of"]["same_args"], false);
        assert!(recs[4].get("retry_of").is_none(), "a success ends the chain");
    }

    #[test]
    fn dates_round_trip() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        let t = parse_iso("2026-10-21T18:09:15.762Z").unwrap();
        assert_eq!(iso(t), "2026-10-21T18:09:15.762Z");
        assert_eq!(day_of(parse_iso("2024-02-29T23:59:59Z").unwrap()), "2024-02-29");
        assert_eq!(parse_iso("2000-03-01T00:00:00.5Z").map(iso).as_deref(), Some("2000-03-01T00:00:00.500Z"));
        assert!(parse_iso("nope").is_none());
    }

    #[test]
    fn arguments_are_summarised_without_the_script() {
        let code = "\"\"\"A protein.\"\"\"\nimport numpy as np\n".repeat(50);
        let s = summarise_args(&json!({"code": code, "timeout": 60, "play": false, "topic": "polyline", "ids": [1, 2, 3, 4, 5]}));
        assert_eq!(s["code"]["len"], code.len());
        assert_eq!(s["code"]["head"], "\"\"\"A protein.\"\"\"");
        assert!(!s.to_string().contains("numpy"), "{s}");
        assert_eq!(s["topic"], "polyline");
        assert_eq!(s["ids"], "[5 items]");
    }

    #[test]
    fn a_failed_run_becomes_a_failure_record() {
        let out = "! Traceback (most recent call last):\n!   File \"world_live.py\", line 44, in label\n!     R_, U_, D_ = eye.axes\n! TypeError: cannot unpack non-iterable method object";
        let text = json!({"state": "failed", "output": out}).to_string();
        let c = Call { ts_ms: 1, session: "s".into(), tool: "script_run".into(), args: json!({"code": "x"}), ms: 12.0, text, ..Default::default() };
        let r = build_record(&c);
        assert_eq!(r["outcome"], "failed_run");
        assert_eq!(r["error"]["type"], "TypeError");
        assert_eq!(r["error"]["symbol"], "eye.axes");
        assert_eq!(r["error"]["sig"], "TypeError|method_not_called|eye.axes");
        assert_eq!(r["v"], SCHEMA);
        let ok = build_record(&Call { tool: "screenshot".into(), ..Default::default() });
        assert_eq!(ok["outcome"], "ok");
        assert!(ok.get("error").is_none());
        let err = build_record(&Call { tool: "python_help".into(), is_error: true, text: "python_help: no such pack".into(), ..Default::default() });
        assert_eq!(err["error"]["message"], "no such pack");
        // a failed run without a Python traceback: its last printed line, never the reply's opening brace
        let run = |v: Value| build_record(&Call { tool: "script_run".into(), text: serde_json::to_string_pretty(&v).unwrap(), ..Default::default() });
        let r = run(json!({"state": "failed", "output": "wrote fig (0.2s)\n! check fig: 2 labels overlap\n"}));
        assert_eq!(r["error"]["message"], "check fig: 2 labels overlap");
        assert_eq!(run(json!({"state": "failed", "output": ""}))["error"]["message"], "the run failed");
    }

    #[test]
    fn pruning_keeps_recent_days_under_the_cap() {
        let dir = splinx_testkit::temp_dir("agent-log-prune");
        let now = parse_iso("2026-10-21T12:00:00Z").unwrap();
        for (day, size) in [("2026-08-01", 10), ("2026-10-19", 400), ("2026-10-20", 400), ("2026-10-21", 400)] {
            std::fs::write(dir.join(format!("{day}.jsonl")), "x".repeat(size)).unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "kept").unwrap();
        prune(&dir, now, 30, 1000);
        let left: Vec<String> = log_files(&dir).into_iter().map(|f| f.1).collect();
        assert_eq!(left, vec!["2026-10-20", "2026-10-21"]);
        assert!(dir.join("notes.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
