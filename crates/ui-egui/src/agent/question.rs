//! Question cards: the agent asks the user structured questions (Claude Code's structured
//! questions arrive as an ACP form elicitation) and the chat shows them as a card. Each question
//! has a header chip, its text and its options as rows with descriptions (radio buttons for one
//! choice, checkboxes for several) and an "Other…" field for an answer of one's own. Submit (⌘↵)
//! sends the answers back the way they came, Skip goes on without them; an answered card
//! collapses to "You chose: …".
//!
//! Keys while a card is open and no text field has the keyboard: ↑ / ↓ move between the rows,
//! Space or Return picks the row (or starts typing in "Other…"), 1–9 pick an option of the
//! question in focus, ⌘↵ submits.

use egui::{Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::{Map, Value, json};
use splinx_agent::{Answer, Question, QuestionOption};

use super::transcript::Entry;
use super::view::Action;
use crate::SplinxApp;
use crate::icons;
use crate::theme::{self, Tokens};

/// Where a card's questions came from, so the answer goes back the same way.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// An ACP form elicitation (its request id in the session).
    Acp(u64),
    /// The `ask_user` MCP tool (`agent.ask`), which polls `agent.askStatus` until this app time (ms).
    Tool { deadline: f64 },
    /// A card from a saved chat: nothing waits for it.
    Saved,
}

/// How far a card got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Open,
    Answered,
    Skipped,
    /// Stopped by the user (Stop) or the agent going away.
    Cancelled,
    /// The turn ended before an answer.
    Expired,
}

/// One question and what the user has chosen so far.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub question: Question,
    /// Per option: chosen.
    pub picked: Vec<bool>,
    /// The card offers an "Other…" field (the form has a field for it, or the question has no options).
    pub other_allowed: bool,
    /// "Other…" is chosen (its text is the answer, or part of it for several choices).
    pub other_on: bool,
    pub other: String,
}

impl Item {
    pub fn new(question: Question, other_allowed: bool) -> Self {
        let picked = vec![false; question.options.len()];
        let other_allowed = other_allowed || question.options.is_empty();
        Item { question, picked, other_allowed, other_on: false, other: String::new() }
    }

    /// The question has an answer: an option, or text typed in "Other…".
    pub fn answered(&self) -> bool {
        self.picked.iter().any(|p| *p) || self.typed().is_some()
    }

    /// The typed answer, when "Other…" is chosen and holds text.
    pub fn typed(&self) -> Option<&str> {
        let t = self.other.trim();
        (self.other_on && !t.is_empty()).then_some(t)
    }

    /// The chosen options' labels, then the typed answer.
    pub fn chosen(&self) -> Vec<String> {
        let mut out: Vec<String> = self.question.options.iter().zip(&self.picked).filter(|(_, p)| **p).map(|(o, _)| o.label.clone()).collect();
        if let Some(t) = self.typed() {
            out.push(t.to_string());
        }
        out
    }

    /// The header, else the question cut short: how the summary names it.
    fn name(&self) -> String {
        match self.question.header.as_deref().filter(|h| !h.trim().is_empty()) {
            Some(h) => h.trim().to_string(),
            None => short(&self.question.text, 40),
        }
    }
}

/// A row of a card the keyboard moves through: an option of question `q`, or its "Other…" field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Option(usize, usize),
    Other(usize),
}

/// A key the card handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKey {
    Up,
    Down,
    /// Space or Return.
    Select,
    /// 1–9: that option of the question in focus.
    Digit(usize),
    /// ⌘↵.
    Submit,
}

/// What a click or a key in a card asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum CardAction {
    Pick(usize, usize),
    Other(usize),
    Text(usize, String),
    Focus(usize),
    Submit,
    Skip,
}

/// A card of questions in the chat.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// The panel's own id for it (`agent.answer {id}`).
    pub id: u64,
    pub source: Source,
    /// What the questions are about (empty when the only question says it).
    pub message: String,
    pub items: Vec<Item>,
    /// The row in keyboard focus ([`Card::rows`]).
    pub focus: usize,
    /// The keyboard has been used on the card: the focused row shows a ring.
    pub keyed: bool,
    /// Give question `q`'s "Other…" field the keyboard next frame.
    pub edit: Option<usize>,
    pub state: State,
    /// What the collapsed card says once it is answered (or why it isn't).
    pub summary: Option<String>,
}

