//! What the Agent panel's agent may do without asking, and what it must ask the user for.
//!
//! One policy for every request an agent session makes, whether it comes from Splinx's own MCP
//! tools or from the agent program's own tools (its shell, its file editor, its web fetch):
//!
//! - **Free:** reading the open documents and the app's state, Splinx's own commands on the open
//!   documents (undoable, they land in the document's history), and the agent's own reads and
//!   edits inside its working folder.
//! - **Ask:** anything that reaches past that: a file outside the working folder (named by its
//!   path), a shell command (named exactly), Python, the network (named by address), installing
//!   a plug-in, and changes to the agent's own settings and instructions in the working folder.
//!   An [`Ask`] carries one plain sentence, the exact resource and the key a remembered answer is
//!   kept under, so "Allow for this workspace" covers that resource and nothing wider.
//! - **Refuse:** the panel's own controls (approving requests, the microphone, `!` shell commands,
//!   sending messages) are the user's; an agent never drives them.
//!
//! Every Splinx MCP tool has a declared [`Class`] in [`TOOL_CLASSES`]; a test in `splinx-mcp` fails
//! when a tool is registered without one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};

/// How a Splinx MCP tool is treated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Reads the documents, the app's state, the examples or the help: never asks.
    Read,
    /// Changes the open documents (undoable) or only what the app shows: never asks.
    Document,
    /// Reads or writes the file its arguments name: asks when that file is outside the working
    /// folder; without a file it is a [`Class::Read`] or [`Class::Document`] call.
    Files,
    /// Runs Python, which can do anything the user can: asks.
    Python,
    /// Runs a named Splinx command (`run_command`, `invoke_menu`): judged by the command and its
    /// parameters ([`command_call`]).
    Command,
}

/// Every Splinx MCP tool and its class. A tool missing here is a test failure in `splinx-mcp`.
pub const TOOL_CLASSES: &[(&str, Class)] = &[
    ("list_commands", Class::Read),
    ("inspect_document", Class::Read),
    ("check_layout", Class::Read),
    ("inspect_ui", Class::Read),
    ("script_status", Class::Read),
    ("script_get", Class::Read),
    ("python_help", Class::Read),
    ("ask_user", Class::Read),
    ("timeline_contact_sheet", Class::Read),
    ("find_examples", Class::Read),
    ("get_example", Class::Read),
    // Computes a palette from colours the agent found (a swatch card in a temporary folder).
    ("propose_palette", Class::Read),
    ("deck_status", Class::Read),
    ("deck_sheet", Class::Read),
    ("deck_notes", Class::Read),
    ("select_tool", Class::Document),
    ("pointer_gesture", Class::Document),
    ("draw_path", Class::Document),
    ("draw_shape", Class::Document),
    ("set_paint", Class::Document),
    ("press_key", Class::Document),
    ("type_text", Class::Document),
    ("open_panel", Class::Document),
    ("add_text", Class::Document),
    ("apply_effect", Class::Document),
    ("pathfinder", Class::Document),
    ("transform", Class::Document),
    ("create_graph", Class::Document),
    ("text_wrap", Class::Document),
    ("undo", Class::Document),
    ("redo", Class::Document),
    ("timeline_control", Class::Document),
    ("deck_goto", Class::Document),
    ("deck_set_notes", Class::Document),
    ("deck_move_slide", Class::Document),
    ("deck_undo", Class::Document),
    ("deck_present", Class::Document),
    ("screenshot", Class::Files),
    ("open_file", Class::Files),
    ("save_file", Class::Files),
    ("export", Class::Files),
    ("timeline_export", Class::Files),
    ("deck_open", Class::Files),
    ("check_animation", Class::Files),
    ("script_run", Class::Python),
    ("script_profile", Class::Python),
    ("deck_rebuild", Class::Python),
    ("run_command", Class::Command),
    ("invoke_menu", Class::Command),
];

/// The class of Splinx MCP tool `name`.
pub fn tool_class(name: &str) -> Option<Class> {
    TOOL_CLASSES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// The Splinx tool a tool call runs (`mcp__splinx__draw_shape`, `splinx/draw_shape`… →
/// `draw_shape`), if it is one.
pub fn splinx_tool(name: &str) -> Option<&str> {
    let n = name.trim();
    ["mcp__splinx__", "splinx__", "splinx/", "splinx."].iter().find_map(|p| n.strip_prefix(p))
}

/// What a request is about (the card's icon and wording follow it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskKind {
    ReadFile,
    WriteFile,
    Shell,
    Python,
    Network,
    Install,
    /// The agent's own settings or instructions in the working folder.
    AgentConfig,
    /// A tool of another MCP server, or one the panel can't read.
    Tool,
    /// The agent asks to switch its own mode: its own choices are shown, nothing is remembered.
    Mode,
}

