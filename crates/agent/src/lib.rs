//! Talking to coding agents over the Agent Client Protocol (ACP), for the app's Agent panel.
//!
//! [`Session::start`] spawns an agent (an ACP adapter such as the Claude Code or Codex one, or any
//! command that speaks ACP on stdio) on a thread of its own, initializes it, opens a session in
//! the working folder and then takes [`Command`]s: prompts, cancellation, answers to permission
//! requests, mode and option changes. Everything the agent says arrives as [`Event`]s on a
//! channel the UI drains once per frame; a waker tells it to look. Nothing here blocks the caller.
//!
//! The types are this crate's own (plain strings and JSON), so the UI never sees the protocol's.
//! Untrusted input: the agent's messages are capped before they reach the UI.
#![forbid(unsafe_code)]

pub mod auth;
mod client;
mod convert;
pub mod mock;
pub mod shell;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use serde_json::Value;

/// What to start and where.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launch {
    /// The program (a path, or a command found on `PATH` in `env`).
    pub program: String,
    pub args: Vec<String>,
    /// Extra environment variables (e.g. the `PATH` an app opened from the Finder lacks).
    pub env: Vec<(String, String)>,
    /// Environment variables the agent must not inherit (e.g. an API key, so it uses its login).
    pub env_remove: Vec<String>,
    /// The folder the session works in.
    pub cwd: String,
    /// MCP servers the agent gets for this session (stdio ones).
    pub mcp_servers: Vec<McpServer>,
    /// Text appended to the agent's system prompt (`session/new` `_meta.systemPrompt.append`, which
    /// adapters that support it read; others ignore it).
    pub system_prompt: Option<String>,
}

impl Launch {
    /// The process to start for this launch: `(program, args, env)`. Variables to remove are
    /// dropped by running the program through `env -u NAME…` (Unix), since a child otherwise
    /// inherits every variable; on Windows they are set empty.
    pub fn process(&self) -> (String, Vec<String>, Vec<(String, String)>) {
        let mut env = self.env.clone();
        let remove: Vec<&String> = self.env_remove.iter().filter(|n| !n.is_empty() && !n.contains('=')).collect();
        if remove.is_empty() {
            return (self.program.clone(), self.args.clone(), env);
        }
        if cfg!(windows) {
            env.extend(remove.iter().map(|n| (n.to_string(), String::new())));
            return (self.program.clone(), self.args.clone(), env);
        }
        let mut args = vec![];
        for n in remove {
            args.push("-u".to_string());
            args.push(n.clone());
        }
        args.push(self.program.clone());
        args.extend(self.args.iter().cloned());
        ("/usr/bin/env".into(), args, env)
    }

    /// A launch of `command`, split like a shell would (quotes kept together).
    pub fn from_command(command: &str, cwd: &str) -> Result<Self, String> {
        let mut words = split_command(command)?.into_iter();
        let program = words.next().ok_or("The agent command is empty")?;
        Ok(Self { program, args: words.collect(), cwd: cwd.to_string(), ..Default::default() })
    }
}

/// A stdio MCP server handed to the agent in `session/new`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// One part of a prompt.
#[derive(Clone, Debug, PartialEq)]
pub enum PromptPart {
    Text(String),
    /// Context attached to the message (a document summary, the selection, a script, a command's
    /// output): sent as an embedded text resource.
    Resource {
        uri: String,
        mime: Option<String>,
        text: String,
    },
    /// A picture the user attached (a screenshot, a photo, a snapshot of the canvas): sent as an image block, its
    /// bytes base64-encoded, with the file it was saved to as its URI.
    Image {
        mime: String,
        data_base64: String,
        uri: Option<String>,
    },
    /// A file the user attached (a PDF, a data table, code…): a link the agent reads itself.
    Link {
        name: String,
        uri: String,
        mime: Option<String>,
    },
}

/// What the UI asks of the agent.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Send a message.
    Prompt(Vec<PromptPart>),
    /// Stop the turn under way (`session/cancel`); open permission requests are cancelled too.
    Cancel,
    /// Answer permission request `request` with one of its options (`None`: cancelled).
    Permission { request: u64, option: Option<String> },
    /// Answer the questions of request `request` ([`Event::Questions`]).
    Answer { request: u64, answer: Answer },
    /// Switch the session's mode.
    SetMode(String),
    /// Set a session option (model, reasoning level…) to one of its values.
    SetOption { id: String, value: String },
    /// End the session and the agent's process.
    Stop,
}