impl Card {
    pub fn new(id: u64, source: Source, message: String, questions: Vec<Question>) -> Self {
        let acp = matches!(source, Source::Acp(_));
        let items = questions
            .into_iter()
            .map(|q| {
                let other = !acp || q.other_key.is_some();
                Item::new(q, other)
            })
            .collect();
        Card { id, source, message, items, focus: 0, keyed: false, edit: None, state: State::Open, summary: None }
    }

    pub fn is_open(&self) -> bool {
        self.state == State::Open
    }

    /// The rows in order: each question's options, then its "Other…" field.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = vec![];
        for (q, item) in self.items.iter().enumerate() {
            rows.extend((0..item.question.options.len()).map(|o| Row::Option(q, o)));
            if item.other_allowed {
                rows.push(Row::Other(q));
            }
        }
        rows
    }

    /// The question the focused row belongs to.
    pub fn focused_question(&self) -> usize {
        match self.rows().get(self.focus) {
            Some(Row::Option(q, _) | Row::Other(q)) => *q,
            None => 0,
        }
    }

    /// Choose option `o` of question `q` (one choice: instead of the others; several: on or off).
    pub fn pick(&mut self, q: usize, o: usize) {
        let Some(item) = self.items.get_mut(q) else { return };
        if o >= item.picked.len() {
            return;
        }
        if item.question.multi {
            item.picked[o] = !item.picked[o];
        } else {
            item.picked.iter_mut().enumerate().for_each(|(k, p)| *p = k == o);
            item.other_on = false;
        }
        if let Some(row) = self.rows().iter().position(|r| *r == Row::Option(q, o)) {
            self.focus = row;
        }
    }

    /// Choose "Other…" of question `q` and type in it.
    pub fn choose_other(&mut self, q: usize) {
        let Some(item) = self.items.get_mut(q).filter(|i| i.other_allowed) else { return };
        if item.question.multi {
            item.other_on = !item.other_on || item.other.trim().is_empty();
        } else {
            item.picked.iter_mut().for_each(|p| *p = false);
            item.other_on = true;
        }
        self.edit = Some(q);
        if let Some(row) = self.rows().iter().position(|r| *r == Row::Other(q)) {
            self.focus = row;
        }
    }

    /// The text of question `q`'s "Other…" field changed: typing chooses it.
    pub fn set_other(&mut self, q: usize, text: String) {
        let Some(item) = self.items.get_mut(q).filter(|i| i.other_allowed) else { return };
        let typed = !text.trim().is_empty();
        item.other = text;
        if typed && !item.other_on {
            item.other_on = true;
            if !item.question.multi {
                item.picked.iter_mut().for_each(|p| *p = false);
            }
        }
    }

    /// Something is answered: Submit is possible.
    pub fn can_submit(&self) -> bool {
        self.is_open() && self.items.iter().any(Item::answered)
    }

    /// Handle a key; `Some(Submit)` when the answers should go.
    pub fn key(&mut self, key: CardKey) -> Option<CardAction> {
        if !self.is_open() {
            return None;
        }
        let rows = self.rows();
        self.keyed = true;
        match key {
            CardKey::Up => self.focus = self.focus.saturating_sub(1),
            CardKey::Down => self.focus = (self.focus + 1).min(rows.len().saturating_sub(1)),
            CardKey::Select => match rows.get(self.focus) {
                Some(Row::Option(q, o)) => self.pick(*q, *o),
                Some(Row::Other(q)) => self.choose_other(*q),
                None => {}
            },
            CardKey::Digit(n) => {
                let q = self.focused_question();
                if n >= 1 {
                    self.pick(q, n - 1);
                }
            }
            CardKey::Submit => return self.can_submit().then_some(CardAction::Submit),
        }
        None
    }

    /// Apply a click or a key's effect (Submit and Skip are commands: `agent.answer`).
    pub fn apply(&mut self, a: &CardAction) {
        if !self.is_open() {
            return;
        }
        match a {
            CardAction::Pick(q, o) => self.pick(*q, *o),
            CardAction::Other(q) => self.choose_other(*q),
            CardAction::Text(q, text) => self.set_other(*q, text.clone()),
            CardAction::Focus(row) => self.focus = (*row).min(self.rows().len().saturating_sub(1)),
            CardAction::Submit | CardAction::Skip => {}
        }
    }

    /// Set the answers from `agent.answer`'s `answers`: `{question: answer}`, the question named by
    /// its index (`"0"`), header or text; an answer is a label (or a list of them for several
    /// choices); text that isn't a label is the "Other…" answer.
    pub fn set_answers(&mut self, answers: &Value) -> Result<(), String> {
        let map = answers.as_object().ok_or("answers must be an object: {question: answer}")?;
        for (name, value) in map {
            let q = self.find(name).ok_or_else(|| format!("{name} is not a question of this card"))?;
            let given: Vec<String> = match value {
                Value::String(s) => vec![s.clone()],
                Value::Array(a) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                _ => return Err(format!("the answer to {name} must be a label, a list of labels or text")),
            };
            let item = &mut self.items[q];
            item.picked.iter_mut().for_each(|p| *p = false);
            item.other_on = false;
            item.other.clear();
            for text in given {
                let found = item.question.options.iter().position(|o| same_label(&o.label, &text));
                match found {
                    Some(o) if item.question.multi || !item.picked.iter().any(|p| *p) => item.picked[o] = true,
                    Some(_) => return Err(format!("{name} takes one answer")),
                    None if item.other_allowed => {
                        if !item.other.is_empty() {
                            item.other.push_str(", ");
                        }
                        item.other.push_str(&text);
                        item.other_on = true;
                    }
                    None => return Err(format!("{text} is not an option of {name}")),
                }
            }
            if !item.question.multi && item.other_on {
                item.picked.iter_mut().for_each(|p| *p = false);
            }
        }
        Ok(())
    }

    fn find(&self, name: &str) -> Option<usize> {
        let n = name.trim();
        if let Ok(i) = n.parse::<usize>() {
            return (i < self.items.len()).then_some(i);
        }
        self.items
            .iter()
            .position(|it| it.question.header.as_deref().is_some_and(|h| h.trim().eq_ignore_ascii_case(n)) || it.question.text.trim() == n)
    }

    /// The form's fields for an ACP answer: a question's key → its option's value (a list for
    /// several choices); its other key → the typed answer.
    pub fn fields(&self) -> Map<String, Value> {
        let mut out = Map::new();
        for item in &self.items {
            let q = &item.question;
            let values: Vec<Value> = q.options.iter().zip(&item.picked).filter(|(_, p)| **p).map(|(o, _)| o.value.clone()).collect();
            if q.options.is_empty() {
                if let Some(t) = item.typed() {
                    let v = match q.text_kind.as_str() {
                        "integer" => t.parse::<i64>().map(Value::from).ok(),
                        "number" => t.parse::<f64>().ok().filter(|x| x.is_finite()).map(Value::from),
                        _ => Some(Value::from(t)),
                    };
                    if let Some(v) = v {
                        out.insert(q.key.clone(), v);
                    }
                }
                continue;
            }
            if q.multi {
                if !values.is_empty() {
                    out.insert(q.key.clone(), Value::Array(values));
                }
            } else if let Some(v) = values.into_iter().next() {
                out.insert(q.key.clone(), v);
            }
            if let (Some(k), Some(t)) = (&q.other_key, item.typed()) {
                out.insert(k.clone(), Value::from(t));
            }
        }
        out
    }

    /// The answers as a sentence: `Style: Chalkboard · Extras: Labels, Formula`.
    pub fn summary_text(&self) -> String {
        let parts: Vec<String> = self
            .items
            .iter()
            .filter(|i| i.answered())
            .map(|i| if self.items.len() == 1 { i.chosen().join(", ") } else { format!("{}: {}", i.name(), i.chosen().join(", ")) })
            .collect();
        parts.join(" · ")
    }

    /// Close the card as answered, skipped or void; the collapsed card says so.
    pub fn finish(&mut self, state: State) {
        self.summary = Some(match state {
            State::Answered => self.summary_text(),
            State::Skipped => "Skipped".into(),
            State::Cancelled => "Cancelled".into(),
            State::Expired => "Not needed any more".into(),
            State::Open => return,
        });
        self.state = state;
        self.edit = None;
    }

    /// The card for `agent.status`.
    pub fn to_json(&self) -> Value {
        json!({
            "kind": "question",
            "id": self.id,
            "state": state_id(self.state),
            "message": self.message,
            "questions": self.items.iter().map(|i| json!({
                "header": i.question.header,
                "question": i.question.text,
                "multiSelect": i.question.multi,
                "options": i.question.options.iter().map(|o| json!({"label": o.label, "description": o.description})).collect::<Vec<_>>(),
                "other": i.other_allowed,
                "chosen": i.chosen(),
            })).collect::<Vec<_>>(),
            "answer": self.summary,
        })
    }
}

