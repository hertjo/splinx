//! Window › Narration: the narration script's commands, their undo steps, and the timing they compute.

use serde_json::{Value, json};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 960, "height": 540})).unwrap();
    s
}

fn ids(s: &mut Session) -> Vec<u64> {
    s.execute("narration.list", &json!({})).unwrap()["lines"].as_array().unwrap().iter().map(|l| l["id"].as_u64().unwrap()).collect()
}

/// A timeline of three segments: intro 0–3 s, spread 3–6 s, end 6–8 s.
fn timeline() -> Value {
    json!({
        "segments": [{"label": "intro", "start": 0, "end": 3}, {"label": "spread", "start": 3, "end": 6}, {"label": "end", "start": 6, "end": 8}],
        "scenes": [{"label": "one", "start": 0, "end": 6}, {"label": "two", "start": 6, "end": 8}],
    })
}

fn with(mut base: Value, extra: Value) -> Value {
    for (k, v) in extra.as_object().unwrap() {
        base[k] = v.clone();
    }
    base
}

#[test]
fn lines_are_added_edited_reordered_and_removed_with_undo() {
    let mut s = session();
    assert!(s.doc().unwrap().doc.narration.is_none());
    let a = s.execute("narration.add", &json!({"text": "First line."})).unwrap()["id"].as_u64().unwrap();
    let c = s.execute("narration.add", &json!({"text": "Third line."})).unwrap()["id"].as_u64().unwrap();
    let b = s.execute("narration.add", &json!({"text": "Second line.", "after": a, "voice": "bm_george", "rate": 150})).unwrap();
    assert_eq!(b["index"], 2);
    let b = b["id"].as_u64().unwrap();
    assert_eq!(ids(&mut s), [a, b, c]);
    let l = s.execute("narration.list", &json!({})).unwrap();
    assert_eq!(l["lines"][1]["voice"], "bm_george");
    assert_eq!(l["lines"][1]["signature"], "bm_george|150|Second line.");
    // a new text makes the sound stale; a pause doesn't
    assert_eq!(s.execute("narration.edit", &json!({"id": b, "text": "The second line."})).unwrap()["stale"], true);
    assert_eq!(s.execute("narration.edit", &json!({"id": b, "pause": 1.2})).unwrap()["stale"], false);
    assert_eq!(s.execute("narration.edit", &json!({"id": b, "voice": null})).unwrap()["stale"], true);
    // reorder: the third first
    assert_eq!(s.execute("narration.move", &json!({"id": c, "to": 0})).unwrap()["order"], json!([c, a, b]));
    s.execute("narration.remove", &json!({"ids": [a]})).unwrap();
    assert_eq!(ids(&mut s), [c, b]);
    // each was one undo step
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(ids(&mut s), [c, a, b]);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(ids(&mut s), [a, b, c]);
    for _ in 0..4 {
        s.execute("edit.undo", &json!({})).unwrap();
    }
    assert_eq!(ids(&mut s), [a, c]);
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(ids(&mut s), [a, b, c]);
    // a new id after an undo never reuses one in the document
    let d = s.execute("narration.add", &json!({"text": "Fourth."})).unwrap()["id"].as_u64().unwrap();
    assert!(![a, b, c].contains(&d));
}

#[test]
fn bad_params_are_refused() {
    let mut s = session();
    for (c, p) in [
        ("narration.add", json!({})),
        ("narration.add", json!({"text": "  "})),
        ("narration.add", json!({"text": "x", "rate": 9})),
        ("narration.add", json!({"text": "x", "voice": "a;rm -rf"})),
        ("narration.add", json!({"text": "x", "after": 99})),
        ("narration.edit", json!({"id": 99, "text": "x"})),
        ("narration.edit", json!({"id": 1, "tempo": 3})),
        ("narration.move", json!({"id": 5})),
        ("narration.hold", json!({"segment": "x", "seconds": -1})),
        ("narration.track", json!({"track": "voice", "db": 0})),
        ("narration.track", json!({"track": "music", "db": 40})),
        ("narration.fit", json!({"id": 1, "how": "shrink"})),
    ] {
        assert!(s.execute(c, &p).is_err(), "{c} {p}");
    }
    assert!(s.doc().unwrap().doc.narration.is_none(), "refusals change nothing");
}

