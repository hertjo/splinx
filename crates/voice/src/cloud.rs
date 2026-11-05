//! Speech services over HTTPS: speech to text from Wispr Flow, OpenAI or ElevenLabs, and voices from OpenAI or
//! ElevenLabs. Each call blocks (run it off the UI thread) and says what went wrong in words.

use std::time::Duration;

use serde_json::{Value, json};

use crate::{Context, Listen, Pcm, SPEECH_RATE, Talk, wav};

/// What a service may take before it counts as down.
const TIMEOUT: Duration = Duration::from_secs(60);

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).http_status_as_error(false).build().into()
}

/// A failed reply's message: the service's own (its JSON `error.message`, `detail.message` or `message`), else the
/// status.
fn failure(service: &str, status: u16, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let msg = [v.pointer("/error/message"), v.pointer("/detail/message"), v.pointer("/detail"), v.pointer("/message"), v.pointer("/error")]
        .into_iter()
        .flatten()
        .find_map(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| body.chars().take(160).collect());
    match status {
        401 | 403 => format!("{service} didn't accept the API key ({msg})"),
        429 => format!("{service} is rate limiting or out of credit ({msg})"),
        _ => format!("{service}: {status} {msg}"),
    }
}

fn read(service: &str, resp: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Vec<u8>, String> {
    let mut resp = resp.map_err(|e| format!("couldn't reach {service}: {e}"))?;
    let status = resp.status().as_u16();
    let bytes = resp.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(|e| format!("{service}: {e}"))?;
    if status >= 300 {
        return Err(failure(service, status, &String::from_utf8_lossy(&bytes)));
    }
    Ok(bytes)
}

/// A multipart/form-data body: text fields, and one file.
fn multipart(fields: &[(&str, &str)], file: (&str, &str, &str, &[u8])) -> (String, Vec<u8>) {
    let boundary = format!("splinx{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    let (name, filename, mime, data) = file;
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn text_of(service: &str, bytes: &[u8]) -> Result<String, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("{service}: {e}"))?;
    v.get("text").and_then(Value::as_str).map(|s| s.trim().to_string()).ok_or_else(|| format!("{service} sent no text"))
}

/// What was said in `pcm` (any rate; sent at 16 kHz), with `cx` to help.
pub fn transcribe(listen: &Listen, pcm: &Pcm, cx: &Context) -> Result<String, String> {
    let audio = wav::encode(&pcm.resampled(SPEECH_RATE));
    match listen {
        Listen::Wispr { key } => {
            // Flow formats for a prompt to an AI ("ai"), spells the dictionary's words, and reads the conversation
            let messages: Vec<Value> = cx
                .conversation
                .iter()
                .rev()
                .take(6)
                .rev()
                .map(|(role, text)| json!({"role": role, "content": text.chars().take(2000).collect::<String>()}))
                .collect();
            let body = json!({
                "audio": base64(&audio),
                "language": [],
                "context": {
                    "app": {"type": "ai"},
                    "dictionary_context": cx.words,
                    "textbox_contents": {"before_text": cx.before, "selected_text": "", "after_text": ""},
                    "conversation": {"id": "splinx-agent", "participants": [], "messages": messages},
                },
            });
            let resp = agent()
                .post("https://platform-api.wisprflow.ai/api/v1/dash/api")
                .header("Authorization", &format!("Bearer {key}"))
                .header("Content-Type", "application/json")
                .send(body.to_string().as_bytes());
            text_of("Wispr Flow", &read("Wispr Flow", resp)?)
        }
        Listen::OpenAi { key, model } => {
            // the prompt carries the words to spell (and the text before, for style)
            let prompt =
                format!("{} {}", cx.words.join(", "), cx.before.chars().rev().take(300).collect::<String>().chars().rev().collect::<String>());
            let (ct, body) =
                multipart(&[("model", model), ("response_format", "json"), ("prompt", prompt.trim())], ("file", "speech.wav", "audio/wav", &audio));
            let resp = agent()
                .post("https://api.openai.com/v1/audio/transcriptions")
                .header("Authorization", &format!("Bearer {key}"))
                .header("Content-Type", &ct)
                .send(&body[..]);
            text_of("OpenAI", &read("OpenAI", resp)?)
        }
        Listen::ElevenLabs { key } => {
            let (ct, body) = multipart(&[("model_id", "scribe_v1"), ("tag_audio_events", "false")], ("file", "speech.wav", "audio/wav", &audio));
            let resp =
                agent().post("https://api.elevenlabs.io/v1/speech-to-text").header("xi-api-key", key).header("Content-Type", &ct).send(&body[..]);
            text_of("ElevenLabs", &read("ElevenLabs", resp)?)
        }
        Listen::Local { .. } => Err("local speech to text isn't a cloud service".into()),
    }
}

/// `text` spoken by a cloud voice (`Talk::System` isn't one: see [`crate::system`]).
pub fn speak(talk: &Talk, text: &str) -> Result<Pcm, String> {
    match talk {
        Talk::OpenAi { key, model, voice, speed } => {
            let body = json!({"model": model, "voice": voice, "input": text, "response_format": "pcm", "speed": speed.clamp(0.25, 4.0)});
            let resp = agent()
                .post("https://api.openai.com/v1/audio/speech")
                .header("Authorization", &format!("Bearer {key}"))
                .header("Content-Type", "application/json")
                .send(body.to_string().as_bytes());
            // 24 kHz, 16-bit little-endian, mono
            Ok(wav::from_pcm16(&read("OpenAI", resp)?, 24_000))
        }
        Talk::ElevenLabs { key, voice, model } => {
            let body = json!({"text": text, "model_id": model});
            let url = format!("https://api.elevenlabs.io/v1/text-to-speech/{voice}?output_format=pcm_24000");
            let resp = agent().post(&url).header("xi-api-key", key).header("Content-Type", "application/json").send(body.to_string().as_bytes());
            Ok(wav::from_pcm16(&read("ElevenLabs", resp)?, 24_000))
        }
        Talk::System { .. } => Err("the system voice isn't a cloud voice".into()),
    }
}

/// Standard base64 (with padding).
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn a_service_error_says_what_it_was() {
        assert_eq!(failure("OpenAI", 401, r#"{"error":{"message":"Incorrect API key"}}"#), "OpenAI didn't accept the API key (Incorrect API key)");
        assert_eq!(failure("ElevenLabs", 500, r#"{"detail":{"message":"busy"}}"#), "ElevenLabs: 500 busy");
    }

    #[test]
    fn a_multipart_body_carries_its_fields_and_file() {
        let (ct, body) = multipart(&[("model", "m")], ("file", "a.wav", "audio/wav", b"RIFF"));
        let b = String::from_utf8_lossy(&body);
        let boundary = ct.split("boundary=").nth(1).unwrap();
        assert!(b.starts_with(&format!("--{boundary}\r\n")));
        assert!(b.contains("name=\"model\"\r\n\r\nm\r\n") && b.contains("filename=\"a.wav\"") && b.ends_with(&format!("RIFF\r\n--{boundary}--\r\n")));
    }
}
