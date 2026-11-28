//! Equation steps on the timeline ([`splinx_doc::eqmorph::steps`]): a derivation set in one go
//! (`equation.steps`), one step's options (`equation.stepOptions`), and the typesetting every step needs before a
//! frame can show it ([`Session::sync_steps`]).

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop, Tied};
use splinx_doc::eqmorph::steps::{self, MAX_STEPS, StepOptions};
use splinx_doc::eqmorph::store;

use super::*;
use crate::tex::TexKey;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "equation.steps",
            "Equation Steps",
            [],
            None,
            "{id?, steps: [{latex, t: seconds (the step is shown from then; its transition ends there) or {at: a narration word or marker, n?, offset?} (complete on the word), or word: a narration word or marker (n?, offset?: the transition starts on it), duration?: seconds of transition before t (1; 0: a cut), ease?, hints?: [{a, b, na?, nb?: which occurrence (1)}] (a text of the step before that becomes a text of this one; one side empty: the other fades), cancel?: [text of the step before], stagger?: 0–0.9 (0.2), arc?: arc scale (1), copies?: bool (false: leftover glyphs fade; true: they pair with copies of the same symbol), force?: bool, mode?: rewrite|below|replace (rewrite: in place; below: built on the next line from copies, the line above stays; replace: the old statement gives way), align?: bool (true: the first relation stays where it was), strikeColor?: #rrggbb (cancel strikes; the equation's colour by default), keepColours?: bool (glyphs this source leaves in the equation's colour keep the colour they had in the step before)}], keep?: bool, keepColours?: bool (every step keeps colours unless it says otherwise)} a derivation on an equation (the selected one by default): each step rewrites the equation into its source, glyph by glyph (equation.match shows how); \\cancel{…} in a step strikes that part out in the next; replaces the equation's steps unless keep; one undo step → {id, steps, sources, waiting: sources still typesetting (the app typesets them in the background)}",
            has_doc,
            set_steps
        ),
        cmd!(
            "equation.stepOptions",
            "Equation Step Options",
            [],
            None,
            "{id?, t: the step's time, duration?, ease?, hints?, cancel?, stagger?, arc?, copies?, force?, mode?, align?, strikeColor?, keepColours?, latex?, word?: a narration word or marker the transition starts on from now on (n?, offset?; null: it no longer follows a word)} change one step of an equation (the selected one by default); a step that starts on a word keeps starting there (a longer duration ends it later); no options → the step → {t, latex, ease, options, word: {at, n, offset, start} when it follows a narration word or marker}",
            has_doc,
            step_options
        ),
        cmd!(
            "equation.insertStep",
            "Insert Step After",
            [],
            None,
            "{id?, t: the step's time, latex?: the new step's source (by default the step's own, to edit into the next), at?: seconds when the new step is complete (by default its transition plus a second after t, or halfway to the next step when that comes sooner)} a step after the step at t with the same options (not tied to a word); one undo step → {t, latex}",
            has_doc,
            insert_step
        ),
    ]
}

/// The equation `p` names (or the selected one).
fn target(s: &Session, p: &Value, cmd: &str) -> Result<NodeId> {
    super::equation::target_id(s, p, cmd)
}