#[test]
fn a_pinned_line_overflows_and_is_fitted_either_way() {
    let mut s = session();
    let id = s.execute("narration.add", &json!({"text": "This line runs long.", "pin": {"segment": "spread"}})).unwrap()["id"].as_u64().unwrap();
    let lengths = json!({"lengths": {id.to_string(): 4.5}});
    let l = s.execute("narration.layout", &with(timeline(), lengths.clone())).unwrap();
    assert_eq!(l["lines"][0]["start"], 3.0);
    assert_eq!(l["lines"][0]["overflow"], 1.5);
    // extend the segment: its last frame holds 1.5 s; the next segment starts 1.5 s later
    let r = s.execute("narration.fit", &with(with(timeline(), lengths.clone()), json!({"id": id, "how": "extend"}))).unwrap();
    assert_eq!(r["hold"]["segment"], "spread");
    let l = s.execute("narration.layout", &with(timeline(), lengths.clone())).unwrap();
    assert_eq!(l["lines"][0]["overflow"], 0.0);
    assert_eq!(l["held"], 1.5);
    s.execute("edit.undo", &json!({})).unwrap();
    // or speed it up: 4.5 s into 3 s is 1.5×
    let r = s.execute("narration.fit", &with(with(timeline(), lengths.clone()), json!({"id": id, "how": "speed"}))).unwrap();
    assert_eq!(r["tempo"], 1.5);
    let l = s.execute("narration.layout", &with(timeline(), lengths.clone())).unwrap();
    assert_eq!(l["lines"][0]["overflow"], 0.0);
    // more than twice as fast is refused
    s.execute("edit.undo", &json!({})).unwrap();
    let long = json!({"lengths": {id.to_string(): 7.0}});
    assert!(s.execute("narration.fit", &with(with(timeline(), long), json!({"id": id, "how": "speed"}))).is_err());
}

#[test]
fn dragging_a_pinned_line_ripples_its_segment() {
    let mut s = session();
    let a = s.execute("narration.add", &json!({"text": "During the spread.", "pin": {"segment": "spread"}})).unwrap()["id"].as_u64().unwrap();
    let b = s.execute("narration.add", &json!({"text": "At the end.", "pin": {"segment": "end"}})).unwrap()["id"].as_u64().unwrap();
    let c = s.execute("narration.add", &json!({"text": "Placed."})).unwrap()["id"].as_u64().unwrap();
    s.execute("narration.retime", &with(timeline(), json!({"id": c, "start": 7.0}))).unwrap();
    // drag the spread line 2 s later: the intro's last frame holds 2 s, spread and everything after follow
    let r = s.execute("narration.retime", &with(timeline(), json!({"id": a, "start": 5.0}))).unwrap();
    assert_eq!(r["start"], 5.0);
    assert_eq!(r["holds"], json!([{"segment": "intro", "occurrence": 1, "seconds": 2.0}]));
    let l = s.execute("narration.layout", &timeline()).unwrap();
    let start = |id: u64| l["lines"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["start"].as_f64().unwrap();
    assert_eq!(start(b), 8.0, "the end segment moved 2 s");
    assert_eq!(start(c), 9.0, "and so did the line placed after the hold");
    // dragging back past where it was recorded stops there (holds can't be negative)
    s.execute("narration.retime", &with(timeline(), json!({"id": a, "start": 1.0}))).unwrap();
    let l = s.execute("narration.layout", &timeline()).unwrap();
    assert_eq!(l["held"], 0.0);
    // slip: only the offset in its segment changes
    s.execute("narration.retime", &with(timeline(), json!({"id": a, "start": 4.0, "slip": true}))).unwrap();
    let l = s.execute("narration.list", &json!({})).unwrap();
    assert_eq!(l["lines"][0]["pin"]["offset"], 1.0);
    assert_eq!(s.execute("narration.layout", &timeline()).unwrap()["held"], 0.0);
    // one undo step per drag
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.execute("narration.layout", &timeline()).unwrap()["held"], 2.0);
}

