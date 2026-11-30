//! The chat the Agent panel shows: what was said and done, in order.

use serde_json::{Value, json};

/// A tool call the agent made: what it is, how far it got, what it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tool {
    pub id: String,
    pub title: String,
    /// `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `other`.
    pub kind: String,
    /// `pending`, `in_progress`, `completed`, `failed`.
    pub status: String,
    /// Its input, as the card shows it (pretty JSON or a command line).
    pub input: Option<String>,
    /// Text it returned.
    pub output: Option<String>,
    /// File edits: path, old text (none: a new file), new text.
    pub diffs: Vec<(String, Option<String>, String)>,
    /// The card is open.
    pub open: bool,
    /// Lines added and removed by `diffs` ([`Tool::set_diffs`]).
    pub changes: (usize, usize),
    /// Each diff as the card draws it, worked out once: (sign: `+`, `-`, ` `, or `.` for a gap,
    /// text) with three lines of context around the changes, at most 400 lines.
    pub hunks: Vec<Vec<(char, String)>>,
    /// When it started and ended (Unix ms; the activity row adds them up).
    pub started: Option<f64>,
    pub ended: Option<f64>,
}

impl Tool {
    /// Set the file edits and count their changed lines once (the card shows `+n −m`).
    pub fn set_diffs(&mut self, diffs: Vec<(String, Option<String>, String)>) {
        let mut changes = (0, 0);
        self.hunks = diffs
            .iter()
            .map(|(_, old, new)| {
                let lines = super::diff::lines(old.as_deref().unwrap_or(""), new);
                let (da, dr) = super::diff::counts(&lines);
                changes = (changes.0 + da, changes.1 + dr);
                super::diff::hunks(&lines, 3)
                    .into_iter()
                    .take(400)
                    .map(|l| match l {
                        Some(super::diff::Line::Added(s)) => ('+', s.to_string()),
                        Some(super::diff::Line::Removed(s)) => ('-', s.to_string()),
                        Some(super::diff::Line::Same(s)) => (' ', s.to_string()),
                        None => ('.', String::new()),
                    })
                    .collect()
            })
            .collect();
        self.changes = changes;
        self.diffs = diffs;
    }
}

/// The panel's own words for a way to answer a permission request (the agent's wording shows
/// on hover): Allow once, Allow for this workspace, Deny.
pub fn choice_label(kind: &str, agent_name: &str) -> String {
    match kind {
        "allow_once" => "Allow once".into(),
        "allow_workspace" => "Allow for this workspace".into(),
        "reject_once" | "reject_always" => "Deny".into(),
        _ => agent_name.to_string(),
    }
}

/// What the card says once answered.
pub fn answered_label(kind: &str, agent_name: &str) -> String {
    match kind {
        "allow_once" => "Allowed once".into(),
        "allow_workspace" | "allow_always" => "Allowed for this workspace".into(),
        "reject_once" | "reject_always" => "Denied".into(),
        _ => agent_name.to_string(),
    }
}

/// A way to answer a permission request.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// `allow_once`, `allow_workspace` (the panel's), `allow_always`, `reject_once`, `reject_always`.
    pub kind: String,
}

