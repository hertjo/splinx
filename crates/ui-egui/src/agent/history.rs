//! Past chats, kept on disk next to the preferences (`Agent Chats/`): one JSON file per chat
//! and an index the History menu lists. Chats are written on background threads after a turn
//! ends, a command finishes or a new chat starts, so the UI never waits on the disk. Opening one
//! shows it again; the next message starts a new agent session with the earlier conversation
//! attached as context.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::transcript::{Choice, Entry, Tool};
use crate::SplinxApp;

/// Chats kept; the oldest go first.
pub const MAX_CHATS: usize = 200;
/// Characters of an earlier conversation sent to a new session as context.
const MAX_REPLAY: usize = 30_000;
const INDEX: &str = "index.json";

/// A chat in the History menu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatInfo {
    pub id: String,
    pub title: String,
    /// The agent id it talked to (`claude`, `codex`, `custom`).
    pub agent: String,
    /// Unix seconds.
    pub created: u64,
    pub updated: u64,
    pub messages: usize,
}

/// One entry as saved: the text of it (tool output, shell output) without live state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Saved {
    User {
        text: String,
        #[serde(default)]
        chips: Vec<String>,
    },
    Agent {
        text: String,
    },
    Thought {
        text: String,
    },
    Tool {
        title: String,
        tool: String,
        status: String,
        #[serde(default)]
        input: Option<String>,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        diffs: Vec<(String, Option<String>, String)>,
        /// When it started and ended (Unix ms).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        started: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ended: Option<f64>,
    },
    Plan {
        steps: Vec<(String, String)>,
    },
    Permission {
        title: String,
        #[serde(default)]
        answer: Option<String>,
    },
    Question {
        /// `(header, question)` per question.
        questions: Vec<(Option<String>, String)>,
        #[serde(default)]
        answer: Option<String>,
    },
    Shell {
        command: String,
        cwd: String,
        output: String,
        #[serde(default)]
        exit: Option<u32>,
    },
    Notice {
        text: String,
        error: bool,
    },
    Palette {
        name: String,
        #[serde(default)]
        mode: String,
        #[serde(default)]
        card: Option<String>,
        markdown: String,
        /// The brand's own colours: (name, may be empty; hex).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        brand: Vec<(String, String)>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    #[serde(flatten)]
    pub info: ChatInfo,
    pub entries: Vec<Saved>,
    /// Which tool activity groups are open.
    #[serde(default)]
    pub activity: super::activity::ActivityState,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The entries as saved (a permission still open, a running command: as they stand).
pub fn save_entries(entries: &[Entry]) -> Vec<Saved> {
    entries
        .iter()
        .map(|e| match e {
            Entry::User { text, chips } => Saved::User { text: text.clone(), chips: chips.clone() },
            Entry::Agent { text } => Saved::Agent { text: text.clone() },
            Entry::Thought { text, .. } => Saved::Thought { text: text.clone() },
            Entry::Tool(t) => Saved::Tool {
                title: t.title.clone(),
                tool: t.kind.clone(),
                status: t.status.clone(),
                input: t.input.clone(),
                output: t.output.clone(),
                diffs: t.diffs.clone(),
                started: t.started,
                ended: t.ended,
            },
            Entry::Plan(steps) => Saved::Plan { steps: steps.clone() },
            Entry::Permission { title, resource, answer, .. } => {
                Saved::Permission { title: if resource.is_empty() { title.clone() } else { format!("{title}\n{resource}") }, answer: answer.clone() }
            }
            Entry::Question(c) => Saved::Question {
                questions: c.items.iter().map(|i| (i.question.header.clone(), i.question.text.clone())).collect(),
                answer: c.summary.clone(),
            },
            // A sign-in's output stays out of the history (it may show a pasted code).
            Entry::Shell(b) if b.login => Saved::Notice { text: format!("Sign-in in the panel's terminal: {}", b.command), error: false },
            Entry::Shell(b) => Saved::Shell {
                command: b.command.clone(),
                cwd: b.cwd.clone(),
                output: b.term.plain(),
                exit: match &b.exit {
                    Some(Ok(code)) => *code,
                    _ => None,
                },
            },
            Entry::Notice { text, error } => Saved::Notice { text: text.clone(), error: *error },
            Entry::Changes { docs, undone, .. } => {
                Saved::Notice { text: format!("{} {}", if *undone { "Undid the changes to" } else { "Changed" }, docs.join(", ")), error: false }
            }
            Entry::Palette(p) => Saved::Palette {
                name: p.name.clone(),
                mode: p.mode.clone(),
                card: p.card.clone(),
                markdown: p.markdown.clone(),
                brand: p.brand.clone(),
            },
            Entry::SignIn { agent, .. } => Saved::Notice { text: format!("{} wasn't signed in", agent.label()), error: true },
        })
        .collect()
}

/// Saved entries back as chat entries (nothing in them is live any more).
pub fn load_entries(saved: Vec<Saved>) -> Vec<Entry> {
    saved
        .into_iter()
        .map(|s| match s {
            Saved::User { text, chips } => Entry::User { text, chips },
            Saved::Agent { text } => Entry::Agent { text },
            Saved::Thought { text } => Entry::Thought { text, open: false },
            Saved::Tool { title, tool, status, input, output, diffs, started, ended } => {
                let status = if status == "completed" || status == "failed" { status } else { "failed".into() };
                let mut t = Tool { id: String::new(), title, kind: tool, status, input, output, open: false, started, ended, ..Default::default() };
                t.set_diffs(diffs);
                Entry::Tool(t)
            }
            Saved::Plan { steps } => Entry::Plan(steps),
            Saved::Permission { title, answer } => Entry::Permission {
                request: u64::MAX,
                title,
                kind: String::new(),
                tool: String::new(),
                key: String::new(),
                resource: String::new(),
                detail: None,
                choices: Vec::<Choice>::new(),
                options: vec![],
                answer: Some(answer.unwrap_or_else(|| "Not answered".into())),
            },
            Saved::Question { questions, answer } => {
                let qs = questions
                    .into_iter()
                    .map(|(header, text)| splinx_agent::Question {
                        key: String::new(),
                        header,
                        text,
                        options: vec![],
                        multi: false,
                        other_key: None,
                        text_kind: "string".into(),
                    })
                    .collect();
                let mut card = super::question::Card::new(u64::MAX, super::question::Source::Saved, String::new(), qs);
                let answered = answer.as_deref().is_some_and(|a| !matches!(a, "Skipped" | "Cancelled" | "Not needed any more"));
                card.finish(if answered { super::question::State::Answered } else { super::question::State::Expired });
                if let Some(a) = answer {
                    card.summary = Some(a);
                }
                Entry::Question(Box::new(card))
            }
            Saved::Shell { command, cwd, output, exit } => {
                let mut term = super::ansi::Term::default();
                term.feed(output.as_bytes());
                Entry::Shell(Box::new(super::shell::ShellBlock {
                    id: u64::MAX,
                    command,
                    cwd,
                    term,
                    running: false,
                    exit: Some(Ok(exit)),
                    open: false,
                    attach: false,
                    login: false,
                    urls: vec![],
                }))
            }
            Saved::Notice { text, error } => Entry::Notice { text, error },
            Saved::Palette { name, mode, card, markdown, brand } => {
                Entry::Palette(Box::new(super::palette::PaletteCard { tool: String::new(), name, mode, card, markdown, brand, open: false }))
            }
        })
        .collect()
}

/// The conversation as plain text for a new session (the end kept when long).
pub fn replay(entries: &[Entry]) -> String {
    let mut out = String::new();
    for e in entries {
        let line = match e {
            Entry::User { text, .. } => format!("User: {text}\n"),
            Entry::Agent { text } => format!("Assistant: {text}\n"),
            Entry::Tool(t) => format!("(tool: {} — {})\n", t.title, t.status),
            Entry::Palette(p) => format!("(proposed palette: {})\n{}\n", p.name, p.markdown),
            Entry::Shell(b) if b.login => continue,
            Entry::Shell(b) => format!("(shell: $ {})\n{}\n", b.command, b.term.plain()),
            Entry::Question(c) => {
                let asked: Vec<&str> = c.items.iter().map(|i| i.question.text.as_str()).collect();
                format!("(asked the user: {} — {})\n", asked.join(" / "), c.summary.as_deref().unwrap_or("no answer"))
            }
            _ => continue,
        };
        out.push_str(&line);
    }
    let n = out.chars().count();
    if n > MAX_REPLAY { format!("…{}", out.chars().skip(n - MAX_REPLAY).collect::<String>()) } else { out }
}

/// A title from the first message (or the first command).
pub fn title_of(entries: &[Entry]) -> String {
    let first = entries.iter().find_map(|e| match e {
        Entry::User { text, .. } => Some(text.clone()),
        Entry::Shell(b) => Some(format!("!{}", b.command)),
        _ => None,
    });
    let t = first.unwrap_or_else(|| "Chat".into());
    let line = t.lines().next().unwrap_or("").trim();
    let n = line.chars().count();
    if n > 80 { format!("{}…", line.chars().take(79).collect::<String>()) } else { line.to_string() }
}

/// A new chat id: the time, unique enough per machine.
pub fn new_id() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{nanos:x}")
}

