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
            query "anim.marker.list",
            "List Markers",
            [],
            None,
            "{words?: false (also the narration's word markers)} → {markers: [{t, name, duration?, word?}]}",
            has_doc,
            list
        ),
        cmd!(
            "anim.marker.fromNarration",
            "Markers from Narration",
            [],
            None,
            "{lengths?: {line id: s} (the app fills in the measured ones)} a marker per spoken word of the narration, at the time it is said (each line's words timed by their share of its characters, as captions are), replacing the word markers there were; expressions then read marker(\"agent\") or since(\"agent\", 2) (the second time it is said), and follow the narration when it is re-voiced and this runs again (one undo step) → {words, lines}",
            has_doc,
            from_narration
        ),
    ]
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
    let m = Marker { t, name: name.to_string(), duration, word: false };
    let out = s.edit("Set Marker", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        a.set_marker(m);
        a.duration = a.duration.max(t);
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
    let mut words: Vec<Marker> = vec![];
    for pl in &placed {
        let Some(line) = n.lines.iter().find(|l| l.id == pl.id) else { continue };
        for (t, w) in word_times(&line.text, pl.start, pl.end) {
            words.push(Marker { t, name: w, duration: 0.0, word: true });
        }
    }
    let (count, lines) = (words.len(), placed.len());
    let end = words.last().map_or(0.0, |m| m.t);
    s.edit("Markers from Narration", |d, _| {
        let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
        a.markers.retain(|m| !m.word);
        a.markers.extend(words);
        a.markers.sort_by(|x, y| x.t.total_cmp(&y.t));
        a.duration = a.duration.max(end);
        Ok(())
    })?;
    Ok(json!({"words": count, "lines": lines}))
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
}
