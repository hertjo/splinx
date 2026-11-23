//! Window › Narration (`narration.*`): the document's narration script, its lines (beats), where each plays, and the
//! holds that stretch the animation to fit them. The model is [`splinx_doc::narration`]; every change is one undo
//! step and is saved with the document.
//!
//! Commands that place lines on the timeline (`narration.retime`, `narration.fit`, `narration.layout`) need the
//! animation's segments and scenes and the lines' measured lengths: the app fills in `segments`, `scenes` and
//! `lengths` from the Script panel's timeline and the narration's made sounds when a call leaves them out.

use serde_json::{Map, Value, json};
use splinx_doc::Document;
use splinx_doc::captions::{self as caps, Cue, Edited, Highlight, Mode, Placement};
use splinx_doc::narration::{
    self, At, DEFAULT_PAUSE, Line, MAX_LINES, MAX_TEMPO, MAX_TEXT, Narration, Pin, PinKind, Respelling, Span, WordAnchor, find_span, occurrence_of,
    rebase_anchor,
};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "narration.list",
            "Narration Script",
            [],
            None,
            "{} the narration script → {voice, rate, lines: [{id, index (1-based), text, voice, rate, pause, tempo, pin: {kind: segment|scene, label, occurrence, offset} | null, at: {t, extra} | null, signature, takes: [{id, name, file, active, clean}], take (the one heard; null: the voice), volume: [[t, dB]], fadeIn, fadeOut}], holds: [{segment, occurrence, seconds}], tracks: {narration|sound|music: {db, mute}}, mix: {normalize, speech, target, ceiling, duck, music}, effects: [{id, sound, label, start, db, volume, fadeIn, fadeOut}]}. The app's narration.status adds each line's sound (made, stale or being made), its place on the timeline and its overflow",
            has_doc,
            list
        ),
        cmd!(
            "narration.add",
            "Add Narration Line",
            [],
            None,
            "{text, index?: 0-based place in the script (default: the end) | after?: id of the line it follows, voice?: a voice (Kokoro names such as af_heart, bm_george; or a system voice), rate?: words a minute (40–500), pause?: seconds of silence after it (0.4), file?: a recording of the line (WAV, AIFF; MP3 or M4A with ffmpeg), kept as its take and heard instead of a voice (narration.take.add adds more), clean?: {…narration.clean's settings} (the take's clean-up; default the standard one, high-pass and trim on, as narration.take.add gives), pin?: {segment | scene: label, occurrence?: 1, offset?: s}} add a line; the app makes its sound in the background → {id, index, take? (the recording's take id)}. Calm explainer pacing is about 150–165 words a minute; once made, narration.status gives each line's real length, words a minute and overflow past its segment (narration.fit resolves it), and narration.voices lists the voices",
            has_doc,
            add
        ),
        cmd!(
            "narration.edit",
            "Edit Narration Line",
            [],
            None,
            "{id, text?, voice?: name | null (the narrator's), rate?: words a minute | null, pause?: s, tempo?: 0.5–2 (played that many times as fast, pitch kept), file?: a recording's path, added as a new take and heard (clean?: its clean-up, as for narration.add) | null (the voice reads it again)} change a line; a new text, voice or rate makes its sound stale and the app makes it again → {id, stale}",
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
            "narration.set",
            "Set Narration Script",
            [],
            None,
            "{lines: [{id? (keep that line: its takes, envelopes and anchors stay), text, voice?, rate?, pause?, pin?: {segment | scene: label, occurrence?, offset?} | null}]} the whole script in one undo step, in order: the way to write or rewrite a narration (draft, then tighten); lines left out are removed; new and changed lines are made in the background → {lines, kept, removed}",
            has_doc,
            set
        ),
        cmd!(
            "narration.anchor",
            "Anchor Line on a Word",
            [],
            None,
            "{id, word: 0-based index of the written word | the word's text (punctuation and case ignored) | null (no anchor), occurrence?: which of the matching words (1), segment? | scene?: label (default: the line's pin), spanOccurrence?: 1} anchor the line on one of its words: it is placed so that the word is spoken as the segment or scene starts (\"the curve appears on lambda\"); edits to other words keep the anchor, changing the word itself marks it lost → {pin}",
            has_doc,
            anchor
        ),
        cmd!(
            "narration.lexicon.add",
            "Add Pronunciation",
            [],
            None,
            "{written: a word or phrase as written (or a pattern / LaTeX), spoken?: how it is said (\"D D P M\"), ipa?: a phoneme spelling for the neural voice, kind?: word|regex|latex, case?: false, scope?: document|global (the app keeps global entries for every document), source?: \"recording\" with file? and seconds? (an entry learned from a recording: narration.lexicon.record in the app, sx.pronounce(recording=) in Python)} how a word is said: captions keep the written text, only speech uses this; an entry with the same written text is replaced → {lexicon}",
            has_doc,
            lexicon_add
        ),
        cmd!(
            "narration.lexicon.remove",
            "Remove Pronunciation",
            [],
            None,
            "{written, scope?: document|global} remove an entry → {lexicon}",
            has_doc,
            lexicon_remove
        ),
        cmd!(
            query "narration.lexicon.list",
            "Pronunciation List",
            [],
            None,
            "{} the document's entries → {lexicon: [{written, spoken, ipa, kind, case}]} (in the app also {global}: the entries every document shares; narration.lexicon.test reads text through both)",
            has_doc,
            lexicon_list
        ),
        cmd!(
            "narration.music",
            "Music Bed",
            [],
            None,
            "{loop?: true (loop the bed with a crossfade when the narrated video is longer than it), crossfade?: s (2), fadeOut?: s (3: the fade at the video's end)} → {music}",
            has_doc,
            music
        ),
        cmd!(
            "narration.caption.style",
            "Caption Style",
            [],
            None,
            "{mode?: popOn|rollUp|paintOn (how cues come and go: whole cues replaced, lines scrolling up as words arrive, words appearing as spoken), placement?: lowerThird|subtitle, highlight?: none|word (on pop-on cues: the word being spoken in the highlight colour), font?: family | null, size?: share of the frame's height (0.015–0.12), plate?: bool, position?: 0.05–0.98 from the top (0.86), color?, plateColor?, highlightColor?: #rrggbb, maxCps?: reading speed limit in characters a second (17), language?: two-letter code (en) tagged on the subtitle track} → {style}",
            has_doc,
            caption_style
        ),
        cmd!(
            "narration.caption.edit",
            "Edit Caption",
            [],
            None,
            "{line: id | script: n (1-based, narration.status), cue: 0-based within the line, text?, start?, end?: output seconds} change one cue by hand (kept, marked edited, moving with its line); the app fills in the line's current cues → {cues}",
            has_doc,
            caption_edit
        ),
        cmd!(
            "narration.caption.split",
            "Split Caption",
            [],
            None,
            "{line | script, cue, at: 1-based word of the cue the second part starts with} → {cues}",
            has_doc,
            caption_split
        ),
        cmd!(
            "narration.caption.merge",
            "Merge Captions",
            [],
            None,
            "{line | script, cue} merge a cue with the next → {cues}",
            has_doc,
            caption_merge
        ),
        cmd!(
            "narration.caption.reflow",
            "Re-flow Captions",
            [],
            None,
            "{line? | script?} drop the hand edits of a line's captions (none given: of every line), so they flow from the narration again → {reflowed}",
            has_doc,
            caption_reflow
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

pub(super) fn narration_of(d: &Document) -> Narration {
    d.narration.as_deref().cloned().unwrap_or_default()
}

/// Edit the narration of the active document (one undo step); an empty one goes.
pub(super) fn edit_narration<T>(s: &mut Session, label: &str, f: impl FnOnce(&mut Narration) -> Result<T>) -> Result<T> {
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

pub(super) fn line_id(c: &str, p: &Value) -> Result<u64> {
    p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(c, "id: a line's id (narration.list)"))
}

fn pin_param(c: &str, p: &Value) -> Result<Option<Pin>> {
    // a number (narration.plan's `index`) isn't a label: say so instead of leaving the line unpinned
    for k in ["segment", "scene"] {
        if let Some(v) = p.get(k).filter(|v| !v.is_string() && !v.is_null()) {
            return Err(bad(c, format!("{k}: the {k}'s label as text (narration.plan lists them), not {v}")));
        }
    }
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
    Ok(Some(Pin { kind, label: label.chars().take(80).collect(), occurrence, offset, word: None }))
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
        "pin": l.pin.as_ref().map(|p| json!({"kind": if p.kind == PinKind::Segment { "segment" } else { "scene" }, "label": p.label, "occurrence": p.occurrence, "offset": p.offset,
            "word": p.word.as_ref().map(|w| json!({"index": w.index, "text": w.text, "lost": w.lost}))})),
        "at": l.at.map(|a| json!({"t": a.t, "extra": a.extra})),
        "signature": n.signature(l),
        "takes": l.takes.iter().map(|t| json!({"id": t.id, "name": t.name, "file": t.file, "active": l.take == Some(t.id), "clean": serde_json::to_value(t.clean).unwrap_or(Value::Null)})).collect::<Vec<_>>(),
        "take": l.take,
        "volume": l.volume.iter().map(|p| json!([p.t, p.db])).collect::<Vec<_>>(),
        "fadeIn": l.fade_in,
        "fadeOut": l.fade_out,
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
        "mix": serde_json::to_value(&n.mix).unwrap_or(Value::Null),
        "effects": serde_json::to_value(&n.effects).unwrap_or(Value::Null),
        "chapters": n.chapters.iter().map(|c| json!({"id": c.id, "t": c.t, "title": c.title})).collect::<Vec<_>>(),
    }))
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.add";
    let text = text_param(C, p)?.ok_or_else(|| bad(C, "text: what the line says"))?;
    let voice = voice_param(C, p)?.flatten();
    let rate = rate_param(C, p)?.flatten();
    let pause = seconds(C, p, "pause", 60.0)?.unwrap_or(DEFAULT_PAUSE);
    let file = file_param(C, p)?.flatten();
    let clean = super::narration_mix::take_clean(C, p)?;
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
        n.lines.insert(at, Line { id, text, voice, rate, pause, pin, ..Default::default() });
        let take = match file {
            Some(f) => Some(super::narration_mix::add_take(n, id, f, None, clean, true).ok_or_else(|| bad(C, "no such line"))?),
            None => None,
        };
        let mut out = json!({"id": id, "index": at + 1});
        if let Some(t) = take {
            out["take"] = json!(t);
        }
        Ok(out)
    })
}