#[test]
fn pins_tracks_and_the_narrator_are_saved_with_the_document() {
    let mut s = session();
    let id = s.execute("narration.add", &json!({"text": "Pinned to a scene."})).unwrap()["id"].as_u64().unwrap();
    s.execute("narration.pin", &json!({"id": id, "scene": "two", "offset": 0.25})).unwrap();
    s.execute("narration.narrator", &json!({"voice": "af_heart", "rate": 150})).unwrap();
    s.execute("narration.track", &json!({"track": "music", "db": -12, "mute": false})).unwrap();
    s.execute("narration.hold", &json!({"segment": "intro", "seconds": 0.5})).unwrap();
    let l = s.execute("narration.layout", &timeline()).unwrap();
    assert_eq!(l["lines"][0]["start"], 6.75, "scene two starts at 6, after the intro's 0.5 s hold");
    // saved and opened again: all there
    let doc = s.doc().unwrap().doc.clone();
    let bytes = splinx_format::save(&doc, false);
    let back = splinx_format::load(&bytes).unwrap();
    assert_eq!(back.narration, doc.narration);
    let n = back.narration.unwrap();
    assert_eq!((n.voice.as_deref(), n.rate, n.tracks.music.db), (Some("af_heart"), Some(150.0), -12.0));
    // unpinned again: it flows
    s.execute("narration.pin", &json!({"id": id})).unwrap();
    assert_eq!(s.execute("narration.layout", &timeline()).unwrap()["lines"][0]["start"], 0.0);
}

#[test]
fn anchors_follow_their_word_through_edits() {
    let mut s = session();
    let id = s.execute("narration.add", &json!({"text": "Then the curve appears on lambda.", "pin": {"segment": "spread"}})).unwrap()["id"]
        .as_u64()
        .unwrap();
    let r = s.execute("narration.anchor", &json!({"id": id, "word": "lambda"})).unwrap();
    assert_eq!(r["pin"]["word"], json!({"index": 5, "text": "lambda."}));
    // an edit to other words: the anchor finds its word again
    s.execute("narration.edit", &json!({"id": id, "text": "And now the steep curve appears on lambda."})).unwrap();
    let l = s.execute("narration.list", &json!({})).unwrap();
    assert_eq!(l["lines"][0]["pin"]["word"], json!({"index": 7, "text": "lambda.", "lost": false}));
    // the word itself changed: marked lost
    s.execute("narration.edit", &json!({"id": id, "text": "And now the steep curve appears on mu."})).unwrap();
    assert_eq!(s.execute("narration.list", &json!({})).unwrap()["lines"][0]["pin"]["word"]["lost"], true);
    // by index, on another segment; refusals
    s.execute("narration.anchor", &json!({"id": id, "word": 4, "segment": "end"})).unwrap();
    let l = s.execute("narration.list", &json!({})).unwrap();
    assert_eq!((l["lines"][0]["pin"]["label"].as_str(), l["lines"][0]["pin"]["word"]["text"].as_str()), (Some("end"), Some("curve")));
    assert!(s.execute("narration.anchor", &json!({"id": id, "word": "gamma"})).is_err());
    assert!(s.execute("narration.anchor", &json!({"id": id, "word": 99})).is_err());
    let free = s.execute("narration.add", &json!({"text": "Not pinned."})).unwrap()["id"].as_u64().unwrap();
    assert!(s.execute("narration.anchor", &json!({"id": free, "word": "pinned"})).is_err(), "needs a segment");
    s.execute("narration.anchor", &json!({"id": id, "word": null})).unwrap();
    assert!(s.execute("narration.list", &json!({})).unwrap()["lines"][0]["pin"]["word"].is_null());
    // undo brings the anchor back
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.execute("narration.list", &json!({})).unwrap()["lines"][0]["pin"]["word"]["text"], "curve");
}

