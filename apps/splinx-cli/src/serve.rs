//! `splinx-cli serve`: the desktop app's control protocol on a headless engine.
//!
//! The same JSON lines as `splinx --control` (`docs/control-protocol.md`): engine commands,
//! inspection, open, save, export and `ui.render`, plus `batch`. There is no window, so requests
//! don't wait for a frame, and every session is its own engine: `--stdio` serves one session on
//! stdin/stdout (a script spawns one process per worker), `--port` gives each loopback connection
//! a fresh session, so scripts drawing at the same time never share a document or paint state.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use splinx_mcp::Headless;
use splinx_mcp::control_lines::{reply, serve_lines};

/// Sessions served at once over `--port` unless `--max-connections` says otherwise.
pub const MAX_CONNECTIONS: usize = 64;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut port: Option<u16> = None;
    let mut stdio = false;
    let mut max = MAX_CONNECTIONS;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--stdio" => stdio = true,
            "--port" => {
                let v = it.next().ok_or("--port needs a number (0 picks a free port)")?;
                port = Some(v.parse().map_err(|_| format!("bad port `{v}`"))?);
            }
            "--max-connections" => {
                let v = it.next().ok_or("--max-connections needs a number")?;
                max = v.parse().ok().filter(|n| *n > 0).ok_or_else(|| format!("bad connection count `{v}`"))?;
            }
            other => return Err(format!("unknown serve option `{other}`")),
        }
    }
    match (port, stdio) {
        (Some(_), true) => Err("use either --stdio or --port".into()),
        (None, _) => {
            session(std::io::stdin().lock(), std::io::stdout().lock());
            Ok(())
        }
        (Some(p), false) => {
            let listener = TcpListener::bind(("127.0.0.1", p)).map_err(|e| format!("can't listen on 127.0.0.1:{p}: {e}"))?;
            let addr = listener.local_addr().map_err(|e| e.to_string())?;
            // The port on stderr: stdout stays free, and `--port 0` callers learn which one they got.
            eprintln!("splinx-cli: serving the control protocol on {addr} (one headless session per connection)");
            accept_loop(listener, max);
            Ok(())
        }
    }
}

/// One headless session: requests from `read`, replies on `out`, until the peer closes or sends
/// something that is not a request.
pub fn session<R: Read, W: Write>(read: R, out: W) {
    let mut engine = Headless::new();
    serve_lines(read, out, |method, params| Some(reply(&mut engine, &method, params)));
}

fn accept_loop(listener: TcpListener, max: usize) {
    let open = Arc::new(AtomicUsize::new(0));
    for mut stream in listener.incoming().flatten() {
        if open.fetch_add(1, Ordering::SeqCst) >= max {
            open.fetch_sub(1, Ordering::SeqCst);
            // Best effort: the connection is dropped either way.
            let _ = writeln!(stream, "{}", json!({"ok": false, "error": "too many control connections"}));
            splinx_mcp::control_lines::close_tcp(&stream);
            continue;
        }
        let open = Arc::clone(&open);
        std::thread::spawn(move || {
            serve_stream(stream);
            open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

fn serve_stream(stream: TcpStream) {
    let (Ok(read), Ok(close)) = (stream.try_clone(), stream.try_clone()) else { return };
    session(read, stream);
    splinx_mcp::control_lines::close_tcp(&close);
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::time::Duration;

    use serde_json::Value;

    use super::*;

    fn replies(out: Vec<u8>) -> Vec<Value> {
        String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn a_session_draws_batches_and_exports() {
        let input = concat!(
            r#"{"id":1,"method":"engine.execute","params":{"command":"file.new","params":{"width":100,"height":80}}}"#,
            "\n",
            r#"{"id":2,"method":"batch","params":{"calls":[{"method":"engine.execute","params":{"command":"shape.rectangle","params":{"x":0,"y":0,"width":10,"height":10}}},{"method":"engine.execute","params":{"command":"shape.ellipse","params":{"x":20,"y":0,"width":10,"height":10}}}]}}"#,
            "\n",
            r#"{"id":3,"method":"document.inspect"}"#,
            "\n",
            r#"{"id":4,"method":"app.export","params":{"format":"svg"}}"#,
            "\n",
        );
        let mut out = Vec::new();
        session(input.as_bytes(), &mut out);
        let r = replies(out);
        assert_eq!(r.len(), 4);
        assert!(r.iter().all(|x| x["ok"] == true), "{r:?}");
        assert_eq!(r[1]["id"], 2);
        assert_eq!(r[1]["result"]["completed"], 2);
        assert!(r[3]["result"]["dataBase64"].as_str().is_some_and(|d| !d.is_empty()), "{}", r[3]);
    }

    #[test]
    fn junk_ends_the_session() {
        let mut out = Vec::new();
        session(&b"GET / HTTP/1.1\n{\"method\":\"engine.commands\"}\n"[..], &mut out);
        let r = replies(out);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["ok"], false);
    }

    fn request(c: &mut TcpStream, line: &str) -> Value {
        writeln!(c, "{line}").unwrap();
        let mut reply = String::new();
        BufReader::new(c.try_clone().unwrap()).read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    }

    #[test]
    fn every_connection_is_its_own_session() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || accept_loop(listener, 4));
        let mut a = TcpStream::connect(addr).unwrap();
        let mut b = TcpStream::connect(addr).unwrap();
        for c in [&mut a, &mut b] {
            c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        }
        let new = r#"{"method":"engine.execute","params":{"command":"file.new","params":{"width":50,"height":50}}}"#;
        assert_eq!(request(&mut a, new)["ok"], true);
        assert_eq!(request(&mut b, new)["ok"], true);
        let rect = r#"{"method":"engine.execute","params":{"command":"shape.rectangle","params":{"x":0,"y":0,"width":5,"height":5}}}"#;
        for _ in 0..3 {
            assert_eq!(request(&mut a, rect)["ok"], true);
        }
        let count =
            |c: &mut TcpStream| request(c, r#"{"method":"document.inspect"}"#)["result"]["layers"][0]["children"].as_array().map_or(0, Vec::len);
        assert_eq!((count(&mut a), count(&mut b)), (3, 0), "each connection has its own document");
    }

    #[test]
    fn extra_connections_are_refused() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || accept_loop(listener, 2));
        let held: Vec<TcpStream> = (0..2).map(|_| TcpStream::connect(addr).unwrap()).collect();
        let mut extra = TcpStream::connect(addr).unwrap();
        extra.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut line = String::new();
        BufReader::new(&mut extra).read_line(&mut line).unwrap();
        assert!(line.contains("too many control connections"), "{line}");
        drop(held);
    }

    #[test]
    fn options_are_checked() {
        assert!(run(&["--stdio".into(), "--port".into(), "0".into()]).is_err());
        assert!(run(&["--port".into(), "nope".into()]).is_err());
        assert!(run(&["--max-connections".into(), "0".into()]).is_err());
        assert!(run(&["--frobnicate".into()]).is_err());
    }
}