/// `narration.set`: the whole script at once (one undo step): lines matched to the existing ones by `id` keep their
/// takes, envelopes and captions; the rest are new; existing lines not given are removed.
fn set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.set";
    let list = p.get("lines").and_then(Value::as_array).ok_or_else(|| bad(C, "lines: [{id?, text, voice?, rate?, pause?, pin?}] in order"))?;
    if list.len() > MAX_LINES {
        return Err(bad(C, format!("at most {MAX_LINES} lines")));
    }
    let mut parsed = Vec::with_capacity(list.len());
    for (i, v) in list.iter().enumerate() {
        let c = format!("{C} (line {})", i + 1);
        let text = text_param(&c, v)?.ok_or_else(|| bad(&c, "text: what the line says"))?;
        let pin = match v.get("pin") {
            Some(x @ Value::Object(_)) => Some(pin_param(&c, x)?),
            Some(Value::Null) => Some(None),
            None => None,
            Some(_) => return Err(bad(&c, "pin: {segment | scene: label, occurrence?, offset?} or null")),
        };
        parsed.push((v.get("id").and_then(Value::as_u64), text, voice_param(&c, v)?, rate_param(&c, v)?, seconds(&c, v, "pause", 60.0)?, pin));
    }
    edit_narration(s, "Set Narration Script", |n| {
        let mut old: std::collections::HashMap<u64, Line> = n.lines.drain(..).map(|l| (l.id, l)).collect();
        let mut out = Vec::with_capacity(parsed.len());
        let mut kept = 0usize;
        for (id, text, voice, rate, pause, pin) in parsed {
            let mut line = match id.and_then(|i| old.remove(&i)) {
                Some(l) => {
                    kept += 1;
                    l
                }
                None => Line { id: n.alloc(), pause: DEFAULT_PAUSE, ..Default::default() },
            };
            if line.text != text {
                if let Some(pin) = line.pin.as_mut()
                    && let Some(w) = pin.word.as_mut()
                {
                    *w = rebase_anchor(&line.text, &text, w);
                }
                line.text = text;
            }
            if let Some(v) = voice {
                line.voice = v;
            }
            if let Some(r) = rate {
                line.rate = r;
            }
            if let Some(p) = pause {
                line.pause = p;
            }
            if let Some(p) = pin {
                line.pin = p;
            }
            out.push(line);
        }
        let removed = old.len();
        n.captions.edited.retain(|e| e.line.is_none_or(|id| !old.contains_key(&id)));
        n.lines = out;
        Ok(json!({"lines": n.lines.iter().map(|l| l.id).collect::<Vec<_>>(), "kept": kept, "removed": removed}))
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
    let clean = super::narration_mix::take_clean(C, p)?;
    let tempo = match p.get("tempo") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|t| t.is_finite() && (0.5..=MAX_TEMPO).contains(t)).ok_or_else(|| bad(C, "tempo: 0.5 to 2"))?),
    };
    edit_narration(s, "Edit Narration Line", |n| {
        let before = n.line(id).map(|l| n.signature(l)).ok_or_else(|| bad(C, format!("no line {id}")))?;
        let l = n.line_mut(id).ok_or_else(|| bad(C, format!("no line {id}")))?;
        if let Some(t) = text {
            // a word anchor follows its word through the edit (or is marked lost when that word changed)
            let old = std::mem::replace(&mut l.text, t);
            if let Some(w) = l.pin.as_mut().and_then(|p| p.word.as_mut()) {
                *w = rebase_anchor(&old, &l.text, w);
            }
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
        if let Some(None) = file {
            l.take = None;
        }
        if let Some(Some(f)) = file {
            super::narration_mix::add_take(n, id, f, None, clean, true);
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

pub(super) fn placed(n: &Narration, p: &Value) -> (Vec<Span>, Vec<Span>, narration::TimeMap, Vec<narration::Placed>) {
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

/// `anchor`.
fn anchor(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.anchor";
    let id = line_id(C, p)?;
    let span = pin_param(C, p)?;
    let occurrence = p.get("occurrence").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
    let span_occ = p.get("spanOccurrence").and_then(Value::as_u64).map(|o| o.clamp(1, 10_000) as u32);
    let want = p.get("word").cloned().unwrap_or(Value::Null);
    edit_narration(s, "Anchor Line on a Word", |n| {
        let l = n.line_mut(id).ok_or_else(|| bad(C, format!("no line {id}")))?;
        let words: Vec<String> = l.text.split_whitespace().map(str::to_string).collect();
        let word = match &want {
            Value::Null => None,
            Value::Number(k) => {
                let i = k
                    .as_u64()
                    .map(|i| i as usize)
                    .filter(|i| *i < words.len())
                    .ok_or_else(|| bad(C, format!("word: 0 to {}", words.len().saturating_sub(1))))?;
                Some(WordAnchor { index: i, text: words[i].clone(), lost: false })
            }
            Value::String(w) => {
                let key = narration::word_keys(w).join(" ");
                let keys = narration::word_keys(&l.text);
                let i = keys
                    .iter()
                    .enumerate()
                    .filter(|(_, k)| **k == key)
                    .nth(occurrence - 1)
                    .map(|(i, _)| i)
                    .ok_or_else(|| bad(C, format!("the line doesn't say {w:?}")))?;
                Some(WordAnchor { index: i, text: words[i].clone(), lost: false })
            }
            _ => return Err(bad(C, "word: an index, the word's text, or null")),
        };
        let mut pin = match (span, l.pin.clone()) {
            (Some(p), _) => p,
            (None, Some(p)) => p,
            (None, None) if word.is_some() => return Err(bad(C, "give segment or scene: the line isn't pinned")),
            (None, None) => return Ok(json!({"pin": null})),
        };
        if let Some(o) = span_occ {
            pin.occurrence = o;
        }
        pin.word = word;
        l.pin = Some(pin.clone());
        l.at = None;
        Ok(json!({"pin": {"label": pin.label, "occurrence": pin.occurrence, "word": pin.word.map(|w| json!({"index": w.index, "text": w.text}))}}))
    })
}

fn respelling_json(e: &Respelling) -> Value {
    let mut v = json!({"written": e.written, "spoken": e.spoken, "ipa": e.ipa, "kind": if e.kind.is_empty() { "word" } else { e.kind.as_str() }, "case": e.case});
    if let Some(src) = &e.source {
        v["source"] = json!(src);
        v["file"] = json!(e.file);
        v["seconds"] = json!(e.seconds);
    }
    v
}

/// An entry from `narration.lexicon.add`'s parameters (`C` names the command in errors); shared with the app's
/// global list.
pub fn respelling_from(cmd: &str, p: &Value) -> Result<Respelling> {
    let text = |k: &str, max: usize| {
        p.get(k).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(max).collect::<String>())
    };
    let written = text("written", 200).ok_or_else(|| bad(cmd, "written: the word or phrase as written"))?;
    let kind = text("kind", 10).unwrap_or_else(|| "word".into());
    if !["word", "regex", "latex"].contains(&kind.as_str()) {
        return Err(bad(cmd, "kind: word, regex or latex"));
    }
    let source = text("source", 20);
    if source.as_deref().is_some_and(|s| s != "recording") {
        return Err(bad(cmd, "source: \"recording\" (an entry learned from a recording), or none"));
    }
    let seconds = match p.get("seconds") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_f64()
                .filter(|s| s.is_finite() && *s > 0.0 && *s < 60.0)
                .ok_or_else(|| bad(cmd, "seconds: the word's length in the recording, 0 to 60"))?,
        ),
    };
    let entry = Respelling {
        written,
        spoken: text("spoken", 400),
        ipa: text("ipa", 400),
        kind: if kind == "word" { String::new() } else { kind },
        case: bool_or(p, "case", false),
        file: source.as_ref().and(text("file", 2000)),
        seconds: source.as_ref().and(seconds),
        source,
    };
    if entry.spoken.is_none() && entry.ipa.is_none() {
        return Err(bad(cmd, "give spoken (a respelling) or ipa (phonemes)"));
    }
    if entry.source.is_some() && (entry.ipa.is_none() || !entry.kind.is_empty()) {
        return Err(bad(cmd, "an entry from a recording gives ipa, for a word or phrase"));
    }
    Ok(entry)
}

fn lexicon_add(s: &mut Session, p: &Value) -> Result<Value> {
    let entry = respelling_from("narration.lexicon.add", p)?;
    let written = entry.written.clone();
    edit_narration(s, "Add Pronunciation", |n| {
        n.lexicon.retain(|e| e.written != written);
        n.lexicon.push(entry);
        Ok(json!({"lexicon": n.lexicon.iter().map(respelling_json).collect::<Vec<_>>()}))
    })
}

fn lexicon_remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.lexicon.remove";
    let written = p.get("written").and_then(Value::as_str).ok_or_else(|| bad(C, "written"))?.to_string();
    edit_narration(s, "Remove Pronunciation", |n| {
        let before = n.lexicon.len();
        n.lexicon.retain(|e| e.written != written);
        if n.lexicon.len() == before {
            return Err(bad(C, format!("no entry for {written:?}")));
        }
        Ok(json!({"lexicon": n.lexicon.iter().map(respelling_json).collect::<Vec<_>>()}))
    })
}

fn lexicon_list(s: &mut Session, _p: &Value) -> Result<Value> {
    let n = narration_of(&s.doc()?.doc);
    Ok(json!({"lexicon": n.lexicon.iter().map(respelling_json).collect::<Vec<_>>()}))
}

fn music(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.music";
    let lp = p.get("loop").and_then(Value::as_bool);
    let cf = seconds(C, p, "crossfade", 10.0)?;
    let fo = seconds(C, p, "fadeOut", 30.0)?;
    edit_narration(s, "Music Bed", |n| {
        if let Some(v) = lp {
            n.music.r#loop = v;
        }
        if let Some(v) = cf {
            n.music.crossfade = v;
        }
        if let Some(v) = fo {
            n.music.fade_out = v;
        }
        Ok(json!({"music": serde_json::to_value(n.music).unwrap_or(Value::Null)}))
    })
}

/// A number in `range` under `key` (none when absent).
fn ranged(c: &str, p: &Value, key: &str, range: std::ops::RangeInclusive<f64>) -> Result<Option<f64>> {
    match p.get(key).and_then(Value::as_f64) {
        None => Ok(None),
        Some(v) if range.contains(&v) => Ok(Some(v)),
        Some(_) => Err(bad(c, format!("{key}: {} to {}", range.start(), range.end()))),
    }
}

fn caption_style(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.caption.style";
    let color = |k: &str| -> Result<Option<String>> {
        match p.get(k).and_then(Value::as_str) {
            None => Ok(None),
            Some(c) if c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit()) => Ok(Some(c.to_lowercase())),
            Some(c) => Err(bad(C, format!("{k}: #rrggbb, not {c:?}"))),
        }
    };
    let mode = p.get("mode").and_then(Value::as_str).map(|m| Mode::parse(m).ok_or_else(|| bad(C, "mode: popOn, rollUp or paintOn"))).transpose()?;
    let placement = p
        .get("placement")
        .and_then(Value::as_str)
        .map(|m| Placement::parse(m).ok_or_else(|| bad(C, "placement: lowerThird or subtitle")))
        .transpose()?;
    let highlight = match p.get("highlight").and_then(Value::as_str) {
        None => None,
        Some("word") => Some(Highlight::Word),
        Some("none") => Some(Highlight::None),
        Some(_) => return Err(bad(C, "highlight: none or word")),
    };
    let size = ranged(C, p, "size", 0.015..=0.12)?;
    let position = ranged(C, p, "position", 0.05..=0.98)?;
    let max_cps = ranged(C, p, "maxCps", 5.0..=40.0)?;
    let language = match p.get("language").and_then(Value::as_str).map(str::trim) {
        None => None,
        Some(l) if (2..=3).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphabetic()) => Some(l.to_lowercase()),
        Some(l) => return Err(bad(C, format!("language: a two-letter code such as en or de, not {l:?}"))),
    };
    let (c1, c2, c3) = (color("color")?, color("plateColor")?, color("highlightColor")?);
    let font = match p.get("font") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(f)) => Some(Some(f.chars().take(100).collect::<String>())),
        Some(_) => return Err(bad(C, "font: a family name or null")),
    };
    let plate = p.get("plate").and_then(Value::as_bool);
    edit_narration(s, "Caption Style", |n| {
        let st = &mut n.captions.style;
        if let Some(v) = mode {
            st.mode = v;
        }
        if let Some(v) = placement {
            st.placement = v;
        }
        if let Some(v) = highlight {
            st.highlight = v;
        }
        if let Some(v) = size {
            st.size = v;
        }
        if let Some(v) = position {
            st.position = v;
        }
        if let Some(v) = max_cps {
            st.max_cps = v;
        }
        if let Some(v) = plate {
            st.plate = v;
        }
        if let Some(v) = font {
            st.font = v;
        }
        if let Some(v) = c1 {
            st.color = v;
        }
        if let Some(v) = c2 {
            st.plate_color = v;
        }
        if let Some(v) = c3 {
            st.highlight_color = v;
        }
        if let Some(l) = language {
            n.captions.language = if l == "en" { String::new() } else { l };
        }
        Ok(
            json!({"style": serde_json::to_value(&n.captions.style).unwrap_or(Value::Null), "language": if n.captions.language.is_empty() { "en" } else { n.captions.language.as_str() }}),
        )
    })
}

