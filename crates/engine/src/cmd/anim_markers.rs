//! Timeline markers (`anim.marker.*`): named moments of a document's animation, set by hand or made from the words of
//! its narration. Expressions read them with `marker("name")` and `since("name")`, so a motion keyed to a marker
//! follows it when the marker moves, and one keyed to a spoken word follows the narration when it is re-voiced.

use serde_json::{Value, json};
use splinx_doc::animation::{Animation, Marker};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.marker.set",
            "Set Marker",
            [],
            None,
            "{name, t: s, duration?: s (0)} add a named marker at t, or move the one of that name there (one undo step); expressions read it with marker(\"name\") and since(\"name\") → {markers}",
            has_doc,
            set
        ),
        cmd!(
            "anim.marker.remove",
            "Remove Marker",
            [],
            None,
            "{name?: a marker's name, words?: true (every marker made from the narration)} remove markers (one undo step) → {removed}",
            has_doc,
            remove
        ),
        cmd!(
            "anim.marker.moveWord",
            "Move Word Marker",
            [],
            None,
            "{name: a spoken word, n?: which time it is said (1, counted in time order as since(\"word\", n) counts), t?: s (where it goes) | by?: s (how far, + later) | reset?: true (back where the narration places it), ripple?: false (the words after it in its line move as far; with reset, they go back too)} move one word marker made from the narration (anim.marker.fromNarration), say where the recording says the word: motion written since(\"word\", n) and sounds tied to the word follow it, and it keeps its offset when the words are made again after re-voicing (one undo step) → {t, shift, moved}",
            has_doc,
            move_word
        ),
        cmd!(
            query "anim.marker.list",
            "List Markers",
            [],
            None,
            "{words?: false (also the narration's word markers)} → {markers: [{t, name, duration?, word?, shift?: s (a word moved by hand: how far from where the narration places it)}]}",
            has_doc,
            list
        ),
        cmd!(
            "anim.marker.fromNarration",
            "Markers from Narration",
            [],
            None,
            "{lengths?: {line id: s} (the app fills in the measured ones)} a marker per spoken word of the narration, at the time it is said (each line's words timed by their share of its characters, as captions are), replacing the word markers there were (a word moved with anim.marker.moveWord keeps its offset); expressions then read marker(\"agent\") or since(\"agent\", 2) (the second time it is said), and follow the narration when it is re-voiced and this runs again (one undo step) → {words, lines}",
            has_doc,
            from_narration
        ),
    ]
}

/// What a time parameter written as a marker means: `{at: a marker's name or a narration word, n?: which one (1),
/// offset?: s after it (0)}`. In a command's params text: [`CUE_DOC`].
pub(super) const CUE_DOC: &str = "{at: a marker or narration word, n?: which one (1), offset?: s (0)}";

/// A time parameter `key`: seconds, or tied to a marker ([`CUE_DOC`]) where the marker is now. → (seconds, the cue)
pub(super) fn time_param(s: &Session, c: &str, key: &str, v: &Value) -> Result<(f64, Option<splinx_doc::mix::Cue>)> {
    if let Some(t) = v.as_f64() {
        return if t.is_finite() && t >= 0.0 { Ok((t, None)) } else { Err(bad(c, format!("{key}: a time in seconds (≥ 0)"))) };
    }
    let o = v.as_object().ok_or_else(|| bad(c, format!("{key}: seconds, or {CUE_DOC}")))?;
    if let Some(k) = o.keys().find(|k| !matches!(k.as_str(), "at" | "n" | "offset")) {
        return Err(bad(c, format!("{key}: unknown {k} (at, n, offset)")));
    }
    let marker =
        o.get("at").and_then(Value::as_str).map(str::trim).filter(|m| !m.is_empty()).ok_or_else(|| bad(c, format!("{key}.at: a marker's name")))?;
    let n = match o.get("n") {
        None => 1,
        Some(v) => v.as_u64().filter(|n| (1..=10_000).contains(n)).ok_or_else(|| bad(c, format!("{key}.n: which one, 1, 2, …")))? as u32,
    };
    let offset = match o.get("offset") {
        None => 0.0,
        Some(v) => v.as_f64().filter(|x| x.is_finite() && x.abs() <= 600.0).ok_or_else(|| bad(c, format!("{key}.offset: seconds")))?,
    };
    let cue = splinx_doc::mix::Cue { marker: marker.to_string(), n, offset };
    let a = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let t = a.cue_time(&cue).ok_or_else(|| {
        bad(
            c,
            format!(
                "{key}: no marker {marker:?} (#{n}): set it (anim.marker.set), or make the narration's words markers (anim.marker.fromNarration)"
            ),
        )
    })?;
    Ok((t, Some(cue)))
}