/// A tool call's content.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolContent {
    Text(String),
    /// A file edit: the old text (none: a new file) and the new one.
    Diff {
        path: String,
        old: Option<String>,
        new: String,
    },
    /// Output of a terminal the agent runs (by id; clients without terminals never see it).
    Terminal(String),
}

/// A tool call as the agent reports it; updates replace the fields they carry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub title: String,
    /// The tool's own name when the agent reports it (e.g. `mcp__splinx__draw_shape`).
    pub name: Option<String>,
    /// `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `switch_mode`, `other`.
    pub kind: String,
    /// `pending`, `in_progress`, `completed`, `failed`.
    pub status: String,
    pub content: Vec<ToolContent>,
    /// Files it touches (`path` or `path:line`).
    pub locations: Vec<String>,
    pub raw_input: Option<Value>,
    pub raw_output: Option<Value>,
}

/// A field-by-field update of a tool call (`None`: unchanged).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolUpdate {
    pub id: String,
    pub title: Option<String>,
    pub name: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    pub content: Option<Vec<ToolContent>>,
    pub locations: Option<Vec<String>>,
    pub raw_input: Option<Value>,
    pub raw_output: Option<Value>,
}

impl ToolCall {
    /// Apply `u` (same id) to this call.
    pub fn apply(&mut self, u: &ToolUpdate) {
        if let Some(v) = &u.title {
            self.title = v.clone();
        }
        if u.name.is_some() {
            self.name = u.name.clone();
        }
        if let Some(v) = &u.kind {
            self.kind = v.clone();
        }
        if let Some(v) = &u.status {
            self.status = v.clone();
        }
        if let Some(v) = &u.content {
            self.content = v.clone();
        }
        if let Some(v) = &u.locations {
            self.locations = v.clone();
        }
        if u.raw_input.is_some() {
            self.raw_input = u.raw_input.clone();
        }
        if u.raw_output.is_some() {
            self.raw_output = u.raw_output.clone();
        }
    }

    /// A call made from an update that came first.
    pub fn from_update(u: &ToolUpdate) -> Self {
        let mut c = ToolCall { id: u.id.clone(), status: "pending".into(), kind: "other".into(), ..Default::default() };
        c.apply(u);
        c
    }
}

/// One step of the agent's plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanEntry {
    pub content: String,
    /// `high`, `medium`, `low`.
    pub priority: String,
    /// `pending`, `in_progress`, `completed`.
    pub status: String,
}

/// A way to answer a permission request.
#[derive(Clone, Debug, PartialEq)]
pub struct PermissionOption {
    pub id: String,
    pub name: String,
    /// `allow_once`, `allow_always`, `reject_once`, `reject_always`.
    pub kind: String,
}

/// One choice of a [`Question`].
#[derive(Clone, Debug, PartialEq)]
pub struct QuestionOption {
    /// What is sent back when it is chosen (the option's label for the Claude Code adapter).
    pub value: Value,
    pub label: String,
    pub description: Option<String>,
}

/// A question the agent asks the user (a field of an ACP form elicitation, e.g. Claude Code's
/// structured questions): pick one or several options, or type an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    /// The form field the answer goes in.
    pub key: String,
    /// A short label over the question ("Style", "Length").
    pub header: Option<String>,
    pub text: String,
    /// The choices; none: a free-text question.
    pub options: Vec<QuestionOption>,
    /// Several options may be chosen.
    pub multi: bool,
    /// The form field a typed answer ("Other…") goes in, when the form has one.
    pub other_key: Option<String>,
    /// What a typed answer must be: `string`, `number` or `integer`.
    pub text_kind: String,
}

/// The user's answer to [`Event::Questions`].
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// Submitted: the form's fields (a question's key → its value, its other key → the typed text).
    Accept(serde_json::Map<String, Value>),
    /// Skipped: the agent goes on without the answers.
    Decline,
    /// Dismissed (Stop): the agent drops what asked.
    Cancel,
}

/// A session mode the agent offers (e.g. ask before edits, plan only).
#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

/// A session option the agent offers: a choice of values (a model, a reasoning level).
#[derive(Clone, Debug, PartialEq)]
pub struct SessionOption {
    pub id: String,
    pub name: String,
    /// `model`, `mode`, `thought_level`, `model_config` or the agent's own.
    pub category: Option<String>,
    pub current: String,
    /// `(value, name, description)`.
    pub values: Vec<(String, String, Option<String>)>,
}