/// A step's options from `p` over `base`.
pub(crate) fn options(p: &Value, cmd: &str, mut o: StepOptions) -> Result<StepOptions> {
    let num = |k: &str, lo: f64, hi: f64| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_f64().filter(|x| (lo..=hi).contains(x)).map(Some).ok_or_else(|| bad(cmd, format!("`{k}` must be {lo}–{hi}"))),
        }
    };
    if let Some(d) = num("duration", 0.0, 600.0)? {
        o.duration = d;
    }
    if let Some(v) = num("stagger", 0.0, 0.9)? {
        o.stagger = v;
    }
    if let Some(v) = num("arc", -4.0, 4.0)? {
        o.arc = v;
    }
    if p.get("hints").is_some() {
        o.hints = super::equation::hints_param(p, cmd)?;
    }
    if p.get("cancel").is_some() {
        o.cancel = super::equation::strings_param(p, "cancel", cmd)?;
    }
    if p.get("copies").is_some() {
        o.copies = bool_or(p, "copies", false);
    }
    if p.get("force").is_some() {
        o.force = bool_or(p, "force", false);
    }
    if let Some(v) = p.get("mode").filter(|v| !v.is_null()) {
        o.mode = v.as_str().and_then(steps::StepMode::parse).ok_or_else(|| bad(cmd, "`mode` is rewrite, below or replace"))?;
    }
    if p.get("align").is_some() {
        o.align = bool_or(p, "align", true);
    }
    if p.get("keepColours").is_some() {
        o.keep_colours = bool_or(p, "keepColours", false);
    }
    match p.get("strikeColor") {
        None => {}
        Some(Value::Null) => o.strike_color = None,
        Some(v) => {
            let c = v.as_str().filter(|c| steps::hex(c).is_some()).ok_or_else(|| bad(cmd, "`strikeColor` is #rrggbb"))?;
            o.strike_color = Some(c.to_string());
        }
    }
    Ok(o)
}

fn latex_of(v: &Value, cmd: &str) -> Result<String> {
    let s = v.as_str().ok_or_else(|| bad(cmd, "a step's `latex` must be a string"))?;
    if s.trim().is_empty() || s.len() > splinx_doc::equation::MAX_LATEX {
        return Err(bad(cmd, format!("a step's `latex` must be 1 to {} bytes", splinx_doc::equation::MAX_LATEX)));
    }
    Ok(s.to_string())
}

/// One step of `equation.steps`.
struct Step {
    t: f64,
    latex: String,
    ease: Option<Ease>,
    options: StepOptions,
    /// The marker (a narration word) the step's time follows.
    cue: Option<splinx_doc::mix::Cue>,
}

/// A step's time: `t` (seconds, or `{at, n?, offset?}`: when the step is complete, at a marker), or `word` (with
/// `n?`, `offset?`): the transition starts on that narration word or marker. → (key time, cue, starts on the word)
fn step_time(s: &Session, st: &Value, o: &StepOptions, cmd: &str) -> Result<(f64, Option<splinx_doc::mix::Cue>, bool)> {
    if let Some(w) = st.get("word").filter(|w| !w.is_null()) {
        let word = w.as_str().map(str::trim).filter(|w| !w.is_empty()).ok_or_else(|| bad(cmd, "`word` is a narration word or a marker's name"))?;
        let mut cue = json!({"at": word});
        for k in ["n", "offset"] {
            if let Some(v) = st.get(k) {
                cue[k] = v.clone();
            }
        }
        let (start, cue) = super::anim_markers::time_param(s, cmd, "word", &cue)?;
        let mut cue = cue.ok_or_else(|| bad(cmd, "`word` needs a marker"))?;
        // the key is where the transition ends: the word, then the transition
        cue.offset += o.duration;
        return Ok((start + o.duration, Some(cue), true));
    }
    let v = st.get("t").ok_or_else(|| bad(cmd, "each step needs a time: `t` (seconds or {at: word}) or `word`"))?;
    let (t, cue) = super::anim_markers::time_param(s, cmd, "t", v)?;
    if t > 86_400.0 {
        return Err(bad(cmd, "a step's time is at most a day"));
    }
    Ok((t, cue, false))
}

