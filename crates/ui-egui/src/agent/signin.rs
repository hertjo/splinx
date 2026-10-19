//! Signing in. Splinx never reads, stores or shows credentials: the agents keep their own logins,
//! and an API key only passes through from Splinx's environment.
//!
//! - **Who is signed in:** when the panel shows (or the agent, its sign-in mode or command
//!   changes) the agent is started in the background and asked ([`splinx_agent::auth`]): its
//!   `initialize` answer lists its sign-in methods, and the Claude Code and Codex adapters then
//!   say who is signed in (`_auth/status_update`, an email at most). The header's badge shows it;
//!   signed out, a banner over the input offers Sign in before anything is sent.
//! - **Sign in** uses the agent's own way: an `agent` method is run by the agent itself through
//!   ACP `authenticate` (Codex: the browser opens, the user approves); a `terminal` method (Claude
//!   Code: `claude auth login`) runs in the panel's own terminal block, its sign-in page opens in
//!   the browser when it doesn't open it itself, and a code the user pastes into the input goes
//!   to it. Without a method the agent's CLI login runs there instead. Terminal opens only on
//!   request, as a last resort.
//! - **Then it goes on:** once signed in, the session starts again and the message that hit the
//!   missing login is sent again, without a Retry.
//! - **Sign out** runs the agent's own logout (ACP `logout`).

use serde_json::{Value, json};
use splinx_agent::auth::{AuthAction, AuthEvent, AuthRun};
use splinx_agent::{AuthKind, AuthMethod, AuthStatus};

use super::transcript::Entry;
use super::{Account, AgentKind};
use crate::SplinxApp;

/// What an [`AuthRun`] under way does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Probe,
    SignIn,
    SignOut,
}

/// What the panel knows about the agent's sign-in.
#[derive(Default)]
pub struct AuthState {
    /// What it was found out for ([`key`]); another agent, mode or command asks again.
    pub key: Option<String>,
    /// Who the agent says is signed in (none: not known).
    pub status: Option<AuthStatus>,
    /// The agent's sign-in methods (`initialize`).
    pub methods: Vec<AuthMethod>,
    /// It can sign out (ACP `logout`).
    pub logout: bool,
    /// It answered `initialize` for `key` (the methods are known).
    pub probed: bool,
    pub run: Option<(Job, AuthRun)>,
    /// Sign in once the probe under way has listed the methods.
    pub sign_in_after_probe: bool,
    /// The panel's terminal block running a sign-in.
    pub login_shell: Option<u64>,
    /// A sign-in page was opened for that block.
    pub opened_link: bool,
    /// A sign-in is under way: what the panel says about it.
    pub signing: Option<String>,
}

/// How the header's badge reads.
#[derive(Clone, Debug, PartialEq)]
pub enum Badge {
    /// Not known yet (being asked).
    Checking,
    /// Signed in with an account: what to call it and the email when the agent says.
    SignedIn {
        label: String,
        email: Option<String>,
    },
    /// An API key pays (where it comes from, when the agent says).
    ApiKey(Option<String>),
    SignedOut,
    /// The agent doesn't say.
    Unknown,
}

impl AuthState {
    pub fn badge(&self, auth_needed: bool) -> Badge {
        if auth_needed {
            return Badge::SignedOut;
        }
        match &self.status {
            Some(s) if s.kind == "none" => Badge::SignedOut,
            Some(s) if s.kind == "api_key" => Badge::ApiKey(s.detail.clone()),
            Some(s) => Badge::SignedIn { label: s.label.clone(), email: s.email.clone() },
            None if matches!(self.run, Some((Job::Probe, _))) => Badge::Checking,
            None => Badge::Unknown,
        }
    }

    fn running(&self, job: Job) -> bool {
        matches!(&self.run, Some((j, _)) if *j == job)
    }
}

/// What the sign-in state is found out for: the agent, how it signs in and its command.
pub fn key(app: &SplinxApp) -> String {
    format!("{}|{}|{}", app.ui.agent.agent.id(), app.ui.agent.account().id(), app.ui.agent.command())
}

