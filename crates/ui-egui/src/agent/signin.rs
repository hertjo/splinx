//! Signing in: when the agent reports that it needs a login, the chat shows a card instead of an
//! error: "Claude Code isn't signed in" with Sign in… (a Terminal window running the agent's own
//! login), Use API key instead and Retry. Splinx never reads, stores or shows credentials: the
//! agents keep their own logins, and an API key only passes through from Splinx's environment.

use serde_json::{Value, json};

use super::transcript::Entry;
use super::{Account, AgentKind};
use crate::SplinxApp;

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

/// What the card says about the sign-in mode.
pub fn detail(kind: AgentKind, account: Account, present: bool) -> String {
    let vars = kind.key_vars().join(" / ");
    match account {
        Account::ApiKey if !present => format!(
            "API key mode, but {vars} isn't set in Splinx's environment — apps opened from the Dock don't load ~/.zshrc; sign in with your account or open Splinx from a terminal."
        ),
        Account::ApiKey => format!("The API key in {vars} was refused. Check it, or sign in with your account instead."),
        Account::Subscription => match kind {
            AgentKind::Codex => "Sign in once in a terminal: run codex login there, then press Retry.".into(),
            _ => "Sign in once in a terminal, not in this chat: run claude there and type /login, then press Retry.".into(),
        },
    }
}

/// The script Sign in… runs in Terminal: the agent's own login, with a hint first.
pub fn script(kind: AgentKind) -> String {
    let (hint, run) = match kind {
        AgentKind::Codex => (
            "Signing in to Codex. Follow the steps below, then go back to Splinx and press Retry.",
            "if command -v codex >/dev/null 2>&1; then codex login; else npx -y @openai/codex login; fi",
        ),
        _ => (
            "Claude Code starts below. Type /login and follow the steps, then go back to Splinx and press Retry.",
            "if command -v claude >/dev/null 2>&1; then claude; else npx -y @anthropic-ai/claude-code; fi",
        ),
    };
    format!("#!/bin/zsh -l\nclear\nprintf '%s\\n\\n' '{hint}'\n{run}\n")
}

/// Open Terminal with the sign-in script (macOS); elsewhere, say what to run.
fn open_terminal(kind: AgentKind) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        let cmd = if kind == AgentKind::Codex { "codex login" } else { "claude, then /login" };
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

/// `agent.signIn`: open Terminal with the agent's own login → `{opened}`.
pub fn sign_in_command(app: &mut SplinxApp) -> Result<Value, String> {
    let kind = app.ui.agent.agent;
    if kind == AgentKind::Custom {
        return Err("A custom agent signs in however its command does".into());
    }
    #[cfg(test)]
    if app.agent.mock {
        return Ok(json!({"opened": false, "script": script(kind)}));
    }
    open_terminal(kind)?;
    let hint = match kind {
        AgentKind::Codex => "Terminal opened: finish codex login there, then press Retry",
        _ => "Terminal opened: type /login in Claude Code there, then press Retry",
    };
    app.agent.push(Entry::Notice { text: hint.into(), error: false });
    Ok(json!({"opened": true}))
}

/// `agent.retry`: start the session again and send the last message again.
pub fn retry_command(app: &mut SplinxApp) -> Result<Value, String> {
    let last = app.agent.entries.iter().rev().find_map(|e| match e {
        Entry::User { text, .. } => Some(text.clone()),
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
    app.agent.push(Entry::Notice { text: "Retrying…".into(), error: false });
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
}

/// Draw the card.
pub fn draw(ui: &mut egui::Ui, kind: AgentKind, account: Account, resolved: bool, actions: &mut Vec<super::view::Action>) {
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
            ui.add(egui::Label::new(RichText::new(detail(kind, account, present)).size(12.0).color(t.text)).wrap());
            if resolved {
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if button(ui, tl!("Sign in…"), true, true).on_hover_text(tl!("Opens Terminal with the agent's own login")).clicked() {
                    actions.push(super::view::Action::SignIn(CardAction::SignIn));
                }
                match account {
                    Account::Subscription => {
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
                }
                if button(ui, tl!("Retry"), false, true).on_hover_text(tl!("Starts the agent again and resends your last message")).clicked() {
                    actions.push(super::view::Action::SignIn(CardAction::Retry));
                }
            });
            if account == Account::Subscription && !present {
                let vars = kind.key_vars().join(" / ");
                ui.label(RichText::new(format!("{} {vars} {}", tl!("No API key:"), tl!("isn't set in Splinx's environment."))).size(11.0).color(t.text_dim));
            }
            ui.label(RichText::new(tl!("Splinx never reads, stores or shows credentials.")).size(11.0).color(t.text_dim));
        });
}

/// A rounded button of the card (dimmed when disabled).
fn button(ui: &mut egui::Ui, label: &str, primary: bool, enabled: bool) -> egui::Response {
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
        assert!(detail(AgentKind::Claude, Account::Subscription, false).contains("run claude there and type /login"));
        assert!(detail(AgentKind::Codex, Account::Subscription, true).contains("codex login"));
        assert!(detail(AgentKind::Codex, Account::ApiKey, true).contains("refused"));
    }

    #[test]
    fn the_terminal_script_runs_the_agents_own_login() {
        let s = script(AgentKind::Claude);
        assert!(s.starts_with("#!/bin/zsh -l\n") && s.contains("Type /login") && s.contains("then claude;"), "{s}");
        assert!(s.contains("npx -y @anthropic-ai/claude-code"), "works without a global install");
        let c = script(AgentKind::Codex);
        assert!(c.contains("codex login") && c.contains("npx -y @openai/codex login"), "{c}");
        assert!(!s.contains("KEY") && !c.contains("KEY"), "no credentials anywhere");
    }
}
