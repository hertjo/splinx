//! Window › Narration (`narration.*`): the document's narration script, its lines (beats), where each plays, and the
//! holds that stretch the animation to fit them. The model is [`splinx_doc::narration`]; every change is one undo
//! step and is saved with the document.
//!
//! Commands that place lines on the timeline (`narration.retime`, `narration.fit`, `narration.layout`) need the
//! animation's segments and scenes and the lines' measured lengths: the app fills in `segments`, `scenes` and
//! `lengths` from the Script panel's timeline and the narration's made sounds when a call leaves them out.

use serde_json::{Map, Value, json};
use splinx_doc::Document;
use splinx_doc::narration::{self, At, DEFAULT_PAUSE, Line, MAX_LINES, MAX_TEMPO, MAX_TEXT, Narration, Pin, PinKind, Span, find_span, occurrence_of};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "narration.list",
            "Narration Script",
            [],
            None,
            "{} the narration script → {voice, rate, lines: [{id, index (1-based), text, voice, rate, pause, tempo, pin: {kind: segment|scene, label, occurrence, offset} | null, at: {t, extra} | null, signature}], holds: [{segment, occurrence, seconds}], tracks: {narration|sound|music: {db, mute}}}. The app's narration.status adds each line's sound (made, stale or being made), its place on the timeline and its overflow",
            has_doc,
            list
        ),
        cmd!(
            "narration.add",
            "Add Narration Line",
            [],
            None,
            "{text, index?: 0-based place in the script (default: the end) | after?: id of the line it follows, voice?: a voice (Kokoro names such as af_heart, bm_george; or a system voice), rate?: words a minute (40–500), pause?: seconds of silence after it (0.4), file?: a recording of the line (WAV, AIFF; MP3 or M4A with ffmpeg) played instead of a voice, pin?: {segment | scene: label, occurrence?: 1, offset?: s}} add a line; the app makes its sound in the background → {id, index}. Calm explainer pacing is about 150–165 words a minute; once made, narration.status gives each line's real length, words a minute and overflow past its segment (narration.fit resolves it), and narration.voices lists the voices",
            has_doc,
            add
        ),
        cmd!(
            "narration.edit",
            "Edit Narration Line",
            [],
            None,
            "{id, text?, voice?: name | null (the narrator's), rate?: words a minute | null, pause?: s, tempo?: 0.5–2 (played that many times as fast, pitch kept), file?: a recording's path | null (a voice reads it again)} change a line; a new text, voice or rate makes its sound stale and the app makes it again → {id, stale}",
            has_doc,
            edit
        ),
        cmd!("narration.remove", "Delete Narration Lines", [], None, "{ids: [id] | id} delete lines → {removed}", has_doc, remove),
        cmd!(
            "narration.move",
            "Move Narration Line",
            [],
            None,
            "{id, to: 0-based place in the script} reorder (flowing lines follow the new order) → {order: [id]}",
            has_doc,
            move_line
        ),
        cmd!(
            "narration.pin",
            "Pin Narration Line",
            [],
            None,
            "{id, segment?: label | scene?: label, occurrence?: which span with that label (1), offset?: s after its start (0)} the line plays during that segment (a play or wait of the sequence) or scene (a slide) and moves with it; neither: unpinned (it flows after the line before) → {pin}",
            has_doc,
            pin
        ),
        cmd!(
            "narration.retime",
            "Retime Narration Line",
            [],
            None,
            "{id, start: output seconds, slip?: false, segments?, scenes?: [{label, start, end}] (the app's timeline), lengths?: {id: s}} move a line: a pinned line drags its segment along (ripple: the hold before the segment changes and everything after moves), or with slip only its offset in the segment changes; an unpinned line is placed at that moment → {start, holds}",
            has_doc,
            retime
        ),
        cmd!(
            "narration.hold",
            "Hold Segment",
            [],
            None,
            "{segment: label (\"\" with occurrence 0: before the first frame), occurrence?: 1, seconds} hold the segment's last frame that long after it (0 removes the hold); everything after moves along; exports insert the same wait → {holds}",
            has_doc,
            hold
        ),
        cmd!(
            "narration.fit",
            "Fit Narration Line",
            [],
            None,
            "{id, how: \"extend\" (hold the segment's last frame until the line ends) | \"speed\" (play the line faster, pitch kept, at most 2×), segments?, scenes?, lengths?} resolve a pinned line running past the end of its segment → {overflow, hold?, tempo?}",
            has_doc,
            fit
        ),
        cmd!(
            "narration.narrator",
            "Narrator",
            [],
            None,
            "{voice?: name | null (the best installed: the neural af_heart, else the system's), rate?: words a minute | null (the voice's own)} the document's narrator; lines without their own voice or rate read with it → {voice, rate}",
            has_doc,
            narrator
        ),
        cmd!(
            "narration.track",
            "Track Level",
            [],
            None,
            "{track: narration|sound|music, db?: −60…12 (0: as recorded), mute?: bool} a track's level and mute, heard in the app and used by exports (a music bed usually sits 12–20 dB under speech; sound effects 6–10 dB under) → {tracks}",
            has_doc,
            track
        ),
        cmd!(
            query "narration.layout",
            "Narration Layout",
            [],
            None,
            "{segments?, scenes?, lengths?} where each line plays (output seconds) → {lines: [{id, start, end, measured, span, overflow, lost}], holds: [{at, seconds}], held}",
            has_doc,
            layout
        ),
    ]
}