pub fn state_id(s: State) -> &'static str {
    match s {
        State::Open => "open",
        State::Answered => "answered",
        State::Skipped => "skipped",
        State::Cancelled => "cancelled",
        State::Expired => "expired",
    }
}

/// Labels compared loosely: case, spaces and a trailing "(Recommended)" don't matter.
fn same_label(label: &str, given: &str) -> bool {
    let norm = |s: &str| {
        let s = s.trim().to_lowercase();
        s.strip_suffix("(recommended)").map(|r| r.trim_end().to_string()).unwrap_or(s)
    };
    norm(label) == norm(given)
}

/// `s` on one line, at most `max` characters.
fn short(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    if line.chars().count() > max { format!("{}…", line.chars().take(max - 1).collect::<String>()) } else { line.to_string() }
}

/// The open card the keyboard drives: the newest.
pub fn open_card(entries: &mut [Entry]) -> Option<&mut Card> {
    entries.iter_mut().rev().find_map(|e| match e {
        Entry::Question(c) if c.is_open() => Some(c.as_mut()),
        _ => None,
    })
}

/// Close every open card (`state`: why).
pub fn close_open(entries: &mut [Entry], state: State) {
    for e in entries {
        if let Entry::Question(c) = e
            && c.is_open()
        {
            c.finish(state);
        }
    }
}