/// Whether an error from the agent means it needs a login (ACP `auth_required`, the adapters'
/// and the APIs' wording).
pub fn is_auth_error(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    [
        "authentication required",
        "auth_required",
        "authrequired",
        "not logged in",
        "please run /login",
        "run /login",
        "invalid api key",
        "invalid x-api-key",
        "authentication_error",
        "oauth token has expired",
        "codex login",
        "not signed in",
    ]
    .iter()
    .any(|k| m.contains(k))
}

/// Whether the agent's API key variable is set in Splinx's environment (never read further).
pub fn key_present(kind: AgentKind) -> bool {
    kind.key_vars().iter().any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()))
}

/// What the agent's own sign-in is called on the button.
pub fn sign_in_label(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Claude => "Sign in with Claude",
        AgentKind::Codex => "Sign in with ChatGPT",
        AgentKind::Custom => "Sign in",
    }
}

/// What the card says about the sign-in mode.
pub fn detail(kind: AgentKind, account: Account, present: bool) -> String {
    let vars = kind.key_vars().join(" / ");
    match account {
        Account::ApiKey if !present => format!(
            "API key mode, but {vars} isn't set in Splinx's environment — apps opened from the Dock don't load ~/.zshrc; sign in with your account or open Splinx from a terminal."
        ),
        Account::ApiKey => format!("The API key in {vars} was refused. Check it, or sign in with your account instead."),
        Account::Subscription => match kind {
            AgentKind::Codex => "Sign in with your ChatGPT account: your browser opens, you approve, and the panel goes on with your message.".into(),
            AgentKind::Custom => "Sign in the way the agent offers; the panel goes on with your message afterwards.".into(),
            _ => "Sign in with your Claude account: your browser opens, you approve, and the panel goes on with your message.".into(),
        },
    }
}

/// The script the last-resort Sign in in Terminal runs: the agent's own login, with a hint.
pub fn script(kind: AgentKind) -> String {
    let (hint, run) = match kind {
        AgentKind::Codex => (
            "Signing in to Codex. Follow the steps below; Splinx goes on by itself afterwards.",
            "if command -v codex >/dev/null 2>&1; then codex login; else npx -y @openai/codex login; fi",
        ),
        _ => (
            "Signing in to Claude Code. Follow the steps below; Splinx goes on by itself afterwards.",
            "if command -v claude >/dev/null 2>&1; then claude auth login --claudeai; else npx -y @anthropic-ai/claude-code auth login --claudeai; fi",
        ),
    };
    format!("#!/bin/zsh -l\nclear\nprintf '%s\\n\\n' '{hint}'\n{run}\n")
}

