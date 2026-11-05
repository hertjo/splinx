//! Check the voices and local dictation without a microphone.
//!
//! - `cargo run -p splinx-voice --example voice_check -- say [system|openai|elevenlabs] ["text"] [--play]` makes the
//!   sentence's sound (keys from OPENAI_API_KEY / ELEVENLABS_API_KEY) and reports it; `--play` plays it.
//! - `cargo run -p splinx-voice --example voice_check -- hear <models folder> [fast|good|best] ["text"]` speaks the
//!   sentence in the system voice and has the local Whisper model (downloaded if missing) write down what it heard.
use splinx_voice::{Context, Listen, Talk};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let result = match arg(0) {
        Some("hear") => hear(
            arg(1).unwrap_or("models"),
            arg(2).unwrap_or("fast"),
            arg(3).unwrap_or("Make the smoke rise higher inside the glass case, then render it ray traced."),
        ),
        _ => say(
            arg(1).unwrap_or("system"),
            arg(2).unwrap_or("The smoke rises inside the glass case, and the fog rolls next to it."),
            args.iter().any(|a| a == "--play"),
        ),
    };
    if let Err(e) = result {
        println!("failed: {e}");
    }
}

fn say(engine: &str, text: &str, play: bool) -> Result<(), String> {
    let key = |v: &str| std::env::var(v).unwrap_or_default();
    let talk = match engine {
        "openai" => Talk::OpenAi { key: key("OPENAI_API_KEY"), model: "gpt-4o-mini-tts".into(), voice: "coral".into(), speed: 1.0 },
        "elevenlabs" => Talk::ElevenLabs { key: key("ELEVENLABS_API_KEY"), voice: "21m00Tcm4TlvDq8ikWAM".into(), model: "eleven_flash_v2_5".into() },
        _ => Talk::System { voice: String::new(), rate: 1.0 },
    };
    let t0 = std::time::Instant::now();
    let pcm = splinx_voice::speaker::synth(&talk, text)?;
    println!(
        "{engine}: {:.2} s of sound at {} Hz, made in {:.2} s, level {:.2}",
        pcm.seconds(),
        pcm.rate,
        t0.elapsed().as_secs_f64(),
        splinx_voice::level(&pcm.samples)
    );
    if play {
        let player = splinx_voice::audio::Player::start()?;
        player.queue().push(&pcm);
        while player.queue().pending() > 0.0 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    Ok(())
}

fn hear(dir: &str, id: &str, text: &str) -> Result<(), String> {
    let m = splinx_voice::local::model(id).ok_or("models: fast, good, best")?;
    let dir = std::path::Path::new(dir);
    if !splinx_voice::local::downloaded(dir, m) {
        println!("downloading {} ({} MB)…", m.name, m.mb);
        let t0 = std::time::Instant::now();
        splinx_voice::local::download(dir, m, &Default::default())?;
        println!("downloaded in {:.0} s", t0.elapsed().as_secs_f64());
    }
    let pcm = splinx_voice::system::speak(text, "", 1.0)?;
    let listen = Listen::Local { model: splinx_voice::local::path(dir, m), english: m.english };
    let cx = Context { words: vec!["Splinx".into(), "ray traced".into()], ..Default::default() };
    for round in ["first (loads the model)", "second"] {
        let t0 = std::time::Instant::now();
        let heard = splinx_voice::transcribe(&listen, &pcm, &cx)?;
        println!("{round}: {:.2} s for {:.1} s of speech: {heard:?}", t0.elapsed().as_secs_f64(), pcm.seconds());
    }
    splinx_voice::local::unload();
    Ok(())
}
