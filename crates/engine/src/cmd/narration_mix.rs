//! The narration as a mix (`narration.take.*`, `narration.clean`, `narration.mix`, `narration.envelope`,
//! `narration.effect.*`): recorded takes of a line and which one is heard, how a take is cleaned up, ducking and the
//! loudness target, gain envelopes and fades, and sound effects. The model is [`splinx_doc::mix`]; each change is one
//! undo step. Recording itself, measuring loudness and exporting stems are the app's (`narration.record.*`,
//! `narration.loudness`, `narration.stems`).

use serde_json::{Value, json};
use splinx_doc::mix::{Chapter, Clean, Cue, Effect, Point, Take, tidy};

use super::narration::{edit_narration, line_id, narration_of};
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "narration.take.add",
            "Add Take",
            [],
            None,
            "{id: line, file: a sound file (relative to the document's folder, or absolute), name?, activate?: true, clean?: {…narration.clean's settings} (default: the standard clean-up, high-pass and trim on, as for narration.add's file)} keep a recorded take of a line (the app's narration.record makes and adds them; this imports one) → {take, takes}",
            has_doc,
            take_add
        ),
        cmd!(
            "narration.take.activate",
            "Use Take",
            [],
            None,
            "{id: line, take: a take's id | null (the voice reads the line)} choose which take is heard → {take}",
            has_doc,
            take_activate
        ),
        cmd!("narration.take.rename", "Rename Take", [], None, "{id: line, take, name} → {takes}", has_doc, take_rename),
        cmd!(
            "narration.take.remove",
            "Delete Take",
            [],
            None,
            "{id: line, take} forget a take (its file stays on disk); removing the active one goes back to the voice → {takes}",
            has_doc,
            take_remove
        ),
        cmd!(
            "narration.clean",
            "Clean Up Take",
            [],
            None,
            "{id: line, take?: (default: the active one), highpass?: bool, highpassHz?: 40–200, plosives?: bool, declick?: bool, denoise?: bool, strength?: 0–1, trim?: bool, margin?: s (0–1)} how a take is cleaned up when it is played (never changes its file): an 80 Hz high-pass against rumble, plosive softening, de-click, spectral-gating noise reduction from the take's quietest half second, and silence trimmed to a margin → {clean}",
            has_doc,
            clean
        ),
        cmd!(
            "narration.mix",
            "Mix Settings",
            [],
            None,
            "{normalize?: bool (each voice clip to the same speech loudness), speech?: LUFS (−18), target?: LUFS (−16 web, −14, −23 broadcast), ceiling?: dBTP (−1), duck?: {on?, depth?: dB under the bed (8), attack?: s, release?: s, lookahead?: s}} the music ducked under the voice and the loudness everything is brought to (heard as it plays and written by exports) → {mix}",
            has_doc,
            mix
        ),
        cmd!(
            "narration.envelope",
            "Volume Envelope",
            [],
            None,
            "{target: \"music\" (the Music lane, output seconds) | {line: id} | {effect: id} (seconds from its start), points?: [[t, dB]…] | null (flat), fadeIn?: s, fadeOut?: s (clips)} a gain envelope drawn on a lane or a clip, and a clip's fades → {points, fadeIn, fadeOut}",
            has_doc,
            envelope
        ),
        cmd!(
            "narration.effect.add",
            "Add Sound Effect",
            [],
            None,
            "{sound: builtin:whoosh|impact|chime|riser|click|tick (narration.effects lists them) | a sound file, start: output s (the app defaults to the playhead), db?: level (0), label?, track?: sound|music (sound; music: ducked under the voice and looped as the bed when the video is longer)} a sound effect on the Sound track, or a sound on the Music track → {id}",
            has_doc,
            effect_add
        ),
        cmd!(
            "narration.effect.edit",
            "Edit Sound Effect",
            [],
            None,
            "{id, start?, db?, label?, sound?, track?: sound|music} move an effect (one tied to a marker by anim.sound is let go of it), change its level or swap its sound (an automatic label, the old sound's name, follows the new sound; a label of your own stays) → {effect}",
            has_doc,
            effect_edit
        ),
        cmd!("narration.effect.remove", "Delete Sound Effect", [], None, "{id} → {effects}", has_doc, effect_remove),
        cmd!(
            "anim.sound",
            "Sound on a Marker",
            [],
            None,
            "{sound: whoosh|impact|chime|riser|click|tick (or builtin:<name>, or a sound file), at?: a marker's name or a narration word made a marker (anim.marker.fromNarration), n?: which one of that name (1), offset?: s after it (0, may be negative), t?: s (instead of at: a fixed time), db?: level (0), label?, track?: sound|music (sound)} a sound effect on the Sound track (or a sound on the Music track) tied to a marker: it starts offset seconds after the marker wherever the marker is, so dragging the marker or re-voicing the narration moves it (narration.effect.edit with start lets it go) → {id, start, at, n, offset}",
            has_doc,
            sound_cue
        ),
        cmd!(
            "narration.chapter.add",
            "Add Chapter",
            [],
            None,
            "{scene: label, occurrence?: 1 | t: output seconds, title?} a chapter of the video: tied to a scene it starts exactly where the scene starts (and follows it when holds or narration move it); at t it stays there. Named chapters replace the scenes as chapters; the app's narration.chapters lists them → {id}",
            has_doc,
            chapter_add
        ),
        cmd!("narration.chapter.edit", "Edit Chapter", [], None, "{id, t?, title?} move or rename a chapter → {chapter}", has_doc, chapter_edit),
        cmd!("narration.chapter.remove", "Delete Chapter", [], None, "{id | all: true} → {chapters}", has_doc, chapter_remove),
    ]
}

