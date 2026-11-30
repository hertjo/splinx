//! The Agent panel: a chat with a coding agent (desktop only) docked at the right edge of the
//! window or floating over it, opened with ⌘E, Window › Agent or the command palette.
//!
//! The panel only renders state. Everything that talks to an agent runs on background threads
//! and reaches the panel as events it drains once per frame ([`Runtime`]).
//!
//! Commands (`UI_COMMANDS`): `agent.panel {on?}`, `agent.float {on?}`, `agent.new`,
//! `agent.setInput {text}`, `agent.send {text?}`, `agent.status`. The web build has no agent
//! panel: the commands answer that it runs in the desktop app.

use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(not(target_arch = "wasm32"))]
use serde_json::json;

use crate::SplinxApp;

#[cfg(not(target_arch = "wasm32"))]
pub mod activity;
#[cfg(not(target_arch = "wasm32"))]
pub mod ansi;
#[cfg(not(target_arch = "wasm32"))]
pub mod attach;
#[cfg(not(target_arch = "wasm32"))]
pub mod brand;
#[cfg(not(target_arch = "wasm32"))]
pub mod canvas;
#[cfg(not(target_arch = "wasm32"))]
pub mod changes;
#[cfg(not(target_arch = "wasm32"))]
mod demo;
#[cfg(not(target_arch = "wasm32"))]
pub mod diff;
#[cfg(not(target_arch = "wasm32"))]
pub mod history;
#[cfg(not(target_arch = "wasm32"))]
pub mod markdown;
#[cfg(not(target_arch = "wasm32"))]
pub mod math;
#[cfg(not(target_arch = "wasm32"))]
pub mod md_view;
#[cfg(not(target_arch = "wasm32"))]
pub mod media;
#[cfg(not(target_arch = "wasm32"))]
pub mod meter;
#[cfg(not(target_arch = "wasm32"))]
pub mod palette;
#[cfg(not(target_arch = "wasm32"))]
pub mod plan;
#[cfg(not(target_arch = "wasm32"))]
pub mod point;
#[cfg(not(target_arch = "wasm32"))]
pub mod slash;
#[cfg(not(target_arch = "wasm32"))]
pub mod suggest;

#[cfg(not(target_arch = "wasm32"))]
pub mod panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod question;
#[cfg(not(target_arch = "wasm32"))]
pub mod session;
#[cfg(not(target_arch = "wasm32"))]
pub mod shell;
#[cfg(not(target_arch = "wasm32"))]
pub mod signin;
#[cfg(not(target_arch = "wasm32"))]
pub mod style_prefs;
#[cfg(not(target_arch = "wasm32"))]
pub mod transcript;
#[cfg(not(target_arch = "wasm32"))]
pub mod view;
#[cfg(not(target_arch = "wasm32"))]
pub mod voice;
#[cfg(not(target_arch = "wasm32"))]
pub mod workspace;

#[cfg(not(target_arch = "wasm32"))]
pub use transcript::{Entry, Runtime};

/// Input lines kept for ↑ (the oldest go first).
pub const MAX_HISTORY: usize = 100;

/// Which agent the panel talks to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    /// Claude Code, through its ACP adapter.
    #[default]
    Claude,
    /// Codex, through its ACP adapter.
    Codex,
    /// Any command that speaks ACP on stdio (Preferences or the picker set it).
    Custom,
}

impl AgentKind {
    pub const ALL: [AgentKind; 3] = [AgentKind::Claude, AgentKind::Codex, AgentKind::Custom];

    /// The id `agent.use` takes.
    pub fn id(self) -> &'static str {
        match self {
            AgentKind::Claude => "claude",
            AgentKind::Codex => "codex",
            AgentKind::Custom => "custom",
        }
    }

    /// The name the panel shows.
    pub fn label(self) -> &'static str {
        match self {
            AgentKind::Claude => "Claude Code",
            AgentKind::Codex => "Codex",
            AgentKind::Custom => "Custom Agent",
        }
    }

    /// What it is, under its name in the picker.
    pub fn blurb(self) -> &'static str {
        match self {
            AgentKind::Claude => "Anthropic, through its ACP adapter",
            AgentKind::Codex => "OpenAI, through its ACP adapter",
            AgentKind::Custom => "Any command that speaks ACP",
        }
    }

    /// The command that starts the adapter (fetched by npx on first use; the agent's own login
    /// is used, Splinx never sees credentials).
    pub fn default_command(self) -> &'static str {
        match self {
            AgentKind::Claude => "npx -y @agentclientprotocol/claude-agent-acp@latest",
            AgentKind::Codex => "npx -y @agentclientprotocol/codex-acp@latest",
            AgentKind::Custom => "",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id().eq_ignore_ascii_case(id.trim()))
    }
}

/// How an agent signs in: its own login (a subscription, the default) or an API key from the
/// environment Splinx was started in. Splinx never stores or shows the key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Account {
    #[default]
    Subscription,
    ApiKey,
}

impl Account {
    pub fn id(self) -> &'static str {
        match self {
            Account::Subscription => "account",
            Account::ApiKey => "apiKey",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim() {
            "account" | "subscription" => Some(Account::Subscription),
            "apiKey" | "api-key" | "api_key" | "key" => Some(Account::ApiKey),
            _ => None,
        }
    }
}

impl AgentKind {
    /// The environment variables that would make the agent bill an API key instead of its
    /// login (removed from its environment with [`Account::Subscription`]).
    pub fn key_vars(self) -> &'static [&'static str] {
        match self {
            AgentKind::Claude => &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"],
            AgentKind::Codex => &["OPENAI_API_KEY", "CODEX_API_KEY"],
            AgentKind::Custom => &[],
        }
    }

    /// What the two ways of signing in are called for this agent.
    pub fn account_labels(self) -> (&'static str, &'static str) {
        match self {
            AgentKind::Codex => ("ChatGPT account", "API key"),
            _ => ("Claude account (subscription)", "API key"),
        }
    }
}

/// What the Agent panel keeps with the UI preferences.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPrefs {
    /// The panel is on screen.
    pub open: bool,
    /// It floats over the window instead of being docked at its right edge.
    pub floating: bool,
    /// The messages sent, oldest first (↑ in the input walks back through them).
    pub history: Vec<String>,
    /// The folder the agent and `!` commands work in; none: the agent workspace.
    pub working_dir: Option<String>,
    /// The agent chosen in the picker.
    pub agent: AgentKind,
    /// The command a custom agent runs.
    pub custom_command: String,
    /// The model chosen last, per agent id (a value of the session's model option).
    pub models: std::collections::BTreeMap<String, String>,
    /// Don't hand the agent Splinx's canvas tools (the MCP server).
    pub canvas_off: bool,
    /// How each agent signs in, by agent id (missing: its account).
    pub accounts: std::collections::BTreeMap<String, Account>,
    /// Where `npx` is (the file, or the folder holding it), for when it isn't found on its own;
    /// empty: looked for on the PATH and in the usual Node version managers' folders.
    pub node_path: String,
    /// Talking to the agent and hearing it ([`VoicePrefs`]).
    pub voice: VoicePrefs,
}

/// Voice settings, kept with the Agent panel's preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoicePrefs {
    /// Speech to text: `local` (Whisper on this computer), `wispr` (Wispr Flow's API), `wispr-app` (the Wispr Flow
    /// app types), `openai`, `elevenlabs`.
    pub dictation: String,
    /// The local Whisper model: `fast`, `good` or `best`.
    pub local_model: String,
    /// OpenAI's transcription model.
    pub openai_listen_model: String,
    /// Read the agent's replies aloud.
    pub speak: bool,
    /// The voice: `system`, `openai` or `elevenlabs`.
    pub voice: String,
    /// The system voice's name (empty: its default).
    pub system_voice: String,
    pub openai_voice: String,
    pub openai_tts_model: String,
    /// An ElevenLabs voice id.
    pub elevenlabs_voice: String,
    pub elevenlabs_model: String,
    /// How fast the voice talks (1 is normal).
    pub speed: f32,
    /// A held recording is sent as soon as it is let go (a clicked one waits in the input).
    pub send_on_release: bool,
    /// More words dictation should know, comma separated.
    pub words: String,
}