fn parse_steps(s: &Session, p: &Value, cmd: &str) -> Result<Vec<Step>> {
    let list = p.get("steps").and_then(Value::as_array).ok_or_else(|| bad(cmd, "`steps` (a list of {latex, t}) is required"))?;
    if list.is_empty() || list.len() > MAX_STEPS {
        return Err(bad(cmd, format!("`steps` holds 1 to {MAX_STEPS} steps")));
    }
    let mut out = vec![];
    let base = StepOptions { keep_colours: bool_or(p, "keepColours", false), ..StepOptions::default() };
    for st in list {
        let latex = latex_of(st.get("latex").unwrap_or(&Value::Null), cmd)?;
        let ease = super::animation::ease_of(cmd, st)?;
        let mut options = options(st, cmd, base.clone())?;
        let (t, cue, on_word) = step_time(s, st, &options, cmd)?;
        options.on_word = on_word;
        out.push(Step { t, latex, ease, options, cue });
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    if out.windows(2).any(|w| (w[1].t - w[0].t).abs() < 1e-4) {
        return Err(bad(cmd, "two steps at the same time"));
    }
    Ok(out)
}

fn set_steps(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.steps";
    let id = target(s, p, C)?;
    let steps = parse_steps(s, p, C)?;
    let keep = bool_or(p, "keep", false);
    let n = steps.len();
    let last = steps.last().map_or(0.0, |s| s.t);
    s.edit("Equation Steps", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        let latex = Tied::Key(Prop::Latex);
        if !keep {
            a.track_mut(id, &Prop::Latex).keys.clear();
            a.ties.retain(|x| !(x.node == id && x.what == latex));
        }
        for st in steps {
            let tr = a.track_mut(id, &Prop::Latex);
            tr.set(st.t, AnimValue::Text(st.latex), Some(st.ease.unwrap_or_default()));
            if let Some(k) = tr.keys.iter_mut().find(|k| (k.t - st.t).abs() < 1e-4) {
                k.step = (st.options != StepOptions::default()).then(|| Box::new(st.options));
            }
            // a step on a word follows it when the narration is re-voiced or the word moved
            if let Some(cue) = st.cue {
                a.tie(id, latex.clone(), st.t, cue);
            }
        }
        a.duration = a.duration.max(last);
        Ok(())
    })?;
    let waiting = s.sync_steps();
    let sources = s.doc()?.doc.animation.as_ref().and_then(|a| a.track(id, &Prop::Latex)).map_or(0, |tr| tr.keys.len());
    Ok(json!({"id": id.0, "steps": n, "sources": sources, "waiting": waiting}))
}

fn step_json(a: &Animation, id: NodeId, k: &splinx_doc::animation::Key) -> Value {
    let o = k.step.as_deref().cloned().unwrap_or_default();
    let tie = a.ties.iter().find(|x| x.node == id && x.what == Tied::Key(Prop::Latex) && (x.t - k.t).abs() < 1e-4);
    let cue = tie.map(|x| {
        // a step on a word reports the word and the offset of its start
        let offset = if o.on_word { x.cue.offset - o.duration } else { x.cue.offset };
        json!({"at": x.cue.marker, "n": x.cue.n, "offset": (offset * 1e6).round() / 1e6, "start": o.on_word})
    });
    json!({"t": k.t, "latex": steps::key_latex(k), "ease": k.ease.name(), "options": serde_json::to_value(&o).unwrap_or(Value::Null), "word": cue})
}

