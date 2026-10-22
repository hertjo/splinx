//! Where MCP tool calls end up: a control-channel method call.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde_json::{Value, json};

/// Something that answers control-channel methods (`engine.execute`, `document.inspect`,
/// `ui.pointer`, `ui.render`, `app.export`, …). See `splinx_ui_egui::control` for the list.
pub trait Backend {
    /// Call one method. `Ok` carries the `result`, `Err` the error message.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// True when a real UI is attached (`ui.*` methods like `ui.key` / `ui.inspect` work).
    fn has_ui(&self) -> bool;
    /// Short human description ("headless", "remote 127.0.0.1:7979").
    fn describe(&self) -> String;
    /// A `batch` starts: until [`Backend::end_batch`] its edits make one undo step in each
    /// document ([`splinx_engine::Session::begin_transaction`]). `false` when the backend doesn't
    /// group them (the default: each call stands alone).
    fn begin_batch(&mut self, _label: &str) -> bool {
        false
    }
    /// The batch is over: each document it changed gets its one undo step.
    fn end_batch(&mut self) {}
    /// A call of the batch failed while changing a document: the batch was taken back and stops.
    fn batch_broken(&self) -> bool {
        false
    }
    /// Run a whole `batch` request elsewhere in one go: `Some` with the batch's `result` (or
    /// error) when the backend hands it on as one request, so the host runs it as its own
    /// transaction. `None` (the default) runs it here, call by call, between
    /// [`Backend::begin_batch`] and [`Backend::end_batch`].
    fn forward_batch(&mut self, _params: &Value) -> Option<Result<Value, String>> {
        None
    }
    /// A way to make more backends reaching the same app, for calls the server runs beside the
    /// one in progress (reads, local lookups, waiting on an export). `None` (the default): every
    /// call goes through this backend, one at a time.
    fn forker(&self) -> Option<Forker> {
        None
    }
}

/// Makes a backend for a call that runs on its own thread ([`Backend::forker`]).
pub type Forker = std::sync::Arc<dyn Fn() -> Box<dyn Backend + Send> + Send + Sync>;

/// A backend without an app or a document, for tools that need neither (`find_examples`,
/// `python_help` without the app): every method fails.
pub struct Detached;

impl Backend for Detached {
    fn call(&mut self, method: &str, _params: Value) -> Result<Value, String> {
        Err(format!("`{method}` needs a document or the app"))
    }
    fn has_ui(&self) -> bool {
        false
    }
    fn describe(&self) -> String {
        "detached".into()
    }
}

/// A running Splinx app, reached through its loopback control port.
pub struct Remote {
    addr: String,
    conn: Option<(BufReader<TcpStream>, TcpStream)>,
    next_id: u64,
}

impl Remote {
    /// Connect to `addr` (e.g. `127.0.0.1:7979`), failing fast when nothing is listening.
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let mut r = Self { addr: addr.to_string(), conn: None, next_id: 1 };
        r.reconnect()?;
        Ok(r)
    }

    /// The app at `addr`, connected on the first call.
    pub fn lazy(addr: &str) -> Self {
        Self { addr: addr.to_string(), conn: None, next_id: 1 }
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    fn reconnect(&mut self) -> std::io::Result<()> {
        self.conn = None;
        let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, format!("cannot resolve {}", self.addr));
        for sa in self.addr.to_socket_addrs()? {
            match TcpStream::connect_timeout(&sa, Duration::from_millis(800)) {
                Ok(s) => {
                    s.set_nodelay(true).ok();
                    // The app answers within 60 s (its own timeout); leave headroom.
                    s.set_read_timeout(Some(Duration::from_secs(90))).ok();
                    let read = s.try_clone()?;
                    self.conn = Some((BufReader::new(read), s));
                    return Ok(());
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn roundtrip(&mut self, line: &str) -> std::io::Result<String> {
        if self.conn.is_none() {
            self.reconnect()?;
        }
        let Some((reader, writer)) = self.conn.as_mut() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "not connected to the app"));
        };
        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        let mut reply = String::new();
        if reader.read_line(&mut reply)? == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "control channel closed"));
        }
        Ok(reply)
    }
}

impl Backend for Remote {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({"id": id, "method": method, "params": params}).to_string();
        // One retry with a fresh connection (the app may have restarted).
        let reply = match self.roundtrip(&line) {
            Ok(r) => r,
            Err(_) => {
                self.conn = None;
                self.roundtrip(&line).map_err(|e| {
                    self.conn = None;
                    format!("Splinx app at {} is not reachable: {e}", self.addr)
                })?
            }
        };
        let v: Value = serde_json::from_str(reply.trim()).map_err(|e| format!("bad reply from app: {e}"))?;
        if v.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(v.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(v.get("error").and_then(Value::as_str).unwrap_or("unknown error").to_string())
        }
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        format!("remote {}", self.addr)
    }

    /// The app runs `batch` itself as one transaction (one undo step per document), so the whole
    /// request goes over in one round trip instead of call by call.
    fn forward_batch(&mut self, params: &Value) -> Option<Result<Value, String>> {
        Some(self.call("batch", params.clone()))
    }

    /// More connections to the same app: it serves each on its own thread and answers their
    /// requests between frames, so a read never waits for a script run on another connection.
    fn forker(&self) -> Option<Forker> {
        let addr = self.addr.clone();
        Some(std::sync::Arc::new(move || Box::new(Remote::lazy(&addr)) as Box<dyn Backend + Send>))
    }
}