/// A request the user answers.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub kind: AskKind,
    /// One sentence: what happens and why it needs a yes.
    pub what: String,
    /// Exactly what: the path, the command, the address.
    pub resource: String,
    /// More to look at (a script's code, the agent's stated reason, a plug-in's grants).
    pub detail: Option<String>,
    /// What a remembered answer is kept under; `None`: never remembered.
    pub key: Option<String>,
}

/// The verdict on one request.
#[derive(Clone, Debug, PartialEq)]
pub enum Need {
    /// Run it without asking.
    Free,
    /// Ask the user first.
    Ask(Ask),
    /// Never from an agent: the reason it is told.
    Refuse(String),
}

/// Where the session works.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    /// The working folder: the agent reads and writes here freely (except [`PROTECTED`]).
    pub cwd: PathBuf,
    /// Folders the agent may read without asking: Splinx's Python package and its examples (the
    /// project instructions point there), files the user attached to a message.
    pub readable: Vec<PathBuf>,
}

/// Names in the working folder that hold the agent's own settings and instructions (or run code,
/// like git hooks): changing them asks even there.
pub const PROTECTED: &[&str] = &[".claude", ".codex", ".mcp.json", "CLAUDE.md", "AGENTS.md", ".git"];

/// What the panel's own commands are: never run by an agent.
const REFUSED: &str = "Splinx's agent commands (answering permission requests, the microphone, shell commands, sending messages) \
                       are the user's; ask the user instead";

fn ask(kind: AskKind, what: impl Into<String>, resource: impl Into<String>, detail: Option<String>, key: Option<String>) -> Need {
    Need::Ask(Ask { kind, what: what.into(), resource: resource.into(), detail, key })
}

fn home() -> Option<PathBuf> {
    ["HOME", "USERPROFILE"].iter().find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty())).map(PathBuf::from)
}

/// `p` without `.` and `..` (lexically; a `..` above the root stays at the root).
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `p` as the file system sees it: lexically cleaned, its longest existing ancestor resolved
/// (symbolic links, `/tmp` → `/private/tmp`), the rest appended.
pub fn resolve(p: &Path) -> PathBuf {
    let clean = lexical(p);
    let mut existing = clean.clone();
    let mut rest: Vec<std::ffi::OsString> = vec![];
    loop {
        if let Ok(real) = existing.canonicalize() {
            let mut out = real;
            for r in rest.iter().rev() {
                out.push(r);
            }
            return out;
        }
        match (existing.file_name().map(|n| n.to_os_string()), existing.parent().map(Path::to_path_buf)) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent;
            }
            _ => return clean,
        }
    }
}

/// A path as an argument gives it (`~/x`, `file:///x`, relative to `base` when given), absolute.
/// `None`: relative with no base (where it lands depends on the program reading it).
pub fn absolute(arg: &str, base: Option<&Path>) -> Option<PathBuf> {
    let s = arg.trim();
    let s = s.strip_prefix("file://").unwrap_or(s);
    let p = if s == "~" {
        home()?
    } else if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        home()?.join(rest)
    } else {
        PathBuf::from(s)
    };
    if p.is_absolute() { Some(resolve(&p)) } else { base.map(|b| resolve(&b.join(p))) }
}

/// Whether `p` (absolute) is inside `root` or is `root`.
pub fn inside(p: &Path, root: &Path) -> bool {
    !root.as_os_str().is_empty() && p.starts_with(resolve(root))
}

/// Whether `p` (absolute) is one of the [`PROTECTED`] names of `cwd`, or inside one.
fn protected(p: &Path, cwd: &Path) -> bool {
    p.strip_prefix(resolve(cwd))
        .ok()
        .and_then(|rel| rel.components().next())
        .is_some_and(|first| PROTECTED.iter().any(|n| first.as_os_str() == std::ffi::OsStr::new(n)))
}

/// A path for the card: under the home folder shown as `~/…`.
pub fn shown(p: &Path) -> String {
    match home().map(|h| resolve(&h)).and_then(|h| p.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        Some(rel) if !rel.as_os_str().is_empty() => format!("~/{}", rel.display()),
        // Windows' verbatim prefix (`\\?\C:\…`, from resolving the path) isn't shown.
        _ => {
            let s = p.display().to_string();
            s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s)
        }
    }
}

/// A file a Splinx tool reads (`write` false) or writes, as its argument names it.
fn splinx_file(arg: &str, write: bool, places: &Places) -> Need {
    let verb = if write { "write" } else { "read" };
    match absolute(arg, None) {
        Some(p) if inside(&p, &places.cwd) => Need::Free,
        Some(p) if !write && places.readable.iter().any(|r| inside(&p, r)) => Need::Free,
        Some(p) => file_ask(&p, write),
        // Relative: Splinx resolves it against its own folder, not the agent's.
        None => ask(
            if write { AskKind::WriteFile } else { AskKind::ReadFile },
            format!("Splinx would {verb} this file, given without a folder, so it lands wherever Splinx itself runs."),
            arg.to_string(),
            None,
            Some(format!("{verb}:{arg}")),
        ),
    }
}

