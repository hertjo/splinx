//! The soundtrack of a native export: the document's sound effects mixed by the engine, or a sound file, muxed into
//! the video by ffmpeg (`anim.export {audio}`), and `anim.soundtrack`, which writes that mix to a WAV file.
//!
//! The engine mixes what it can make on its own: every sound effect of the document's narration (built-in ones
//! synthesised by [`splinx_audio::sfx`], files decoded), each at its place with its level, fades and volume envelope,
//! on the Sound track at that track's level, brought to the narration's loudness target and kept under its
//! true-peak ceiling, as the app mixes them. Spoken lines need the app's voices, so a document exported from the app
//! gets the app's whole mix instead: the app hands `anim.export` its mixdown as `audio`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_audio::Audio;
use splinx_audio::mix::{Clip, Envelope, Program, Track};
use splinx_doc::Document;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "anim.soundtrack",
        "Write Soundtrack",
        [],
        None,
        "{path: file .wav, from?: s (the work area's start, else 0), to?: s (the work area's end, else the animation's end)} the document's sound effects mixed as anim.export puts them under the video (each at its place, level, fades and envelope; the Sound track's level; the loudness target and true-peak ceiling), written as 48 kHz 32-bit float stereo → {path, seconds, effects, loudness: integrated LUFS, peak: dBFS}",
        has_doc,
        soundtrack
    )]
}

/// The rate the engine mixes at.
pub const RATE: u32 = 48_000;