fn take_json(t: &Take, active: Option<u64>) -> Value {
    json!({"id": t.id, "name": t.name, "file": t.file, "active": active == Some(t.id), "clean": serde_json::to_value(t.clean).unwrap_or(Value::Null)})
}

fn clean_params(c: &str, p: &Value, mut cl: Clean) -> Result<Clean> {
    let b = |k: &str| p.get(k).and_then(Value::as_bool);
    let num = |k: &str, lo: f64, hi: f64| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_f64().filter(|x| x.is_finite() && (lo..=hi).contains(x)).map(Some).ok_or_else(|| bad(c, format!("{k}: {lo} to {hi}"))),
        }
    };
    if let Some(v) = b("highpass") {
        cl.highpass = v;
    }
    if let Some(v) = num("highpassHz", 40.0, 200.0)? {
        cl.highpass_hz = v;
    }
    if let Some(v) = b("plosives") {
        cl.plosives = v;
    }
    if let Some(v) = b("declick") {
        cl.declick = v;
    }
    if let Some(v) = b("denoise") {
        cl.denoise = v;
    }
    if let Some(v) = num("strength", 0.0, 1.0)? {
        cl.strength = v;
    }
    if let Some(v) = b("trim") {
        cl.trim = v;
    }
    if let Some(v) = num("margin", 0.0, 1.0)? {
        cl.margin = v;
    }
    Ok(cl)
}

fn take_add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.take.add";
    let id = line_id(C, p)?;
    let file = p
        .get("file")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|f| !f.is_empty() && f.len() < 4096)
        .ok_or_else(|| bad(C, "file: the take's sound file"))?
        .to_string();
    let activate = p.get("activate").and_then(Value::as_bool).unwrap_or(true);
    let given = p.get("name").and_then(Value::as_str).map(|n| n.trim().chars().take(80).collect::<String>()).filter(|n| !n.is_empty());
    let cl = take_clean(C, p)?;
    edit_narration(s, "Add Take", |n| {
        let tid = add_take(n, id, file, given, cl, activate).ok_or_else(|| bad(C, "no such line"))?;
        let l = n.lines.iter().find(|l| l.id == id).ok_or_else(|| bad(C, "no such line"))?;
        Ok(json!({"take": tid, "takes": l.takes.iter().map(|t| take_json(t, l.take)).collect::<Vec<_>>()}))
    })
}