/// Open Terminal with the sign-in script (macOS); elsewhere, say what to run.
fn open_terminal(kind: AgentKind) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        let cmd = if kind == AgentKind::Codex { "codex login" } else { "claude auth login" };
        return Err(format!("Open a terminal and run {cmd}"));
    }
    let path = std::env::temp_dir().join(format!("splinx-sign-in-{}-{}.command", kind.id(), std::process::id()));
    std::fs::write(&path, script(kind)).map_err(|e| format!("Couldn't write the sign-in script: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    std::process::Command::new("open").arg("-a").arg("Terminal").arg(&path).spawn().map_err(|e| format!("Couldn't open Terminal: {e}"))?;
    Ok(())
}

/// The sign-in card for the agent in use, unless the chat already ends with one.
pub fn show_card(rt: &mut super::Runtime, kind: AgentKind) {
    rt.auth_needed = true;
    if matches!(rt.entries.last(), Some(Entry::SignIn { resolved: false, .. })) {
        return;
    }
    rt.push(Entry::SignIn { agent: kind, resolved: false });
}

/// Whether a message is a sign-in command meant for a terminal: `/login` (never works in the
/// chat), or `claude` / `codex login` while the agent needs a login.
pub fn is_login_command(text: &str, auth_needed: bool) -> bool {
    let t = text.trim().to_ascii_lowercase();
    matches!(t.as_str(), "/login" | "/logout" | "login")
        || (auth_needed && matches!(t.as_str(), "claude" | "claude /login" | "codex" | "codex login" | "claude login" | "/auth"))
}

/// The method Sign in uses: the one asked for, else one the agent runs itself (not an API key or
/// a gateway, which need settings Splinx doesn't have), else a terminal one (an account login
/// before a console one).
pub fn choose(methods: &[AuthMethod], wanted: Option<&str>) -> Option<AuthMethod> {
    if let Some(w) = wanted {
        return methods.iter().find(|m| m.id == w).cloned();
    }
    let usable = |m: &&AuthMethod| {
        let id = m.id.to_ascii_lowercase();
        !id.contains("api-key") && !id.contains("apikey") && !id.starts_with("gateway")
    };
    let agent = methods.iter().filter(usable).find(|m| m.kind == AuthKind::Agent);
    let terminal = || {
        let mut t = methods.iter().filter(|m| matches!(m.kind, AuthKind::Terminal { .. }));
        let all: Vec<&AuthMethod> = t.by_ref().collect();
        all.iter().find(|m| !m.id.contains("console")).or(all.first()).map(|m| (*m).clone())
    };
    agent.cloned().or_else(terminal)
}

/// The agent's CLI login, for when the adapter offers no method: `(label, shell command)`.
pub fn cli_login(kind: AgentKind) -> Option<(&'static str, String)> {
    let path = splinx_engine::search_path::child_path();
    let has = |name: &str| splinx_engine::search_path::find_in(name, &path).is_some();
    match kind {
        AgentKind::Claude => Some((
            "claude auth login",
            if has("claude") { "claude auth login --claudeai".into() } else { "npx -y @anthropic-ai/claude-code auth login --claudeai".into() },
        )),
        AgentKind::Codex => Some(("codex login", if has("codex") { "codex login".into() } else { "npx -y @openai/codex login".into() })),
        AgentKind::Custom => None,
    }
}

/// Start `action` against the chosen agent in the background.
fn start_run(app: &mut SplinxApp, job: Job, action: AuthAction) -> Result<(), String> {
    let waker = super::session::waker(app);
    #[cfg(test)]
    if app.agent.mock {
        let login = super::session::mock_auth(app);
        let run = AuthRun::with_transport(splinx_agent::mock::start_with(login), action, waker)?;
        app.agent.auth.run = Some((job, run));
        return Ok(());
    }
    let launch = super::session::launch_for(app)?;
    let run = AuthRun::start(launch, action, waker)?;
    app.agent.auth.run = Some((job, run));
    Ok(())
}

/// Ask the agent who is signed in (in the background), for the current agent and mode.
pub fn probe(app: &mut SplinxApp) {
    let k = key(app);
    let a = &mut app.agent.auth;
    if a.key.as_deref() != Some(k.as_str()) {
        a.status = None;
        a.methods.clear();
        a.logout = false;
        a.probed = false;
    }
    a.key = Some(k);
    if let Err(e) = start_run(app, Job::Probe, AuthAction::Probe) {
        log::info!("agent sign-in check: {e}");
    }
}

/// Once a frame: take the background run's news, and check the sign-in when the panel shows
/// for an agent, mode or command it wasn't checked for.
pub fn poll(app: &mut SplinxApp) {
    let mut events = vec![];
    if let Some((_, run)) = &app.agent.auth.run {
        while let Ok(e) = run.events.try_recv() {
            events.push(e);
        }
    }
    for e in events {
        apply(app, e);
    }
    let idle = app.agent.auth.run.is_none() && app.agent.auth.login_shell.is_none();
    if idle && super::panel_shown(app) && !app.ui.agent.command().is_empty() && app.agent.auth.key.as_deref() != Some(key(app).as_str()) {
        probe(app);
    }
}

fn apply(app: &mut SplinxApp, e: AuthEvent) {
    match e {
        AuthEvent::Info { methods, logout, .. } => {
            let a = &mut app.agent.auth;
            a.methods = methods;
            a.logout = logout;
            a.probed = true;
        }
        AuthEvent::Status(s) => {
            if !s.signed_out() {
                // The agent says someone is signed in: an earlier "needs a login" is over.
                app.agent.auth_needed = false;
            }
            app.agent.auth.status = Some(s);
        }
        AuthEvent::Done(result) => {
            let job = app.agent.auth.run.take().map(|(j, _)| j);
            match (job, result) {
                (Some(Job::Probe), r) => {
                    if let Err(e) = r {
                        log::info!("agent sign-in check: {e}");
                    }
                    if std::mem::take(&mut app.agent.auth.sign_in_after_probe)
                        && let Err(e) = sign_in(app, None)
                    {
                        app.agent.push(Entry::Notice { text: e, error: true });
                    }
                }
                (Some(Job::SignIn), Ok(())) => signed_in(app),
                (Some(Job::SignIn), Err(e)) => {
                    app.agent.auth.signing = None;
                    let text = if e.contains("Cancelled") { "Sign-in cancelled".to_string() } else { format!("The sign-in didn't finish: {e}") };
                    app.agent.push(Entry::Notice { text, error: !e.contains("Cancelled") });
                }
                (Some(Job::SignOut), Ok(())) => {
                    let label = app.ui.agent.agent.label();
                    app.agent.push(Entry::Notice { text: format!("Signed out of {label}"), error: false });
                    probe(app);
                }
                (Some(Job::SignOut), Err(e)) => app.agent.push(Entry::Notice { text: format!("Couldn't sign out: {e}"), error: true }),
                (None, _) => {}
            }
        }
    }
}

/// Signed in: the cards lose their buttons, the badge asks again, and the message that hit the
/// missing login goes again on a new session.
fn signed_in(app: &mut SplinxApp) {
    app.agent.auth.signing = None;
    app.agent.auth.status = None;
    let label = app.ui.agent.agent.label();
    app.agent.push(Entry::Notice { text: format!("Signed in to {label}"), error: false });
    // A message hit the missing login (its card is still open): it goes again.
    let resend = app.agent.auth_needed || app.agent.entries.iter().any(|e| matches!(e, Entry::SignIn { resolved: false, .. }));
    for e in app.agent.entries.iter_mut() {
        if let Entry::SignIn { resolved, .. } = e {
            *resolved = true;
        }
    }
    probe(app);
    if resend {
        if let Err(e) = retry_command(app) {
            app.agent.push(Entry::Notice { text: e, error: true });
        }
    } else if app.agent.busy.is_none() {
        // The next message starts a session that uses the new login.
        super::session::disconnect(app);
    }
}

/// `agent.signIn {method?, terminal?, cancel?}`: sign in the agent's own way (see the module
/// docs); `terminal`: open Terminal with its login instead; `cancel`: stop a sign-in under way.
pub fn sign_in_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if p.get("cancel").and_then(Value::as_bool) == Some(true) {
        return Ok(json!({"cancelled": cancel(app)}));
    }
    let kind = app.ui.agent.agent;
    if p.get("terminal").and_then(Value::as_bool) == Some(true) {
        if kind == AgentKind::Custom {
            return Err("A custom agent signs in however its command does".into());
        }
        #[cfg(test)]
        if app.agent.mock {
            return Ok(json!({"opened": false, "script": script(kind)}));
        }
        open_terminal(kind)?;
        app.agent.push(Entry::Notice { text: "Terminal opened: finish signing in there, then send your message again".into(), error: false });
        return Ok(json!({"opened": true}));
    }
    sign_in(app, p.get("method").and_then(Value::as_str))
}

