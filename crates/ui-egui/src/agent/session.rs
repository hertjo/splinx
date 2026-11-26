//! The agent behind the panel: starting it, sending it what the user says and turning what it
//! does into chat entries. The session runs on a thread of its own ([`splinx_agent::Session`]); this
//! only drains its events, at most [`MAX_EVENTS`] a frame, so a chatty agent never stalls a frame.

use serde_json::Value;
use splinx_agent::{Command, Event, Launch, PromptPart, Session, ToolContent, ToolUpdate};

use super::AgentKind;
use super::transcript::{Choice, Entry, ModelChoice, Tool};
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
    /// What the first prompt says about the workspace's instructions and skills.
    pub workspace_note: Option<String>,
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
    let waker: splinx_agent::Waker = match ctx.cloned().or_else(|| app.agent.ctx.clone()) {
        Some(ctx) => std::sync::Arc::new(move || ctx.request_repaint()),
        None => std::sync::Arc::new(|| {}),
    };
    #[cfg(test)]
    if app.agent.mock {
        let session = Session::with_transport(splinx_agent::mock::start_with(mock_auth(app)), super::workspace::prepare(app), waker);
        start(app, session, command, false, None);
        return Ok(());
    }
    let mut launch = launch_for(app)?;
    let kind = app.ui.agent.agent;
    if app.ui.agent.account() == super::Account::ApiKey && !kind.key_vars().is_empty() && !super::signin::key_present(kind) {
        let text = super::signin::detail(kind, super::Account::ApiKey, false);
        app.agent.push(Entry::Notice { text, error: true });
    }
    let mut canvas = false;
    if !app.ui.agent.canvas_off {
        match super::canvas::mcp_server(app) {
            Ok(server) => {
                launch.mcp_servers.push(server);
                launch.system_prompt = Some(format!("{}\n\n{}\n\n{}", splinx_engine::AGENT_GUIDE, super::suggest::PROMPT, super::plan::PROMPT));
                canvas = true;
            }
            Err(e) => app.agent.push(Entry::Notice { text: format!("The agent can't reach the canvas: {e}"), error: true }),
        }
    }
    let note = super::workspace::note(kind, &launch.cwd);
    let session = Session::start(launch, waker)?;
    start(app, session, command, canvas, note);
    Ok(())
}

/// The mock agent's login in tests (one per app, made on first use).
#[cfg(test)]
pub fn mock_auth(app: &mut SplinxApp) -> std::sync::Arc<splinx_agent::mock::MockAuth> {
    app.agent.mock_auth.get_or_insert_with(|| splinx_agent::mock::MockAuth::new(true)).clone()
}

/// The chosen agent's process as it starts: its command in the working folder, without the API
/// key variables when it signs in with its account, found by its absolute path (an app opened
/// from the Finder has a short PATH: the adapters' npx and node live elsewhere).
pub fn launch_for(app: &SplinxApp) -> Result<Launch, String> {
    let command = app.ui.agent.command();
    if command.is_empty() {
        return Err("Choose an agent command first (the agent picker, Custom Agent)".into());
    }
    let mut launch = Launch::from_command(&command, &super::workspace::prepare(app))?;
    // Signing in with the agent's account: no API key from Splinx's environment reaches it.
    launch.env_remove = app.ui.agent.removed_vars();
    resolve_program(&mut launch, &app.ui.agent.node_path, &splinx_engine::search_path::child_path())?;
    Ok(launch)
}

/// A waker that asks the UI for a frame.
pub fn waker(app: &SplinxApp) -> splinx_agent::Waker {
    match app.agent.ctx.clone() {
        Some(ctx) => std::sync::Arc::new(move || ctx.request_repaint()),
        None => std::sync::Arc::new(|| {}),
    }
}

/// Node's tools: started by their absolute path, with their folder first on the PATH.
const NODE_TOOLS: [&str; 2] = ["npx", "node"];

/// `name` (`npx` or `node`): in the Node.js path set in the agent settings when there is one,
/// else `$SPLINX_<NAME>`, else on `path`. Missing: what to do about it and where it looked.
pub fn find_node_tool(name: &str, node_path: &str, path: &std::ffi::OsStr) -> Result<std::path::PathBuf, String> {
    use splinx_engine::search_path::{find_tool_in, tool_at};
    if !node_path.trim().is_empty() {
        return tool_at(node_path, name).map_err(|e| {
            format!("The Node.js (npx) path set in the agent settings doesn't work: {e}. Fix it or clear it in the agent picker's Settings")
        });
    }
    find_tool_in(name, path).map_err(|e| {
        format!(
            "Node.js wasn't found, and the agent's adapter runs through {name}: {e}. Install Node.js (nodejs.org, Homebrew, nvm, fnm, Volta…) or set the Node.js (npx) path in the agent picker's Settings"
        )
    })
}