/// One item of the chat.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A message the user sent.
    User {
        text: String,
        /// The context chips attached to it (`document`, `selection`, `script`), and its files (`file:{path}`).
        chips: Vec<String>,
    },
    /// What the agent answered (Markdown, streamed in).
    Agent {
        text: String,
    },
    /// The agent's reasoning (collapsed once the answer starts).
    Thought {
        text: String,
        open: bool,
    },
    Tool(Tool),
    /// The agent's plan: (step, status: `pending`, `in_progress`, `completed`).
    Plan(Vec<(String, String)>),
    /// The agent asks before running a tool (`splinx_engine::agent_permissions`); `answer` is what
    /// was chosen once answered. `title`: one sentence on what will happen; `resource`: exactly
    /// what (the path, the command, the address); `detail`: more to look at (a script, the agent's
    /// reason); `tool`: the tool call's id; `key`: what "Allow for this workspace" remembers (empty:
    /// nothing is remembered); `choices`: the buttons; `options`: the agent's own ways to answer.
    Permission {
        request: u64,
        title: String,
        kind: String,
        tool: String,
        key: String,
        resource: String,
        detail: Option<String>,
        choices: Vec<Choice>,
        options: Vec<Choice>,
        answer: Option<String>,
    },
    /// The agent asks the user questions ([`super::question`]).
    Question(Box<super::question::Card>),
    /// A palette the agent proposed (`propose_palette`): its swatch card and table ([`super::palette`]).
    Palette(Box<super::palette::PaletteCard>),
    /// The agent needs a login: Sign in…, Use API key instead, Retry ([`super::signin`]).
    SignIn {
        agent: super::AgentKind,
        /// Retried: the buttons are gone.
        resolved: bool,
    },
    /// A `!command` the user ran, with its output.
    Shell(Box<super::shell::ShellBlock>),
    /// What a turn changed in the documents: Compare, Undo / Redo ([`super::changes`]); `id` keys its checkpoint.
    Changes {
        id: u64,
        docs: Vec<String>,
        undone: bool,
    },
    /// A line from the panel itself (connection state, errors).
    Notice {
        text: String,
        error: bool,
    },
}

impl Entry {
    /// The entry for `agent.status`.
    pub fn to_json(&self) -> Value {
        match self {
            Entry::User { text, chips } => json!({"kind": "user", "text": text, "chips": chips}),
            Entry::Changes { id, docs, undone } => json!({"kind": "changes", "id": id, "documents": docs, "undone": undone}),
            Entry::Agent { text } => json!({"kind": "agent", "text": text}),
            Entry::Thought { text, .. } => json!({"kind": "thought", "text": text}),
            Entry::Tool(t) => json!({"kind": "tool", "id": t.id, "title": t.title, "tool": t.kind, "status": t.status, "diffs": t.diffs.len()}),
            Entry::Plan(steps) => json!({"kind": "plan", "steps": steps.iter().map(|(s, st)| json!({"step": s, "status": st})).collect::<Vec<_>>()}),
            Entry::Permission { request, title, resource, detail, choices, answer, .. } => json!({
                "kind": "permission",
                "request": request,
                "title": title,
                "resource": resource,
                "detail": detail,
                "options": choices.iter().map(|c| json!({"id": c.id, "name": c.name, "kind": c.kind})).collect::<Vec<_>>(),
                "answer": answer,
            }),
            Entry::Question(c) => c.to_json(),
            Entry::Palette(p) => {
                json!({"kind": "palette", "tool": p.tool, "name": p.name, "mode": p.mode, "card": p.card, "markdown": p.markdown, "brand": p.brand})
            }
            Entry::SignIn { agent, resolved } => json!({
                "kind": "signIn",
                "agent": agent.id(),
                "resolved": resolved,
                "keyInEnvironment": super::signin::key_present(*agent),
            }),
            Entry::Shell(b) => json!({
                "kind": "shell",
                "id": b.id,
                "login": b.login,
                "urls": b.urls,
                "command": b.command,
                "running": b.running,
                "exit": b.exit.as_ref().map(|r| match r {
                    Ok(code) => json!(code),
                    Err(e) => json!({"error": e}),
                }),
                "output": b.term.plain(),
                "attach": b.attach,
            }),
            Entry::Notice { text, error } => json!({"kind": "notice", "text": text, "error": error}),
        }
    }
}

/// A value of the session's model option, as the picker lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelChoice {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

/// A message sent while the agent was still answering: it waits, shown as pending under the
/// chat, and goes out (as a message of the chat) when the turn ends.
#[derive(Clone, Debug)]
pub struct Queued {
    pub text: String,
    /// The chips the message shows (`Entry::User`'s).
    pub chips: Vec<String>,
    /// The prompt as it was put together when the user sent it (its context, files, the text).
    pub parts: Vec<splinx_agent::PromptPart>,
}