fn file_ask(p: &Path, write: bool) -> Need {
    let (kind, what, verb) = if write {
        (AskKind::WriteFile, "Write this file, which is outside the agent's working folder.", "write")
    } else {
        (AskKind::ReadFile, "Read this file, which is outside the agent's working folder; what it holds goes to the agent.", "read")
    };
    ask(kind, what, shown(p), None, Some(format!("{verb}:{}", p.display())))
}

fn python(resource: &str, code: Option<&str>) -> Need {
    ask(
        AskKind::Python,
        "Run Python on this computer; a script can read and change any of your files.",
        resource,
        code.map(str::to_string),
        // One answer for Python in this folder: the scripts change with every step of a figure.
        Some("python".into()),
    )
}

/// The verdict on a call of Splinx MCP tool `tool` with `args`.
pub fn splinx_call(tool: &str, args: &Value, places: &Places) -> Need {
    let s = |k: &str| args.get(k).and_then(Value::as_str).filter(|v| !v.trim().is_empty());
    match tool_class(tool) {
        None => ask(AskKind::Tool, "Run a Splinx tool this version doesn't know.", tool, None, None),
        Some(Class::Read | Class::Document) => Need::Free,
        Some(Class::Python) => match tool {
            "script_run" => {
                let code = s("code").unwrap_or_default();
                python(&format!("A script of {} lines, run in the Script panel", code.lines().count()), Some(code))
            }
            "script_profile" => python("The Script panel's script, timed without a window", None),
            _ => python("The deck's animation scripts, rebuilt", None),
        },
        Some(Class::Command) => match s("command").or(s("id")) {
            Some(cmd) => command_call(cmd, args.get("params").unwrap_or(&Value::Null), places),
            None => Need::Free,
        },
        Some(Class::Files) => match tool {
            "open_file" | "deck_open" => s("path").map_or(Need::Free, |p| splinx_file(p, false, places)),
            "check_animation" => args.pointer("/compare_to/image_path").and_then(Value::as_str).map_or(Need::Free, |p| splinx_file(p, false, places)),
            "screenshot" | "export" => s("path").map_or(Need::Free, |p| splinx_file(p, true, places)),
            "save_file" => match s("path") {
                Some(p) => splinx_file(p, true, places),
                None => ask(
                    AskKind::WriteFile,
                    "Save the open document over its own file on disk; this can't be undone from the document.",
                    "The document's own file",
                    None,
                    Some("write:(the document's own file)".into()),
                ),
            },
            "timeline_export" => match (s("path"), args.get("wait_id").and_then(Value::as_u64)) {
                (_, Some(_)) => Need::Free,
                (Some(p), None) => splinx_file(p, true, places),
                (None, None) => desktop_export(),
            },
            _ => Need::Free,
        },
    }
}

fn desktop_export() -> Need {
    ask(
        AskKind::WriteFile,
        "Write the exported animation to your Desktop (the default when no file is named).",
        "~/Desktop/<animation>.<format>",
        None,
        Some("write:~/Desktop (animation exports)".into()),
    )
}

/// Parameter names that hold a file or folder.
const PATH_KEYS: &[&str] = &["path", "paths", "file", "files", "dir", "directory", "folder", "output", "dest", "destination"];

/// `script.*` commands that never run the script.
const SCRIPT_FREE: &[&str] = &[
    "script.text",
    "script.status",
    "script.stop",
    "script.goto",
    "script.clearOutput",
    "script.wrap",
    "script.showChanges",
    "script.compare",
    "script.sourceOf",
    "script.objectsOf",
    "script.new",
    "script.save",
    "script.export.status",
    "script.export.cancel",
    "script.export.dialog",
    "script.timeline.frame",
    "script.timeline.seek",
    "script.timeline.play",
    "script.timeline.loop",
    "script.timeline.speed",
    "script.timeline.sheet",
    "script.timeline.review",
    "script.timeline.clear",
];

/// The file paths in a command's parameters: the [`PATH_KEYS`], and any string that is an
/// absolute or home path.
fn paths_in(params: &Value) -> Vec<String> {
    let mut out = vec![];
    let Some(o) = params.as_object() else { return out };
    let looks = |s: &str| {
        let s = s.trim();
        s.starts_with('/') || s.starts_with("~/") || s.starts_with("file://") || s.starts_with("\\\\") || {
            let b = s.as_bytes();
            b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
        }
    };
    for (k, v) in o {
        let named = PATH_KEYS.contains(&k.as_str());
        let mut take = |s: &str| {
            if !s.trim().is_empty() && (named || looks(s)) && !out.iter().any(|p| p == s) {
                out.push(s.to_string());
            }
        };
        match v {
            Value::String(s) => take(s),
            Value::Array(a) => a.iter().filter_map(Value::as_str).for_each(&mut take),
            _ => {}
        }
    }
    out
}