/// Is `id` safe as a file name (no separators, no dots leading anywhere)?
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Read the index (a missing or damaged one is an empty list).
pub fn read_index(dir: &Path) -> Vec<ChatInfo> {
    std::fs::read(dir.join(INDEX)).ok().and_then(|b| serde_json::from_slice::<Vec<ChatInfo>>(&b).ok()).unwrap_or_default()
}

/// Read one chat.
pub fn read_chat(dir: &Path, id: &str) -> Result<Chat, String> {
    if !valid_id(id) {
        return Err(format!("{id} is not a chat id"));
    }
    let bytes = std::fs::read(dir.join(format!("{id}.json"))).map_err(|e| format!("Couldn't read the chat: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("The chat file is damaged: {e}"))
}

/// Write `chat` and the index (on the caller's thread: the panel calls this on a worker).
pub fn write(dir: &Path, chat: &Chat, index: &[ChatInfo]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(chat).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(format!("{}.json", chat.info.id)), &bytes).map_err(|e| e.to_string())?;
    let idx = serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(INDEX), &idx).map_err(|e| e.to_string())
}

/// The panel's history state: where chats live, the index in memory, the chat on screen.
#[derive(Default)]
pub struct History {
    pub dir: Option<PathBuf>,
    pub index: Vec<ChatInfo>,
    /// The chat on screen (none: not saved yet).
    pub current: Option<String>,
    pub created: u64,
    /// The chat on screen was opened from the history: its first new message takes the earlier
    /// conversation along.
    pub replay_pending: bool,
    /// The index was read.
    loaded: bool,
}

