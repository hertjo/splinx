//! `anim.mixSounds`: sound files and built-in effects placed on the narration, sound and music tracks, mixed as the
//! app mixes its narration: voices brought to one speech loudness, the music ducked under the voice, the whole
//! brought to a loudness target and kept under a true-peak ceiling. Script exports (`sx.Anim(…).mp4()` with sounds
//! and voiceovers) use it for their soundtrack instead of a filter graph of one input per clip.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_audio::Audio;
use splinx_audio::mix::{Clip, Program, Track};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "anim.mixSounds",
        "Mix Sounds",
        [],
        None,
        "{path: file .wav, seconds: the mix's length, clips: [{path (a sound file) | sound: builtin:<whoosh|impact|chime|riser|click|tick>, start: s, offset?: s into the file, end?: s on the timeline (default: the file's end), volume?: gain (1 as recorded), track?: narration|sound|music (default sound), fadeIn?: s, fadeOut?: s}], normalize?: bool (voices to one speech loudness, default true), speech?: LUFS (-18), duck?: bool | {depth: dB (8), attack: s, release: s, lookahead: s} (the music under the voice, default on), target?: LUFS (-16; null: no loudness change), ceiling?: dBTP (-1)} the clips mixed and written as 48 kHz 32-bit float stereo → {path, seconds, clips, loudness: integrated LUFS, peak: dBFS, ducked: bool}",
        always,
        mix
    )]
}

/// The rate the clips are mixed at.
const RATE: u32 = super::anim_sound::RATE;

fn num(c: &str, v: &Value, key: &str, default: f64) -> Result<f64> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(x) => x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| bad(c, format!("{key}: a number"))),
    }
}