/// Point `launch` at its program's absolute path and give it `path` as its PATH. Node's tools
/// ([`find_node_tool`]) must be found, and their folder goes first so the `node` their script
/// runs is the one installed with them; any other program is looked up on `path` (a program
/// that isn't found starts as it is and fails with the system's message).
pub fn resolve_program(launch: &mut Launch, node_path: &str, path: &std::ffi::OsStr) -> Result<(), String> {
    use splinx_engine::search_path::{compose, find_in};
    let mut path = path.to_os_string();
    if NODE_TOOLS.contains(&launch.program.as_str()) {
        let found = find_node_tool(&launch.program, node_path, &path)?;
        if let Some(dir) = found.parent() {
            path = compose(None, &[dir.to_path_buf()], Some(&path));
        }
        launch.program = found.to_string_lossy().into_owned();
    } else if let Some(found) = find_in(&launch.program, &path) {
        launch.program = found.to_string_lossy().into_owned();
    }
    launch.env.push(("PATH".into(), path.to_string_lossy().into_owned()));
    // What the agent starts (the MCP server, splinx-cli) has the app's PATH: no login shell again.
    launch.env.push((splinx_engine::search_path::NO_LOGIN_PATH.into(), "1".into()));
    Ok(())
}

/// Keep `session` as the panel's connection.
fn start(app: &mut SplinxApp, session: Session, command: String, canvas: bool, workspace_note: Option<String>) {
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
        workspace_note,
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
    app.agent.answer_done = true;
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
        parts.insert(0, super::canvas::intro(c.canvas, c.workspace_note.as_deref()));
    }
    if c.ready {
        c.session.send(Command::Prompt(parts))?;
    } else {
        c.queued.push(parts);
    }
    app.agent.busy = Some(crate::now_ms());
    app.agent.answer_done = true;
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
    super::signin::poll(app);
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
    // The turn ended: the message sent meanwhile goes out now.
    super::send_queued(app);
}

fn tool_from(c: splinx_agent::ToolCall) -> Tool {
    let mut t = Tool { id: c.id, title: c.title, kind: c.kind, status: c.status, open: false, ..Default::default() };
    t.input = c.raw_input.as_ref().map(show_input);
    set_content(&mut t, c.content, c.raw_output.as_ref());
    t.started = Some(crate::now_ms());
    stamp_end(&mut t);
    t
}

