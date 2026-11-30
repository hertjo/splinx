//! Tool activity: the tool calls, answered permission requests, reasoning and answered question
//! cards between two of the agent's messages form one group. While the agent works on it the
//! group stays open; once the agent writes again (or the turn ends) it folds into one compact
//! row ("▸ 7 tool calls · 2 edits · 1 approval · 4.2 s") that opens it again on a click.
//!
//! What still needs the user never folds away: open permission requests, open question cards and
//! failed tool calls stay visible under the row. The user's own `!commands` aren't the agent's
//! activity and never join a group.

use std::collections::BTreeSet;

use egui::{Color32, CornerRadius, Rect, Sense, Ui, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::transcript::Entry;
use crate::icons;
use crate::theme::Tokens;

/// Height of a group's summary row.
pub const SUMMARY_H: f32 = 24.0;
/// How long a group takes to open or close (seconds).
pub const ANIMATION: f32 = 0.16;

/// Which groups are open, kept with the chat: groups follow `expand_all` except the ones the user
/// opened or closed (by the index of their first entry).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ActivityState {
    pub expand_all: bool,
    pub toggled: BTreeSet<usize>,
}

impl ActivityState {
    /// Entry `index` was taken out of the chat: the groups after it start one earlier.
    pub fn removed(&mut self, index: usize) {
        self.toggled = self.toggled.iter().filter(|&&s| s != index).map(|&s| if s > index { s - 1 } else { s }).collect();
    }

    /// Open or close every group (the ones toggled one by one follow along).
    pub fn set_all(&mut self, expand: bool) {
        self.expand_all = expand;
        self.toggled.clear();
    }

    /// Open or close the group starting at `start`.
    pub fn set(&mut self, start: usize, open: bool) {
        if open == self.expand_all {
            self.toggled.remove(&start);
        } else {
            self.toggled.insert(start);
        }
    }
}

/// A run of activity entries: `start..end` in the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub start: usize,
    pub end: usize,
    /// The agent is still working on it (the chat's last group during a turn): it stays open.
    pub live: bool,
}

impl Group {
    /// Whether the group shows its entries (a live one always does).
    pub fn open(&self, state: &ActivityState) -> bool {
        self.live || state.expand_all != state.toggled.contains(&self.start)
    }
}

/// Whether an entry is the agent's activity (it folds into a group).
pub fn is_activity(e: &Entry) -> bool {
    matches!(e, Entry::Tool(_) | Entry::Thought { .. } | Entry::Permission { .. } | Entry::Question(_))
}

/// Whether an activity entry stays visible while its group is folded: it still needs the user
/// (an open permission request or question card) or it went wrong (a failed tool call).
pub fn stays_visible(e: &Entry) -> bool {
    match e {
        Entry::Permission { answer, .. } => answer.is_none(),
        Entry::Question(c) => c.is_open(),
        Entry::Tool(t) => t.status == "failed",
        _ => false,
    }
}

/// The chat's activity groups, in order. `busy`: a turn is under way (the last group, when the
/// chat ends with it, is live).
pub fn groups(entries: &[Entry], busy: bool) -> Vec<Group> {
    let mut out = vec![];
    let mut start = None;
    for (i, e) in entries.iter().enumerate() {
        match (is_activity(e), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(Group { start: s, end: i, live: false });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(Group { start: s, end: entries.len(), live: busy });
    }
    out
}

/// The group holding entry `index`, if any.
pub fn group_of(groups: &[Group], index: usize) -> Option<Group> {
    groups.iter().copied().find(|g| (g.start..g.end).contains(&index))
}

/// What a folded group did, counted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub tools: usize,
    pub edits: usize,
    pub approvals: usize,
    pub questions: usize,
    pub thoughts: usize,
    pub failed: usize,
    /// From the first tool call's start to the last one's end (ms).
    pub millis: Option<f64>,
    /// Files edited (in order, once each).
    pub files: Vec<String>,
    /// The tools' titles (in order).
    pub titles: Vec<String>,
}

fn is_edit(t: &super::transcript::Tool) -> bool {
    !t.diffs.is_empty() || matches!(t.kind.as_str(), "edit" | "delete" | "move")
}