/// The panel's live state (not saved): the chat, the input and where ↑ is in the history.
#[derive(Default)]
pub struct Runtime {
    pub entries: Vec<Entry>,
    /// Messages waiting for the turn under way to end, oldest first ([`Queued`]).
    pub queued: Vec<Queued>,
    /// The agent's answer so far is over (its turn ended, or a new prompt went out): the next
    /// text starts an answer of its own instead of running on into the last one.
    pub answer_done: bool,
    /// What the input box holds.
    pub input: String,
    /// The history line ↑ / ↓ put in the input (an index into `AgentPrefs::history`).
    pub history_pos: Option<usize>,
    /// Give the input the keyboard next frame.
    pub focus_input: bool,
    /// The input has the keyboard.
    pub focused: bool,
    /// Scroll the chat to its end next frame.
    pub scroll_to_end: bool,
    /// The models the session offers (empty until an agent says).
    pub options: Vec<ModelChoice>,
    /// The agent is working on a turn (since this app time, ms).
    pub busy: Option<f64>,
    /// Typesetting of the answers' formulas ([`super::math`]).
    pub math: super::math::Math,
    /// Parsed Markdown of the answers ([`super::md_view::blocks`]).
    pub md: super::md_view::MdCache,
    /// Past chats and the one on screen ([`super::history`]).
    pub history: super::history::History,
    /// Each entry's measured height in the chat with the signature it was measured for
    /// ([`super::view::signature`]): entries far off screen only take their space.
    pub heights: Vec<(u64, f32)>,
    /// Context chips the next message takes along ([`super::canvas`]).
    pub chips: Vec<super::canvas::Chip>,
    /// What turns changed, and their checkpoints ([`super::changes`]).
    pub changes: super::changes::Changes,
    /// The pictures each turn made (by its last answer), and what the chat looked like when they were found.
    pub media: (u64, std::collections::HashMap<usize, Vec<String>>),
    /// How full the agent's context window is: (tokens used, its size), as the agent last reported.
    pub usage: Option<(u64, u64)>,
    /// The agent's own slash commands (name, description), as it announced them.
    pub agent_commands: Vec<(String, String)>,
    /// The slash picker: the row picked, the input it was closed for (Esc), and what to do next frame.
    pub slash_pick: usize,
    pub slash_closed: Option<String>,
    pub slash_end_cursor: bool,
    pub slash_send: bool,
    /// The input box where it was last drawn (the slash picker sits above it).
    pub input_rect: Option<egui::Rect>,
    /// Pointing at the canvas, and where the user pointed: notes the next message takes along ([`super::point`]).
    pub pointing: super::point::Pointing,
    pub pointed: Vec<String>,
    /// Files and pictures the next message takes along ([`super::attach`]).
    pub files: Vec<String>,
    /// The attached picture opened large over the window.
    pub preview: Option<String>,
    /// Where the panel was drawn and in which frame (files dropped there are attached).
    pub panel_rect: Option<(egui::Rect, u64)>,
    /// `!commands` running: (block id, process).
    pub shells: Vec<(u64, splinx_agent::shell::ShellRun)>,
    /// The id the next `!command` gets.
    pub next_shell: u64,
    /// The id the next question card gets.
    pub next_card: u64,
    /// A question card arrived: the composer gives up the keyboard so the card's keys work.
    pub focus_card: bool,
    /// The agent said it needs a login (until a turn goes through or Retry).
    pub auth_needed: bool,
    /// Tool calls that asked questions: their card stands for them (no tool card).
    pub question_tools: std::collections::HashSet<String>,
    /// `propose_palette` calls: their palette card follows once they finish ([`super::palette`]).
    pub palette_tools: std::collections::HashSet<String>,
    /// The running agent session ([`super::session`]).
    pub connection: Option<super::session::Connection>,
    /// The UI's context, for the session to wake it when events arrive.
    pub ctx: Option<egui::Context>,
    /// Which tool activity groups are open ([`super::activity`]); kept with the chat.
    pub activity: super::activity::ActivityState,
    /// Counts the chats shown (a group's animation belongs to its chat).
    pub chat_gen: u64,
    /// The full height of groups opening or closing, measured while they animate.
    pub group_heights: std::collections::HashMap<usize, f32>,
    /// Who the agent is signed in as, and sign-ins under way ([`super::signin`]).
    pub auth: super::signin::AuthState,
    /// Dictation and the voice reading replies ([`super::voice`]).
    pub voice: super::voice::Voice,
    /// What "Allow for this workspace" granted, by working folder (loaded on first use from the
    /// support folder, outside every workspace).
    pub grants: Option<splinx_engine::agent_permissions::Grants>,
    /// What the user denied in this turn: asked again, it is denied without a second card.
    pub denied: std::collections::HashSet<String>,
    /// Tests: the mock agent's login, shared by its connections.
    #[cfg(test)]
    pub mock_auth: Option<std::sync::Arc<splinx_agent::mock::MockAuth>>,
    /// Tests: sessions talk to the in-process mock agent instead of starting a process.
    #[cfg(test)]
    pub mock: bool,
}