fn markers_json(a: &Animation, words: bool) -> Value {
    json!(
        a.markers
            .iter()
            .filter(|m| words || !m.word)
            .map(|m| {
                let mut v = json!({"t": m.t, "name": m.name});
                if m.duration > 0.0 {
                    v["duration"] = json!(m.duration);
                }
                if m.word {
                    v["word"] = json!(true);
                }
                if m.shift != 0.0 {
                    v["shift"] = json!(m.shift);
                }
                v
            })
            .collect::<Vec<_>>()
    )
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.marker.set";
    let name = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(C, "name is required"))?;
    if name.chars().count() > 80 {
        return Err(bad(C, "a marker's name is at most 80 characters"));
    }
    let t = p.get("t").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(C, "t must be a time in seconds (≥ 0)"))?;
    let duration = match p.get("duration") {
        None | Some(Value::Null) => 0.0,
        Some(v) => v.as_f64().filter(|d| d.is_finite() && *d >= 0.0).ok_or_else(|| bad(C, "duration must be seconds (≥ 0)"))?,
    };
    let m = Marker { t, name: name.to_string(), duration, ..Default::default() };
    let out = s.edit("Set Marker", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        a.set_marker(m);
        a.duration = a.duration.max(t);
        a.follow_markers();
        Ok(markers_json(a, false))
    })?;
    Ok(json!({"markers": out}))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.marker.remove";
    let name = p.get("name").and_then(Value::as_str);
    let words = p.get("words").and_then(Value::as_bool) == Some(true);
    if name.is_none() && !words {
        return Err(bad(C, "name a marker, or pass words: true"));
    }
    if s.doc()?.doc.animation.as_ref().is_none_or(|a| a.markers.is_empty()) {
        return Ok(json!({"removed": 0}));
    }
    let n = s.edit("Remove Marker", |d, _| {
        let Some(a) = d.animation.as_mut() else { return Ok(0) };
        let before = a.markers.len();
        a.markers.retain(|m| !((words && m.word) || name.is_some_and(|n| !m.word && m.name == n)));
        Ok(before - a.markers.len())
    })?;
    Ok(json!({"removed": n}))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let words = p.get("words").and_then(Value::as_bool) == Some(true);
    let st = s.doc()?;
    let a = st.doc.animation.as_deref().cloned().unwrap_or_default();
    Ok(json!({"markers": markers_json(&a, words)}))
}

/// A word as a marker's name: without the punctuation around it ("agent," → "agent"); none for a bare symbol.
fn word_name(w: &str) -> Option<String> {
    let t = w.trim_matches(|c: char| !c.is_alphanumeric());
    (!t.is_empty()).then(|| t.to_string())
}

/// The words of a line said from `start` to `end`, each at the start of its share of the characters (spaces
/// between words count, as in captions): (time, word).
pub fn word_times(text: &str, start: f64, end: f64) -> Vec<(f64, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let total: usize = words.iter().map(|w| w.chars().count()).sum::<usize>() + words.len().saturating_sub(1);
    if total == 0 {
        return vec![];
    }
    let mut at = 0usize;
    let mut out = vec![];
    for w in words {
        if let Some(name) = word_name(w) {
            out.push((start + (end - start) * at as f64 / total as f64, name));
        }
        at += w.chars().count() + 1;
    }
    out
}

