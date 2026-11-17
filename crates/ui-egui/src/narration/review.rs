//! What an agent (or a careful author) needs to write narration that fits the animation, and to check it:
//!
//! - `narration.plan`: the animation's scenes and segments in output time with each one's room in words at a speaking
//!   rate, what is pinned there already, and the lines' lengths — read first, then write to fit;
//! - `narration.review`: everything that would make the result sound amateur, as a list of issues with what to do:
//!   lines not made, lines running past their segment, two voices at once, rates outside a calm range, lost pins
//!   and anchors, captions read too fast, long stretches of silence, a bed too loud for speech, the mix off its
//!   loudness target.

use serde_json::{Value, json};
use splinx_audio::mix::Track;

use super::assemble::{Assembly, Source, Status};
use crate::SplinxApp;

/// The calm range of speaking rates for explainers (words a minute).
pub const CALM: (f64, f64) = (135.0, 190.0);
/// Silence longer than this between narration lines (seconds) is flagged (when the animation keeps going).
pub const LONG_SILENCE: f64 = 6.0;

fn words(t: &str) -> usize {
    t.split_whitespace().count()
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// `narration.plan`.
pub fn plan(app: &SplinxApp, p: &Value) -> Result<Value, String> {
    let asm: &Assembly = &app.narration.asm;
    if asm.segments_out.is_empty() {
        return Err("no animation: run the script in the Script panel first (its segments are what narration fits)".into());
    }
    let wpm = p.get("wpm").and_then(Value::as_f64).filter(|w| (80.0..=260.0).contains(w)).unwrap_or(165.0);
    let pinned = |kind: splinx_doc::narration::PinKind, i: usize| -> Vec<u64> {
        asm.clips.iter().filter(|c| c.pin == Some((kind, i))).filter_map(|c| if let Source::Line(id) = c.source { Some(id) } else { None }).collect()
    };
    let script_vo = |a: f64, b: f64| {
        asm.clips.iter().any(|c| matches!(c.source, Source::Script(_)) && c.track == Track::Narration && c.start < b - 1e-6 && c.end > a + 1e-6)
    };
    let segments: Vec<Value> = asm
        .segments_out
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let secs = (s.end - s.start - s.held).max(0.0);
            json!({
                "index": i + 1, "label": s.label, "start": r2(s.start), "end": r2(s.end), "seconds": r2(secs), "held": r2(s.held),
                "words": (secs * wpm / 60.0).floor(), "pinned": pinned(splinx_doc::narration::PinKind::Segment, i),
                "scriptVoiceover": script_vo(s.start, s.end),
            })
        })
        .collect();
    let scenes: Vec<Value> = asm
        .scenes_out
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({"index": i + 1, "label": s.label, "start": r2(s.start), "end": r2(s.end), "seconds": r2(s.end - s.start),
                   "words": ((s.end - s.start) * wpm / 60.0).floor(), "pinned": pinned(splinx_doc::narration::PinKind::Scene, i)})
        })
        .collect();
    let lines: Vec<Value> = asm
        .clips
        .iter()
        .filter(|c| c.track == Track::Narration)
        .map(|c| {
            json!({"source": super::source_json(c.source), "text": c.text, "words": c.text.as_deref().map_or(0, words), "start": r2(c.start), "end": r2(c.end),
                   "measured": c.measured, "pinned": c.pin.map(|(_, i)| i + 1)})
        })
        .collect();
    Ok(json!({
        "wpm": wpm,
        "animation": r2(asm.anim_length), "length": r2(asm.length), "held": r2(asm.map.total()),
        "scenes": scenes, "segments": segments, "lines": lines,
        "narrator": {"voice": asm.narration.voice, "rate": asm.narration.rate},
        "advice": "Write for each segment no more words than `words` (the room at this rate; aim for 80–90 % so lines breathe). Pin each line to the segment it explains (narration.set lines[].pin); a line longer than its segment makes the animation hold its last frame (fine in moderation). Read narration.review after the lines are made.",
    }))
}

