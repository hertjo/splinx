//! `ask_user`: structured questions for the user, answered in the desktop app's Agent panel. The
//! tool shows a question card there (`agent.ask`) and waits until the user submits or skips it
//! (`agent.askStatus`), so agents whose own question tool doesn't reach the panel still ask
//! instead of guessing.

use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::ToolResult;

type Args = Map<String, Value>;

/// How long a card waits for the user by default, and at most (seconds).
const DEFAULT_TIMEOUT: f64 = 600.0;
const MAX_TIMEOUT: f64 = 3600.0;
/// How long one call waits when the agent's MCP client gives up on slow tools (Codex: 60 s).
const SHORT_WAIT: f64 = 50.0;
/// How often the card is looked at.
const POLL: Duration = Duration::from_millis(300);

pub fn definitions() -> Vec<Value> {
    let option = json!({
        "type": "object",
        "properties": {
            "label": {"type": "string", "description": "The choice, 1–5 words. Put your recommendation first and end its label with \" (Recommended)\""},
            "description": {"type": "string", "description": "What choosing it means, one short sentence"},
        },
        "required": ["label"],
        "additionalProperties": false,
    });
    let question = json!({
        "type": "object",
        "properties": {
            "header": {"type": "string", "description": "A very short label shown as a chip, at most 12 characters (\"Style\", \"Length\", \"Palette\")"},
            "question": {"type": "string", "description": "The whole question, ending with a question mark"},
            "options": {"type": "array", "items": option, "minItems": 2, "maxItems": 4, "description": "2–4 distinct choices; the user can always type their own answer instead (Other…)"},
            "multiSelect": {"type": "boolean", "description": "Several options may be chosen (default false)"},
        },
        "required": ["question", "options"],
        "additionalProperties": false,
    });
    vec![json!({
        "name": "ask_user",
        "title": "Ask the user",
        "description": "Ask the user 1–4 structured questions in the Splinx Agent panel and wait for the answers. Use it BEFORE starting non-trivial work whenever the request is ambiguous or has meaningful choices (style, colours or palette, layout, which document or selection, static or animated, scope, duration, file output), and whenever you are blocked (missing information, a tool that keeps failing, signing in). Give 2–4 options per question with your recommendation first, marked \"(Recommended)\"; batch related questions into one call; don't ask what has an obvious default. Prefer this to asking in prose. After the answers, go on without asking again. If you have your own structured question tool (e.g. AskUserQuestion), that works too. Returns the answers, or that the user skipped (use your recommended defaults) or stopped (stop the task).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "questions": {"type": "array", "items": question, "minItems": 1, "maxItems": 4},
                "timeout": {"type": "number", "description": "Seconds to wait for the answers (default 600, at most 3600)"},
                "wait_id": {"type": "integer", "description": "Keep waiting for the card of an earlier call that returned state \"waiting\" (don't ask again)"},
            },
            "additionalProperties": false,
        },
        "annotations": {"title": "Ask the user", "readOnlyHint": true, "openWorldHint": false},
    })]
}

/// Run `ask_user`; `None` for other tools.
pub fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Option<Result<ToolResult, String>> {
    (name == "ask_user").then(|| ask(b, a, per_call_wait()).map(|v| ToolResult::json(&v)))
}

/// How long one call may wait: the agent's MCP client may cancel slow tools (`SPLINX_AGENT`
/// names the agent the panel started; Claude Code waits long, Codex 60 s).
fn per_call_wait() -> f64 {
    match std::env::var("SPLINX_AGENT").ok().as_deref() {
        Some("claude") | None => MAX_TIMEOUT,
        Some(_) => SHORT_WAIT,
    }
}

fn exec(b: &mut dyn Backend, cmd: &str, params: Value) -> Result<Value, String> {
    b.call("engine.execute", json!({"command": cmd, "params": params}))
}

pub fn ask(b: &mut dyn Backend, a: &Args, wait: f64) -> Result<Value, String> {
    if !b.has_ui() {
        return Err("`ask_user` needs the desktop app's Agent panel: connect to a running app (`splinx-cli mcp --connect 127.0.0.1:<port>`); without it, ask in your reply".into());
    }
    let timeout = a.get("timeout").and_then(Value::as_f64).filter(|t| t.is_finite()).unwrap_or(DEFAULT_TIMEOUT).clamp(10.0, MAX_TIMEOUT);
    let id = match a.get("wait_id").and_then(Value::as_u64) {
        Some(id) => id,
        None => {
            let questions = a
                .get("questions")
                .filter(|q| q.is_array())
                .ok_or("missing `questions`: a list of 1–4 {header, question, options: [{label, description}], multiSelect}")?;
            let shown = exec(b, "agent.ask", json!({"questions": questions, "timeout": timeout}))?;
            shown.get("id").and_then(Value::as_u64).ok_or("the app didn't show the questions")?
        }
    };
    let started = Instant::now();
    loop {
        let st = exec(b, "agent.askStatus", json!({"id": id}))?;
        let state = st.get("state").and_then(Value::as_str).unwrap_or("cancelled");
        if state != "open" {
            return Ok(outcome(id, state, &st));
        }
        if crate::call_ctx::cancelled() {
            return Err(format!("cancelled: the questions stay open; ask_user {{\"wait_id\": {id}}} waits for them again"));
        }
        if started.elapsed().as_secs_f64() >= wait.min(timeout) {
            return Ok(json!({
                "state": "waiting",
                "id": id,
                "note": format!("The user hasn't answered yet. Call ask_user again with {{\"wait_id\": {id}}} to keep waiting; don't ask again."),
            }));
        }
        std::thread::sleep(POLL);
    }
}