fn from_narration(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.marker.fromNarration";
    let n = super::narration::narration_of(&s.doc()?.doc);
    if n.lines.is_empty() {
        return Err(bad(C, "the document has no narration (narration.add adds a line)"));
    }
    let (_, _, _, placed) = super::narration::placed(&n, p);
    // words moved by hand keep their offsets
    let shifts: std::collections::HashMap<[u64; 2], f64> = s
        .doc()?
        .doc
        .animation
        .as_deref()
        .map(|a| a.markers.iter().filter(|m| m.word && m.shift != 0.0).filter_map(|m| Some((m.of?, m.shift))).collect())
        .unwrap_or_default();
    let mut words: Vec<Marker> = vec![];
    for pl in &placed {
        let Some(line) = n.lines.iter().find(|l| l.id == pl.id) else { continue };
        for (k, (t, w)) in word_times(&line.text, pl.start, pl.end).into_iter().enumerate() {
            let of = [line.id, k as u64];
            let shift = shifts.get(&of).copied().unwrap_or(0.0);
            words.push(Marker { t: (t + shift).max(0.0), name: w, word: true, of: Some(of), shift, ..Default::default() });
        }
    }
    let (count, lines) = (words.len(), placed.len());
    let end = words.iter().map(|m| m.t).fold(0.0, f64::max);
    s.edit("Markers from Narration", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        a.markers.retain(|m| !m.word);
        a.markers.extend(words);
        a.markers.sort_by(|x, y| x.t.total_cmp(&y.t));
        a.duration = a.duration.max(end);
        a.follow_markers();
        Ok(())
    })?;
    Ok(json!({"words": count, "lines": lines}))
}