/// The line a caption command names: (panel line id, script line's text; the app fills `scriptText` in).
fn caption_source(c: &str, p: &Value) -> Result<(Option<u64>, Option<String>)> {
    match (p.get("line").and_then(Value::as_u64), p.get("scriptText").and_then(Value::as_str)) {
        (Some(id), _) => Ok((Some(id), None)),
        (None, Some(t)) => Ok((None, Some(t.to_string()))),
        _ => Err(bad(c, "line: a line's id, or script: a script line's number (the app fills in its text)")),
    }
}

/// The line's cues now (output seconds; the app fills in `current` and the line's start `origin`).
fn current_cues(c: &str, p: &Value) -> Result<(Vec<Cue>, f64)> {
    let cues: Vec<Cue> = serde_json::from_value(p.get("current").cloned().unwrap_or(Value::Null))
        .map_err(|_| bad(c, "current: the line's cues (the app fills them in)"))?;
    let origin =
        p.get("origin").and_then(Value::as_f64).filter(|o| o.is_finite()).ok_or_else(|| bad(c, "origin: the line's start (the app fills it in)"))?;
    Ok((cues, origin))
}

/// Keep `cues` (output seconds) as the line's hand-edited captions, relative to its start.
fn keep_cues(n: &mut Narration, line: Option<u64>, script: Option<String>, cues: &[Cue], origin: f64) -> Value {
    let rel: Vec<Cue> = cues
        .iter()
        .map(|c| Cue {
            start: c.start - origin,
            end: c.end - origin,
            text: c.text.clone(),
            words: c.words.iter().map(|w| caps::Word { text: w.text.clone(), start: w.start - origin, end: w.end - origin }).collect(),
        })
        .collect();
    n.captions.edited.retain(|e| !((line.is_some() && e.line == line) || (script.is_some() && e.script == script)));
    n.captions.edited.push(Edited { line, script, cues: rel });
    json!({"cues": cues.iter().map(|c| json!({"start": c.start, "end": c.end, "text": c.text})).collect::<Vec<_>>()})
}

