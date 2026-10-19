//! The ACP client loop: initialize, open a session, then serve the UI's commands.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::schema::v1::{
    CancelNotification, ClientCapabilities, ContentBlock, EmbeddedResource, EmbeddedResourceResource, EnvVariable, Implementation, InitializeRequest,
    McpServer as AcpMcpServer, McpServerStdio, NewSessionRequest, PromptRequest, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome, SessionConfigOptionValue, SessionId, SessionNotification, SetSessionConfigOptionRequest,
    SetSessionModeRequest, TextContent, TextResourceContents,
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, Client, ConnectTo, ConnectionTo, Responder};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;

use crate::convert;
use crate::{Command, Emitter, Event, Launch, PromptPart};

/// Permission requests waiting for the user, by the id the UI answers with.
type Pending = Arc<Mutex<HashMap<u64, Responder<RequestPermissionResponse>>>>;

/// Spawn `launch`'s process and run the session over its stdio.
pub(crate) async fn run_process(launch: Launch, commands: UnboundedReceiver<Command>, emit: Emitter) -> Result<(), String> {
    if launch.program.trim().is_empty() {
        return Err("No agent command is set".into());
    }
    let (program, args, env) = launch.process();
    let config = AcpAgentConfig::new(PathBuf::from(program)).args(args).envs(env);
    let agent = AcpAgent::new(config);
    run_with(agent, launch, commands, emit).await
}

/// Run the session over `transport` until [`Command::Stop`], the UI going away or the agent
/// closing the connection.
pub(crate) async fn run_with(
    transport: impl ConnectTo<Client> + 'static,
    launch: Launch,
    mut commands: UnboundedReceiver<Command>,
    emit: Emitter,
) -> Result<(), String> {
    let pending: Pending = Arc::default();
    let on_update = emit.clone();
    let on_permission = emit.clone();
    let waiting = pending.clone();
    let next_request = Arc::new(std::sync::atomic::AtomicU64::new(1));
    Client
        .builder()
        .name("splinx")
        .on_receive_notification(
            async move |n: SessionNotification, _cx| {
                for e in convert::update(n.update) {
                    on_update.send(e);
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |req: RequestPermissionRequest, responder: Responder<RequestPermissionResponse>, _cx| {
                let id = next_request.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let options = req.options.iter().map(convert::permission_option).collect();
                let tool = convert::tool_update(req.tool_call);
                match waiting.lock() {
                    Ok(mut w) => {
                        w.insert(id, responder);
                    }
                    // A poisoned map: answer at once rather than leave the agent waiting.
                    Err(_) => return responder.respond(RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled)),
                }
                on_permission.send(Event::Permission { request: id, tool, options });
                Ok(())
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
            let init = cx
                .send_request(
                    InitializeRequest::new(ProtocolVersion::V1)
                        .client_capabilities(ClientCapabilities::new())
                        .client_info(Implementation::new("splinx", env!("CARGO_PKG_VERSION")).title("Splinx")),
                )
                .block_task()
                .await?;
            let (agent, version) = init.agent_info.map(|i| (i.title.unwrap_or(i.name), i.version)).unwrap_or_default();
            emit.send(Event::Started { agent, version });
            let servers = launch.mcp_servers.iter().map(mcp_server).collect();
            let session = cx.send_request(new_session(&launch, servers)).block_task().await?;
            let sid = session.session_id.clone();
            let (modes, mode) = match session.modes {
                Some(m) => (m.available_modes.iter().map(convert::mode).collect(), Some(m.current_mode_id.to_string())),
                None => (vec![], None),
            };
            let options = session.config_options.unwrap_or_default().into_iter().filter_map(convert::option).collect();
            emit.send(Event::SessionReady { id: sid.to_string(), modes, mode, options });
            while let Some(command) = commands.next().await {
                match command {
                    Command::Prompt(parts) => {
                        let request = PromptRequest::new(sid.clone(), parts.into_iter().map(prompt_block).collect());
                        let (cx2, emit2) = (cx.clone(), emit.clone());
                        cx.spawn(async move {
                            match cx2.send_request(request).block_task().await {
                                Ok(r) => emit2.send(Event::TurnEnded(convert::stop_reason(r.stop_reason))),
                                Err(e) => {
                                    emit2.send(Event::Error(e.to_string()));
                                    emit2.send(Event::TurnEnded("error".into()));
                                }
                            }
                            Ok(())
                        })?;
                    }
                    Command::Cancel => {
                        cancel_pending(&pending);
                        cx.send_notification(CancelNotification::new(sid.clone()))?;
                    }
                    Command::Permission { request, option } => {
                        let responder = pending.lock().ok().and_then(|mut p| p.remove(&request));
                        if let Some(responder) = responder {
                            let outcome = match option {
                                Some(id) => RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id)),
                                None => RequestPermissionOutcome::Cancelled,
                            };
                            responder.respond(RequestPermissionResponse::new(outcome))?;
                        }
                    }
                    Command::SetMode(mode) => {
                        let (cx2, emit2, sid2) = (cx.clone(), emit.clone(), sid.clone());
                        cx.spawn(async move {
                            match cx2.send_request(SetSessionModeRequest::new(sid2, mode.clone())).block_task().await {
                                Ok(_) => emit2.send(Event::Mode(mode)),
                                Err(e) => emit2.send(Event::Error(e.to_string())),
                            }
                            Ok(())
                        })?;
                    }
                    Command::SetOption { id, value } => {
                        let (cx2, emit2, sid2) = (cx.clone(), emit.clone(), sid.clone());
                        cx.spawn(async move {
                            let request = SetSessionConfigOptionRequest::new(sid2, id, SessionConfigOptionValue::value_id(value));
                            match cx2.send_request(request).block_task().await {
                                Ok(r) => emit2.send(Event::Options(r.config_options.into_iter().filter_map(convert::option).collect())),
                                Err(e) => emit2.send(Event::Error(e.to_string())),
                            }
                            Ok(())
                        })?;
                    }
                    Command::Stop => break,
                }
            }
            cancel_pending(&pending);
            let _: &SessionId = &sid;
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())
}