/// Stop a sign-in under way. Returns whether one was.
fn cancel(app: &mut SplinxApp) -> bool {
    let mut was = false;
    if app.agent.auth.running(Job::SignIn) || app.agent.auth.sign_in_after_probe {
        app.agent.auth.run = None;
        app.agent.auth.sign_in_after_probe = false;
        was = true;
    }
    if let Some(id) = app.agent.auth.login_shell.take() {
        super::shell::stop(app, Some(id));
        was = true;
    }
    if was {
        app.agent.auth.signing = None;
        app.agent.push(Entry::Notice { text: "Sign-in cancelled".into(), error: false });
    }
    was
}

/// Start signing in → what was started.
pub fn sign_in(app: &mut SplinxApp, wanted: Option<&str>) -> Result<Value, String> {
    let kind = app.ui.agent.agent;
    if app.agent.auth.running(Job::SignIn) || app.agent.auth.login_shell.is_some() {
        return Ok(json!({"already": true}));
    }
    let current = app.agent.auth.key.as_deref() == Some(key(app).as_str());
    if !current || !app.agent.auth.probed {
        // The methods aren't known yet: ask the agent first, then sign in.
        app.agent.auth.sign_in_after_probe = true;
        if !app.agent.auth.running(Job::Probe) {
            probe(app);
        }
        app.agent.auth.signing = Some(tl!("Starting the sign-in…").to_string());
        return Ok(json!({"started": "probe"}));
    }
    match choose(&app.agent.auth.methods, wanted) {
        Some(m) if m.kind == AuthKind::Agent => {
            start_run(app, Job::SignIn, AuthAction::Authenticate(m.id.clone()))?;
            app.agent.auth.signing = Some(tl!("Finish signing in in your browser…").to_string());
            Ok(json!({"method": m.id, "kind": "agent"}))
        }
        Some(AuthMethod { id, kind: AuthKind::Terminal { args, env }, name, .. }) => {
            let (program, mut argv, mut envs) = terminal_launch(app)?;
            argv.extend(args);
            envs.extend(env);
            let label = format!("{} — {name}", tl!(sign_in_label(kind)));
            let block = super::shell::run_login(app, &label, program, argv, envs);
            started_terminal(app, block);
            Ok(json!({"method": id, "kind": "terminal", "id": block}))
        }
        Some(_) => Err("This sign-in method isn't supported".into()),
        None if wanted.is_some() => Err(format!("The agent has no sign-in method {}", wanted.unwrap_or_default())),
        None => match cli_login(kind) {
            Some((label, command)) => {
                let (sh, flag) =
                    if cfg!(windows) { ("cmd.exe".to_string(), "/C") } else { (std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()), "-c") };
                let block = super::shell::run_login(app, label, sh, vec![flag.into(), command], vec![]);
                started_terminal(app, block);
                Ok(json!({"method": null, "kind": "cli", "id": block}))
            }
            None => Err("The agent offers no sign-in: sign in however its command does".into()),
        },
    }
}