/// The verdict on Splinx command `cmd` run with `params` (through `run_command` or `invoke_menu`).
pub fn command_call(cmd: &str, params: &Value, places: &Places) -> Need {
    let cmd = cmd.trim();
    let s = |k: &str| params.get(k).and_then(Value::as_str).filter(|v| !v.trim().is_empty());
    if cmd.starts_with("agent.") {
        return Need::Refuse(REFUSED.into());
    }
    if cmd == "plugin.install" || cmd == "plugin.grant" {
        let which = s("path").or(s("id")).or(s("name")).unwrap_or("a plug-in module given as data").to_string();
        let grant = match params.get("grant").and_then(Value::as_array) {
            Some(g) => g.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
            None => "the document permissions it asks for".into(),
        };
        let grant = if grant.is_empty() { "nothing".to_string() } else { grant };
        let what = if cmd == "plugin.install" { "Install this plug-in and grant it what is listed." } else { "Change what this plug-in may do." };
        return ask(AskKind::Install, what, which.clone(), Some(format!("Permissions: {grant}")), Some(format!("{cmd}:{which}:{grant}")));
    }
    if cmd == "script.export" {
        return match s("path") {
            Some(p) => splinx_file(p, true, places),
            None => desktop_export(),
        };
    }
    let runs_python = if cmd == "script.live" {
        // Live off stops running; on (or a toggle) runs the script on every edit.
        params.get("on").and_then(Value::as_bool) != Some(false)
    } else {
        (cmd.starts_with("script.") && !SCRIPT_FREE.contains(&cmd)) || matches!(cmd, "deck.rebuild" | "deck.save")
    };
    if runs_python {
        return python(&format!("Splinx command {cmd}"), params.get("text").and_then(Value::as_str));
    }
    if cmd == "bib.addDoi" && params.get("entry").is_none() {
        let doi = s("doi").unwrap_or_default();
        return ask(
            AskKind::Network,
            "Look this DOI up on doi.org over the network.",
            format!("https://doi.org/{doi}"),
            None,
            Some("net:doi.org".into()),
        );
    }
    if cmd.starts_with("file.openRecent") && cmd != "file.openRecent" {
        return ask(
            AskKind::ReadFile,
            "Open a file from your recent files; what it holds goes to the agent.",
            format!("Recent file {}", cmd.trim_start_matches("file.openRecent")),
            None,
            Some(format!("read:{cmd}")),
        );
    }
    let write = ["export", "save", "write", "render", "bake", "print"].iter().any(|w| cmd.to_ascii_lowercase().contains(w));
    let mut asks: Vec<Ask> = vec![];
    for p in paths_in(params) {
        if let Need::Ask(a) = splinx_file(&p, write, places) {
            asks.push(a);
        }
    }
    match asks.len() {
        0 => Need::Free,
        1 => Need::Ask(asks.remove(0)),
        _ => {
            let first = asks.remove(0);
            let mut resource = first.resource.clone();
            let mut key = first.key.clone().unwrap_or_default();
            for a in &asks {
                resource.push('\n');
                resource.push_str(&a.resource);
                key.push('|');
                key.push_str(a.key.as_deref().unwrap_or_default());
            }
            Need::Ask(Ask { resource, key: Some(key), ..first })
        }
    }
}

/// What an agent program's own tool call says about itself (ACP's `tool_call` in a permission request).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentCall<'a> {
    /// `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `switch_mode`, `other`.
    pub kind: &'a str,
    pub name: Option<&'a str>,
    pub title: &'a str,
    pub input: Option<&'a Value>,
    /// Files it touches (`path` or `path:line`).
    pub locations: &'a [String],
}

/// The file paths of a tool call: its input's path fields, the keys of a patch's `changes`, its
/// locations.
fn call_paths(c: &AgentCall) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |s: &str| {
        let s = s.trim();
        if !s.is_empty() && !out.iter().any(|p| p == s) {
            out.push(s.to_string());
        }
    };
    if let Some(i) = c.input {
        for k in ["file_path", "path", "notebook_path", "filePath", "old_path", "new_path", "source", "destination"] {
            if let Some(v) = i.get(k).and_then(Value::as_str) {
                add(v);
            }
        }
        if let Some(changes) = i.get("changes").and_then(Value::as_object) {
            changes.keys().for_each(|k| add(k));
        }
    }
    for l in c.locations {
        // `path:line`: the line goes (a Windows drive's colon stays).
        let p = match l.rsplit_once(':') {
            Some((p, n)) if !p.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() => p,
            _ => l.as_str(),
        };
        add(p);
    }
    out
}