fn cue_index(c: &str, p: &Value, n: usize) -> Result<usize> {
    p.get("cue").and_then(Value::as_u64).map(|i| i as usize).filter(|i| *i < n).ok_or_else(|| bad(c, format!("cue: 0 to {}", n.saturating_sub(1))))
}

fn caption_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.caption.edit";
    let (line, script) = caption_source(C, p)?;
    let (mut cues, origin) = current_cues(C, p)?;
    let i = cue_index(C, p, cues.len())?;
    let text = p.get("text").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(200).collect::<String>());
    let (start, end) =
        (p.get("start").and_then(Value::as_f64).filter(|x| x.is_finite()), p.get("end").and_then(Value::as_f64).filter(|x| x.is_finite()));
    let lo = if i > 0 { cues[i - 1].end + caps::GAP } else { f64::NEG_INFINITY };
    let hi = cues.get(i + 1).map_or(f64::INFINITY, |n| n.start - caps::GAP);
    let c = &mut cues[i];
    if let Some(t) = text {
        if t.split_whitespace().count() != c.words.len() {
            c.words.clear();
        }
        c.text = t;
    }
    if let Some(a) = start {
        c.start = a.max(lo).min(c.end - 0.1);
    }
    if let Some(b) = end {
        c.end = b.min(hi).max(c.start + 0.1);
    }
    edit_narration(s, "Edit Caption", |n| Ok(keep_cues(n, line, script, &cues, origin)))
}

