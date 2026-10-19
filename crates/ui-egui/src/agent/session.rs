//! The agent behind the panel: starting it, sending it what the user says and turning what it
//! does into chat entries. The session runs on a thread of its own ([`splinx_agent::Session`]); this
//! only drains its events, at most [`MAX_EVENTS`] a frame, so a chatty agent never stalls a frame.

use serde_json::Value;
use splinx_agent::{Command, Event, Launch, PromptPart, Session, ToolContent, ToolUpdate};

use super::transcript::{Choice, Entry, ModelChoice, Tool};
use super::{AgentKind, working_dir};
use crate::SplinxApp;

/// Events applied per frame; the rest wait for the next one (which is asked for at once).
const MAX_EVENTS: usize = 2000;
/// Characters kept of one agent message or reasoning (the oldest text goes first).
const MAX_ENTRY_TEXT: usize = 400_000;

/// The live connection: the session, which agent it runs and what it said about itself.
pub struct Connection {
    pub session: Session,
    pub kind: AgentKind,
    pub command: String,
    /// The agent's own name and version (`initialize`).
    pub agent: Option<(String, String)>,
    /// The session opened (prompts sent before wait for it).
    pub ready: bool,
    /// Prompts sent before the session opened.
    pub queued: Vec<Vec<PromptPart>>,
    /// The id of the session's model option.
    pub model_option: Option<String>,
    /// Tools the user allowed for this session ([`super::canvas::session_key`]): asked no more.
    pub session_allowed: std::collections::HashSet<String>,
    /// The session has Splinx's canvas tools; its first prompt said where it is.
    pub canvas: bool,
    pub intro_sent: bool,
    /// The session's modes and the current one.
    pub modes: Vec<(String, String)>,
    pub mode: Option<String>,
}

/// Start the chosen agent in the working folder.
fn connect(app: &mut SplinxApp, ctx: Option<&egui::Context>) -> Result<(), String> {
    let command = app.ui.agent.command();
    if command.is_empty() {
        return Err("Choose an agent command first (the agent picker, Custom Agent)".into());
    }
    let cwd = working_dir(app);
    let waker: splinx_agent::Waker = match ctx.cloned().or_else(|| app.agent.ctx.clone()) {
        Some(ctx) => std::sync::Arc::new(move || ctx.request_repaint()),
        None => std::sync::Arc::new(|| {}),
    };
    #[cfg(test)]
    if app.agent.mock {
        let session = Session::with_transport(splinx_agent::mock::start(), cwd, waker);
        start(app, session, command, false);
        return Ok(());
    }
    let mut launch = Launch::from_command(&command, &cwd)?;
    // Signing in with the agent's account: no API key from Splinx's environment reaches it.
    launch.env_remove = app.ui.agent.removed_vars();
    let mut canvas = false;
    if !app.ui.agent.canvas_off {
        match super::canvas::mcp_server(app) {
            Ok(server) => {
                launch.mcp_servers.push(server);
                canvas = true;
            }
            Err(e) => app.agent.push(Entry::Notice { text: format!("The agent can't reach the canvas: {e}"), error: true }),
        }
    }
    // An app opened from the Finder has a short PATH: the adapters' npx and node live elsewhere.
    let path = splinx_engine::search_path::child_path();
    if let Some(found) = splinx_engine::search_path::find_in(&launch.program, &path) {
        launch.program = found.to_string_lossy().into_owned();
    }
    launch.env.push(("PATH".into(), path.to_string_lossy().into_owned()));
    let session = Session::start(launch, waker)?;
    start(app, session, command, canvas);
    Ok(())
}

/// Keep `session` as the panel's connection.
fn start(app: &mut SplinxApp, session: Session, command: String, canvas: bool) {
    app.agent.connection = Some(Connection {
        session,
        kind: app.ui.agent.agent,
        command,
        agent: None,
        ready: false,
        queued: vec![],
        model_option: None,
        session_allowed: Default::default(),
        canvas,
        intro_sent: false,
        modes: vec![],
        mode: None,
    });
    app.agent.push(Entry::Notice { text: format!("Starting {}…", app.ui.agent.agent.label()), error: false });
}