impl Default for VoicePrefs {
    fn default() -> Self {
        Self {
            dictation: "local".into(),
            local_model: "good".into(),
            openai_listen_model: "gpt-4o-mini-transcribe".into(),
            speak: false,
            voice: "system".into(),
            system_voice: String::new(),
            openai_voice: "coral".into(),
            openai_tts_model: "gpt-4o-mini-tts".into(),
            elevenlabs_voice: "21m00Tcm4TlvDq8ikWAM".into(),
            elevenlabs_model: "eleven_flash_v2_5".into(),
            speed: 1.0,
            send_on_release: true,
            words: String::new(),
        }
    }
}

impl AgentPrefs {
    /// How the chosen agent signs in.
    pub fn account(&self) -> Account {
        self.accounts.get(self.agent.id()).copied().unwrap_or_default()
    }

    /// The variables to remove from the chosen agent's environment.
    pub fn removed_vars(&self) -> Vec<String> {
        match self.account() {
            Account::Subscription => self.agent.key_vars().iter().map(|v| v.to_string()).collect(),
            Account::ApiKey => vec![],
        }
    }

    /// The command that starts the chosen agent.
    pub fn command(&self) -> String {
        match self.agent {
            AgentKind::Custom => self.custom_command.trim().to_string(),
            k => k.default_command().to_string(),
        }
    }

    /// Remember a sent message for ↑ (a repeat of the last one is kept once).
    pub fn remember(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() || self.history.last().is_some_and(|l| l == text) {
            return;
        }
        self.history.push(text.to_string());
        let extra = self.history.len().saturating_sub(MAX_HISTORY);
        self.history.drain(..extra);
    }
}

/// The folder the agent works in: the one chosen in the panel's header, else the agent workspace
/// ([`workspace`]), else the active document's folder, else the home folder.
pub fn working_dir(app: &SplinxApp) -> String {
    if let Some(dir) = app.ui.agent.working_dir.as_deref().filter(|d| !d.is_empty()) {
        return dir.to_string();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = workspace::dir() {
        return dir.to_string_lossy().into_owned();
    }
    fallback_dir(app)
}

/// The active document's folder, else the home folder.
pub fn fallback_dir(app: &SplinxApp) -> String {
    let doc_dir = app
        .session
        .active()
        .and_then(|d| d.path.as_deref())
        .and_then(|p| std::path::Path::new(p).parent())
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !p.is_empty());
    doc_dir.or_else(home_dir).unwrap_or_else(|| ".".to_string())
}

fn home_dir() -> Option<String> {
    std::env::var("HOME").ok().or_else(|| std::env::var("USERPROFILE").ok()).filter(|h| !h.is_empty())
}

/// A folder shown short: the home folder as `~`.
pub fn short_dir(dir: &str) -> String {
    let rest = home_dir().and_then(|home| dir.strip_prefix(home.as_str()).map(str::to_string));
    match rest {
        Some(rest) if rest.is_empty() => "~".to_string(),
        Some(rest) if rest.starts_with(['/', '\\']) => format!("~{rest}"),
        _ => dir.to_string(),
    }
}

/// `{on?: bool}`: the value to set, or the opposite of `current` when omitted.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn flag(p: &Value, current: bool) -> Result<bool, String> {
    match p.get("on") {
        None | Some(Value::Null) => Ok(!current),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err("on must be true or false".into()),
    }
}

/// Whether the panel is on screen.
pub fn panel_shown(app: &SplinxApp) -> bool {
    app.ui.agent.open && app.ui.screen_mode < 3
}

/// Run an `agent.*` command; `None` for other ids.
#[cfg(target_arch = "wasm32")]
pub fn command(_app: &mut SplinxApp, id: &str, _p: &Value) -> Option<Result<Value, String>> {
    id.starts_with("agent.").then(|| Err("The agent panel runs in the desktop app".to_string()))
}