/// The sound of effect `sound` (`builtin:<id>` or a file) at `rate`.
pub fn effect_audio(sound: &str, rate: u32) -> std::result::Result<Audio, String> {
    if let Some(id) = sound.strip_prefix("builtin:") {
        return splinx_audio::sfx::make(id, rate).ok_or_else(|| format!("no built-in sound {id:?}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let a = splinx_audio::decode::decode_file(Path::new(sound), None)?;
        Ok(if a.rate == rate { a } else { a.resampled(rate) })
    }
    #[cfg(target_arch = "wasm32")]
    Err(format!("{sound}: sound files are read in the desktop app"))
}

/// The document's effects as a program at [`RATE`] (none when it has none). `end`: the program's length (s).
pub fn program(doc: &Document, end: f64) -> std::result::Result<Option<Program>, String> {
    let Some(n) = doc.narration.as_deref().filter(|n| !n.effects.is_empty()) else { return Ok(None) };
    let r = f64::from(RATE);
    let mut clips = Vec::with_capacity(n.effects.len());
    for e in &n.effects {
        let audio = Arc::new(effect_audio(&e.sound, RATE)?);
        let start = (e.start_in(doc.animation.as_deref()) * r).round() as i64;
        let len = audio.frames();
        let env: Vec<(i64, f32)> = e.volume.iter().map(|p| ((p.t * r).round() as i64, p.db as f32)).collect();
        let volume = (!env.is_empty()).then(|| Arc::new(Envelope::from_points(&env, 0, len as i64, RATE / 100)));
        clips.push(Clip {
            fade_in: (e.fade_in * r).round().max(0.0) as usize,
            fade_out: (e.fade_out * r).round().max(0.0) as usize,
            volume,
            ..Clip::new(Track::Sound, audio, start, 0, len, splinx_audio::amplitude(e.db as f32))
        });
    }
    Ok(Some(Program::new(RATE, clips, (end.max(0.0) * r).round() as u64)))
}

/// The tracks' gains from the narration's levels and mutes.
fn gains(doc: &Document) -> [f32; 3] {
    let mut g = [1.0f32; 3];
    if let Some(n) = doc.narration.as_deref() {
        for (i, tr) in Track::ALL.iter().enumerate() {
            let lvl = n.tracks.get(tr.id()).unwrap_or_default();
            g[i] = if lvl.mute { 0.0 } else { splinx_audio::amplitude(lvl.db as f32) };
        }
    }
    g
}

/// The mix of the document's effects from `from` to `to` seconds, or none without effects: brought to the
/// narration's loudness target (as measured over the whole mix, as the app does) and kept under its ceiling.
pub fn mixdown(doc: &Document, from: f64, to: f64) -> std::result::Result<Option<Audio>, String> {
    let Some(mut p) = program(doc, to)? else { return Ok(None) };
    let mix = doc.narration.as_deref().map(|n| n.mix.clone()).unwrap_or_default();
    let g = gains(doc);
    let whole = render(&p, 0, p.end as usize, g);
    let loud = splinx_audio::loudness::measure(&whole);
    p.master = splinx_audio::amplitude(splinx_audio::loudness::gain_to(loud.integrated, mix.target).clamp(-30.0, 30.0) as f32);
    let a = p.frames(from).max(0);
    let n = (p.frames(to) - a).max(0) as usize;
    let mut out = render(&p, a, n, g);
    let mut m: Vec<f32> = out.channels[0].iter().zip(&out.channels[1]).flat_map(|(l, r)| [*l, *r]).collect();
    splinx_audio::loudness::limit(&mut m, RATE, mix.ceiling);
    out.channels = vec![m.iter().step_by(2).copied().collect(), m.iter().skip(1).step_by(2).copied().collect()];
    Ok(Some(out))
}

/// Frames `from .. from + n` of `p` mixed (stereo).
fn render(p: &Program, from: i64, n: usize, gains: [f32; 3]) -> Audio {
    let stems = p.stems(from, n, gains);
    let (l, r): (Vec<f32>, Vec<f32>) = (0..n).map(|i| (stems[0][2 * i] + stems[1][2 * i] + stems[2][2 * i], stems[0][2 * i + 1] + stems[1][2 * i + 1] + stems[2][2 * i + 1])).unzip();
    Audio::stereo(RATE, l, r)
}

/// The soundtrack to mux: a file and the second of it the video starts at.
pub struct Soundtrack {
    pub path: PathBuf,
    pub offset: f64,
    /// Written for this export (deleted after).
    pub temporary: bool,
    /// `document` (the engine's mix of the effects) or `file`.
    pub source: &'static str,
}

/// ffmpeg's arguments for the sound: its input (after the frames' `-i -`) and how it is encoded for `ext`.
pub fn ffmpeg_args(s: &Soundtrack, ext: &str) -> (Vec<String>, Vec<String>) {
    let mut input = vec![];
    if s.offset > 0.0 {
        input.extend(["-ss".to_string(), format!("{}", s.offset)]);
    }
    input.extend(["-i".to_string(), s.path.display().to_string()]);
    let codec: &[&str] = match ext {
        "webm" => &["-c:a", "libopus", "-b:a", "160k"],
        "mov" => &["-c:a", "pcm_s16le"],
        _ => &["-c:a", "aac", "-b:a", "192k"],
    };
    // silence after a short sound, cut at the last frame
    let mut out: Vec<String> = ["-map", "0:v", "-map", "1:a", "-af", "apad", "-shortest"].iter().map(|s| s.to_string()).collect();
    out.extend(codec.iter().map(|s| s.to_string()));
    (input, out)
}

/// What `anim.export {audio}` asks for between `from` and `to`: none (`false`, a GIF, or a document without
/// effects), a file, or the document's own mix (written to a temporary file).
pub fn for_export(c: &str, doc: &Document, p: &Value, ext: &str, from: f64, to: f64) -> Result<Option<Soundtrack>> {
    let asked = p.get("audio");
    if ext == "gif" || asked == Some(&Value::Bool(false)) || asked.is_some_and(Value::is_null) {
        return Ok(None);
    }
    if let Some(path) = asked.and_then(Value::as_str) {
        if !Path::new(path).is_file() {
            return Err(bad(c, format!("audio: no sound file {path}")));
        }
        return Ok(Some(Soundtrack { path: PathBuf::from(path), offset: from, temporary: p.get("audioTemporary").and_then(Value::as_bool) == Some(true), source: if p.get("audioTemporary").and_then(Value::as_bool) == Some(true) { "narration" } else { "file" } }));
    }
    if asked.is_some_and(|v| !v.is_boolean()) {
        return Err(bad(c, "audio: true (the document's sound effects), false, or a sound file's path"));
    }
    let Some(mix) = mixdown(doc, from, to).map_err(|e| bad(c, e))? else { return Ok(None) };
    let path = std::env::temp_dir().join(format!("splinx-soundtrack-{}-{}.wav", std::process::id(), unique()));
    std::fs::write(&path, splinx_audio::decode::wav_f32(&mix)).map_err(|e| bad(c, format!("can't write the soundtrack: {e}")))?;
    Ok(Some(Soundtrack { path, offset: 0.0, temporary: true, source: "document" }))
}

fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

fn soundtrack(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.soundtrack";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "path (a .wav file) is required"))?;
    let doc = s.doc()?.doc.clone();
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    let from = p.get("from").and_then(Value::as_f64).unwrap_or(a.range().0);
    let to = p.get("to").and_then(Value::as_f64).unwrap_or(a.range().1);
    if !(from.is_finite() && to.is_finite() && from >= 0.0 && to >= from) {
        return Err(bad(C, "from and to are times in seconds, from ≤ to"));
    }
    let effects = doc.narration.as_deref().map_or(0, |n| n.effects.len());
    let mix = mixdown(&doc, from, to).map_err(|e| bad(C, e))?.unwrap_or_else(|| {
        let n = ((to - from) * f64::from(RATE)).round() as usize;
        Audio::stereo(RATE, vec![0.0; n], vec![0.0; n])
    });
    std::fs::write(path, splinx_audio::decode::wav_f32(&mix)).map_err(|e| bad(C, format!("can't write {path}: {e}")))?;
    let peak = mix.channels.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
    let loud = splinx_audio::loudness::measure(&mix).integrated;
    Ok(json!({
        "path": path,
        "seconds": mix.seconds(),
        "effects": effects,
        "loudness": if loud.is_finite() { json!((loud * 10.0).round() / 10.0) } else { Value::Null },
        "peak": if peak > 0.0 { json!((f64::from(splinx_audio::db(peak)) * 10.0).round() / 10.0) } else { Value::Null },
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    /// A 2 s document with a click at 0.5 s and a chime at 1.2 s on its Sound track.
    fn with_effects() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 16, "height": 16})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 2, "value": 40})).unwrap();
        s.execute("anim.settings", &json!({"duration": 2, "fps": 10})).unwrap();
        s.execute("narration.effect.add", &json!({"sound": "builtin:click", "start": 0.5})).unwrap();
        s.execute("narration.effect.add", &json!({"sound": "builtin:chime", "start": 1.2, "db": -6})).unwrap();
        s
    }

    /// The first frame louder than half the mix's peak.
    fn onset(a: &splinx_audio::Audio) -> usize {
        let peak = a.channels[0].iter().fold(0.0f32, |m, x| m.max(x.abs()));
        a.channels[0].iter().position(|x| x.abs() > 0.5 * peak).unwrap()
    }

    #[test]
    fn the_effects_are_mixed_at_their_places_and_under_the_ceiling() {
        let s = with_effects();
        let doc = s.doc().unwrap().doc.clone();
        let mix = super::mixdown(&doc, 0.0, 2.0).unwrap().unwrap();
        assert_eq!(mix.frames(), 96_000);
        let at = onset(&mix);
        assert!((24_000..24_240).contains(&at), "the click at 0.5 s: {at}");
        // from 0.25 s on, everything comes 0.25 s earlier
        let later = super::mixdown(&doc, 0.25, 2.0).unwrap().unwrap();
        assert_eq!(onset(&later), at - 12_000);
        let peak = mix.channels.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(f64::from(splinx_audio::db(peak)) <= -0.9, "kept under the −1 dBTP ceiling: {}", splinx_audio::db(peak));
        // a muted Sound track is silent
        let mut muted = (*doc).clone();
        muted.narration.as_mut().unwrap().tracks.sound.mute = true;
        let quiet = super::mixdown(&muted, 0.0, 2.0).unwrap().unwrap();
        assert!(quiet.channels.iter().flatten().all(|x| *x == 0.0));
    }

    /// A sound tied to a marker starts where the marker is now: dragging the marker moves it in the mix; moved by
    /// hand it lets go and stays.
    #[test]
    fn a_sound_on_a_marker_moves_with_the_marker() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        s.execute("anim.settings", &json!({"duration": 3})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "hit", "t": 1.0})).unwrap();
        let r = s.execute("anim.sound", &json!({"sound": "click", "at": "hit", "offset": 0.1})).unwrap();
        assert_eq!((r["start"].as_f64(), r["at"].as_str()), (Some(1.1), Some("hit")));
        let id = r["id"].as_u64().unwrap();
        let onset_at = |s: &Session| onset(&super::mixdown(&s.doc().unwrap().doc, 0.0, 3.0).unwrap().unwrap());
        assert!((52_800..53_040).contains(&onset_at(&s)), "1.1 s: {}", onset_at(&s));
        s.execute("anim.marker.set", &json!({"name": "hit", "t": 1.5})).unwrap();
        assert!((76_800..77_040).contains(&onset_at(&s)), "the marker moved to 1.5 s, the click to 1.6 s: {}", onset_at(&s));
        // moved by hand: no longer tied
        s.execute("narration.effect.edit", &json!({"id": id, "start": 0.5})).unwrap();
        s.execute("anim.marker.set", &json!({"name": "hit", "t": 2.0})).unwrap();
        assert!((24_000..24_240).contains(&onset_at(&s)), "{}", onset_at(&s));
        // a fixed time, a missing marker, a bad sound
        assert_eq!(s.execute("anim.sound", &json!({"sound": "builtin:tick", "t": 2.5})).unwrap()["start"], json!(2.5));
        assert!(s.execute("anim.sound", &json!({"sound": "click", "at": "nowhere"})).is_err());
        assert!(s.execute("anim.sound", &json!({"sound": "kazoo", "at": "hit"})).is_err());
        assert!(s.execute("anim.sound", &json!({"sound": "click"})).is_err());
    }

    #[test]
    fn soundtrack_writes_the_mix_as_a_wav() {
        let mut s = with_effects();
        let path = std::env::temp_dir().join(format!("splinx-soundtrack-test-{}.wav", std::process::id()));
        let r = s.execute("anim.soundtrack", &json!({"path": path.to_str().unwrap()})).unwrap();
        assert_eq!((r["effects"].as_u64(), r["seconds"].as_f64()), (Some(2), Some(2.0)));
        assert!(r["peak"].as_f64().unwrap() <= -0.9);
        let back = splinx_audio::decode::decode(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!((back.rate, back.frames()), (48_000, 96_000));
        let _ = std::fs::remove_file(&path);
        // without effects: silence of the animation's length
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        let r = s.execute("anim.soundtrack", &json!({"path": path.to_str().unwrap()})).unwrap();
        assert_eq!((r["effects"].as_u64(), r["peak"].is_null()), (Some(0), true));
        let _ = std::fs::remove_file(&path);
        assert!(s.execute("anim.soundtrack", &json!({"path": "/tmp/x.wav", "from": 3, "to": 1})).is_err());
    }

    #[test]
    fn export_puts_the_sound_under_the_video() {
        if std::process::Command::new("ffprobe").arg("-version").output().is_err() {
            return;
        }
        let mut s = with_effects();
        let dir = std::env::temp_dir().join(format!("splinx-export-sound-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let streams = |p: &std::path::Path| {
            let out = std::process::Command::new("ffprobe")
                .args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"])
                .arg(p)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).split_whitespace().map(str::to_string).collect::<Vec<_>>()
        };
        let mp4 = dir.join("a.mp4");
        let r = s.execute("anim.export", &json!({"path": mp4.to_str().unwrap(), "scale": 1})).unwrap();
        assert_eq!(r["audio"]["source"], "document");
        assert_eq!(streams(&mp4), ["video", "audio"]);
        let silent = dir.join("b.mp4");
        let r = s.execute("anim.export", &json!({"path": silent.to_str().unwrap(), "scale": 1, "audio": false})).unwrap();
        assert!(r["audio"].is_null());
        assert_eq!(streams(&silent), ["video"]);
        // a file given: muxed as it is, from the first frame's time
        let wav = dir.join("s.wav");
        s.execute("anim.soundtrack", &json!({"path": wav.to_str().unwrap()})).unwrap();
        let webm = dir.join("c.webm");
        let r = s.execute("anim.export", &json!({"path": webm.to_str().unwrap(), "scale": 1, "audio": wav.to_str().unwrap(), "from": 0.5})).unwrap();
        assert_eq!(r["audio"]["source"], "file");
        assert_eq!(streams(&webm), ["video", "audio"]);
        let gif = dir.join("d.gif");
        assert!(s.execute("anim.export", &json!({"path": gif.to_str().unwrap(), "scale": 1})).unwrap()["audio"].is_null());
        assert!(s.execute("anim.export", &json!({"path": gif.to_str().unwrap(), "audio": "/no/such.wav"})).is_ok(), "a GIF never reads it");
        assert!(s.execute("anim.export", &json!({"path": mp4.to_str().unwrap(), "audio": "/no/such.wav"})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