/// How an agent can be signed in (an `authMethods` entry of its `initialize` answer).
#[derive(Clone, Debug, PartialEq)]
pub struct AuthMethod {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: AuthKind,
}

/// Who runs a sign-in.
#[derive(Clone, Debug, PartialEq)]
pub enum AuthKind {
    /// The agent itself, when asked with `authenticate` (it opens the browser, waits for the
    /// approval and stores the login).
    Agent,
    /// The client, in an interactive terminal: the agent's own command with `args` appended and
    /// `env` set (a zero exit status means signed in).
    Terminal { args: Vec<String>, env: Vec<(String, String)> },
}

/// Who the agent says it is signed in as (the `_auth/status_update` notification the Claude Code
/// and Codex adapters push). Only what the agent reports: never a credential.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthStatus {
    /// `account` (a subscription login), `api_key`, `none` (signed out), `gateway`, `external`.
    pub kind: String,
    /// What to call it ("Claude Max", "ChatGPT Business", "Anthropic API key", "Not logged in").
    pub label: String,
    /// The account's email, when the agent reports one.
    pub email: Option<String>,
    /// More about it (where an API key comes from, a gateway's host).
    pub detail: Option<String>,
}

impl AuthStatus {
    /// The agent reports that nobody is signed in.
    pub fn signed_out(&self) -> bool {
        self.kind == "none"
    }
}

/// The notification the adapters push their sign-in state with.
pub const AUTH_STATUS_METHOD: &str = "_auth/status_update";

/// What the agent tells the UI.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The process answered `initialize`: its name and version, how it can be signed in and
    /// whether it can sign out.
    Started {
        agent: String,
        version: String,
        auth_methods: Vec<AuthMethod>,
        logout: bool,
    },
    /// The agent reported who it is signed in as.
    AuthStatus(AuthStatus),
    /// The session is open.
    SessionReady {
        id: String,
        modes: Vec<Mode>,
        mode: Option<String>,
        options: Vec<SessionOption>,
    },
    /// A piece of the agent's answer (Markdown).
    AgentText(String),
    /// A piece of its reasoning.
    Thought(String),
    /// A piece of a user message (replayed history).
    UserText(String),
    ToolCall(ToolCall),
    ToolUpdate(ToolUpdate),
    Plan(Vec<PlanEntry>),
    /// The session's mode changed.
    Mode(String),
    /// The session's options changed.
    Options(Vec<SessionOption>),
    /// Slash commands the agent offers: `(name, description)`.
    Commands(Vec<(String, String)>),
    /// Context window use: tokens used and the window's size.
    Usage {
        used: u64,
        size: u64,
    },
    /// The agent asks before running `tool`: answer with [`Command::Permission`].
    Permission {
        request: u64,
        tool: ToolUpdate,
        options: Vec<PermissionOption>,
    },
    /// The agent asks the user questions (an ACP form elicitation): answer with
    /// [`Command::Answer`]. `tool`: the tool call asking, if any; `message`: what the form is about
    /// (empty when the only question says it).
    Questions {
        request: u64,
        tool: Option<String>,
        message: String,
        questions: Vec<Question>,
    },
    /// The turn ended: `end_turn`, `max_tokens`, `max_turn_requests`, `refusal`, `cancelled`.
    TurnEnded(String),
    /// Something failed (the turn, a request); the session goes on.
    Error(String),
    /// The agent's process ended (with an error message, or none for a clean stop).
    Exited(Option<String>),
}

/// Called when an event is waiting (the UI asks for a frame).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// A running agent session.
pub struct Session {
    commands: futures::channel::mpsc::UnboundedSender<Command>,
    /// The agent's events, in order.
    pub events: Receiver<Event>,
}

impl Session {
    /// Start `launch` on a thread of its own.
    pub fn start(launch: Launch, waker: Waker) -> Result<Self, String> {
        let (commands, rx) = futures::channel::mpsc::unbounded();
        let (tx, events) = std::sync::mpsc::channel();
        let emit = Emitter { tx, waker };
        std::thread::Builder::new()
            .name("agent".into())
            .spawn(move || {
                let result = futures::executor::block_on(client::run_process(launch, rx, emit.clone()));
                emit.send(Event::Exited(result.err()));
            })
            .map_err(|e| format!("Could not start the agent thread: {e}"))?;
        Ok(Self { commands, events })
    }

