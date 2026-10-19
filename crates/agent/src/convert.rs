//! The protocol's types → this crate's (capped: the agent's messages are untrusted input).

use agent_client_protocol::schema::v1::{
    ContentBlock, PermissionOption as AcpPermissionOption, PermissionOptionKind, PlanEntryPriority, PlanEntryStatus, SessionConfigKind,
    SessionConfigOption, SessionConfigOptionCategory, SessionConfigSelectOptions, SessionMode, SessionUpdate, StopReason, ToolCall as AcpToolCall,
    ToolCallContent, ToolCallLocation, ToolCallStatus, ToolCallUpdate, ToolKind,
};

use crate::{Event, Mode, PermissionOption, PlanEntry, SessionOption, ToolCall, ToolContent, ToolUpdate};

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