fn started_terminal(app: &mut SplinxApp, block: u64) {
    let a = &mut app.agent.auth;
    a.login_shell = Some(block);
    a.opened_link = false;
    a.signing = Some(tl!("Finish signing in in your browser; paste a code here if it asks for one").to_string());
    app.agent.focus_input = true;
}

/// A process to start: `(program, args, env)`.
type Process = (String, Vec<String>, Vec<(String, String)>);

/// The agent's own command, as a terminal sign-in runs it.
fn terminal_launch(app: &SplinxApp) -> Result<Process, String> {
    #[cfg(test)]
    if app.agent.mock {
        // Tests: the custom command as it is (a fake CLI script).
        let l = splinx_agent::Launch::from_command(&app.ui.agent.command(), "/")?;
        return Ok((l.program, l.args, vec![]));
    }
    Ok(super::session::launch_for(app)?.process())
}

/// The sign-in in block `id` printed a link: open the first one in the browser, unless the
/// program says it opened the browser itself.
pub fn links_found(app: &mut SplinxApp, id: u64, text: &str) {
    if app.agent.auth.login_shell != Some(id) || app.agent.auth.opened_link {
        return;
    }
    let lower = text.to_ascii_lowercase();
    let opened_itself = ["opening browser", "browser didn't open", "browser did not open", "if your browser", "opened your browser"]
        .iter()
        .any(|k| lower.contains(k));
    app.agent.auth.opened_link = true;
    if opened_itself {
        return;
    }
    let url = super::shell::links(text).into_iter().next();
    if let Some(url) = url {
        app.open_url(&url);
    }
}

/// The sign-in in block `id` ended.
pub fn login_finished(app: &mut SplinxApp, id: u64, result: Result<Option<u32>, String>) {
    if app.agent.auth.login_shell != Some(id) {
        return;
    }
    app.agent.auth.login_shell = None;
    // What it printed may hold a pasted code: it goes.
    if let Some(b) = app.agent.entries.iter_mut().rev().find_map(|e| match e {
        Entry::Shell(b) if b.id == id => Some(b),
        _ => None,
    }) {
        b.term = Default::default();
        b.open = false;
    }
    match result {
        Ok(Some(0)) => signed_in(app),
        Ok(code) => {
            app.agent.auth.signing = None;
            let how = code.map_or_else(|| tl!("it was stopped").to_string(), |c| format!("exit {c}"));
            app.agent.push(Entry::Notice { text: format!("The sign-in didn't finish ({how})"), error: true });
        }
        Err(e) => {
            app.agent.auth.signing = None;
            app.agent.push(Entry::Notice { text: format!("The sign-in couldn't start: {e}"), error: true });
        }
    }
}