/// A new take's clean-up: the standard one ([`Clean::default`]), changed by a `clean` object's settings. The same
/// for every way a recording comes in (narration.take.add, narration.add and narration.edit with a `file`).
pub(super) fn take_clean(c: &str, p: &Value) -> Result<Clean> {
    match p.get("clean") {
        Some(v @ Value::Object(_)) => clean_params(c, v, Clean::default()),
        None | Some(Value::Null) => Ok(Clean::default()),
        Some(_) => Err(bad(c, "clean: {…narration.clean's settings}")),
    }
}

/// Keep `file` as a new take of line `id` (named `name`, else the next "Take N"), heard when `activate`: its id, from
/// the script's own counter (as line ids are). `None`: no such line.
pub(super) fn add_take(
    n: &mut splinx_doc::narration::Narration,
    id: u64,
    file: String,
    name: Option<String>,
    clean: Clean,
    activate: bool,
) -> Option<u64> {
    n.lines.iter().position(|l| l.id == id)?;
    let tid = n.next_id.max(1);
    n.next_id = tid + 1;
    let l = n.lines.iter_mut().find(|l| l.id == id)?;
    // the next number not taken yet (a deleted take's name isn't reused)
    let k = l.takes.iter().filter_map(|t| t.name.strip_prefix("Take ")?.parse::<usize>().ok()).max().unwrap_or(0).max(l.takes.len()) + 1;
    let name = name.unwrap_or_else(|| format!("Take {k}"));
    l.takes.push(Take { id: tid, name, file, clean });
    if activate {
        l.take = Some(tid);
    }
    Some(tid)
}

fn take_of(c: &str, p: &Value) -> Result<u64> {
    p.get("take").and_then(Value::as_u64).ok_or_else(|| bad(c, "take: a take's id (narration.list)"))
}

fn take_activate(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.take.activate";
    let id = line_id(C, p)?;
    let take = match p.get("take") {
        None => return Err(bad(C, "take: a take's id, or null for the voice")),
        Some(Value::Null) => None,
        Some(_) => Some(take_of(C, p)?),
    };
    edit_narration(s, "Use Take", |n| {
        let l = n.lines.iter_mut().find(|l| l.id == id).ok_or_else(|| bad(C, "no such line"))?;
        if let Some(t) = take
            && !l.takes.iter().any(|x| x.id == t)
        {
            return Err(bad(C, "no such take"));
        }
        l.take = take;
        Ok(json!({"take": l.take}))
    })
}

fn take_rename(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.take.rename";
    let id = line_id(C, p)?;
    let take = take_of(C, p)?;
    let name = p
        .get("name")
        .and_then(Value::as_str)
        .map(|n| n.trim().chars().take(80).collect::<String>())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| bad(C, "name"))?;
    edit_narration(s, "Rename Take", |n| {
        let l = n.lines.iter_mut().find(|l| l.id == id).ok_or_else(|| bad(C, "no such line"))?;
        let t = l.takes.iter_mut().find(|t| t.id == take).ok_or_else(|| bad(C, "no such take"))?;
        t.name = name;
        Ok(json!({"takes": l.takes.iter().map(|t| take_json(t, l.take)).collect::<Vec<_>>()}))
    })
}

fn take_remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.take.remove";
    let id = line_id(C, p)?;
    let take = take_of(C, p)?;
    edit_narration(s, "Delete Take", |n| {
        let l = n.lines.iter_mut().find(|l| l.id == id).ok_or_else(|| bad(C, "no such line"))?;
        let before = l.takes.len();
        l.takes.retain(|t| t.id != take);
        if l.takes.len() == before {
            return Err(bad(C, "no such take"));
        }
        if l.take == Some(take) {
            l.take = None;
        }
        Ok(json!({"takes": l.takes.iter().map(|t| take_json(t, l.take)).collect::<Vec<_>>()}))
    })
}