/// `agent.answer {id?, answers?, skip?}`: submit (or skip) a card's answers.
pub fn answer_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let want = p.get("id").and_then(Value::as_u64);
    let skip = p.get("skip").and_then(Value::as_bool).unwrap_or(false);
    let card = app
        .agent
        .entries
        .iter_mut()
        .rev()
        .find_map(|e| match e {
            Entry::Question(c) if c.is_open() && want.is_none_or(|id| id == c.id) => Some(c.as_mut()),
            _ => None,
        })
        .ok_or_else(|| match want {
            Some(id) => format!("No open question card {id}"),
            None => "No open question card".to_string(),
        })?;
    if let Some(a) = p.get("answers").filter(|a| !a.is_null()) {
        card.set_answers(a)?;
    }
    let answer = if skip {
        card.finish(State::Skipped);
        Answer::Decline
    } else {
        if !card.can_submit() {
            return Err("Choose an option or type an answer first (or skip)".into());
        }
        let fields = card.fields();
        card.finish(State::Answered);
        Answer::Accept(fields)
    };
    let (id, summary, source) = (card.id, card.summary.clone(), card.source.clone());
    app.agent.focus_input = true;
    if let Source::Acp(request) = source {
        super::session::command(app, splinx_agent::Command::Answer { request, answer })?;
    }
    Ok(json!({"id": id, "answer": summary}))
}

/// Questions an `ask_user` card holds, at most (like Claude Code).
pub const MAX_ASKED: usize = 4;
/// Options of one asked question, at most.
const MAX_ASKED_OPTIONS: usize = 6;

/// `agent.ask {questions: [{header?, question, options: [{label, description?}], multiSelect?}], timeout?}`:
/// show a card for the `ask_user` MCP tool → `{id}`; `agent.askStatus {id}` reads it.
pub fn ask_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let list = p
        .get("questions")
        .and_then(Value::as_array)
        .ok_or("questions must be a list of {header, question, options: [{label, description}], multiSelect}")?;
    if list.is_empty() || list.len() > MAX_ASKED {
        return Err(format!("ask 1 to {MAX_ASKED} questions at a time ({} given)", list.len()));
    }
    let text = |v: &Value, k: &str, max: usize| -> Option<String> {
        v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(max).collect())
    };
    let mut questions = vec![];
    for (n, q) in list.iter().enumerate() {
        let question = text(q, "question", 600).ok_or_else(|| format!("question {} has no `question` text", n + 1))?;
        let opts = q.get("options").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        if opts.len() > MAX_ASKED_OPTIONS {
            return Err(format!("question {} has {} options: give 2–4", n + 1, opts.len()));
        }
        let mut options: Vec<QuestionOption> = vec![];
        for o in opts {
            let label = match o {
                Value::String(s) if !s.trim().is_empty() => s.trim().chars().take(160).collect(),
                _ => text(o, "label", 160).ok_or_else(|| format!("an option of question {} has no label", n + 1))?,
            };
            if options.iter().any(|x| x.label == label) {
                return Err(format!("question {} lists {label} twice", n + 1));
            }
            options.push(QuestionOption { value: Value::String(label.clone()), label, description: text(o, "description", 400) });
        }
        questions.push(Question {
            key: format!("question_{n}"),
            header: text(q, "header", 40),
            text: question,
            options,
            multi: q.get("multiSelect").and_then(Value::as_bool).unwrap_or(false),
            other_key: None,
            text_kind: "string".into(),
        });
    }
    let timeout = p.get("timeout").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0).unwrap_or(600.0).min(3600.0);
    let deadline = crate::now_ms() + timeout * 1000.0;
    app.ui.agent.open = true;
    let id = app.agent.ask(Source::Tool { deadline }, String::new(), questions);
    Ok(json!({"id": id}))
}

