//! A sample conversation (`agent.demo`) with every kind of entry, for previews of the panel.

use super::transcript::{Choice, Entry, ModelChoice, Tool};
use crate::SplinxApp;

const ANSWER: &str = "I'll recolour the circle and add the shadow with a **short script**, so you can tweak it later.

### What changes
- Fill: `#FFFFFF` → `#3B5BDB`
- A *drop shadow*: blur 12, opacity 35 %
- [x] The stroke stays as it is

| Property | Before | After |
|:--|:--|--:|
| Fill | white | blue |
| Shadow | none | 12 pt |

The shadow fades like a Gaussian, $a(r) = e^{-r^2/2\\sigma^2}$, with

$$\\sigma = \\frac{\\text{blur}}{2} = 6\\,\\text{pt}$$

```python
from splinx import draw as sx

circle = sx.find(kind=\"ellipse\")[0]
circle.fill = \"#3B5BDB\"
circle.effect(\"dropShadow\", blur=12, opacity=0.35)
```

See the [Script panel docs](https://github.com/hertjo/splinx) for more.";

pub fn fill(app: &mut SplinxApp) {
    let rt = &mut app.agent;
    rt.new_chat();
    rt.push(Entry::User { text: "Make the circle blue and add a soft shadow. Keep the stroke as it is.".into(), chips: vec!["selection".into()] });
    rt.push(Entry::Thought {
        text: "The selection is one ellipse with a white fill and a 1 pt black stroke. A drop shadow effect keeps it editable.".into(),
        open: false,
    });
    rt.push(Entry::Plan(vec![
        ("Read the selection".into(), "completed".into()),
        ("Recolour the fill".into(), "in_progress".into()),
        ("Add a drop shadow".into(), "pending".into()),
    ]));
    rt.push(Entry::Tool(Tool {
        id: "t1".into(),
        title: "Read the selection".into(),
        kind: "read".into(),
        status: "completed".into(),
        input: Some("splinx://selection".into()),
        output: Some("1 ellipse · fill #FFFFFF · stroke 1 pt #000000".into()),
        ..Default::default()
    }));
    rt.push(Entry::Agent { text: ANSWER.into() });
    let mut edit =
        Tool { id: "t2".into(), title: "Edit circle.py".into(), kind: "edit".into(), status: "in_progress".into(), open: true, ..Default::default() };
    edit.set_diffs(vec![(
        "circle.py".into(),
        Some("from splinx import draw as sx\n\ncircle = sx.find(kind=\"ellipse\")[0]\ncircle.fill = \"#FFFFFF\"\n".into()),
        "from splinx import draw as sx\n\ncircle = sx.find(kind=\"ellipse\")[0]\ncircle.fill = \"#3B5BDB\"\ncircle.effect(\"dropShadow\", blur=12, opacity=0.35)\n".into(),
    )]);
    rt.push(Entry::Tool(edit));
    rt.push(Entry::Permission {
        request: 0,
        title: "Run this command in a shell on this computer; it can read and change any of your files.".into(),
        kind: "execute".into(),
        tool: "t3".into(),
        key: "shell:python3 circle.py".into(),
        resource: "python3 circle.py".into(),
        detail: Some("The agent's reason: Apply the new fill to the document".into()),
        choices: super::permission::standard_choices(),
        options: vec![
            Choice { id: "once".into(), name: "Allow once".into(), kind: "allow_once".into() },
            Choice { id: "no".into(), name: "Deny".into(), kind: "reject_once".into() },
        ],
        answer: None,
    });
    rt.options = [("default", "Default (recommended)"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")]
        .iter()
        .map(|(id, name)| ModelChoice { id: id.to_string(), name: name.to_string(), description: None })
        .collect();
    rt.busy = Some(crate::now_ms());
    app.ui.agent.open = true;
}

/// A sample chat that ends with an open question card (`agent.demo {questions: true}`).
pub fn questions(app: &mut SplinxApp) {
    use splinx_agent::{Question, QuestionOption};
    let opt = |label: &str, description: Option<&str>| QuestionOption {
        value: serde_json::Value::String(label.into()),
        label: label.into(),
        description: description.map(str::to_string),
    };
    let rt = &mut app.agent;
    rt.new_chat();
    rt.push(Entry::User { text: "Make an animation of the Pythagorean theorem".into(), chips: vec![] });
    rt.push(Entry::Agent { text: "A few choices first, so the animation fits what you have in mind.".into() });
    let questions = vec![
        Question {
            key: "question_0".into(),
            header: Some("Style".into()),
            text: "Which visual style should the animation have?".into(),
            options: vec![
                opt("Clean geometric (Recommended)", Some("Flat shapes, a calm palette, crisp labels")),
                opt("Chalkboard", Some("Hand-drawn strokes on a dark board")),
                opt("Blueprint", Some("White lines on blue, technical labels")),
            ],
            multi: false,
            other_key: Some("question_0_custom".into()),
            text_kind: "string".into(),
        },
        Question {
            key: "question_1".into(),
            header: Some("Length".into()),
            text: "How long should it run?".into(),
            options: vec![opt("About 10 s (Recommended)", None), opt("About 30 s", None)],
            multi: false,
            other_key: Some("question_1_custom".into()),
            text_kind: "string".into(),
        },
        Question {
            key: "question_2".into(),
            header: Some("Extras".into()),
            text: "What should it show besides the squares?".into(),
            options: vec![opt("The formula a² + b² = c²", None), opt("Area labels", None), opt("A rearrangement proof", None)],
            multi: true,
            other_key: Some("question_2_custom".into()),
            text_kind: "string".into(),
        },
    ];
    rt.ask(super::question::Source::Saved, String::new(), questions);
    if let Some(Entry::Question(c)) = rt.entries.last_mut() {
        c.pick(0, 0);
        c.pick(2, 0);
        c.pick(2, 1);
        c.focus = 1;
    }
    rt.busy = Some(crate::now_ms());
    app.ui.agent.open = true;
}

/// A sample chat whose tool activity folded into summary rows (`agent.demo {activity: true}`):
/// one group with a failed call that stays visible, one the user opened again.
pub fn activity(app: &mut SplinxApp) {
    let now = crate::now_ms();
    let tool = |id: &str, title: &str, kind: &str, status: &str, from: f64, to: f64| {
        Entry::Tool(Tool {
            id: id.into(),
            title: title.into(),
            kind: kind.into(),
            status: status.into(),
            started: Some(now - 60_000.0 + from * 1000.0),
            ended: Some(now - 60_000.0 + to * 1000.0),
            ..Default::default()
        })
    };
    let edit = |id: &str, path: &str, from: f64, to: f64| {
        let mut t = Tool {
            id: id.into(),
            title: format!("Edit {path}"),
            kind: "edit".into(),
            status: "completed".into(),
            started: Some(now - 60_000.0 + from * 1000.0),
            ended: Some(now - 60_000.0 + to * 1000.0),
            ..Default::default()
        };
        t.set_diffs(vec![(path.into(), Some("fill = \"#222222\"\n".into()), "fill = \"#3B5BDB\"\nalign(\"center\")\n".into())]);
        Entry::Tool(t)
    };
    let rt = &mut app.agent;
    rt.new_chat();
    rt.push(Entry::User { text: "Tidy the logo: align the shapes, use the brand blue and export an SVG.".into(), chips: vec!["selection".into()] });
    rt.push(Entry::Thought { text: "Five shapes, slightly off-centre; the brand colour is in palette.py.".into(), open: false });
    rt.push(tool("a1", "Read the selection", "read", "completed", 0.0, 0.4));
    rt.push(tool("a2", "Search palette.py for brand colours", "search", "completed", 0.4, 0.9));
    rt.push(tool("a3", "python3 palette.py --list", "execute", "completed", 0.9, 1.6));
    rt.push(Entry::Permission {
        request: u64::MAX,
        title: "Edit logo.py".into(),
        kind: "edit".into(),
        tool: "a4".into(),
        key: String::new(),
        resource: String::new(),
        detail: None,
        choices: vec![],
        options: vec![],
        answer: Some("Allowed once".into()),
    });
    rt.push(edit("a4", "logo.py", 1.6, 2.9));
    rt.push(edit("a5", "palette.py", 2.9, 3.4));
    rt.push(tool("a6", "Export logo.svg to /Volumes/Brand", "execute", "failed", 3.4, 4.2));
    rt.push(Entry::Agent {
        text: "The five shapes are centred on the artboard and use the brand blue `#3B5BDB` now. The export to the brand drive failed (it is read-only), so I'll write it next to the document instead.".into(),
    });
    rt.push(tool("b1", "Export logo.svg", "execute", "completed", 10.0, 11.1));
    rt.push(tool("b2", "Check logo.svg", "read", "completed", 11.1, 11.5));
    rt.push(Entry::Agent { text: "Done: **logo.svg** is next to the document.".into() });
    let start = rt.entries.len() - 3;
    rt.activity.set(start, true);
    app.ui.agent.open = true;
}