/// Run an `agent.*` command; `None` for other ids.
#[cfg(not(target_arch = "wasm32"))]
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if id.starts_with("agent.voice.") {
        return voice::command(app, id, p);
    }
    Some(match id {
        "agent.panel" => flag(p, app.ui.agent.open).map(|on| {
            app.ui.agent.open = on;
            if on {
                app.agent.focus_input = true;
            }
            json!(on)
        }),
        "agent.float" => flag(p, app.ui.agent.floating).map(|on| {
            app.ui.agent.floating = on;
            app.ui.agent.open = true;
            json!(on)
        }),
        "agent.new" => {
            history::save(app);
            history::detach(app);
            session::disconnect(app);
            app.agent.new_chat();
            app.ui.agent.open = true;
            app.agent.focus_input = true;
            Ok(Value::Null)
        }
        "agent.rewind" | "agent.branch" => {
            let Some(index) = p.get("index").and_then(Value::as_u64).map(|i| i as usize) else {
                return Some(Err("index must be an entry index (agent.status)".into()));
            };
            if index >= app.agent.entries.len() {
                return Some(Err(format!("no entry {index}")));
            }
            // a turn under way stops first, and what waited for it is void
            if app.agent.busy.is_some() {
                let _ = app.run("agent.stop", json!({}));
                app.agent.busy = None;
            }
            app.agent.queued.clear();
            if id == "agent.branch" {
                history::save(app);
                history::detach(app);
                session::disconnect(app);
                app.agent.entries.truncate(index + 1);
                app.agent.history.replay_pending = true;
                history::save(app);
                app.agent.reset_view();
                return Some(Ok(json!({"entries": app.agent.entries.len()})));
            }
            // the message to edit: this one, or the one an answer answers
            let Some(user) = app.agent.entries[..=index].iter().rposition(|e| matches!(e, Entry::User { .. })) else {
                return Some(Err("no message of yours before it".into()));
            };
            let Some(Entry::User { text, chips }) = app.agent.entries.get(user).cloned() else { return Some(Err("not a message".into())) };
            session::disconnect(app);
            app.agent.entries.truncate(user);
            app.agent.history.replay_pending = !app.agent.entries.is_empty();
            app.agent.reset_view();
            app.agent.files = chips.iter().filter_map(|c| c.strip_prefix(attach::CHIP)).map(str::to_string).collect();
            app.agent.chips = chips.iter().filter_map(|c| canvas::Chip::ALL.into_iter().find(|k| k.id() == c)).collect();
            if p.get("resend").and_then(Value::as_bool).unwrap_or(false) {
                return Some(send(app, text));
            }
            app.agent.input = text;
            app.agent.focus_input = true;
            history::save(app);
            Ok(json!({"entries": app.agent.entries.len()}))
        }
        "agent.placeMedia" => {
            let Some(path) = p.get("path").and_then(Value::as_str) else { return Some(Err("path must be a picture's path".into())) };
            Some(media::place(app, path))?
        }
        "agent.point" => {
            if let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
                p.get("x0").and_then(Value::as_f64),
                p.get("y0").and_then(Value::as_f64),
                p.get("x1").and_then(Value::as_f64),
                p.get("y1").and_then(Value::as_f64),
            ) {
                let r = splinx_geom::Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
                let accent = crate::theme::Tokens::get(&egui::Context::default()).accent;
                return Some(point::attach(app, r, accent).map(|_| json!({"pointed": app.agent.pointed.len()})));
            }
            point::toggle(app, p.get("on").and_then(Value::as_bool));
            Ok(json!(app.agent.pointing.on))
        }
        "agent.setInput" => match p.get("text").and_then(Value::as_str) {
            Some(text) => {
                app.agent.input = text.to_string();
                app.ui.agent.open = true;
                Ok(Value::Null)
            }
            None => Err("text must be a string".into()),
        },
        "agent.send" => {
            let text = match p.get("text") {
                None | Some(Value::Null) => std::mem::take(&mut app.agent.input),
                Some(Value::String(s)) => s.clone(),
                Some(_) => return Some(Err("text must be a string".into())),
            };
            app.ui.agent.open = true;
            send(app, text)
        }
        "agent.status" => Ok(status_json(app)),
        "agent.use" => {
            let Some(kind) = p.get("agent").and_then(Value::as_str).and_then(AgentKind::from_id) else {
                return Some(Err("agent must be claude, codex or custom".into()));
            };
            if let Some(cmd) = p.get("command").and_then(Value::as_str) {
                app.ui.agent.custom_command = cmd.trim().to_string();
            }
            if kind == AgentKind::Custom && app.ui.agent.custom_command.is_empty() {
                return Some(Err("A custom agent needs a command (command: \"…\")".into()));
            }
            if kind != app.ui.agent.agent {
                app.ui.agent.agent = kind;
                session::disconnect(app);
            }
            app.ui.agent.open = true;
            Ok(json!({"agent": kind.id(), "command": app.ui.agent.command()}))
        }
        "agent.model" => match p.get("model").and_then(Value::as_str) {
            Some(model) => {
                let key = app.ui.agent.agent.id().to_string();
                app.ui.agent.models.insert(key, model.to_string());
                session::set_model(app, model).map(|_| json!(model))
            }
            None => Err("model must be a string".into()),
        },
        "agent.permission" => {
            let (Some(request), Some(option)) = (p.get("request").and_then(Value::as_u64), p.get("option").and_then(Value::as_str)) else {
                return Some(Err("request (a number) and option (an option id) are required".into()));
            };
            let mut found = None;
            let mut send_option = option.to_string();
            let mut remember = None;
            for e in app.agent.entries.iter_mut() {
                if let Entry::Permission { request: r, choices, answer, key, .. } = e
                    && *r == request
                    && answer.is_none()
                {
                    let Some(choice) = choices.iter().find(|c| c.id == option) else {
                        return Some(Err(format!("{option} is not an option of request {request}")));
                    };
                    let name = transcript::answered_label(&choice.kind, &choice.name);
                    if choice.kind == "allow_always" {
                        // Allowed for this session: the panel remembers it, and the agent is
                        // told "once" so nothing outlives the session in its settings.
                        remember = Some(key.clone());
                        if let Some(once) = choices.iter().find(|c| c.kind == "allow_once") {
                            send_option = once.id.clone();
                        }
                    }
                    *answer = Some(name.clone());
                    found = Some(name);
                }
            }
            match found {
                Some(name) => {
                    if let (Some(k), Some(c)) = (remember, app.agent.connection.as_mut()) {
                        c.session_allowed.insert(k);
                    }
                    session::command(app, splinx_agent::Command::Permission { request, option: Some(send_option) }).map(|_| json!({"answer": name}))
                }
                None => Err(format!("No open permission request {request}")),
            }
        }
        "agent.answer" => question::answer_command(app, p),
        "agent.ask" => question::ask_command(app, p),
        "agent.signIn" => signin::sign_in_command(app, p),
        "agent.signOut" => signin::sign_out_command(app),
        "agent.authStatus" => signin::status_command(app, p),
        "agent.retry" => signin::retry_command(app),
        "agent.askStatus" => question::ask_status_command(app, p),
        "agent.mode" => match p.get("mode").and_then(Value::as_str) {
            Some(mode) => {
                let known = app.agent.connection.as_ref().is_some_and(|c| c.modes.iter().any(|(id, _)| id == mode));
                if !known {
                    return Some(Err(format!("{mode} is not a mode of the running agent")));
                }
                session::command(app, splinx_agent::Command::SetMode(mode.to_string())).map(|_| json!(mode))
            }
            None => Err("mode must be a string".into()),
        },
        "agent.history" | "agent.history.open" | "agent.history.delete" | "agent.history.clear" => return history::command(app, id, p),
        "agent.changes" | "agent.undoTurn" | "agent.redoTurn" | "agent.compare" => return changes::command(app, id, p),
        "agent.account" => {
            let kind = app.ui.agent.agent;
            if kind.key_vars().is_empty() {
                return Some(Err("A custom agent signs in however its command does".into()));
            }
            let account = match p.get("mode").and_then(Value::as_str) {
                Some(m) => match Account::from_id(m) {
                    Some(a) => a,
                    None => return Some(Err("mode must be account or apiKey".into())),
                },
                None => match app.ui.agent.account() {
                    Account::Subscription => Account::ApiKey,
                    Account::ApiKey => Account::Subscription,
                },
            };
            if account != app.ui.agent.account() {
                app.ui.agent.accounts.insert(kind.id().to_string(), account);
                if app.agent.connection.is_some() {
                    // The adapter's environment is fixed when it starts: the next message starts it again.
                    session::disconnect(app);
                    let (a, k) = kind.account_labels();
                    let name = if account == Account::Subscription { a } else { k };
                    app.agent.push(Entry::Notice { text: format!("{} now signs in with: {name}", kind.label()), error: false });
                }
            }
            let present = kind.key_vars().iter().any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()));
            Ok(json!({"agent": kind.id(), "mode": account.id(), "keyInEnvironment": present}))
        }
        "agent.nodePath" => {
            match p.get("path") {
                None | Some(Value::Null) => {}
                Some(Value::String(path)) => {
                    let path = path.trim();
                    if !path.is_empty()
                        && let Err(e) = splinx_engine::search_path::tool_at(path, "npx")
                    {
                        return Some(Err(format!("Not a Node.js (npx) path: {e}")));
                    }
                    if path != app.ui.agent.node_path {
                        app.ui.agent.node_path = path.to_string();
                        // The adapter starts through npx: the next message starts it again.
                        session::disconnect(app);
                    }
                }
                Some(_) => return Some(Err("path must be a string".into())),
            }
            let npx = session::find_node_tool("npx", &app.ui.agent.node_path, &splinx_engine::search_path::child_path());
            Ok(json!({
                "path": app.ui.agent.node_path,
                "npx": npx.as_ref().ok().map(|p| p.to_string_lossy()),
                "error": npx.err(),
            }))
        }
        "agent.workingDir" => {
            let next = match p.get("path") {
                None => app.ui.agent.working_dir.clone(),
                Some(Value::Null) => None,
                Some(Value::String(path)) if path.trim().is_empty() => None,
                Some(Value::String(path)) if std::path::Path::new(path.trim()).is_dir() => Some(path.trim().to_string()),
                Some(Value::String(path)) => return Some(Err(format!("{path} isn't a folder"))),
                Some(_) => return Some(Err("path must be a string or null".into())),
            };
            if next != app.ui.agent.working_dir {
                app.ui.agent.working_dir = next;
                // The session works in the folder it started in: the next message starts one here.
                session::disconnect(app);
            }
            Ok(json!({
                "workingDir": working_dir(app),
                "workspace": workspace::dir().map(|d| d.to_string_lossy().into_owned()),
                "style": workspace::style_path().map(|d| d.to_string_lossy().into_owned()),
            }))
        }
        "agent.attach" => canvas::attach_command(app, p),
        "agent.canvas" => flag(p, !app.ui.agent.canvas_off).map(|on| {
            app.ui.agent.canvas_off = !on;
            // The next session (a new chat) gets or loses the canvas tools.
            json!(on)
        }),
        "agent.shell" => match p.get("command").and_then(Value::as_str) {
            Some(cmd) => {
                app.ui.agent.open = true;
                shell::run(app, cmd)
            }
            None => Err("command must be a string".into()),
        },
        "agent.shell.stop" => Ok(json!({"stopped": shell::stop(app, p.get("id").and_then(Value::as_u64))})),
        "agent.stop" => {
            let was = app.agent.busy.is_some();
            question::close_open(&mut app.agent.entries, question::State::Cancelled);
            if app.agent.connection.is_some() {
                // The turn ends when the agent says so (TurnEnded "cancelled").
                session::command(app, splinx_agent::Command::Cancel).map(|_| json!({"stopped": was}))
            } else {
                app.agent.busy = None;
                Ok(json!({"stopped": was}))
            }
        }
        "agent.group" => {
            let Some(index) = p.get("index").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok()) else {
                return Some(Err("index must be a chat entry index".into()));
            };
            let groups = activity::groups(&app.agent.entries, app.agent.busy.is_some());
            let Some(group) = activity::group_of(&groups, index) else {
                return Some(Err(format!("Entry {index} isn't in a group of tool activity")));
            };
            let open = match p.get("open") {
                None | Some(Value::Null) => !group.open(&app.agent.activity),
                Some(Value::Bool(b)) => *b,
                Some(_) => return Some(Err("open must be true or false".into())),
            };
            app.agent.activity.set(group.start, open);
            history::save(app);
            Ok(json!({"start": group.start, "open": open}))
        }
        "agent.expandAll" => flag(p, app.agent.activity.expand_all).map(|on| {
            app.agent.activity.set_all(on);
            history::save(app);
            json!({"on": on})
        }),
        "agent.demo" => {
            if p.get("questions").and_then(Value::as_bool) == Some(true) {
                demo::questions(app);
            } else if p.get("activity").and_then(Value::as_bool) == Some(true) {
                demo::activity(app);
            } else {
                demo::fill(app);
            }
            Ok(json!({"entries": app.agent.entries.len()}))
        }
        _ => return None,
    })
}

