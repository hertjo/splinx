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
pub mod panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod transcript;

#[cfg(not(target_arch = "wasm32"))]
pub use transcript::{Entry, Runtime};

/// Input lines kept for ↑ (the oldest go first).
pub const MAX_HISTORY: usize = 100;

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
    /// The folder the agent and `!` commands work in; none: the active document's folder, else
    /// the home folder.
    pub working_dir: Option<String>,
}

impl AgentPrefs {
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

/// The folder the agent works in: the one chosen in the panel's header, else the active
/// document's folder, else the home folder.
pub fn working_dir(app: &SplinxApp) -> String {
    if let Some(dir) = app.ui.agent.working_dir.as_deref().filter(|d| !d.is_empty()) {
        return dir.to_string();
    }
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
            app.agent.new_chat();
            app.ui.agent.open = true;
            app.agent.focus_input = true;
            Ok(Value::Null)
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
        _ => return None,
    })
}

/// Send what the input holds (or `text`) to the agent.
#[cfg(not(target_arch = "wasm32"))]
pub fn send(app: &mut SplinxApp, text: String) -> Result<Value, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Nothing to send".into());
    }
    app.ui.agent.remember(&text);
    app.agent.history_pos = None;
    app.agent.push(Entry::User { text });
    app.agent.push(Entry::Notice { text: "No agent is connected yet.".into(), error: false });
    Ok(json!({"entries": app.agent.entries.len()}))
}

#[cfg(not(target_arch = "wasm32"))]
fn status_json(app: &SplinxApp) -> Value {
    json!({
        "open": app.ui.agent.open,
        "floating": app.ui.agent.floating,
        "workingDir": working_dir(app),
        "input": app.agent.input,
        "entries": app.agent.entries.iter().map(Entry::to_json).collect::<Vec<_>>(),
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
        SplinxApp::new(Session::new(), Default::default())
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
        assert!(matches!(app.agent.entries.first(), Some(Entry::User { text }) if text == "draw a star"));
        assert_eq!(app.ui.agent.history, vec!["draw a star".to_string()]);
        app.run("agent.send", json!({"text": "draw a star"})).unwrap();
        assert_eq!(app.ui.agent.history.len(), 1, "a repeat is kept once");
        let status = app.run("agent.status", json!({})).unwrap();
        assert_eq!(status["entries"][0]["kind"], "user");
        app.run("agent.new", json!({})).unwrap();
        assert!(app.agent.entries.is_empty());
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
        let prefs = AgentPrefs { open: true, floating: true, history: vec!["a".into()], working_dir: Some("/tmp".into()) };
        let back: AgentPrefs = serde_json::from_value(serde_json::to_value(&prefs).unwrap()).unwrap();
        assert_eq!(back, prefs);
        let old: AgentPrefs = serde_json::from_value(json!({})).unwrap();
        assert_eq!(old, AgentPrefs::default());
    }
}
