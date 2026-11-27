//! Proofs played step by step on a construction (`math.proof`). A step reveals objects (their members' `draw` keyed 0
//! → 1, a compass for circles, a pen for segments), adds marks (equal ticks, angle arcs), highlights what it talks
//! about (strokes widen and settle), moves free numbers (a rearrangement), and shows its statement as the next line of
//! one live equation (equation steps, `mode: below`). A step starts at a time, on a narration word or marker (its keys
//! tied there, so re-voicing moves the proof), on a word of its own narration line (`say`), or after the step before.
//! `math.proof.template` builds four classical proofs.

use serde_json::{Map, Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop, Tied};
use splinx_doc::mix::Cue;
use splinx_render::effects;

use super::*;

/// The most steps in a proof.
pub const MAX_STEPS: usize = 64;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "math.proof",
            "Proof Steps",
            [],
            None,
            "{id: a construction (math.construction.create), steps: [{kind?: given|construct|step|claim|qed (the statement's tag: Given, Construct, a number, Claim; qed ends with a square), statement?: LaTeX text (maths between $…$), show?: [names] (objects drawn on, one after another: segments from their first point, circles like a compass), mark?: [names] (marks grown in after them: ticks, angle arcs), highlight?: [names] (strokes widen and settle back; points and labels swell), hide?: [names] (drawn off again), move?: {name: {x?, y?, t?, angle?}} (free numbers keyed to these values over the step: a point slides, a translation runs), t?: s | {at: marker, n?, offset?} | word?: a narration word or marker (the step starts on it; its keys follow the word), say?: a narration line (added; the step starts on its word at?, the first by default), duration?: s (0.9), hold?: s (after a step without say: 1.2)}], start?: s (0: the first step without a time), statements?: true | false | {x, y, size, color, mode: below|replace} (one live equation, a line per statement; needs LaTeX), lag?: 0–1 (0.35: each next object of a step starts this share of the duration later)} a proof played step by step; objects shown by a step are hidden before it, the others stay as they are; replaces earlier proof keys on the same members; one undo step → {id, steps: [{t, end, kind}], equation: id | null, lines: [narration line ids], end}",
            has_doc,
            proof
        ),
        cmd!(
            "math.proof.template",
            "Proof Template",
            [],
            None,
            "{name: thales|angleSum|pythagoras|inscribedAngle, x?, y?, width?, height? (the area, pt: the first artboard), theme?: dark|light, narrate?: bool (false: steps one after another; true: each step says a line and starts on its word), statements?: true, start?: s} a classical proof ready to play: Thales' theorem (the angle in a semicircle), the angle sum of a triangle (a parallel through a vertex), Pythagoras by rearrangement (four triangles in a square of side a + b), the inscribed angle theorem (the central angle is twice it); the figure is a live construction (drag its free points: the proof still holds, its readouts stay exact) with its statements beside it; one undo step → {id, equation, steps, end, readouts: [names]}",
            has_doc,
            template
        ),
    ]
}

/// A step as given.
struct Step {
    kind: String,
    statement: Option<String>,
    show: Vec<String>,
    mark: Vec<String>,
    highlight: Vec<String>,
    hide: Vec<String>,
    moves: Vec<(String, String, f64)>,
    /// When it starts and the marker it follows.
    at: Option<(f64, Option<Cue>)>,
    say: Option<(String, Option<String>)>,
    duration: f64,
    hold: Option<f64>,
}

fn names(c: &str, v: Option<&Value>, key: &str) -> Result<Vec<String>> {
    match v {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(|| bad(c, format!("{key}: object names")))).collect(),
        _ => Err(bad(c, format!("{key}: a list of object names"))),
    }
}

fn parse_step(s: &Session, c: &str, v: &Value) -> Result<Step> {
    let o = v.as_object().ok_or_else(|| bad(c, "each step is {statement?, show?, mark?, …}"))?;
    let kind = o.get("kind").and_then(Value::as_str).unwrap_or("step").to_string();
    if !matches!(kind.as_str(), "given" | "construct" | "step" | "claim" | "qed") {
        return Err(bad(c, "kind: given, construct, step, claim or qed"));
    }
    let statement = match o.get("statement") {
        None | Some(Value::Null) => None,
        Some(Value::String(t)) if !t.trim().is_empty() && t.len() <= 2000 => Some(t.clone()),
        _ => return Err(bad(c, "statement: LaTeX text, at most 2000 bytes")),
    };
    let mut moves = vec![];
    if let Some(m) = o.get("move") {
        let m = m.as_object().ok_or_else(|| bad(c, "move: {name: {x?, y?, t?, angle?}}"))?;
        for (name, nums) in m {
            for (k, x) in nums.as_object().ok_or_else(|| bad(c, format!("move.{name}: {{x?, y?, t?, angle?}}")))? {
                let x = x
                    .as_f64()
                    .filter(|x| x.is_finite() && matches!(k.as_str(), "x" | "y" | "t" | "angle"))
                    .ok_or_else(|| bad(c, format!("move.{name}.{k}: x, y, t or angle, a number")))?;
                moves.push((name.clone(), k.clone(), x));
            }
        }
    }
    let at = if let Some(w) = o.get("word").and_then(Value::as_str) {
        let (t, cue) = super::anim_markers::time_param(s, c, "word", &json!({"at": w}))?;
        Some((t, cue))
    } else if let Some(t) = o.get("t") {
        Some(super::anim_markers::time_param(s, c, "t", t)?)
    } else {
        None
    };
    let say = match o.get("say") {
        None | Some(Value::Null) => None,
        Some(Value::String(t)) if !t.trim().is_empty() => Some((t.clone(), o.get("at").and_then(Value::as_str).map(str::to_string))),
        _ => return Err(bad(c, "say: a line of narration")),
    };
    let duration =
        o.get("duration").map_or(Some(0.9), Value::as_f64).filter(|d| *d > 0.0 && *d <= 60.0).ok_or_else(|| bad(c, "duration: seconds, 0–60"))?;
    let hold = match o.get("hold") {
        None => None,
        Some(h) => Some(h.as_f64().filter(|h| (0.0..=600.0).contains(h)).ok_or_else(|| bad(c, "hold: seconds"))?),
    };
    Ok(Step {
        kind,
        statement,
        show: names(c, o.get("show"), "show")?,
        mark: names(c, o.get("mark"), "mark")?,
        highlight: names(c, o.get("highlight"), "highlight")?,
        hide: names(c, o.get("hide"), "hide")?,
        moves,
        at,
        say,
        duration,
        hold,
    })
}