#[test]
fn a_pronunciation_learned_from_a_recording_keeps_where_it_came_from() {
    let mut s = session();
    let r = s
        .execute(
            "narration.lexicon.add",
            &json!({"written": "LLaMA", "ipa": "lˈɑːmə", "source": "recording", "file": "takes/llama.wav", "seconds": 0.42}),
        )
        .unwrap();
    let e = &r["lexicon"][0];
    assert_eq!((e["source"].as_str(), e["file"].as_str(), e["seconds"].as_f64()), (Some("recording"), Some("takes/llama.wav"), Some(0.42)));
    // a plain entry shows no recording fields; file and seconds without a source are not kept
    let r = s.execute("narration.lexicon.add", &json!({"written": "GPT", "spoken": "G P T", "file": "x.wav", "seconds": 1.0})).unwrap();
    let gpt = r["lexicon"].as_array().unwrap().iter().find(|e| e["written"] == "GPT").unwrap();
    assert!(gpt.get("source").is_none() && gpt.get("file").is_none());
    for bad in [
        json!({"written": "x", "ipa": "ɛks", "source": "dictionary"}),
        json!({"written": "x", "spoken": "ex", "source": "recording"}),
        json!({"written": "x", "ipa": "ɛks", "source": "recording", "seconds": -1}),
        json!({"written": "v(\\d+)", "ipa": "ɛks", "source": "recording", "kind": "regex"}),
    ] {
        assert!(s.execute("narration.lexicon.add", &bad).is_err(), "{bad}");
    }
    let doc = s.doc().unwrap().doc.clone();
    let back = splinx_format::load(&splinx_format::save(&doc, false)).unwrap();
    let kept = &back.narration.as_ref().unwrap().lexicon[0];
    assert_eq!((kept.source.as_deref(), kept.file.as_deref(), kept.seconds), (Some("recording"), Some("takes/llama.wav"), Some(0.42)));
}

#[test]
fn pronunciations_music_and_caption_style_are_kept() {
    let mut s = session();
    s.execute("narration.lexicon.add", &json!({"written": "DDPM", "spoken": "D D P M"})).unwrap();
    s.execute("narration.lexicon.add", &json!({"written": "Kokoro", "ipa": "kˈOkəɹO"})).unwrap();
    let r = s.execute("narration.lexicon.add", &json!({"written": "DDPM", "spoken": "dee dee pee em"})).unwrap();
    assert_eq!(r["lexicon"].as_array().unwrap().len(), 2, "the same written text is replaced");
    assert!(s.execute("narration.lexicon.add", &json!({"written": "x"})).is_err(), "needs spoken or ipa");
    assert!(s.execute("narration.lexicon.add", &json!({"written": "x", "spoken": "y", "kind": "magic"})).is_err());
    s.execute("narration.lexicon.remove", &json!({"written": "Kokoro"})).unwrap();
    assert_eq!(s.execute("narration.lexicon.list", &json!({})).unwrap()["lexicon"][0]["spoken"], "dee dee pee em");
    let m = s.execute("narration.music", &json!({"loop": false, "fadeOut": 4.5})).unwrap();
    assert_eq!((m["music"]["loop"].as_bool(), m["music"]["fadeOut"].as_f64()), (Some(false), Some(4.5)));
    let st = s.execute("narration.caption.style", &json!({"mode": "rollUp", "placement": "subtitle", "highlight": "word", "maxCps": 15})).unwrap();
    assert_eq!(
        (st["style"]["mode"].as_str(), st["style"]["placement"].as_str(), st["style"]["highlight"].as_str()),
        (Some("rollUp"), Some("subtitle"), Some("word"))
    );
    for bad in [json!({"mode": "karaoke"}), json!({"size": 1.0}), json!({"color": "red"}), json!({"highlight": "line"})] {
        assert!(s.execute("narration.caption.style", &bad).is_err(), "{bad}");
    }
    let doc = s.doc().unwrap().doc.clone();
    let back = splinx_format::load(&splinx_format::save(&doc, false)).unwrap();
    assert_eq!(back.narration, doc.narration, "saved with the document");
}

