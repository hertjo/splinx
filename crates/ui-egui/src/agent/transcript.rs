//! The chat the Agent panel shows: what was said, in order.

use serde_json::{Value, json};

/// One item of the chat.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A message the user sent.
    User { text: String },
    /// What the agent answered (Markdown, streamed in).
    Agent { text: String },
    /// A line from the panel itself (connection state, errors).
    Notice { text: String, error: bool },
}

impl Entry {
    /// The entry for `agent.status`.
    pub fn to_json(&self) -> Value {
        match self {
            Entry::User { text } => json!({"kind": "user", "text": text}),
            Entry::Agent { text } => json!({"kind": "agent", "text": text}),
            Entry::Notice { text, error } => json!({"kind": "notice", "text": text, "error": error}),
        }
    }
}

/// The panel's live state (not saved): the chat, the input and where ↑ is in the history.
#[derive(Default)]
pub struct Runtime {
    pub entries: Vec<Entry>,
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
}

impl Runtime {
    /// Add an entry at the end and keep it in view.
    pub fn push(&mut self, entry: Entry) {
        self.entries.push(entry);
        self.scroll_to_end = true;
    }

    /// Start over with an empty chat.
    pub fn new_chat(&mut self) {
        self.entries.clear();
        self.history_pos = None;
        self.scroll_to_end = true;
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
