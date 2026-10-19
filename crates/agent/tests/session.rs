//! A whole session against the in-process mock agent: initialize, session/new, prompts with
//! streamed updates, permission requests, cancellation and mode / option changes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use splinx_agent::{Command, Event, PromptPart, Session, mock};

fn session() -> Session {
    Session::with_transport(mock::start(), "/tmp".into(), Arc::new(|| {}))
}

/// Events until `stop` matches one (it is included), failing after a few seconds.
fn until(s: &Session, stop: impl Fn(&Event) -> bool) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut out = vec![];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let e = s.events.recv_timeout(left).unwrap_or_else(|_| panic!("timed out; got {out:#?}"));
        let done = stop(&e);
        out.push(e);
        if done {
            return out;
        }
    }
}

fn text(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::AgentText(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_prompt_streams_the_answer_a_plan_and_a_tool_call() {
    let s = session();
    let start = until(&s, |e| matches!(e, Event::SessionReady { .. }));
    assert!(matches!(&start[0], Event::Started { agent, version } if agent == "Mock Agent" && version == "1.0"), "{start:?}");
    let Some(Event::SessionReady { id, modes, mode, options }) = start.last() else { panic!() };
    assert_eq!(id, "mock-1");
    assert_eq!(modes.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["default", "plan"]);
    assert_eq!(mode.as_deref(), Some("default"));
    assert_eq!(options[0].category.as_deref(), Some("model"));
    assert_eq!(options[0].current, "fast");
    assert_eq!(options[0].values.len(), 2);

    s.send(Command::Prompt(vec![
        PromptPart::Text("hello".into()),
        PromptPart::Resource { uri: "splinx://document".into(), mime: None, text: "x".into() },
    ]))
    .unwrap();
    let turn = until(&s, |e| matches!(e, Event::TurnEnded(_)));
    assert_eq!(text(&turn), "You said: hello");
    assert!(turn.iter().any(|e| matches!(e, Event::Plan(p) if p.len() == 2 && p[0].status == "completed")));
    let call = turn.iter().find_map(|e| match e {
        Event::ToolCall(c) => Some(c.clone()),
        _ => None,
    });
    let call = call.unwrap();
    assert_eq!((call.kind.as_str(), call.status.as_str()), ("edit", "in_progress"));
    assert!(
        matches!(&call.content[0], splinx_agent::ToolContent::Diff { path, old: Some(o), new } if path == "notes.txt" && o == "old line\n" && new == "new line\n")
    );
    assert!(turn.iter().any(|e| matches!(e, Event::ToolUpdate(u) if u.status.as_deref() == Some("completed"))));
    assert_eq!(turn.last(), Some(&Event::TurnEnded("end_turn".into())));
}

#[test]
fn permission_requests_wait_for_the_answer() {
    let s = session();
    until(&s, |e| matches!(e, Event::SessionReady { .. }));
    s.send(Command::Prompt(vec![PromptPart::Text("permission please".into())])).unwrap();
    let asked = until(&s, |e| matches!(e, Event::Permission { .. }));
    let Some(Event::Permission { request, tool, options }) = asked.last() else { panic!() };
    assert_eq!(tool.title.as_deref(), Some("Delete everything"));
    assert_eq!(options.iter().map(|o| o.kind.as_str()).collect::<Vec<_>>(), ["allow_once", "allow_always", "reject_once"]);
    s.send(Command::Permission { request: *request, option: Some("always".into()) }).unwrap();
    let turn = until(&s, |e| matches!(e, Event::TurnEnded(_)));
    assert!(text(&turn).starts_with("Permission: always. "), "{}", text(&turn));
}

#[test]
fn cancel_ends_the_turn_and_answers_open_requests() {
    let s = session();
    until(&s, |e| matches!(e, Event::SessionReady { .. }));
    s.send(Command::Prompt(vec![PromptPart::Text("wait for it".into())])).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    s.send(Command::Cancel).unwrap();
    let turn = until(&s, |e| matches!(e, Event::TurnEnded(_)));
    assert_eq!(turn.last(), Some(&Event::TurnEnded("cancelled".into())));

    // A permission request open when the user stops is cancelled.
    s.send(Command::Prompt(vec![PromptPart::Text("permission".into())])).unwrap();
    until(&s, |e| matches!(e, Event::Permission { .. }));
    s.send(Command::Cancel).unwrap();
    let turn = until(&s, |e| matches!(e, Event::TurnEnded(_)));
    assert!(text(&turn).starts_with("Permission: cancelled. "), "{}", text(&turn));
}

#[test]
fn modes_change_and_stop_ends_the_session() {
    let s = session();
    until(&s, |e| matches!(e, Event::SessionReady { .. }));
    s.send(Command::SetMode("plan".into())).unwrap();
    until(&s, |e| *e == Event::Mode("plan".into()));
    s.send(Command::Stop).unwrap();
    until(&s, |e| matches!(e, Event::Exited(_)));
}

#[test]
fn a_command_that_does_not_exist_reports_an_error() {
    let launch = splinx_agent::Launch { program: "/nonexistent/agent-binary".into(), cwd: "/tmp".into(), ..Default::default() };
    let s = Session::start(launch, Arc::new(|| {})).unwrap();
    let events = until(&s, |e| matches!(e, Event::Exited(_)));
    assert!(matches!(events.last(), Some(Event::Exited(Some(msg))) if !msg.is_empty()), "{events:?}");
}

#[test]
fn questions_reach_the_ui_and_the_answer_reaches_the_agent() {
    let s = session();
    until(&s, |e| matches!(e, Event::SessionReady { .. }));
    s.send(Command::Prompt(vec![PromptPart::Text("a question".into())])).unwrap();
    let asked = until(&s, |e| matches!(e, Event::Questions { .. }));
    let Some(Event::Questions { request, tool, message, questions }) = asked.last() else { panic!() };
    assert_eq!(tool.as_deref(), Some("ask-1"));
    assert_eq!(message, "Please answer the following questions.");
    assert_eq!(questions.len(), 2);
    assert_eq!(questions[0].header.as_deref(), Some("Style"));
    assert_eq!(questions[0].other_key.as_deref(), Some("question_0_custom"));
    assert!(questions[1].multi);
    let mut fields = serde_json::Map::new();
    fields.insert("question_0".into(), serde_json::json!("Chalkboard"));
    fields.insert("question_1".into(), serde_json::json!(["Labels", "Formula"]));
    fields.insert("question_1_custom".into(), serde_json::json!("a right angle mark"));
    s.send(Command::Answer { request: *request, answer: splinx_agent::Answer::Accept(fields) }).unwrap();
    let turn = until(&s, |e| matches!(e, Event::TurnEnded(_)));
    let said = text(&turn);
    assert!(said.starts_with(r#"Answers: {"action":"accept","content":{"question_0":"Chalkboard","question_1":["Labels","Formula"],"question_1_custom":"a right angle mark"}}. "#), "{said}");

    // Skip declines; Stop cancels.
    s.send(Command::Prompt(vec![PromptPart::Text("question".into())])).unwrap();
    let asked = until(&s, |e| matches!(e, Event::Questions { .. }));
    let Some(Event::Questions { request, .. }) = asked.last() else { panic!() };
    s.send(Command::Answer { request: *request, answer: splinx_agent::Answer::Decline }).unwrap();
    assert!(text(&until(&s, |e| matches!(e, Event::TurnEnded(_)))).starts_with(r#"Answers: {"action":"decline"}"#));
    s.send(Command::Prompt(vec![PromptPart::Text("question".into())])).unwrap();
    until(&s, |e| matches!(e, Event::Questions { .. }));
    s.send(Command::Cancel).unwrap();
    assert!(text(&until(&s, |e| matches!(e, Event::TurnEnded(_)))).starts_with(r#"Answers: {"action":"cancel"}"#));
}