/// Send what the input holds (or `text`) to the agent.
#[cfg(not(target_arch = "wasm32"))]
pub fn send(app: &mut SplinxApp, text: String) -> Result<Value, String> {
    // a new message: the voice stops reading the last answer
    app.agent.voice.hush();
    let text = text.trim().to_string();
    if text.is_empty() && app.agent.files.is_empty() {
        return Err("Nothing to send".into());
    }
    app.agent.history_pos = None;
    if !text.starts_with('!')
        && let Some(id) = signin::login_input(app)
    {
        // A code for the sign-in running in the panel's terminal: it goes there, nowhere else.
        return signin::forward(app, id, &text);
    }
    app.ui.agent.remember(&text);
    // /new, /snapshot act in the panel
    if slash::act(app, &text) {
        return Ok(json!({"entries": app.agent.entries.len()}));
    }
    if let Some(command) = text.strip_prefix('!') {
        return shell::run(app, command);
    }
    let kind = app.ui.agent.agent;
    if kind != AgentKind::Custom && signin::is_login_command(&text, app.agent.auth_needed) {
        // `claude`, `/login`… can't work in the chat: the agent's own sign-in starts instead.
        app.agent.push(Entry::User { text, chips: vec![] });
        signin::show_card(&mut app.agent, kind);
        if let Err(e) = signin::sign_in(app, None) {
            app.agent.push(Entry::Notice { text: e, error: true });
        }
        return Ok(json!({"entries": app.agent.entries.len(), "signIn": true}));
    }
    // The user's earlier commands shrink to their header row: their output goes along as context.
    for e in app.agent.entries.iter_mut() {
        if let Entry::Shell(b) = e
            && !b.running
        {
            b.open = false;
        }
    }
    let chips = canvas::chips_for(&text, &app.agent.chips);
    app.agent.chips.clear();
    let files = std::mem::take(&mut app.agent.files);
    let mut held: Vec<String> = chips.iter().map(|c| c.id().to_string()).collect();
    held.extend(files.iter().map(|f| format!("{}{f}", attach::CHIP)));
    // The agent is still answering: the message waits for its turn to end (shown as pending),
    // so the two answers never run into each other.
    let queue = app.agent.busy.is_some() && app.agent.connection.is_some();
    if !queue {
        app.agent.push(Entry::User { text: text.clone(), chips: held.clone() });
    }
    let mut parts = shell::take_context(app);
    if !queue && std::mem::take(&mut app.agent.history.replay_pending) && app.agent.connection.is_none() {
        // A chat opened from the history: the new session gets the earlier conversation.
        let earlier = app.agent.entries.len().saturating_sub(1);
        let text = history::replay(app.agent.entries.get(..earlier).unwrap_or_default());
        if !text.is_empty() {
            parts.push(splinx_agent::PromptPart::Resource {
                uri: "splinx://context/earlier-conversation".into(),
                mime: Some("text/plain".into()),
                text: format!("This chat continues an earlier conversation with the user:\n{text}"),
            });
        }
    }
    parts.extend(canvas::context_parts(app, &chips));
    parts.extend(attach::parts(&files));
    // where the user pointed on the canvas
    for (k, note) in std::mem::take(&mut app.agent.pointed).into_iter().enumerate() {
        parts.push(splinx_agent::PromptPart::Resource { uri: format!("splinx://context/pointed/{k}"), mime: Some("text/plain".into()), text: note });
    }
    if !text.is_empty() {
        // a Splinx command goes as the prompt it stands for (the message shows what was typed)
        parts.push(splinx_agent::PromptPart::Text(slash::expand(&text)));
    }
    if queue {
        app.agent.queued.push(transcript::Queued { text, chips: held, parts });
        return Ok(json!({"entries": app.agent.entries.len(), "queued": app.agent.queued.len()}));
    }
    prompt_now(app, parts)
}

/// Send `parts` (the user's message is in the chat already).
#[cfg(not(target_arch = "wasm32"))]
fn prompt_now(app: &mut SplinxApp, parts: Vec<splinx_agent::PromptPart>) -> Result<Value, String> {
    // the documents as the turn finds them: what it changes can be compared and taken back
    changes::begin(app);
    if let Err(e) = session::prompt(app, parts) {
        app.agent.push(Entry::Notice { text: e.clone(), error: true });
        return Err(e);
    }
    Ok(json!({"entries": app.agent.entries.len()}))
}

/// The turn is over: the oldest message that waited for it ([`transcript::Queued`]) goes out.
#[cfg(not(target_arch = "wasm32"))]
pub fn send_queued(app: &mut SplinxApp) {
    if app.agent.busy.is_some() || app.agent.queued.is_empty() || app.agent.connection.is_none() {
        return;
    }
    let q = app.agent.queued.remove(0);
    app.agent.push(Entry::User { text: q.text, chips: q.chips });
    let _ = prompt_now(app, q.parts);
}

#[cfg(not(target_arch = "wasm32"))]
fn status_json(app: &SplinxApp) -> Value {
    json!({
        "open": app.ui.agent.open,
        "floating": app.ui.agent.floating,
        "agent": app.ui.agent.agent.id(),
        "account": app.ui.agent.account().id(),
        "connected": app.agent.connection.as_ref().is_some_and(|c| c.ready),
        "agentInfo": app.agent.connection.as_ref().and_then(|c| c.agent.clone()).map(|(name, version)| json!({"name": name, "version": version})),
        "busy": app.agent.busy.is_some(),
        "queued": app.agent.queued.iter().map(|q| q.text.as_str()).collect::<Vec<_>>(),
        "models": app.agent.options.iter().map(|o| json!({"id": o.id, "name": o.name})).collect::<Vec<_>>(),
        "command": app.ui.agent.command(),
        "nodePath": app.ui.agent.node_path,
        "model": app.ui.agent.models.get(app.ui.agent.agent.id()),
        "workingDir": working_dir(app),
        "input": app.agent.input,
        "usage": app.agent.usage.map(|(used, size)| json!({"used": used, "size": size})),
        "entries": app.agent.entries.iter().map(Entry::to_json).collect::<Vec<_>>(),
        "auth": signin::status_json(app),
        "activity": activity::to_json(&app.agent.entries, app.agent.busy.is_some(), &app.agent.activity),
    })
}