/// A finished call gets its end time (once).
fn stamp_end(t: &mut Tool) {
    if t.ended.is_none() && matches!(t.status.as_str(), "completed" | "failed") {
        t.ended = Some(crate::now_ms());
    }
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
    if t.started.is_none() {
        t.started = Some(crate::now_ms());
    }
    stamp_end(t);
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

/// Tests: apply one event as [`poll`] does.
#[cfg(test)]
pub fn apply_for_test(app: &mut SplinxApp, e: Event) {
    apply(app, e);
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
        Event::Started { agent, version, auth_methods, logout } => {
            if let Some(c) = rt.connection.as_mut() {
                c.agent = Some((agent, version));
            }
            if !auth_methods.is_empty() {
                rt.auth.methods = auth_methods;
            }
            rt.auth.logout |= logout;
        }
        Event::AuthStatus(status) => rt.auth.status = Some(status),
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
        Event::AgentText(chunk) => {
            super::voice::heard(rt, &chunk);
            match rt.entries.last_mut() {
                Some(Entry::Agent { text }) if !rt.answer_done => append(text, &chunk),
                _ => rt.push(Entry::Agent { text: chunk }),
            }
            rt.answer_done = false;
        }
        Event::Thought(chunk) => match rt.entries.last_mut() {
            Some(Entry::Thought { text, .. }) => append(text, &chunk),
            _ => rt.push(Entry::Thought { text: chunk, open: false }),
        },
        Event::UserText(chunk) => match rt.entries.last_mut() {
            Some(Entry::User { text, .. }) => append(text, &chunk),
            _ => rt.push(Entry::User { text: chunk, chips: vec![] }),
        },
        Event::ToolCall(c) if rt.question_tools.contains(&c.id) => {}
        Event::ToolCall(c) if super::canvas::splinx_tool(c.name.as_deref().unwrap_or(&c.title)) == Some("ask_user") => {
            // Its question card stands for it.
            rt.question_tools.insert(c.id);
        }
        Event::ToolUpdate(u) if rt.question_tools.contains(&u.id) => {}
        Event::ToolCall(c) => {
            let id = c.id.clone();
            if super::palette::is_palette_tool(c.name.as_deref(), &c.title) {
                rt.palette_tools.insert(id.clone());
            }
            let tool = tool_from(c);
            match rt.entries.iter_mut().rev().find_map(|e| match e {
                Entry::Tool(t) if t.id == id => Some(t),
                _ => None,
            }) {
                Some(t) => *t = Tool { open: t.open, started: t.started.or(tool.started), ..tool },
                None => rt.push(Entry::Tool(tool)),
            }
            super::palette::follow(rt, &id);
        }
        Event::ToolUpdate(u) => {
            let id = u.id.clone();
            match rt.entries.iter_mut().rev().find_map(|e| match e {
                Entry::Tool(t) if t.id == id => Some(t),
                _ => None,
            }) {
                Some(t) => update_tool(t, u),
                None => {
                    let mut t = Tool { id: id.clone(), kind: "other".into(), status: "pending".into(), ..Default::default() };
                    update_tool(&mut t, u);
                    rt.push(Entry::Tool(t));
                }
            }
            super::palette::follow(rt, &id);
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
        Event::Commands(c) => rt.agent_commands = c,
        Event::Usage { used, size } => rt.usage = Some((used, size)),
        Event::Permission { request, tool, options } => {
            let title = tool.title.clone().unwrap_or_else(|| "Run a tool".to_string());
            let key = super::canvas::session_key(tool.name.as_deref(), &title);
            let allowed = rt.connection.as_ref().is_some_and(|c| super::canvas::session_allows(&c.session_allowed, &key));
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
            // The agent waits for this answer: a user looking at another window is told (the
            // Dock icon bounces once on macOS, the taskbar button flashes on Windows, an urgency
            // hint on Linux; nothing while the app is in front).
            if let Some(ctx) = rt.ctx.as_ref() {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
            }
        }
        Event::Questions { request, tool, message, questions } => {
            if let Some(id) = tool {
                // The question card stands for the tool call that asks (Claude Code's).
                while let Some(pos) = rt.entries.iter().position(|e| matches!(e, Entry::Tool(t) if t.id == id)) {
                    rt.entries.remove(pos);
                    rt.activity.removed(pos);
                }
                rt.heights.clear();
                rt.group_heights.clear();
                rt.md.clear();
                rt.question_tools.insert(id);
            }
            rt.ask(super::question::Source::Acp(request), message, questions);
        }
        Event::TurnEnded(reason) => {
            rt.busy = None;
            rt.answer_done = true;
            super::voice::finished(rt);
            *save = true;
            super::question::close_open(&mut rt.entries, super::question::State::Expired);
            // Requests the agent left open are void.
            for e in rt.entries.iter_mut() {
                if let Entry::Permission { answer: answer @ None, .. } = e {
                    *answer = Some("Not needed any more".into());
                }
            }
            if reason == "end_turn" {
                rt.auth_needed = false;
            }
            match reason.as_str() {
                "cancelled" => rt.push(Entry::Notice { text: "Stopped".into(), error: false }),
                "max_tokens" => rt.push(Entry::Notice { text: "The answer hit the agent's length limit".into(), error: true }),
                "max_turn_requests" => rt.push(Entry::Notice { text: "The agent hit its limit of steps for one turn".into(), error: true }),
                "refusal" => rt.push(Entry::Notice { text: "The agent declined".into(), error: true }),
                _ => {}
            }
        }
        Event::Error(msg) if super::signin::is_auth_error(&msg) => super::signin::show_card(rt, app.ui.agent.agent),
        Event::Error(msg) => rt.push(Entry::Notice { text: friendly(&msg), error: true }),
        Event::Exited(err) => {
            rt.connection = None;
            rt.busy = None;
            rt.answer_done = true;
            // Messages still waiting go back into the input: nothing the user wrote is lost.
            let waiting: Vec<String> = rt.queued.drain(..).map(|q| q.text).collect();
            if !waiting.is_empty() {
                let input = std::mem::take(&mut rt.input);
                rt.input = waiting.into_iter().chain((!input.trim().is_empty()).then_some(input)).collect::<Vec<_>>().join("\n\n");
            }
            super::question::close_open(&mut rt.entries, super::question::State::Cancelled);
            match err {
                Some(err) if super::signin::is_auth_error(&err) => super::signin::show_card(rt, app.ui.agent.agent),
                Some(err) => rt.push(Entry::Notice { text: format!("The agent stopped: {}", friendly(&err)), error: true }),
                None => {}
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
        " (use Sign in in the header's badge menu, or switch it to API key. Splinx never handles credentials)"
    } else {
        ""
    };
    let short: String = msg.chars().take(600).collect();
    format!("{short}{hint}")
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};

    use super::*;

    /// A temporary folder that goes away with the test.
    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn dir(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("sx-agent-node-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    /// A Node install in `root/bin` whose `npx` is a script that runs `node` (found on the PATH,
    /// like the real one's `#!/usr/bin/env node`), and `node` prints what it was given.
    fn fake_node(root: &Path) -> PathBuf {
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for (name, body) in [("npx", "#!/bin/sh\nexec node npx-cli \"$@\"\n"), ("node", "#!/bin/sh\necho \"node $*\"\n")] {
            let p = bin.join(name);
            std::fs::write(&p, body).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        bin
    }

    fn path_of(l: &Launch) -> String {
        l.env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.clone()).unwrap_or_default()
    }

    #[test]
    fn npx_starts_by_its_absolute_path_with_its_node_first() {
        let d = dir("spawn");
        let bin = fake_node(&d.0.join("nvm/versions/node/v24.14.1"));
        let path = std::env::join_paths([PathBuf::from("/usr/bin"), PathBuf::from("/bin"), bin.clone()]).unwrap();
        let mut launch = Launch::from_command("npx -y @agentclientprotocol/claude-agent-acp@latest", "/tmp").unwrap();
        launch.env_remove = vec!["ANTHROPIC_API_KEY".into()];
        resolve_program(&mut launch, "", &path).unwrap();
        let npx = bin.join("npx").to_string_lossy().into_owned();
        assert_eq!(launch.program, npx);
        assert!(path_of(&launch).starts_with(&format!("{}:", bin.display())), "{}", path_of(&launch));
        // Through `env -u`: the absolute path, never a bare `npx` for env to look up.
        let (program, args, env) = launch.process();
        assert_eq!(program, "/usr/bin/env");
        assert_eq!(args, ["-u", "ANTHROPIC_API_KEY", npx.as_str(), "-y", "@agentclientprotocol/claude-agent-acp@latest"]);
        // And it runs from an environment as bare as the Dock's.
        let out = std::process::Command::new(&program).args(&args).env_clear().envs(env).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "node npx-cli -y @agentclientprotocol/claude-agent-acp@latest");
    }

    #[test]
    fn the_node_path_setting_wins_and_is_checked() {
        let d = dir("setting");
        let bin = fake_node(&d.0.join("custom"));
        let path = std::ffi::OsString::from("/usr/bin:/bin");
        let mut launch = Launch::from_command("npx -y pkg", "/tmp").unwrap();
        resolve_program(&mut launch, &bin.join("node").to_string_lossy(), &path).unwrap();
        assert_eq!(launch.program, bin.join("npx").to_string_lossy());
        assert!(path_of(&launch).starts_with(&bin.to_string_lossy().into_owned()));
        let mut launch = Launch::from_command("npx -y pkg", "/tmp").unwrap();
        let e = resolve_program(&mut launch, &d.0.join("missing").to_string_lossy(), &path).unwrap_err();
        assert!(e.contains("doesn't exist") && e.contains("Settings"), "{e}");
    }

    #[test]
    fn a_missing_npx_says_where_it_looked_and_what_to_do() {
        let d = dir("missing");
        let path = std::env::join_paths([d.0.clone()]).unwrap();
        let mut launch = Launch::from_command("npx -y pkg", "/tmp").unwrap();
        let e = resolve_program(&mut launch, "", &path).unwrap_err();
        assert!(e.contains("Install Node.js") && e.contains("Node.js (npx) path") && e.contains(&d.0.to_string_lossy().into_owned()), "{e}");
        // Other programs start as they are when they aren't found.
        let mut launch = Launch::from_command("my-agent --acp", "/tmp").unwrap();
        resolve_program(&mut launch, "", &path).unwrap();
        assert_eq!(launch.program, "my-agent");
    }
}
