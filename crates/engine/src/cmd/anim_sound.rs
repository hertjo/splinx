//! The soundtrack of a native export: the document's sound effects mixed by the engine, or a sound file, muxed into
//! the video by ffmpeg (`anim.export {audio}`), and `anim.soundtrack`, which writes that mix to a WAV file.
//!
//! The engine mixes the document's sound as the app does: the narration's lines that have a recording (the active
//! take, cleaned up as set, at the line's tempo) where the narration's layout places them, at the speech loudness;
//! every sound effect (built-in ones synthesised by [`splinx_audio::sfx`], files decoded); the sounds on the Music
//! track, looped as the bed and ducked under the voice; each at its place with its level, fades and volume envelope,
//! at its track's level, brought to the narration's loudness target and kept under its true-peak ceiling. Lines
//! without a recording need the app's voices, so a document exported from the app gets the app's whole mix instead:
//! the app hands `anim.export` its mixdown as `audio`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_audio::Audio;
use splinx_audio::mix::{Clip, Envelope, Program, Track};
use splinx_doc::Document;
use splinx_doc::mix::SoundTrack;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "anim.soundtrack",
        "Write Soundtrack",
        [],
        None,
        "{path: file .wav, from?: s (the work area's start, else 0), to?: s (the work area's end, else the animation's end)} the document's sound mixed as the app mixes it and as anim.export puts it under the video: the narration's recorded lines (active takes, cleaned up, at their tempo, placed by the narration's layout, brought to the speech loudness), the sound effects, and the sounds on the Music track (looped as the bed, ducked under the voice, the Music lane's points); each at its level, fades and envelope; the tracks' levels; the loudness target and true-peak ceiling; written as 48 kHz 32-bit float stereo. Lines without a recording are spoken by the app's voices only → {path, seconds, lines, unvoiced, effects, music, loudness: integrated LUFS, peak: dBFS}",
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

/// The audio crate's clean-up settings from a take's.
pub fn clean_of(c: &splinx_doc::mix::Clean) -> splinx_audio::clean::Clean {
    splinx_audio::clean::Clean {
        highpass: c.highpass,
        highpass_hz: c.highpass_hz,
        plosives: c.plosives,
        declick: c.declick,
        denoise: c.denoise,
        strength: c.strength,
        trim: c.trim,
        margin: c.margin,
    }
}

/// `a` played `tempo` times as fast, its pitch kept.
pub fn stretched(a: &Audio, tempo: f64) -> Audio {
    let mut w = splinx_audio::stretch::Wsola::new(a.rate);
    w.reset(0.0);
    let frames = (a.frames() as f64 / tempo).ceil() as usize;
    let mut out = vec![0.0f32; 2 * frames];
    let mut src = |at: i64, buf: &mut [f32]| {
        for (k, s) in buf.chunks_mut(2).enumerate() {
            let i = at + k as i64;
            let (l, r) = if i < 0 { (0.0, 0.0) } else { a.frame(i as usize) };
            s[0] = l;
            s[1] = r;
        }
    };
    w.process(&mut out, tempo, &mut src);
    let (l, r): (Vec<f32>, Vec<f32>) = out.chunks(2).map(|s| (s[0], s[1])).unzip();
    Audio::stereo(a.rate, l, r)
}

/// A sound made ready to play, as the app plays it: a take cleaned up (mono, at its own rate), then at `rate`,
/// stereo or mono, and sped up by `tempo` with its pitch kept. → (the sound, its own length in seconds before the
/// tempo, the seconds trimmed off its head).
pub fn prepared(mut a: Audio, clean: Option<&splinx_doc::mix::Clean>, rate: u32, tempo: f64) -> (Audio, f64, f64) {
    let mut trimmed = 0.0;
    if let Some(c) = clean {
        let mono: Vec<f32> = (0..a.frames())
            .map(|i| {
                let (l, r) = a.frame(i);
                if a.channels.len() > 1 { 0.5 * (l + r) } else { l }
            })
            .collect();
        let out = splinx_audio::clean::clean(&mono, a.rate, &clean_of(c));
        trimmed = out.kept.0;
        a = Audio::mono(a.rate, out.samples);
    }
    let seconds = a.seconds();
    let mut a = if a.rate == rate { a } else { a.resampled(rate) };
    a.channels.truncate(2);
    if tempo.is_finite() && tempo > 0.0 && (tempo - 1.0).abs() > 5e-4 {
        a = stretched(&a, tempo);
    }
    (a, seconds, trimmed)
}