#[test]
fn captions_are_edited_split_merged_and_reflowed() {
    let mut s = session();
    let id = s.execute("narration.add", &json!({"text": "The solution is Gaussian: the mean shrinks."})).unwrap()["id"].as_u64().unwrap();
    // the app fills in the line's cues now and its start
    let cues = json!([{"start": 2.0, "end": 4.0, "text": "The solution is Gaussian:\nthe mean shrinks.", "words": [
        {"text": "The", "start": 2.0, "end": 2.1}, {"text": "solution", "start": 2.2, "end": 2.6}, {"text": "is", "start": 2.7, "end": 2.8},
        {"text": "Gaussian:", "start": 2.9, "end": 3.3}, {"text": "the", "start": 3.4, "end": 3.5}, {"text": "mean", "start": 3.55, "end": 3.7},
        {"text": "shrinks.", "start": 3.75, "end": 4.0}]}]);
    let ctx = |extra: Value| with(json!({"line": id, "current": cues.clone(), "origin": 2.0}), extra);
    let r = s.execute("narration.caption.split", &ctx(json!({"cue": 0, "at": 5}))).unwrap();
    assert_eq!(r["cues"][0]["text"], "The solution is Gaussian:");
    assert_eq!(r["cues"][1]["start"], 3.4, "the second part starts with its first word");
    let n = s.doc().unwrap().doc.narration.clone().unwrap();
    let e = n.captions.edits(Some(id), None).unwrap();
    assert_eq!(e.cues.len(), 2);
    assert!((e.cues[1].start - 1.4).abs() < 1e-9, "kept relative to the line's start");
    // edit text and times (clamped not to overlap), merge, reflow
    let two = serde_json::to_value(
        e.cues.iter().map(|c| splinx_doc::captions::Cue { start: c.start + 2.0, end: c.end + 2.0, ..c.clone() }).collect::<Vec<_>>(),
    )
    .unwrap();
    let ctx2 = |extra: Value| with(json!({"line": id, "current": two.clone(), "origin": 2.0}), extra);
    let r = s.execute("narration.caption.edit", &ctx2(json!({"cue": 0, "text": "The answer is Gaussian:", "end": 9.0}))).unwrap();
    assert_eq!(r["cues"][0]["text"], "The answer is Gaussian:");
    assert!(r["cues"][0]["end"].as_f64().unwrap() < 3.4, "never over the next cue");
    let r = s.execute("narration.caption.merge", &ctx2(json!({"cue": 0}))).unwrap();
    assert_eq!(r["cues"].as_array().unwrap().len(), 1);
    assert!(s.execute("narration.caption.merge", &ctx(json!({"cue": 0}))).is_err(), "nothing after the last cue");
    assert!(s.execute("narration.caption.split", &ctx(json!({"cue": 0, "at": 1}))).is_err(), "not at the first word");
    assert_eq!(s.execute("narration.caption.reflow", &json!({"line": id})).unwrap()["reflowed"], 1);
    assert!(s.doc().unwrap().doc.narration.as_ref().is_none_or(|n| n.captions.edited.is_empty()));
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().doc.narration.as_ref().unwrap().captions.edited.len(), 1, "undo brings the edits back");
}

#[test]
fn takes_are_kept_switched_cleaned_and_removed() {
    let mut s = session();
    let id = s.execute("narration.add", &json!({"text": "My own voice."})).unwrap()["id"].as_u64().unwrap();
    let a = s.execute("narration.take.add", &json!({"id": id, "file": "takes/one.wav"})).unwrap()["take"].as_u64().unwrap();
    let b = s.execute("narration.take.add", &json!({"id": id, "file": "takes/two.wav", "name": "Calmer"})).unwrap()["take"].as_u64().unwrap();
    let l = &s.execute("narration.list", &json!({})).unwrap()["lines"][0];
    assert_eq!(l["take"], b, "the newest take is heard");
    assert_eq!((l["takes"][0]["name"].as_str(), l["takes"][1]["name"].as_str()), (Some("Take 1"), Some("Calmer")));
    assert!(l["signature"].as_str().unwrap().contains("two.wav"));
    // A/B: the first again, then the voice
    s.execute("narration.take.activate", &json!({"id": id, "take": a})).unwrap();
    assert_eq!(s.execute("narration.list", &json!({})).unwrap()["lines"][0]["take"], a);
    s.execute("narration.take.activate", &json!({"id": id, "take": null})).unwrap();
    assert!(s.execute("narration.list", &json!({})).unwrap()["lines"][0]["signature"].as_str().unwrap().contains("My own voice."));
    assert!(s.execute("narration.take.activate", &json!({"id": id, "take": 999})).is_err());
    // clean-up settings on the active take (none active: say so), kept non-destructively
    assert!(s.execute("narration.clean", &json!({"id": id, "denoise": true})).is_err());
    s.execute("narration.take.activate", &json!({"id": id, "take": b})).unwrap();
    let c = s.execute("narration.clean", &json!({"id": id, "denoise": true, "strength": 0.7, "margin": 0.2})).unwrap();
    assert_eq!(
        (c["clean"]["denoise"].as_bool(), c["clean"]["strength"].as_f64(), c["clean"]["highpass"].as_bool()),
        (Some(true), Some(0.7), Some(true))
    );
    assert!(s.execute("narration.clean", &json!({"id": id, "strength": 3})).is_err());
    s.execute("narration.take.rename", &json!({"id": id, "take": b, "name": "Best"})).unwrap();
    // removing the heard take goes back to the voice; undo brings it back
    s.execute("narration.take.remove", &json!({"id": id, "take": b})).unwrap();
    let l = &s.execute("narration.list", &json!({})).unwrap()["lines"][0];
    assert!(l["take"].is_null() && l["takes"].as_array().unwrap().len() == 1);
    s.execute("edit.undo", &json!({})).unwrap();
    let l = &s.execute("narration.list", &json!({})).unwrap()["lines"][0];
    assert_eq!((l["take"].as_u64(), l["takes"][1]["name"].as_str()), (Some(b), Some("Best")));
}