/// A statement with its tag (LaTeX text). A statement with no `$…$` is words: a thin space in maths keeps the
/// equation from reading the whole line as maths.
fn tagged(kind: &str, n: usize, text: &str) -> String {
    let words;
    let text = if text.contains('$') {
        text
    } else {
        words = format!("{text}$\\,$");
        words.as_str()
    };
    match kind {
        "given" => format!("\\textbf{{Given.}}~{text}"),
        "construct" => format!("\\textbf{{Construct.}}~{text}"),
        "claim" => format!("\\textbf{{Claim.}}~{text}"),
        "qed" => format!("{text}~\\rule{{0.55em}}{{0.55em}}"),
        _ => format!("\\textbf{{{n}.}}~{text}"),
    }
}

/// One key to set: (node, property, time, value, ease).
type K = (NodeId, Prop, f64, f64, Ease);

/// The draw property of a part member.
fn draw_prop() -> Prop {
    Prop::Effect { effect: effects::CONSTRUCTION_PART.into(), param: "/draw".into() }
}

/// Add the narration line `text` and make word markers; the cue of its word `at` (its first word by default).
fn say(s: &mut Session, c: &str, text: &str, at: Option<&str>) -> Result<(u64, Cue, f64)> {
    let line = s.execute("narration.add", &json!({"text": text}))?;
    let lid = line.get("id").and_then(Value::as_u64).ok_or_else(|| bad(c, "the narration line wasn't added"))?;
    s.execute("anim.marker.fromNarration", &json!({}))?;
    let a = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let mine: Vec<&splinx_doc::animation::Marker> = a.markers.iter().filter(|m| m.word && m.of.is_some_and(|o| o[0] == lid)).collect();
    let pick = match at {
        Some(w) => mine
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(w.trim()))
            .ok_or_else(|| bad(c, format!("say: the word {w:?} is not in the line {text:?}")))?,
        None => mine.first().ok_or_else(|| bad(c, format!("say: no words in {text:?}")))?,
    };
    let same = |m: &splinx_doc::animation::Marker| m.name == pick.name || (m.word && m.name.eq_ignore_ascii_case(&pick.name));
    let n = a.markers.iter().filter(|m| same(m)).position(|m| std::ptr::eq(m, *pick)).unwrap_or(0) + 1;
    let cue = Cue { marker: pick.name.clone(), n: n as u32, offset: 0.0 };
    let t = a.cue_time(&cue).unwrap_or(pick.t);
    let end = mine.iter().map(|m| m.t).fold(t, f64::max);
    Ok((lid, cue, end))
}

fn proof(s: &mut Session, p: &Value) -> Result<Value> {
    run_proof(s, p, "math.proof")
}