/// What the agent reads once the card is closed.
fn outcome(id: u64, state: &str, st: &Value) -> Value {
    let note = match state {
        "answered" => "The user answered. Go on with these choices without asking about them again.",
        "skipped" => "The user skipped the questions: go on with the options you recommended and say which you chose.",
        "expired" => "Nobody answered in time: go on with the options you recommended and say which you chose.",
        _ => "The user stopped: don't go on with the task; wait for their next message.",
    };
    let mut out = json!({"state": state, "id": id, "note": note});
    for k in ["answers", "summary"] {
        if let Some(v) = st.get(k).filter(|v| !v.is_null()) {
            out[k] = v.clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app whose card is answered after `polls` looks (or never, with `None`).
    struct App {
        polls: Option<usize>,
        seen: Vec<Value>,
        state: &'static str,
    }

    impl Backend for App {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "engine.execute");
            self.seen.push(params.clone());
            match params["command"].as_str().unwrap_or("") {
                "agent.ask" => {
                    let qs = params["params"]["questions"].as_array().cloned().unwrap_or_default();
                    if qs.is_empty() { Err("ask 1 to 4 questions at a time (0 given)".into()) } else { Ok(json!({"id": 5})) }
                }
                "agent.askStatus" => {
                    assert_eq!(params["params"]["id"], 5);
                    match self.polls.as_mut() {
                        Some(0) => Ok(json!({"state": self.state, "answers": [{"question": "Style?", "answer": "Chalk"}], "summary": "Chalk"})),
                        Some(n) => {
                            *n -= 1;
                            Ok(json!({"state": "open"}))
                        }
                        None => Ok(json!({"state": "open"})),
                    }
                }
                other => Err(format!("unexpected {other}")),
            }
        }
        fn has_ui(&self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "test app".into()
        }
    }

    fn args(v: Value) -> Args {
        v.as_object().cloned().unwrap_or_default()
    }

    fn questions() -> Value {
        json!({"questions": [{"header": "Style", "question": "Style?", "options": [{"label": "Clean (Recommended)"}, {"label": "Chalk"}]}]})
    }

    #[test]
    fn it_shows_the_card_and_waits_for_the_answer() {
        let mut app = App { polls: Some(2), seen: vec![], state: "answered" };
        let v = ask(&mut app, &args(questions()), 60.0).unwrap();
        assert_eq!(v["state"], "answered");
        assert_eq!(v["answers"][0]["answer"], "Chalk");
        assert!(v["note"].as_str().unwrap().contains("without asking"));
        assert_eq!(app.seen[0]["params"]["questions"][0]["header"], "Style");
        assert_eq!(app.seen[0]["params"]["timeout"], 600.0);
        assert_eq!(app.seen.len(), 4, "ask, then three looks");
        let mut skipped = App { polls: Some(0), seen: vec![], state: "skipped" };
        let v = ask(&mut skipped, &args(questions()), 60.0).unwrap();
        assert!(v["note"].as_str().unwrap().contains("recommended"));
        assert!(v.get("answers").is_some(), "passed on as the app reports them");
    }

    #[test]
    fn a_short_wait_hands_back_an_id_to_wait_on() {
        let mut app = App { polls: None, seen: vec![], state: "answered" };
        let v = ask(&mut app, &args(questions()), 0.0).unwrap();
        assert_eq!((v["state"].as_str(), v["id"].as_u64()), (Some("waiting"), Some(5)));
        assert!(v["note"].as_str().unwrap().contains("wait_id"));
        // Waiting again asks nothing new.
        let mut app = App { polls: Some(1), seen: vec![], state: "answered" };
        let v = ask(&mut app, &args(json!({"wait_id": 5})), 60.0).unwrap();
        assert_eq!(v["state"], "answered");
        assert!(app.seen.iter().all(|c| c["command"] == "agent.askStatus"));
    }

    #[test]
    fn it_needs_the_app_and_questions() {
        let mut app = App { polls: Some(0), seen: vec![], state: "answered" };
        assert!(ask(&mut app, &args(json!({})), 1.0).unwrap_err().contains("questions"));
        let mut headless = crate::Headless::new();
        assert!(ask(&mut headless, &args(questions()), 1.0).unwrap_err().contains("Agent panel"));
        let defs = definitions();
        assert_eq!(defs[0]["name"], "ask_user");
        assert!(crate::tool_definitions().iter().any(|d| d["name"] == "ask_user"), "listed with the other tools");
        let desc = defs[0]["description"].as_str().unwrap();
        for needle in ["BEFORE", "(Recommended)", "blocked", "AskUserQuestion"] {
            assert!(desc.contains(needle), "{needle}");
        }
    }
}
