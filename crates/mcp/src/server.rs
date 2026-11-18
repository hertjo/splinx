//! JSON-RPC 2.0 framing and the MCP lifecycle / tools / resources / prompts methods.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use serde_json::{Value, json};

use crate::backend::{Backend, Detached, Forker};
use crate::call_ctx::{self, CallCtx};
use crate::prompts;
use crate::resources;
use crate::tools::{call_tool, tool_definitions};

/// The MCP revision we implement.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
const SUPPORTED_VERSIONS: &[&str] = &[PROTOCOL_VERSION, "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;
const RESOURCE_NOT_FOUND: i64 = -32002;

const INSTRUCTIONS: &str = "Splinx is a professional vector illustration app. Coordinates are \
points in document space (y down, origin at the first artboard's top-left; a new document is 612×792). \
Draw with draw_shape / draw_path, change colours with set_paint, look with screenshot and inspect_document, and find layout faults with check_layout. \
Every menu action is a command: find it with list_commands and run it with run_command. New objects become \
the selection, and most commands act on the selection (or on explicit `ids`). prompts/list has ready-made \
workflows, completion/complete finishes a command id, a format, an effect or a swatch name, and \
splinx://object/{id}, splinx://command/{id}, splinx://effect/{id} and \
splinx://swatch/{name} read one thing at a time instead of the whole document.";

/// The server's instructions: with the desktop app, the guide to working in it too (its Script panel
/// tools exist there only).
fn instructions(backend: &dyn Backend) -> String {
    let base = format!("{INSTRUCTIONS} Backend: {}.", backend.describe());
    if backend.has_ui() { format!("{base}\n\n{}", splinx_engine::AGENT_GUIDE) } else { base }
}

/// Tools that may run beside the call in progress: they read, look things up or wait on work the
/// app does in the background, and change no document. Everything else keeps its order.
pub const CONCURRENT_TOOLS: &[&str] = &[
    "python_help",
    "find_examples",
    "get_example",
    "list_commands",
    "inspect_document",
    "check_layout",
    "inspect_ui",
    "screenshot",
    "script_status",
    "script_get",
    "timeline_contact_sheet",
    "check_animation",
    "script_profile",
    "timeline_export",
    "propose_palette",
];

/// Of those, the ones that need no app or document (they run beside others even headless).
const LOCAL_TOOLS: &[&str] = &["python_help", "find_examples", "get_example", "propose_palette"];

/// Calls running beside the serial one, at most (each holds a connection to the app).
const MAX_PARALLEL: usize = 4;

/// The requests not answered yet, by id (its JSON text), with their cancellation flags.
type Inflight = Mutex<HashMap<String, Arc<AtomicBool>>>;

/// A line for the serial side: a message to handle in order, or a line [`Server::handle_line`]
/// answers (a batch, or something that isn't a JSON object).
enum Job {
    Line(String),
    Msg(Value, CallCtx),
}

/// What the reader does with one line: `None` when it answered it itself (`ping`) or it was a
/// cancellation; else the job, with the request registered in `inflight`.
fn route(line: String, out: &mpsc::Sender<String>, inflight: &Inflight) -> Option<Job> {
    let t = line.trim();
    if t.is_empty() {
        return None;
    }
    let msg = match serde_json::from_str::<Value>(t) {
        Ok(v @ Value::Object(_)) => v,
        _ => return Some(Job::Line(line)),
    };
    let method = msg.get("method").and_then(Value::as_str);
    let id = msg.get("id").filter(|i| i.is_string() || i.is_number()).cloned();
    match (method, id) {
        (Some("notifications/cancelled"), None) => {
            if let Some(rid) = msg.pointer("/params/requestId")
                && let Some(flag) = inflight.lock().ok().and_then(|m| m.get(&rid.to_string()).cloned())
            {
                flag.store(true, Ordering::SeqCst);
            }
            None
        }
        (Some("ping"), Some(id)) => {
            let _ = out.send(response(id, json!({})).to_string());
            None
        }
        (Some(_), Some(id)) => {
            let ctx = CallCtx { cancelled: Arc::default(), progress: call_ctx::progress_token(&msg).map(|t| (out.clone(), t)) };
            if let Ok(mut m) = inflight.lock() {
                m.insert(id.to_string(), Arc::clone(&ctx.cancelled));
            }
            Some(Job::Msg(msg, ctx))
        }
        _ => Some(Job::Msg(msg, CallCtx::default())),
    }
}

/// The request is answered: it leaves `inflight`, and a cancelled one gets no reply.
fn finish(inflight: &Inflight, msg: &Value, ctx: &CallCtx, reply: Option<Value>) -> Option<Value> {
    if let Some(id) = msg.get("id")
        && let Ok(mut m) = inflight.lock()
    {
        m.remove(&id.to_string());
    }
    reply.filter(|_| !ctx.cancelled.load(Ordering::SeqCst))
}

/// A `tools/call` run beside the serial calls.
fn concurrent_call(b: &mut dyn Backend, msg: &Value) -> Value {
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let r = splinx_engine::guard::catch_panic(|| tools_call(b, &params))
        .unwrap_or_else(|m| Err((INTERNAL_ERROR, format!("internal error in `tools/call`: {m} (please report this bug)"))));
    match r {
        Ok(r) => response(id, r),
        Err((code, m)) => error(id, code, m),
    }
}

/// `tools/call`: run the tool and log it.
fn tools_call(b: &mut dyn Backend, params: &Value) -> Result<Value, (i64, String)> {
    let name = params.get("name").and_then(Value::as_str).ok_or((INVALID_PARAMS, "missing tool `name`".to_string()))?;
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    let (started, clock) = (crate::agent_log::now_ms(), std::time::Instant::now());
    let result = call_tool(b, name, &args);
    crate::agent_log::record(name, &args, started, clock.elapsed(), &result);
    Ok(result.to_value())
}

/// Write each line as it comes, until every sender is gone. After a failed write the rest are
/// dropped (the client is gone) and the error is returned at the end.
fn write_lines<W: Write>(rx: mpsc::Receiver<String>, mut out: W) -> std::io::Result<()> {
    let mut failed = None;
    for line in rx {
        if failed.is_some() {
            continue;
        }
        if let Err(e) = out.write_all(line.as_bytes()).and_then(|()| out.write_all(b"\n")).and_then(|()| out.flush()) {
            failed = Some(e);
        }
    }
    failed.map_or(Ok(()), Err)
}

/// An MCP server bound to one backend.
pub struct Server {
    backend: Box<dyn Backend>,
    initialized: bool,
    /// Whether this server's client asked for log records (`logging/setLevel`). The queue is
    /// process-wide, so a server whose client didn't ask leaves it to the one that did.
    logging: bool,
}

fn response(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

impl Server {
    pub fn new(backend: Box<dyn Backend>) -> Self {
        Self { backend, initialized: false, logging: false }
    }

    pub fn backend(&mut self) -> &mut dyn Backend {
        self.backend.as_mut()
    }

    /// Whether the client has sent `notifications/initialized`.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// The `notifications/message` records queued since the last call.
    ///
    /// Log records belong to no particular request, so these go out after the reply to whatever
    /// line produced them rather than before it. [`serve`] drains this itself; a caller driving
    /// [`handle_line`] by hand does the same.
    pub fn take_notifications(&mut self) -> Vec<String> {
        if !self.logging {
            return vec![];
        }
        crate::logging::drain()
            .into_iter()
            .map(|record| json!({"jsonrpc": "2.0", "method": "notifications/message", "params": record}).to_string())
            .collect()
    }

    /// Serve newline-delimited JSON-RPC until `input` closes. Logs go to stderr only (stdout is
    /// the protocol stream).
    ///
    /// Requests are read while others run. Calls that change a document, the timeline or the
    /// app run one at a time in the order they came ([`Server::handle`]); the tools in
    /// [`CONCURRENT_TOOLS`] (reads, local lookups, waiting on an export or a profile) run beside
    /// them on a backend of their own ([`Backend::forker`]), so a lookup never waits behind a
    /// long `script_run`. `ping` is answered at once, `notifications/cancelled` stops the call it
    /// names (no reply is sent for it) and a request with `_meta.progressToken` gets
    /// `notifications/progress` from the tools that report it.
    pub fn serve<R: BufRead + Send, W: Write + Send>(&mut self, input: R, output: W) -> std::io::Result<()> {
        let (out_tx, out_rx) = mpsc::channel::<String>();
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let inflight = Inflight::default();
        let forker = self.backend.forker();
        let pool: Mutex<Vec<Box<dyn Backend + Send>>> = Mutex::new(vec![]);
        let running = AtomicUsize::new(0);
        let result = std::thread::scope(|scope| {
            let writer = scope.spawn(move || write_lines(out_rx, output));
            let reader = {
                let out_tx = out_tx.clone();
                let (inflight, pool, running) = (&inflight, &pool, &running);
                scope.spawn(move || -> std::io::Result<()> {
                    for line in input.lines() {
                        let line = line?;
                        let job = route(line, &out_tx, inflight);
                        let Some(Job::Msg(msg, ctx)) = job else {
                            if let Some(job) = job {
                                // The serial side is gone only when serve is ending.
                                let _ = job_tx.send(job);
                            }
                            continue;
                        };
                        let name = (msg.get("method").and_then(Value::as_str) == Some("tools/call"))
                            .then(|| msg.pointer("/params/name").and_then(Value::as_str))
                            .flatten()
                            .filter(|n| CONCURRENT_TOOLS.contains(n));
                        let make: Option<Forker> = match (name, &forker) {
                            (Some(_), Some(f)) => Some(f.clone()),
                            (Some(n), None) if LOCAL_TOOLS.contains(&n) => Some(Arc::new(|| Box::new(Detached) as Box<dyn Backend + Send>)),
                            _ => None,
                        };
                        let Some(make) = make.filter(|_| {
                            running.fetch_add(1, Ordering::SeqCst) < MAX_PARALLEL || {
                                running.fetch_sub(1, Ordering::SeqCst);
                                false
                            }
                        }) else {
                            let _ = job_tx.send(Job::Msg(msg, ctx));
                            continue;
                        };
                        let out_tx = out_tx.clone();
                        let pooled = forker.is_some();
                        scope.spawn(move || {
                            let taken = if pooled { pool.lock().ok().and_then(|mut p| p.pop()) } else { None };
                            let mut b = taken.unwrap_or_else(|| make());
                            let reply = {
                                let _call = call_ctx::enter(ctx.clone());
                                concurrent_call(b.as_mut(), &msg)
                            };
                            if pooled && let Ok(mut p) = pool.lock() {
                                p.push(b);
                            }
                            running.fetch_sub(1, Ordering::SeqCst);
                            if let Some(reply) = finish(inflight, &msg, &ctx, Some(reply)) {
                                let _ = out_tx.send(reply.to_string());
                            }
                        });
                    }
                    Ok(())
                })
            };
            // The calls that keep their order, here, until the reader is done.
            for job in job_rx {
                let reply = match job {
                    Job::Line(line) => self.handle_line(&line),
                    Job::Msg(msg, ctx) => {
                        let reply = if ctx.cancelled.load(Ordering::SeqCst) {
                            None
                        } else {
                            let _call = call_ctx::enter(ctx.clone());
                            self.handle(msg.clone())
                        };
                        finish(&inflight, &msg, &ctx, reply).map(|r| r.to_string())
                    }
                };
                for line in reply.into_iter().chain(self.take_notifications()) {
                    let _ = out_tx.send(line);
                }
            }
            drop(out_tx);
            let read = reader.join().unwrap_or_else(|_| Err(std::io::Error::other("the request reader stopped")));
            let wrote = writer.join().unwrap_or_else(|_| Err(std::io::Error::other("the reply writer stopped")));
            read.and(wrote)
        });
        // The last calls' log lines are written before the process ends.
        crate::agent_log::flush(std::time::Duration::from_millis(500));
        result
    }

    /// Handle one line; returns the reply line (None for notifications and blank lines).
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let reply = match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) => {
                // Batches were removed in 2025-06-18; still answer older clients sensibly.
                if batch.is_empty() {
                    Some(error(Value::Null, INVALID_REQUEST, "empty batch"))
                } else {
                    let replies: Vec<Value> = batch.into_iter().filter_map(|m| self.handle(m)).collect();
                    (!replies.is_empty()).then_some(Value::Array(replies))
                }
            }
            Ok(msg) => self.handle(msg),
            Err(e) => Some(error(Value::Null, PARSE_ERROR, format!("parse error: {e}"))),
        };
        reply.map(|r| r.to_string())
    }

    /// Handle one JSON-RPC message; `None` for notifications and responses.
    pub fn handle(&mut self, msg: Value) -> Option<Value> {
        let Value::Object(o) = &msg else { return Some(error(Value::Null, INVALID_REQUEST, "message must be an object")) };
        let id = o.get("id").cloned();
        let Some(method) = o.get("method").and_then(Value::as_str) else {
            // A response to a server→client request (we send none) — ignore; anything else is invalid.
            if o.contains_key("result") || o.contains_key("error") {
                return None;
            }
            return Some(error(id.unwrap_or(Value::Null), INVALID_REQUEST, "missing `method`"));
        };
        let params = o.get("params").cloned().unwrap_or(Value::Null);
        let Some(id) = id else {
            self.notification(method, &params);
            return None;
        };
        if !(id.is_string() || id.is_number()) {
            return Some(error(Value::Null, INVALID_REQUEST, "`id` must be a string or number"));
        }
        // A bug that panics fails this request only; the server keeps serving.
        let r = splinx_engine::guard::catch_panic(|| self.request(method, &params))
            .unwrap_or_else(|msg| Err((INTERNAL_ERROR, format!("internal error in `{method}`: {msg} (please report this bug)"))));
        Some(match r {
            Ok(r) => response(id, r),
            Err((code, m)) => error(id, code, m),
        })
    }

    fn notification(&mut self, method: &str, _params: &Value) {
        match method {
            "notifications/initialized" => self.initialized = true,
            "notifications/cancelled" | "notifications/progress" | "notifications/roots/list_changed" => {}
            other => log::debug!("ignoring notification {other}"),
        }
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION);
                let version = if SUPPORTED_VERSIONS.contains(&asked) { asked } else { PROTOCOL_VERSION };
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {
                        "tools": {},
                        "resources": {},
                        "prompts": {"listChanged": false},
                        "completions": {},
                        "logging": {},
                    },
                    "serverInfo": {"name": "splinx", "title": "Splinx", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": instructions(self.backend.as_ref()),
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tool_definitions()})),
            "tools/call" => tools_call(self.backend.as_mut(), params),
            "resources/list" => Ok(resources::list()),
            "resources/templates/list" => Ok(resources::templates()),
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).ok_or((INVALID_PARAMS, "missing `uri`".to_string()))?;
                let v = resources::read(self.backend.as_mut(), uri).map_err(|e| match e {
                    resources::ReadError::NotFound(uri) => (RESOURCE_NOT_FOUND, format!("resource not found: {uri}")),
                    resources::ReadError::Invalid(why) => (INVALID_PARAMS, why),
                    resources::ReadError::Backend(why) => (INTERNAL_ERROR, why),
                })?;
                Ok(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}]}))
            }
            "prompts/list" => Ok(prompts::list()),
            "prompts/get" => {
                let name = params.get("name").and_then(Value::as_str).ok_or((INVALID_PARAMS, "missing prompt `name`".to_string()))?;
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                prompts::get(name, &args).map_err(|e| (INVALID_PARAMS, e))
            }
            "completion/complete" => Ok(prompts::complete(self.backend.as_mut(), params)),
            "logging/setLevel" => {
                // `level` is required. A null level is our own way of turning logging back off,
                // which the spec has no method for and a long session needs.
                let Some(asked) = params.get("level") else {
                    return Err((INVALID_PARAMS, "missing `level`".into()));
                };
                let level = if asked.is_null() { None } else { asked.as_str() };
                crate::logging::set_level(level).map_err(|_| match level {
                    Some(given) => (INVALID_PARAMS, format!("unknown level `{given}`")),
                    None => (INVALID_PARAMS, "`level` must be a severity name or null".to_string()),
                })?;
                self.logging = level.is_some();
                log::debug!("client set logging to {}", level.unwrap_or("off"));
                Ok(json!({}))
            }
            other => Err((METHOD_NOT_FOUND, format!("method not found: {other}"))),
        }
    }
}
