//! The control channel's wire format, shared by the desktop app's loopback server and the headless
//! `splinx-cli serve`: one JSON request object per line in, one reply object per line out.
//!
//! Only requests are read: a line that is not a JSON object with a string `method` (an HTTP request
//! line from a browser's cross-origin `fetch`, a stray `nc`, binary junk, invalid UTF-8) gets one
//! error reply and the connection is closed, so nothing sent after it runs. Lines are bounded
//! ([`MAX_LINE`]). See `docs/control-protocol.md`.

use std::io::{BufRead, BufReader, Read, Write};

use serde_json::{Value, json};

use crate::Backend;

/// Longest accepted request line (bytes, without the newline). Anything longer is refused and the
/// connection closed. Scientific data comes as one request: a line plot of a million samples is a path of about
/// 15 MB, so the cap leaves room for about sixteen million points while still shutting out runaway junk.
pub const MAX_LINE: usize = 256 * 1024 * 1024;

/// Most calls one `batch` request may carry.
pub const MAX_BATCH: usize = 100_000;

/// One parsed line.
#[derive(Debug)]
pub enum Line {
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    Blank,
    /// Not a request: reply with this error and close the connection.
    Reject(String),
}

pub fn parse_line(bytes: &[u8]) -> Line {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Line::Reject("not a control request (invalid UTF-8); closing the connection".into());
    };
    let text = text.trim();
    if text.is_empty() {
        return Line::Blank;
    }
    let msg = match serde_json::from_str::<Value>(text) {
        Ok(v) => v,
        Err(e) => return Line::Reject(format!("bad JSON ({e}); expected one JSON request object per line; closing the connection")),
    };
    let Some(obj) = msg.as_object() else {
        return Line::Reject("not a control request (expected a JSON object); closing the connection".into());
    };
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Line::Reject("not a control request (missing string `method`); closing the connection".into());
    };
    Line::Request {
        id: obj.get("id").cloned().unwrap_or(Value::Null),
        method: method.to_string(),
        params: obj.get("params").cloned().unwrap_or(json!({})),
    }
}

/// Read one `\n`-terminated line of at most `max` bytes into `buf` (newline stripped).
/// `Ok(false)` at end of stream; `Err` when the line is too long or the read fails.
pub fn read_bounded_line(reader: &mut impl BufRead, buf: &mut Vec<u8>, max: usize) -> Result<bool, String> {
    buf.clear();
    // `take` bounds the bytes buffered for one line: a peer can't make us allocate more than `max`.
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    let n = reader.take(limit).read_until(b'\n', buf).map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(false);
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
        return Ok(true);
    }
    if buf.len() > max {
        return Err(format!("request line longer than {max} bytes; closing the connection"));
    }
    // Last line without a newline, then end of stream.
    Ok(true)
}

/// Serve requests from `read`, answering on `out`, until the peer closes, sends something that is
/// not a request, or `handle` returns `None` (the host is gone). `handle` gets `(method, params)`
/// and returns the reply object (the request's `id` is added here).
pub fn serve_lines<R: Read, W: Write>(read: R, out: W, handle: impl FnMut(String, Value) -> Option<Value>) {
    serve_lines_bounded(read, out, MAX_LINE, handle);
}

/// Close a TCP control connection cleanly once [`serve_lines`] returns. Closing a socket that still has unread input
/// makes Windows (and sometimes Linux) send a reset instead of a normal close, and the peer can then lose the reply
/// written just before, such as the error for a junk line. So: end our side, then read and drop what the peer still
/// sends until it closes too, for at most about a second and 1 MiB.
pub fn close_tcp(stream: &std::net::TcpStream) {
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(250)));
    let started = std::time::Instant::now();
    let (mut buf, mut drained) = ([0u8; 4096], 0usize);
    let mut r = stream;
    while drained < (1 << 20) && started.elapsed() < std::time::Duration::from_secs(1) {
        match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => drained += n,
        }
    }
}

