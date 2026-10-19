//! The protocol's types → this crate's (capped: the agent's messages are untrusted input).

use agent_client_protocol::schema::v1::{
    ContentBlock, PermissionOption as AcpPermissionOption, PermissionOptionKind, PlanEntryPriority, PlanEntryStatus, SessionConfigKind,
    SessionConfigOption, SessionConfigOptionCategory, SessionConfigSelectOptions, SessionMode, SessionUpdate, StopReason, ToolCall as AcpToolCall,
    ToolCallContent, ToolCallLocation, ToolCallStatus, ToolCallUpdate, ToolKind,
};

use crate::{
    Answer, AuthKind, AuthMethod, AuthStatus, Event, Mode, PermissionOption, PlanEntry, Question, QuestionOption, SessionOption, ToolCall,
    ToolContent, ToolUpdate,
};

/// Characters kept of one text (a chunk, a tool's output, a file in a diff).
pub const MAX_TEXT: usize = 1_000_000;
/// Items kept of one list (plan entries, tool contents, options).
pub const MAX_ITEMS: usize = 500;

fn cap(mut s: String) -> String {
    if s.len() > MAX_TEXT {
        let mut end = MAX_TEXT;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s.push('…');
    }
    s
}

/// The text of a content block (a link for resources, a note for media).
pub fn text_of(block: ContentBlock) -> String {
    match block {
        ContentBlock::Text(t) => cap(t.text),
        ContentBlock::ResourceLink(l) => format!("[{}]({})", l.name, l.uri),
        ContentBlock::Resource(_) => "[resource]".into(),
        ContentBlock::Image(_) => "[image]".into(),
        ContentBlock::Audio(_) => "[audio]".into(),
        _ => String::new(),
    }
}

/// A short string from the agent (labels, emails): capped.
fn short(s: &str) -> String {
    s.chars().take(200).collect()
}

/// An `authMethods` entry.
pub fn auth_method(m: &agent_client_protocol::schema::v1::AuthMethod) -> AuthMethod {
    use agent_client_protocol::schema::v1::AuthMethod as Acp;
    let kind = match m {
        Acp::Terminal(t) => AuthKind::Terminal {
            args: t.args.iter().take(MAX_ITEMS).cloned().collect(),
            env: t.env.iter().take(MAX_ITEMS).map(|(k, v)| (k.clone(), v.clone())).collect(),
        },
        _ => AuthKind::Agent,
    };
    AuthMethod { id: short(&m.id().0), name: short(m.name()), description: m.description().map(short), kind }
}

/// The payload of `_auth/status_update` (`{authStatus: {kind, label, detail?, account?: {email?}}}`).
pub fn auth_status(params: &serde_json::Value) -> Option<AuthStatus> {
    let s = params.get("authStatus")?;
    let kind = s.get("kind")?.as_str()?;
    let text = |v: Option<&serde_json::Value>| v.and_then(serde_json::Value::as_str).filter(|t| !t.trim().is_empty()).map(short);
    Some(AuthStatus {
        kind: short(kind),
        label: text(s.get("label")).unwrap_or_default(),
        email: text(s.get("account").and_then(|a| a.get("email"))),
        detail: text(s.get("detail")),
    })
}

pub fn update(u: SessionUpdate) -> Vec<Event> {
    let e = match u {
        SessionUpdate::AgentMessageChunk(c) => Event::AgentText(text_of(c.content)),
        SessionUpdate::AgentThoughtChunk(c) => Event::Thought(text_of(c.content)),
        SessionUpdate::UserMessageChunk(c) => Event::UserText(text_of(c.content)),
        SessionUpdate::ToolCall(c) => Event::ToolCall(tool_call(c)),
        SessionUpdate::ToolCallUpdate(u) => Event::ToolUpdate(tool_update(u)),
        SessionUpdate::Plan(p) => Event::Plan(
            p.entries
                .into_iter()
                .take(MAX_ITEMS)
                .map(|e| PlanEntry { content: cap(e.content), priority: priority(&e.priority).into(), status: plan_status(&e.status).into() })
                .collect(),
        ),
        SessionUpdate::AvailableCommandsUpdate(c) => {
            Event::Commands(c.available_commands.into_iter().take(MAX_ITEMS).map(|c| (cap(c.name), cap(c.description))).collect())
        }
        SessionUpdate::CurrentModeUpdate(m) => Event::Mode(m.current_mode_id.to_string()),
        SessionUpdate::ConfigOptionUpdate(o) => Event::Options(o.config_options.into_iter().take(MAX_ITEMS).filter_map(option).collect()),
        SessionUpdate::UsageUpdate(u) => Event::Usage { used: u.used, size: u.size },
        _ => return vec![],
    };
    vec![e]
}