    /// A session over an already connected transport (tests: [`mock`]).
    pub fn with_transport(transport: agent_client_protocol::Channel, cwd: String, waker: Waker) -> Self {
        let (commands, rx) = futures::channel::mpsc::unbounded();
        let (tx, events) = std::sync::mpsc::channel();
        let emit = Emitter { tx, waker };
        let launch = Launch { cwd, ..Default::default() };
        // A thread that can't start leaves the channel closed: the UI sees no events and the
        // first command fails.
        let _ = std::thread::Builder::new().name("agent".into()).spawn(move || {
            let result = futures::executor::block_on(client::run_with(transport, launch, rx, emit.clone()));
            emit.send(Event::Exited(result.err()));
        });
        Self { commands, events }
    }

    /// Ask something of the agent. Fails once the session ended.
    pub fn send(&self, command: Command) -> Result<(), String> {
        self.commands.unbounded_send(command).map_err(|_| "The agent session has ended".to_string())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // The thread may be gone already; nothing to stop then.
        let _ = self.commands.unbounded_send(Command::Stop);
        self.commands.close_channel();
    }
}

/// Sends events to the UI and wakes it.
#[derive(Clone)]
pub(crate) struct Emitter {
    tx: Sender<Event>,
    waker: Waker,
}

impl Emitter {
    pub(crate) fn send(&self, event: Event) {
        // The UI dropped the session: nobody listens any more.
        if self.tx.send(event).is_ok() {
            (self.waker)();
        }
    }
}

/// Split a command line into words: whitespace separates, single and double quotes group,
/// a backslash escapes the next character (outside single quotes).
pub fn split_command(s: &str) -> Result<Vec<String>, String> {
    let mut words = vec![];
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err("Unclosed ' in the agent command".into()),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c) => word.push(c),
                            None => return Err("The agent command ends with \\".into()),
                        },
                        Some(c) => word.push(c),
                        None => return Err("Unclosed \" in the agent command".into()),
                    }
                }
            }
            '\\' => {
                in_word = true;
                match chars.next() {
                    Some(c) => word.push(c),
                    None => return Err("The agent command ends with \\".into()),
                }
            }
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_split_like_a_shell() {
        assert_eq!(split_command("npx -y pkg@latest").unwrap(), ["npx", "-y", "pkg@latest"]);
        assert_eq!(split_command(r#"  "/Applications/My App/bin" --x 'a b' c\ d "#).unwrap(), ["/Applications/My App/bin", "--x", "a b", "c d"]);
        assert_eq!(split_command(r#""" x"#).unwrap(), ["", "x"]);
        assert!(split_command("'open").is_err());
        assert!(split_command("\"open").is_err());
        assert!(split_command("end\\").is_err());
        assert!(Launch::from_command("   ", "/").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn removed_variables_go_through_env() {
        let mut l = Launch::from_command("npx -y pkg", "/w").unwrap();
        assert_eq!(l.process().0, "npx", "nothing to remove: started as it is");
        l.env_remove = vec!["ANTHROPIC_API_KEY".into(), "ANTHROPIC_AUTH_TOKEN".into(), "BAD=X".into()];
        let (program, args, _) = l.process();
        assert_eq!(program, "/usr/bin/env");
        assert_eq!(args, ["-u", "ANTHROPIC_API_KEY", "-u", "ANTHROPIC_AUTH_TOKEN", "npx", "-y", "pkg"]);
        // And it really is gone for the child.
        let out = std::process::Command::new(&program)
            .args(&args[..4])
            .arg("sh")
            .arg("-c")
            .arg("echo ${ANTHROPIC_API_KEY:-unset}")
            .env("ANTHROPIC_API_KEY", "secret")
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "unset");
    }

    #[test]
    fn updates_replace_the_fields_they_carry() {
        let mut c = ToolCall::from_update(&ToolUpdate { id: "1".into(), title: Some("Read".into()), ..Default::default() });
        assert_eq!((c.status.as_str(), c.title.as_str()), ("pending", "Read"));
        c.apply(&ToolUpdate { id: "1".into(), status: Some("completed".into()), ..Default::default() });
        assert_eq!((c.status.as_str(), c.title.as_str()), ("completed", "Read"));
    }
}