/// Where chats live (the desktop host sets it next to the preferences; none: not kept).
pub fn set_dir(app: &mut SplinxApp, dir: Option<PathBuf>) {
    app.agent.history.dir = dir;
    app.agent.history.loaded = false;
}

fn ensure_index(app: &mut SplinxApp) {
    if app.agent.history.loaded {
        return;
    }
    app.agent.history.loaded = true;
    if let Some(dir) = &app.agent.history.dir {
        app.agent.history.index = read_index(dir);
    }
}

/// Save the chat on screen (in the background). Nothing to save: nothing happens.
pub fn save(app: &mut SplinxApp) {
    let Some(dir) = app.agent.history.dir.clone() else { return };
    if !app.agent.entries.iter().any(|e| matches!(e, Entry::User { .. } | Entry::Shell(_))) {
        return;
    }
    ensure_index(app);
    let h = &mut app.agent.history;
    let id = h.current.get_or_insert_with(new_id).clone();
    if h.created == 0 {
        h.created = now();
    }
    let info = ChatInfo {
        id: id.clone(),
        title: title_of(&app.agent.entries),
        agent: app.ui.agent.agent.id().to_string(),
        created: h.created,
        updated: now(),
        messages: app.agent.entries.iter().filter(|e| matches!(e, Entry::User { .. })).count(),
    };
    h.index.retain(|c| c.id != id);
    h.index.insert(0, info.clone());
    let dropped: Vec<String> = h.index.drain(h.index.len().min(MAX_CHATS)..).map(|c| c.id).collect();
    let chat = Chat { info, entries: save_entries(&app.agent.entries), activity: app.agent.activity.clone() };
    let index = h.index.clone();
    // A thread that can't start leaves the chat unsaved this time; the next save tries again.
    let _ = std::thread::Builder::new().name("agent-history".into()).spawn(move || {
        if let Err(e) = write(&dir, &chat, &index) {
            log::warn!("agent history: {e}");
        }
        for id in dropped {
            if valid_id(&id) {
                // Gone already: fine.
                let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
            }
        }
    });
}