fn mix(_s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.mixSounds";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "path (a .wav file) is required"))?;
    let seconds = num(C, p, "seconds", f64::NAN)?;
    if !(seconds.is_finite() && seconds > 0.0 && seconds <= 6.0 * 3600.0) {
        return Err(bad(C, "seconds: the mix's length, above 0 (at most 6 hours)"));
    }
    let list = p.get("clips").and_then(Value::as_array).ok_or_else(|| bad(C, "clips: a list of {path | sound, start, …}"))?;
    let r = f64::from(RATE);
    let end = (seconds * r).round() as u64;
    // each file decoded once, however often it plays
    let mut decoded: HashMap<String, (Arc<Audio>, f64)> = HashMap::new();
    let normalize = p.get("normalize").and_then(Value::as_bool).unwrap_or(true);
    let speech = num(C, p, "speech", -18.0)?;
    let (mut clips, mut voice) = (Vec::with_capacity(list.len()), vec![]);
    for (i, c) in list.iter().enumerate() {
        let source = match (c.get("path").and_then(Value::as_str), c.get("sound").and_then(Value::as_str)) {
            (Some(f), _) => f.to_string(),
            (None, Some(s)) => {
                if s.starts_with("builtin:") {
                    s.to_string()
                } else {
                    format!("builtin:{s}")
                }
            }
            _ => return Err(bad(C, format!("clips[{i}]: a path or a sound"))),
        };
        if !source.starts_with("builtin:") && !Path::new(&source).is_file() {
            return Err(bad(C, format!("clips[{i}]: no sound file {source}")));
        }
        let (audio, loudness) = match decoded.get(&source) {
            Some(a) => a.clone(),
            None => {
                let a = Arc::new(super::anim_sound::effect_audio(&source, RATE).map_err(|e| bad(C, format!("clips[{i}]: {e}")))?);
                let l = splinx_audio::loudness::measure(&a).integrated;
                decoded.insert(source.clone(), (a.clone(), l));
                (a, l)
            }
        };
        let track = match c.get("track").and_then(Value::as_str) {
            None => Track::Sound,
            Some(t) => Track::parse(t).ok_or_else(|| bad(C, format!("clips[{i}].track: narration, sound or music, not {t}")))?,
        };
        let start_s = num(C, c, "start", 0.0)?;
        let offset_s = num(C, c, "offset", 0.0)?.max(0.0);
        let start = (start_s * r).round() as i64;
        let offset = ((offset_s * r).round() as usize).min(audio.frames());
        let mut len = audio.frames() - offset;
        if let Some(e) = c.get("end").and_then(Value::as_f64).filter(|e| e.is_finite()) {
            len = len.min(((e - start_s) * r).round().max(0.0) as usize);
        }
        let mut gain = num(C, c, "volume", 1.0)?.max(0.0) as f32;
        if track == Track::Narration && normalize && loudness.is_finite() {
            gain *= splinx_audio::amplitude((speech - loudness).clamp(-24.0, 24.0) as f32);
        }
        if track == Track::Narration {
            voice.push((start - offset as i64, Arc::new(splinx_audio::duck::activity(&audio)), gain));
        }
        clips.push(Clip {
            fade_in: (num(C, c, "fadeIn", 0.0)?.max(0.0) * r).round() as usize,
            fade_out: (num(C, c, "fadeOut", 0.0)?.max(0.0) * r).round() as usize,
            ..Clip::new(track, audio, start, offset, len, gain)
        });
    }
    let mut prog = Program::new(RATE, clips, end);
    // the music ducked under the voice
    let base = splinx_audio::duck::Duck::default();
    let duck = match p.get("duck") {
        None | Some(Value::Bool(true)) | Some(Value::Null) => Some(base),
        Some(Value::Bool(false)) => None,
        Some(d @ Value::Object(_)) => Some(splinx_audio::duck::Duck {
            depth: num(C, d, "depth", f64::from(base.depth))? as f32,
            attack: num(C, d, "attack", base.attack)?,
            release: num(C, d, "release", base.release)?,
            lookahead: num(C, d, "lookahead", base.lookahead)?,
            ..base
        }),
        Some(_) => return Err(bad(C, "duck: true, false or {depth, attack, release, lookahead}")),
    };
    let ducked = duck.is_some() && !voice.is_empty() && prog.clips.iter().any(|c| c.track == Track::Music);
    if let Some(d) = duck.filter(|_| ducked) {
        prog.tracks[Track::Music.index()] = Some(Arc::new(splinx_audio::duck::envelope(&voice, RATE, end, &d)));
    }
    let n = end as usize;
    let render = |p: &Program| -> Vec<f32> {
        let s = p.stems(0, n, [1.0; 3]);
        (0..s[0].len()).map(|i| s[0][i] + s[1][i] + s[2][i]).collect()
    };
    // the loudness target over the whole mix, then the true-peak ceiling
    let target = match p.get("target") {
        Some(Value::Null) => None,
        _ => Some(num(C, p, "target", -16.0)?),
    };
    if let Some(t) = target {
        let flat = render(&prog);
        let loud = splinx_audio::loudness::measure(&interleaved(&flat)).integrated;
        if loud.is_finite() {
            prog.master = splinx_audio::amplitude(splinx_audio::loudness::gain_to(loud, t).clamp(-30.0, 30.0) as f32);
        }
    }
    let mut m = render(&prog);
    splinx_audio::loudness::limit(&mut m, RATE, num(C, p, "ceiling", -1.0)?);
    let out = interleaved(&m);
    std::fs::write(path, splinx_audio::decode::wav_f32(&out)).map_err(|e| bad(C, format!("can't write {path}: {e}")))?;
    let peak = m.iter().fold(0.0f32, |a, x| a.max(x.abs()));
    let loud = splinx_audio::loudness::measure(&out).integrated;
    Ok(json!({
        "path": path,
        "seconds": out.seconds(),
        "clips": list.len(),
        "loudness": if loud.is_finite() { json!((loud * 10.0).round() / 10.0) } else { Value::Null },
        "peak": if peak > 0.0 { json!((f64::from(splinx_audio::db(peak)) * 10.0).round() / 10.0) } else { Value::Null },
        "ducked": ducked,
    }))
}