/// A terminal sign-in waits for what the user types: the block it goes to.
pub fn login_input(app: &SplinxApp) -> Option<u64> {
    let id = app.agent.auth.login_shell?;
    app.agent.shells.iter().any(|(sid, _)| *sid == id).then_some(id)
}

/// Send what the user typed (a code from the sign-in page) to the terminal sign-in. Nothing of it
/// is kept: not in the chat, the history or the ↑ list.
pub fn forward(app: &mut SplinxApp, id: u64, text: &str) -> Result<Value, String> {
    let mut bytes = text.trim().as_bytes().to_vec();
    bytes.push(b'\r');
    super::shell::write(app, id, &bytes)?;
    app.agent.push(Entry::Notice { text: tl!("Sent to the sign-in").to_string(), error: false });
    Ok(json!({"forwarded": true}))
}

/// `agent.signOut`: the agent's own logout.
pub fn sign_out_command(app: &mut SplinxApp) -> Result<Value, String> {
    let current = app.agent.auth.key.as_deref() == Some(key(app).as_str());
    if current && app.agent.auth.probed && !app.agent.auth.logout {
        return Err(format!("{} can't sign out from here", app.ui.agent.agent.label()));
    }
    super::session::disconnect(app);
    start_run(app, Job::SignOut, AuthAction::Logout)?;
    app.agent.auth.status = None;
    Ok(json!({"started": true}))
}

/// `agent.authStatus {refresh?}`: who the agent is signed in as (`refresh`: ask it again).
pub fn status_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if p.get("refresh").and_then(Value::as_bool) == Some(true) && app.agent.auth.run.is_none() {
        probe(app);
    }
    Ok(status_json(app))
}

/// The sign-in state for `agent.status` / `agent.authStatus`.
pub fn status_json(app: &SplinxApp) -> Value {
    let a = &app.agent.auth;
    let badge = match a.badge(app.agent.auth_needed) {
        Badge::Checking => "checking",
        Badge::SignedIn { .. } => "signedIn",
        Badge::ApiKey(_) => "apiKey",
        Badge::SignedOut => "signedOut",
        Badge::Unknown => "unknown",
    };
    json!({
        "state": badge,
        "label": a.status.as_ref().map(|s| s.label.clone()),
        "email": a.status.as_ref().and_then(|s| s.email.clone()),
        "methods": a.methods.iter().map(|m| json!({"id": m.id, "name": m.name, "type": if m.kind == AuthKind::Agent { "agent" } else { "terminal" }})).collect::<Vec<_>>(),
        "logout": a.logout,
        "signingIn": a.signing,
        "terminal": a.login_shell,
        "checking": a.running(Job::Probe),
    })
}

/// `agent.retry`: start the session again and send the last message again.
pub fn retry_command(app: &mut SplinxApp) -> Result<Value, String> {
    let last = app.agent.entries.iter().rev().find_map(|e| match e {
        Entry::User { text, .. } if !is_login_command(text, true) => Some(text.clone()),
        _ => None,
    });
    for e in app.agent.entries.iter_mut() {
        if let Entry::SignIn { resolved, .. } = e {
            *resolved = true;
        }
    }
    app.agent.auth_needed = false;
    super::session::disconnect(app);
    let Some(text) = last else {
        app.agent.push(Entry::Notice { text: "The next message starts the agent again".into(), error: false });
        return Ok(json!({"resent": false}));
    };
    app.agent.push(Entry::Notice { text: "Sending your message again…".into(), error: false });
    super::session::prompt(app, vec![splinx_agent::PromptPart::Text(text)])?;
    Ok(json!({"resent": true}))
}

/// What a click on the card asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    SignIn,
    UseKey,
    UseAccount,
    Retry,
    /// Sign in in Terminal instead (the last resort).
    Terminal,
    Cancel,
}

