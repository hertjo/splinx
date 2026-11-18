//! The agent and the open document: Splinx's own MCP server (`splinx-cli mcp`, connected to this
//! app's control port) is handed to every session, so the agent can read the document and act
//! on it live. Tools that only read (inspect, screenshot) run freely; every tool that changes
//! the canvas asks first unless the user allowed that tool for the session. Context chips
//! (`@document`, `@selection`, `@script`) attach what the user points at to a message.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use splinx_agent::{McpServer, PromptPart};

use crate::SplinxApp;

/// The MCP server's name in the agent (its tools show as `mcp__splinx__<tool>`).
pub const SERVER: &str = "splinx";

/// Splinx MCP tools that only read: they never need the user's approval.
pub const READ_ONLY_TOOLS: &[&str] = &[
    "list_commands",
    "inspect_document",
    "check_layout",
    "inspect_ui",
    "screenshot",
    "script_status",
    "script_get",
    "python_help",
    "ask_user",
    "timeline_contact_sheet",
    "check_animation",
    "find_examples",
    "get_example",
    // Only computes a palette from colours the agent found (a swatch card in a temporary folder).
    "propose_palette",
    // These only change what the app shows (a panel, the timeline's frame or playback), never a
    // document: a card for them only made the agent wait (194 s for the first `open_panel`).
    "open_panel",
    "timeline_control",
    // The Deck view: showing a deck or a slide and reading it (deck_rebuild runs Python and asks).
    "deck_open",
    "deck_goto",
    "deck_status",
    "deck_sheet",
    "deck_notes",
];

/// Splinx tools a session allows once the user allowed another one for it: `script_profile`
/// runs the Script panel's script (the one `script_run` put there) headless, touching nothing.
const ALLOWED_WITH: &[(&str, &str)] = &[("script_profile", "script_run")];

/// Characters of one attached context, at most.
const MAX_CONTEXT: usize = 60_000;
/// Objects of the selection described in full, at most.
const MAX_SELECTED: usize = 25;

/// What a context chip attaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Chip {
    Document,
    Selection,
    Script,
}

impl Chip {
    pub const ALL: [Chip; 3] = [Chip::Document, Chip::Selection, Chip::Script];

    pub fn id(self) -> &'static str {
        match self {
            Chip::Document => "document",
            Chip::Selection => "selection",
            Chip::Script => "script",
        }
    }

    pub fn from_id(id: &str) -> Option<Chip> {
        let id = id.trim().trim_start_matches('@');
        Chip::ALL.into_iter().find(|c| c.id().eq_ignore_ascii_case(id))
    }

    pub fn icon(self) -> &'static str {
        match self {
            Chip::Document => "file-text",
            Chip::Selection => "mouse-pointer-2",
            Chip::Script => "code",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Chip::Document => "The active document's layers and objects",
            Chip::Selection => "The selected objects in full",
            Chip::Script => "The Script panel's Python script",
        }
    }
}

/// `splinx-cli` next to this app's binary (also inside the macOS bundle), else on the PATH.
pub fn splinx_cli() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "splinx-cli.exe" } else { "splinx-cli" };
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(exe))).filter(|p| p.is_file());
    beside.or_else(|| splinx_engine::search_path::find_in("splinx-cli", &splinx_engine::search_path::child_path()))
}

/// Splinx's MCP server for a session, connected to this app (its control server is started on
/// demand, localhost only).
pub fn mcp_server(app: &mut SplinxApp) -> Result<McpServer, String> {
    // Which agent runs it: `ask_user` waits less per call for clients that cancel slow tools.
    let agent = app.ui.agent.agent.id().to_string();
    let cli = splinx_cli().ok_or("splinx-cli wasn't found next to the app or on the PATH")?;
    let port = crate::script::ensure_control(app)?;
    Ok(McpServer {
        name: SERVER.into(),
        command: cli.to_string_lossy().into_owned(),
        args: vec!["mcp".into(), "--connect".into(), format!("127.0.0.1:{port}")],
        env: vec![("SPLINX_AGENT".into(), agent)],
    })
}