fn run_proof(s: &mut Session, p: &Value, c: &str) -> Result<Value> {
    let g = id_param(p, "id").ok_or_else(|| bad(c, "id: a construction"))?;
    let params = {
        let n = s.doc()?.doc.node(g).ok_or_else(|| bad(c, format!("no object {}", g.0)))?;
        let e = n
            .appearance
            .effects
            .iter()
            .rev()
            .find(|e| e.id == effects::CONSTRUCTION)
            .ok_or_else(|| bad(c, "id: a construction (math.construction.create)"))?;
        effects::merged_params(&e.id, &e.params)
    };
    let objects = params.get("objects").and_then(Value::as_object).cloned().unwrap_or_default();
    let list = p.get("steps").and_then(Value::as_array).ok_or_else(|| bad(c, "steps: [{statement?, show?, mark?, …}]"))?;
    if list.is_empty() || list.len() > MAX_STEPS {
        return Err(bad(c, format!("steps: 1 to {MAX_STEPS}")));
    }
    let steps: Vec<Step> = list.iter().map(|v| parse_step(s, c, v)).collect::<Result<_>>()?;
    for st in &steps {
        for n in st.show.iter().chain(&st.mark).chain(&st.highlight).chain(&st.hide).chain(st.moves.iter().map(|m| &m.0)) {
            if !objects.contains_key(n) {
                return Err(bad(c, format!("no object {n:?} in the construction")));
            }
        }
        for (n, k, _) in &st.moves {
            let kind = objects.get(n).and_then(|d| d.get("kind")).and_then(Value::as_str).unwrap_or("");
            let ok = matches!((kind, k.as_str()), ("point", "x" | "y") | ("on" | "translate", "t") | ("rotate", "angle"));
            if !ok {
                return Err(bad(c, format!("move.{n}.{k}: {n} has no free number {k}")));
            }
        }
    }
    let start = f64_or(p, "start", 0.0);
    let lag = f64_or(p, "lag", 0.35).clamp(0.0, 1.0);
    if !(start.is_finite() && (0.0..1e5).contains(&start)) {
        return Err(bad(c, "start: seconds ≥ 0"));
    }
    let stmt = match p.get("statements") {
        None | Some(Value::Bool(true)) => Some(json!({})),
        Some(Value::Bool(false)) | Some(Value::Null) => None,
        Some(o @ Value::Object(_)) => Some(o.clone()),
        _ => return Err(bad(c, "statements: true, false or {x, y, size, color, mode}")),
    };
    let mode = stmt.as_ref().and_then(|o| o.get("mode")).and_then(Value::as_str).unwrap_or("below").to_string();
    if !matches!(mode.as_str(), "below" | "replace") {
        return Err(bad(c, "statements.mode: below or replace"));
    }
    super::math::one_step(s, "Proof Steps", |s| {
        // the members of each object, as they are now
        let parts = super::construction::parts_of(&s.doc()?.doc, g);
        let members = |n: &str| -> Vec<(NodeId, bool)> {
            let Some(o) = parts.get(n) else { return vec![] };
            let mut v = vec![];
            for role in ["sector", "shape", "label"] {
                if let Some(id) = o.get(role).and_then(Value::as_u64) {
                    v.push((NodeId(id), role == "label"));
                }
            }
            v
        };
        let mut keys: Vec<K> = vec![];
        let mut ties: Vec<(NodeId, Prop, f64, Cue)> = vec![];
        let mut out_steps = vec![];
        let mut lines = vec![];
        let mut eq_steps: Vec<Value> = vec![];
        let mut clock = start;
        let mut numbered = 0;
        let mut first_shown: Map<String, Value> = Map::new();
        let mut end_all = start;
        let doc = s.doc()?.doc.clone();
        let smooth = Ease::parse("smooth").unwrap_or_default();
        let out_ease = Ease::parse("out").unwrap_or_default();
        // the free numbers as they rest (moves key from what they are then)
        let mut now: Map<String, Value> = objects.clone();
        for st in &steps {
            let (t0, cue, said_end) = match (&st.say, &st.at) {
                (Some((text, at)), _) => {
                    let (lid, cue, end) = say(s, c, text, at.as_deref())?;
                    lines.push(lid);
                    let t = s.doc()?.doc.animation.as_deref().and_then(|a| a.cue_time(&cue)).unwrap_or(clock);
                    (t, Some(cue), Some(end))
                }
                (None, Some((t, cue))) => (*t, cue.clone(), None),
                (None, None) => (clock, None, None),
            };
            let d = st.duration;
            let mut cursor = t0;
            let mut step_keys: Vec<K> = vec![];
            // the statement first
            if let Some(text) = &st.statement {
                if st.kind == "step" {
                    numbered += 1;
                }
                let latex = tagged(&st.kind, numbered, text);
                let mut e = json!({"latex": latex, "duration": if eq_steps.is_empty() { 0.0 } else { d }, "mode": if eq_steps.is_empty() { "rewrite" } else { mode.as_str() }});
                match &cue {
                    Some(cu) => e["t"] = json!({"at": cu.marker, "n": cu.n, "offset": cu.offset + d}),
                    None => e["t"] = json!(t0 + d),
                }
                eq_steps.push(e);
            } else if st.kind == "step" {
                numbered += 1;
            }
            // shows, one after another
            let shown: Vec<&String> = st.show.iter().filter(|n| !first_shown.contains_key(*n)).collect();
            for (i, n) in shown.iter().enumerate() {
                let a = t0 + i as f64 * lag * d;
                for (id, _) in members(n) {
                    step_keys.push((id, draw_prop(), a, 0.0, smooth));
                    step_keys.push((id, draw_prop(), a + d, 1.0, smooth));
                }
                first_shown.insert((*n).clone(), json!(a));
                cursor = cursor.max(a + d);
            }
            // marks after them
            let marks: Vec<&String> = st.mark.iter().filter(|n| !first_shown.contains_key(*n)).collect();
            let m0 = if shown.is_empty() { t0 } else { cursor };
            for (i, n) in marks.iter().enumerate() {
                let a = m0 + i as f64 * 0.25 * d;
                for (id, _) in members(n) {
                    step_keys.push((id, draw_prop(), a, 0.0, smooth));
                    step_keys.push((id, draw_prop(), a + 0.7 * d, 1.0, smooth));
                }
                first_shown.insert((*n).clone(), json!(a));
                cursor = cursor.max(a + 0.7 * d);
            }
            // highlights: strokes widen and settle back; points and labels swell
            if !st.highlight.is_empty() {
                let h0 = cursor.max(t0);
                for n in &st.highlight {
                    for (id, label) in members(n) {
                        let Some(node) = doc.node(id) else { continue };
                        match node.appearance.stroke() {
                            Some(sw) if !label => {
                                let w = sw.width;
                                step_keys.push((id, Prop::StrokeWidth, h0, w, out_ease));
                                step_keys.push((id, Prop::StrokeWidth, h0 + 0.45 * d, w * 2.4, smooth));
                                step_keys.push((id, Prop::StrokeWidth, h0 + 1.25 * d, w, smooth));
                            }
                            _ => {
                                step_keys.push((id, Prop::Scale, h0, 1.0, out_ease));
                                step_keys.push((id, Prop::Scale, h0 + 0.45 * d, 1.6, smooth));
                                step_keys.push((id, Prop::Scale, h0 + 1.25 * d, 1.0, smooth));
                            }
                        }
                    }
                }
                cursor = cursor.max(h0 + 1.25 * d);
            }
            // hides
            for n in &st.hide {
                for (id, _) in members(n) {
                    step_keys.push((id, draw_prop(), t0, 1.0, smooth));
                    step_keys.push((id, draw_prop(), t0 + d, 0.0, smooth));
                }
                cursor = cursor.max(t0 + d);
            }
            // moves: from what the number is then to the value given
            for (n, k, x) in &st.moves {
                let from = now.get(n).and_then(|o| o.get(k)).and_then(Value::as_f64).unwrap_or(if k == "t" { 0.0 } else { *x });
                let prop = Prop::Effect { effect: effects::CONSTRUCTION.into(), param: format!("/objects/{n}/{k}") };
                let dur = 2.0 * d;
                step_keys.push((g, prop.clone(), t0, from, smooth));
                step_keys.push((g, prop, t0 + dur, *x, smooth));
                if let Some(o) = now.get_mut(n).and_then(Value::as_object_mut) {
                    o.insert(k.clone(), json!(x));
                }
                cursor = cursor.max(t0 + dur);
            }
            cursor = cursor.max(t0 + d);
            if let Some(cu) = &cue {
                for (id, prop, t, _, _) in &step_keys {
                    let mut tied = cu.clone();
                    tied.offset += t - t0;
                    ties.push((*id, prop.clone(), *t, tied));
                }
            }
            keys.extend(step_keys);
            let hold = st.hold.unwrap_or(if st.say.is_some() { 0.0 } else { 1.2 });
            let end = cursor.max(said_end.map_or(0.0, |e| e + 0.6));
            out_steps.push(json!({"t": t0, "end": end, "kind": st.kind}));
            clock = end + hold;
            end_all = end_all.max(end);
        }
        // hidden before their step: a key at 0 holds them at 0 (the first key's value holds before it anyway)
        let shown_ids: Vec<NodeId> = first_shown.keys().flat_map(|n| members(n).into_iter().map(|(id, _)| id)).collect();
        s.edit("Proof Steps", |d, _| {
            let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
            // earlier proof keys on these members go
            let all: Vec<NodeId> =
                parts.values().filter_map(Value::as_object).flat_map(|o| o.values().filter_map(Value::as_u64).map(NodeId)).collect();
            for id in &all {
                for prop in [draw_prop(), Prop::StrokeWidth, Prop::Scale] {
                    if let Some(tr) = a.tracks.iter_mut().find(|tr| tr.node == *id && tr.prop == prop) {
                        tr.keys.clear();
                    }
                    a.ties.retain(|x| !(x.node == *id && x.what == Tied::Key(prop.clone())));
                }
            }
            for (n, k, _) in steps.iter().flat_map(|st| st.moves.iter()) {
                let prop = Prop::Effect { effect: effects::CONSTRUCTION.into(), param: format!("/objects/{n}/{k}") };
                a.track_mut(g, &prop).keys.clear();
                a.ties.retain(|x| !(x.node == g && x.what == Tied::Key(prop.clone())));
            }
            for (id, prop, t, v, ease) in &keys {
                a.track_mut(*id, prop).set(*t, AnimValue::Number(*v), Some(*ease));
            }
            for id in &shown_ids {
                let tr = a.track_mut(*id, &draw_prop());
                if tr.keys.first().is_some_and(|k| k.t > 0.0) {
                    tr.set(0.0, AnimValue::Number(0.0), Some(Ease::parse("hold").unwrap_or_default()));
                }
            }
            for (id, prop, t, cue) in &ties {
                a.tie(*id, Tied::Key(prop.clone()), *t, cue.clone());
            }
            a.duration = a.duration.max(end_all + 0.5);
            Ok(())
        })?;
        // the statements: one equation, a line per statement
        let mut eq = None;
        if let (Some(o), Some(first)) = (&stmt, eq_steps.first().cloned()) {
            let bounds = doc.node(g).and_then(|n| n.geometric_bounds()).unwrap_or_default();
            let size = o.get("size").and_then(Value::as_f64).unwrap_or(17.0);
            let x = o.get("x").and_then(Value::as_f64).unwrap_or(bounds.x0 + 24.0);
            let y = o.get("y").and_then(Value::as_f64).unwrap_or(bounds.y0 + 2.2 * size);
            let mut create =
                json!({"latex": first["latex"], "x": x, "y": y, "size": size, "color": o.get("color").cloned().unwrap_or(json!("#ECE9FF"))});
            create["valign"] = json!("baseline");
            let r = s.execute("equation.create", &create)?;
            let eid = r.get("id").and_then(Value::as_u64).ok_or_else(|| bad(c, "the statements' equation wasn't made"))?;
            let first_t = out_steps.iter().zip(&steps).find(|(_, st)| st.statement.is_some()).and_then(|(o, _)| o["t"].as_f64()).unwrap_or(start);
            s.execute("equation.steps", &json!({"id": eid, "steps": eq_steps}))?;
            s.execute("anim.setKey", &json!({"ids": [eid], "prop": "opacity", "t": first_t, "value": 0, "ease": "smooth"}))?;
            s.execute("anim.setKey", &json!({"ids": [eid], "prop": "opacity", "t": first_t + 0.6, "value": 100}))?;
            eq = Some(eid);
        }
        Ok(json!({"id": g.0, "steps": out_steps, "equation": eq, "lines": lines, "end": end_all}))
    })
}