fn clean(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.clean";
    let id = line_id(C, p)?;
    let want = p.get("take").and_then(Value::as_u64);
    let n0 = narration_of(&s.doc()?.doc);
    let l0 = n0.line(id).ok_or_else(|| bad(C, "no such line"))?;
    let tid = want.or(l0.take).ok_or_else(|| bad(C, "the line has no take to clean (record or import one: narration.take.add)"))?;
    let cur = l0.takes.iter().find(|t| t.id == tid).ok_or_else(|| bad(C, "no such take"))?.clean;
    let cl = clean_params(C, p, cur)?;
    edit_narration(s, "Clean Up Take", |n| {
        let l = n.lines.iter_mut().find(|l| l.id == id).ok_or_else(|| bad(C, "no such line"))?;
        let t = l.takes.iter_mut().find(|t| t.id == tid).ok_or_else(|| bad(C, "no such take"))?;
        t.clean = cl;
        Ok(json!({"take": tid, "clean": serde_json::to_value(cl).unwrap_or(Value::Null)}))
    })
}

fn mix(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.mix";
    let num = |v: Option<&Value>, k: &str, lo: f64, hi: f64| -> Result<Option<f64>> {
        match v.and_then(|o| o.get(k)) {
            None | Some(Value::Null) => Ok(None),
            Some(x) => x.as_f64().filter(|x| x.is_finite() && (lo..=hi).contains(x)).map(Some).ok_or_else(|| bad(C, format!("{k}: {lo} to {hi}"))),
        }
    };
    let speech = num(Some(p), "speech", -40.0, -6.0)?;
    let target = num(Some(p), "target", -40.0, -6.0)?;
    let ceiling = num(Some(p), "ceiling", -12.0, 0.0)?;
    let normalize = p.get("normalize").and_then(Value::as_bool);
    let d = p.get("duck");
    let depth = num(d, "depth", 0.0, 40.0)?;
    let attack = num(d, "attack", 0.0, 2.0)?;
    let release = num(d, "release", 0.0, 5.0)?;
    let lookahead = num(d, "lookahead", 0.0, 1.0)?;
    let on = d.and_then(|d| d.get("on")).and_then(Value::as_bool);
    edit_narration(s, "Mix Settings", |n| {
        let m = &mut n.mix;
        if let Some(v) = speech {
            m.speech = v;
        }
        if let Some(v) = target {
            m.target = v;
        }
        if let Some(v) = ceiling {
            m.ceiling = v;
        }
        if let Some(v) = normalize {
            m.normalize = v;
        }
        if let Some(v) = on {
            m.duck.on = v;
        }
        if let Some(v) = depth {
            m.duck.depth = v;
        }
        if let Some(v) = attack {
            m.duck.attack = v;
        }
        if let Some(v) = release {
            m.duck.release = v;
        }
        if let Some(v) = lookahead {
            m.duck.lookahead = v;
        }
        Ok(json!({"mix": serde_json::to_value(&n.mix).unwrap_or(Value::Null)}))
    })
}

fn points_param(c: &str, p: &Value) -> Result<Option<Vec<Point>>> {
    match p.get("points") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(Vec::new())),
        Some(Value::Array(a)) => {
            let mut v = Vec::with_capacity(a.len());
            for x in a {
                let (t, db) = match x {
                    Value::Array(pair) if pair.len() == 2 => (pair[0].as_f64(), pair[1].as_f64()),
                    Value::Object(o) => (o.get("t").and_then(Value::as_f64), o.get("db").and_then(Value::as_f64)),
                    _ => (None, None),
                };
                match (t, db) {
                    (Some(t), Some(db)) => v.push(Point { t, db }),
                    _ => return Err(bad(c, "points: [[seconds, dB]…]")),
                }
            }
            tidy(&mut v, 500);
            Ok(Some(v))
        }
        Some(_) => Err(bad(c, "points: [[seconds, dB]…] or null")),
    }
}