fn narration_of(d: &Document) -> Narration {
    d.narration.as_deref().cloned().unwrap_or_default()
}

/// Edit the narration of the active document (one undo step); an empty one goes.
fn edit_narration<T>(s: &mut Session, label: &str, f: impl FnOnce(&mut Narration) -> Result<T>) -> Result<T> {
    s.edit(label, |d, _| {
        let mut n = narration_of(d);
        let r = f(&mut n)?;
        d.narration = if n.is_empty() && n.voice.is_none() && n.rate.is_none() { None } else { Some(Box::new(n)) };
        Ok(r)
    })
}

fn text_param(c: &str, p: &Value) -> Result<Option<String>> {
    match p.get("text") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(t)) => {
            let t = t.trim();
            if t.is_empty() {
                return Err(bad(c, "text is empty"));
            }
            Ok(Some(t.chars().take(MAX_TEXT).collect()))
        }
        Some(_) => Err(bad(c, "text must be a string")),
    }
}

/// `voice`: a name, or null for the default (`Some(None)`); absent: `None`.
fn voice_param(c: &str, p: &Value) -> Result<Option<Option<String>>> {
    match p.get("voice") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(v)) if v.trim().is_empty() => Ok(Some(None)),
        Some(Value::String(v)) if v.len() <= 100 && v.chars().all(|ch| ch.is_alphanumeric() || " _-.()'".contains(ch)) => {
            Ok(Some(Some(v.trim().to_string())))
        }
        Some(_) => Err(bad(c, "voice must be a voice's name (af_heart, bm_george, a system voice) or null")),
    }
}

fn rate_param(c: &str, p: &Value) -> Result<Option<Option<f64>>> {
    match p.get("rate") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(v) => match v.as_f64() {
            Some(r) if r.is_finite() && (40.0..=500.0).contains(&r) => Ok(Some(Some(r))),
            _ => Err(bad(c, "rate: words a minute from 40 to 500, or null")),
        },
    }
}

fn seconds(c: &str, p: &Value, key: &str, max: f64) -> Result<Option<f64>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(x) if x.is_finite() && (0.0..=max).contains(&x) => Ok(Some(x)),
            _ => Err(bad(c, format!("{key}: seconds from 0 to {max}"))),
        },
    }
}

/// `file`: a recording's path, or null for none (`Some(None)`); absent: `None`.
fn file_param(c: &str, p: &Value) -> Result<Option<Option<String>>> {
    match p.get("file") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(f)) if !f.trim().is_empty() && f.len() < 4096 => Ok(Some(Some(f.trim().to_string()))),
        Some(_) => Err(bad(c, "file: a sound file's path, or null")),
    }
}

