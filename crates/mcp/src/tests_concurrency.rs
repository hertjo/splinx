//! The server keeps answering while a long call runs: lookups and status reads run beside a slow
//! `script_run`, `ping` is answered at once, `notifications/cancelled` stops a run and progress
//! goes out for a request that asked for it. Against a fake app on a loopback port that takes
//! as long as a real script run.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{Remote, Server};

/// A Script panel whose runs take `run_secs` (recording 25 frames a second) unless stopped.
#[derive(Default)]
struct AppState {
    run_secs: f64,
    started: Option<Instant>,
    stopped: bool,
    calls: Vec<String>,
}

impl AppState {
    fn running(&self) -> Option<f64> {
        let s = self.started?.elapsed().as_secs_f64();
        (!self.stopped && s < self.run_secs).then_some(s)
    }

    fn answer(&mut self, method: &str, params: &Value) -> Value {
        let cmd = if method == "engine.execute" { params["command"].as_str().unwrap_or("").to_string() } else { method.to_string() };
        self.calls.push(cmd.clone());
        match cmd.as_str() {
            "script.run" => {
                self.started = Some(Instant::now());
                self.stopped = false;
                json!({})
            }
            "script.stop" => {
                self.stopped = true;
                json!({"stopped": true})
            }
            "script.status" => match self.running() {
                Some(s) => json!({"state": "running", "timeline": {"recording": true, "recorded": (s * 25.0) as u64, "frames": 500}}),
                None if self.stopped => json!({"state": "stopped"}),
                None => json!({"state": "finished", "seconds": self.run_secs}),
            },
            "script.text" => json!({"text": "print(1)"}),
            "script.python" => json!({"program": "python3"}),
            _ => json!({}),
        }
    }
}

/// The fake app's control port: every connection on its own thread, like the app's.
fn fake_app(run_secs: f64) -> (String, Arc<Mutex<AppState>>) {
    let state = Arc::new(Mutex::new(AppState { run_secs, ..Default::default() }));
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let shared = Arc::clone(&state);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let state = Arc::clone(&shared);
            std::thread::spawn(move || serve_conn(stream, &state));
        }
    });
    (addr, state)
}

fn serve_conn(stream: TcpStream, state: &Mutex<AppState>) {
    let mut w = stream.try_clone().unwrap();
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        let req: Value = serde_json::from_str(&line).unwrap();
        let result = state.lock().unwrap().answer(req["method"].as_str().unwrap_or(""), &req["params"]);
        if writeln!(w, "{}", json!({"id": req["id"], "ok": true, "result": result})).is_err() {
            return;
        }
    }
}

/// Input fed line by line from the test.
struct Lines(Receiver<Vec<u8>>, Vec<u8>);

impl Read for Lines {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.1.is_empty() {
            match self.0.recv() {
                Ok(b) => self.1 = b,
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.1.len());
        buf[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}

/// Output: each line with the moment it was written.
struct Out(Sender<(Instant, Value)>, Vec<u8>);

impl Write for Out {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.1.extend_from_slice(buf);
        while let Some(i) = self.1.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.1.drain(..=i).collect();
            let _ = self.0.send((Instant::now(), serde_json::from_slice(&line).unwrap()));
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A line the server wrote, with the moment it came.
type Seen = (Instant, Value);

struct Client {
    input: Option<Sender<Vec<u8>>>,
    output: Receiver<(Instant, Value)>,
    server: Option<std::thread::JoinHandle<()>>,
}

impl Client {
    fn connect(addr: &str) -> Self {
        let (in_tx, in_rx) = channel();
        let (out_tx, out_rx) = channel();
        let addr = addr.to_string();
        let server = std::thread::spawn(move || {
            let mut s = Server::new(Box::new(Remote::connect(&addr).unwrap()));
            s.serve(BufReader::new(Lines(in_rx, vec![])), Out(out_tx, vec![])).unwrap();
        });
        Self { input: Some(in_tx), output: out_rx, server: Some(server) }
    }

    fn send(&self, msg: Value) -> Instant {
        let at = Instant::now();
        self.input.as_ref().unwrap().send(format!("{msg}\n").into_bytes()).unwrap();
        at
    }

    fn call(&self, id: u64, tool: &str, args: Value) -> Instant {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": args}}))
    }

    /// Lines until the reply to `id` (or `None` after `wait`).
    fn until(&self, id: u64, wait: Duration) -> (Vec<Seen>, Option<Seen>) {
        let deadline = Instant::now() + wait;
        let mut seen = vec![];
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            let Ok((at, v)) = self.output.recv_timeout(left) else { break };
            if v["id"] == id {
                return (seen, Some((at, v)));
            }
            seen.push((at, v));
        }
        (seen, None)
    }