/// `agent.askStatus {id}` → `{state: open|answered|skipped|cancelled|expired, answers?, summary?}`
/// (a card that is gone, e.g. after New Chat, is cancelled; one past its time expires).
pub fn ask_status_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let id = p.get("id").and_then(Value::as_u64).ok_or("id must be a number")?;
    let now = crate::now_ms();
    let Some(card) = find_card(&mut app.agent.entries, id) else { return Ok(json!({"state": "cancelled"})) };
    if let Source::Tool { deadline } = card.source
        && card.is_open()
        && now > deadline
    {
        card.finish(State::Expired);
    }
    let mut out = json!({"state": state_id(card.state)});
    if card.state == State::Answered {
        out["answers"] = json!(
            card.items
                .iter()
                .filter(|i| i.answered())
                .map(|i| json!({
                    "header": i.question.header,
                    "question": i.question.text,
                    "answer": i.chosen().join(", "),
                    "selected": i.question.options.iter().zip(&i.picked).filter(|(_, p)| **p).map(|(o, _)| o.label.clone()).collect::<Vec<_>>(),
                    "other": i.typed(),
                }))
                .collect::<Vec<_>>()
        );
        out["summary"] = json!(card.summary);
    }
    Ok(out)
}

fn find_card(entries: &mut [Entry], id: u64) -> Option<&mut Card> {
    entries.iter_mut().find_map(|e| match e {
        Entry::Question(c) if c.id == id => Some(c.as_mut()),
        _ => None,
    })
}

/// Give the open card its keys (before the canvas's shortcuts see them: the arrows would nudge
/// the selection, the digits switch tools). Nothing while a text field has the keyboard.
pub fn take_keys(app: &mut SplinxApp, ctx: &egui::Context) {
    if !super::panel_shown(app) || ctx.egui_wants_keyboard_input() || ctx.memory(|m| m.focused().is_some()) {
        return;
    }
    let Some(card) = open_card(&mut app.agent.entries) else { return };
    let mut submit = None;
    for k in keys(ctx) {
        if card.key(k).is_some() {
            submit = Some(card.id);
        }
    }
    if let Some(id) = submit {
        crate::menus::invoke(app, "agent.answer", json!({"id": id}));
    }
}

/// The keys a card handles, taken from this frame's input.
fn keys(ctx: &egui::Context) -> Vec<CardKey> {
    ctx.input_mut(|i| {
        let mut out = vec![];
        if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter) {
            out.push(CardKey::Submit);
        }
        for (key, k) in [(egui::Key::ArrowUp, CardKey::Up), (egui::Key::ArrowDown, CardKey::Down)] {
            if i.consume_key(egui::Modifiers::NONE, key) {
                out.push(k);
            }
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Space) || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
            out.push(CardKey::Select);
        }
        let digits = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
            egui::Key::Num6,
            egui::Key::Num7,
            egui::Key::Num8,
            egui::Key::Num9,
        ];
        for (n, key) in digits.into_iter().enumerate() {
            if i.consume_key(egui::Modifiers::NONE, key) {
                out.push(CardKey::Digit(n + 1));
            }
        }
        out
    })
}

/// The id of question `q`'s "Other…" field in card `card`.
fn other_id(card: u64, q: usize) -> egui::Id {
    egui::Id::new(("agent-question-other", card, q))
}