/// The command of a shell tool call: its input's `command` (a string, or a list of words), else
/// its title.
fn shell_command(c: &AgentCall) -> String {
    let from_input = c.input.and_then(|i| i.get("command")).and_then(|v| match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => Some(a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")),
        _ => None,
    });
    from_input.unwrap_or_else(|| c.title.trim().trim_matches('`').to_string())
}

/// The host of `url` (`https://a.example/x` → `a.example`).
fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).rsplit('@').next().unwrap_or(rest).to_ascii_lowercase()
}

/// The verdict on an agent program's request to run its own tool `c` (or a Splinx one).
pub fn agent_call(c: &AgentCall, places: &Places) -> Need {
    if let Some(tool) = c.name.and_then(splinx_tool).or_else(|| splinx_tool(c.title)) {
        return splinx_call(tool, c.input.unwrap_or(&Value::Null), places);
    }
    let label = c.name.filter(|n| !n.is_empty()).unwrap_or(c.title).trim().to_string();
    match c.kind {
        "execute" => {
            let command = shell_command(c);
            let reason = c.input.and_then(|i| i.get("description")).and_then(Value::as_str).map(|d| format!("The agent's reason: {d}"));
            ask(
                AskKind::Shell,
                "Run this command in a shell on this computer; it can read and change any of your files.",
                command.clone(),
                reason,
                Some(format!("shell:{command}")),
            )
        }
        "edit" | "delete" | "move" => {
            let paths = call_paths(c);
            if paths.is_empty() {
                return ask(
                    AskKind::Tool,
                    "Let the agent change files with this tool; it doesn't say which.",
                    label.clone(),
                    None,
                    Some(format!("tool:{label}")),
                );
            }
            for arg in &paths {
                let p = absolute(arg, Some(&places.cwd)).unwrap_or_else(|| PathBuf::from(arg));
                if !inside(&p, &places.cwd) {
                    return file_ask(&p, true);
                }
                if protected(&p, &places.cwd) {
                    return ask(
                        AskKind::AgentConfig,
                        "Change the agent's own settings or instructions in its working folder.",
                        shown(&p),
                        None,
                        Some(format!("config:{}", p.display())),
                    );
                }
            }
            Need::Free
        }
        "read" | "search" => {
            for arg in call_paths(c) {
                let p = absolute(&arg, Some(&places.cwd)).unwrap_or_else(|| PathBuf::from(&arg));
                if !inside(&p, &places.cwd) && !places.readable.iter().any(|r| inside(&p, r)) {
                    return file_ask(&p, false);
                }
            }
            Need::Free
        }
        "fetch" => {
            let i = c.input.cloned().unwrap_or(Value::Null);
            match (i.get("url").and_then(Value::as_str), i.get("query").and_then(Value::as_str)) {
                (Some(url), _) => {
                    let h = host(url);
                    ask(AskKind::Network, format!("Fetch this page from {h} over the network."), url, None, Some(format!("net:{h}")))
                }
                (None, Some(q)) => ask(AskKind::Network, "Search the web for this.", q, None, Some("net:search".into())),
                (None, None) => ask(AskKind::Network, "Use the network with this tool.", label.clone(), None, Some(format!("net:{label}"))),
            }
        }
        "think" => Need::Free,
        "switch_mode" => ask(AskKind::Mode, "Switch the agent's mode; its own choices are below.", label, None, None),
        _ => {
            let what = match label.strip_prefix("mcp__").and_then(|r| r.split_once("__")) {
                Some((server, _)) => format!("Use this tool of the {server} MCP server."),
                None => "Let the agent use this tool.".to_string(),
            };
            ask(AskKind::Tool, what, label.clone(), None, Some(format!("tool:{label}")))
        }
    }
}

/// The answers the user gave "for this workspace", by working folder; kept in Splinx's support
/// folder, outside every working folder, so an agent can't grant itself anything by editing it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grants {
    by_folder: BTreeMap<String, BTreeSet<String>>,
}

/// The grants file's name in the support folder.
pub const GRANTS_FILE: &str = "agent-permissions.json";

impl Grants {
    fn folder(cwd: &Path) -> String {
        resolve(cwd).display().to_string()
    }

    /// The grants in `file` (none when it is missing or can't be read).
    pub fn load(file: &Path) -> Grants {
        let v: Value = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let mut by_folder = BTreeMap::new();
        for (folder, keys) in v.get("folders").and_then(Value::as_object).into_iter().flatten() {
            let keys: BTreeSet<String> = keys.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            by_folder.insert(folder.clone(), keys);
        }
        Grants { by_folder }
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let v = json!({"folders": self.by_folder});
        std::fs::write(file, serde_json::to_string_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())
    }