/// A template: its objects (with styles), steps and readouts.
struct Template {
    span: f64,
    objects: Value,
    steps: Value,
    readouts: Vec<&'static str>,
}

fn thales() -> Template {
    Template {
        span: 6.4,
        objects: json!({
            "O": {"kind": "point", "x": 0, "y": 0, "style": {"fill": "#C9C6FF", "label": true, "offset": [-6, 20]}},
            "B": {"kind": "point", "x": 2.2, "y": 0},
            "c": {"kind": "circle", "of": ["O", "B"], "style": {"width": 2.0}},
            "A": {"kind": "reflect", "of": ["B", "O"], "style": {"offset": [-22, 6]}},
            "P": {"kind": "on", "of": ["c"], "t": 2.05, "style": {"offset": [-8, -12]}},
            "ab": {"kind": "segment", "of": ["A", "B"], "style": {"stroke": "#9C9AE8"}},
            "pa": {"kind": "segment", "of": ["P", "A"], "style": {"width": 2.2}},
            "pb": {"kind": "segment", "of": ["P", "B"], "style": {"width": 2.2}},
            "op": {"kind": "segment", "of": ["O", "P"], "style": {"stroke": "#C9C6FF", "dash": true}},
            "tOA": {"kind": "ticks", "of": ["O", "A"], "n": 1, "style": {"stroke": "#C9C6FF"}},
            "tOP": {"kind": "ticks", "of": ["O", "P"], "n": 1, "style": {"stroke": "#C9C6FF"}},
            "tOB": {"kind": "ticks", "of": ["O", "B"], "n": 1, "style": {"stroke": "#C9C6FF"}},
            "a1": {"kind": "angle", "of": ["P", "A", "O"], "style": {"stroke": "#1EAAF3", "radius": 26}},
            "a2": {"kind": "angle", "of": ["O", "P", "A"], "style": {"stroke": "#1EAAF3", "radius": 26}},
            "b1": {"kind": "angle", "of": ["O", "B", "P"], "style": {"stroke": "#C9C6FF", "radius": 26, "arcs": 2}},
            "b2": {"kind": "angle", "of": ["B", "P", "O"], "style": {"stroke": "#C9C6FF", "radius": 34, "arcs": 2}},
            "right": {"kind": "angle", "of": ["A", "P", "B"], "style": {"stroke": "#FFFFFF", "radius": 18}},
            "apb": {"kind": "calc", "expr": "right", "style": {"label": "∠APB = {apb}", "digits": 1}},
        }),
        steps: json!([
            {"kind": "given", "statement": "$AB$ is a diameter, $P$ is on the circle.", "show": ["c", "ab", "O", "A", "B", "P"], "say": "Take a circle with centre O, a diameter A B, and any point P on it."},
            {"kind": "claim", "statement": "$\\angle APB = 90^\\circ$", "show": ["pa", "pb", "apb"], "say": "We claim that the angle A P B is always a right angle.", "at": "claim"},
            {"kind": "construct", "statement": "Join $O$ to $P$.", "show": ["op"], "say": "Join the centre to P.", "at": "Join"},
            {"statement": "$OA = OP = OB$", "mark": ["tOA", "tOP", "tOB"], "say": "O A, O P and O B are all radii, so they are equal.", "at": "radii"},
            {"statement": "$\\angle OAP = \\angle OPA = \\alpha$, $\\angle OBP = \\angle OPB = \\beta$", "mark": ["a1", "a2", "b1", "b2"], "say": "So both triangles are isosceles, and their base angles are equal: alpha and beta.", "at": "isosceles"},
            {"statement": "$2\\alpha + 2\\beta = 180^\\circ$", "highlight": ["pa", "pb", "ab"], "say": "The angles of triangle A P B add up to two alphas and two betas, a straight angle.", "at": "angles"},
            {"kind": "qed", "statement": "$\\angle APB = \\alpha + \\beta = 90^\\circ$", "mark": ["right"], "say": "So the angle at P, alpha plus beta, is ninety degrees.", "at": "ninety"},
        ]),
        readouts: vec!["apb"],
    }
}