pub fn kind(k: &ToolKind) -> &'static str {
    match k {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::Search => "search",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Fetch => "fetch",
        ToolKind::SwitchMode => "switch_mode",
        _ => "other",
    }
}

pub fn status(s: &ToolCallStatus) -> &'static str {
    match s {
        ToolCallStatus::Pending => "pending",
        ToolCallStatus::InProgress => "in_progress",
        ToolCallStatus::Completed => "completed",
        ToolCallStatus::Failed => "failed",
        _ => "pending",
    }
}

fn priority(p: &PlanEntryPriority) -> &'static str {
    match p {
        PlanEntryPriority::High => "high",
        PlanEntryPriority::Low => "low",
        _ => "medium",
    }
}

fn plan_status(s: &PlanEntryStatus) -> &'static str {
    match s {
        PlanEntryStatus::InProgress => "in_progress",
        PlanEntryStatus::Completed => "completed",
        _ => "pending",
    }
}

fn content(items: Vec<ToolCallContent>) -> Vec<ToolContent> {
    items
        .into_iter()
        .take(MAX_ITEMS)
        .filter_map(|c| match c {
            ToolCallContent::Content(c) => Some(ToolContent::Text(text_of(c.content))),
            ToolCallContent::Diff(d) => {
                Some(ToolContent::Diff { path: d.path.to_string_lossy().into_owned(), old: d.old_text.map(cap), new: cap(d.new_text) })
            }
            ToolCallContent::Terminal(t) => Some(ToolContent::Terminal(t.terminal_id.to_string())),
            _ => None,
        })
        .collect()
}

fn locations(items: Vec<ToolCallLocation>) -> Vec<String> {
    items
        .into_iter()
        .take(MAX_ITEMS)
        .map(|l| match l.line {
            Some(n) => format!("{}:{n}", l.path.display()),
            None => l.path.display().to_string(),
        })
        .collect()
}

pub fn tool_call(c: AcpToolCall) -> ToolCall {
    ToolCall {
        id: c.tool_call_id.to_string(),
        title: cap(c.title),
        name: c.name.map(cap),
        kind: kind(&c.kind).into(),
        status: status(&c.status).into(),
        content: content(c.content),
        locations: locations(c.locations),
        raw_input: c.raw_input,
        raw_output: c.raw_output,
    }
}

pub fn tool_update(u: ToolCallUpdate) -> ToolUpdate {
    let f = u.fields;
    ToolUpdate {
        id: u.tool_call_id.to_string(),
        title: f.title.map(cap),
        name: f.name.map(cap),
        kind: f.kind.as_ref().map(|k| kind(k).to_string()),
        status: f.status.as_ref().map(|s| status(s).to_string()),
        content: f.content.map(content),
        locations: f.locations.map(locations),
        raw_input: f.raw_input,
        raw_output: f.raw_output,
    }
}

pub fn permission_option(o: &AcpPermissionOption) -> PermissionOption {
    let kind = match o.kind {
        PermissionOptionKind::AllowOnce => "allow_once",
        PermissionOptionKind::AllowAlways => "allow_always",
        PermissionOptionKind::RejectOnce => "reject_once",
        PermissionOptionKind::RejectAlways => "reject_always",
        _ => "other",
    };
    PermissionOption { id: o.option_id.to_string(), name: cap(o.name.clone()), kind: kind.into() }
}

pub fn mode(m: &SessionMode) -> Mode {
    Mode { id: m.id.to_string(), name: cap(m.name.clone()), description: m.description.clone().map(cap) }
}

/// A select option (boolean ones are left out: the panel has no switch for them yet).
pub fn option(o: SessionConfigOption) -> Option<SessionOption> {
    let SessionConfigKind::Select(select) = o.kind else { return None };
    let values = match select.options {
        SessionConfigSelectOptions::Ungrouped(v) => v,
        SessionConfigSelectOptions::Grouped(groups) => groups.into_iter().flat_map(|g| g.options).collect(),
        _ => vec![],
    };
    let category = o.category.map(|c| match c {
        SessionConfigOptionCategory::Mode => "mode".to_string(),
        SessionConfigOptionCategory::Model => "model".to_string(),
        SessionConfigOptionCategory::ModelConfig => "model_config".to_string(),
        SessionConfigOptionCategory::ThoughtLevel => "thought_level".to_string(),
        SessionConfigOptionCategory::Other(s) => cap(s),
        _ => "other".to_string(),
    });
    Some(SessionOption {
        id: o.id.to_string(),
        name: cap(o.name),
        category,
        current: select.current_value.to_string(),
        values: values.into_iter().take(MAX_ITEMS).map(|v| (v.value.to_string(), cap(v.name), v.description.map(cap))).collect(),
    })
}