/// Interleaved stereo samples as audio at [`RATE`].
fn interleaved(x: &[f32]) -> Audio {
    let (l, r): (Vec<f32>, Vec<f32>) = x.chunks(2).map(|f| (f[0], f[1])).unzip();
    Audio::stereo(RATE, l, r)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn tone(path: &std::path::Path, hz: f32, seconds: f32, amp: f32) {
        let n = (48_000.0 * seconds) as usize;
        let x: Vec<f32> = (0..n).map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin()).collect();
        std::fs::write(path, splinx_audio::decode::wav_f32(&splinx_audio::Audio::stereo(48_000, x.clone(), x))).unwrap();
    }

    fn rms(a: &splinx_audio::Audio, from: f64, to: f64) -> f32 {
        let (i, j) = ((from * 48_000.0) as usize, (to * 48_000.0) as usize);
        (a.channels[0][i..j].iter().map(|v| v * v).sum::<f32>() / (j - i) as f32).sqrt()
    }

    /// Music under a voice line: turned down while the voice speaks, back up after; the mix at the target loudness
    /// under the ceiling; a built-in effect by name.
    #[test]
    fn a_mix_ducks_the_music_and_meets_its_targets() {
        let dir = std::env::temp_dir().join(format!("splinx-audio-mix-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (voice, music_f, out) = (dir.join("voice.wav"), dir.join("music.wav"), dir.join("mix.wav"));
        tone(&voice, 440.0, 1.0, 0.3);
        tone(&music_f, 110.0, 4.0, 0.3);
        let mut s = Session::new();
        let mixed = |s: &mut Session, duck: bool| {
            s.execute(
                "anim.mixSounds",
                &json!({"path": out, "seconds": 4.0, "duck": duck, "target": null, "normalize": false, "clips": [
                    {"path": music_f, "start": 0.0, "track": "music"},
                    {"path": voice, "start": 1.5, "track": "narration"},
                    {"sound": "chime", "start": 3.0, "volume": 0.5},
                ]}),
            )
            .unwrap();
            splinx_audio::decode::decode_file(&out, None).unwrap()
        };
        let plain = mixed(&mut s, false);
        let ducked = mixed(&mut s, true);
        // the two differ only by the music's gain: nothing before the voice, about 8 dB down while it speaks
        let diff = |from: f64, to: f64| {
            let (i, j) = ((from * 48_000.0) as usize, (to * 48_000.0) as usize);
            let d: f32 = (i..j).map(|k| (plain.channels[0][k] - ducked.channels[0][k]).powi(2)).sum();
            (d / (j - i) as f32).sqrt()
        };
        assert!(diff(0.2, 1.0) < 1e-3, "{}", diff(0.2, 1.0));
        let music = rms(&plain, 0.2, 1.0);
        let down = 1.0 - diff(1.8, 2.4) / music;
        assert!((down - 10f32.powf(-8.0 / 20.0)).abs() < 0.05, "music at {down} under the voice");
        assert!(diff(3.6, 3.9) < diff(1.8, 2.4) * 0.5, "back up after the voice");
        let r = s
            .execute(
                "anim.mixSounds",
                &json!({"path": out, "seconds": 4.0, "clips": [
            {"path": music_f, "start": 0.0, "track": "music"}, {"path": voice, "start": 1.5, "track": "narration"}]}),
            )
            .unwrap();
        assert_eq!(r["ducked"], true);
        assert!((r["loudness"].as_f64().unwrap() + 16.0).abs() < 1.0, "{r}");
        assert!(r["peak"].as_f64().unwrap() <= -0.9, "{r}");
        assert!(s.execute("anim.mixSounds", &json!({"path": out, "seconds": 1, "clips": [{"sound": "boom", "start": 0}]})).is_err());
        assert!(s.execute("anim.mixSounds", &json!({"path": out, "seconds": 1, "clips": [{"path": "/no/such.wav", "start": 0}]})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