fn step_options(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.stepOptions";
    let id = target(s, p, C)?;
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite()).ok_or_else(|| bad(C, "`t` (the step's time) is required"))?;
    let key = {
        let d = &s.doc()?.doc;
        let tr = d.animation.as_ref().and_then(|a| a.track(id, &Prop::Latex)).ok_or_else(|| bad(C, "the equation has no steps"))?;
        tr.keys.iter().find(|k| (k.t - t).abs() < 1e-3).cloned().ok_or_else(|| bad(C, format!("no step at {t} s")))?
    };
    let asks =
        ["duration", "ease", "hints", "cancel", "stagger", "arc", "copies", "force", "mode", "align", "strikeColor", "keepColours", "latex", "word"]
            .iter()
            .any(|k| p.get(*k).is_some());
    if !asks {
        let a = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
        return Ok(step_json(&a, id, &key));
    }
    let before = key.step.as_deref().cloned().unwrap_or_default();
    let mut o = options(p, C, before.clone())?;
    let ease = super::animation::ease_of(C, p)?;
    let latex = match p.get("latex") {
        Some(v) => Some(latex_of(v, C)?),
        None => None,
    };
    // `word`: the step starts on that word from now on (its key moves there, `duration` later); null: it no longer
    // follows a word (it stays where it is)
    let retie: Option<(f64, Option<splinx_doc::mix::Cue>)> = match p.get("word") {
        None => None,
        Some(Value::Null) => Some((key.t, None)),
        Some(_) => {
            let (t, cue, _) = step_time(s, p, &o, C)?;
            Some((t, cue))
        }
    };
    let new_t = match &retie {
        Some((t, cue)) => {
            o.on_word = cue.is_some();
            *t
        }
        // a step that starts on a word keeps starting there: a longer transition ends later
        None if o.on_word => (key.t + o.duration - before.duration).max(0.0),
        None => key.t,
    };
    let shift = if retie.is_none() { new_t - key.t } else { 0.0 };
    {
        let d = &s.doc()?.doc;
        let clash = d
            .animation
            .as_ref()
            .and_then(|a| a.track(id, &Prop::Latex))
            .is_some_and(|tr| tr.keys.iter().any(|k| (k.t - key.t).abs() > 1e-9 && (k.t - new_t).abs() < 1e-4));
        if clash {
            return Err(bad(C, "the step would end on another step: move one first"));
        }
    }
    s.edit("Equation Step Options", |d, _| {
        let a = d.animation.as_mut().ok_or(EngineError::NoNode(id))?;
        let tr = a.tracks.iter_mut().find(|tr| tr.node == id && tr.prop == Prop::Latex).ok_or(EngineError::NoNode(id))?;
        if let Some(k) = tr.keys.iter_mut().find(|k| (k.t - key.t).abs() < 1e-9) {
            k.step = (o != StepOptions::default()).then(|| Box::new(o));
            if let Some(e) = ease {
                k.ease = e;
            }
            if let Some(l) = latex {
                k.value = AnimValue::Text(l);
            }
            k.t = new_t;
        }
        tr.keys.sort_by(|x, y| x.t.total_cmp(&y.t));
        if shift != 0.0 {
            for tie in a.ties.iter_mut().filter(|x| x.node == id && x.what == Tied::Key(Prop::Latex) && (x.t - key.t).abs() < 1e-4) {
                tie.t = new_t;
                tie.cue.offset += shift;
            }
        }
        if let Some((_, cue)) = retie {
            let latex = Tied::Key(Prop::Latex);
            a.ties.retain(|x| !(x.node == id && x.what == latex && (x.t - key.t).abs() < 1e-4));
            if let Some(cue) = cue {
                a.tie(id, latex, new_t, cue);
            }
        }
        a.duration = a.duration.max(new_t);
        Ok(())
    })?;
    s.sync_steps();
    let a = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let k = a.track(id, &Prop::Latex).and_then(|tr| tr.keys.iter().find(|k| (k.t - new_t).abs() < 1e-9)).ok_or(EngineError::NoNode(id))?;
    Ok(step_json(&a, id, k))
}