    pub fn allows(&self, cwd: &Path, key: &str) -> bool {
        self.by_folder.get(&Self::folder(cwd)).is_some_and(|k| k.contains(key))
    }

    pub fn grant(&mut self, cwd: &Path, key: &str) {
        self.by_folder.entry(Self::folder(cwd)).or_default().insert(key.to_string());
    }

    /// What is granted for `cwd`.
    pub fn list(&self, cwd: &Path) -> Vec<String> {
        self.by_folder.get(&Self::folder(cwd)).map(|k| k.iter().cloned().collect()).unwrap_or_default()
    }

    /// Forget everything granted for `cwd`; returns how many.
    pub fn forget(&mut self, cwd: &Path) -> usize {
        self.by_folder.remove(&Self::folder(cwd)).map_or(0, |k| k.len())
    }
}

/// Searches that would walk the user's protected folders (each one a macOS permission dialog in
/// Splinx's name) and private data folders figures never need: denied in the workspace settings.
pub const DENY: &[&str] = &[
    "Bash(find / :*)",
    "Bash(find /Users :*)",
    "Bash(find /Users/ :*)",
    "Bash(find /System/Volumes/Data :*)",
    "Bash(find /Volumes :*)",
    "Bash(find ~ :*)",
    "Bash(find ~/ :*)",
    "Bash(find $HOME :*)",
    "Bash(mdfind:*)",
    "Bash(locate:*)",
    "Bash(ls -R ~:*)",
    "Bash(du ~:*)",
    "Read(~/Music/**)",
    "Read(~/Pictures/Photos Library.photoslibrary/**)",
    "Read(~/Library/Mail/**)",
    "Read(~/Library/Messages/**)",
    "Read(~/Library/Calendars/**)",
    "Read(~/Library/Application Support/AddressBook/**)",
    "Read(~/Library/Safari/**)",
    "Read(~/Library/Mobile Documents/**)",
];