/// The Splinx tool a tool call runs (`mcp__splinx__draw_shape`, `splinx/draw_shape`… →
/// `draw_shape`), if it is one.
pub fn splinx_tool(name: &str) -> Option<&str> {
    let n = name.trim();
    for prefix in ["mcp__splinx__", "splinx__", "splinx/", "splinx."] {
        if let Some(rest) = n.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    None
}

/// A tool's title as the chat shows it: MCP tool names (`mcp__splinx__set_paint`) read
/// `Splinx: Set paint`; other titles stay as they are.
pub fn display_title(title: &str) -> String {
    let t = title.trim();
    let (server, tool) = match t.strip_prefix("mcp__").and_then(|r| r.split_once("__")) {
        Some((s, tool)) => (s, tool),
        None => return t.to_string(),
    };
    let human = |s: &str| {
        let s = s.replace(['_', '-'], " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    let server = if server == SERVER { "Splinx".to_string() } else { human(server) };
    format!("{server}: {}", human(tool))
}

/// Whether a permission request may be granted without asking: a Splinx tool that only reads.
pub fn auto_allowed(name: Option<&str>, title: &str) -> bool {
    name.or(Some(title)).and_then(splinx_tool).is_some_and(|t| READ_ONLY_TOOLS.contains(&t))
}

/// Whether the session's allowed tools (their [`session_key`]s) cover this one: it is among them,
/// or it is allowed together with one of them ([`ALLOWED_WITH`]).
pub fn session_allows(allowed: &std::collections::HashSet<String>, key: &str) -> bool {
    allowed.contains(key)
        || splinx_tool(key).is_some_and(|t| {
            ALLOWED_WITH.iter().filter(|(tool, _)| *tool == t).any(|(_, with)| allowed.iter().any(|k| splinx_tool(k) == Some(*with)))
        })
}

/// What identifies "the same tool" for Allow for session: its name, else its title.
pub fn session_key(name: Option<&str>, title: &str) -> String {
    name.filter(|n| !n.is_empty()).unwrap_or(title).to_string()
}

fn capped(s: String) -> String {
    if s.chars().count() <= MAX_CONTEXT {
        return s;
    }
    let mut out: String = s.chars().take(MAX_CONTEXT).collect();
    out.push_str("\n… (cut)");
    out
}

/// The text a chip attaches, now.
pub fn context(app: &mut SplinxApp, chip: Chip) -> Result<String, String> {
    match chip {
        Chip::Document => {
            let v = app.run("document.inspect", json!({}))?;
            Ok(capped(format!("The active Splinx document (document.inspect):\n{}", serde_json::to_string_pretty(&v).unwrap_or_default())))
        }
        Chip::Selection => {
            let ids: Vec<u64> = app.session.active().map(|d| d.selection.objects.iter().map(|id| id.0).collect()).unwrap_or_default();
            if ids.is_empty() {
                return Ok("Nothing is selected in the active document.".into());
            }
            let mut objects = vec![];
            for id in ids.iter().take(MAX_SELECTED) {
                if let Ok(v) = app.session.execute("document.node", &json!({"id": id})) {
                    objects.push(v);
                }
            }
            let more = ids.len().saturating_sub(MAX_SELECTED);
            let note = if more > 0 { format!("\n({more} more selected objects not shown)") } else { String::new() };
            Ok(capped(format!(
                "The selection in the active Splinx document ({} objects):\n{}{note}",
                ids.len(),
                serde_json::to_string_pretty(&Value::Array(objects)).unwrap_or_default()
            )))
        }
        Chip::Script => {
            let s = &app.ui.script;
            Ok(capped(format!("The Script panel's script ({}):\n```python\n{}\n```", s.name(), s.text)))
        }
    }
}

/// The chips a message names (`@document`, `@selection`, `@script` as words) and the ones the
/// composer holds, without repeats.
pub fn chips_for(text: &str, held: &[Chip]) -> Vec<Chip> {
    let mut out: Vec<Chip> = held.to_vec();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | ';' | ':' | '(' | ')' | '?' | '!')) {
        if let Some(rest) = word.strip_prefix('@')
            && let Some(chip) = Chip::from_id(rest)
            && !out.contains(&chip)
        {
            out.push(chip);
        }
    }
    out
}

/// The parts a message's chips add.
pub fn context_parts(app: &mut SplinxApp, chips: &[Chip]) -> Vec<PromptPart> {
    chips
        .iter()
        .map(|c| {
            let text = context(app, *c).unwrap_or_else(|e| format!("({} unavailable: {e})", c.id()));
            PromptPart::Resource { uri: format!("splinx://context/{}", c.id()), mime: Some("text/plain".into()), text }
        })
        .collect()
}

/// What the first message of a session tells the agent about where it is; `workspace` says where
/// its project instructions and skills are ([`super::workspace::note`]).
pub fn intro(canvas: bool, workspace: Option<&str>) -> PromptPart {
    let tools = if canvas {
        "The `splinx` MCP server's tools act on the open document live (inspect_document, screenshot, draw_shape, run_command, …). Reading is free; every change asks the user first. Follow the guide in the server's instructions: animations, sliders and data-driven figures are Python scripts (`from splinx import draw as sx`) run with script_run, so they play in the Script panel's timeline; before writing one, call find_examples and adapt the closest example; after building or editing a figure, run check_layout and fix what it finds; before finishing an animation, review it with timeline_contact_sheet and check_animation; never render frames or GIFs with other tools or open a browser; export an animation with timeline_export, never by rewriting or re-running the script. Before non-trivial work whose request leaves real choices open (style, palette, layout, length, scope…), ask with a structured question tool (AskUserQuestion, else the server's ask_user) with 2–4 options and your recommendation first; when blocked, ask rather than work around it."
    } else {
        "Splinx's canvas tools are not connected in this session."
    };
    PromptPart::Resource {
        uri: "splinx://context/app".into(),
        mime: Some("text/plain".into()),
        text: format!(
            "You are chatting in the Agent panel of Splinx, a vector illustration app. {tools} Attached context (the document, the selection, the Script panel's Python script) comes as resources. The Script panel runs Python figures with the `splinx` package against the app.{}",
            workspace.map(|w| format!(" {w}")).unwrap_or_default()
        ),
    }
}

/// `agent.attach {what, on?}`: add or remove a chip.
pub fn attach_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let chip = p.get("what").and_then(Value::as_str).and_then(Chip::from_id).ok_or("what must be document, selection or script")?;
    let held = app.agent.chips.contains(&chip);
    let on = match p.get("on") {
        None | Some(Value::Null) => !held,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("on must be true or false".into()),
    };
    if on && !held {
        app.agent.chips.push(chip);
    } else if !on {
        app.agent.chips.retain(|c| *c != chip);
    }
    Ok(json!({"chips": app.agent.chips.iter().map(|c| c.id()).collect::<Vec<_>>()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_profile_is_allowed_with_script_run() {
        let mut allowed = std::collections::HashSet::new();
        assert!(!session_allows(&allowed, "mcp__splinx__script_profile"));
        allowed.insert("mcp__splinx__script_run".to_string());
        assert!(session_allows(&allowed, "mcp__splinx__script_run"));
        assert!(session_allows(&allowed, "mcp__splinx__script_profile"), "it runs the script script_run put in the panel");
        assert!(!session_allows(&allowed, "mcp__splinx__draw_shape"));
        assert!(!session_allows(&allowed, "Bash"));
        // Only that way round: allowing the profile doesn't allow running scripts in the app.
        let profile_only: std::collections::HashSet<String> = ["mcp__splinx__script_profile".to_string()].into();
        assert!(!session_allows(&profile_only, "mcp__splinx__script_run"));
    }

    #[test]
    fn splinx_tools_are_recognised_and_read_only_ones_run_freely() {
        assert_eq!(splinx_tool("mcp__splinx__draw_shape"), Some("draw_shape"));
        assert_eq!(splinx_tool("Bash"), None);
        assert!(auto_allowed(Some("mcp__splinx__screenshot"), "Screenshot"));
        assert!(auto_allowed(None, "mcp__splinx__inspect_document"));
        assert!(!auto_allowed(Some("mcp__splinx__draw_shape"), "Draw"));
        assert!(auto_allowed(Some("mcp__splinx__python_help"), "Python API help"));
        assert!(auto_allowed(Some("mcp__splinx__timeline_contact_sheet"), "Timeline contact sheet"));
        assert!(auto_allowed(Some("mcp__splinx__check_animation"), "Check animation"));
        assert!(auto_allowed(Some("mcp__splinx__find_examples"), "Find examples"));
        assert!(auto_allowed(Some("mcp__splinx__get_example"), "Get example"));
        assert!(auto_allowed(Some("mcp__splinx__propose_palette"), "Propose palette"), "it only computes");
        assert!(!auto_allowed(Some("mcp__splinx__script_run"), "Run script"), "running a script changes the canvas: it asks");
        assert!(auto_allowed(Some("mcp__splinx__open_panel"), "Open panel"), "showing a panel needs no approval");
        assert!(auto_allowed(Some("mcp__splinx__timeline_control"), "Timeline control"));
        assert!(!auto_allowed(Some("mcp__splinx__script_profile"), "Profile script"), "it runs code: asked unless script_run is allowed");
        for tool in ["deck_open", "deck_goto", "deck_status", "deck_sheet"] {
            assert!(auto_allowed(Some(&format!("mcp__splinx__{tool}")), tool), "{tool} only shows or reads");
        }
        assert!(!auto_allowed(Some("mcp__splinx__deck_rebuild"), "Rebuild deck"), "a rebuild runs Python and TeX: it asks");
        assert!(!auto_allowed(Some("Bash"), "ls"));
        assert_eq!(session_key(Some("mcp__splinx__draw_shape"), "Draw a star"), "mcp__splinx__draw_shape");
        assert_eq!(session_key(None, "touch x"), "touch x");
        assert_eq!(display_title("mcp__splinx__set_paint"), "Splinx: Set paint");
        assert_eq!(display_title("mcp__my-db__run_query"), "My db: Run query");
        assert_eq!(display_title("Edit notes.txt"), "Edit notes.txt");
    }

    #[test]
    fn the_first_message_says_to_ask_first() {
        let PromptPart::Resource { text, .. } = intro(true, None) else { panic!() };
        assert!(text.contains("AskUserQuestion") && text.contains("ask_user") && text.contains("when blocked"), "{text}");
        let PromptPart::Resource { text, .. } = intro(true, Some("Read CLAUDE.md.")) else { panic!() };
        assert!(text.ends_with(" Read CLAUDE.md."), "{text}");
    }

    #[test]
    fn chips_come_from_words_and_the_composer() {
        assert_eq!(chips_for("look at @selection, and @Document.", &[]), vec![Chip::Selection, Chip::Document]);
        assert_eq!(chips_for("mail me@example.com about @script", &[Chip::Script]), vec![Chip::Script]);
        assert_eq!(Chip::from_id("@script"), Some(Chip::Script));
    }

    #[test]
    fn contexts_describe_what_they_attach() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        assert!(context(&mut app, Chip::Selection).unwrap().contains("Nothing is selected"));
        app.run("file.new", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": 1, "y": 2, "width": 30, "height": 40})).unwrap();
        let doc = context(&mut app, Chip::Document).unwrap();
        assert!(doc.contains("document.inspect"));
        let sel = context(&mut app, Chip::Selection).unwrap();
        assert!(sel.contains("1 objects"), "{sel}");
        assert!(context(&mut app, Chip::Script).unwrap().contains("```python"));
        assert!(attach_command(&mut app, &json!({"what": "nope"})).is_err());
        attach_command(&mut app, &json!({"what": "@document"})).unwrap();
        assert_eq!(app.agent.chips, vec![Chip::Document]);
        attach_command(&mut app, &json!({"what": "document"})).unwrap();
        assert!(app.agent.chips.is_empty());
    }
}
