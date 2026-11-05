//! The computer's own voice: macOS `say`, Windows' speech synthesizer (System.Speech, through PowerShell), elsewhere
//! `espeak-ng` (or `espeak`). Each writes a WAV file that is read back, so it plays through the same queue (and stops
//! the same way) as any other voice.

use std::path::PathBuf;
use std::process::Command;

use crate::{Pcm, wav};

/// The engine here, if any.
pub fn available() -> bool {
    engine().is_some()
}

fn engine() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        return Some("say");
    }
    if cfg!(windows) {
        return Some("sapi");
    }
    ["espeak-ng", "espeak"].into_iter().find(|e| Command::new(e).arg("--version").output().is_ok_and(|o| o.status.success()))
}

fn scratch() -> PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("splinx-voice-{}-{n}.wav", std::process::id()))
}

/// `text` in the system voice (`voice` a name it knows, empty for the default; `rate` 1 is normal).
pub fn speak(text: &str, voice: &str, rate: f32) -> Result<Pcm, String> {
    let out = scratch();
    let rate = rate.clamp(0.5, 2.0);
    let status = match engine() {
        Some("say") => {
            let mut c = Command::new("say");
            c.arg("-o").arg(&out).arg("--data-format=LEI16@22050").arg("-r").arg(format!("{}", (180.0 * rate).round()));
            if !voice.is_empty() {
                c.arg("-v").arg(voice);
            }
            c.arg("--").arg(text).status()
        }
        Some("sapi") => {
            // the text goes in through an environment variable, so no quoting can break the script
            let script = format!(
                "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; {} $s.Rate = {}; $s.SetOutputToWaveFile('{}'); $s.Speak($env:SPLINX_SAY); $s.Dispose()",
                if voice.is_empty() { String::new() } else { format!("$s.SelectVoice('{}');", voice.replace('\'', "''")) },
                ((rate - 1.0) * 10.0).round().clamp(-10.0, 10.0),
                out.display().to_string().replace('\'', "''")
            );
            Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).env("SPLINX_SAY", text).status()
        }
        Some(e) => {
            let mut c = Command::new(e);
            c.arg("-w").arg(&out).arg("-s").arg(format!("{}", (175.0 * rate).round()));
            if !voice.is_empty() {
                c.arg("-v").arg(voice);
            }
            c.arg("--").arg(text).status()
        }
        None => return Err("this computer has no speech engine (install espeak-ng)".into()),
    };
    let ok = status.map_err(|e| format!("the system voice didn't start: {e}"))?.success();
    let bytes = std::fs::read(&out);
    let _ = std::fs::remove_file(&out);
    if !ok {
        return Err("the system voice failed".into());
    }
    wav::decode(&bytes.map_err(|e| e.to_string())?)
}

/// The voices the system has (names to pass to [`speak`]).
pub fn voices() -> Vec<String> {
    let run =
        |c: &mut Command| c.output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    match engine() {
        // "Samantha            en_US    # Hello! My name is Samantha."
        Some("say") => run(Command::new("say").args(["-v", "?"]))
            .lines()
            .filter_map(|l| {
                let (name, rest) = l.split_once('#')?.0.trim_end().rsplit_once(char::is_whitespace)?;
                rest.starts_with("en").then(|| name.trim().to_string())
            })
            .collect(),
        Some("sapi") => run(Command::new("powershell").args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | % { $_.VoiceInfo.Name }",
        ]))
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect(),
        _ => vec![],
    }
}