/// Draw card `card` (entry `i`).
pub fn draw(ui: &mut Ui, i: usize, card: &Card, actions: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let open = card.is_open();
    let border = if open { t.accent } else { t.divider };
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                question_mark(ui, r, if open { t.accent } else { t.text_dim });
                let title = if open {
                    if card.items.len() > 1 {
                        format!("{} {}", card.items.len(), tl!("questions for you"))
                    } else {
                        tl!("A question for you").to_string()
                    }
                } else {
                    tl!("Question").to_string()
                };
                ui.label(RichText::new(title).font(theme::semibold(12.5)).color(t.text_strong));
            });
            if !open {
                collapsed(ui, card, &t);
                return;
            }
            if !card.message.trim().is_empty() {
                ui.add(egui::Label::new(RichText::new(&card.message).size(12.0).color(t.text_dim)).wrap());
            }
            let rows = card.rows();
            for (q, item) in card.items.iter().enumerate() {
                if q > 0 {
                    ui.add_space(4.0);
                }
                if let Some(h) = item.question.header.as_deref().filter(|h| !h.trim().is_empty()) {
                    header_chip(ui, h, &t);
                }
                if !item.question.text.trim().is_empty() {
                    ui.add(egui::Label::new(RichText::new(&item.question.text).font(theme::semibold(13.0)).color(t.text_strong)).wrap());
                }
                if item.question.multi {
                    ui.label(RichText::new(tl!("Choose any")).size(11.0).color(t.text_dim));
                }
                for (o, opt) in item.question.options.iter().enumerate() {
                    let row = rows.iter().position(|r| *r == Row::Option(q, o));
                    let focused = card.keyed && row == Some(card.focus);
                    let resp = option_row(ui, &opt.label, opt.description.as_deref(), item.question.multi, item.picked[o], focused, &t);
                    if resp.clicked() {
                        actions.push(Action::Question(i, CardAction::Pick(q, o)));
                    }
                }
                if item.other_allowed {
                    let row = rows.iter().position(|r| *r == Row::Other(q));
                    other_row(ui, i, card, q, item, card.keyed && row == Some(card.focus), actions, &t);
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if button(ui, tl!("Skip"), false, true).on_hover_text(tl!("Go on without answering")).clicked() {
                    actions.push(Action::Question(i, CardAction::Skip));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can = card.can_submit();
                    let label = format!("{}  ⌘↵", tl!("Submit"));
                    if button(ui, &label, true, can).clicked() && can {
                        actions.push(Action::Question(i, CardAction::Submit));
                    }
                });
            });
        });
}

/// An answered (or void) card: its questions and "You chose: …".
fn collapsed(ui: &mut Ui, card: &Card, t: &Tokens) {
    let asked: Vec<String> =
        card.items.iter().map(|i| if i.question.text.trim().is_empty() { i.name() } else { short(&i.question.text, 90) }).collect();
    for q in asked.iter().take(4) {
        ui.add(egui::Label::new(RichText::new(q).size(12.0).color(t.text)).wrap());
    }
    let summary = card.summary.clone().unwrap_or_default();
    let answered = card.state == State::Answered;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
        icons::paint(ui, if answered { "check" } else { "x" }, r, if answered { t.diff_added } else { t.text_dim });
        let text = if answered { format!("{} {summary}", tl!("You chose:")) } else { summary };
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(t.text_dim)).wrap());
    });
}

/// A "?" in a circle (the card's mark).
fn question_mark(ui: &Ui, r: Rect, color: Color32) {
    ui.painter().circle_stroke(r.center(), 7.0, Stroke::new(1.4, color));
    ui.painter().text(r.center() + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "?", theme::semibold(10.5), color);
}

/// The small upper-case chip over a question.
fn header_chip(ui: &mut Ui, text: &str, t: &Tokens) {
    let g = ui.painter().layout_no_wrap(short(text, 24).to_uppercase(), theme::semibold(10.0), t.accent);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 18.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(5), t.tool_active);
    ui.painter().galley(r.center() - g.size() / 2.0, g, t.accent);
}