fn move_word(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.marker.moveWord";
    let name = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(C, "name: the word"))?;
    let n = match p.get("n") {
        None | Some(Value::Null) => 1,
        Some(v) => v.as_u64().filter(|n| *n >= 1).ok_or_else(|| bad(C, "n: which time the word is said (1, 2, …)"))? as usize,
    };
    let num = |k: &str| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => Ok(Some(v.as_f64().filter(|x| x.is_finite() && x.abs() <= 1e6).ok_or_else(|| bad(C, format!("{k} must be seconds")))?)),
        }
    };
    let (to, by) = (num("t")?, num("by")?);
    let reset = p.get("reset").and_then(Value::as_bool) == Some(true);
    let ripple = p.get("ripple").and_then(Value::as_bool) == Some(true);
    if usize::from(to.is_some()) + usize::from(by.is_some()) + usize::from(reset) != 1 {
        return Err(bad(C, "give one of t (where the word goes), by (how far) or reset: true"));
    }
    if to.is_some_and(|t| t < 0.0) {
        return Err(bad(C, "t must be a time in seconds (≥ 0)"));
    }
    let a = s.doc()?.doc.animation.as_deref().cloned().unwrap_or_default();
    let k = a
        .markers
        .iter()
        .enumerate()
        .filter(|(_, m)| m.word && splinx_doc::animation::same_word(&m.name, name))
        .map(|(i, _)| i)
        .nth(n - 1)
        .ok_or_else(|| bad(C, format!("no word {name:?} (#{n}) among the narration's word markers (anim.marker.fromNarration makes them)")))?;
    let word = a.markers[k].clone();
    // the markers that move: the word, and with ripple the words after it in its line
    let mut moving = vec![k];
    if ripple {
        let [line, index] =
            word.of.ok_or_else(|| bad(C, "this word marker doesn't know its line: make the word markers again (anim.marker.fromNarration)"))?;
        moving.extend(a.markers.iter().enumerate().filter(|(_, m)| m.word && m.of.is_some_and(|[l, i]| l == line && i > index)).map(|(i, _)| i));
    }
    let delta = by.or(to.map(|t| t - word.t)).unwrap_or(-word.shift);
    let moved = moving.len();
    let out = s.edit("Move Word Marker", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        let mut at = (0.0, 0.0);
        for i in &moving {
            let m = &mut a.markers[*i];
            let goes = if reset { -m.shift } else { delta };
            let t = (m.t + goes).max(0.0);
            m.shift += t - m.t;
            if m.shift.abs() < 1e-9 {
                m.shift = 0.0;
            }
            m.t = t;
            if *i == k {
                at = (m.t, m.shift);
            }
            a.duration = a.duration.max(t);
        }
        a.markers.sort_by(|x, y| x.t.total_cmp(&y.t));
        a.follow_markers();
        Ok(at)
    })?;
    Ok(json!({"t": out.0, "shift": out.1, "moved": moved}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn doc(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap()
    }

    #[test]
    fn markers_set_move_list_and_drive_expressions() {
        let mut s = Session::new();
        let id = doc(&mut s);
        let r = s.execute("anim.marker.set", &json!({"name": "drop", "t": 1})).unwrap();
        assert_eq!(r["markers"], json!([{"t": 1.0, "name": "drop"}]));
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "y", "expr": "linear(since('drop'), 0, 1, 0, 100)"})).unwrap();
        let y = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": "y", "t": t})).unwrap();
        assert_eq!(y(&mut s, 1.5), json!(50.0));
        // moving the marker retimes the motion; one undo puts it back
        s.execute("anim.marker.set", &json!({"name": "drop", "t": 2, "duration": 0.5})).unwrap();
        assert_eq!(y(&mut s, 1.5), json!(0.0));
        assert_eq!(s.execute("anim.marker.list", &json!({})).unwrap()["markers"], json!([{"t": 2.0, "name": "drop", "duration": 0.5}]));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(y(&mut s, 1.5), json!(50.0));
        assert!(s.execute("anim.marker.set", &json!({"name": " ", "t": 1})).is_err());
        assert!(s.execute("anim.marker.set", &json!({"name": "x", "t": -1})).is_err());
        assert_eq!(s.execute("anim.marker.remove", &json!({"name": "drop"})).unwrap()["removed"], 1);
        assert!(s.execute("anim.marker.remove", &json!({})).is_err());
    }

    #[test]
    fn narration_words_become_markers_timed_by_their_characters() {
        let w = super::word_times("An agent, then agents.", 1.0, 3.2);
        let names: Vec<&str> = w.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(names, ["An", "agent", "then", "agents"]);
        // 22 characters over 2.2 s: "agent," starts at character 3, "then" at 10
        assert!((w[1].0 - 1.3).abs() < 1e-9 && (w[2].0 - 2.0).abs() < 1e-9, "{w:?}");
        let mut s = Session::new();
        let id = doc(&mut s);
        assert!(s.execute("anim.marker.fromNarration", &json!({})).is_err(), "no narration");
        s.execute("narration.add", &json!({"text": "The agent calls a tool. The agent answers."})).unwrap();
        let line = s.execute("narration.list", &json!({})).unwrap()["lines"][0]["id"].as_u64().unwrap();
        let r = s.execute("anim.marker.fromNarration", &json!({"lengths": {line.to_string(): 4.0}})).unwrap();
        assert_eq!((r["words"].as_u64(), r["lines"].as_u64()), (Some(8), Some(1)));
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": "marker('agent', 2)"})).unwrap();
        let second = s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": 0})).unwrap().as_f64().unwrap();
        // the second "agent" is the 26th character of 42
        assert!((second - 4.0 * 28.0 / 42.0).abs() < 1e-9, "{second}");
        // re-voiced (a longer take): run again, the word markers move and the expression follows
        s.execute("anim.marker.fromNarration", &json!({"lengths": {line.to_string(): 8.0}})).unwrap();
        let later = s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": 0})).unwrap().as_f64().unwrap();
        assert!((later - 2.0 * second).abs() < 1e-9);
        assert_eq!(s.execute("anim.marker.list", &json!({})).unwrap()["markers"], json!([]), "word markers are listed on request");
        assert_eq!(s.execute("anim.marker.list", &json!({"words": true})).unwrap()["markers"].as_array().unwrap().len(), 8);
        assert_eq!(s.execute("anim.marker.remove", &json!({"words": true})).unwrap()["removed"], 8);
    }
    /// One word marker moved by hand (say where the recording says it): expressions on it follow, ripple moves the
    /// rest of its line, and the offsets survive the words being made again after re-voicing.
    #[test]
    fn a_word_marker_moves_alone_or_with_its_line_and_keeps_its_offset() {
        let mut s = Session::new();
        let id = doc(&mut s);
        s.execute("narration.add", &json!({"text": "The agent calls a tool. The agent answers."})).unwrap();
        let line = s.execute("narration.list", &json!({})).unwrap()["lines"][0]["id"].as_u64().unwrap();
        s.execute("anim.marker.fromNarration", &json!({"lengths": {line.to_string(): 4.0}})).unwrap();
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "x", "expr": "marker('agent', 2)"})).unwrap();
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "y", "expr": "marker('a')"})).unwrap();
        let at = |s: &mut Session, prop: &str| s.execute("anim.valueAt", &json!({"id": id, "prop": prop, "t": 0})).unwrap().as_f64().unwrap();
        let (agent, a) = (4.0 * 28.0 / 42.0, 4.0 * 16.0 / 42.0);
        let close = |x: f64, y: f64| (x - y).abs() < 1e-9;
        assert!(close(at(&mut s, "x"), agent));
        // the second "agent" alone, later
        let r = s.execute("anim.marker.moveWord", &json!({"name": "Agent", "n": 2, "by": 0.3})).unwrap();
        assert_eq!(r["moved"], 1);
        assert!(close(r["shift"].as_f64().unwrap(), 0.3) && close(at(&mut s, "x"), agent + 0.3), "{r}");
        // "tool" with the rest of its line: "The agent answers" follows, "a" before it stays
        let r = s.execute("anim.marker.moveWord", &json!({"name": "tool", "by": 0.2, "ripple": true})).unwrap();
        assert_eq!(r["moved"], 4, "tool, The, agent, answers");
        assert!(close(at(&mut s, "x"), agent + 0.5) && close(at(&mut s, "y"), a));
        // to a time
        s.execute("anim.marker.moveWord", &json!({"name": "a", "t": 1.0})).unwrap();
        assert!(close(at(&mut s, "y"), 1.0));
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(close(at(&mut s, "y"), a), "one undo step");
        // re-voiced twice as long: the words are placed again, each moved one keeps its offset
        s.execute("anim.marker.fromNarration", &json!({"lengths": {line.to_string(): 8.0}})).unwrap();
        assert!(close(at(&mut s, "x"), 2.0 * agent + 0.5), "{}", at(&mut s, "x"));
        assert!(close(at(&mut s, "y"), 2.0 * a));
        let words = s.execute("anim.marker.list", &json!({"words": true})).unwrap()["markers"].clone();
        let shifted: Vec<(&str, f64)> = words.as_array().unwrap().iter().filter_map(|m| Some((m["name"].as_str()?, m["shift"].as_f64()?))).collect();
        assert_eq!(shifted.len(), 4, "{words}");
        // reset: back to the narration's place (with ripple, the rest of the line too)
        s.execute("anim.marker.moveWord", &json!({"name": "agent", "n": 2, "reset": true})).unwrap();
        assert!(close(at(&mut s, "x"), 2.0 * agent));
        s.execute("anim.marker.moveWord", &json!({"name": "tool", "reset": true, "ripple": true})).unwrap();
        let words = s.execute("anim.marker.list", &json!({"words": true})).unwrap()["markers"].clone();
        assert!(words.as_array().unwrap().iter().all(|m| m.get("shift").is_none()), "{words}");
        // refused: no such word, or not exactly one of t, by and reset
        assert!(s.execute("anim.marker.moveWord", &json!({"name": "agent", "n": 3, "by": 1})).is_err());
        assert!(s.execute("anim.marker.moveWord", &json!({"name": "agent", "t": 1, "by": 1})).is_err());
        assert!(s.execute("anim.marker.moveWord", &json!({"name": "agent"})).is_err());
    }
}