impl Runtime {
    /// Add an entry at the end and keep it in view.
    pub fn push(&mut self, entry: Entry) {
        self.entries.push(entry);
        self.scroll_to_end = true;
    }

    /// Show a question card (it takes the keyboard); returns its id.
    pub fn ask(&mut self, source: super::question::Source, message: String, questions: Vec<splinx_agent::Question>) -> u64 {
        self.next_card += 1;
        let id = self.next_card;
        self.push(Entry::Question(Box::new(super::question::Card::new(id, source, message, questions))));
        self.focus_card = true;
        id
    }

    /// After the entries were cut back (Edit, Retry, Branch): measured heights and caches start again, the chat
    /// scrolls to its end.
    pub fn reset_view(&mut self) {
        self.md.clear();
        self.heights.clear();
        self.group_heights.clear();
        self.history_pos = None;
        self.scroll_to_end = true;
        self.chat_gen += 1;
    }

    /// Start over with an empty chat.
    pub fn new_chat(&mut self) {
        self.entries.clear();
        self.queued.clear();
        self.md.clear();
        self.heights.clear();
        self.history_pos = None;
        self.busy = None;
        self.scroll_to_end = true;
        self.activity = Default::default();
        self.group_heights.clear();
        self.chat_gen += 1;
    }

    /// ↑ (`back`) or ↓ through the sent messages: the text the input shows, or `None` to leave it.
    pub fn walk_history(&mut self, history: &[String], back: bool) -> Option<String> {
        if history.is_empty() {
            return None;
        }
        let last = history.len() - 1;
        let next = match (self.history_pos, back) {
            (None, true) => Some(last),
            (None, false) => return None,
            (Some(0), true) => Some(0),
            (Some(i), true) => Some(i - 1),
            (Some(i), false) if i < last => Some(i + 1),
            (Some(_), false) => None,
        };
        self.history_pos = next;
        Some(next.and_then(|i| history.get(i).cloned()).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_and_down_walk_the_history() {
        let h: Vec<String> = ["one", "two", "three"].iter().map(|s| s.to_string()).collect();
        let mut rt = Runtime::default();
        assert_eq!(rt.walk_history(&h, false), None, "↓ with nothing recalled leaves the input");
        assert_eq!(rt.walk_history(&h, true).as_deref(), Some("three"));
        assert_eq!(rt.walk_history(&h, true).as_deref(), Some("two"));
        assert_eq!(rt.walk_history(&h, true).as_deref(), Some("one"));
        assert_eq!(rt.walk_history(&h, true).as_deref(), Some("one"), "stays at the oldest");
        assert_eq!(rt.walk_history(&h, false).as_deref(), Some("two"));
        assert_eq!(rt.walk_history(&h, false).as_deref(), Some("three"));
        assert_eq!(rt.walk_history(&h, false).as_deref(), Some(""), "past the newest: an empty input");
        assert_eq!(rt.history_pos, None);
        assert_eq!(rt.walk_history(&[], true), None);
    }
}