/// An option: a radio button or a checkbox, its label and its description; the whole row clicks.
fn option_row(ui: &mut Ui, label: &str, desc: Option<&str>, multi: bool, on: bool, focused: bool, t: &Tokens) -> egui::Response {
    let w = ui.available_width();
    let text_w = (w - 38.0).max(40.0);
    let lg = ui.painter().layout(label.to_string(), theme::semibold(12.5), t.text_strong, text_w);
    let dg = desc.filter(|d| !d.trim().is_empty()).map(|d| ui.painter().layout(d.to_string(), egui::FontId::proportional(11.5), t.text_dim, text_w));
    let h = 12.0 + lg.size().y + dg.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, h.max(30.0)), Sense::click());
    let fill = if on {
        t.tool_active
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, CornerRadius::same(7), fill);
    let stroke = if focused { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, if on { t.accent } else { t.divider }) };
    ui.painter().rect_stroke(r, CornerRadius::same(7), stroke, StrokeKind::Inside);
    let mark = egui::pos2(r.left() + 17.0, r.top() + 6.0 + lg.size().y / 2.0);
    paint_mark(ui, mark, multi, on, t);
    let x = r.left() + 32.0;
    let lh = lg.size().y;
    ui.painter().galley(egui::pos2(x, r.top() + 6.0), lg, t.text_strong);
    if let Some(g) = dg {
        ui.painter().galley(egui::pos2(x, r.top() + 8.0 + lh), g, t.text_dim);
    }
    resp
}

/// A radio button (one choice) or a checkbox (several), on or off.
fn paint_mark(ui: &Ui, c: egui::Pos2, multi: bool, on: bool, t: &Tokens) {
    if multi {
        let r = Rect::from_center_size(c, vec2(13.0, 13.0));
        if on {
            ui.painter().rect_filled(r, CornerRadius::same(3), t.accent);
            icons::paint(ui, "check", r.shrink(1.5), Color32::WHITE);
        } else {
            ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(1.3, t.text_dim), StrokeKind::Inside);
        }
    } else if on {
        ui.painter().circle_filled(c, 6.5, t.accent);
        ui.painter().circle_filled(c, 2.6, Color32::WHITE);
    } else {
        ui.painter().circle_stroke(c, 6.0, Stroke::new(1.3, t.text_dim));
    }
}

/// The "Other…" row: a mark and a text field; typing chooses it, ⌘↵ in it submits.
#[allow(clippy::too_many_arguments)]
fn other_row(ui: &mut Ui, i: usize, card: &Card, q: usize, item: &Item, focused: bool, actions: &mut Vec<Action>, t: &Tokens) {
    let id = other_id(card.id, q);
    let border = if focused || item.other_on { t.accent } else { t.divider };
    egui::Frame::NONE
        .fill(if item.other_on { t.tool_active } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(if focused { 1.5 } else { 1.0 }, border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin { left: 8, right: 8, top: 4, bottom: 4 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::click());
                paint_mark(ui, r.center(), item.question.multi, item.other_on, t);
                if resp.clicked() {
                    actions.push(Action::Question(i, CardAction::Other(q)));
                }
                let mut text = item.other.clone();
                let hint = if item.question.options.is_empty() { tl!("Type your answer…") } else { tl!("Other…") };
                let edit = egui::TextEdit::singleline(&mut text)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::proportional(12.5))
                    .text_color(t.text_strong)
                    .hint_text(RichText::new(hint).color(t.text_disabled));
                let r = ui.add(edit);
                if card.edit == Some(q) {
                    r.request_focus();
                }
                if r.has_focus() && ui.input_mut(|inp| inp.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
                    actions.push(Action::Question(i, CardAction::Submit));
                }
                if r.changed() {
                    actions.push(Action::Question(i, CardAction::Text(q, text)));
                }
                if r.gained_focus()
                    && let Some(row) = card.rows().iter().position(|x| *x == Row::Other(q))
                {
                    actions.push(Action::Question(i, CardAction::Focus(row)));
                }
            });
        });
}