/// A sound's integrated loudness (LUFS) as heard: a mono sound plays on both channels, as loud as the same in stereo.
pub fn loudness_of(a: &Audio) -> f64 {
    let l = splinx_audio::loudness::measure(a).integrated;
    if a.channels.len() == 1 { l + 10.0 * 2f64.log10() } else { l }
}

/// The document's sound as a program at [`RATE`], mixed as the app mixes it.
pub struct DocProgram {
    pub program: Program,
    /// Narration lines heard (their recordings), and lines without one (spoken by the app's voices only).
    pub lines: usize,
    pub unvoiced: usize,
    /// Sound effects, and sounds on the Music track.
    pub effects: usize,
    pub music: usize,
}

/// A narration recording's path: as written when absolute, else next to the document (`dir`).
fn resolve(file: &str, dir: Option<&Path>) -> PathBuf {
    let p = Path::new(file);
    match dir {
        Some(d) if p.is_relative() => d.join(p),
        _ => p.to_path_buf(),
    }
}

/// The document's sound as a program at [`RATE`] `end` seconds long (none when it has none): the narration's lines
/// that have a recording (the active take, cleaned up as set, at the line's tempo) placed by the narration's layout
/// and brought to the speech loudness; the sound effects on the Sound track; the sounds on the Music track looped as
/// the bed when the video is longer, ducked under the voice and shaped by the points drawn on the Music lane; each
/// with its level, fades and volume envelope. Recordings are looked up next to the document (`dir`) when relative.
pub fn program(doc: &Document, end: f64, dir: Option<&Path>) -> std::result::Result<Option<DocProgram>, String> {
    let Some(n) = doc.narration.as_deref() else { return Ok(None) };
    let r = f64::from(RATE);
    let mix = &n.mix;
    // the lines' recordings, decoded once each
    let mut voiced: Vec<Option<(Arc<Audio>, f64, f64)>> = Vec::with_capacity(n.lines.len());
    for l in &n.lines {
        let Some(f) = l.sound_file() else {
            voiced.push(None);
            continue;
        };
        let path = resolve(f, dir);
        #[cfg(not(target_arch = "wasm32"))]
        let a = splinx_audio::decode::decode_file(&path, None).map_err(|e| format!("line {}: {}: {e}", l.id, path.display()))?;
        #[cfg(target_arch = "wasm32")]
        let a: Audio = return Err(format!("{}: sound files are read in the desktop app", path.display()));
        let tempo = if l.tempo.is_finite() && l.tempo > 0.0 { l.tempo.clamp(0.25, 4.0) } else { 1.0 };
        let (a, seconds, _) = prepared(a, l.active_take().map(|t| &t.clean), RATE, tempo);
        let loud = loudness_of(&a);
        voiced.push(Some((Arc::new(a), seconds, loud)));
    }
    let length = |l: &splinx_doc::narration::Line| n.index(l.id).and_then(|i| voiced.get(i)?.as_ref()).map(|v| v.1);
    let (_, placed) = splinx_doc::narration::layout(n, &[], &[], &length);
    let mut clips = Vec::new();
    let mut voice: Vec<(i64, Arc<Vec<f32>>, f32)> = Vec::new();
    let (mut lines, mut unvoiced) = (0, 0);
    let envelope = |pts: &[splinx_doc::mix::Point], len: usize| {
        let env: Vec<(i64, f32)> = pts.iter().map(|p| ((p.t * r).round() as i64, p.db as f32)).collect();
        (!env.is_empty()).then(|| Arc::new(Envelope::from_points(&env, 0, len as i64, RATE / 100)))
    };
    for (l, p) in n.lines.iter().zip(&placed) {
        let Some((audio, _, loud)) = n.index(l.id).and_then(|i| voiced.get(i)?.clone()) else {
            unvoiced += usize::from(!l.text.trim().is_empty());
            continue;
        };
        lines += 1;
        let start = (p.start * r).round() as i64;
        let len = (((p.end - p.start) * r).round().max(0.0) as usize).min(audio.frames());
        let mut gain = 1.0f32;
        if mix.normalize && loud.is_finite() {
            gain *= splinx_audio::amplitude((mix.speech - loud).clamp(-24.0, 24.0) as f32);
        }
        voice.push((start, Arc::new(splinx_audio::duck::activity(&audio)), gain));
        clips.push(Clip {
            fade_in: (l.fade_in * r).round().max(0.0) as usize,
            fade_out: (l.fade_out * r).round().max(0.0) as usize,
            volume: envelope(&l.volume, len),
            ..Clip::new(Track::Narration, audio, start, 0, len, gain)
        });
    }
    // the effects and the music
    let (mut effects, mut music) = (0, 0);
    let mut beds: Vec<(Arc<Audio>, &splinx_doc::mix::Effect, f64)> = vec![];
    for e in &n.effects {
        let audio = Arc::new(effect_audio(&e.sound, RATE)?);
        let start = e.start_in(doc.animation.as_deref());
        if e.track == SoundTrack::Music {
            music += 1;
            beds.push((audio, e, start));
            continue;
        }
        effects += 1;
        let len = audio.frames();
        clips.push(Clip {
            fade_in: (e.fade_in * r).round().max(0.0) as usize,
            fade_out: (e.fade_out * r).round().max(0.0) as usize,
            volume: envelope(&e.volume, len),
            ..Clip::new(Track::Sound, audio, (start * r).round() as i64, 0, len, splinx_audio::amplitude(e.db as f32))
        });
    }
    let anim_length = doc.animation.as_deref().map_or(0.0, |a| a.range().1);
    for (audio, e, a, b, fade_in, fade_out) in bed(&beds, &n.music, anim_length, end) {
        let len = ((b - a) * r).round().max(0.0) as usize;
        let len = len.min(audio.frames());
        clips.push(Clip {
            fade_in: (fade_in * r).round().max(0.0) as usize,
            fade_out: (fade_out * r).round().max(0.0) as usize,
            volume: envelope(&e.volume, len),
            ..Clip::new(Track::Music, audio, (a * r).round() as i64, 0, len, splinx_audio::amplitude(e.db as f32))
        });
    }
    if clips.is_empty() && unvoiced == 0 {
        return Ok(None);
    }
    let frames = (end.max(0.0) * r).round() as u64;
    let mut p = Program::new(RATE, clips, frames);
    // the music: ducked under the voice, times the points drawn on its lane
    let d = &mix.duck;
    let duck = (d.on && !voice.is_empty()).then(|| {
        let dk =
            splinx_audio::duck::Duck { depth: d.depth as f32, attack: d.attack, release: d.release, lookahead: d.lookahead, ..Default::default() };
        splinx_audio::duck::envelope(&voice, RATE, frames, &dk)
    });
    let drawn = (!mix.music.is_empty()).then(|| {
        let pts: Vec<(i64, f32)> = mix.music.iter().map(|q| ((q.t * r).round() as i64, q.db as f32)).collect();
        Envelope::from_points(&pts, 0, frames as i64, RATE / 100)
    });
    p.tracks[Track::Music.index()] = match (duck, drawn) {
        (Some(a), Some(b)) => Some(Arc::new(a.times(&b))),
        (a, b) => a.or(b).map(Arc::new),
    };
    Ok(Some(DocProgram { program: p, lines, unvoiced, effects, music }))
}