/// Count what `entries` (one group's) did.
pub fn summarize(entries: &[Entry]) -> Summary {
    let mut s = Summary::default();
    let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
    for e in entries {
        match e {
            Entry::Tool(t) => {
                s.tools += 1;
                if is_edit(t) {
                    s.edits += 1;
                    for (path, _, _) in &t.diffs {
                        if !s.files.contains(path) {
                            s.files.push(path.clone());
                        }
                    }
                }
                if t.status == "failed" {
                    s.failed += 1;
                }
                if s.titles.len() < 40 {
                    s.titles.push(super::canvas::display_title(&t.title));
                }
                if let Some(a) = t.started.filter(|v| v.is_finite()) {
                    first = first.min(a);
                }
                if let Some(b) = t.ended.filter(|v| v.is_finite()) {
                    last = last.max(b);
                }
            }
            Entry::Permission { answer: Some(_), .. } => s.approvals += 1,
            Entry::Question(c) if !c.is_open() => s.questions += 1,
            Entry::Thought { .. } => s.thoughts += 1,
            _ => {}
        }
    }
    if first.is_finite() && last.is_finite() && last >= first {
        s.millis = Some(last - first);
    }
    s
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { tl!(one) } else { tl!(many) })
}

/// A duration as the row shows it: `4.2 s`, `2 min 5 s`.
pub fn duration(ms: f64) -> String {
    let secs = (ms / 1000.0).max(0.0);
    if secs < 60.0 { format!("{secs:.1} s") } else { format!("{} min {} s", (secs / 60.0).floor() as u64, (secs % 60.0).floor() as u64) }
}

impl Summary {
    /// The row's parts: (icon, text), then the failures (shown in red) on their own.
    pub fn parts(&self) -> Vec<(&'static str, String)> {
        let mut parts = vec![];
        if self.tools > 0 {
            parts.push(("settings", plural(self.tools, "tool call", "tool calls")));
        }
        if self.edits > 0 {
            parts.push(("pencil", plural(self.edits, "edit", "edits")));
        }
        if self.approvals > 0 {
            parts.push(("lock", plural(self.approvals, "approval", "approvals")));
        }
        if self.questions > 0 {
            parts.push(("message-square-plus", plural(self.questions, "answer", "answers")));
        }
        if self.thoughts > 0 && parts.is_empty() {
            parts.push(("sparkles", tl!("Thought").to_string()));
        }
        if let Some(ms) = self.millis.filter(|ms| *ms >= 100.0) {
            parts.push(("", duration(ms)));
        }
        parts
    }

    /// The row as one line of text (`agent.status`, tests).
    pub fn text(&self) -> String {
        let mut t: Vec<String> = self.parts().into_iter().map(|(_, s)| s).collect();
        if self.failed > 0 {
            t.push(format!("{} {}", self.failed, tl!("failed")));
        }
        t.join(" · ")
    }

    /// What the row's tooltip lists: the files edited and the tools run.
    pub fn tooltip(&self) -> String {
        let mut out = vec![];
        if !self.files.is_empty() {
            out.push(format!("{} {}", tl!("Edited:"), self.files.iter().take(12).cloned().collect::<Vec<_>>().join(", ")));
        }
        if !self.titles.is_empty() {
            out.push(tl!("Tools:").to_string());
            for t in self.titles.iter().take(12) {
                out.push(format!("  {t}"));
            }
            if self.titles.len() > 12 {
                out.push(format!("  … {}", self.titles.len() - 12));
            }
        }
        out.push(tl!("Click to show or hide them").to_string());
        out.join("\n")
    }
}

/// The groups for `agent.status`.
pub fn to_json(entries: &[Entry], busy: bool, state: &ActivityState) -> Value {
    let list: Vec<Value> = groups(entries, busy)
        .iter()
        .map(|g| {
            let s = summarize(entries.get(g.start..g.end).unwrap_or_default());
            json!({"start": g.start, "end": g.end, "live": g.live, "open": g.open(state), "summary": s.text(), "failed": s.failed})
        })
        .collect();
    json!({"expandAll": state.expand_all, "groups": list})
}

/// One line of the chat as the panel lays it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    /// An entry, drawn as it is.
    Entry(usize),
    /// A group's summary row (`open`: its entries show under it).
    Summary { group: Group, open: bool },
    /// A group opening or closing: all its entries in a clipped area `t` (0 closed … 1 open) tall.
    Animating { group: Group, t: f32 },
}