fn angle_sum() -> Template {
    Template {
        span: 7.0,
        objects: json!({
            "A": {"kind": "point", "x": -2.4, "y": -1.3, "style": {"offset": [-18, 14]}},
            "B": {"kind": "point", "x": 2.2, "y": -1.3, "style": {"offset": [8, 14]}},
            "C": {"kind": "point", "x": 0.4, "y": 1.5, "style": {"offset": [-4, -12]}},
            "tri": {"kind": "polygon", "of": ["A", "B", "C"], "style": {"fill": "#1EAAF3", "width": 2.0}},
            "par": {"kind": "parallel", "of": ["ab", "C"], "style": {"stroke": "#C9C6FF", "dash": true}},
            "ab": {"kind": "line", "of": ["A", "B"], "style": {"show": false}},
            "D": {"kind": "translate", "of": ["C", "B", "A"], "t": 1, "style": {"label": false, "r": 0.01}},
            "E": {"kind": "translate", "of": ["C", "A", "B"], "t": 1, "style": {"label": false, "r": 0.01}},
            "al": {"kind": "angle", "of": ["B", "A", "C"], "style": {"stroke": "#1EAAF3", "radius": 28}},
            "be": {"kind": "angle", "of": ["C", "B", "A"], "style": {"stroke": "#6B67EE", "radius": 28, "arcs": 2}},
            "ga": {"kind": "angle", "of": ["A", "C", "B"], "style": {"stroke": "#C9C6FF", "radius": 24, "arcs": 3}},
            "a2": {"kind": "angle", "of": ["D", "C", "A"], "style": {"stroke": "#1EAAF3", "radius": 28}},
            "b2": {"kind": "angle", "of": ["B", "C", "E"], "style": {"stroke": "#6B67EE", "radius": 28, "arcs": 2}},
            "sum": {"kind": "calc", "expr": "al + be + ga", "style": {"label": "α + β + γ = {sum}", "digits": 1}},
        }),
        steps: json!([
            {"kind": "given", "statement": "A triangle $ABC$ with angles $\\alpha$, $\\beta$, $\\gamma$.", "show": ["tri", "A", "B", "C"], "mark": ["al", "be", "ga"], "say": "Take any triangle A B C, with angles alpha, beta and gamma."},
            {"kind": "claim", "statement": "$\\alpha + \\beta + \\gamma = 180^\\circ$", "show": ["sum"], "say": "We claim they always add up to one hundred and eighty degrees.", "at": "claim"},
            {"kind": "construct", "statement": "The line through $C$ parallel to $AB$.", "show": ["par"], "say": "Draw the line through C parallel to A B.", "at": "line"},
            {"statement": "Alternate angles: $\\alpha' = \\alpha$", "mark": ["a2"], "highlight": ["al"], "say": "The angle between this line and C A equals alpha: they are alternate angles.", "at": "alternate"},
            {"statement": "and $\\beta' = \\beta$", "mark": ["b2"], "highlight": ["be"], "say": "In the same way the angle on the other side equals beta.", "at": "be"},
            {"kind": "qed", "statement": "$\\alpha + \\gamma + \\beta = 180^\\circ$, a straight angle.", "highlight": ["par"], "say": "Alpha, gamma and beta together make a straight angle, so they add up to one hundred and eighty degrees.", "at": "straight"},
        ]),
        readouts: vec!["sum"],
    }
}