fn envelope(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.envelope";
    let points = points_param(C, p)?;
    let fade = |k: &str| -> Result<Option<f64>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_f64().filter(|x| x.is_finite() && (0.0..=60.0).contains(x)).map(Some).ok_or_else(|| bad(C, format!("{k}: 0 to 60 s"))),
        }
    };
    let (fi, fo) = (fade("fadeIn")?, fade("fadeOut")?);
    let target = p.get("target").cloned().unwrap_or(Value::Null);
    let json_of =
        |pts: &[Point], fi: f64, fo: f64| json!({"points": pts.iter().map(|q| json!([q.t, q.db])).collect::<Vec<_>>(), "fadeIn": fi, "fadeOut": fo});
    edit_narration(s, "Volume Envelope", |n| {
        if target.as_str() == Some("music") {
            if let Some(v) = points {
                n.mix.music = v;
            }
            return Ok(json_of(&n.mix.music, 0.0, 0.0));
        }
        if let Some(id) = target.get("line").and_then(Value::as_u64) {
            let l = n.lines.iter_mut().find(|l| l.id == id).ok_or_else(|| bad(C, "no such line"))?;
            if let Some(v) = points {
                l.volume = v;
            }
            if let Some(v) = fi {
                l.fade_in = v;
            }
            if let Some(v) = fo {
                l.fade_out = v;
            }
            return Ok(json_of(&l.volume, l.fade_in, l.fade_out));
        }
        if let Some(id) = target.get("effect").and_then(Value::as_u64) {
            let e = n.effects.iter_mut().find(|e| e.id == id).ok_or_else(|| bad(C, "no such effect"))?;
            if let Some(v) = points {
                e.volume = v;
            }
            if let Some(v) = fi {
                e.fade_in = v;
            }
            if let Some(v) = fo {
                e.fade_out = v;
            }
            return Ok(json_of(&e.volume, e.fade_in, e.fade_out));
        }
        Err(bad(C, "target: \"music\", {line: id} or {effect: id}"))
    })
}

/// The built-in effects: (id, label).
pub const BUILTIN: &[(&str, &str)] =
    &[("whoosh", "Whoosh"), ("impact", "Soft impact"), ("chime", "Chime"), ("riser", "Riser"), ("click", "Click"), ("tick", "Tick")];

fn sound_param(c: &str, p: &Value) -> Result<Option<String>> {
    match p.get("sound").and_then(Value::as_str).map(str::trim) {
        None => Ok(None),
        Some(s) if s.starts_with("builtin:") => {
            let id = &s["builtin:".len()..];
            if BUILTIN.iter().any(|b| b.0 == id) { Ok(Some(s.to_string())) } else { Err(bad(c, format!("no built-in effect {id:?}"))) }
        }
        Some(s) if !s.is_empty() && s.len() < 4096 => Ok(Some(s.to_string())),
        Some(_) => Err(bad(c, "sound: builtin:<name> or a sound file")),
    }
}

fn level(c: &str, p: &Value) -> Result<Option<f64>> {
    match p.get("db") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().filter(|d| d.is_finite() && (-60.0..=12.0).contains(d)).map(Some).ok_or_else(|| bad(c, "db: −60 to 12")),
    }
}

fn start_param(c: &str, p: &Value) -> Result<Option<f64>> {
    match p.get("start") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().filter(|t| t.is_finite() && (0.0..=36_000.0).contains(t)).map(Some).ok_or_else(|| bad(c, "start: output seconds")),
    }
}

fn effect_add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.effect.add";
    let sound = sound_param(C, p)?.ok_or_else(|| bad(C, "sound: builtin:<name> or a sound file"))?;
    let start = start_param(C, p)?.ok_or_else(|| bad(C, "start: output seconds"))?;
    let db = level(C, p)?.unwrap_or(0.0);
    let label = p.get("label").and_then(Value::as_str).map(|l| l.chars().take(80).collect::<String>()).unwrap_or_else(|| auto_label(&sound));
    let track = track_param(C, p)?.unwrap_or_default();
    edit_narration(s, "Add Sound Effect", |n| {
        let id = n.next_id.max(1);
        n.next_id = id + 1;
        n.effects.push(Effect { id, sound, label, start, db, track, ..Default::default() });
        Ok(json!({"id": id}))
    })
}

