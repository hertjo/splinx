//! Signing an agent in or out, and asking it who is signed in, over a short connection of its
//! own (the chat's session may not even start without a login).
//!
//! [`AuthRun::start`] starts the agent, sends `initialize` (which lists its sign-in methods and
//! whether it can sign out) and then does one [`AuthAction`]:
//! - [`AuthAction::Probe`]: waits for the agent to say who is signed in (`_auth/status_update`,
//!   pushed by the Claude Code and Codex adapters right after `initialize`), a few seconds at most;
//! - [`AuthAction::Authenticate`]: ACP `authenticate` with a method of the agent's own kind (the
//!   agent opens the browser and waits for the approval; Splinx never sees a credential);
//! - [`AuthAction::Logout`]: ACP `logout`.
//!
//! Terminal sign-in methods aren't run here: the panel runs them in its own terminal.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use agent_client_protocol::schema::v1::{AuthenticateRequest, LogoutRequest};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, Client, ConnectTo, ConnectionTo, UntypedMessage};
use futures::StreamExt;

use crate::client::{Info, initialize_request};
use crate::{AuthMethod, AuthStatus, Launch, Waker, convert};

/// How long a probe waits for the agent to say who is signed in.
pub const PROBE_WAIT_MS: u64 = 10_000;
/// How long a sign-in or sign-out waits for the agent's new state after it answered.
const AFTER_WAIT_MS: u64 = 3_000;

/// What to do once connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthAction {
    Probe,
    Authenticate(String),
    Logout,
}

/// What an [`AuthRun`] reports.
#[derive(Clone, Debug, PartialEq)]
pub enum AuthEvent {
    /// The agent answered `initialize`.
    Info {
        agent: String,
        version: String,
        methods: Vec<AuthMethod>,
        logout: bool,
        /// It reports who is signed in (else a probe ends without a status).
        reports_status: bool,
    },
    /// Who the agent says is signed in.
    Status(AuthStatus),
    /// The action finished (the agent's process is stopped).
    Done(Result<(), String>),
}

/// A running sign-in, sign-out or probe. Dropping it cancels it and stops the agent.
pub struct AuthRun {
    pub events: Receiver<AuthEvent>,
    _cancel: futures::channel::oneshot::Sender<()>,
}

enum Transport {
    Process(Launch),
    Channel(agent_client_protocol::Channel),
}

#[derive(Clone)]
struct Emit {
    tx: std::sync::mpsc::Sender<AuthEvent>,
    waker: Waker,
}

impl Emit {
    fn send(&self, e: AuthEvent) {
        if self.tx.send(e).is_ok() {
            (self.waker)();
        }
    }
}

impl AuthRun {
    /// Start `launch`'s agent and do `action`.
    pub fn start(launch: Launch, action: AuthAction, waker: Waker) -> Result<Self, String> {
        if launch.program.trim().is_empty() {
            return Err("No agent command is set".into());
        }
        Self::spawn(Transport::Process(launch), action, waker)
    }

    /// Do `action` over an already connected transport (tests: [`crate::mock`]).
    pub fn with_transport(transport: agent_client_protocol::Channel, action: AuthAction, waker: Waker) -> Result<Self, String> {
        Self::spawn(Transport::Channel(transport), action, waker)
    }

    fn spawn(transport: Transport, action: AuthAction, waker: Waker) -> Result<Self, String> {
        let (tx, events) = std::sync::mpsc::channel();
        let (cancel_tx, cancel) = futures::channel::oneshot::channel();
        let emit = Emit { tx, waker };
        std::thread::Builder::new()
            .name("agent-auth".into())
            .spawn(move || {
                let result = futures::executor::block_on(async {
                    match transport {
                        Transport::Process(launch) => {
                            let (program, args, env) = launch.process();
                            let agent = AcpAgent::new(AcpAgentConfig::new(PathBuf::from(program)).args(args).envs(env));
                            run(agent, action, cancel, emit.clone()).await
                        }
                        Transport::Channel(c) => run(c, action, cancel, emit.clone()).await,
                    }
                });
                emit.send(AuthEvent::Done(result));
            })
            .map_err(|e| format!("Could not start the sign-in thread: {e}"))?;
        Ok(Self { events, _cancel: cancel_tx })
    }
}

/// Resolves after `ms` milliseconds (a thread sleeps; no timer crate).
pub(crate) async fn sleep(ms: u64) {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    let spawned = std::thread::Builder::new().name("agent-timer".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let _ = tx.send(());
    });
    if spawned.is_ok() {
        // Cancelled (the sender dropped) counts as elapsed.
        let _ = rx.await;
    }
}

async fn run(
    transport: impl ConnectTo<Client> + 'static,
    action: AuthAction,
    cancel: futures::channel::oneshot::Receiver<()>,
    emit: Emit,
) -> Result<(), String> {
    let (status_tx, mut status_rx) = futures::channel::mpsc::unbounded::<()>();
    let on_status = emit.clone();
    Client
        .builder()
        .name("splinx")
        .on_receive_notification(
            async move |n: UntypedMessage, _cx| {
                if n.method == crate::AUTH_STATUS_METHOD
                    && let Some(status) = convert::auth_status(&n.params)
                {
                    on_status.send(AuthEvent::Status(status));
                    // Nobody waits any more: fine.
                    let _ = status_tx.unbounded_send(());
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
            let work = async {
                let init = cx.send_request(initialize_request()).block_task().await?;
                let info = Info::of(&init);
                let reports = info.reports_status;
                emit.send(AuthEvent::Info {
                    agent: info.agent,
                    version: info.version,
                    methods: info.methods,
                    logout: info.logout,
                    reports_status: reports,
                });
                let wait = match &action {
                    AuthAction::Probe => PROBE_WAIT_MS,
                    AuthAction::Authenticate(id) => {
                        // What the agent said before it signed in is old news.
                        while status_rx.try_recv().is_ok() {}
                        cx.send_request(AuthenticateRequest::new(id.clone())).block_task().await?;
                        AFTER_WAIT_MS
                    }
                    AuthAction::Logout => {
                        while status_rx.try_recv().is_ok() {}
                        cx.send_request(LogoutRequest::new()).block_task().await?;
                        AFTER_WAIT_MS
                    }
                };
                if reports {
                    // The newest state, or none in time: the caller probes again later.
                    let next = Box::pin(status_rx.next());
                    let _ = futures::future::select(next, Box::pin(sleep(wait))).await;
                }
                Ok::<_, agent_client_protocol::Error>(())
            };
            match futures::future::select(Box::pin(work), cancel).await {
                futures::future::Either::Left((result, _)) => result,
                futures::future::Either::Right(_) => Err(agent_client_protocol::Error::new(-32800, "Cancelled")),
            }
        })
        .await
        .map_err(|e| e.to_string())
}