    fn close(mut self) {
        self.input.take();
        self.server.take().unwrap().join().unwrap();
    }
}

#[test]
fn reads_and_ping_answer_while_a_slow_script_run_is_in_flight() {
    let (addr, app) = fake_app(4.0);
    let c = Client::connect(&addr);
    let run_sent = c.call(1, "script_run", json!({"code": "print(1)"}));
    std::thread::sleep(Duration::from_millis(300));
    let sent = c.call(2, "script_status", json!({}));
    let (_, status) = c.until(2, Duration::from_secs(3));
    let (at, status) = status.expect("script_status answered while the run goes on");
    assert!(at - sent < Duration::from_millis(1500), "script_status took {:?}", at - sent);
    assert_eq!(status["result"]["isError"], false, "{status}");
    assert!(status["result"]["content"][0]["text"].as_str().unwrap().contains("running"), "{status}");
    let sent = c.send(json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}));
    let (_, ping) = c.until(3, Duration::from_secs(2));
    assert!(ping.expect("ping answered at once").0 - sent < Duration::from_millis(500));
    // Before: both waited for the run to end (4 s).
    let (_, run) = c.until(1, Duration::from_secs(20));
    let (at, run) = run.expect("the run's reply");
    assert!(at - run_sent >= Duration::from_secs(3), "the run took its time: {:?}", at - run_sent);
    assert!(run["result"]["content"][0]["text"].as_str().unwrap().contains("finished"), "{run}");
    c.close();
    assert!(app.lock().unwrap().calls.iter().filter(|c| *c == "script.status").count() >= 3);
}

#[test]
fn a_local_lookup_runs_beside_a_slow_call() {
    let (addr, _app) = fake_app(4.0);
    let c = Client::connect(&addr);
    c.call(1, "script_run", json!({"code": "print(1)"}));
    std::thread::sleep(Duration::from_millis(300));
    let sent = c.call(2, "find_examples", json!({"query": "protein pocket ligand", "pack": "chem"}));
    let (_, found) = c.until(2, Duration::from_secs(3));
    let (at, found) = found.expect("find_examples answered while the run goes on");
    assert!(at - sent < Duration::from_millis(2000), "find_examples took {:?}", at - sent);
    assert!(found["result"]["content"][0]["text"].as_str().unwrap().contains("example"), "{found}");
    assert!(c.until(1, Duration::from_secs(20)).1.is_some());
    c.close();
}

#[test]
fn a_cancelled_run_is_stopped_and_gets_no_reply() {
    let (addr, app) = fake_app(60.0);
    let c = Client::connect(&addr);
    c.call(1, "script_run", json!({"code": "print(1)"}));
    std::thread::sleep(Duration::from_millis(500));
    c.send(json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 1, "reason": "user stopped"}}));
    c.send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let (seen, list) = c.until(2, Duration::from_secs(5));
    assert!(list.is_some(), "the next request is served once the run stopped");
    assert!(seen.iter().all(|(_, v)| v["id"] != 1), "no reply for the cancelled request: {seen:?}");
    let (_, late) = c.until(1, Duration::from_millis(500));
    assert!(late.is_none());
    c.close();
    assert!(app.lock().unwrap().calls.contains(&"script.stop".to_string()));
}

#[test]
fn a_run_that_asks_for_progress_gets_it() {
    let (addr, _app) = fake_app(2.5);
    let c = Client::connect(&addr);
    c.send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "script_run", "arguments": {"code": "print(1)"}, "_meta": {"progressToken": "run-1"}}}));
    let (seen, reply) = c.until(1, Duration::from_secs(20));
    assert!(reply.is_some());
    let progress: Vec<&Value> = seen.iter().map(|(_, v)| v).filter(|v| v["method"] == "notifications/progress").collect();
    assert!(!progress.is_empty(), "{seen:?}");
    let values: Vec<f64> = progress.iter().map(|p| p["params"]["progress"].as_f64().unwrap()).collect();
    assert!(progress.iter().all(|p| p["params"]["progressToken"] == "run-1"));
    assert!(values.windows(2).all(|w| w[1] > w[0]), "increasing: {values:?}");
    assert!(progress.last().unwrap()["params"]["message"].as_str().unwrap().contains("frames recorded"), "{progress:?}");
    // Without a token, nothing.
    c.call(2, "script_run", json!({"code": "print(2)"}));
    let (seen, _) = c.until(2, Duration::from_secs(20));
    assert!(seen.iter().all(|(_, v)| v["method"] != "notifications/progress"), "{seen:?}");
    c.close();
}