/// Forget the chat on screen as the current one (a new chat follows).
pub fn detach(app: &mut SplinxApp) {
    let h = &mut app.agent.history;
    h.current = None;
    h.created = 0;
    h.replay_pending = false;
}

/// `agent.history*` commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    ensure_index(app);
    Some(match id {
        "agent.history" => {
            Ok(json!({"chats": app.agent.history.index, "current": app.agent.history.current, "kept": app.agent.history.dir.is_some()}))
        }
        "agent.history.open" => {
            let Some(cid) = p.get("id").and_then(Value::as_str) else { return Some(Err("id must be a chat id".into())) };
            let Some(dir) = app.agent.history.dir.clone() else { return Some(Err("Chats aren't kept in this run".into())) };
            match read_chat(&dir, cid) {
                Ok(chat) => {
                    save(app);
                    super::session::disconnect(app);
                    app.agent.new_chat();
                    app.agent.entries = load_entries(chat.entries);
                    app.agent.activity = chat.activity;
                    app.agent.scroll_to_end = true;
                    let h = &mut app.agent.history;
                    h.current = Some(chat.info.id.clone());
                    h.created = chat.info.created;
                    h.replay_pending = true;
                    if let Some(kind) = super::AgentKind::from_id(&chat.info.agent) {
                        app.ui.agent.agent = kind;
                    }
                    app.ui.agent.open = true;
                    Ok(json!({"entries": app.agent.entries.len()}))
                }
                Err(e) => Err(e),
            }
        }
        "agent.history.delete" => {
            let Some(cid) = p.get("id").and_then(Value::as_str).filter(|c| valid_id(c)).map(str::to_string) else {
                return Some(Err("id must be a chat id".into()));
            };
            app.agent.history.index.retain(|c| c.id != cid);
            if app.agent.history.current.as_deref() == Some(cid.as_str()) {
                detach(app);
            }
            if let Some(dir) = app.agent.history.dir.clone() {
                let index = app.agent.history.index.clone();
                let _ = std::thread::Builder::new().name("agent-history".into()).spawn(move || {
                    let _ = std::fs::remove_file(dir.join(format!("{cid}.json")));
                    if let Ok(b) = serde_json::to_vec_pretty(&index) {
                        let _ = write_atomic(&dir.join(INDEX), &b);
                    }
                });
            }
            Ok(json!({"chats": app.agent.history.index.len()}))
        }
        "agent.history.clear" => {
            let ids: Vec<String> = app.agent.history.index.drain(..).map(|c| c.id).collect();
            detach(app);
            if let Some(dir) = app.agent.history.dir.clone() {
                let _ = std::thread::Builder::new().name("agent-history".into()).spawn(move || {
                    for id in ids.iter().filter(|i| valid_id(i)) {
                        let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
                    }
                    let _ = write_atomic(&dir.join(INDEX), b"[]");
                });
            }
            Ok(Value::Null)
        }
        _ => return None,
    })
}