fn insert_step(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "equation.insertStep";
    let id = target(s, p, C)?;
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite()).ok_or_else(|| bad(C, "`t` (the step's time) is required"))?;
    let (key, next) = {
        let d = &s.doc()?.doc;
        let tr = d.animation.as_ref().and_then(|a| a.track(id, &Prop::Latex)).ok_or_else(|| bad(C, "the equation has no steps"))?;
        let i = tr.keys.iter().position(|k| (k.t - t).abs() < 1e-3).ok_or_else(|| bad(C, format!("no step at {t} s")))?;
        (tr.keys.get(i).cloned().ok_or(EngineError::NoNode(id))?, tr.keys.get(i + 1).map(|k| k.t))
    };
    let mut o = key.step.as_deref().cloned().unwrap_or_default();
    o.on_word = false;
    let latex = match p.get("latex") {
        Some(v) => latex_of(v, C)?,
        None => steps::key_latex(&key).unwrap_or_default().to_string(),
    };
    let gap = o.duration.max(0.5) + 1.0;
    let at = match p.get("at") {
        Some(v) => {
            v.as_f64().filter(|a| a.is_finite() && *a > key.t + 1e-3 && *a <= 86_400.0).ok_or_else(|| bad(C, "`at` is a time after the step"))?
        }
        None => match next {
            Some(n) if n - key.t < 2.0 * gap => (key.t + n) / 2.0,
            _ => key.t + gap,
        },
    };
    if next.is_some_and(|n| (n - at).abs() < 1e-4) {
        return Err(bad(C, "there is a step at that time already"));
    }
    // the new step's transition fits between the two
    o.duration = o.duration.min(at - key.t);
    s.edit("Insert Step", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        let tr = a.track_mut(id, &Prop::Latex);
        tr.set(at, AnimValue::Text(latex.clone()), Some(key.ease));
        if let Some(k) = tr.keys.iter_mut().find(|k| (k.t - at).abs() < 1e-4) {
            k.step = (o != StepOptions::default()).then(|| Box::new(o));
        }
        a.duration = a.duration.max(at);
        Ok(())
    })?;
    s.sync_steps();
    Ok(json!({"t": at, "latex": latex}))
}

impl Session {
    /// The typesetting equation steps need that isn't done: both pages of every step source of every equation
    /// with steps. The app typesets these in the background ([`Session::sync_steps`] then puts them in place).
    pub fn step_keys_missing(&self) -> Vec<TexKey> {
        let mut out = vec![];
        for (head, latex) in self.step_sources() {
            if store::has(&head, &latex) {
                continue;
            }
            let (display, coded, _) = crate::tex::span_keys(&head, &latex);
            for k in std::iter::once(display).chain(coded) {
                if self.typesetter.cached(&k).is_none() && !out.contains(&k) {
                    out.push(k);
                }
            }
        }
        out
    }

    /// Every (preamble, source) the active document's equation steps show.
    fn step_sources(&self) -> Vec<(String, String)> {
        let Some(st) = self.active() else { return vec![] };
        let d = &st.doc;
        let Some(a) = d.animation.as_ref() else { return vec![] };
        let mut out = vec![];
        for tr in a.tracks.iter().filter(|tr| tr.prop == Prop::Latex) {
            let Some(eq) = d.node(tr.node).and_then(|n| n.equation.as_deref()) else { continue };
            for src in steps::sources(tr, &eq.latex) {
                let k = (eq.preamble.clone(), src.to_string());
                if !out.contains(&k) {
                    out.push(k);
                }
            }
        }
        out
    }

    /// [`Session::sync_steps`] without typesetting: → how many sources were put in place now (the app calls this
    /// every frame; nothing to do costs a lookup per source).
    pub fn sync_steps_ready(&self) -> usize {
        let mut placed = 0;
        for (head, latex) in self.step_sources() {
            if store::has(&head, &latex) {
                continue;
            }
            if let Some(Ok(sp)) = self.typesetter.spanned_cached(&head, &latex) {
                store::put(&head, Arc::new(sp));
                placed += 1;
            }
        }
        placed
    }