#[test]
fn the_mix_envelopes_and_effects_are_kept() {
    let mut s = session();
    let id = s.execute("narration.add", &json!({"text": "One."})).unwrap()["id"].as_u64().unwrap();
    let m = s.execute("narration.mix", &json!({"target": -23, "duck": {"depth": 10, "lookahead": 0.2}})).unwrap();
    assert_eq!(
        (m["mix"]["target"].as_f64(), m["mix"]["duck"]["depth"].as_f64(), m["mix"]["ceiling"].as_f64()),
        (Some(-23.0), Some(10.0), Some(-1.0))
    );
    assert!(s.execute("narration.mix", &json!({"target": 3})).is_err());
    // the music lane's points, sorted and clamped; a clip's envelope and fades
    let e = s.execute("narration.envelope", &json!({"target": "music", "points": [[5, -6], [1, 0], [3, -100]]})).unwrap();
    assert_eq!(e["points"], json!([[1.0, 0.0], [3.0, -60.0], [5.0, -6.0]]));
    let e = s.execute("narration.envelope", &json!({"target": {"line": id}, "points": [[0, -3]], "fadeIn": 0.2})).unwrap();
    assert_eq!(e["fadeIn"], 0.2);
    // effects
    let fx = s.execute("narration.effect.add", &json!({"sound": "builtin:whoosh", "start": 2.5, "db": -6})).unwrap()["id"].as_u64().unwrap();
    assert!(s.execute("narration.effect.add", &json!({"sound": "builtin:kazoo", "start": 1})).is_err());
    s.execute("narration.effect.edit", &json!({"id": fx, "start": 3.0})).unwrap();
    s.execute("narration.envelope", &json!({"target": {"effect": fx}, "fadeOut": 0.5})).unwrap();
    let n = s.execute("narration.list", &json!({})).unwrap();
    assert_eq!(
        (n["effects"][0]["label"].as_str(), n["effects"][0]["start"].as_f64(), n["effects"][0]["fadeOut"].as_f64()),
        (Some("Whoosh"), Some(3.0), Some(0.5))
    );
    assert_eq!(n["lines"][0]["volume"], json!([[0.0, -3.0]]));
    s.execute("narration.effect.remove", &json!({"id": fx})).unwrap();
    assert!(s.execute("narration.list", &json!({})).unwrap()["effects"].as_array().unwrap().is_empty());
}