/// The chat's rows: entries outside groups as they are; for each group its summary row (none for
/// a live one) and then its entries when open, only the ones that stay visible when folded, or
/// all of them clipped while it opens or closes. `anim(group, open)` is how far open it is.
pub fn rows(entries: &[Entry], groups: &[Group], state: &ActivityState, mut anim: impl FnMut(&Group, bool) -> f32) -> Vec<Row> {
    let mut rows = Vec::with_capacity(entries.len());
    let mut next = 0;
    for g in groups {
        rows.extend((next..g.start).map(Row::Entry));
        next = g.end;
        let open = g.open(state);
        if g.live {
            rows.extend((g.start..g.end).map(Row::Entry));
            continue;
        }
        rows.push(Row::Summary { group: *g, open });
        let t = anim(g, open);
        if t >= 1.0 {
            rows.extend((g.start..g.end).map(Row::Entry));
        } else if t <= 0.0 {
            rows.extend((g.start..g.end).filter(|&i| entries.get(i).is_some_and(stays_visible)).map(Row::Entry));
        } else {
            rows.push(Row::Animating { group: *g, t });
        }
    }
    rows.extend((next..entries.len()).map(Row::Entry));
    rows
}

/// The summary row: a chevron, what the group did with small icons, failures in red. Returns
/// whether it was clicked.
pub fn draw_summary(ui: &mut Ui, summary: &Summary, open: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SUMMARY_H), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(row, CornerRadius::same(6), t.hover);
    }
    let dim = if resp.hovered() { t.text } else { t.text_dim };
    let mut x = row.left() + 4.0;
    let cy = row.center().y;
    icons::paint(ui, if open { "chevron-down" } else { "chevron-right" }, Rect::from_center_size(egui::pos2(x + 6.0, cy), vec2(11.0, 11.0)), dim);
    x += 16.0;
    let font = egui::FontId::proportional(11.5);
    let right = row.right() - 6.0;
    let mut first = true;
    let draw_text = |ui: &Ui, x: &mut f32, text: String, color: Color32| {
        let g = ui.painter().layout_no_wrap(text, font.clone(), color);
        if *x + g.size().x <= right {
            ui.painter().galley(egui::pos2(*x, cy - g.size().y / 2.0), g.clone(), color);
        }
        *x += g.size().x;
    };
    for (icon, text) in summary.parts() {
        if !first {
            draw_text(ui, &mut x, " · ".into(), t.text_disabled);
        }
        first = false;
        if !icon.is_empty() && x + 14.0 <= right {
            icons::paint(ui, icon, Rect::from_center_size(egui::pos2(x + 5.5, cy), vec2(11.0, 11.0)), dim);
            x += 15.0;
        }
        draw_text(ui, &mut x, text, dim);
    }
    if summary.failed > 0 {
        if !first {
            draw_text(ui, &mut x, " · ".into(), t.text_disabled);
        }
        if x + 14.0 <= right {
            icons::paint(ui, "x", Rect::from_center_size(egui::pos2(x + 5.5, cy), vec2(11.0, 11.0)), t.error);
            x += 15.0;
        }
        draw_text(ui, &mut x, format!("{} {}", summary.failed, tl!("failed")), t.error);
    }
    resp.on_hover_text(summary.tooltip()).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::transcript::{Choice, Tool};

    fn tool(id: &str, status: &str) -> Entry {
        Entry::Tool(Tool { id: id.into(), title: format!("Run {id}"), kind: "execute".into(), status: status.into(), ..Default::default() })
    }
    fn edit(id: &str, path: &str) -> Entry {
        let mut t = Tool { id: id.into(), title: format!("Edit {path}"), kind: "edit".into(), status: "completed".into(), ..Default::default() };
        t.set_diffs(vec![(path.into(), Some("a\n".into()), "b\n".into())]);
        Entry::Tool(t)
    }
    fn agent(text: &str) -> Entry {
        Entry::Agent { text: text.into() }
    }
    fn user(text: &str) -> Entry {
        Entry::User { text: text.into(), chips: vec![] }
    }
    fn permission(answer: Option<&str>) -> Entry {
        Entry::Permission {
            request: 1,
            title: "Run it".into(),
            kind: "execute".into(),
            tool: "x".into(),
            key: "k".into(),
            resource: "ls".into(),
            detail: None,
            choices: vec![Choice { id: "once".into(), name: "Allow once".into(), kind: "allow_once".into() }],
            options: vec![],
            answer: answer.map(str::to_string),
        }
    }
    fn thought() -> Entry {
        Entry::Thought { text: "hmm".into(), open: false }
    }

    #[test]
    fn runs_between_messages_form_groups() {
        let e = vec![user("go"), thought(), tool("a", "completed"), agent("done a"), tool("b", "completed"), edit("c", "x.py"), agent("done")];
        assert_eq!(groups(&e, false), [Group { start: 1, end: 3, live: false }, Group { start: 4, end: 6, live: false }]);
        // A chat ending in activity during a turn: that group is live.
        let e = vec![user("go"), tool("a", "completed"), tool("b", "in_progress")];
        assert_eq!(groups(&e, true), [Group { start: 1, end: 3, live: true }]);
        assert_eq!(groups(&e, false), [Group { start: 1, end: 3, live: false }], "the turn ended: it folds");
        // Plans, notices, sign-in cards and the user's commands break groups; nothing to group.
        let shell = Entry::Shell(Box::new(crate::agent::shell::ShellBlock {
            id: 1,
            command: "ls".into(),
            cwd: "/".into(),
            term: Default::default(),
            running: false,
            exit: Some(Ok(Some(0))),
            open: true,
            attach: false,
            login: false,
            urls: vec![],
        }));
        let e = vec![tool("a", "completed"), shell, tool("b", "completed"), Entry::Plan(vec![]), Entry::Notice { text: "n".into(), error: false }];
        assert_eq!(groups(&e, false).len(), 2);
        assert!(groups(&[user("a"), agent("b")], true).is_empty());
        assert_eq!(group_of(&groups(&e, false), 2).map(|g| g.start), Some(2));
        assert_eq!(group_of(&groups(&e, false), 1), None);
    }

    #[test]
    fn folded_groups_keep_what_needs_the_user_visible() {
        let e = vec![
            user("go"),
            tool("a", "completed"),
            permission(Some("Allowed once")),
            tool("b", "failed"),
            permission(None),
            thought(),
            agent("so"),
            tool("c", "completed"),
        ];
        let g = groups(&e, true);
        assert_eq!(g.len(), 2);
        assert!(!g[0].live && g[1].live);
        let state = ActivityState::default();
        let rows = rows(&e, &g, &state, |_, open| if open { 1.0 } else { 0.0 });
        assert_eq!(
            rows,
            [Row::Entry(0), Row::Summary { group: g[0], open: false }, Row::Entry(3), Row::Entry(4), Row::Entry(6), Row::Entry(7),],
            "folded: the failed call and the open request stay; the live group shows everything without a summary"
        );
        // Opened by the user, or everything expanded.
        let mut state = ActivityState::default();
        state.set(1, true);
        let r = super::rows(&e, &g, &state, |_, open| if open { 1.0 } else { 0.0 });
        assert_eq!(
            r.get(1..7).unwrap(),
            [Row::Summary { group: g[0], open: true }, Row::Entry(1), Row::Entry(2), Row::Entry(3), Row::Entry(4), Row::Entry(5)]
        );
        state.set_all(true);
        assert!(g[0].open(&state) && state.toggled.is_empty());
        state.set(1, false);
        assert!(!g[0].open(&state));
        // Half way: one clipped area.
        let r = super::rows(&e, &g, &ActivityState::default(), |_, _| 0.5);
        assert_eq!(r.get(1..3).unwrap(), [Row::Summary { group: g[0], open: false }, Row::Animating { group: g[0], t: 0.5 }]);
    }

    #[test]
    fn the_summary_counts_what_the_group_did() {
        let mut a = Tool { id: "a".into(), title: "Read a".into(), kind: "read".into(), status: "completed".into(), ..Default::default() };
        a.started = Some(1_000.0);
        a.ended = Some(2_000.0);
        let mut b = Tool { id: "b".into(), title: "Run b".into(), kind: "execute".into(), status: "failed".into(), ..Default::default() };
        b.started = Some(1_500.0);
        b.ended = Some(5_200.0);
        let e = vec![Entry::Tool(a), Entry::Tool(b), edit("c", "x.py"), edit("d", "x.py"), permission(Some("Allowed once")), thought()];
        let s = summarize(&e);
        assert_eq!((s.tools, s.edits, s.approvals, s.failed, s.thoughts), (4, 2, 1, 1, 1));
        assert_eq!(s.files, ["x.py"]);
        assert_eq!(s.text(), "4 tool calls · 2 edits · 1 approval · 4.2 s · 1 failed");
        assert!(s.tooltip().contains("Edited: x.py") && s.tooltip().contains("Run b"));
        assert_eq!(summarize(&[thought()]).text(), "Thought");
        assert_eq!(summarize(&[tool("a", "completed")]).text(), "1 tool call");
        assert_eq!(duration(125_000.0), "2 min 5 s");
    }

    #[test]
    fn removing_an_entry_moves_the_toggles_after_it() {
        let mut s = ActivityState { expand_all: false, toggled: [2, 5, 9].into() };
        s.removed(5);
        assert_eq!(s.toggled, [2, 8].into());
        let back: ActivityState = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(serde_json::from_value::<ActivityState>(json!({})).unwrap(), ActivityState::default());
    }
}