/// [`serve_lines`] with lines capped at `limit` bytes.
fn serve_lines_bounded<R: Read, W: Write>(read: R, mut out: W, limit: usize, mut handle: impl FnMut(String, Value) -> Option<Value>) {
    let mut reader = BufReader::new(read);
    let mut buf = Vec::new();
    loop {
        let reject = match read_bounded_line(&mut reader, &mut buf, limit) {
            Ok(false) => return,
            Err(e) => e,
            Ok(true) => match parse_line(&buf) {
                Line::Blank => continue,
                Line::Reject(e) => e,
                Line::Request { id, method, params } => {
                    let Some(mut r) = handle(method, params) else { return };
                    if let Some(o) = r.as_object_mut() {
                        o.insert("id".into(), id);
                    }
                    if writeln!(out, "{r}").and_then(|()| out.flush()).is_err() {
                        return;
                    }
                    continue;
                }
            },
        };
        // Best effort: the connection closes either way, and a peer that can't read the reason loses nothing.
        let _ = writeln!(out, "{}", json!({"ok": false, "error": reject})).and_then(|()| out.flush());
        return;
    }
}

/// Methods a batch can't run: another batch, and those whose reply needs a later frame or ends the host.
pub const NOT_IN_BATCH: &[&str] = &["batch", "ui.screenshot", "app.quit"];

