//! A small in-process ACP agent for tests: it answers over a [`Channel`] like a real adapter
//! would, without a network or a login.
//!
//! - `initialize`: it is "Mock Agent" 1.0.
//! - `session/new`: modes `default` and `plan`, a `model` option (`fast`, `smart`).
//! - `session/prompt`: streams `You said: <text>` in pieces, reports a plan and a finished edit
//!   tool call with a diff. A prompt containing `permission` first asks for permission and says
//!   which option was chosen; one containing `wait` runs until `session/cancel`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use agent_client_protocol::schema::v1::{
    AgentCapabilities, CancelNotification, ContentBlock, ContentChunk, Diff, Implementation, InitializeRequest, InitializeResponse,
    NewSessionRequest, NewSessionResponse, PermissionOption, PermissionOptionKind, Plan, PlanEntry, PlanEntryPriority, PlanEntryStatus,
    PromptRequest, PromptResponse, RequestPermissionOutcome, RequestPermissionRequest, SessionConfigOption, SessionConfigSelectOption, SessionMode,
    SessionModeState, SessionNotification, SessionUpdate, SetSessionModeRequest, SetSessionModeResponse, StopReason, TextContent, ToolCall,
    ToolCallContent, ToolCallStatus, ToolCallUpdate, ToolCallUpdateFields, ToolKind,
};
use agent_client_protocol::{Agent, Channel};

/// Start the mock agent on a thread of its own; returns the client's end of the connection.
pub fn start() -> Channel {
    let (client_end, agent_end) = Channel::duplex();
    // A thread that can't start leaves the client's end closed: its first request fails.
    let _ = std::thread::Builder::new().name("mock-agent".into()).spawn(move || {
        // The connection ends when the client goes away.
        let _ = futures::executor::block_on(serve(agent_end));
    });
    client_end
}

fn text(s: &str) -> ContentBlock {
    ContentBlock::Text(TextContent::new(s))
}

async fn serve(channel: Channel) -> Result<(), agent_client_protocol::Error> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let on_cancel = cancelled.clone();
    Agent
        .builder()
        .name("mock-agent")
        .on_receive_request(
            async move |req: InitializeRequest, responder, _cx| {
                responder.respond(
                    InitializeResponse::new(req.protocol_version)
                        .agent_capabilities(AgentCapabilities::new())
                        .agent_info(Implementation::new("mock-agent", "1.0").title("Mock Agent")),
                )
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |_req: NewSessionRequest, responder, _cx| {
                let modes = SessionModeState::new("default", vec![SessionMode::new("default", "Default"), SessionMode::new("plan", "Plan")]);
                let model = SessionConfigOption::select(
                    "model",
                    "Model",
                    "fast",
                    vec![SessionConfigSelectOption::new("fast", "Fast"), SessionConfigSelectOption::new("smart", "Smart")],
                )
                .category(agent_client_protocol::schema::v1::SessionConfigOptionCategory::Model);
                responder.respond(NewSessionResponse::new("mock-1").modes(modes).config_options(vec![model]))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |_req: SetSessionModeRequest, responder, _cx| responder.respond(SetSessionModeResponse::new()),
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |_n: CancelNotification, _cx| {
                on_cancel.store(true, Ordering::SeqCst);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |req: PromptRequest, responder, cx| {
                let cancelled = cancelled.clone();
                cancelled.store(false, Ordering::SeqCst);
                let said: String = req
                    .prompt
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text(t) => Some(t.text.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let sid = req.session_id.clone();
                let cx2 = cx.clone();
                cx.spawn(async move {
                    let say = |update: SessionUpdate| cx2.send_notification(SessionNotification::new(sid.clone(), update));
                    if said.contains("wait") {
                        while !cancelled.load(Ordering::SeqCst) {
                            futures_timer_sleep().await;
                        }
                        return responder.respond(PromptResponse::new(StopReason::Cancelled));
                    }
                    if said.contains("permission") {
                        let tool = ToolCallUpdate::new("perm-1", ToolCallUpdateFields::new().title("Delete everything").kind(ToolKind::Delete));
                        let options = vec![
                            PermissionOption::new("once", "Allow once", PermissionOptionKind::AllowOnce),
                            PermissionOption::new("always", "Allow always", PermissionOptionKind::AllowAlways),
                            PermissionOption::new("no", "Reject", PermissionOptionKind::RejectOnce),
                        ];
                        let answer = cx2.send_request(RequestPermissionRequest::new(sid.clone(), tool, options)).block_task().await?;
                        let chosen = match answer.outcome {
                            RequestPermissionOutcome::Selected(s) => s.option_id.to_string(),
                            _ => "cancelled".to_string(),
                        };
                        say(SessionUpdate::AgentMessageChunk(ContentChunk::new(text(&format!("Permission: {chosen}. ")))))?;
                    }
                    say(SessionUpdate::Plan(Plan::new(vec![
                        PlanEntry::new("Read the request", PlanEntryPriority::High, PlanEntryStatus::Completed),
                        PlanEntry::new("Answer it", PlanEntryPriority::Medium, PlanEntryStatus::InProgress),
                    ])))?;
                    for piece in ["You ", "said: ", said.as_str()] {
                        say(SessionUpdate::AgentMessageChunk(ContentChunk::new(text(piece))))?;
                    }
                    say(SessionUpdate::ToolCall(
                        ToolCall::new("edit-1", "Edit notes.txt")
                            .kind(ToolKind::Edit)
                            .status(ToolCallStatus::InProgress)
                            .content(vec![ToolCallContent::Diff(Diff::new("notes.txt", "new line\n").old_text("old line\n".to_string()))]),
                    ))?;
                    say(SessionUpdate::ToolCallUpdate(ToolCallUpdate::new("edit-1", ToolCallUpdateFields::new().status(ToolCallStatus::Completed))))?;
                    responder.respond(PromptResponse::new(StopReason::EndTurn))
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_to(channel)
        .await
}

/// Wait a little without a timer crate.
async fn futures_timer_sleep() {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let _ = tx.send(());
    });
    let _ = rx.await;
}