fn line_id(c: &str, p: &Value) -> Result<u64> {
    p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(c, "id: a line's id (narration.list)"))
}

fn pin_param(c: &str, p: &Value) -> Result<Option<Pin>> {
    let (kind, label) = match (p.get("segment").and_then(Value::as_str), p.get("scene").and_then(Value::as_str)) {
        (Some(l), _) => (PinKind::Segment, l),
        (None, Some(l)) => (PinKind::Scene, l),
        (None, None) => return Ok(None),
    };
    let occurrence = match p.get("occurrence") {
        None | Some(Value::Null) => 1,
        Some(v) => v.as_u64().filter(|o| (1..=10_000).contains(o)).ok_or_else(|| bad(c, "occurrence: 1 or more"))? as u32,
    };
    let offset = match p.get("offset") {
        None | Some(Value::Null) => 0.0,
        Some(v) => v.as_f64().filter(|o| o.is_finite() && o.abs() <= 3600.0).ok_or_else(|| bad(c, "offset: seconds"))?,
    };
    Ok(Some(Pin { kind, label: label.chars().take(80).collect(), occurrence, offset }))
}

fn line_json(n: &Narration, l: &Line, index: usize) -> Value {
    json!({
        "id": l.id,
        "index": index + 1,
        "text": l.text,
        "voice": l.voice,
        "rate": l.rate,
        "pause": l.pause,
        "tempo": l.tempo,
        "pin": l.pin.as_ref().map(|p| json!({"kind": if p.kind == PinKind::Segment { "segment" } else { "scene" }, "label": p.label, "occurrence": p.occurrence, "offset": p.offset})),
        "at": l.at.map(|a| json!({"t": a.t, "extra": a.extra})),
        "signature": n.signature(l),
        "file": l.file,
    })
}

fn holds_json(n: &Narration) -> Value {
    json!(n.holds.iter().map(|h| json!({"segment": h.segment, "occurrence": h.occurrence, "seconds": h.seconds})).collect::<Vec<_>>())
}

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    let n = narration_of(&s.doc()?.doc);
    Ok(json!({
        "voice": n.voice,
        "rate": n.rate,
        "lines": n.lines.iter().enumerate().map(|(i, l)| line_json(&n, l, i)).collect::<Vec<_>>(),
        "holds": holds_json(&n),
        "tracks": serde_json::to_value(n.tracks).unwrap_or(Value::Null),
    }))
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.add";
    let text = text_param(C, p)?.ok_or_else(|| bad(C, "text: what the line says"))?;
    let voice = voice_param(C, p)?.flatten();
    let rate = rate_param(C, p)?.flatten();
    let pause = seconds(C, p, "pause", 60.0)?.unwrap_or(DEFAULT_PAUSE);
    let file = file_param(C, p)?.flatten();
    let pin = match p.get("pin") {
        Some(v @ Value::Object(_)) => pin_param(C, v)?,
        None | Some(Value::Null) => None,
        Some(_) => return Err(bad(C, "pin: {segment | scene: label, occurrence?, offset?}")),
    };
    let index = p.get("index").and_then(Value::as_u64);
    let after = p.get("after").and_then(Value::as_u64);
    edit_narration(s, "Add Narration Line", |n| {
        if n.lines.len() >= MAX_LINES {
            return Err(bad(C, format!("at most {MAX_LINES} lines")));
        }
        let at = match (index, after) {
            (Some(i), _) => (i as usize).min(n.lines.len()),
            (None, Some(a)) => n.index(a).map(|i| i + 1).ok_or_else(|| bad(C, format!("no line {a}")))?,
            (None, None) => n.lines.len(),
        };
        let id = n.alloc();
        n.lines.insert(at, Line { id, text, voice, rate, pause, pin, file, ..Default::default() });
        Ok(json!({"id": id, "index": at + 1}))
    })
}