/// `narration.review`.
pub fn review(app: &SplinxApp) -> Value {
    let asm = &app.narration.asm;
    let mut issues: Vec<Value> = Vec::new();
    let mut add = |kind: &str, at: Option<Value>, what: String, fix: &str| {
        issues.push(json!({"kind": kind, "source": at, "what": what, "fix": fix}));
    };
    let spoken: Vec<_> = asm.spoken();
    let making = spoken.iter().filter(|c| matches!(c.status, Status::Making | Status::Stale)).count();
    if making > 0 {
        add(
            "making",
            None,
            format!("{making} line(s) aren't made yet: their lengths are estimates"),
            "wait a moment (narration.status making → 0), then review again",
        );
    }
    for c in &spoken {
        let src = Some(super::source_json(c.source));
        if let Status::Failed(e) = &c.status {
            add(
                "failed",
                src.clone(),
                format!("its sound couldn't be made: {e}"),
                "check the voice name (narration.voices) and try narration.generate",
            );
        }
        if c.overflow > 0.05 {
            add(
                "overflow",
                src.clone(),
                format!("runs {:.1} s past the end of its segment", c.overflow),
                "tighten the line (fewer words), pin it to a longer segment, or narration.fit {how: extend} (the animation holds) / {how: speed}",
            );
        }
        if c.lost {
            add(
                "lost pin",
                src.clone(),
                "its segment is gone from the animation".into(),
                "pin it again (narration.pin) to a segment the script has now",
            );
        }
        if let Some((_, true)) = c.anchor {
            add("lost anchor", src.clone(), "the word it was cued on was edited away".into(), "anchor it on a word again (narration.anchor)");
        }
        let w = c.text.as_deref().map_or(0, words);
        let secs = c.end - c.start;
        if c.measured && w >= 5 && secs > 0.0 {
            let wpm = w as f64 * 60.0 / secs;
            if wpm > CALM.1 {
                add(
                    "fast",
                    src.clone(),
                    format!("{wpm:.0} words a minute: hurried for an explainer"),
                    "cut words, or lower the line's rate (narration.edit rate)",
                );
            } else if wpm < CALM.0 && c.tempo <= 1.0 {
                add(
                    "slow",
                    src.clone(),
                    format!("{wpm:.0} words a minute: it may drag"),
                    "raise the rate a little, or let the line say a little more",
                );
            }
        }
    }
    // two voices at once
    for (i, a) in spoken.iter().enumerate() {
        for b in spoken.iter().skip(i + 1) {
            let o = a.end.min(b.end) - a.start.max(b.start);
            if o > 0.15 {
                add(
                    "overlap",
                    Some(json!([super::source_json(a.source), super::source_json(b.source)])),
                    format!("two lines speak at once for {o:.1} s"),
                    "pin the later line to the next segment, or tighten the earlier one",
                );
            }
        }
    }
    // long silences while the animation runs
    let mut prev_end = 0.0f64;
    for c in &spoken {
        if c.start - prev_end > LONG_SILENCE {
            add(
                "silence",
                Some(super::source_json(c.source)),
                format!("{:.1} s without narration before this line (from {:.1} s)", c.start - prev_end, prev_end),
                "fine for a visual moment; otherwise add a short line there, or let music and effects carry it",
            );
        }
        prev_end = prev_end.max(c.end);
    }
    // captions
    let fast = asm.cues.iter().filter(|q| q.cue.cps() > asm.narration.captions.style.max_cps).count();
    if fast > 0 {
        add(
            "captions",
            None,
            format!("{fast} caption cue(s) read faster than {:.0} characters a second", asm.narration.captions.style.max_cps),
            "shorten those lines, or split/retime the cues (narration.caption.split, .edit)",
        );
    }
    // the bed against the voice
    let t = &asm.narration.tracks;
    let (voice, music) = (t.get("narration").unwrap_or_default(), t.get("music").unwrap_or_default());
    let has_music = asm.clips.iter().any(|c| c.track == Track::Music);
    if has_music && !music.mute && voice.db - music.db < 10.0 {
        add(
            "music",
            None,
            format!("the music track is only {:.0} dB under the voice", voice.db - music.db),
            "put the music 12–20 dB under the voice (narration.track music db), and keep ducking on (narration.mix)",
        );
    }
    if has_music && !asm.narration.mix.duck.on {
        add("ducking", None, "ducking is off: the bed stays as loud under speech".into(), "turn it on (narration.mix {duck: {on: true}})");
    }
    // loudness
    let mix = &asm.narration.mix;
    let a = &app.narration.audio;
    if let Some(l) = a.mix_loudness.filter(|l| l.integrated.is_finite()) {
        let at = l.integrated + a.master_db;
        if (at - mix.target).abs() > 1.0 {
            add(
                "loudness",
                None,
                format!("the mix is at {at:.1} LUFS, the target {:.0}", mix.target),
                "it is brought to the target as the mix is measured; if this stays, check the music and effects levels",
            );
        }
    }
    // holds
    if asm.length > 0.0 && asm.map.total() / asm.length > 0.3 {
        add(
            "holds",
            None,
            format!("the animation stands still for {:.0} % of the video while narration catches up", 100.0 * asm.map.total() / asm.length),
            "tighten the longest lines, or give the animation more time where they speak",
        );
    }
    let ok = issues.iter().all(|i| matches!(i["kind"].as_str(), Some("silence")));
    json!({
        "ok": ok,
        "issues": issues,
        "summary": {
            "lines": spoken.len(), "length": r2(asm.length), "held": r2(asm.map.total()),
            "loudness": a.mix_loudness.filter(|l| l.integrated.is_finite()).map(|l| r2(l.integrated + a.master_db)), "target": mix.target,
            "captionCues": asm.cues.len(),
        },
    })
}