    /// Put every step source that is typeset into place for frames ([`splinx_doc::eqmorph::store`]), typesetting
    /// what isn't where blocking is allowed (headless sessions, exports). → how many still wait for the
    /// background.
    pub fn sync_steps(&self) -> usize {
        let mut waiting = 0;
        for (head, latex) in self.step_sources() {
            if store::has(&head, &latex) {
                continue;
            }
            let r = match self.typesetter.spanned_cached(&head, &latex) {
                Some(r) => Some(r),
                None if self.tex_blocking => Some(self.typesetter.spanned(&head, &latex)),
                None => None,
            };
            match r {
                Some(Ok(sp)) => store::put(&head, Arc::new(sp)),
                // a source LaTeX rejects shows the step before it
                Some(Err(_)) => {}
                None => waiting += 1,
            }
        }
        waiting
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tex::Typesetter;
    use crate::tex::tests::FakeRunner;
    use splinx_doc::eqmorph::steps::At;

    fn session() -> (Session, u64) {
        let mut s = Session::new();
        s.typesetter = Arc::new(Typesetter::new(Some(FakeRunner::new())));
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        // a preamble of its own: the process-wide store isn't shared with other tests
        s.execute("equation.preamble", &json!({"preamble": format!("% steps {}", std::process::id())})).unwrap();
        let id = s.execute("equation.create", &json!({"latex": "ab = c", "x": 50, "y": 100, "size": 20})).unwrap()["id"].as_u64().unwrap();
        (s, id)
    }

    fn track(s: &Session, id: u64) -> splinx_doc::animation::Track {
        s.doc().unwrap().doc.animation.as_ref().unwrap().track(NodeId(id), &Prop::Latex).unwrap().clone()
    }

    #[test]
    fn steps_are_set_as_one_undo_step_and_typeset_for_frames() {
        let (mut s, id) = session();
        let r = s
            .execute(
                "equation.steps",
                &json!({"id": id, "steps": [
                    {"latex": "ab = c", "t": 0},
                    {"latex": "ba = c", "t": 2, "duration": 0.5, "ease": "linear", "hints": [{"a": "a", "b": "a"}]},
                    {"latex": "b = c", "t": 4},
                ]}),
            )
            .unwrap();
        assert_eq!(r["steps"], 3);
        assert_eq!(r["waiting"], 0, "headless: typeset now");
        let tr = track(&s, id);
        assert_eq!(tr.keys.len(), 3);
        let o = tr.keys[1].step.as_deref().unwrap();
        assert_eq!((o.duration, o.hints.len()), (0.5, 1));
        assert!(tr.keys[2].step.is_none(), "defaults aren't stored");
        assert!(matches!(steps::at(&tr, "ab = c", 1.75), At::Between { .. }));
        assert_eq!(steps::at(&tr, "ab = c", 1.4), At::Hold("ab = c"), "a half-second transition");
        let head = s.doc().unwrap().doc.tex.head();
        for src in ["ab = c", "ba = c", "b = c"] {
            assert!(store::has(&head, src), "{src}");
        }
        // one undo step takes them all away
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.animation.as_ref().and_then(|a| a.track(NodeId(id), &Prop::Latex)).is_none_or(|t| t.keys.is_empty()));
        // keepColours for every step, unless a step says otherwise
        s.execute(
            "equation.steps",
            &json!({"id": id, "keepColours": true, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "b = c", "t": 1}, {"latex": "c = b", "t": 2, "keepColours": false}]}),
        )
        .unwrap();
        let keeps = |s: &Session| track(s, id).keys.iter().map(|k| k.step.as_ref().is_some_and(|o| o.keep_colours)).collect::<Vec<_>>();
        assert_eq!(keeps(&s), [true, true, false]);
        s.execute("equation.stepOptions", &json!({"id": id, "t": 2, "keepColours": true})).unwrap();
        assert_eq!(keeps(&s), [true, true, true]);
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        // errors
        assert!(s.execute("equation.steps", &json!({"id": id, "steps": []})).is_err());
        assert!(s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "x", "t": 1}, {"latex": "y", "t": 1}]})).is_err());
        assert!(s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "x", "t": 1, "stagger": 3}]})).is_err());
    }

    #[test]
    fn step_options_edit_one_step_and_keys_save_and_load() {
        let (mut s, id) = session();
        s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "b = c", "t": 2}]})).unwrap();
        let r = s.execute("equation.stepOptions", &json!({"id": id, "t": 2})).unwrap();
        assert_eq!(r["latex"], "b = c");
        assert_eq!(r["options"]["duration"], 1.0);
        let r = s.execute("equation.stepOptions", &json!({"id": id, "t": 2, "duration": 0.25, "cancel": ["a"], "ease": "bounce"})).unwrap();
        assert_eq!(r["options"]["duration"], 0.25);
        assert_eq!(r["options"]["cancel"], json!(["a"]));
        assert!(s.execute("equation.stepOptions", &json!({"id": id, "t": 7})).is_err());
        // anim.setKey adds a step too (its own source when no value)
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "latex", "t": 5, "value": "c = b"})).unwrap();
        assert_eq!(track(&s, id).keys.len(), 3);
        assert!(s.execute("anim.setKey", &json!({"ids": [id], "prop": "latex", "t": 6, "value": 3})).is_err());
        let doc = s.doc().unwrap().doc.clone();
        let back = splinx_format::load(&splinx_format::save(&doc, false)).unwrap();
        assert_eq!(back.animation, doc.animation);
    }

    #[test]
    fn frames_render_headless() {
        let (mut s, id) = session();
        s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "abcdefgh = c", "t": 1}]})).unwrap();
        let dir = splinx_testkit::temp_dir("eqsteps-frames");
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_string_lossy()})).unwrap();
        let n = r["frames"].as_u64().unwrap_or(0);
        assert!(n >= 3, "{r}");
        let a = std::fs::read(dir.join("f-00001.png")).unwrap();
        let m = std::fs::read(dir.join(format!("f-{:05}.png", n / 2 + 1))).unwrap();
        assert!(a != m, "the equation changes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Terms the sources colour keep their colour once the equation has steps (the fake typesetter colours `§` red),
    /// in the step that is the equation's own source too.
    #[test]
    fn coloured_terms_keep_their_colour_in_steps() {
        let (mut s, _) = session();
        let id = s.execute("equation.create", &json!({"latex": "a§ = c", "x": 50, "y": 200, "size": 20, "color": "#16143C"})).unwrap()["id"]
            .as_u64()
            .unwrap();
        s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "a§ = c", "t": 0}, {"latex": "§a = c", "t": 2}]})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let a = doc.animation.as_deref().unwrap();
        for t in [0.0, 0.5, 1.5, 3.0] {
            let f = a.frame(&doc, t);
            let n = f.node(NodeId(id)).unwrap();
            let colours = &n.equation.as_ref().unwrap().colours;
            // held: red; on the way, glyphs turning between red and the equation's colour
            assert!(colours.iter().any(|c| c.rgb == 0xFF0000) || (t == 1.5 && !colours.is_empty()), "at {t}: {colours:?}");
            assert!(splinx_doc::equation::coloured_parts(n).is_some(), "at {t}: drawn in its colours");
        }
    }

    #[test]
    fn steps_on_words_follow_the_narration() {
        let (mut s, id) = session();
        s.execute("anim.marker.set", &json!({"name": "subtract", "t": 2.0})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "solve", "t": 5.0})).unwrap();
        s.execute(
            "equation.steps",
            &json!({"id": id, "steps": [
                {"latex": "ab = c", "t": 0},
                {"latex": "b = c", "word": "subtract", "duration": 1},
                {"latex": "c = b", "t": {"at": "solve", "offset": 0.5}},
            ]}),
        )
        .unwrap();
        let times = |s: &Session| track(s, id).keys.iter().map(|k| k.t).collect::<Vec<_>>();
        assert_eq!(times(&s), [0.0, 3.0, 5.5], "on the word plus its transition; at the marker plus the offset");
        let r = s.execute("equation.stepOptions", &json!({"id": id, "t": 3.0})).unwrap();
        assert_eq!(r["word"]["at"], "subtract");
        assert_eq!(r["word"]["start"], true);
        assert_eq!(r["word"]["offset"], 0.0);
        // re-voiced: the words come later, the steps with them
        s.execute("anim.marker.set", &json!({"name": "subtract", "t": 4.0})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "solve", "t": 8.0})).unwrap();
        assert_eq!(times(&s), [0.0, 5.0, 8.5]);
        // a quicker transition still starts on its word
        s.execute("equation.stepOptions", &json!({"id": id, "t": 5.0, "duration": 0.5})).unwrap();
        assert_eq!(times(&s), [0.0, 4.5, 8.5]);
        s.execute("anim.marker.set", &json!({"name": "subtract", "t": 1.0})).unwrap();
        assert_eq!(times(&s), [0.0, 1.5, 8.5]);
        // a word that isn't there says so
        let e = s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "x", "word": "nowhere"}]})).unwrap_err().to_string();
        assert!(e.contains("nowhere"), "{e}");
        // replacing the steps drops their ties
        s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "b = c", "t": 2}]})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "subtract", "t": 6.0})).unwrap();
        assert_eq!(times(&s), [0.0, 2.0]);
    }

    /// Start on Word and Not on a Word (the Timeline's step menu), then the word moving takes the step with it.
    #[test]
    fn a_step_starts_on_a_word_given_later_and_lets_go_of_it() {
        let (mut s, id) = session();
        s.execute("anim.marker.set", &json!({"name": "divide", "t": 4.0})).unwrap();
        s.execute("equation.steps", &json!({"id": id, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "b = c", "t": 2, "duration": 0.8}]})).unwrap();
        let times = |s: &Session| track(s, id).keys.iter().map(|k| k.t).collect::<Vec<_>>();
        let r = s.execute("equation.stepOptions", &json!({"id": id, "t": 2, "word": "divide"})).unwrap();
        assert_eq!(r["t"], 4.8, "the transition starts on the word: {r}");
        assert_eq!(r["word"]["at"], "divide");
        assert_eq!(r["word"]["start"], true);
        assert_eq!(times(&s), [0.0, 4.8]);
        s.execute("anim.marker.set", &json!({"name": "divide", "t": 6.0})).unwrap();
        assert_eq!(times(&s), [0.0, 6.8], "it follows the word");
        let r = s.execute("equation.stepOptions", &json!({"id": id, "t": 6.8, "word": null})).unwrap();
        assert!(r["word"].is_null(), "{r}");
        s.execute("anim.marker.set", &json!({"name": "divide", "t": 1.0})).unwrap();
        assert_eq!(times(&s), [0.0, 6.8], "it stays where it was");
        assert!(s.execute("equation.stepOptions", &json!({"id": id, "t": 6.8, "word": "nowhere"})).is_err());
        // one undo step each: undoing the last marker move and Not on a Word ties it to the word again
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(times(&s), [0.0, 6.8]);
        assert_eq!(s.execute("equation.stepOptions", &json!({"id": id, "t": 6.8})).unwrap()["word"]["at"], "divide");
    }

    /// Insert Step After: a copy of the step after it, with its options, between it and the next.
    #[test]
    fn insert_step_after_copies_the_step_between_it_and_the_next() {
        let (mut s, id) = session();
        s.execute(
            "equation.steps",
            &json!({"id": id, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "b = c", "t": 2, "duration": 0.5, "stagger": 0.4}, {"latex": "c = b", "t": 3}]}),
        )
        .unwrap();
        let r = s.execute("equation.insertStep", &json!({"id": id, "t": 2})).unwrap();
        assert_eq!(r["t"], 2.5, "halfway to the next step, which comes sooner than 1.5 s: {r}");
        assert_eq!(r["latex"], "b = c");
        let tr = track(&s, id);
        assert_eq!(tr.keys.iter().map(|k| k.t).collect::<Vec<_>>(), [0.0, 2.0, 2.5, 3.0]);
        let o = tr.keys[2].step.as_deref().cloned().unwrap();
        assert_eq!((o.duration, o.stagger), (0.5, 0.4));
        // after the last step: its transition plus a second
        let r = s.execute("equation.insertStep", &json!({"id": id, "t": 3, "latex": "c = a b"})).unwrap();
        assert_eq!((r["t"].as_f64(), r["latex"].as_str()), (Some(5.0), Some("c = a b")));
        assert!(s.execute("equation.insertStep", &json!({"id": id, "t": 3, "at": 2})).is_err(), "before the step");
        assert!(s.execute("equation.insertStep", &json!({"id": id, "t": 9})).is_err(), "no step there");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(track(&s, id).keys.len(), 4);
    }
}