/// The label an effect gets when none is given: a built-in's name, else the sound file's name.
fn auto_label(sound: &str) -> String {
    sound
        .strip_prefix("builtin:")
        .and_then(|b| BUILTIN.iter().find(|x| x.0 == b))
        .map(|x| x.1.to_string())
        .unwrap_or_else(|| std::path::Path::new(sound).file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
}

/// `track`: `sound` or `music` (none: not given).
fn track_param(c: &str, p: &Value) -> Result<Option<splinx_doc::mix::SoundTrack>> {
    match p.get("track") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_str().and_then(splinx_doc::mix::SoundTrack::parse).map(Some).ok_or_else(|| bad(c, "track: sound or music")),
    }
}

fn effect_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.effect.edit";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(C, "id: an effect's id"))?;
    let (start, db, sound) = (start_param(C, p)?, level(C, p)?, sound_param(C, p)?);
    let label = p.get("label").and_then(Value::as_str).map(|l| l.chars().take(80).collect::<String>());
    let track = track_param(C, p)?;
    edit_narration(s, "Edit Sound Effect", |n| {
        let e = n.effects.iter_mut().find(|e| e.id == id).ok_or_else(|| bad(C, "no such effect"))?;
        if let Some(v) = track {
            e.track = v;
        }
        if let Some(v) = start {
            // moved by hand: no longer tied to its marker
            e.start = v;
            e.cue = None;
        }
        if let Some(v) = db {
            e.db = v;
        }
        if let Some(v) = sound {
            // a label that was only the old sound's name follows the new sound; one the user wrote stays
            if label.is_none() && e.label == auto_label(&e.sound) {
                e.label = auto_label(&v);
            }
            e.sound = v;
        }
        if let Some(v) = label {
            e.label = v;
        }
        Ok(json!({"effect": serde_json::to_value(&*e).unwrap_or(Value::Null)}))
    })
}

fn sound_cue(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.sound";
    // a built-in by its plain name too
    let mut q = p.clone();
    if let Some(name) = p.get("sound").and_then(Value::as_str).map(str::trim)
        && BUILTIN.iter().any(|b| b.0 == name)
    {
        q["sound"] = json!(format!("builtin:{name}"));
    }
    let sound = sound_param(C, &q)?.ok_or_else(|| bad(C, "sound: whoosh, impact, chime, riser, click, tick, or a sound file"))?;
    if !sound.starts_with("builtin:") && !std::path::Path::new(&sound).is_file() {
        return Err(bad(C, format!("sound {sound:?}: whoosh, impact, chime, riser, click, tick, or a sound file that exists")));
    }
    let db = level(C, p)?.unwrap_or(0.0);
    let offset = p.get("offset").and_then(Value::as_f64).unwrap_or(0.0);
    if !(offset.is_finite() && offset.abs() <= 3600.0) {
        return Err(bad(C, "offset: seconds after the marker"));
    }
    let label = p.get("label").and_then(Value::as_str).map(|l| l.chars().take(80).collect::<String>()).unwrap_or_else(|| auto_label(&sound));
    let track = track_param(C, p)?.unwrap_or_default();
    let anim = s.doc()?.doc.animation.clone();
    let (start, cue) = match (p.get("at").and_then(Value::as_str), p.get("t").and_then(Value::as_f64)) {
        (Some(name), _) => {
            let n = p.get("n").and_then(Value::as_u64).unwrap_or(1).clamp(1, 10_000) as u32;
            let m = anim.as_deref().and_then(|a| a.marker(name, n)).ok_or_else(|| {
                bad(
                    C,
                    format!("no marker {name:?} (#{n}): add one (anim.marker.set) or make the narration's words markers (anim.marker.fromNarration)"),
                )
            })?;
            ((m.t + offset).max(0.0), Some(Cue { marker: name.to_string(), n, offset }))
        }
        (None, Some(t)) if t.is_finite() && t >= 0.0 => (t + offset.max(-t), None),
        _ => return Err(bad(C, "at: a marker's name, or t: a time in seconds")),
    };
    let r = edit_narration(s, "Sound on a Marker", |n| {
        let id = n.next_id.max(1);
        n.next_id = id + 1;
        n.effects.push(Effect { id, sound, label, start, db, cue: cue.clone(), track, ..Default::default() });
        Ok(id)
    })?;
    Ok(json!({"id": r, "start": start, "at": cue.as_ref().map(|c| c.marker.clone()), "n": cue.as_ref().map(|c| c.n), "offset": offset}))
}