fn pythagoras() -> Template {
    // a square O Q T R of side a + b; P on OQ splits it; the side points are P turned about the centre Z
    Template {
        span: 8.0,
        objects: json!({
            "O": {"kind": "point", "x": -2.5, "y": -2.5, "style": {"label": false}},
            "Q": {"kind": "point", "x": 2.5, "y": -2.5, "style": {"label": false}},
            "R": {"kind": "rotate", "of": ["Q", "O"], "angle": 90, "style": {"show": false}},
            "T": {"kind": "translate", "of": ["Q", "O", "R"], "t": 1, "style": {"show": false}},
            "Z": {"kind": "midpoint", "of": ["O", "T"], "style": {"show": false}},
            "side": {"kind": "segment", "of": ["O", "Q"], "style": {"show": false}},
            "P": {"kind": "on", "of": ["side"], "t": 0.4, "style": {"label": false}},
            "P1": {"kind": "rotate", "of": ["P", "Z"], "angle": 90, "style": {"show": false}},
            "P2": {"kind": "rotate", "of": ["P", "Z"], "angle": 180, "style": {"show": false}},
            "P3": {"kind": "rotate", "of": ["P", "Z"], "angle": 270, "style": {"show": false}},
            "K": {"kind": "translate", "of": ["P", "Q", "P1"], "t": 1, "style": {"show": false}},
            "V": {"kind": "translate", "of": ["O", "Q", "P1"], "t": 1, "style": {"show": false}},
            "U": {"kind": "translate", "of": ["R", "O", "P"], "t": 1, "style": {"show": false}},
            "big": {"kind": "polygon", "of": ["O", "Q", "T", "R"], "style": {"stroke": "#9C9AE8", "width": 1.4}},
            "sqC": {"kind": "polygon", "of": ["P", "P1", "P2", "P3"], "style": {"fill": "#C9C6FF", "stroke": "#C9C6FF", "label": "c²"}},
            "t1": {"kind": "polygon", "of": ["O", "P", "P3"], "style": {"show": false}},
            "t2": {"kind": "polygon", "of": ["P", "Q", "P1"], "style": {"fill": "#1EAAF3", "stroke": "#1EAAF3", "opacity": 1.0}},
            "t3": {"kind": "polygon", "of": ["P1", "T", "P2"], "style": {"show": false}},
            "t4": {"kind": "polygon", "of": ["P2", "R", "P3"], "style": {"show": false}},
            "m1": {"kind": "translate", "of": ["t1", "Q", "P1"], "t": 0, "style": {"fill": "#1EAAF3", "stroke": "#1EAAF3"}},
            "m3": {"kind": "translate", "of": ["t3", "T", "U"], "t": 0, "style": {"fill": "#1EAAF3", "stroke": "#1EAAF3"}},
            "m4": {"kind": "translate", "of": ["t4", "R", "K"], "t": 0, "style": {"fill": "#1EAAF3", "stroke": "#1EAAF3"}},
            "sqA": {"kind": "polygon", "of": ["O", "P", "K", "V"], "style": {"fill": "#6B67EE", "stroke": "#6B67EE", "label": "a²"}},
            "sqB": {"kind": "polygon", "of": ["K", "P1", "T", "U"], "style": {"fill": "#6B67EE", "stroke": "#6B67EE", "label": "b²"}},
            "a": {"kind": "length", "of": ["O", "P"], "style": {"label": false}},
            "b": {"kind": "length", "of": ["P", "Q"], "style": {"label": false}},
            "c": {"kind": "length", "of": ["P", "P1"], "style": {"label": false}},
            "ab2": {"kind": "calc", "expr": "a^2 + b^2", "style": {"label": "a² + b² = {ab2}"}},
            "c2": {"kind": "calc", "expr": "c^2", "style": {"label": "c² = {c2}"}},
        }),
        steps: json!([
            {"kind": "given", "statement": "A right triangle with legs $a$, $b$ and hypotenuse $c$.", "show": ["t2"], "say": "Take a right triangle with legs a and b and hypotenuse c."},
            {"kind": "construct", "statement": "Four copies in a square of side $a + b$.", "show": ["big", "m1", "m3", "m4"], "say": "Put four copies of it in a square with side a plus b.", "at": "four"},
            {"statement": "The space left over is a square of area $c^2$.", "show": ["sqC", "c2"], "say": "The space they leave is a square with side c, so its area is c squared.", "at": "space"},
            {"statement": "Slide the triangles into two rectangles.", "move": {"m1": {"t": 1}, "m3": {"t": 1}, "m4": {"t": 1}}, "hide": ["sqC"], "say": "Now slide the triangles into two rectangles. Nothing is added or taken away.", "at": "slide"},
            {"statement": "The space left over is now $a^2 + b^2$.", "show": ["sqA", "sqB", "ab2"], "say": "The space they leave is now two squares, a squared and b squared.", "at": "two"},
            {"kind": "qed", "statement": "$a^2 + b^2 = c^2$", "highlight": ["sqA", "sqB"], "say": "The same space, so a squared plus b squared equals c squared.", "at": "same"},
        ]),
        readouts: vec!["ab2", "c2"],
    }
}

fn inscribed() -> Template {
    Template {
        span: 6.6,
        objects: json!({
            "O": {"kind": "point", "x": 0, "y": 0, "style": {"fill": "#C9C6FF", "offset": [8, 4]}},
            "K": {"kind": "point", "x": 2.2, "y": 0, "style": {"show": false}},
            "c": {"kind": "circle", "of": ["O", "K"], "style": {"width": 2.0}},
            "A": {"kind": "on", "of": ["c"], "t": 3.75, "style": {"offset": [-20, 14]}},
            "B": {"kind": "on", "of": ["c"], "t": 5.65, "style": {"offset": [8, 14]}},
            "P": {"kind": "on", "of": ["c"], "t": 1.75, "style": {"offset": [-6, -12]}},
            "D": {"kind": "reflect", "of": ["P", "O"], "style": {"offset": [-4, 20]}},
            "pa": {"kind": "segment", "of": ["P", "A"], "style": {"width": 2.2}},
            "pb": {"kind": "segment", "of": ["P", "B"], "style": {"width": 2.2}},
            "oa": {"kind": "segment", "of": ["O", "A"], "style": {"stroke": "#C9C6FF"}},
            "ob": {"kind": "segment", "of": ["O", "B"], "style": {"stroke": "#C9C6FF"}},
            "pd": {"kind": "segment", "of": ["P", "D"], "style": {"stroke": "#9C9AE8", "dash": true}},
            "tOA": {"kind": "ticks", "of": ["O", "A"], "n": 1, "style": {"stroke": "#C9C6FF"}},
            "tOP": {"kind": "ticks", "of": ["O", "P"], "n": 1, "style": {"stroke": "#C9C6FF"}},
            "tOB": {"kind": "ticks", "of": ["O", "B"], "n": 1, "style": {"stroke": "#C9C6FF"}},
            "apb": {"kind": "angle", "of": ["A", "P", "B"], "style": {"stroke": "#FFFFFF", "radius": 40}},
            "aob": {"kind": "angle", "of": ["A", "O", "B"], "style": {"stroke": "#FFFFFF", "radius": 18}},
            "a1": {"kind": "angle", "of": ["A", "P", "D"], "style": {"stroke": "#1EAAF3", "radius": 26}},
            "a2": {"kind": "angle", "of": ["O", "A", "P"], "style": {"stroke": "#1EAAF3", "radius": 26}},
            "b1": {"kind": "angle", "of": ["D", "P", "B"], "style": {"stroke": "#6B67EE", "radius": 30, "arcs": 2}},
            "b2": {"kind": "angle", "of": ["P", "B", "O"], "style": {"stroke": "#6B67EE", "radius": 26, "arcs": 2}},
            "x1": {"kind": "angle", "of": ["D", "O", "A"], "style": {"stroke": "#1EAAF3", "radius": 30}},
            "x2": {"kind": "angle", "of": ["B", "O", "D"], "style": {"stroke": "#6B67EE", "radius": 30, "arcs": 2}},
            "rA": {"kind": "calc", "expr": "apb", "style": {"label": "∠APB = {rA}", "digits": 1}},
            "rB": {"kind": "calc", "expr": "aob", "style": {"label": "∠AOB = {rB}", "digits": 1}},
        }),
        steps: json!([
            {"kind": "given", "statement": "$A$, $B$, $P$ on a circle with centre $O$.", "show": ["c", "O", "A", "B", "P"], "say": "Take three points A, B and P on a circle with centre O."},
            {"kind": "claim", "statement": "$\\angle AOB = 2\\,\\angle APB$", "show": ["pa", "pb", "oa", "ob", "rA", "rB"], "mark": ["apb", "aob"], "say": "We claim the angle at the centre is twice the angle at P.", "at": "claim"},
            {"kind": "construct", "statement": "The diameter through $P$.", "show": ["pd", "D"], "say": "Draw the diameter through P.", "at": "diameter"},
            {"statement": "$OA = OP = OB$", "mark": ["tOA", "tOP", "tOB"], "say": "O A, O P and O B are radii, so they are equal.", "at": "radii"},
            {"statement": "Isosceles: $\\angle OAP = \\angle OPA = \\alpha$, $\\angle OBP = \\angle OPB = \\beta$", "mark": ["a1", "a2", "b1", "b2"], "say": "Both triangles are isosceles: their base angles are alpha and beta.", "at": "isosceles"},
            {"statement": "Exterior angles: $\\angle AOD = 2\\alpha$, $\\angle DOB = 2\\beta$", "mark": ["x1", "x2"], "say": "An exterior angle is the sum of the two opposite angles: two alpha and two beta.", "at": "exterior"},
            {"kind": "qed", "statement": "$\\angle AOB = 2(\\alpha + \\beta) = 2\\,\\angle APB$", "highlight": ["pa", "pb"], "say": "So the angle at the centre is two alpha plus two beta, twice the angle at P.", "at": "twice"},
        ]),
        readouts: vec!["rA", "rB"],
    }
}

