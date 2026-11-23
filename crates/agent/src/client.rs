//! The ACP client loop: initialize, open a session, then serve the UI's commands.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::schema::v1::{
    AuthCapabilities, CancelNotification, ClientCapabilities, ContentBlock, CreateElicitationRequest, CreateElicitationResponse,
    ElicitationCapabilities, ElicitationFormCapabilities, EmbeddedResource, EmbeddedResourceResource, EnvVariable, ImageContent, Implementation,
    InitializeRequest, InitializeResponse, McpServer as AcpMcpServer, McpServerStdio, NewSessionRequest, PromptRequest, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, ResourceLink, SelectedPermissionOutcome, SessionConfigOptionValue, SessionId,
    SessionNotification, SetSessionConfigOptionRequest, SetSessionModeRequest, TextContent, TextResourceContents,
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, Client, ConnectTo, ConnectionTo, Responder, UntypedMessage};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;

use crate::convert;
use crate::{Answer, Command, Emitter, Event, Launch, PromptPart};

/// Requests waiting for the user, by the id the UI answers with.
type Pending = Arc<Mutex<HashMap<u64, Waiting>>>;

/// A request the user answers: a permission or questions.
enum Waiting {
    Permission(Responder<RequestPermissionResponse>),
    Questions(Responder<CreateElicitationResponse>),
}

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
    let on_questions = emit.clone();
    let waiting = pending.clone();
    let asking = pending.clone();
    let next_request = Arc::new(std::sync::atomic::AtomicU64::new(1));
    let next_question = next_request.clone();
    let on_status = emit.clone();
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
                        w.insert(id, Waiting::Permission(responder));
                    }
                    // A poisoned map: answer at once rather than leave the agent waiting.
                    Err(_) => return responder.respond(RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled)),
                }
                on_permission.send(Event::Permission { request: id, tool, options });
                Ok(())
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |req: CreateElicitationRequest, responder: Responder<CreateElicitationResponse>, _cx| {
                // A form the card can't show (or a URL elicitation, which isn't advertised) is declined.
                let Some((tool, message, questions)) = convert::questions(&req) else {
                    return responder.respond(convert::answer(Answer::Decline));
                };
                let id = next_question.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                match asking.lock() {
                    Ok(mut w) => {
                        w.insert(id, Waiting::Questions(responder));
                    }
                    Err(_) => return responder.respond(convert::answer(Answer::Cancel)),
                }
                on_questions.send(Event::Questions { request: id, tool, message, questions });
                Ok(())
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |n: UntypedMessage, _cx| {
                if n.method == crate::AUTH_STATUS_METHOD
                    && let Some(status) = convert::auth_status(&n.params)
                {
                    on_status.send(Event::AuthStatus(status));
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
            let init = cx.send_request(initialize_request()).block_task().await?;
            let info = Info::of(&init);
            emit.send(Event::Started { agent: info.agent, version: info.version, auth_methods: info.methods, logout: info.logout });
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
                        let request = PromptRequest::new(sid.clone(), parts.into_iter().map(|p| prompt_block(p, info.images)).collect());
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
                        let waiting = pending.lock().ok().and_then(|mut p| p.remove(&request));
                        if let Some(Waiting::Permission(responder)) = waiting {
                            let outcome = match option {
                                Some(id) => RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id)),
                                None => RequestPermissionOutcome::Cancelled,
                            };
                            responder.respond(RequestPermissionResponse::new(outcome))?;
                        }
                    }
                    Command::Answer { request, answer } => {
                        let waiting = pending.lock().ok().and_then(|mut p| p.remove(&request));
                        if let Some(Waiting::Questions(responder)) = waiting {
                            responder.respond(convert::answer(answer))?;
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

/// Answer every open request with "cancelled".
fn cancel_pending(pending: &Pending) {
    let open: Vec<_> = match pending.lock() {
        Ok(mut p) => p.drain().map(|(_, r)| r).collect(),
        Err(_) => vec![],
    };
    for waiting in open {
        // The agent may have gone; nothing to answer then.
        let _ = match waiting {
            Waiting::Permission(r) => r.respond(RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled)),
            Waiting::Questions(r) => r.respond(convert::answer(Answer::Cancel)),
        };
    }
}

/// What the client can do: show forms (so Claude Code's structured questions reach the panel) and
/// run an agent's terminal sign-in (in the panel's own terminal).
fn capabilities() -> ClientCapabilities {
    ClientCapabilities::new()
        .elicitation(ElicitationCapabilities::new().form(ElicitationFormCapabilities::new()))
        .auth(AuthCapabilities::new().terminal(true))
}

/// `initialize` as Splinx sends it.
pub(crate) fn initialize_request() -> InitializeRequest {
    InitializeRequest::new(ProtocolVersion::V1)
        .client_capabilities(capabilities())
        .client_info(Implementation::new("splinx", env!("CARGO_PKG_VERSION")).title("Splinx"))
}

/// What the agent said about itself in its `initialize` answer.
pub(crate) struct Info {
    pub agent: String,
    pub version: String,
    pub methods: Vec<crate::AuthMethod>,
    pub logout: bool,
    /// It pushes `_auth/status_update` (`agentCapabilities._meta.authStatus`).
    pub reports_status: bool,
    /// It takes images in a prompt (`promptCapabilities.image`); else a picture goes as a link to its file.
    pub images: bool,
}

impl Info {
    pub fn of(init: &InitializeResponse) -> Self {
        let (agent, version) =
            init.agent_info.as_ref().map(|i| (i.title.clone().unwrap_or_else(|| i.name.clone()), i.version.clone())).unwrap_or_default();
        let caps = &init.agent_capabilities;
        Info {
            agent,
            version,
            methods: init.auth_methods.iter().take(convert::MAX_ITEMS).map(convert::auth_method).collect(),
            logout: caps.auth.logout.is_some(),
            reports_status: caps.meta.as_ref().is_some_and(|m| m.contains_key("authStatus")),
            images: caps.prompt_capabilities.image,
        }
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

/// A prompt part as ACP content; `images`: the agent takes image blocks (else a picture goes as a link to its file).
fn prompt_block(part: PromptPart, images: bool) -> ContentBlock {
    match part {
        PromptPart::Text(text) => ContentBlock::Text(TextContent::new(text)),
        PromptPart::Resource { uri, mime, text } => ContentBlock::Resource(EmbeddedResource::new(EmbeddedResourceResource::TextResourceContents(
            TextResourceContents::new(text, uri).mime_type(mime),
        ))),
        PromptPart::Image { mime, data_base64, uri } => match uri {
            Some(uri) if !images => {
                let name = uri.rsplit('/').next().unwrap_or("image").to_string();
                ContentBlock::ResourceLink(ResourceLink::new(name, uri).mime_type(mime))
            }
            uri => ContentBlock::Image(ImageContent::new(data_base64, mime).uri(uri)),
        },
        PromptPart::Link { name, uri, mime } => ContentBlock::ResourceLink(ResourceLink::new(name, uri).mime_type(mime)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_go_as_images_where_the_agent_takes_them_and_as_links_elsewhere() {
        let pic = || PromptPart::Image { mime: "image/png".into(), data_base64: "iVBO".into(), uri: Some("file:///tmp/shot.png".into()) };
        let json = |b: ContentBlock| serde_json::to_value(b).unwrap();
        let image = json(prompt_block(pic(), true));
        assert_eq!((image["type"].as_str(), image["mimeType"].as_str(), image["data"].as_str()), (Some("image"), Some("image/png"), Some("iVBO")));
        let link = json(prompt_block(pic(), false));
        assert_eq!(
            (link["type"].as_str(), link["uri"].as_str(), link["name"].as_str()),
            (Some("resource_link"), Some("file:///tmp/shot.png"), Some("shot.png"))
        );
        let file =
            json(prompt_block(PromptPart::Link { name: "data.csv".into(), uri: "file:///tmp/data.csv".into(), mime: Some("text/csv".into()) }, true));
        assert_eq!((file["type"].as_str(), file["name"].as_str()), (Some("resource_link"), Some("data.csv")));
    }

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

    #[test]
    fn the_client_says_it_shows_forms() {
        let v = serde_json::to_value(capabilities()).unwrap();
        assert_eq!(v["auth"]["terminal"], true, "terminal sign-ins run in the panel: {v}");
        assert!(v["elicitation"]["form"].is_object(), "{v}");
        assert!(v["elicitation"].get("url").is_none_or(serde_json::Value::is_null), "{v}");
    }
}