fn edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.edit";
    let id = line_id(C, p)?;
    let text = text_param(C, p)?;
    let voice = voice_param(C, p)?;
    let rate = rate_param(C, p)?;
    let pause = seconds(C, p, "pause", 60.0)?;
    let file = file_param(C, p)?;
    let tempo = match p.get("tempo") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|t| t.is_finite() && (0.5..=MAX_TEMPO).contains(t)).ok_or_else(|| bad(C, "tempo: 0.5 to 2"))?),
    };
    edit_narration(s, "Edit Narration Line", |n| {
        let before = n.line(id).map(|l| n.signature(l)).ok_or_else(|| bad(C, format!("no line {id}")))?;
        let l = n.line_mut(id).ok_or_else(|| bad(C, format!("no line {id}")))?;
        if let Some(t) = text {
            l.text = t;
        }
        if let Some(v) = voice {
            l.voice = v;
        }
        if let Some(r) = rate {
            l.rate = r;
        }
        if let Some(x) = pause {
            l.pause = x;
        }
        if let Some(t) = tempo {
            l.tempo = t;
        }
        if let Some(f) = file {
            l.file = f;
        }
        let stale = n.line(id).map(|l| n.signature(l)) != Some(before);
        Ok(json!({"id": id, "stale": stale}))
    })
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.remove";
    let ids: Vec<u64> = match (p.get("ids").and_then(Value::as_array), p.get("id").and_then(Value::as_u64)) {
        (Some(a), _) => a.iter().filter_map(Value::as_u64).collect(),
        (None, Some(id)) => vec![id],
        _ => return Err(bad(C, "ids: [id]")),
    };
    edit_narration(s, "Delete Narration Lines", |n| {
        let before = n.lines.len();
        n.lines.retain(|l| !ids.contains(&l.id));
        if before == n.lines.len() {
            return Err(bad(C, "no such lines"));
        }
        Ok(json!({"removed": before - n.lines.len()}))
    })
}

fn move_line(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.move";
    let id = line_id(C, p)?;
    let to = p.get("to").and_then(Value::as_u64).ok_or_else(|| bad(C, "to: a 0-based place"))? as usize;
    edit_narration(s, "Move Narration Line", |n| {
        let from = n.index(id).ok_or_else(|| bad(C, format!("no line {id}")))?;
        let l = n.lines.remove(from);
        n.lines.insert(to.min(n.lines.len()), l);
        Ok(json!({"order": n.lines.iter().map(|l| l.id).collect::<Vec<_>>()}))
    })
}

fn pin(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.pin";
    let id = line_id(C, p)?;
    let pin = pin_param(C, p)?;
    edit_narration(s, "Pin Narration Line", |n| {
        let l = n.line_mut(id).ok_or_else(|| bad(C, format!("no line {id}")))?;
        l.pin = pin.clone();
        l.at = None;
        Ok(
            json!({"pin": pin.map(|p| json!({"kind": if p.kind == PinKind::Segment { "segment" } else { "scene" }, "label": p.label, "occurrence": p.occurrence, "offset": p.offset}))}),
        )
    })
}

/// `segments` / `scenes`: `[{label, start, end}]` in the animation's seconds.
fn spans(p: &Value, key: &str) -> Vec<Span> {
    p.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    let (start, end) = (v.get("start")?.as_f64()?, v.get("end")?.as_f64()?);
                    (start.is_finite() && end.is_finite() && end >= start).then(|| Span {
                        label: v.get("label").and_then(Value::as_str).unwrap_or("").to_string(),
                        start,
                        end,
                    })
                })
                .take(10_000)
                .collect()
        })
        .unwrap_or_default()
}

/// `lengths`: `{id: seconds}` of the lines' made sounds.
fn lengths(p: &Value) -> Map<String, Value> {
    p.get("lengths").and_then(Value::as_object).cloned().unwrap_or_default()
}

fn placed(n: &Narration, p: &Value) -> (Vec<Span>, Vec<Span>, narration::TimeMap, Vec<narration::Placed>) {
    let (segs, scenes) = (spans(p, "segments"), spans(p, "scenes"));
    let lens = lengths(p);
    let length = |l: &Line| lens.get(&l.id.to_string()).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0);
    let (map, lines) = narration::layout(n, &segs, &scenes, &length);
    (segs, scenes, map, lines)
}