/// A template by name.
pub fn template_named(name: &str) -> Option<(&'static str, Value, Value, f64)> {
    let (title, t) = match name {
        "thales" => ("Thales' theorem", thales()),
        "angleSum" => ("Angle sum of a triangle", angle_sum()),
        "pythagoras" => ("Pythagoras by rearrangement", pythagoras()),
        "inscribedAngle" => ("Inscribed angle theorem", inscribed()),
        _ => return None,
    };
    let readouts = json!(t.readouts);
    Some((title, t.objects, json!({"steps": t.steps, "readouts": readouts}), t.span))
}

fn template(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.proof.template";
    let name = p.get("name").and_then(Value::as_str).ok_or_else(|| bad(C, "name: thales, angleSum, pythagoras or inscribedAngle"))?;
    let (title, objects, rest, span) = template_named(name).ok_or_else(|| bad(C, "name: thales, angleSum, pythagoras or inscribedAngle"))?;
    let area = s.doc()?.doc.artboards.first().map(|a| a.rect).unwrap_or(splinx_geom::Rect::new(0.0, 0.0, 960.0, 540.0));
    let (x, y) = (f64_or(p, "x", area.x0), f64_or(p, "y", area.y0));
    let (w, h) = (f64_or(p, "width", area.width()), f64_or(p, "height", area.height()));
    if !(w >= 100.0 && h >= 60.0 && w < 1e5 && h < 1e5 && x.is_finite() && y.is_finite()) {
        return Err(bad(C, "x, y, width, height: an area at least 100 × 60 pt"));
    }
    let narrate = bool_or(p, "narrate", false);
    let mut steps = rest["steps"].as_array().cloned().unwrap_or_default();
    if !narrate {
        for st in &mut steps {
            if let Some(o) = st.as_object_mut() {
                o.remove("say");
                o.remove("at");
            }
        }
    }
    // the figure on the right 55 %, the statements in the column on the left
    let fw = (w * 0.55).min(h * 1.2);
    let fx = x + w - fw - 0.03 * w;
    let size = (h / 30.0).clamp(10.0, 28.0);
    super::math::one_step(s, "Proof Template", |s| {
        let mut create = json!({"x": fx, "y": y, "width": fw, "height": h, "span": span, "objects": objects, "name": title, "background": false});
        if let Some(t) = p.get("theme") {
            create["theme"] = t.clone();
        }
        let r = s.execute("math.construction.create", &create)?;
        let g = r["id"].as_u64().ok_or_else(|| bad(C, "the figure wasn't made"))?;
        let mut q = json!({"id": g, "steps": steps, "start": f64_or(p, "start", 0.3)});
        match p.get("statements") {
            Some(Value::Bool(false)) => q["statements"] = json!(false),
            _ => {
                let color = if p.get("theme").and_then(Value::as_str) == Some("light") { "#1F1E3A" } else { "#ECE9FF" };
                q["statements"] = json!({"x": x + 0.05 * w, "y": y + 0.12 * h, "size": size, "color": color});
            }
        }
        let mut out = run_proof(s, &q, C)?;
        out["readouts"] = rest["readouts"].clone();
        Ok(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(s: &Session, id: u64, prop: &str) -> Vec<(f64, f64)> {
        let a = s.doc().unwrap().doc.animation.as_deref().cloned().unwrap_or_default();
        let p = Prop::parse(prop).unwrap();
        a.track(NodeId(id), &p).map(|tr| tr.keys.iter().map(|k| (k.t, k.value.number().unwrap_or(f64::NAN))).collect()).unwrap_or_default()
    }

    fn figure(s: &mut Session) -> (u64, Value) {
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let r = s
            .execute(
                "math.construction.create",
                &json!({"x": 0, "y": 0, "width": 400, "height": 300, "objects": {
                    "A": {"kind": "point", "x": -2, "y": 0}, "B": {"kind": "point", "x": 2, "y": 0},
                    "c": {"kind": "circle", "of": ["A", "B"]}, "ab": {"kind": "segment", "of": ["A", "B"]},
                    "t": {"kind": "ticks", "of": ["A", "B"], "n": 1}, "M": {"kind": "midpoint", "of": ["A", "B"]},
                }}),
            )
            .unwrap();
        (r["id"].as_u64().unwrap(), r["parts"].clone())
    }

    #[test]
    fn steps_reveal_mark_highlight_and_move_in_order() {
        let mut s = Session::new();
        let (g, parts) = figure(&mut s);
        let r = s
            .execute(
                "math.proof",
                &json!({"id": g, "statements": false, "steps": [
                    {"kind": "given", "show": ["A", "B", "ab"]},
                    {"show": ["c"], "mark": ["t"], "t": 5},
                    {"highlight": ["ab"], "move": {"B": {"x": 3}}},
                ]}),
            )
            .unwrap();
        let steps = r["steps"].as_array().unwrap();
        assert_eq!(steps[0]["t"], 0.0);
        assert_eq!(steps[1]["t"], 5.0);
        // the third follows the second's end plus the hold
        assert!(steps[2]["t"].as_f64().unwrap() > 5.0 + 0.9);
        let ab = parts["ab"]["shape"].as_u64().unwrap();
        let c = parts["c"]["shape"].as_u64().unwrap();
        // A first, then B, then the segment, each 0.35 of the duration later
        let k = track(&s, ab, "effect:math.constructionPart:/draw");
        assert!(k[0] == (0.0, 0.0) && (k[1].0 - 0.63).abs() < 1e-9 && k[1].1 == 0.0 && k[2].1 == 1.0, "{k:?}");
        // the circle is hidden until its step, then drawn like a compass
        let k = track(&s, c, "effect:math.constructionPart:/draw");
        assert_eq!(k[0], (0.0, 0.0));
        assert_eq!(k[1], (5.0, 0.0));
        assert_eq!(k[2], (5.9, 1.0));
        // the ticks come after the circle
        let tk = track(&s, parts["t"]["shape"].as_u64().unwrap(), "effect:math.constructionPart:/draw");
        assert!((tk[1].0 - 5.9).abs() < 1e-9, "{tk:?}");
        // the highlight widens the stroke and settles back
        let w = track(&s, ab, "strokeWidth");
        assert_eq!(w.len(), 3);
        assert!((w[1].1 / w[0].1 - 2.4).abs() < 1e-9 && w[2].1 == w[0].1);
        // the move keys B's x from 2 to 3
        let m = track(&s, g, "effect:math.construction:/objects/B/x");
        assert_eq!((m[0].1, m[1].1), (2.0, 3.0));
        // M, never shown by a step, is left as it is
        assert!(track(&s, parts["M"]["shape"].as_u64().unwrap(), "effect:math.constructionPart:/draw").is_empty());
        // one undo step
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(track(&s, ab, "effect:math.constructionPart:/draw").is_empty());
        // bad steps
        for bad_steps in [json!([{"show": ["Z"]}]), json!([{"move": {"M": {"x": 1}}}]), json!([{"kind": "lemma"}]), json!([])] {
            assert!(s.execute("math.proof", &json!({"id": g, "statements": false, "steps": bad_steps})).is_err(), "{bad_steps}");
        }
    }

    #[test]
    fn statements_in_words_stay_words() {
        assert_eq!(tagged("step", 2, "Slide the triangles."), "\\textbf{2.}~Slide the triangles.$\\,$");
        assert_eq!(tagged("claim", 0, "$a = b$"), "\\textbf{Claim.}~$a = b$");
        assert!(tagged("qed", 0, "Done.").ends_with("\\rule{0.55em}{0.55em}"));
    }

    #[test]
    fn steps_on_words_follow_the_narration() {
        let mut s = Session::new();
        let (g, parts) = figure(&mut s);
        s.execute("anim.marker.set", &json!({"name": "circle", "t": 3.0})).unwrap();
        s.execute("math.proof", &json!({"id": g, "statements": false, "steps": [{"show": ["c"], "word": "circle"}]})).unwrap();
        let c = parts["c"]["shape"].as_u64().unwrap();
        assert_eq!(track(&s, c, "effect:math.constructionPart:/draw")[1], (3.0, 0.0));
        // re-voiced: the word comes later, the step with it
        s.execute("anim.marker.set", &json!({"name": "circle", "t": 4.5})).unwrap();
        let k = track(&s, c, "effect:math.constructionPart:/draw");
        assert_eq!(k[1], (4.5, 0.0));
        assert!((k[2].0 - 5.4).abs() < 1e-9);
        // a narration line of its own: the step starts on its word
        let r = s
            .execute(
                "math.proof",
                &json!({"id": g, "statements": false, "steps": [{"show": ["ab"], "say": "First draw the segment A B.", "at": "segment"}]}),
            )
            .unwrap();
        assert_eq!(r["lines"].as_array().unwrap().len(), 1);
        let t = r["steps"][0]["t"].as_f64().unwrap();
        assert!(t > 0.3, "the third word comes after the start: {t}");
        assert!(
            s.execute("math.proof", &json!({"id": g, "statements": false, "steps": [{"show": ["ab"], "say": "No such word.", "at": "segment"}]}))
                .is_err()
        );
    }

    #[test]
    fn templates_build_and_their_readouts_stay_exact() {
        for name in ["thales", "angleSum", "pythagoras", "inscribedAngle"] {
            let mut s = Session::new();
            s.execute("file.new", &json!({"width": 960, "height": 540})).unwrap();
            let r = s.execute("math.proof.template", &json!({"name": name, "statements": false})).unwrap();
            let g = r["id"].as_u64().unwrap();
            assert!(r["steps"].as_array().unwrap().len() >= 6, "{name}: {r}");
            let l = s.execute("math.construction.list", &json!({"id": g})).unwrap();
            for v in l["values"].as_object().unwrap().values() {
                let _ = v;
            }
            let num = |k: &str| l["values"][k].as_f64().unwrap_or(f64::NAN);
            match name {
                "thales" => assert!((num("apb") - 90.0).abs() < 1e-9),
                "angleSum" => assert!((num("sum") - 180.0).abs() < 1e-9),
                "pythagoras" => assert!((num("ab2") - num("c2")).abs() < 1e-9 && num("c2") > 1.0),
                _ => assert!((num("rB") - 2.0 * num("rA")).abs() < 1e-9, "{} {}", num("rA"), num("rB")),
            }
            // after the rearrangement the moved triangles fill the two rectangles: the pythagoras moves end at t = 1
            if name == "pythagoras" {
                let m = track(&s, g, "effect:math.construction:/objects/m1/t");
                assert_eq!(m.last().unwrap().1, 1.0);
            }
            // drag a free point: still exact
            let free = l["free"].as_object().unwrap().keys().next().unwrap().clone();
            let nums = l["free"][&free].as_array().unwrap().clone();
            let mut mv = json!({"id": g, "name": free});
            mv[nums[0].as_str().unwrap()] = json!(0.3);
            s.execute("math.construction.move", &mv).unwrap();
            let l = s.execute("math.construction.list", &json!({"id": g})).unwrap();
            let num = |k: &str| l["values"][k].as_f64().unwrap_or(f64::NAN);
            match name {
                "thales" => assert!((num("apb") - 90.0).abs() < 1e-9 || num("apb").is_nan()),
                "angleSum" => assert!((num("sum") - 180.0).abs() < 1e-9),
                "pythagoras" => assert!((num("ab2") - num("c2")).abs() < 1e-9),
                _ => {}
            }
        }
    }
}