pub fn stop_reason(r: StopReason) -> String {
    match r {
        StopReason::EndTurn => "end_turn",
        StopReason::MaxTokens => "max_tokens",
        StopReason::MaxTurnRequests => "max_turn_requests",
        StopReason::Refusal => "refusal",
        StopReason::Cancelled => "cancelled",
        _ => "end_turn",
    }
    .into()
}

/// Questions on one form, at most (Claude Code asks up to four).
pub const MAX_QUESTIONS: usize = 12;
/// Options of one question, at most.
pub const MAX_OPTIONS: usize = 24;

/// A form elicitation as questions: `(tool call, message, questions)`. `None` when it can't be
/// shown as one (a URL elicitation, a field of a type the card has no control for, too many fields):
/// the caller declines it.
pub fn questions(req: &agent_client_protocol::schema::v1::CreateElicitationRequest) -> Option<(Option<String>, String, Vec<Question>)> {
    use agent_client_protocol::schema::v1::{ElicitationMode, ElicitationScope};
    let ElicitationMode::Form(form) = &req.mode else { return None };
    let tool = match &form.scope {
        ElicitationScope::Session(s) => s.tool_call_id.as_ref().map(|t| t.to_string()),
        _ => None,
    };
    let schema = serde_json::to_value(&form.requested_schema).ok()?;
    let (message, questions) = questions_from_schema(&req.message, &schema)?;
    Some((tool, message, questions))
}

/// The questions a form's JSON Schema asks. A string field `<key>_custom` (the Claude Code
/// adapter's "Other" box) or titled "Other" right after a choice is that choice's typed answer;
/// other fields are questions of their own. With one question and no text of its own, the form's
/// message is its text (and the message is left empty).
pub fn questions_from_schema(message: &str, schema: &serde_json::Value) -> Option<(String, Vec<Question>)> {
    let props = schema.get("properties")?.as_object()?;
    if props.len() > 2 * MAX_QUESTIONS {
        return None;
    }
    let mut keys: Vec<&String> = props.keys().collect();
    keys.sort_by_key(|k| natural(k));
    let text_of =
        |v: &serde_json::Value, k: &str| v.get(k).and_then(serde_json::Value::as_str).map(|s| cap(s.to_string())).filter(|s| !s.trim().is_empty());
    let mut out: Vec<Question> = vec![];
    for key in keys {
        let p = &props[key];
        let kind = p.get("type").and_then(serde_json::Value::as_str).unwrap_or("string");
        let header = text_of(p, "title");
        let text = text_of(p, "description").unwrap_or_default();
        let enum_options = |v: &serde_json::Value| -> Option<Vec<QuestionOption>> {
            if let Some(one_of) = v.get("oneOf").or_else(|| v.get("anyOf")).and_then(serde_json::Value::as_array) {
                return Some(
                    one_of
                        .iter()
                        .take(MAX_OPTIONS)
                        .filter_map(|o| {
                            let value = o.get("const")?.clone();
                            let label = text_of(o, "title").or_else(|| value.as_str().map(str::to_string))?;
                            Some(QuestionOption { value, label, description: text_of(o, "description") })
                        })
                        .collect(),
                );
            }
            v.get("enum").and_then(serde_json::Value::as_array).map(|e| {
                e.iter()
                    .take(MAX_OPTIONS)
                    .filter_map(|x| x.as_str().map(|s| QuestionOption { value: x.clone(), label: cap(s.to_string()), description: None }))
                    .collect()
            })
        };
        let (options, multi) = match kind {
            "array" => (enum_options(p.get("items")?)?, true),
            "boolean" => (
                vec![
                    QuestionOption { value: serde_json::Value::Bool(true), label: "Yes".into(), description: None },
                    QuestionOption { value: serde_json::Value::Bool(false), label: "No".into(), description: None },
                ],
                false,
            ),
            "string" => (enum_options(p).unwrap_or_default(), false),
            "number" | "integer" => (vec![], false),
            _ => return None,
        };
        // A plain string field after a choice, named `<key>_custom` or titled "Other": its typed answer.
        if kind == "string"
            && options.is_empty()
            && let Some(prev) = out.last_mut()
            && !prev.options.is_empty()
            && prev.other_key.is_none()
            && (key.strip_suffix("_custom") == Some(prev.key.as_str()) || header.as_deref().is_some_and(|h| h.eq_ignore_ascii_case("other")))
        {
            prev.other_key = Some(key.clone());
            continue;
        }
        let text_kind = if matches!(kind, "number" | "integer") { kind } else { "string" };
        out.push(Question { key: key.clone(), header, text, options, multi, other_key: None, text_kind: text_kind.into() });
    }
    if out.is_empty() || out.len() > MAX_QUESTIONS {
        return None;
    }
    let mut message = cap(message.to_string());
    if let [only] = out.as_mut_slice()
        && only.text.is_empty()
    {
        only.text = std::mem::take(&mut message);
    }
    Some((message, out))
}