/// End the session (a new chat, another agent).
pub fn disconnect(app: &mut SplinxApp) {
    // Dropping the session stops the agent's process.
    app.agent.connection = None;
    app.agent.busy = None;
    app.agent.options.clear();
}

/// Send `parts` as the user's next message, starting the agent first when needed.
pub fn prompt(app: &mut SplinxApp, parts: Vec<PromptPart>) -> Result<(), String> {
    let stale = app.agent.connection.as_ref().is_some_and(|c| c.kind != app.ui.agent.agent || c.command != app.ui.agent.command());
    if stale {
        disconnect(app);
    }
    if app.agent.connection.is_none() {
        connect(app, None)?;
    }
    let Some(c) = app.agent.connection.as_mut() else { return Err("The agent did not start".into()) };
    let mut parts = parts;
    if !c.intro_sent {
        c.intro_sent = true;
        parts.insert(0, super::canvas::intro(c.canvas));
    }
    if c.ready {
        c.session.send(Command::Prompt(parts))?;
    } else {
        c.queued.push(parts);
    }
    app.agent.busy = Some(crate::now_ms());
    Ok(())
}

/// Send a command to the running session (none: nothing to do).
pub fn command(app: &mut SplinxApp, cmd: Command) -> Result<(), String> {
    match app.agent.connection.as_ref() {
        Some(c) => c.session.send(cmd),
        None => Ok(()),
    }
}

/// Ask the session for model `id` (its model option's value).
pub fn set_model(app: &mut SplinxApp, id: &str) -> Result<(), String> {
    let Some(c) = app.agent.connection.as_ref() else { return Ok(()) };
    match &c.model_option {
        Some(opt) if c.ready => c.session.send(Command::SetOption { id: opt.clone(), value: id.to_string() }),
        _ => Ok(()),
    }
}

/// Take the session's events (once a frame).
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    if app.agent.ctx.is_none() {
        app.agent.ctx = Some(ctx.clone());
    }
    let Some(c) = app.agent.connection.as_ref() else { return };
    let mut events = vec![];
    while events.len() < MAX_EVENTS {
        match c.session.events.try_recv() {
            Ok(e) => events.push(e),
            Err(_) => break,
        }
    }
    if events.len() == MAX_EVENTS {
        ctx.request_repaint();
    }
    for e in events {
        apply(app, e);
    }
}

fn tool_from(c: splinx_agent::ToolCall) -> Tool {
    let mut t = Tool { id: c.id, title: c.title, kind: c.kind, status: c.status, open: false, ..Default::default() };
    t.input = c.raw_input.as_ref().map(show_input);
    set_content(&mut t, c.content, c.raw_output.as_ref());
    t
}

