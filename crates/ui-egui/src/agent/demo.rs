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
        title: "Run circle.py on the document".into(),
        kind: "execute".into(),
        tool: "t3".into(),
        key: "python3 circle.py".into(),
        detail: Some("python3 circle.py".into()),
        choices: vec![
            Choice { id: "once".into(), name: "Allow once".into(), kind: "allow_once".into() },
            Choice { id: "always".into(), name: "Allow for session".into(), kind: "allow_always".into() },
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