/// A recording given with narration.add (or narration.edit) becomes a take like one narration.take.add adds: an id
/// from the script's own counter and the same default clean-up.
#[test]
fn a_recording_given_with_the_line_is_an_ordinary_take() {
    let mut s = session();
    let r = s.execute("narration.add", &json!({"text": "Recorded.", "file": "takes/mine.wav"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    let first = r["take"].as_u64().unwrap();
    assert!(first < 1000, "a small id, as narration.take.add gives: {first}");
    let other = s.execute("narration.take.add", &json!({"id": id, "file": "takes/two.wav"})).unwrap()["take"].as_u64().unwrap();
    assert!(other > first && other < 1000);
    let n = s.execute("narration.list", &json!({})).unwrap();
    let takes = n["lines"][0]["takes"].as_array().unwrap();
    assert_eq!(takes[0]["clean"], takes[1]["clean"], "the same clean-up by default");
    assert_eq!((takes[0]["clean"]["highpass"].as_bool(), takes[0]["clean"]["trim"].as_bool()), (Some(true), Some(true)));
    assert_eq!(n["lines"][0]["take"].as_u64(), Some(other), "the newest take is heard");
    // narration.edit with a file adds one more, its clean-up as asked
    s.execute("narration.edit", &json!({"id": id, "file": "takes/three.wav", "clean": {"trim": false}})).unwrap();
    let n = s.execute("narration.list", &json!({})).unwrap();
    let takes = n["lines"][0]["takes"].as_array().unwrap();
    assert_eq!(takes.len(), 3);
    assert_eq!((takes[2]["clean"]["trim"].as_bool(), takes[2]["name"].as_str()), (Some(false), Some("Take 3")));
    assert_eq!(n["lines"][0]["take"], takes[2]["id"]);
    assert!(s.execute("narration.add", &json!({"text": "x", "file": "a.wav", "clean": 3})).is_err());
}

/// With nothing held, the layout's `held` is 0, not −0.
#[test]
fn nothing_held_is_zero() {
    let mut s = session();
    s.execute("narration.add", &json!({"text": "One."})).unwrap();
    let l = s.execute("narration.layout", &timeline()).unwrap();
    assert_eq!(serde_json::to_string(&l["held"]).unwrap(), "0.0");
}

/// Swapping an effect's sound renames it when its label was the old sound's automatic one, and keeps a label
/// written by hand.
#[test]
fn an_automatic_effect_label_follows_its_sound() {
    let mut s = session();
    let fx = s.execute("narration.effect.add", &json!({"sound": "builtin:whoosh", "start": 1})).unwrap()["id"].as_u64().unwrap();
    s.execute("narration.effect.edit", &json!({"id": fx, "sound": "sfx/door-slam.wav"})).unwrap();
    let label = |s: &mut Session| s.execute("narration.list", &json!({})).unwrap()["effects"][0]["label"].as_str().unwrap().to_string();
    assert_eq!(label(&mut s), "door-slam");
    s.execute("narration.effect.edit", &json!({"id": fx, "label": "Front door"})).unwrap();
    s.execute("narration.effect.edit", &json!({"id": fx, "sound": "builtin:whoosh"})).unwrap();
    assert_eq!(label(&mut s), "Front door", "a label of one's own stays");
    s.execute("narration.effect.edit", &json!({"id": fx, "sound": "sfx/bell.wav", "label": "Bell"})).unwrap();
    assert_eq!(label(&mut s), "Bell");
}

#[test]
fn the_whole_script_is_set_in_one_step_keeping_lines_by_id() {
    let mut s = session();
    let a = s.execute("narration.add", &json!({"text": "First draft."})).unwrap()["id"].as_u64().unwrap();
    s.execute("narration.take.add", &json!({"id": a, "file": "take.wav"})).unwrap();
    let b = s.execute("narration.add", &json!({"text": "Goes away."})).unwrap()["id"].as_u64().unwrap();
    let r = s
        .execute(
            "narration.set",
            &json!({"lines": [{"text": "A new opening.", "voice": "af_sky", "pin": {"segment": "intro"}}, {"id": a, "text": "First, tighter.", "rate": 170}]}),
        )
        .unwrap();
    assert_eq!((r["kept"].as_u64(), r["removed"].as_u64()), (Some(1), Some(1)));
    let n = s.execute("narration.list", &json!({})).unwrap();
    let lines = n["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (lines[0]["text"].as_str(), lines[0]["voice"].as_str(), lines[0]["pin"]["label"].as_str()),
        (Some("A new opening."), Some("af_sky"), Some("intro"))
    );
    assert_eq!((lines[1]["id"].as_u64(), lines[1]["text"].as_str(), lines[1]["rate"].as_f64()), (Some(a), Some("First, tighter."), Some(170.0)));
    assert_eq!(lines[1]["takes"].as_array().unwrap().len(), 1, "a kept line keeps its takes");
    assert!(!ids(&mut s).contains(&b));
    // one undo step brings the draft back
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(ids(&mut s), vec![a, b]);
    assert!(s.execute("narration.set", &json!({"lines": [{"voice": "x"}]})).is_err());
    // a pin by number is refused (labels only), never silently dropped
    let e = s.execute("narration.set", &json!({"lines": [{"text": "Hi.", "pin": {"scene": 3}}]})).unwrap_err().to_string();
    assert!(e.contains("label"), "{e}");
}