/// "3 min ago", "yesterday"…
pub fn ago(secs: u64) -> String {
    let d = now().saturating_sub(secs);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86_399 => format!("{} h ago", d / 3600),
        86_400..=172_799 => "yesterday".into(),
        _ => format!("{} days ago", d / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_survive_a_round_trip() {
        let mut t = Tool { id: "x".into(), title: "Edit a".into(), kind: "edit".into(), status: "in_progress".into(), ..Default::default() };
        t.set_diffs(vec![("a".into(), Some("1\n".into()), "2\n".into())]);
        let entries = vec![
            Entry::User { text: "hi".into(), chips: vec!["document".into()] },
            Entry::Agent { text: "**yes**".into() },
            Entry::Tool(t),
            Entry::Plan(vec![("step".into(), "completed".into())]),
            Entry::Notice { text: "n".into(), error: true },
        ];
        let saved = save_entries(&entries);
        let json = serde_json::to_string(&saved).unwrap();
        let back = load_entries(serde_json::from_str(&json).unwrap());
        assert_eq!(back.len(), entries.len());
        assert!(matches!(&back[0], Entry::User { text, chips } if text == "hi" && chips == &["document"]));
        let Entry::Tool(t) = &back[2] else { panic!() };
        assert_eq!((t.status.as_str(), t.changes), ("failed", (1, 1)), "a call cut off by the save never shows as running");
        assert_eq!(title_of(&entries), "hi");
        assert!(replay(&entries).contains("User: hi\nAssistant: **yes**"));
    }

    #[test]
    fn which_groups_are_open_is_kept_with_the_chat() {
        let tmp = splinx_testkit::temp_dir("agent-history");
        let dir = tmp.join(new_id());
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        set_dir(&mut app, Some(dir.clone()));
        app.agent.push(Entry::User { text: "go".into(), chips: vec![] });
        let mut t = Tool { id: "a".into(), title: "Run a".into(), kind: "execute".into(), status: "completed".into(), ..Default::default() };
        t.started = Some(1_000.0);
        t.ended = Some(3_500.0);
        app.agent.push(Entry::Tool(t));
        app.agent.push(Entry::Agent { text: "done".into() });
        app.run("agent.group", json!({"index": 1, "open": true})).unwrap();
        let id = app.agent.history.current.clone().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while read_chat(&dir, &id).map(|c| c.activity.toggled.is_empty()).unwrap_or(true) {
            assert!(std::time::Instant::now() < deadline, "never written");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        app.run("agent.new", json!({})).unwrap();
        assert!(app.agent.activity.toggled.is_empty(), "a new chat starts folded");
        app.run("agent.history.open", json!({"id": id})).unwrap();
        assert_eq!(app.agent.activity.toggled, [1].into(), "reopened as it was left");
        let status = app.run("agent.status", json!({})).unwrap();
        assert_eq!(status["activity"]["groups"][0]["open"], true);
        assert_eq!(status["activity"]["groups"][0]["summary"], "1 tool call · 2.5 s", "the timing survives the save");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn chats_are_written_listed_and_read() {
        let tmp = splinx_testkit::temp_dir("agent-history");
        let dir = tmp.join(new_id());
        let chat = Chat {
            info: ChatInfo { id: "abc".into(), title: "t".into(), agent: "claude".into(), created: 1, updated: 2, messages: 1 },
            entries: vec![Saved::User { text: "hi".into(), chips: vec![] }],
            activity: Default::default(),
        };
        write(&dir, &chat, std::slice::from_ref(&chat.info)).unwrap();
        assert_eq!(read_index(&dir), vec![chat.info.clone()]);
        assert_eq!(read_chat(&dir, "abc").unwrap(), chat);
        assert!(read_chat(&dir, "../x").is_err(), "ids are names, never paths");
        assert!(read_index(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_panel_saves_lists_reopens_and_deletes_chats() {
        let tmp = splinx_testkit::temp_dir("agent-history");
        let dir = tmp.join(new_id());
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        set_dir(&mut app, Some(dir.clone()));
        app.agent.push(Entry::User { text: "first chat".into(), chips: vec![] });
        app.agent.push(Entry::Agent { text: "answer".into() });
        save(&mut app);
        let id = app.agent.history.current.clone().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while read_chat(&dir, &id).is_err() {
            assert!(std::time::Instant::now() < deadline, "never written");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        app.run("agent.new", json!({})).unwrap();
        assert!(app.agent.entries.is_empty() && app.agent.history.current.is_none());
        let list = app.run("agent.history", json!({})).unwrap();
        assert_eq!(list["chats"][0]["title"], "first chat");
        app.run("agent.history.open", json!({"id": id})).unwrap();
        assert_eq!(app.agent.entries.len(), 2);
        assert!(!app.agent.activity.expand_all);
        assert!(app.agent.history.replay_pending);
        assert!(app.run("agent.history.open", json!({"id": "nope"})).is_err());
        app.run("agent.history.delete", json!({"id": id})).unwrap();
        assert!(app.run("agent.history", json!({})).unwrap()["chats"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