/// Draw the card. `signing`: a sign-in under way (what to say about it).
pub fn draw(ui: &mut egui::Ui, kind: AgentKind, account: Account, resolved: bool, signing: Option<&str>, actions: &mut Vec<super::view::Action>) {
    use egui::{CornerRadius, Margin, RichText, Sense, Stroke, vec2};
    let t = crate::theme::Tokens::get(ui.ctx());
    let present = key_present(kind);
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, if resolved { t.divider } else { t.warning }))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                crate::icons::paint(ui, "lock", r, if resolved { t.text_dim } else { t.warning });
                let title = format!("{} {}", kind.label(), crate::i18n::t("isn't signed in"));
                ui.label(RichText::new(title).font(crate::theme::semibold(12.5)).color(t.text_strong));
            });
            if resolved {
                return;
            }
            ui.add(egui::Label::new(RichText::new(detail(kind, account, present)).size(12.0).color(t.text)).wrap());
            if let Some(what) = signing {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    super::view::spinner(ui, r.center(), 5.0, t.accent);
                    ui.label(RichText::new(what).size(12.0).color(t.text_dim));
                    if button(ui, tl!("Cancel"), false, true).clicked() {
                        actions.push(super::view::Action::SignIn(CardAction::Cancel));
                    }
                });
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let tip = tl!("Runs the agent's own sign-in: your browser opens, you approve, and the panel goes on");
                if button(ui, tl!(sign_in_label(kind)), true, true).on_hover_text(tip).clicked() {
                    actions.push(super::view::Action::SignIn(CardAction::SignIn));
                }
                match account {
                    Account::Subscription if !kind.key_vars().is_empty() => {
                        let vars = kind.key_vars().join(" / ");
                        let tip = if present {
                            format!("{} {vars} {}", tl!("Bills the API key in"), tl!("from Splinx's environment"))
                        } else {
                            format!("{vars} {}", tl!("isn't set in Splinx's environment. Apps opened from the Dock don't load ~/.zshrc: open Splinx from a terminal to use a key."))
                        };
                        if button(ui, tl!("Use API key instead"), false, present).on_hover_text(tip).clicked() && present {
                            actions.push(super::view::Action::SignIn(CardAction::UseKey));
                        }
                    }
                    Account::ApiKey => {
                        if button(ui, tl!("Use my account instead"), false, true).clicked() {
                            actions.push(super::view::Action::SignIn(CardAction::UseAccount));
                        }
                    }
                    Account::Subscription => {}
                }
                if button(ui, tl!("Retry"), false, true).on_hover_text(tl!("Starts the agent again and resends your last message")).clicked() {
                    actions.push(super::view::Action::SignIn(CardAction::Retry));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(tl!("Splinx never reads, stores or shows credentials.")).size(11.0).color(t.text_dim));
                if kind != AgentKind::Custom {
                    let link = ui.add(egui::Label::new(RichText::new(tl!("Sign in in Terminal instead")).size(11.0).color(t.accent)).sense(Sense::click()));
                    if link.on_hover_text(tl!("Opens Terminal with the agent's own login")).clicked() {
                        actions.push(super::view::Action::SignIn(CardAction::Terminal));
                    }
                }
            });
        });
}