/// The shortest music sound looped as a bed (seconds).
pub const BED_MIN: f64 = 8.0;

/// The music sounds through the video (`length` seconds): when the video runs past the bed (the last music sound, at
/// least [`BED_MIN`] long, lasting to within a second of the animation's end), the bed is looped with an equal-power
/// crossfade of `music.crossfade` seconds (when the narration's music loops); a sound still playing at the video's
/// end fades out over `music.fade_out` seconds and stops there. → (sound, effect, start, end, fade in, fade out).
#[allow(clippy::type_complexity)]
fn bed<'a>(
    beds: &[(Arc<Audio>, &'a splinx_doc::mix::Effect, f64)],
    music: &splinx_doc::narration::Music,
    anim_length: f64,
    length: f64,
) -> Vec<(Arc<Audio>, &'a splinx_doc::mix::Effect, f64, f64, f64, f64)> {
    let mut out: Vec<(Arc<Audio>, &splinx_doc::mix::Effect, f64, f64, f64, f64, bool)> =
        beds.iter().map(|(a, e, s)| (a.clone(), *e, *s, s + a.seconds(), e.fade_in, e.fade_out, false)).collect();
    let last = out.iter().enumerate().max_by(|a, b| a.1.3.total_cmp(&b.1.3)).map(|(i, _)| i);
    if let Some(i) = last
        && music.r#loop
        && out[i].3 < length - 0.05
        && out[i].3 >= anim_length - 1.0
        && out[i].3 - out[i].2 >= BED_MIN
    {
        let c = out[i].clone();
        let len = c.3 - c.2;
        let cf = music.crossfade.min(len / 3.0).max(0.0);
        if len - cf > 0.5 {
            out[i].5 = cf;
            let mut start = c.3 - cf;
            let mut k = 0;
            while start < length && k < 200 {
                out.push((c.0.clone(), c.1, start, start + len, cf, cf, true));
                start += len - cf;
                k += 1;
            }
            if let Some(l) = out.last_mut() {
                l.5 = 0.0;
            }
        }
    }
    for c in out.iter_mut() {
        if c.3 > length + 1e-6 && c.2 < length {
            c.3 = length;
            c.5 = music.fade_out.min(c.3 - c.2).max(0.0);
        }
    }
    out.into_iter().filter(|c| c.2 < length && !(c.6 && c.2 >= length)).map(|c| (c.0, c.1, c.2, c.3, c.4, c.5)).collect()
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

/// The document's mix from `from` to `to` seconds, or none without sound: brought to the narration's loudness
/// target (as measured over the whole mix, as the app does) and kept under its ceiling. → the mix and what went in.
pub fn mixdown_with(doc: &Document, from: f64, to: f64, dir: Option<&Path>) -> std::result::Result<Option<(Audio, DocProgram)>, String> {
    let end = to.max(doc.animation.as_deref().map_or(0.0, |a| a.range().1));
    let Some(mut dp) = program(doc, end, dir)? else { return Ok(None) };
    let mix = doc.narration.as_deref().map(|n| n.mix.clone()).unwrap_or_default();
    let g = gains(doc);
    let p = &mut dp.program;
    let whole = render(p, 0, p.end as usize, g);
    let loud = splinx_audio::loudness::measure(&whole);
    if loud.integrated.is_finite() {
        p.master = splinx_audio::amplitude(splinx_audio::loudness::gain_to(loud.integrated, mix.target).clamp(-30.0, 30.0) as f32);
    }
    let a = p.frames(from).max(0);
    let n = (p.frames(to) - a).max(0) as usize;
    let mut out = render(p, a, n, g);
    let mut m: Vec<f32> = out.channels[0].iter().zip(&out.channels[1]).flat_map(|(l, r)| [*l, *r]).collect();
    splinx_audio::loudness::limit(&mut m, RATE, mix.ceiling);
    out.channels = vec![m.iter().step_by(2).copied().collect(), m.iter().skip(1).step_by(2).copied().collect()];
    Ok(Some((out, dp)))
}

/// [`mixdown_with`] without recordings to look up next to a file.
pub fn mixdown(doc: &Document, from: f64, to: f64) -> std::result::Result<Option<Audio>, String> {
    Ok(mixdown_with(doc, from, to, None)?.map(|m| m.0))
}

/// Frames `from .. from + n` of `p` mixed (stereo).
fn render(p: &Program, from: i64, n: usize, gains: [f32; 3]) -> Audio {
    let stems = p.stems(from, n, gains);
    let (l, r): (Vec<f32>, Vec<f32>) = (0..n)
        .map(|i| (stems[0][2 * i] + stems[1][2 * i] + stems[2][2 * i], stems[0][2 * i + 1] + stems[1][2 * i + 1] + stems[2][2 * i + 1]))
        .unzip();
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
/// sound), a file, or the document's own mix (written to a temporary file; recordings looked up next to the
/// document, `dir`, when relative).
pub fn for_export(c: &str, doc: &Document, p: &Value, ext: &str, (from, to): (f64, f64), dir: Option<&Path>) -> Result<Option<Soundtrack>> {
    let asked = p.get("audio");
    if ext == "gif" || asked == Some(&Value::Bool(false)) || asked.is_some_and(Value::is_null) {
        return Ok(None);
    }
    if let Some(path) = asked.and_then(Value::as_str) {
        if !Path::new(path).is_file() {
            return Err(bad(c, format!("audio: no sound file {path}")));
        }
        return Ok(Some(Soundtrack {
            path: PathBuf::from(path),
            offset: from,
            temporary: p.get("audioTemporary").and_then(Value::as_bool) == Some(true),
            source: if p.get("audioTemporary").and_then(Value::as_bool) == Some(true) { "narration" } else { "file" },
        }));
    }
    if asked.is_some_and(|v| !v.is_boolean()) {
        return Err(bad(c, "audio: true (the document's sound), false, or a sound file's path"));
    }
    let Some((mix, _)) = mixdown_with(doc, from, to, dir).map_err(|e| bad(c, e))? else { return Ok(None) };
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
    let dir = s.doc()?.path.as_deref().and_then(|f| Path::new(f).parent()).map(Path::to_path_buf);
    let (mix, made) = match mixdown_with(&doc, from, to, dir.as_deref()).map_err(|e| bad(C, e))? {
        Some((m, dp)) => (m, Some(dp)),
        None => {
            let n = ((to - from) * f64::from(RATE)).round() as usize;
            (Audio::stereo(RATE, vec![0.0; n], vec![0.0; n]), None)
        }
    };
    std::fs::write(path, splinx_audio::decode::wav_f32(&mix)).map_err(|e| bad(C, format!("can't write {path}: {e}")))?;
    let peak = mix.channels.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
    let loud = splinx_audio::loudness::measure(&mix).integrated;
    Ok(json!({
        "path": path,
        "seconds": mix.seconds(),
        "lines": made.as_ref().map_or(0, |m| m.lines),
        "unvoiced": made.as_ref().map_or(0, |m| m.unvoiced),
        "effects": made.as_ref().map_or(0, |m| m.effects),
        "music": made.as_ref().map_or(0, |m| m.music),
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

    /// Power of `hz` in `a`'s left channel between `from` and `to` seconds (Goertzel), in dB.
    fn level(a: &splinx_audio::Audio, hz: f64, from: f64, to: f64) -> f64 {
        let (i, j) = ((from * 48_000.0) as usize, (to * 48_000.0) as usize);
        let w = std::f64::consts::TAU * hz / 48_000.0;
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for x in &a.channels[0][i..j] {
            let s0 = f64::from(*x) + 2.0 * w.cos() * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let p = (s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2).max(1e-30) / ((j - i) as f64).powi(2);
        10.0 * p.log10()
    }

    /// Without the app: the narration's recorded lines where the layout places them at the speech loudness, the
    /// music ducked under them and faded at the video's end, the whole at the loudness target under the ceiling.
    #[test]
    fn the_soundtrack_mixes_recorded_narration_and_music_without_the_app() {
        let dir = std::env::temp_dir().join(format!("splinx-narration-mix-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tone = |name: &str, hz: f32, seconds: f32, amp: f32| {
            let n = (48_000.0 * seconds) as usize;
            let x: Vec<f32> = (0..n).map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin()).collect();
            let p = dir.join(name);
            std::fs::write(&p, splinx_audio::decode::wav_f32(&splinx_audio::Audio::mono(48_000, x))).unwrap();
            p.to_str().unwrap().to_string()
        };
        let (voice, music) = (tone("voice.wav", 1000.0, 1.5, 0.05), tone("music.wav", 200.0, 12.0, 0.3));
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        s.execute("anim.settings", &json!({"duration": 9})).unwrap();
        for text in ["one line", "two lines", "three lines"] {
            s.execute("narration.add", &json!({"text": text, "file": voice})).unwrap();
        }
        s.execute("narration.add", &json!({"text": "spoken by a voice"})).unwrap();
        s.execute("anim.sound", &json!({"sound": music, "t": 0, "track": "music"})).unwrap();
        let wav = dir.join("mix.wav");
        let r = s.execute("anim.soundtrack", &json!({"path": wav.to_str().unwrap()})).unwrap();
        assert_eq!((r["lines"].as_u64(), r["unvoiced"].as_u64(), r["music"].as_u64(), r["effects"].as_u64()), (Some(3), Some(1), Some(1), Some(0)));
        assert!((r["loudness"].as_f64().unwrap() + 16.0).abs() < 0.6, "at the −16 LUFS target: {r}");
        assert!(r["peak"].as_f64().unwrap() <= -0.9, "under the ceiling: {r}");
        let mix = splinx_audio::decode::decode(&std::fs::read(&wav).unwrap()).unwrap();
        // where the mix places the lines: by their recordings' lengths
        let ids: Vec<u64> =
            s.execute("narration.list", &json!({})).unwrap()["lines"].as_array().unwrap().iter().map(|l| l["id"].as_u64().unwrap()).collect();
        let lengths: serde_json::Map<String, serde_json::Value> = ids[..3].iter().map(|id| (id.to_string(), json!(1.5))).collect();
        let lines = s.execute("narration.layout", &json!({"lengths": lengths})).unwrap()["lines"].clone();
        let (a, b) = (lines[0]["start"].as_f64().unwrap(), lines[2]["end"].as_f64().unwrap());
        // the voice where its lines are, quiet after them
        let mid = a + 0.5;
        assert!(level(&mix, 1000.0, mid, mid + 0.4) > level(&mix, 1000.0, b + 1.0, b + 1.4) + 30.0);
        // the music ducked while the voice speaks, back up after, faded out at the end
        let (under, free) = (level(&mix, 200.0, mid, mid + 0.4), level(&mix, 200.0, b + 1.0, b + 1.4));
        assert!(free - under > 5.0, "ducked by {} dB", free - under);
        assert!(free - level(&mix, 200.0, 8.6, 8.9) > 6.0, "faded at the end");
        // the voice at the speech loudness: a recording ten times as loud mixes the same
        let loud = tone("loud.wav", 1000.0, 1.5, 0.5);
        let id = lines[0]["id"].as_u64().unwrap();
        s.execute("narration.take.add", &json!({"id": id, "file": loud})).unwrap();
        s.execute("anim.soundtrack", &json!({"path": wav.to_str().unwrap()})).unwrap();
        let again = splinx_audio::decode::decode(&std::fs::read(&wav).unwrap()).unwrap();
        assert!((level(&again, 1000.0, mid, mid + 0.4) - level(&mix, 1000.0, mid, mid + 0.4)).abs() < 1.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