/// The segment whose hold moves a span's start: the segment ending where it starts (none: before the first frame).
fn anchor_before(segs: &[Span], start: f64) -> (String, u32) {
    if start <= 1e-9 {
        return (String::new(), 0);
    }
    match segs.iter().enumerate().rev().find(|(_, s)| (s.end - start).abs() < 1e-6) {
        Some((i, s)) => (s.label.clone(), occurrence_of(segs, i)),
        None => (String::new(), 0),
    }
}

/// The segment holding a span's end (its last segment).
fn anchor_end(segs: &[Span], kind: PinKind, i: usize, scenes: &[Span]) -> Option<(String, u32)> {
    match kind {
        PinKind::Segment => segs.get(i).map(|s| (s.label.clone(), occurrence_of(segs, i))),
        PinKind::Scene => {
            let end = scenes.get(i)?.end;
            segs.iter().enumerate().rev().find(|(_, s)| (s.end - end).abs() < 1e-6).map(|(j, s)| (s.label.clone(), occurrence_of(segs, j)))
        }
    }
}

fn retime(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.retime";
    let id = line_id(C, p)?;
    let start = p.get("start").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(|| bad(C, "start: output seconds"))?;
    let slip = bool_or(p, "slip", false);
    let params = p.clone();
    edit_narration(s, "Retime Narration Line", |n| {
        let (segs, scenes, map, lines) = placed(n, &params);
        let at = lines.iter().find(|l| l.id == id).ok_or_else(|| bad(C, format!("no line {id}")))?;
        let delta = start - at.start;
        let line = n.line(id).cloned().ok_or_else(|| bad(C, format!("no line {id}")))?;
        match (line.pin.clone(), at.span) {
            (Some(pin), Some((i, a, _))) if slip => {
                if let Some(l) = n.line_mut(id) {
                    l.pin = Some(Pin { offset: (start - a).max(-a), ..pin });
                }
                let _ = i;
            }
            (Some(pin), Some((i, _, _))) => {
                // ripple: the hold before the span grows or shrinks by the move
                let span_start = if pin.kind == PinKind::Segment { segs.get(i) } else { scenes.get(i) }.map_or(0.0, |s| s.start);
                let (label, occ) = anchor_before(&segs, span_start);
                let held = n.hold(&label, occ);
                n.set_hold(&label, occ, held + delta);
            }
            _ => {
                if let Some(l) = n.line_mut(id) {
                    l.at = Some(map.anim_at(start));
                }
            }
        }
        let (_, _, _, after) = placed(n, &params);
        let now = after.iter().find(|l| l.id == id).map_or(start, |l| l.start);
        Ok(json!({"start": now, "holds": holds_json(n)}))
    })
}

fn hold(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.hold";
    let label = p.get("segment").and_then(Value::as_str).ok_or_else(|| bad(C, "segment: a segment's label"))?.to_string();
    let occurrence = p.get("occurrence").and_then(Value::as_u64).unwrap_or(if label.is_empty() { 0 } else { 1 }).min(10_000) as u32;
    let secs = seconds(C, p, "seconds", narration::MAX_HOLD)?.ok_or_else(|| bad(C, "seconds: how long to hold"))?;
    edit_narration(s, "Hold Segment", |n| {
        n.set_hold(&label, occurrence, secs);
        Ok(json!({"holds": holds_json(n)}))
    })
}