fn caption_split(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.caption.split";
    let (line, script) = caption_source(C, p)?;
    let (mut cues, origin) = current_cues(C, p)?;
    let i = cue_index(C, p, cues.len())?;
    let at = p.get("at").and_then(Value::as_u64).map(|a| a as usize).ok_or_else(|| bad(C, "at: the 1-based word the second part starts with"))?;
    let (a, b) = caps::split(&cues[i], at.saturating_sub(1), caps::MAX_LINE).ok_or_else(|| bad(C, "at: a word inside the cue, not its first"))?;
    cues.splice(i..=i, [a, b]);
    edit_narration(s, "Split Caption", |n| Ok(keep_cues(n, line, script, &cues, origin)))
}

fn caption_merge(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.caption.merge";
    let (line, script) = caption_source(C, p)?;
    let (mut cues, origin) = current_cues(C, p)?;
    let i = cue_index(C, p, cues.len().saturating_sub(1))?;
    let m = caps::merge(&cues[i], &cues[i + 1], caps::MAX_LINE);
    cues.splice(i..=i + 1, [m]);
    edit_narration(s, "Merge Captions", |n| Ok(keep_cues(n, line, script, &cues, origin)))
}

fn caption_reflow(s: &mut Session, p: &Value) -> Result<Value> {
    let line = p.get("line").and_then(Value::as_u64);
    let script = p.get("scriptText").and_then(Value::as_str).map(str::to_string);
    edit_narration(s, "Re-flow Captions", |n| {
        let before = n.captions.edited.len();
        if line.is_none() && script.is_none() {
            n.captions.edited.clear();
        } else {
            n.captions.edited.retain(|e| !((line.is_some() && e.line == line) || (script.is_some() && e.script == script)));
        }
        Ok(json!({"reflowed": before - n.captions.edited.len()}))
    })
}
