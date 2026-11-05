//! Check the voices: `cargo run -p splinx-voice --example voice_check [system|openai|elevenlabs] ["text"]` makes the
//! sentence's sound (keys from OPENAI_API_KEY / ELEVENLABS_API_KEY) and reports it; with `--play`, plays it.
use splinx_voice::Talk;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let engine = args.first().map_or("system", String::as_str);
    let text = args.get(1).map_or("The smoke rises inside the glass case, and the fog rolls next to it.", String::as_str);
    let key = |v: &str| std::env::var(v).unwrap_or_default();
    let talk = match engine {
        "openai" => Talk::OpenAi { key: key("OPENAI_API_KEY"), model: "gpt-4o-mini-tts".into(), voice: "coral".into(), speed: 1.0 },
        "elevenlabs" => Talk::ElevenLabs { key: key("ELEVENLABS_API_KEY"), voice: "21m00Tcm4TlvDq8ikWAM".into(), model: "eleven_flash_v2_5".into() },
        _ => Talk::System { voice: String::new(), rate: 1.0 },
    };
    let t0 = std::time::Instant::now();
    match splinx_voice::speaker::synth(&talk, text) {
        Ok(pcm) => {
            println!("{engine}: {:.2} s of sound at {} Hz, made in {:.2} s, level {:.2}", pcm.seconds(), pcm.rate, t0.elapsed().as_secs_f64(), splinx_voice::level(&pcm.samples));
            if args.iter().any(|a| a == "--play") {
                let player = splinx_voice::audio::Player::start().expect("speakers");
                player.queue().push(&pcm);
                while player.queue().pending() > 0.0 {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        }
        Err(e) => println!("{engine}: {e}"),
    }
}
