//! The agent panel's workspace (`splinx_engine::agent_workspace`): the folder sessions work in
//! unless the user picks another one, holding the generated `CLAUDE.md` / `AGENTS.md` and the
//! Agent Skills, brought up to date with the house style (`style.json`) when a session starts.

use std::path::PathBuf;

use splinx_engine::agent_workspace as ws;

use crate::SplinxApp;

/// The support folder: in tests a temporary one, so tests never touch the user's.
pub fn support() -> Option<PathBuf> {
    #[cfg(test)]
    {
        Some(test_support())
    }
    #[cfg(not(test))]
    {
        ws::support_dir()
    }
}

/// The tests' support folder: one per test process, shared by its tests, so no test can remove
/// it when it ends. Instead the first use removes the folders earlier runs left (over an hour old).
#[cfg(test)]
fn test_support() -> PathBuf {
    const PREFIX: &str = "splinx-test-support-";
    static SWEEP: std::sync::Once = std::sync::Once::new();
    let tmp = std::env::temp_dir();
    let mine = format!("{PREFIX}{}", std::process::id());
    SWEEP.call_once(|| {
        for e in std::fs::read_dir(&tmp).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 3600);
            if name.starts_with(PREFIX) && name != mine && old {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    });
    tmp.join(mine)
}

/// The default working folder.
pub fn dir() -> Option<PathBuf> {
    support().map(|d| d.join(ws::WORKSPACE))
}

/// The house style's file.
pub fn style_path() -> Option<PathBuf> {
    support().map(|d| d.join(ws::STYLE_FILE))
}

/// Whether `dir` is the workspace.
pub fn is_workspace(dir: &str) -> bool {
    self::dir().is_some_and(|w| std::path::Path::new(dir) == w)
}

/// The working folder, ready to work in: the workspace is created and its files written when it
/// is the folder; one that can't be made falls back to the document's folder, else home.
pub fn prepare(app: &SplinxApp) -> String {
    let dir = super::working_dir(app);
    if !is_workspace(&dir) {
        return dir;
    }
    match (self::dir(), style_path()) {
        (Some(d), Some(style)) if ws::ensure_workspace(&d, &style, &machine(app)).is_ok() => dir,
        _ => super::fallback_dir(app),
    }
}

/// Where Splinx's own files are here (for the project instructions): the package and the Python command the
/// Script panel uses, and `splinx-cli`.
fn machine(app: &SplinxApp) -> ws::Machine {
    let cli = super::canvas::splinx_cli().map(|p| p.to_string_lossy().into_owned());
    let Some(command) = app.services.python_command.as_ref() else { return ws::Machine { cli, ..Default::default() } };
    let c = command(&crate::script::job(app, app.control_port.unwrap_or(0)));
    let package = c
        .env
        .iter()
        .find(|(k, _)| k == "PYTHONPATH")
        .and_then(|(_, v)| std::env::split_paths(v).find(|p| p.join("splinx").is_dir()))
        .map(|p| p.to_string_lossy().into_owned());
    let quote = |a: &str| if a.contains(' ') { format!("\"{a}\"") } else { a.to_string() };
    let python = std::iter::once(c.program.as_str()).chain(c.args.iter().map(String::as_str)).map(quote).collect::<Vec<_>>().join(" ");
    ws::Machine { package, python: Some(python), cli }
}

/// Splinx's Python package folder here (the agent reads its examples without asking).
pub fn package(app: &SplinxApp) -> Option<String> {
    machine(app).package
}

/// What the first message says about the workspace's instructions: agents that load them from
/// their folder (Claude Code) are told they are there; others are told where to read them.
pub fn note(kind: super::AgentKind, cwd: &str) -> Option<String> {
    let w = dir()?;
    if !w.join("CLAUDE.md").is_file() {
        return None;
    }
    let skills = ws::SKILLS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ");
    let at = w.to_string_lossy();
    Some(if kind == super::AgentKind::Claude && is_workspace(cwd) {
        format!(
            "Your working folder is Splinx's agent workspace: its CLAUDE.md (packs, workflow, checklist, the user's house style) and its skills ({skills}) are your instructions; use the skill that fits the task."
        )
    } else {
        format!(
            "Before you start, read Splinx's project instructions at {at}/CLAUDE.md (packs, workflow, checklist, the user's house style) and the skill that fits the task at {at}/.claude/skills/<name>/SKILL.md ({skills})."
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_folder_is_the_workspace_and_is_prepared() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        let d = super::super::working_dir(&app);
        assert!(is_workspace(&d), "{d}");
        assert_eq!(prepare(&app), d);
        assert!(std::path::Path::new(&d).join(".claude/skills/splinx-animation/SKILL.md").is_file());
        assert!(style_path().unwrap().is_file());
        let claude = note(super::super::AgentKind::Claude, &d).unwrap();
        assert!(
            claude.contains("splinx-chemistry")
                && claude.contains("splinx-math")
                && claude.contains("splinx-math-prob")
                && !claude.contains("read Splinx's"),
            "{claude}"
        );
        let codex = note(super::super::AgentKind::Codex, &d).unwrap();
        assert!(codex.contains("/CLAUDE.md") && codex.contains("SKILL.md"), "{codex}");
        // A folder the user chose is left as it is.
        app.ui.agent.working_dir = Some("/tmp".into());
        assert_eq!(prepare(&app), "/tmp");
        assert!(note(super::super::AgentKind::Claude, "/tmp").unwrap().contains("read Splinx's"));
    }
}