/// The reply object for one request to `backend` (`{ok, result}` or `{ok: false, error}`), with
/// `batch` handled here so every backend runs it the same way (see [`batch`]).
pub fn reply(backend: &mut dyn Backend, method: &str, params: Value) -> Value {
    if method == "batch" {
        return match batch(backend, params) {
            Ok(v) => json!({"ok": true, "result": v}),
            Err(e) => json!({"ok": false, "error": e}),
        };
    }
    match backend.call(method, params) {
        Ok(v) => json!({"ok": true, "result": v}),
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// `batch {calls: [{method, params?}…], stopOnError?: true, doc?, label?}` →
/// `{results: [reply…], completed, rolledBack?}`.
///
/// Runs the calls in order as one transaction ([`Backend::begin_batch`]): what they change in
/// each document is one undo step (labelled `label`, default "Batch", or after the command when
/// only one command edited). With `stopOnError` (the default) the batch stops after the first
/// failed call; `completed` counts the calls that ran. A failed call that was refused before it
/// changed anything (nearly every failure) leaves the earlier calls' edits in place. One that
/// failed while changing a document takes the whole batch back in every document and stops it
/// (whatever `stopOnError` says): the reply then has `rolledBack: true`. Nested batches,
/// `ui.screenshot` and `app.quit` are rejected. The batch's `doc` targets every call that names no
/// document of its own.
///
/// A backend that forwards the whole request ([`Backend::forward_batch`], e.g. [`crate::Remote`]
/// to the running app) runs it there in one round trip, with the same reply.
pub fn batch(backend: &mut dyn Backend, params: Value) -> Result<Value, String> {
    if let Some(r) = backend.forward_batch(&params) {
        return r;
    }
    let Some(calls) = params.get("calls").and_then(Value::as_array) else { return Err("missing `calls` (an array of {method, params})".into()) };
    if calls.len() > MAX_BATCH {
        return Err(format!("a batch holds at most {MAX_BATCH} calls (got {})", calls.len()));
    }
    let stop = params.get("stopOnError").and_then(Value::as_bool).unwrap_or(true);
    let doc = params.get("doc").filter(|d| !d.is_null());
    let label = params.get("label").and_then(Value::as_str).filter(|l| !l.is_empty()).unwrap_or("Batch");
    let opened = backend.begin_batch(label);
    let mut results = Vec::with_capacity(calls.len());
    let mut rolled_back = false;
    for call in calls {
        let r = match call.get("method").and_then(Value::as_str) {
            None => json!({"ok": false, "error": "missing `method`"}),
            Some(m) if NOT_IN_BATCH.contains(&m) => json!({"ok": false, "error": format!("`{m}` can't run inside a batch")}),
            Some(m) => {
                let mut p = match call.get("params") {
                    Some(p) if !p.is_null() => p.clone(),
                    _ => json!({}),
                };
                splinx_engine::target::inherit_target(&mut p, doc);
                reply(backend, m, p)
            }
        };
        let failed = r.get("ok").and_then(Value::as_bool) != Some(true);
        results.push(r);
        if opened && backend.batch_broken() {
            rolled_back = true;
            break;
        }
        if failed && stop {
            break;
        }
    }
    if opened {
        backend.end_batch();
    }
    let completed = results.len();
    let mut out = json!({"results": results, "completed": completed});
    if rolled_back {
        out["rolledBack"] = json!(true);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(input: &[u8]) -> (Vec<Value>, Vec<String>) {
        run_bounded(input, MAX_LINE)
    }

    fn run_bounded(input: &[u8], limit: usize) -> (Vec<Value>, Vec<String>) {
        let mut out = Vec::new();
        let mut calls = Vec::new();
        serve_lines_bounded(input, &mut out, limit, |m, _p| {
            calls.push(m);
            Some(json!({"ok": true, "result": null}))
        });
        let replies = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).collect();
        (replies, calls)
    }

    #[test]
    fn requests_are_answered_in_order_with_ids() {
        let (r, calls) = run(b"{\"id\":1,\"method\":\"a\"}\n\n{\"id\":2,\"method\":\"b\",\"params\":{}}\r\n{\"method\":\"c\"}");
        assert_eq!(calls, ["a", "b", "c"]);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0]["id"], 1);
        assert_eq!(r[1]["id"], 2);
        assert_eq!(r[2]["id"], Value::Null);
    }

    #[test]
    fn http_request_closes_before_the_body_runs() {
        // A browser's cross-origin `fetch` POST: the request line is rejected and the
        // connection closed, so the JSON body is never executed.
        let http = b"POST / HTTP/1.1\r\nHost: 127.0.0.1:7979\r\nOrigin: https://attacker.example\r\nContent-Type: text/plain\r\n\r\n\
            {\"id\":7,\"method\":\"engine.execute\",\"params\":{\"command\":\"file.new\",\"params\":{}}}\n";
        let (r, calls) = run(http);
        assert!(calls.is_empty(), "nothing may run: {calls:?}");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["ok"], false);
        assert!(r[0]["error"].as_str().unwrap().contains("closing the connection"));
    }

    #[test]
    fn non_request_json_closes_the_connection() {
        for junk in [
            &b"[1,2]\n{\"method\":\"a\"}\n"[..],
            b"{\"id\":1}\n{\"method\":\"a\"}\n",
            b"{\"method\":5}\n{\"method\":\"a\"}\n",
            b"\xff\xfe\n{\"method\":\"a\"}\n",
        ] {
            let (r, calls) = run(junk);
            assert!(calls.is_empty(), "{calls:?}");
            assert_eq!(r.len(), 1);
            assert_eq!(r[0]["ok"], false);
        }
    }

    #[test]
    fn a_request_before_junk_still_runs() {
        let (r, calls) = run(b"{\"method\":\"a\"}\nGET / HTTP/1.1\n{\"method\":\"b\"}\n");
        assert_eq!(calls, ["a"]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1]["ok"], false);
    }

    #[test]
    fn overlong_line_is_refused() {
        // One byte over the limit (a small one here: the real cap is 256 MiB), then a valid request: neither runs.
        let limit = 64 * 1024;
        let mut input = vec![b'x'; limit + 1];
        input.extend_from_slice(b"\n{\"method\":\"a\"}\n");
        let (r, calls) = run_bounded(&input, limit);
        assert!(calls.is_empty(), "{calls:?}");
        assert_eq!(r.len(), 1);
        assert!(r[0]["error"].as_str().unwrap().contains("longer than"));
    }

    #[test]
    fn line_at_the_limit_is_accepted() {
        let mut buf = Vec::new();
        let line = vec![b'a'; 10];
        let mut input = line.clone();
        input.push(b'\n');
        assert_eq!(read_bounded_line(&mut &input[..], &mut buf, 10), Ok(true));
        assert_eq!(buf, line);
        assert!(read_bounded_line(&mut &[b'a'; 11][..], &mut buf, 10).is_err());
    }

    fn rect(x: f64) -> Value {
        json!({"method": "engine.execute", "params": {"command": "shape.rectangle", "params": {"x": x, "y": 0, "width": 5, "height": 5}}})
    }

    #[test]
    fn headless_batch_runs_in_order_and_stops_on_error() {
        let mut h = crate::Headless::new();
        assert_eq!(reply(&mut h, "engine.execute", json!({"command": "file.new", "params": {"width": 100, "height": 100}}))["ok"], true);
        let r = reply(&mut h, "batch", json!({"calls": [rect(0.0), rect(10.0)]}));
        assert_eq!(r["result"]["completed"], 2, "{r}");
        let bad = json!({"method": "engine.execute", "params": {"command": "no.such"}});
        let r = reply(&mut h, "batch", json!({"calls": [rect(0.0), bad.clone(), rect(20.0)]}));
        assert_eq!(r["result"]["completed"], 2, "{r}");
        let r = reply(&mut h, "batch", json!({"calls": [rect(0.0), bad, rect(20.0)], "stopOnError": false}));
        assert_eq!(r["result"]["completed"], 3, "{r}");
        for m in NOT_IN_BATCH {
            let r = reply(&mut h, "batch", json!({"calls": [{"method": m}]}));
            assert_eq!(r["result"]["results"][0]["ok"], false, "{m}");
        }
        assert_eq!(reply(&mut h, "batch", json!({}))["ok"], false);
    }

    fn undo_depth(h: &crate::Headless) -> usize {
        h.session.active().unwrap().history.undo.len()
    }

    fn objects(h: &crate::Headless) -> usize {
        h.session.active().unwrap().doc.layers[0].children().unwrap().len()
    }

    #[test]
    fn a_batch_is_one_undo_step() {
        let mut h = crate::Headless::new();
        reply(&mut h, "engine.execute", json!({"command": "file.new", "params": {"width": 100, "height": 100}}));
        let depth = undo_depth(&h);
        let r = reply(&mut h, "batch", json!({"calls": (0..30).map(|i| rect(i as f64)).collect::<Vec<_>>(), "label": "Figure"}));
        assert_eq!(r["result"]["completed"], 30, "{r}");
        assert!(r["result"].get("rolledBack").is_none(), "{r}");
        assert_eq!((objects(&h), undo_depth(&h)), (30, depth + 1));
        assert_eq!(h.session.active().unwrap().history.undo.last().unwrap().label, "Figure");
        reply(&mut h, "engine.execute", json!({"command": "edit.undo"}));
        assert_eq!(objects(&h), 0, "one undo takes the batch back");
        // Calls refused before they change anything fail alone: the earlier ones stay.
        let bad = json!({"method": "engine.execute", "params": {"command": "no.such"}});
        reply(&mut h, "batch", json!({"calls": [rect(0.0), bad, rect(20.0)]}));
        assert_eq!(objects(&h), 1);
    }

    #[test]
    fn a_call_failing_partway_rolls_the_batch_back() {
        let mut h = crate::Headless::new();
        reply(&mut h, "engine.execute", json!({"command": "file.new", "params": {"width": 100, "height": 100}}));
        reply(&mut h, "engine.execute", json!({"command": "shape.ellipse", "params": {"x": 0, "y": 0, "width": 5, "height": 5}}));
        let depth = undo_depth(&h);
        // Made, then found beyond the canvas limits.
        let far =
            json!({"method": "engine.execute", "params": {"command": "shape.rectangle", "params": {"x": 3.9e6, "y": 0, "width": 2e5, "height": 5}}});
        let r = reply(&mut h, "batch", json!({"calls": [rect(0.0), rect(10.0), far, rect(20.0)], "stopOnError": false}));
        assert_eq!(r["result"]["rolledBack"], true, "{r}");
        assert_eq!(r["result"]["completed"], 3, "it stops there, whatever stopOnError says: {r}");
        assert_eq!((objects(&h), undo_depth(&h)), (1, depth), "back as it was");
    }
}