fn effect_remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.effect.remove";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(C, "id: an effect's id"))?;
    edit_narration(s, "Delete Sound Effect", |n| {
        let before = n.effects.len();
        n.effects.retain(|e| e.id != id);
        if n.effects.len() == before {
            return Err(bad(C, "no such effect"));
        }
        Ok(json!({"effects": n.effects.iter().map(|e| json!({"id": e.id, "label": e.label, "start": e.start})).collect::<Vec<_>>()}))
    })
}

fn title_param(c: &str, p: &Value) -> Result<Option<String>> {
    match p.get("title") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(t)) if !t.trim().is_empty() => Ok(Some(t.trim().chars().take(120).collect())),
        Some(_) => Err(bad(c, "title: the chapter's name")),
    }
}

fn chapters_json(n: &splinx_doc::narration::Narration) -> Value {
    json!(n.chapters.iter().map(|c| json!({"id": c.id, "t": c.t, "title": c.title, "scene": c.scene})).collect::<Vec<_>>())
}

fn chapter_add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.chapter.add";
    if p.get("scene").is_some_and(|v| !v.is_string() && !v.is_null()) {
        return Err(bad(C, "scene: the scene's label as text (narration.plan lists them)"));
    }
    let scene = p.get("scene").and_then(Value::as_str).map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(80).collect::<String>());
    let occurrence = p.get("occurrence").and_then(Value::as_u64).map_or(1, |o| o.clamp(1, 10_000) as u32);
    let t = match (p.get("t").and_then(Value::as_f64), &scene) {
        (Some(t), _) if t.is_finite() && (0.0..=36_000.0).contains(&t) => t,
        (None, Some(_)) => 0.0,
        _ => return Err(bad(C, "scene: a scene's label, or t: output seconds")),
    };
    let title = title_param(C, p)?.or_else(|| scene.clone()).unwrap_or_else(|| "Chapter".into());
    edit_narration(s, "Add Chapter", |n| {
        let id = n.next_id.max(1);
        n.next_id = id + 1;
        n.chapters.push(Chapter { id, t, title, scene, occurrence });
        n.chapters.sort_by(|a, b| a.t.total_cmp(&b.t));
        Ok(json!({"id": id, "chapters": chapters_json(n)}))
    })
}

fn chapter_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.chapter.edit";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(C, "id: a chapter's id"))?;
    let t = match p.get("t") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|t| t.is_finite() && (0.0..=36_000.0).contains(t)).ok_or_else(|| bad(C, "t: output seconds"))?),
    };
    let title = title_param(C, p)?;
    edit_narration(s, "Edit Chapter", |n| {
        let c = n.chapters.iter_mut().find(|c| c.id == id).ok_or_else(|| bad(C, "no such chapter"))?;
        if let Some(v) = t {
            // moved by hand: no longer tied to its scene
            c.t = v;
            c.scene = None;
        }
        if let Some(v) = title {
            c.title = v;
        }
        let out = json!({"id": c.id, "t": c.t, "title": c.title, "scene": c.scene});
        n.chapters.sort_by(|a, b| a.t.total_cmp(&b.t));
        Ok(json!({"chapter": out}))
    })
}

fn chapter_remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "narration.chapter.remove";
    let all = p.get("all").and_then(Value::as_bool) == Some(true);
    let id = p.get("id").and_then(Value::as_u64);
    if !all && id.is_none() {
        return Err(bad(C, "id: a chapter's id, or all: true"));
    }
    edit_narration(s, "Delete Chapter", |n| {
        let before = n.chapters.len();
        n.chapters.retain(|c| !all && Some(c.id) != id);
        if n.chapters.len() == before && !all {
            return Err(bad(C, "no such chapter"));
        }
        Ok(json!({"chapters": chapters_json(n)}))
    })
}