/// A key split so that `question_10` sorts after `question_2`.
fn natural(s: &str) -> (String, u64, String) {
    let digits_at = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let (head, rest) = s.split_at(digits_at);
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (num, tail) = rest.split_at(end);
    (head.to_string(), num.parse().unwrap_or(0), tail.to_string())
}

/// An answer as the elicitation's response.
pub fn answer(a: Answer) -> agent_client_protocol::schema::v1::CreateElicitationResponse {
    use agent_client_protocol::schema::v1::{CreateElicitationResponse, ElicitationAcceptAction, ElicitationAction, ElicitationContentValue};
    let action = match a {
        Answer::Decline => ElicitationAction::Decline,
        Answer::Cancel => ElicitationAction::Cancel,
        Answer::Accept(fields) => {
            let content: std::collections::BTreeMap<String, ElicitationContentValue> = fields
                .into_iter()
                .filter_map(|(k, v)| {
                    let v = match v {
                        serde_json::Value::String(s) => ElicitationContentValue::String(s),
                        serde_json::Value::Bool(b) => ElicitationContentValue::Boolean(b),
                        serde_json::Value::Number(n) => match n.as_i64() {
                            Some(i) => ElicitationContentValue::Integer(i),
                            None => ElicitationContentValue::Number(n.as_f64()?),
                        },
                        serde_json::Value::Array(a) => {
                            ElicitationContentValue::StringArray(a.into_iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                        }
                        _ => return None,
                    };
                    Some((k, v))
                })
                .collect();
            ElicitationAction::Accept(ElicitationAcceptAction::new().content(content))
        }
    };
    CreateElicitationResponse::new(action)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sign_in_methods_and_states_are_read() {
        // What the Claude Code adapter (0.94) and the Codex one (2.2) answer, abridged.
        let methods: Vec<agent_client_protocol::schema::v1::AuthMethod> = serde_json::from_value(serde_json::json!([
            {"description": "Use Claude subscription ", "name": "Claude Subscription", "id": "claude-ai-login", "type": "terminal",
             "args": ["--cli", "auth", "login", "--claudeai"],
             "_meta": {"terminal-auth": {"command": "/usr/local/bin/node", "args": ["x", "--cli"], "label": "Claude Login"}}},
            {"id": "api-key", "name": "API Key", "description": "Use an API key to authenticate", "_meta": {"api-key": {"provider": "openai"}}},
            {"id": "chat-gpt", "name": "ChatGPT", "description": "Use ChatGPT to authenticate"},
        ]))
        .unwrap();
        let m: Vec<AuthMethod> = methods.iter().map(auth_method).collect();
        assert_eq!(m[0].id, "claude-ai-login");
        assert_eq!(m[0].kind, AuthKind::Terminal { args: vec!["--cli".into(), "auth".into(), "login".into(), "--claudeai".into()], env: vec![] });
        assert_eq!((m[1].kind.clone(), m[2].kind.clone()), (AuthKind::Agent, AuthKind::Agent), "no type: the agent signs in itself");
        assert_eq!(m[2].name, "ChatGPT");
        let s = auth_status(
            &serde_json::json!({"authStatus": {"kind": "account", "label": "ChatGPT Business", "account": {"email": "a@b.c", "plan": "business"}}}),
        )
        .unwrap();
        assert_eq!((s.kind.as_str(), s.label.as_str(), s.email.as_deref()), ("account", "ChatGPT Business", Some("a@b.c")));
        let k = auth_status(&serde_json::json!({"authStatus": {"kind": "api_key", "label": "Anthropic API key", "detail": "ANTHROPIC_API_KEY"}}))
            .unwrap();
        assert_eq!((k.detail.as_deref(), k.email), (Some("ANTHROPIC_API_KEY"), None));
        assert!(auth_status(&serde_json::json!({"authStatus": {"kind": "none", "label": "Not logged in"}})).unwrap().signed_out());
        assert_eq!(auth_status(&serde_json::json!({"other": 1})), None);
        assert_eq!(auth_status(&serde_json::json!({"authStatus": {"label": "x"}})), None, "a state needs its kind");
    }

    use serde_json::json;

    use super::*;

    /// A form like the Claude Code adapter's for two structured questions.
    fn adapter_form() -> serde_json::Value {
        json!({"type": "object", "properties": {
            "question_0": {"type": "string", "title": "Style", "description": "Which style?", "oneOf": [
                {"const": "Clean", "title": "Clean", "description": "Flat shapes"},
                {"const": "Chalk", "title": "Chalk"}]},
            "question_0_custom": {"type": "string", "title": "Other", "description": "Type your own answer"},
            "question_1": {"type": "array", "title": "Extras", "description": "Add what?", "items": {"anyOf": [
                {"const": "Labels", "title": "Labels"}, {"const": "Proof", "title": "Proof"}]}},
            "question_1_custom": {"type": "string", "title": "Other"},
        }})
    }

    #[test]
    fn the_adapters_questions_become_questions_with_other_boxes() {
        let (message, qs) = questions_from_schema("Please answer the following questions.", &adapter_form()).unwrap();
        assert_eq!(message, "Please answer the following questions.");
        assert_eq!(qs.len(), 2);
        assert_eq!((qs[0].header.as_deref(), qs[0].text.as_str(), qs[0].multi), (Some("Style"), "Which style?", false));
        assert_eq!(qs[0].options[0].description.as_deref(), Some("Flat shapes"));
        assert_eq!(qs[0].other_key.as_deref(), Some("question_0_custom"));
        assert!(qs[1].multi);
        assert_eq!(qs[1].options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), ["Labels", "Proof"]);
        assert_eq!(qs[1].other_key.as_deref(), Some("question_1_custom"));
    }

    #[test]
    fn one_question_takes_the_message_and_odd_forms_are_refused() {
        let form = json!({"type": "object", "properties": {"question_0": {"type": "string", "title": "Length", "oneOf": [{"const": "10 s", "title": "10 s"}]}}});
        let (message, qs) = questions_from_schema("How long?", &form).unwrap();
        assert_eq!((message.as_str(), qs[0].text.as_str()), ("", "How long?"));
        let free = json!({"type": "object", "properties": {"name": {"type": "string", "title": "Name"}, "n": {"type": "integer"}, "ok": {"type": "boolean"}}});
        let (_, qs) = questions_from_schema("Tell me", &free).unwrap();
        assert_eq!(qs.iter().map(|q| q.key.as_str()).collect::<Vec<_>>(), ["n", "name", "ok"]);
        assert!(qs[0].options.is_empty() && qs[0].text_kind == "integer");
        assert_eq!(qs[2].options.len(), 2, "a boolean is Yes / No");
        assert!(questions_from_schema("x", &json!({"type": "object", "properties": {"o": {"type": "object"}}})).is_none());
        assert!(questions_from_schema("x", &json!({"type": "object", "properties": {}})).is_none());
        assert!(natural("question_10") > natural("question_2"));
    }

    #[test]
    fn answers_become_the_response_content() {
        let mut fields = serde_json::Map::new();
        fields.insert("question_0".into(), json!("Clean"));
        fields.insert("question_1".into(), json!(["Labels", "Proof"]));
        fields.insert("n".into(), json!(3));
        let v = serde_json::to_value(answer(Answer::Accept(fields))).unwrap();
        assert_eq!(v, json!({"action": "accept", "content": {"question_0": "Clean", "question_1": ["Labels", "Proof"], "n": 3}}));
        assert_eq!(serde_json::to_value(answer(Answer::Decline)).unwrap(), json!({"action": "decline"}));
        assert_eq!(serde_json::to_value(answer(Answer::Cancel)).unwrap(), json!({"action": "cancel"}));
    }
}