/// Whether an `agent.*` command is enabled (menus); `None` for other ids.
pub fn enabled(app: &SplinxApp, id: &str) -> Option<bool> {
    if !id.starts_with("agent.") {
        return None;
    }
    if cfg!(target_arch = "wasm32") {
        return Some(false);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if id == "agent.send" {
        return Some(!app.agent.input.trim().is_empty());
    }
    let _ = app;
    Some(true)
}

/// Whether an `agent.*` toggle is checked (menus); `None` for other ids.
pub fn checked(app: &SplinxApp, id: &str) -> Option<bool> {
    match id {
        "agent.panel" => Some(app.ui.agent.open),
        "agent.float" => Some(app.ui.agent.floating),
        _ => None,
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use super::*;

    fn app() -> SplinxApp {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.agent.mock = true;
        app
    }

    /// Poll the session until `done` holds (the mock agent answers within milliseconds).
    fn poll_until(app: &mut SplinxApp, done: impl Fn(&SplinxApp) -> bool) {
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !done(app) {
            assert!(std::time::Instant::now() < deadline, "timed out: {:#?}", app.agent.entries);
            session::poll(app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_message_reaches_the_agent_and_its_answer_streams_in() {
        let mut app = app();
        app.run("agent.send", json!({"text": "hello"})).unwrap();
        assert!(app.agent.busy.is_some());
        poll_until(&mut app, |a| a.agent.busy.is_none());
        let kinds: Vec<_> = app.agent.entries.iter().map(|e| e.to_json()["kind"].as_str().unwrap_or("").to_string()).collect();
        assert_eq!(kinds, ["user", "plan", "agent", "tool"], "{:#?}", app.agent.entries);
        assert!(matches!(&app.agent.entries[2], Entry::Agent { text } if text == "You said: hello"));
        let Entry::Tool(tool) = &app.agent.entries[3] else { panic!() };
        assert_eq!((tool.status.as_str(), tool.changes), ("completed", (1, 1)));
        let status = app.run("agent.status", json!({})).unwrap();
        assert_eq!(status["connected"], true);
        assert_eq!(status["agentInfo"]["name"], "Mock Agent");
        assert_eq!(status["models"].as_array().unwrap().len(), 2);
        // A second message goes to the same session.
        app.run("agent.send", json!({"text": "again"})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert!(
            matches!(app.agent.entries.iter().rev().find(|e| matches!(e, Entry::Agent { .. })), Some(Entry::Agent { text }) if text == "You said: again")
        );
    }

    fn answers(app: &SplinxApp) -> Vec<String> {
        app.agent.entries.iter().filter_map(|e| if let Entry::Agent { text } = e { Some(text.clone()) } else { None }).collect()
    }

    /// A message sent while the answer streams in waits for the turn to end (shown as pending),
    /// then goes out: each answer stays an entry of its own and its suggestions comment never shows.
    #[test]
    fn a_message_sent_while_the_agent_answers_waits_for_its_turn() {
        let mut app = app();
        app.run("agent.send", json!({"text": "first <!-- next: Add error bars | Export as PDF -->"})).unwrap();
        let r = app.run("agent.send", json!({"text": "second"})).unwrap();
        assert_eq!(r["queued"], 1, "{r}");
        assert_eq!(app.run("agent.status", json!({})).unwrap()["queued"], json!(["second"]));
        assert_eq!(app.agent.entries.iter().filter(|e| matches!(e, Entry::User { .. })).count(), 1, "pending, not in the chat yet");
        poll_until(&mut app, |a| a.agent.busy.is_none() && a.agent.queued.is_empty());
        let users: Vec<&str> =
            app.agent.entries.iter().filter_map(|e| if let Entry::User { text, .. } = e { Some(text.as_str()) } else { None }).collect();
        assert_eq!(users.last(), Some(&"second"));
        assert_eq!(answers(&app), ["You said: first <!-- next: Add error bars | Export as PDF -->", "You said: second"]);
        for text in answers(&app) {
            assert!(!suggest::split(&text).0.contains("<!--"), "{text}");
        }
        assert_eq!(suggest::split(&answers(&app)[0]).1, ["Add error bars", "Export as PDF"]);
        // The second answer came after the second message.
        let second_user = app.agent.entries.iter().rposition(|e| matches!(e, Entry::User { .. })).unwrap();
        let second_answer = app.agent.entries.iter().rposition(|e| matches!(e, Entry::Agent { .. })).unwrap();
        assert!(second_answer > second_user, "{:#?}", app.agent.entries);
    }

    /// Stopping a turn sends what waited for it; ✕ (or a new chat) drops it.
    #[test]
    fn a_pending_message_goes_out_after_a_stop() {
        let mut app = app();
        app.run("agent.send", json!({"text": "wait for it"})).unwrap();
        app.run("agent.send", json!({"text": "then this"})).unwrap();
        app.run("agent.send", json!({"text": "and this"})).unwrap();
        assert_eq!(app.agent.queued.len(), 2);
        // The session is up (the first message went out) before Stop.
        poll_until(&mut app, |a| a.agent.connection.as_ref().is_some_and(|c| c.ready));
        app.run("agent.stop", json!({})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none() && a.agent.queued.is_empty());
        assert_eq!(answers(&app), ["You said: then this", "You said: and this"]);
        assert!(app.agent.entries.iter().any(|e| matches!(e, Entry::Notice { text, .. } if text == "Stopped")));
        app.run("agent.send", json!({"text": "wait again"})).unwrap();
        app.run("agent.send", json!({"text": "never"})).unwrap();
        app.run("agent.new", json!({})).unwrap();
        assert!(app.agent.queued.is_empty());
    }

    /// Text after a turn ended starts a new answer, never runs on into the last one.
    #[test]
    fn a_new_turns_text_starts_its_own_answer() {
        let mut app = app();
        app.agent.push(Entry::Agent { text: "Blue now.\n<!-- next: Add a legend -->".into() });
        app.agent.answer_done = true;
        session::apply_for_test(&mut app, splinx_agent::Event::AgentText("Done.".into()));
        session::apply_for_test(&mut app, splinx_agent::Event::AgentText(" More.".into()));
        assert_eq!(answers(&app), ["Blue now.\n<!-- next: Add a legend -->", "Done. More."]);
    }

    #[cfg(unix)]
    #[test]
    fn bang_commands_run_in_a_terminal_and_go_with_the_next_message() {
        let mut app = app();
        app.ui.agent.working_dir = Some("/tmp".into());
        let ctx = egui::Context::default();
        app.run("agent.send", json!({"text": "!printf '\\033[32mgreen\\033[0m\\n'; pwd"})).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while app.agent.entries.iter().any(|e| matches!(e, Entry::Shell(b) if b.running)) {
            assert!(std::time::Instant::now() < deadline, "the command never ended");
            shell::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let Some(Entry::Shell(b)) = app.agent.entries.last() else { panic!("{:?}", app.agent.entries) };
        let out = b.term.plain();
        assert!(out.starts_with("green") && out.contains("tmp"), "{out:?}");
        assert_eq!(b.term.lines[0][0].1.fg, ansi::Color::Indexed(2), "colours kept");
        assert_eq!(b.exit, Some(Ok(Some(0))));
        assert_eq!(shell::attached(&app), 1);
        assert!(app.agent.connection.is_none(), "a ! command never reaches the agent");
        // The next message takes the output along (once).
        app.run("agent.send", json!({"text": "what did it print?"})).unwrap();
        assert_eq!(shell::attached(&app), 0);
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert!(app.run("agent.send", json!({"text": "!   "})).is_err(), "empty command");
    }

    #[test]
    fn permission_answers_and_stop_reach_the_agent() {
        let mut app = app();
        app.run("agent.send", json!({"text": "permission"})).unwrap();
        poll_until(&mut app, |a| a.agent.entries.iter().any(|e| matches!(e, Entry::Permission { .. })));
        let request = app.agent.entries.iter().find_map(|e| match e {
            Entry::Permission { request, .. } => Some(*request),
            _ => None,
        });
        app.run("agent.permission", json!({"request": request, "option": "always"})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        // Allow for session: the agent hears "once" (nothing persists in its settings) and the
        // panel answers the same tool by itself from now on.
        assert!(app.agent.entries.iter().any(|e| matches!(e, Entry::Agent { text } if text.starts_with("Permission: once."))));
        let cards = |a: &SplinxApp| a.agent.entries.iter().filter(|e| matches!(e, Entry::Permission { .. })).count();
        assert_eq!(cards(&app), 1);
        app.run("agent.send", json!({"text": "permission again"})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert_eq!(cards(&app), 1, "no second question for a tool allowed for the session");
        assert_eq!(app.agent.entries.iter().filter(|e| matches!(e, Entry::Agent { text } if text.starts_with("Permission: once."))).count(), 2);
        app.run("agent.send", json!({"text": "wait"})).unwrap();
        poll_until(&mut app, |a| a.agent.connection.as_ref().is_some_and(|c| c.ready));
        std::thread::sleep(std::time::Duration::from_millis(30));
        app.run("agent.stop", json!({})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert!(matches!(app.agent.entries.last(), Some(Entry::Notice { text, .. }) if text == "Stopped"));
        // A new chat ends the session.
        // Modes the agent offers can be chosen; others are refused.
        assert!(app.run("agent.mode", json!({"mode": "nope"})).is_err());
        app.run("agent.mode", json!({"mode": "plan"})).unwrap();
        poll_until(&mut app, |a| a.agent.connection.as_ref().is_some_and(|c| c.mode.as_deref() == Some("plan")));
        app.run("agent.new", json!({})).unwrap();
        assert!(app.agent.connection.is_none());
    }

    fn open_card(app: &SplinxApp) -> Option<&question::Card> {
        app.agent.entries.iter().rev().find_map(|e| match e {
            Entry::Question(c) if c.is_open() => Some(c.as_ref()),
            _ => None,
        })
    }

    #[test]
    fn questions_show_as_a_card_and_the_answer_reaches_the_agent() {
        let mut app = app();
        app.run("agent.send", json!({"text": "ask me a question"})).unwrap();
        poll_until(&mut app, |a| open_card(a).is_some());
        let card = open_card(&app).unwrap();
        assert_eq!(card.items.len(), 2);
        assert_eq!(card.items[0].question.header.as_deref(), Some("Style"));
        assert!(card.items[0].other_allowed && card.items[1].question.multi);
        assert!(app.agent.focus_card, "the card takes the keyboard");
        assert!(!app.agent.entries.iter().any(|e| matches!(e, Entry::Tool(t) if t.id == "ask-1")), "the card stands for the tool call asking");
        let status = app.run("agent.status", json!({})).unwrap();
        let q = status["entries"].as_array().unwrap().iter().find(|e| e["kind"] == "question").unwrap().clone();
        assert_eq!(q["state"], "open");
        assert_eq!(q["questions"][1]["options"][2]["label"], "Formula");
        assert!(app.run("agent.answer", json!({})).is_err(), "nothing chosen yet");
        let v = app.run("agent.answer", json!({"answers": {"Style": "Chalkboard", "Extras": ["Labels", "a right angle mark"]}})).unwrap();
        assert_eq!(v["answer"], "Style: Chalkboard · Extras: Labels, a right angle mark");
        poll_until(&mut app, |a| a.agent.busy.is_none());
        let said = app.agent.entries.iter().find_map(|e| match e {
            Entry::Agent { text } if text.starts_with("Answers:") => Some(text.clone()),
            _ => None,
        });
        assert!(
            said.as_deref().unwrap_or("").starts_with(r#"Answers: {"action":"accept","content":{"question_0":"Chalkboard","question_1":["Labels"],"question_1_custom":"a right angle mark"}}"#),
            "{said:?}"
        );
        assert!(open_card(&app).is_none());

        // Skip declines.
        app.run("agent.send", json!({"text": "question"})).unwrap();
        poll_until(&mut app, |a| open_card(a).is_some());
        app.run("agent.answer", json!({"skip": true})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert!(app.agent.entries.iter().any(|e| matches!(e, Entry::Agent { text } if text.starts_with(r#"Answers: {"action":"decline"}"#))));

        // Stop cancels the open card.
        app.run("agent.send", json!({"text": "question"})).unwrap();
        poll_until(&mut app, |a| open_card(a).is_some());
        let id = open_card(&app).unwrap().id;
        app.run("agent.stop", json!({})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        let state = app.agent.entries.iter().find_map(|e| match e {
            Entry::Question(c) if c.id == id => Some(c.state),
            _ => None,
        });
        assert_eq!(state, Some(question::State::Cancelled));
        assert!(app.agent.entries.iter().any(|e| matches!(e, Entry::Agent { text } if text.starts_with(r#"Answers: {"action":"cancel"}"#))));
        // Saved and opened again, answered cards stay collapsed.
        let back = history::load_entries(history::save_entries(&app.agent.entries));
        assert!(back.iter().filter_map(|e| if let Entry::Question(c) = e { Some(c) } else { None }).all(|c| !c.is_open()));
        assert!(history::replay(&app.agent.entries).contains("(asked the user: Which style should the animation have?"));
    }

    #[test]
    fn the_ask_user_tool_shows_a_card_and_reads_the_answers() {
        let mut app = app();
        assert!(app.run("agent.ask", json!({"questions": []})).is_err());
        assert!(app.run("agent.ask", json!({"questions": [{"options": ["a"]}]})).is_err(), "no question text");
        let five: Vec<_> = (0..5).map(|i| json!({"question": format!("Q{i}?"), "options": ["a", "b"]})).collect();
        assert!(app.run("agent.ask", json!({"questions": five})).is_err(), "at most 4");
        assert!(app.run("agent.ask", json!({"questions": [{"question": "Q?", "options": ["a", "a"]}]})).is_err(), "no repeats");
        let id = app
            .run(
                "agent.ask",
                json!({"questions": [
                    {"header": "Style", "question": "Which style?", "options": [{"label": "Clean (Recommended)", "description": "Flat"}, {"label": "Chalk"}]},
                    {"header": "Extras", "question": "Add what?", "options": ["Labels", "Proof"], "multiSelect": true},
                ]}),
            )
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        assert!(app.ui.agent.open, "the panel opens to show it");
        assert_eq!(app.run("agent.askStatus", json!({"id": id})).unwrap(), json!({"state": "open"}));
        app.run("agent.answer", json!({"id": id, "answers": {"Style": "Clean", "Extras": ["Proof", "a grid"]}})).unwrap();
        let st = app.run("agent.askStatus", json!({"id": id})).unwrap();
        assert_eq!(st["state"], "answered");
        assert_eq!(
            st["answers"][0],
            json!({"header": "Style", "question": "Which style?", "answer": "Clean (Recommended)", "selected": ["Clean (Recommended)"], "other": null})
        );
        assert_eq!(st["answers"][1]["answer"], "Proof, a grid");
        assert_eq!(st["summary"], "Style: Clean (Recommended) · Extras: Proof, a grid");
        // Skipped, stopped, gone and timed out.
        let one = json!({"questions": [{"question": "Q?", "options": ["a", "b"]}]});
        let id = app.run("agent.ask", one.clone()).unwrap()["id"].as_u64().unwrap();
        app.run("agent.answer", json!({"id": id, "skip": true})).unwrap();
        assert_eq!(app.run("agent.askStatus", json!({"id": id})).unwrap()["state"], "skipped");
        let id = app.run("agent.ask", one.clone()).unwrap()["id"].as_u64().unwrap();
        app.run("agent.stop", json!({})).unwrap();
        assert_eq!(app.run("agent.askStatus", json!({"id": id})).unwrap()["state"], "cancelled");
        let mut quick = one.clone();
        quick["timeout"] = json!(0.001);
        let id = app.run("agent.ask", quick).unwrap()["id"].as_u64().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(app.run("agent.askStatus", json!({"id": id})).unwrap()["state"], "expired");
        app.run("agent.new", json!({})).unwrap();
        assert_eq!(app.run("agent.askStatus", json!({"id": id})).unwrap()["state"], "cancelled");
        assert!(canvas::auto_allowed(Some("mcp__splinx__ask_user"), "Ask the user"), "asking needs no approval");
    }

    #[test]
    fn a_missing_login_shows_the_sign_in_card() {
        let mut app = app();
        let signin = |a: &SplinxApp| a.agent.entries.iter().filter(|e| matches!(e, Entry::SignIn { .. })).count();
        app.run("agent.send", json!({"text": "draw while signed-out"})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert_eq!(signin(&app), 1, "{:#?}", app.agent.entries);
        assert!(app.agent.auth_needed);
        assert!(!app.agent.entries.iter().any(|e| matches!(e, Entry::Notice { error: true, .. })), "a card, not an error line");
        let status = app.run("agent.status", json!({})).unwrap();
        assert!(status["entries"].as_array().unwrap().iter().any(|e| e["kind"] == "signIn" && e["agent"] == "claude"));
        assert_eq!(status["auth"]["state"], "signedOut");
        // Typing the terminal's commands in the chat doesn't send them: the card shows (once).
        app.run("agent.send", json!({"text": "claude"})).unwrap();
        assert!(app.agent.busy.is_none(), "nothing went to the agent");
        assert_eq!(signin(&app), 2);
        // The last resort: Terminal with the agent's own login (tests don't open it).
        let v = app.run("agent.signIn", json!({"terminal": true})).unwrap();
        assert!(v["script"].as_str().unwrap().contains("auth login"));
        // Retry starts again and resends the last real message.
        app.agent.auth.sign_in_after_probe = false;
        app.agent.auth.signing = None;
        app.run("agent.send", json!({"text": "hello again"})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        let v = app.run("agent.retry", json!({})).unwrap();
        assert_eq!(v["resent"], true);
        poll_until(&mut app, |a| a.agent.busy.is_none());
        assert!(!app.agent.auth_needed);
        assert!(app.agent.entries.iter().all(|e| !matches!(e, Entry::SignIn { resolved: false, .. })), "retried cards lose their buttons");
        assert_eq!(app.agent.entries.iter().filter(|e| matches!(e, Entry::Agent { text } if text == "You said: hello again")).count(), 2);
        // Once signed in, `claude` is an ordinary message; /login never is.
        assert!(!signin::is_login_command("claude", app.agent.auth_needed));
        app.run("agent.use", json!({"agent": "custom", "command": "x"})).unwrap();
        assert!(app.run("agent.signIn", json!({"terminal": true})).is_err());
    }

    /// Polls the session, the sign-in and the panel's terminals until `done` holds.
    fn poll_all(app: &mut SplinxApp, done: impl Fn(&SplinxApp) -> bool) {
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !done(app) {
            assert!(std::time::Instant::now() < deadline, "timed out: {:#?}\n{}", app.agent.entries, signin::status_json(app));
            session::poll(app, &ctx);
            shell::poll(app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn signing_in_through_the_agent_sends_the_message_again() {
        let mut app = app();
        let login = splinx_agent::mock::MockAuth::new(false);
        app.agent.mock_auth = Some(login.clone());
        // The panel opens: the agent is asked who is signed in before anything is sent.
        app.run("agent.panel", json!({"on": true})).unwrap();
        poll_all(&mut app, |a| a.agent.auth.probed && a.agent.auth.run.is_none());
        let st = app.run("agent.authStatus", json!({})).unwrap();
        assert_eq!(st["state"], "signedOut", "{st}");
        assert_eq!(st["methods"][0], json!({"id": "mock-login", "name": "Mock account", "type": "agent"}));
        assert_eq!(st["logout"], true);
        // A message hits the missing login…
        app.run("agent.send", json!({"text": "hello"})).unwrap();
        poll_all(&mut app, |a| a.agent.busy.is_none());
        assert!(app.agent.auth_needed);
        // …Sign in runs the agent's own sign-in (ACP authenticate), then the message goes again.
        let v = app.run("agent.signIn", json!({})).unwrap();
        assert_eq!(v, json!({"method": "mock-login", "kind": "agent"}));
        assert!(app.agent.auth.signing.is_some(), "the card says it waits for the browser");
        poll_all(&mut app, |a| a.agent.entries.iter().any(|e| matches!(e, Entry::Agent { text } if text == "You said: hello")));
        poll_all(&mut app, |a| a.agent.busy.is_none() && a.agent.auth.run.is_none());
        assert_eq!(login.authenticated.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(!app.agent.auth_needed && app.agent.auth.signing.is_none());
        assert!(app.agent.entries.iter().any(|e| matches!(e, Entry::Notice { text, .. } if text == "Signed in to Claude Code")));
        let st = app.run("agent.authStatus", json!({})).unwrap();
        assert_eq!((st["state"].as_str(), st["email"].as_str()), (Some("signedIn"), Some("user@example.org")), "{st}");
        // Sign out runs the agent's logout.
        app.run("agent.signOut", json!({})).unwrap();
        poll_all(&mut app, |a| a.agent.auth.run.is_none() && a.agent.auth.status.as_ref().is_some_and(|s| s.signed_out()));
        assert_eq!(login.logged_out.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(app.run("agent.authStatus", json!({})).unwrap()["state"], "signedOut");
        // Another sign-in mode is asked about again.
        app.run("agent.account", json!({"mode": "apiKey"})).unwrap();
        poll_all(&mut app, |a| a.agent.auth.key.as_deref().is_some_and(|k| k.contains("apiKey")) && a.agent.auth.run.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_terminal_sign_in_runs_in_the_panel_and_takes_the_pasted_code() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = splinx_testkit::temp_dir("fake-login");
        let cli = dir.join("fake-cli");
        std::fs::write(
            &cli,
            "#!/bin/sh\n[ \"$1\" = login ] || exit 9\necho 'Visit https://example.org/oauth/authorize?code=1 to sign in.'\nprintf 'Paste code here if prompted > '\nread code\nif [ \"$code\" = abc123 ]; then echo 'Login successful'; exit 0; fi\necho 'Bad code'; exit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut app = app();
        let login = splinx_agent::mock::MockAuth::new(false);
        *login.terminal_args.lock().unwrap() = Some(vec!["login".into()]);
        app.agent.mock_auth = Some(login.clone());
        app.run("agent.use", json!({"agent": "custom", "command": cli.to_string_lossy()})).unwrap();
        poll_all(&mut app, |a| a.agent.auth.probed && a.agent.auth.run.is_none());
        app.run("agent.send", json!({"text": "draw a star"})).unwrap();
        poll_all(&mut app, |a| a.agent.busy.is_none());
        let v = app.run("agent.signIn", json!({"method": "mock-terminal"})).unwrap();
        assert_eq!(v["kind"], "terminal");
        let block = |a: &SplinxApp| {
            a.agent.entries.iter().rev().find_map(|e| match e {
                Entry::Shell(b) if b.login => Some(b.as_ref().clone()),
                _ => None,
            })
        };
        poll_all(&mut app, |a| block(a).is_some_and(|b| b.term.plain().contains("Paste code")));
        let b = block(&app).unwrap();
        assert_eq!(b.urls, ["https://example.org/oauth/authorize?code=1"]);
        assert!(!b.attach, "a sign-in never goes to the agent as context");
        assert_eq!(app.pending_url.as_deref(), Some("https://example.org/oauth/authorize?code=1"), "its sign-in page opened in the browser");
        let status = app.run("agent.status", json!({})).unwrap();
        assert!(status["auth"]["terminal"].is_u64());
        // The code typed into the panel's input goes to the sign-in, and nowhere else.
        login.signed_in.store(true, std::sync::atomic::Ordering::SeqCst);
        let history = app.ui.agent.history.len();
        assert_eq!(app.run("agent.send", json!({"text": " abc123 "})).unwrap(), json!({"forwarded": true}));
        assert_eq!(app.ui.agent.history.len(), history, "not kept for ↑");
        poll_all(&mut app, |a| a.agent.entries.iter().any(|e| matches!(e, Entry::Agent { text } if text == "You said: draw a star")));
        let b = block(&app).unwrap();
        assert_eq!(b.exit, Some(Ok(Some(0))));
        assert!(b.term.plain().is_empty(), "what the sign-in printed is gone");
        assert!(!serde_json::to_string(&history::save_entries(&app.agent.entries)).unwrap().contains("abc123"), "nor in the saved chat");
        assert!(app.agent.entries.iter().all(|e| !matches!(e, Entry::User { text, .. } if text.contains("abc123"))));
        // A wrong code: the sign-in says it didn't finish.
        poll_all(&mut app, |a| a.agent.busy.is_none() && a.agent.auth.run.is_none());
        app.run("agent.signIn", json!({"method": "mock-terminal"})).unwrap();
        poll_all(&mut app, |a| block(a).is_some_and(|b| b.running && b.term.plain().contains("Paste code")));
        app.run("agent.send", json!({"text": "nope"})).unwrap();
        poll_all(&mut app, |a| a.agent.auth.login_shell.is_none());
        assert!(
            matches!(app.agent.entries.last(), Some(Entry::Notice { text, error: true }) if text.contains("didn't finish")),
            "{:?}",
            app.agent.entries.last()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tool_activity_folds_when_the_turn_ends() {
        let mut app = app();
        app.run("agent.send", json!({"text": "hello"})).unwrap();
        poll_until(&mut app, |a| a.agent.busy.is_none());
        // user, plan, agent, tool: the edit after the answer folds once the turn is over.
        let status = app.run("agent.status", json!({})).unwrap();
        let groups = status["activity"]["groups"].as_array().unwrap().clone();
        assert_eq!(groups.len(), 1, "{status}");
        assert_eq!(groups[0]["start"], 3);
        assert_eq!((groups[0]["live"].as_bool(), groups[0]["open"].as_bool()), (Some(false), Some(false)));
        assert_eq!(groups[0]["summary"].as_str().unwrap().split(" · ").take(2).collect::<Vec<_>>(), ["1 tool call", "1 edit"]);
        // While the agent still works, the group it works on stays open; text after it folds it.
        app.agent.busy = Some(crate::now_ms());
        let g = activity::groups(&app.agent.entries, true);
        assert!(g[0].live && g[0].open(&app.agent.activity));
        app.agent.push(Entry::Agent { text: "And more.".into() });
        let g = activity::groups(&app.agent.entries, true);
        assert!(!g[0].live && !g[0].open(&app.agent.activity), "the agent wrote again");
        app.agent.busy = None;
        // Expand All and one group's toggle are kept with the chat.
        app.run("agent.expandAll", json!({})).unwrap();
        assert!(app.agent.activity.expand_all);
        app.run("agent.group", json!({"index": 3, "open": false})).unwrap();
        assert_eq!(app.agent.activity.toggled, [3].into());
        assert!(app.run("agent.group", json!({"index": 3, "open": 2})).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn earlier_commands_shrink_once_a_message_goes_out() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.ui.agent.working_dir = Some("/tmp".into());
        app.run("agent.send", json!({"text": "!echo hi"})).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while app.agent.entries.iter().any(|e| matches!(e, Entry::Shell(b) if b.running)) {
            assert!(std::time::Instant::now() < deadline);
            shell::poll(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(app.agent.entries.last(), Some(Entry::Shell(b)) if b.open));
        app.run("agent.send", json!({"text": "what did it say?"})).unwrap();
        assert!(matches!(&app.agent.entries[0], Entry::Shell(b) if !b.open), "the user's command stays, as its header row");
        assert!(activity::groups(&app.agent.entries, false).is_empty(), "a user's command is never folded away");
        poll_until(&mut app, |a| a.agent.busy.is_none());
    }

    #[test]
    fn the_panel_command_toggles_and_sets() {
        let mut app = app();
        assert!(!app.ui.agent.open);
        assert_eq!(app.run("agent.panel", json!({})).unwrap(), json!(true));
        assert!(app.ui.agent.open);
        assert_eq!(app.run("agent.panel", json!({"on": true})).unwrap(), json!(true));
        assert_eq!(app.run("agent.panel", json!({})).unwrap(), json!(false));
        assert!(app.run("agent.panel", json!({"on": 3})).is_err());
        assert_eq!(app.run("agent.float", json!({})).unwrap(), json!(true));
        assert!(app.ui.agent.open && app.ui.agent.floating);
    }

    #[test]
    fn sending_adds_the_message_and_remembers_it() {
        let mut app = app();
        assert!(app.run("agent.send", json!({})).is_err(), "empty input");
        app.run("agent.setInput", json!({"text": "  draw a star  "})).unwrap();
        app.run("agent.send", json!({})).unwrap();
        assert!(app.agent.input.is_empty());
        assert!(matches!(app.agent.entries.first(), Some(Entry::User { text, .. }) if text == "draw a star"));
        assert_eq!(app.ui.agent.history, vec!["draw a star".to_string()]);
        app.run("agent.send", json!({"text": "draw a star"})).unwrap();
        assert_eq!(app.ui.agent.history.len(), 1, "a repeat is kept once");
        let status = app.run("agent.status", json!({})).unwrap();
        assert_eq!(status["entries"][0]["kind"], "user");
        app.run("agent.new", json!({})).unwrap();
        assert!(app.agent.entries.is_empty());
    }

    #[test]
    fn the_agent_and_model_choices_are_kept() {
        let mut app = app();
        assert_eq!(app.ui.agent.command(), AgentKind::Claude.default_command());
        app.run("agent.use", json!({"agent": "codex"})).unwrap();
        assert_eq!(app.ui.agent.agent, AgentKind::Codex);
        assert!(app.run("agent.use", json!({"agent": "custom"})).is_err(), "no command yet");
        let v = app.run("agent.use", json!({"agent": "Custom", "command": " my-agent --acp "})).unwrap();
        assert_eq!(v["command"], "my-agent --acp");
        assert!(app.run("agent.use", json!({"agent": "other"})).is_err());
        app.run("agent.model", json!({"model": "smart"})).unwrap();
        assert_eq!(app.ui.agent.models.get("custom").map(String::as_str), Some("smart"));
        assert_eq!(serde_json::to_value(AgentKind::Codex).unwrap(), json!("codex"));
    }

    #[test]
    fn the_demo_fills_every_kind_of_entry() {
        let mut app = app();
        app.run("agent.demo", json!({})).unwrap();
        let kinds: Vec<String> = app.run("agent.status", json!({})).unwrap()["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap().to_string())
            .collect();
        for k in ["user", "agent", "thought", "tool", "plan", "permission"] {
            assert!(kinds.iter().any(|x| x == k), "{k} in {kinds:?}");
        }
    }

    #[test]
    fn the_account_setting_decides_which_variables_the_agent_loses() {
        let mut app = app();
        assert_eq!(app.ui.agent.account(), Account::Subscription, "the login is the default");
        assert_eq!(app.ui.agent.removed_vars(), ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"]);
        let v = app.run("agent.account", json!({"mode": "apiKey"})).unwrap();
        assert_eq!(v["mode"], "apiKey");
        assert!(app.ui.agent.removed_vars().is_empty(), "an API key passes through");
        app.run("agent.account", json!({})).unwrap();
        assert_eq!(app.ui.agent.account(), Account::Subscription, "toggles");
        app.run("agent.use", json!({"agent": "codex"})).unwrap();
        assert_eq!(app.ui.agent.removed_vars(), ["OPENAI_API_KEY", "CODEX_API_KEY"]);
        assert!(app.run("agent.account", json!({"mode": "nope"})).is_err());
        app.run("agent.use", json!({"agent": "custom", "command": "x"})).unwrap();
        assert!(app.run("agent.account", json!({})).is_err());
        assert!(app.ui.agent.removed_vars().is_empty());
        let saved = serde_json::to_value(&app.ui.agent).unwrap();
        assert_eq!(saved["accounts"]["claude"], "subscription");
    }

    #[test]
    fn history_is_capped() {
        let mut prefs = AgentPrefs::default();
        for i in 0..(MAX_HISTORY + 20) {
            prefs.remember(&format!("m{i}"));
        }
        assert_eq!(prefs.history.len(), MAX_HISTORY);
        assert_eq!(prefs.history.first().map(String::as_str), Some("m20"));
    }

    #[test]
    fn the_home_folder_shows_as_a_tilde() {
        let Some(home) = home_dir() else { return };
        assert_eq!(short_dir(&home), "~");
        assert_eq!(short_dir(&format!("{home}/work")), "~/work");
        assert_eq!(short_dir("/elsewhere"), "/elsewhere");
    }

    #[test]
    fn the_prefs_survive_a_round_trip_and_old_files() {
        let prefs = AgentPrefs {
            open: true,
            floating: true,
            history: vec!["a".into()],
            working_dir: Some("/tmp".into()),
            agent: AgentKind::Codex,
            custom_command: "my-agent --acp".into(),
            models: [("codex".to_string(), "fast".to_string())].into(),
            canvas_off: true,
            accounts: [("claude".to_string(), Account::ApiKey)].into(),
            node_path: "/opt/node/bin/npx".into(),
            voice: VoicePrefs { speak: true, dictation: "wispr-app".into(), ..Default::default() },
        };
        let back: AgentPrefs = serde_json::from_value(serde_json::to_value(&prefs).unwrap()).unwrap();
        assert_eq!(back, prefs);
        let old: AgentPrefs = serde_json::from_value(json!({})).unwrap();
        assert_eq!(old, AgentPrefs::default());
    }

    #[test]
    fn edit_takes_the_chat_back_to_a_message_and_branch_keeps_it_in_a_new_chat() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.agent.push(Entry::User { text: "draw a star".into(), chips: vec!["selection".into(), "file:/tmp/a.png".into()] });
        app.agent.push(Entry::Agent { text: "Drawn.".into() });
        app.agent.push(Entry::User { text: "make it blue".into(), chips: vec![] });
        app.agent.push(Entry::Agent { text: "Blue now.".into() });
        // Branch from the first answer: a new chat holding the first exchange
        app.run("agent.branch", json!({"index": 1})).unwrap();
        assert_eq!(app.agent.entries.len(), 2);
        assert!(app.agent.history.replay_pending, "its next message continues from there");
        // Edit an answer: back to the message it answers, which goes back in the input with its attachments
        app.run("agent.rewind", json!({"index": 1})).unwrap();
        assert!(app.agent.entries.is_empty());
        assert_eq!(app.agent.input, "draw a star");
        assert_eq!(app.agent.files, vec!["/tmp/a.png".to_string()]);
        assert_eq!(app.agent.chips, vec![canvas::Chip::Selection]);
        assert!(app.run("agent.rewind", json!({"index": 9})).is_err());
    }
}