/// A tool's input as the card shows it: a command line as it is, else pretty JSON.
fn show_input(v: &Value) -> String {
    if let Some(cmd) = v.get("command").and_then(Value::as_str) {
        return cmd.to_string();
    }
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn set_content(t: &mut Tool, content: Vec<ToolContent>, raw_output: Option<&Value>) {
    let mut diffs = vec![];
    let mut text = vec![];
    for c in content {
        match c {
            ToolContent::Diff { path, old, new } => diffs.push((path, old, new)),
            ToolContent::Text(s) => text.push(s),
            ToolContent::Terminal(id) => text.push(format!("[terminal {id}]")),
        }
    }
    if !diffs.is_empty() {
        t.set_diffs(diffs);
    }
    if !text.is_empty() {
        t.output = Some(text.join("\n"));
    } else if let Some(v) = raw_output.filter(|v| !v.is_null()) {
        t.output = Some(v.as_str().map_or_else(|| serde_json::to_string_pretty(v).unwrap_or_default(), str::to_string));
    }
}

fn update_tool(t: &mut Tool, u: ToolUpdate) {
    if let Some(v) = u.title {
        t.title = v;
    }
    if let Some(v) = u.kind {
        t.kind = v;
    }
    if let Some(v) = u.status {
        t.status = v;
    }
    if let Some(v) = &u.raw_input {
        t.input = Some(show_input(v));
    }
    if let Some(c) = u.content {
        set_content(t, c, u.raw_output.as_ref());
    } else if let Some(v) = u.raw_output.as_ref().filter(|v| !v.is_null()) {
        t.output = Some(v.as_str().map_or_else(|| serde_json::to_string_pretty(v).unwrap_or_default(), str::to_string));
    }
}

/// Append `chunk` to `s`, keeping at most [`MAX_ENTRY_TEXT`] characters.
fn append(s: &mut String, chunk: &str) {
    s.push_str(chunk);
    if s.len() > MAX_ENTRY_TEXT {
        let mut cut = s.len() - MAX_ENTRY_TEXT;
        while !s.is_char_boundary(cut) {
            cut += 1;
        }
        s.drain(..cut);
    }
}

fn apply(app: &mut SplinxApp, e: Event) {
    let mut save = false;
    apply_event(app, e, &mut save);
    if save {
        super::history::save(app);
    }
}

fn apply_event(app: &mut SplinxApp, e: Event, save: &mut bool) {
    let rt = &mut app.agent;
    match e {
        Event::Started { agent, version } => {
            if let Some(c) = rt.connection.as_mut() {
                c.agent = Some((agent, version));
            }
        }
        Event::SessionReady { modes, mode, options, .. } => {
            // The "Starting…" note has done its job.
            if let Some(Entry::Notice { text, error: false }) = rt.entries.last()
                && text.starts_with("Starting ")
            {
                rt.entries.pop();
            }
            let model = options.iter().find(|o| o.category.as_deref() == Some("model")).cloned();
            rt.options = model
                .as_ref()
                .map(|m| m.values.iter().map(|(id, name, d)| ModelChoice { id: id.clone(), name: name.clone(), description: d.clone() }).collect())
                .unwrap_or_default();
            let wanted = app.ui.agent.models.get(app.ui.agent.agent.id()).cloned();
            let rt = &mut app.agent;
            if let Some(c) = rt.connection.as_mut() {
                c.ready = true;
                c.modes = modes.into_iter().map(|m| (m.id, m.name)).collect();
                c.mode = mode;
                c.model_option = model.as_ref().map(|m| m.id.clone());
                if let (Some(m), Some(w)) = (&model, wanted)
                    && m.current != w
                    && m.values.iter().any(|v| v.0 == w)
                {
                    // Sent before the queued prompts, so they run on the chosen model.
                    let _ = c.session.send(Command::SetOption { id: m.id.clone(), value: w });
                }
                for parts in std::mem::take(&mut c.queued) {
                    if let Err(err) = c.session.send(Command::Prompt(parts)) {
                        rt.entries.push(Entry::Notice { text: err, error: true });
                    }
                }
            }
        }
        Event::AgentText(chunk) => match rt.entries.last_mut() {
            Some(Entry::Agent { text }) => append(text, &chunk),
            _ => rt.push(Entry::Agent { text: chunk }),
        },
        Event::Thought(chunk) => match rt.entries.last_mut() {
            Some(Entry::Thought { text, .. }) => append(text, &chunk),
            _ => rt.push(Entry::Thought { text: chunk, open: false }),
        },
        Event::UserText(chunk) => match rt.entries.last_mut() {
            Some(Entry::User { text, .. }) => append(text, &chunk),
            _ => rt.push(Entry::User { text: chunk, chips: vec![] }),
        },
        Event::ToolCall(c) => {
            let id = c.id.clone();
            let tool = tool_from(c);
            match rt.entries.iter_mut().rev().find_map(|e| match e {
                Entry::Tool(t) if t.id == id => Some(t),
                _ => None,
            }) {
                Some(t) => *t = Tool { open: t.open, ..tool },
                None => rt.push(Entry::Tool(tool)),
            }
        }
        Event::ToolUpdate(u) => {
            let id = u.id.clone();
            match rt.entries.iter_mut().rev().find_map(|e| match e {
                Entry::Tool(t) if t.id == id => Some(t),
                _ => None,
            }) {
                Some(t) => update_tool(t, u),
                None => {
                    let mut t = Tool { id, kind: "other".into(), status: "pending".into(), ..Default::default() };
                    update_tool(&mut t, u);
                    rt.push(Entry::Tool(t));
                }
            }
        }
        Event::Plan(steps) => {
            let steps: Vec<(String, String)> = steps.into_iter().map(|s| (s.content, s.status)).collect();
            // A plan replaces the turn's previous one.
            let last_user = rt.entries.iter().rposition(|e| matches!(e, Entry::User { .. })).unwrap_or(0);
            match rt.entries.iter_mut().skip(last_user).rev().find_map(|e| match e {
                Entry::Plan(p) => Some(p),
                _ => None,
            }) {
                Some(p) => *p = steps,
                None => rt.push(Entry::Plan(steps)),
            }
        }
        Event::Mode(m) => {
            if let Some(c) = rt.connection.as_mut() {
                c.mode = Some(m);
            }
        }
        Event::Options(options) => {
            if let Some(m) = options.iter().find(|o| o.category.as_deref() == Some("model")) {
                rt.options =
                    m.values.iter().map(|(id, name, d)| ModelChoice { id: id.clone(), name: name.clone(), description: d.clone() }).collect();
            }
        }
        Event::Commands(_) | Event::Usage { .. } => {}
        Event::Permission { request, tool, options } => {
            let title = tool.title.clone().unwrap_or_else(|| "Run a tool".to_string());
            let key = super::canvas::session_key(tool.name.as_deref(), &title);
            let allowed = rt.connection.as_ref().is_some_and(|c| c.session_allowed.contains(&key));
            if super::canvas::auto_allowed(tool.name.as_deref(), &title) || allowed {
                // Reading the canvas, or a tool allowed for this session: no question.
                let pick = options.iter().find(|o| o.kind == "allow_once").or_else(|| options.iter().find(|o| o.kind == "allow_always"));
                if let (Some(o), Some(c)) = (pick, rt.connection.as_ref()) {
                    if let Err(e) = c.session.send(Command::Permission { request, option: Some(o.id.clone()) }) {
                        rt.push(Entry::Notice { text: e, error: true });
                    }
                    return;
                }
            }
            let kind = tool.kind.clone().unwrap_or_default();
            let detail = tool.raw_input.as_ref().map(show_input).filter(|d| !d.trim().is_empty() && *d != title);
            let choices = options.into_iter().map(|o| Choice { id: o.id, name: o.name, kind: o.kind }).collect();
            rt.push(Entry::Permission { request, title, kind, tool: tool.id, key, detail, choices, answer: None });
        }
        Event::TurnEnded(reason) => {
            rt.busy = None;
            *save = true;
            // Requests the agent left open are void.
            for e in rt.entries.iter_mut() {
                if let Entry::Permission { answer: answer @ None, .. } = e {
                    *answer = Some("Not needed any more".into());
                }
            }
            match reason.as_str() {
                "cancelled" => rt.push(Entry::Notice { text: "Stopped".into(), error: false }),
                "max_tokens" => rt.push(Entry::Notice { text: "The answer hit the agent's length limit".into(), error: true }),
                "max_turn_requests" => rt.push(Entry::Notice { text: "The agent hit its limit of steps for one turn".into(), error: true }),
                "refusal" => rt.push(Entry::Notice { text: "The agent declined".into(), error: true }),
                _ => {}
            }
        }
        Event::Error(msg) => rt.push(Entry::Notice { text: friendly(&msg), error: true }),
        Event::Exited(err) => {
            rt.connection = None;
            rt.busy = None;
            if let Some(err) = err {
                rt.push(Entry::Notice { text: format!("The agent stopped: {}", friendly(&err)), error: true });
            }
        }
    }
}

/// An error as the chat shows it: long protocol errors trimmed, the usual causes explained.
fn friendly(msg: &str) -> String {
    let lower = msg.to_ascii_lowercase();
    let hint = if lower.contains("no such file") || lower.contains("not found") && lower.contains("npx") {
        " (is Node.js installed? The adapters run through npx)"
    } else if lower.contains("auth") || lower.contains("login") || lower.contains("api key") {
        " (sign in with the agent's own command line first, e.g. `claude` then /login, or `codex login`; or switch the header's badge to API key. Splinx never handles credentials)"
    } else {
        ""
    };
    let short: String = msg.chars().take(600).collect();
    format!("{short}{hint}")
}