/// A rounded button of the card (dimmed when disabled).
pub fn button(ui: &mut egui::Ui, label: &str, primary: bool, enabled: bool) -> egui::Response {
    use egui::{Color32, CornerRadius, Sense, Stroke, StrokeKind, vec2};
    let t = crate::theme::Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap(label.to_string(), crate::theme::semibold(12.0), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
    let (fill, fg) = match (primary, enabled) {
        (true, _) => (if resp.hovered() { t.accent } else { t.accent_strong }, Color32::WHITE),
        (false, true) => (if resp.hovered() { t.hover } else { t.button }, t.text_strong),
        (false, false) => (t.button, t.text_disabled),
    };
    ui.painter().rect_filled(rect, CornerRadius::same(13), fill);
    if !primary {
        ui.painter().rect_stroke(rect, CornerRadius::same(13), Stroke::new(1.0, t.button_border), StrokeKind::Inside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_errors_are_recognised() {
        assert!(is_auth_error("Authentication required"));
        assert!(is_auth_error("Internal error: Invalid API key · Please run /login"));
        assert!(is_auth_error("{\"type\":\"authentication_error\"}"));
        assert!(!is_auth_error("Rate limit exceeded"));
        assert!(!is_auth_error("No such file or directory"));
    }

    #[test]
    fn login_commands_are_caught() {
        assert!(is_login_command(" /login ", false));
        assert!(!is_login_command("claude", false), "only while signed out");
        assert!(is_login_command("Claude", true));
        assert!(is_login_command("codex login", true));
        assert!(!is_login_command("log in to the claude website and draw", true));
    }

    #[test]
    fn the_card_says_what_is_missing() {
        let d = detail(AgentKind::Claude, Account::ApiKey, false);
        assert_eq!(
            d,
            "API key mode, but ANTHROPIC_API_KEY / ANTHROPIC_AUTH_TOKEN isn't set in Splinx's environment — apps opened from the Dock don't load ~/.zshrc; sign in with your account or open Splinx from a terminal."
        );
        assert!(detail(AgentKind::Claude, Account::Subscription, false).contains("your browser opens"));
        assert!(detail(AgentKind::Codex, Account::Subscription, true).contains("ChatGPT"));
        assert!(detail(AgentKind::Codex, Account::ApiKey, true).contains("refused"));
    }

    #[test]
    fn the_terminal_script_runs_the_agents_own_login() {
        let s = script(AgentKind::Claude);
        assert!(s.starts_with("#!/bin/zsh -l\n") && s.contains("claude auth login --claudeai"), "{s}");
        assert!(s.contains("npx -y @anthropic-ai/claude-code"), "works without a global install");
        let c = script(AgentKind::Codex);
        assert!(c.contains("codex login") && c.contains("npx -y @openai/codex login"), "{c}");
        assert!(!s.contains("KEY") && !c.contains("KEY"), "no credentials anywhere");
    }

    fn method(id: &str, terminal: bool) -> AuthMethod {
        AuthMethod {
            id: id.into(),
            name: id.into(),
            description: None,
            kind: if terminal { AuthKind::Terminal { args: vec!["--cli".into()], env: vec![] } } else { AuthKind::Agent },
        }
    }

    #[test]
    fn sign_in_picks_the_agents_own_login() {
        // Claude Code: two terminal methods, the account one first.
        let claude = [method("console-login", true), method("claude-ai-login", true)];
        assert_eq!(choose(&claude, None).map(|m| m.id), Some("claude-ai-login".into()));
        // Codex: the API key and gateway methods need settings; ChatGPT runs in the agent.
        let codex = [method("api-key", false), method("chat-gpt", false), method("gateway", false)];
        assert_eq!(choose(&codex, None).map(|m| m.id), Some("chat-gpt".into()));
        assert_eq!(choose(&codex, Some("api-key")).map(|m| m.id), Some("api-key".into()), "asked for by name");
        assert_eq!(choose(&[method("api-key", false)], None), None, "nothing usable: the CLI login");
        assert_eq!(choose(&[], Some("x")), None);
        assert!(cli_login(AgentKind::Codex).is_some_and(|(_, c)| c.contains("codex login") || c.contains("@openai/codex login")));
        assert!(cli_login(AgentKind::Custom).is_none());
    }

    #[test]
    fn the_badge_reads_the_agents_state() {
        let mut a = AuthState::default();
        assert_eq!(a.badge(false), Badge::Unknown);
        a.status = Some(AuthStatus { kind: "account".into(), label: "Claude Max".into(), email: Some("me@example.org".into()), detail: None });
        assert_eq!(a.badge(false), Badge::SignedIn { label: "Claude Max".into(), email: Some("me@example.org".into()) });
        assert_eq!(a.badge(true), Badge::SignedOut, "a refused turn wins");
        a.status =
            Some(AuthStatus { kind: "api_key".into(), label: "Anthropic API key".into(), email: None, detail: Some("ANTHROPIC_API_KEY".into()) });
        assert_eq!(a.badge(false), Badge::ApiKey(Some("ANTHROPIC_API_KEY".into())));
        a.status = Some(AuthStatus { kind: "none".into(), label: "Not logged in".into(), email: None, detail: None });
        assert_eq!(a.badge(false), Badge::SignedOut);
    }
}