/// Answer every open permission request with "cancelled".
fn cancel_pending(pending: &Pending) {
    let open: Vec<_> = match pending.lock() {
        Ok(mut p) => p.drain().map(|(_, r)| r).collect(),
        Err(_) => vec![],
    };
    for responder in open {
        // The agent may have gone; nothing to answer then.
        let _ = responder.respond(RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled));
    }
}

/// `session/new`: the folder, the MCP servers and the system prompt addition.
fn new_session(launch: &Launch, servers: Vec<AcpMcpServer>) -> NewSessionRequest {
    let request = NewSessionRequest::new(PathBuf::from(&launch.cwd)).mcp_servers(servers);
    match launch.system_prompt.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(text) => {
            let mut meta = serde_json::Map::new();
            meta.insert("systemPrompt".into(), serde_json::json!({"append": text}));
            request.meta(meta)
        }
        None => request,
    }
}

fn mcp_server(s: &crate::McpServer) -> AcpMcpServer {
    AcpMcpServer::Stdio(
        McpServerStdio::new(s.name.clone(), PathBuf::from(&s.command))
            .args(s.args.clone())
            .env(s.env.iter().map(|(k, v)| EnvVariable::new(k.clone(), v.clone())).collect()),
    )
}

fn prompt_block(part: PromptPart) -> ContentBlock {
    match part {
        PromptPart::Text(text) => ContentBlock::Text(TextContent::new(text)),
        PromptPart::Resource { uri, mime, text } => ContentBlock::Resource(EmbeddedResource::new(EmbeddedResourceResource::TextResourceContents(
            TextResourceContents::new(text, uri).mime_type(mime),
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_prompt_goes_in_session_new_meta() {
        let mut launch = Launch { cwd: "/tmp".into(), ..Default::default() };
        let plain = serde_json::to_value(new_session(&launch, vec![])).unwrap();
        assert!(plain.get("_meta").is_none(), "{plain}");
        launch.system_prompt = Some("Draw with care.".into());
        let v = serde_json::to_value(new_session(&launch, vec![])).unwrap();
        assert_eq!(v["_meta"]["systemPrompt"]["append"], "Draw with care.", "{v}");
        assert_eq!(v["cwd"], "/tmp");
    }
}