/// The agent workspace's settings for the agent program (`.claude/settings.json`): the Splinx
/// tools that never ask, each named exactly, allowed; the searches in [`DENY`] denied; the default
/// mode, which asks before anything else. No wildcard grants, no shell, no network, nothing outside
/// the workspace: those requests reach the panel, which asks the user ([`agent_call`]).
pub fn agent_settings() -> String {
    let allow: Vec<String> =
        TOOL_CLASSES.iter().filter(|(_, c)| matches!(c, Class::Read | Class::Document)).map(|(t, _)| format!("mcp__splinx__{t}")).collect();
    let v = json!({"permissions": {"defaultMode": "default", "allow": allow, "deny": DENY}});
    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> (tempdir::Dir, Places) {
        let d = tempdir::Dir::new();
        let p = Places { cwd: d.path().join("ws"), readable: vec![d.path().join("pkg")] };
        std::fs::create_dir_all(&p.cwd).unwrap();
        (d, p)
    }

    /// A temporary folder removed when dropped (no extra dependency).
    mod tempdir {
        pub struct Dir(std::path::PathBuf);
        impl Dir {
            pub fn new() -> Dir {
                static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let p = std::env::temp_dir().join(format!("splinx-perm-test-{}-{n}", std::process::id()));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
            pub fn path(&self) -> &std::path::Path {
                &self.0
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    fn asks(n: &Need) -> &Ask {
        match n {
            Need::Ask(a) => a,
            other => panic!("expected a request, got {other:?}"),
        }
    }

    #[test]
    fn a_typical_figure_needs_no_permission() {
        let (_d, p) = places();
        let calls = [
            ("inspect_document", json!({})),
            ("draw_shape", json!({"shape": "ellipse", "x": 10, "y": 10, "width": 50, "height": 50})),
            ("set_paint", json!({"fill": "#0500B5"})),
            ("add_text", json!({"text": "Figure 1", "x": 10, "y": 80})),
            ("create_graph", json!({"kind": "line", "data": [[1, 2], [2, 3]]})),
            ("run_command", json!({"command": "align.horizontalCenter", "params": {}})),
            ("run_command", json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}})),
            ("screenshot", json!({})),
            ("export", json!({"format": "svg"})),
            ("undo", json!({})),
        ];
        for (tool, args) in calls {
            assert_eq!(splinx_call(tool, &args, &p), Need::Free, "{tool} {args}");
        }
        let inside = p.cwd.join("figure.svg").display().to_string();
        assert_eq!(splinx_call("export", &json!({"path": inside}), &p), Need::Free, "an export into the workspace");
    }

    #[test]
    fn files_outside_the_workspace_are_named_exactly() {
        let (d, p) = places();
        let out = d.path().join("elsewhere/fig.svg");
        let a = asks(&splinx_call("export", &json!({"path": out.display().to_string()}), &p)).clone();
        assert_eq!(a.kind, AskKind::WriteFile);
        assert_eq!(a.resource, shown(&resolve(&out)));
        assert_eq!(a.key, Some(format!("write:{}", resolve(&out).display())));
        // `..` can't walk out of the workspace unseen.
        let sneaky = format!("{}/../elsewhere/fig.svg", p.cwd.display());
        assert_eq!(asks(&splinx_call("save_file", &json!({"path": sneaky}), &p)).key, a.key);
        // Reading Splinx's own package needs no question; reading elsewhere does.
        let ex = d.path().join("pkg/examples/a.py").display().to_string();
        assert_eq!(splinx_call("open_file", &json!({"path": ex}), &p), Need::Free);
        assert_eq!(asks(&splinx_call("deck_open", &json!({"path": "/somewhere/talk"}), &p)).kind, AskKind::ReadFile);
        // A relative path lands where Splinx runs: asked.
        assert_eq!(asks(&splinx_call("screenshot", &json!({"path": "shot.png"}), &p)).resource, "shot.png");
        // Paths inside a command's parameters count too.
        let a = asks(&command_call("file.export.png", &json!({"path": "/x/y.png"}), &p)).clone();
        assert_eq!((a.kind, a.resource.as_str()), (AskKind::WriteFile, "/x/y.png"));
        assert_eq!(asks(&command_call("place.image", &json!({"file": "/x/photo.jpg"}), &p)).kind, AskKind::ReadFile);
        assert_eq!(asks(&splinx_call("timeline_export", &json!({}), &p)).resource, "~/Desktop/<animation>.<format>");
        assert_eq!(splinx_call("timeline_export", &json!({"wait_id": 3}), &p), Need::Free, "waiting for an export asks nothing");
    }

    #[test]
    fn python_shell_network_and_plugins_ask_and_the_panels_controls_are_refused() {
        let (_d, p) = places();
        let a = asks(&splinx_call("script_run", &json!({"code": "import os\nprint(1)"}), &p)).clone();
        assert_eq!((a.kind, a.key.as_deref()), (AskKind::Python, Some("python")));
        assert_eq!(a.detail.as_deref(), Some("import os\nprint(1)"));
        for cmd in ["script.run", "script.live", "script.setText", "script.param.set", "deck.rebuild"] {
            assert_eq!(asks(&command_call(cmd, &json!({}), &p)).kind, AskKind::Python, "{cmd}");
        }
        assert_eq!(command_call("script.status", &json!({}), &p), Need::Free);
        for cmd in ["agent.shell", "agent.permission", "agent.voice.listen", "agent.send"] {
            assert!(matches!(command_call(cmd, &json!({"command": "rm -rf ~"}), &p), Need::Refuse(_)), "{cmd}");
            assert!(matches!(splinx_call("run_command", &json!({"command": cmd}), &p), Need::Refuse(_)), "{cmd} via run_command");
        }
        let a = asks(&command_call("plugin.install", &json!({"path": "/x/tidy.wasm", "grant": ["doc.read", "doc.write"]}), &p)).clone();
        assert_eq!((a.kind, a.resource.as_str()), (AskKind::Install, "/x/tidy.wasm"));
        assert!(a.detail.unwrap().contains("doc.read, doc.write"));
        assert_eq!(asks(&command_call("bib.addDoi", &json!({"doi": "10.1/x"}), &p)).key.as_deref(), Some("net:doi.org"));
        assert_eq!(command_call("bib.addDoi", &json!({"doi": "10.1/x", "entry": {}}), &p), Need::Free);
    }

    #[test]
    fn the_agents_own_tools_are_scoped_to_what_they_touch() {
        let (d, p) = places();
        let input = json!({"command": "npm test", "description": "Run the tests"});
        let a = asks(&agent_call(&AgentCall { kind: "execute", title: "`npm test`", input: Some(&input), ..Default::default() }, &p)).clone();
        assert_eq!((a.resource.as_str(), a.key.as_deref()), ("npm test", Some("shell:npm test")));
        assert_eq!(a.detail.as_deref(), Some("The agent's reason: Run the tests"));
        let codex = json!({"command": ["bash", "-lc", "ls"]});
        assert_eq!(asks(&agent_call(&AgentCall { kind: "execute", input: Some(&codex), ..Default::default() }, &p)).resource, "bash -lc ls");
        // Edits in the workspace are free; its settings and instructions are not; elsewhere is named.
        let write = |path: String| json!({"file_path": path, "content": "x"});
        let w = write(p.cwd.join("plot.py").display().to_string());
        assert_eq!(agent_call(&AgentCall { kind: "edit", title: "Write", input: Some(&w), ..Default::default() }, &p), Need::Free);
        let rel = json!({"file_path": "data/out.csv"});
        assert_eq!(agent_call(&AgentCall { kind: "edit", input: Some(&rel), ..Default::default() }, &p), Need::Free);
        for name in [".claude/settings.json", "CLAUDE.md", ".git/hooks/pre-commit"] {
            let w = write(p.cwd.join(name).display().to_string());
            assert_eq!(
                asks(&agent_call(&AgentCall { kind: "edit", input: Some(&w), ..Default::default() }, &p)).kind,
                AskKind::AgentConfig,
                "{name}"
            );
        }
        let out = d.path().join("Desktop/fig.svg");
        let w = write(out.display().to_string());
        let a = asks(&agent_call(&AgentCall { kind: "edit", input: Some(&w), ..Default::default() }, &p)).clone();
        assert_eq!((a.kind, a.resource), (AskKind::WriteFile, shown(&resolve(&out))));
        let patch = json!({"changes": {out.display().to_string(): {"add": {}}}});
        assert_eq!(asks(&agent_call(&AgentCall { kind: "edit", input: Some(&patch), ..Default::default() }, &p)).kind, AskKind::WriteFile);
        // Reads: the workspace and readable folders are free, a location elsewhere is asked.
        let locs = vec![format!("{}:12", d.path().join("pkg/splinx/draw.py").display())];
        assert_eq!(agent_call(&AgentCall { kind: "read", locations: &locs, ..Default::default() }, &p), Need::Free);
        let locs = vec!["/etc/hosts:3".to_string()];
        assert_eq!(asks(&agent_call(&AgentCall { kind: "read", locations: &locs, ..Default::default() }, &p)).kind, AskKind::ReadFile);
        assert_eq!(agent_call(&AgentCall { kind: "search", title: "grep plot", ..Default::default() }, &p), Need::Free);
        let url = json!({"url": "https://Example.org/a?b=1", "prompt": "x"});
        assert_eq!(
            asks(&agent_call(&AgentCall { kind: "fetch", input: Some(&url), ..Default::default() }, &p)).key.as_deref(),
            Some("net:example.org")
        );
        // Splinx tools reached through the agent follow the Splinx policy.
        let draw = json!({"shape": "star"});
        assert_eq!(
            agent_call(&AgentCall { kind: "other", name: Some("mcp__splinx__draw_shape"), title: "x", input: Some(&draw), ..Default::default() }, &p),
            Need::Free
        );
        assert_eq!(
            asks(&agent_call(&AgentCall { kind: "other", title: "mcp__github__create_issue", ..Default::default() }, &p)).key.as_deref(),
            Some("tool:mcp__github__create_issue")
        );
        assert_eq!(
            asks(&agent_call(&AgentCall { kind: "switch_mode", title: "Ready to code?", ..Default::default() }, &p)).key,
            None,
            "mode switches are never remembered"
        );
    }

    #[test]
    fn workspace_grants_are_kept_per_folder_and_can_be_forgotten() {
        let (d, p) = places();
        let file = d.path().join(GRANTS_FILE);
        let mut g = Grants::load(&file);
        assert!(!g.allows(&p.cwd, "python"));
        g.grant(&p.cwd, "python");
        g.save(&file).unwrap();
        let g2 = Grants::load(&file);
        assert!(g2.allows(&p.cwd, "python"));
        assert!(!g2.allows(&d.path().join("other"), "python"), "another folder is another workspace");
        let mut g3 = g2.clone();
        assert_eq!(g3.forget(&p.cwd), 1);
        assert!(!g3.allows(&p.cwd, "python"));
    }

    #[test]
    fn the_agent_settings_grant_nothing_broad() {
        let v: Value = serde_json::from_str(&agent_settings()).unwrap();
        let allow: Vec<&str> = v["permissions"]["allow"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(!allow.is_empty());
        for rule in &allow {
            assert!(rule.starts_with("mcp__splinx__") && !rule.contains('*') && !rule.contains('('), "{rule}");
            let tool = splinx_tool(rule).unwrap();
            assert!(matches!(tool_class(tool), Some(Class::Read | Class::Document)), "{rule}");
        }
        for never in ["mcp__splinx__run_command", "mcp__splinx__script_run", "mcp__splinx__save_file", "mcp__splinx__export"] {
            assert!(!allow.contains(&never), "{never} depends on its arguments: the panel judges it");
        }
        assert_eq!(v["permissions"]["defaultMode"], "default");
        assert!(v["permissions"].get("additionalDirectories").is_none());
        let deny: Vec<&str> = v["permissions"]["deny"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        for rule in ["Bash(find / :*)", "Bash(mdfind:*)", "Read(~/Library/Mail/**)"] {
            assert!(deny.contains(&rule), "{rule}");
        }
    }
}