fn fit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.fit";
    let id = line_id(C, p)?;
    let how = p.get("how").and_then(Value::as_str).ok_or_else(|| bad(C, "how: extend or speed"))?.to_string();
    let params = p.clone();
    edit_narration(s, "Fit Narration Line", |n| {
        let (segs, scenes, _, lines) = placed(n, &params);
        let at = lines.iter().find(|l| l.id == id).ok_or_else(|| bad(C, format!("no line {id}")))?.clone();
        let pin = n.line(id).and_then(|l| l.pin.clone()).ok_or_else(|| bad(C, "the line isn't pinned to a segment or scene"))?;
        let Some((i, _, end)) = at.span else { return Err(bad(C, "the line's segment isn't in the animation")) };
        if at.overflow <= 0.0 {
            return Ok(json!({"overflow": 0.0}));
        }
        match how.as_str() {
            "extend" => {
                let (label, occ) = anchor_end(&segs, pin.kind, i, &scenes).ok_or_else(|| bad(C, "no segment ends the scene"))?;
                let held = n.hold(&label, occ) + at.overflow;
                // a frame's worth more, so the line ends inside the span
                n.set_hold(&label, occ, (held * 1000.0).ceil() / 1000.0);
                Ok(json!({"overflow": at.overflow, "hold": {"segment": label, "occurrence": occ, "seconds": n.hold(&label, occ)}}))
            }
            "speed" => {
                let room = end - at.start;
                let l = n.line_mut(id).ok_or_else(|| bad(C, format!("no line {id}")))?;
                if room <= 0.05 {
                    return Err(bad(C, "the line starts at its segment's end: extend the segment instead"));
                }
                let tempo = l.tempo.max(0.25) * (at.end - at.start) / room;
                if tempo > MAX_TEMPO + 1e-9 {
                    return Err(bad(C, format!("the line would need {tempo:.2}× (at most {MAX_TEMPO}×): extend the segment instead")));
                }
                l.tempo = (tempo * 1000.0).ceil() / 1000.0;
                Ok(json!({"overflow": at.overflow, "tempo": l.tempo}))
            }
            _ => Err(bad(C, "how: extend or speed")),
        }
    })
}

fn narrator(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.narrator";
    let voice = voice_param(C, p)?;
    let rate = rate_param(C, p)?;
    if voice.is_none() && rate.is_none() {
        let n = narration_of(&s.doc()?.doc);
        return Ok(json!({"voice": n.voice, "rate": n.rate}));
    }
    edit_narration(s, "Narrator", |n| {
        if let Some(v) = voice {
            n.voice = v;
        }
        if let Some(r) = rate {
            n.rate = r;
        }
        Ok(json!({"voice": n.voice, "rate": n.rate}))
    })
}

fn track(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.track";
    let name = p.get("track").and_then(Value::as_str).ok_or_else(|| bad(C, "track: narration, sound or music"))?.to_string();
    let db = match p.get("db") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|d| d.is_finite() && (-60.0..=12.0).contains(d)).ok_or_else(|| bad(C, "db: −60 to 12"))?),
    };
    let mute = p.get("mute").and_then(Value::as_bool);
    edit_narration(s, "Track Level", |n| {
        let t = n.tracks.get_mut(&name).ok_or_else(|| bad(C, "track: narration, sound or music"))?;
        if let Some(d) = db {
            t.db = d;
        }
        if let Some(m) = mute {
            t.mute = m;
        }
        Ok(json!({"tracks": serde_json::to_value(n.tracks).unwrap_or(Value::Null)}))
    })
}

fn layout(s: &mut Session, p: &Value) -> Result<Value> {
    let n = narration_of(&s.doc()?.doc);
    let (_, _, map, lines) = placed(&n, p);
    Ok(json!({
        "lines": lines.iter().map(|l| json!({
            "id": l.id, "start": l.start, "end": l.end, "measured": l.measured,
            "span": l.span.map(|(i, a, b)| json!({"index": i, "start": a, "end": b})),
            "overflow": l.overflow, "lost": l.lost,
        })).collect::<Vec<_>>(),
        "holds": map.holds.iter().map(|(at, s)| json!({"at": at, "seconds": s})).collect::<Vec<_>>(),
        "held": map.total(),
    }))
}

/// A placed moment, for the app.
pub fn at_json(a: At) -> Value {
    json!({"t": a.t, "extra": a.extra})
}

/// Which pinned span `id` names (kind, index), for the app.
pub fn find_pinned(spans: &[Span], pin: &Pin) -> Option<usize> {
    find_span(spans, &pin.label, pin.occurrence)
}