/// A rounded button: Submit (accent) or Skip.
fn button(ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(12.0), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
    let (fill, fg) = match (primary, enabled) {
        (true, true) => (if resp.hovered() { t.accent } else { t.accent_strong }, Color32::WHITE),
        (true, false) => (t.button, t.text_disabled),
        _ => (if resp.hovered() { t.hover } else { t.button }, t.text_strong),
    };
    ui.painter().rect_filled(rect, CornerRadius::same(13), fill);
    if !primary || !enabled {
        ui.painter().rect_stroke(rect, CornerRadius::same(13), Stroke::new(1.0, t.button_border), StrokeKind::Inside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(key: &str, header: &str, labels: &[&str], multi: bool, other: bool) -> Question {
        Question {
            key: key.into(),
            header: Some(header.into()),
            text: format!("{header}?"),
            options: labels.iter().map(|l| QuestionOption { value: json!(l), label: l.to_string(), description: None }).collect(),
            multi,
            other_key: other.then(|| format!("{key}_custom")),
            text_kind: "string".into(),
        }
    }

    fn card() -> Card {
        Card::new(
            7,
            Source::Acp(3),
            String::new(),
            vec![
                q("question_0", "Style", &["Clean (Recommended)", "Chalk"], false, true),
                q("question_1", "Extras", &["Labels", "Proof"], true, true),
            ],
        )
    }

    #[test]
    fn one_choice_replaces_the_other_and_several_toggle() {
        let mut c = card();
        assert!(!c.can_submit());
        c.pick(0, 0);
        c.pick(0, 1);
        assert_eq!(c.items[0].picked, [false, true]);
        c.pick(1, 0);
        c.pick(1, 1);
        c.pick(1, 0);
        assert_eq!(c.items[1].picked, [false, true]);
        assert!(c.can_submit());
        let f = c.fields();
        assert_eq!(Value::Object(f), json!({"question_0": "Chalk", "question_1": ["Proof"]}));
        assert_eq!(c.summary_text(), "Style: Chalk · Extras: Proof");
    }

    #[test]
    fn other_is_a_choice_of_its_own() {
        let mut c = card();
        c.pick(0, 0);
        c.set_other(0, "Blueprint".into());
        assert_eq!(c.items[0].picked, [false, false], "typing replaces the one choice");
        c.set_other(1, "a right angle".into());
        c.pick(1, 0);
        assert_eq!(
            Value::Object(c.fields()),
            json!({"question_0_custom": "Blueprint", "question_1": ["Labels"], "question_1_custom": "a right angle"})
        );
        assert_eq!(c.summary_text(), "Style: Blueprint · Extras: Labels, a right angle");
        c.pick(0, 1);
        assert!(!c.items[0].other_on, "an option replaces the typed answer");
        assert_eq!(c.fields().get("question_0_custom"), None);
        // Without a field for it the card has no "Other…" (a form without one).
        let plain = Card::new(1, Source::Acp(1), String::new(), vec![q("k", "K", &["a", "b"], false, false)]);
        assert_eq!(plain.rows().len(), 2);
    }

    #[test]
    fn the_keyboard_moves_picks_and_submits() {
        let mut c = card();
        assert_eq!(c.rows().len(), 6, "two options and Other, twice");
        assert_eq!(c.key(CardKey::Submit), None, "nothing chosen yet");
        c.key(CardKey::Down);
        c.key(CardKey::Select);
        assert_eq!(c.items[0].picked, [false, true]);
        c.key(CardKey::Down);
        c.key(CardKey::Select);
        assert_eq!(c.edit, Some(0), "Return on Other… starts typing there");
        assert!(c.items[0].other_on);
        for _ in 0..10 {
            c.key(CardKey::Down);
        }
        assert_eq!(c.focus, 5, "stays on the last row");
        c.key(CardKey::Digit(1));
        c.key(CardKey::Digit(2));
        assert_eq!(c.items[1].picked, [true, true], "digits pick in the focused question");
        c.key(CardKey::Up);
        c.key(CardKey::Up);
        c.key(CardKey::Up);
        c.key(CardKey::Select);
        assert_eq!(c.items[0].picked, [false, true]);
        assert_eq!(c.key(CardKey::Submit), Some(CardAction::Submit));
        c.finish(State::Answered);
        assert_eq!(c.summary.as_deref(), Some("Style: Chalk · Extras: Labels, Proof"));
        assert_eq!(c.key(CardKey::Down), None, "an answered card takes no keys");
    }

    #[test]
    fn tool_cards_always_offer_other() {
        let c = Card::new(1, Source::Tool { deadline: 0.0 }, String::new(), vec![q("question_0", "K", &["a", "b"], false, false)]);
        assert!(c.items[0].other_allowed);
    }

    #[test]
    fn answers_by_name_and_skipping() {
        let mut c = card();
        c.set_answers(&json!({"Style": "clean", "1": ["Proof", "a triangle"]})).unwrap();
        assert_eq!(c.items[0].picked, [true, false], "labels match loosely, (Recommended) aside");
        assert_eq!(c.items[1].chosen(), ["Proof", "a triangle"]);
        assert!(c.set_answers(&json!({"Nope": "x"})).is_err());
        assert!(c.set_answers(&json!({"Style": ["Clean", "Chalk"]})).is_err(), "one answer only");
        c.finish(State::Skipped);
        assert_eq!(c.summary.as_deref(), Some("Skipped"));
        assert_eq!(c.to_json()["state"], "skipped");
    }
}
