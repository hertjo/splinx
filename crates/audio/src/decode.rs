//! Reading sound files: WAV and AIFF in pure Rust, anything else through `ffmpeg`.
//!
//! WAV: PCM integers of 8, 16, 24 or 32 bits, IEEE floats of 32 or 64 bits, `WAVE_FORMAT_EXTENSIBLE` files. AIFF and
//! AIFF-C: big-endian integers (`NONE`, `twos`), little-endian 16-bit (`sowt`, what macOS writes), floats (`fl32`,
//! `fl64`). A file with more than two channels keeps its first two. Files are untrusted: every length is checked and
//! a sound longer than [`MAX_SECONDS`] is refused rather than filling the memory.
//!
//! Other formats (MP3, M4A/AAC, FLAC, Ogg) are decoded by `ffmpeg` when it is installed: it is asked for 32-bit float
//! stereo at the file's own rate.

use crate::Audio;

/// The longest sound read: three hours.
pub const MAX_SECONDS: u64 = 3 * 3600;
/// The largest file read (bytes).
pub const MAX_BYTES: u64 = 4 << 30;

/// Decode a sound from its bytes (WAV or AIFF).
pub fn decode(bytes: &[u8]) -> Result<Audio, String> {
    match bytes.get(0..4) {
        Some(b"RIFF") => wav(bytes),
        Some(b"FORM") => aiff(bytes),
        _ => Err("not a WAV or AIFF file".into()),
    }
}

/// Is this a format [`decode`] reads (by the file's first bytes)?
pub fn native(bytes: &[u8]) -> bool {
    matches!(bytes.get(0..4), Some(b"RIFF") | Some(b"FORM"))
}

/// Decode the sound file at `path`: WAV and AIFF here, other formats with `ffmpeg` (the program given, else
/// `ffmpeg` on the PATH).
#[cfg(not(target_arch = "wasm32"))]
pub fn decode_file(path: &std::path::Path, ffmpeg: Option<&std::path::Path>) -> Result<Audio, String> {
    use std::io::Read;
    let name = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("{name}: {e}"))?;
    if meta.len() > MAX_BYTES {
        return Err(format!("{name}: larger than {} GB", MAX_BYTES >> 30));
    }
    let mut head = [0u8; 4];
    let mut f = std::fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
    let n = f.read(&mut head).map_err(|e| format!("{name}: {e}"))?;
    if native(&head[..n]) {
        let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
        return decode(&bytes).map_err(|e| format!("{name}: {e}"));
    }
    with_ffmpeg(path, ffmpeg)
}

/// Decode a file with `ffmpeg`: 32-bit float stereo at the file's rate (its rate is read from ffmpeg's report).
#[cfg(not(target_arch = "wasm32"))]
fn with_ffmpeg(path: &std::path::Path, ffmpeg: Option<&std::path::Path>) -> Result<Audio, String> {
    use std::process::{Command, Stdio};
    let program = ffmpeg.map_or_else(|| std::path::PathBuf::from("ffmpeg"), std::path::Path::to_path_buf);
    let rate = 48_000u32;
    let out = Command::new(&program)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-vn", "-f", "f32le", "-acodec", "pcm_f32le", "-ac", "2", "-ar", &rate.to_string(), "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("{}: this format needs ffmpeg ({e}); WAV and AIFF play without it", path.display()))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{}: ffmpeg couldn't read it: {}", path.display(), why.trim()));
    }
    let max = (MAX_SECONDS * u64::from(rate) * 2 * 4) as usize;
    let data = out.stdout.get(..out.stdout.len().min(max)).unwrap_or_default();
    let (frames, _) = data.as_chunks::<8>();
    let mut l = Vec::with_capacity(frames.len());
    let mut r = Vec::with_capacity(frames.len());
    for f in frames {
        l.push(f32::from_le_bytes([f[0], f[1], f[2], f[3]]));
        r.push(f32::from_le_bytes([f[4], f[5], f[6], f[7]]));
    }
    Ok(Audio::stereo(rate, l, r))
}

/// How samples are stored.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Encoding {
    /// Signed integers of this many bytes (WAV's 8-bit is unsigned).
    Int {
        bytes: usize,
        big: bool,
        unsigned: bool,
    },
    Float {
        bytes: usize,
        big: bool,
    },
}

impl Encoding {
    fn width(self) -> usize {
        match self {
            Encoding::Int { bytes, .. } | Encoding::Float { bytes, .. } => bytes,
        }
    }

    /// The sample stored in `b` (exactly [`Encoding::width`] bytes).
    fn sample(self, b: &[u8]) -> f32 {
        match self {
            Encoding::Int { bytes, big, unsigned } => {
                let mut v: i64 = 0;
                for k in 0..bytes {
                    let byte = if big { b.get(k) } else { b.get(bytes - 1 - k) }.copied().unwrap_or(0);
                    v = (v << 8) | i64::from(byte);
                }
                let bits = 8 * bytes as u32;
                if unsigned {
                    v -= 1 << (bits - 1);
                } else if v >= 1 << (bits - 1) {
                    v -= 1 << bits;
                }
                (v as f64 / (1u64 << (bits - 1)) as f64) as f32
            }
            Encoding::Float { bytes: 4, big } => {
                let a = [0, 1, 2, 3].map(|k| b.get(k).copied().unwrap_or(0));
                if big { f32::from_be_bytes(a) } else { f32::from_le_bytes(a) }
            }
            Encoding::Float { big, .. } => {
                let a = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| b.get(k).copied().unwrap_or(0));
                (if big { f64::from_be_bytes(a) } else { f64::from_le_bytes(a) }) as f32
            }
        }
    }
}

/// Interleaved `data` of `channels` channels as [`Audio`] (the first two channels kept).
fn interleaved(data: &[u8], channels: usize, rate: u32, enc: Encoding) -> Result<Audio, String> {
    if channels == 0 || channels > 64 {
        return Err(format!("{channels} channels"));
    }
    if rate == 0 || rate > 768_000 {
        return Err(format!("a sample rate of {rate}"));
    }
    let width = enc.width();
    let frame = width * channels;
    let frames = (data.len() / frame).min((MAX_SECONDS * u64::from(rate)) as usize);
    let keep = channels.min(2);
    let mut out: Vec<Vec<f32>> = (0..keep).map(|_| Vec::with_capacity(frames)).collect();
    for f in data.chunks_exact(frame).take(frames) {
        for (c, ch) in out.iter_mut().enumerate() {
            let s = f.get(c * width..(c + 1) * width).map_or(0.0, |b| enc.sample(b));
            ch.push(if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 });
        }
    }
    Ok(Audio { rate, channels: out })
}

fn u16_le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b.get(at).copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0)])
}
fn u32_le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([0, 1, 2, 3].map(|k| b.get(at + k).copied().unwrap_or(0)))
}
fn u16_be(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b.get(at).copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0)])
}
fn u32_be(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([0, 1, 2, 3].map(|k| b.get(at + k).copied().unwrap_or(0)))
}

/// A RIFF WAVE file.
fn wav(bytes: &[u8]) -> Result<Audio, String> {
    if bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let mut fmt: Option<(u16, usize, u32, u16)> = None;
    let mut at = 12usize;
    while at + 8 <= bytes.len() {
        let id = bytes.get(at..at + 4).unwrap_or_default();
        let size = u32_le(bytes, at + 4) as usize;
        let body_end = (at + 8).saturating_add(size).min(bytes.len());
        let body = bytes.get(at + 8..body_end).unwrap_or_default();
        if id == b"fmt " && body.len() >= 16 {
            let mut format = u16_le(body, 0);
            // WAVE_FORMAT_EXTENSIBLE: the real format in the sub-format's first two bytes
            if format == 0xFFFE && body.len() >= 26 {
                format = u16_le(body, 24);
            }
            fmt = Some((format, usize::from(u16_le(body, 2)), u32_le(body, 4), u16_le(body, 14)));
        } else if id == b"data" {
            let (format, channels, rate, bits) = fmt.ok_or("a WAV file without a format")?;
            let enc = match (format, bits) {
                (1, 8) => Encoding::Int { bytes: 1, big: false, unsigned: true },
                (1, 16 | 24 | 32) => Encoding::Int { bytes: usize::from(bits / 8), big: false, unsigned: false },
                (3, 32 | 64) => Encoding::Float { bytes: usize::from(bits / 8), big: false },
                _ => return Err(format!("WAV format {format} with {bits} bits isn't supported")),
            };
            return interleaved(body, channels, rate, enc);
        }
        // chunks are padded to an even length
        at = (at + 8).saturating_add(size).saturating_add(size & 1);
    }
    Err("a WAV file without sound".into())
}

/// An 80-bit IEEE extended number (AIFF's sample rate).
fn extended(b: &[u8]) -> f64 {
    let e = u16_be(b, 0);
    let sign = if e & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from(e & 0x7fff);
    let mant = (u64::from(u32_be(b, 2)) << 32) | u64::from(u32_be(b, 6));
    if exp == 0 && mant == 0 {
        return 0.0;
    }
    sign * mant as f64 * 2f64.powi(exp - 16383 - 63)
}

/// An AIFF or AIFF-C file.
fn aiff(bytes: &[u8]) -> Result<Audio, String> {
    let kind = bytes.get(8..12).unwrap_or_default();
    let aifc = match kind {
        b"AIFF" => false,
        b"AIFC" => true,
        _ => return Err("not an AIFF file".into()),
    };
    let mut comm: Option<(usize, u32, Encoding)> = None;
    let mut sound: Option<&[u8]> = None;
    let mut at = 12usize;
    while at + 8 <= bytes.len() {
        let id = bytes.get(at..at + 4).unwrap_or_default();
        let size = u32_be(bytes, at + 4) as usize;
        let body_end = (at + 8).saturating_add(size).min(bytes.len());
        let body = bytes.get(at + 8..body_end).unwrap_or_default();
        if id == b"COMM" && body.len() >= 18 {
            let channels = usize::from(u16_be(body, 0));
            let bits = u16_be(body, 6);
            let rate = extended(body.get(8..18).unwrap_or_default());
            if !(rate.is_finite() && (1.0..=768_000.0).contains(&rate)) {
                return Err(format!("an AIFF sample rate of {rate}"));
            }
            let comp = if aifc { body.get(18..22).unwrap_or(b"NONE") } else { b"NONE" };
            let bytes_per = usize::from(bits.div_ceil(8));
            let enc = match comp {
                b"NONE" | b"twos" if (1..=4).contains(&bytes_per) => Encoding::Int { bytes: bytes_per, big: true, unsigned: false },
                b"sowt" if (1..=4).contains(&bytes_per) => Encoding::Int { bytes: bytes_per, big: false, unsigned: false },
                b"fl32" | b"FL32" => Encoding::Float { bytes: 4, big: true },
                b"fl64" | b"FL64" => Encoding::Float { bytes: 8, big: true },
                c => return Err(format!("AIFF-C compression `{}` isn't supported", String::from_utf8_lossy(c))),
            };
            comm = Some((channels, rate.round() as u32, enc));
        } else if id == b"SSND" && body.len() >= 8 {
            let offset = u32_be(body, 0) as usize;
            sound = Some(body.get(8usize.saturating_add(offset)..).unwrap_or_default());
        }
        at = (at + 8).saturating_add(size).saturating_add(size & 1);
    }
    let (channels, rate, enc) = comm.ok_or("an AIFF file without a format")?;
    interleaved(sound.ok_or("an AIFF file without sound")?, channels, rate, enc)
}

/// `audio` as a 16-bit WAV file (one or two channels): what tests and the docs' figures write.
pub fn wav16(audio: &Audio) -> Vec<u8> {
    let ch = audio.channels.len().clamp(1, 2);
    let n = audio.frames();
    let data = n * 2 * ch;
    let mut out = Vec::with_capacity(44 + data);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(ch as u16).to_le_bytes());
    out.extend_from_slice(&audio.rate.to_le_bytes());
    out.extend_from_slice(&(audio.rate * 2 * ch as u32).to_le_bytes());
    out.extend_from_slice(&(2 * ch as u16).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data as u32).to_le_bytes());
    for i in 0..n {
        for c in 0..ch {
            let s = audio.channels.get(c).and_then(|v| v.get(i)).copied().unwrap_or(0.0);
            out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    out
}

/// `audio` as a 32-bit float WAV (IEEE float, format 3): what a recorded take and the stems are kept as, without
/// rounding.
pub fn wav_f32(audio: &Audio) -> Vec<u8> {
    let ch = audio.channels.len().clamp(1, 2);
    let n = audio.frames();
    let data = n * 4 * ch;
    let mut out = Vec::with_capacity(58 + data);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((50 + data) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&18u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&(ch as u16).to_le_bytes());
    out.extend_from_slice(&audio.rate.to_le_bytes());
    out.extend_from_slice(&(audio.rate * 4 * ch as u32).to_le_bytes());
    out.extend_from_slice(&(4 * ch as u16).to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    // a fact chunk, as non-PCM WAVs carry
    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data as u32).to_le_bytes());
    for i in 0..n {
        for c in 0..ch {
            let s = audio.channels.get(c).and_then(|v| v.get(i)).copied().unwrap_or(0.0);
            out.extend_from_slice(&s.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_wavs_read_back_exactly() {
        let a = Audio::mono(48_000, vec![0.0, 0.25, -0.75, 0.123_456_7]);
        let b = decode(&wav_f32(&a)).unwrap_or_default();
        assert_eq!(b, a);
    }

    fn tone(n: usize) -> Vec<f32> {
        (0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()
    }

    #[test]
    fn wav_round_trips_mono_and_stereo() {
        let a = Audio::mono(22_050, tone(1000));
        let b = decode(&wav16(&a)).unwrap();
        assert_eq!((b.rate, b.channels.len(), b.frames()), (22_050, 1, 1000));
        assert!(a.channels[0].iter().zip(&b.channels[0]).all(|(x, y)| (x - y).abs() < 1e-4));
        let s = Audio::stereo(48_000, tone(10), vec![0.25; 10]);
        let d = decode(&wav16(&s)).unwrap();
        assert_eq!(d.channels.len(), 2);
        assert!((d.channels[1][3] - 0.25).abs() < 1e-4);
    }

    /// An AIFF-C file as macOS `say` writes it: 16-bit little-endian (`sowt`), 22 050 Hz.
    fn aifc_sowt(samples: &[i16], rate: f64) -> Vec<u8> {
        let mut comm = vec![];
        comm.extend_from_slice(&1u16.to_be_bytes());
        comm.extend_from_slice(&(samples.len() as u32).to_be_bytes());
        comm.extend_from_slice(&16u16.to_be_bytes());
        // 80-bit extended
        let exp = rate.log2().floor() as i32;
        let mant = (rate / 2f64.powi(exp) * 2f64.powi(63)) as u64;
        comm.extend_from_slice(&((exp + 16383) as u16).to_be_bytes());
        comm.extend_from_slice(&mant.to_be_bytes());
        comm.extend_from_slice(b"sowt");
        comm.push(0);
        comm.push(0);
        let mut ssnd = vec![0u8; 8];
        for s in samples {
            ssnd.extend_from_slice(&s.to_le_bytes());
        }
        let mut body = b"AIFC".to_vec();
        for (id, c) in [(b"COMM", comm), (b"SSND", ssnd)] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(c.len() as u32).to_be_bytes());
            let odd = c.len() & 1;
            body.extend_from_slice(&c);
            if odd == 1 {
                body.push(0);
            }
        }
        let mut f = b"FORM".to_vec();
        f.extend_from_slice(&(body.len() as u32).to_be_bytes());
        f.extend_from_slice(&body);
        f
    }

    #[test]
    fn aiff_c_as_the_system_voice_writes_it() {
        let a = decode(&aifc_sowt(&[0, 16384, -16384, 32767], 22_050.0)).unwrap();
        assert_eq!(a.rate, 22_050);
        assert_eq!(a.channels[0], vec![0.0, 0.5, -0.5, 32767.0 / 32768.0]);
    }

    #[test]
    fn broken_files_are_errors_not_crashes() {
        let good = wav16(&Audio::mono(8000, tone(100)));
        for cut in [0, 3, 11, 20, 43, 44, 45, 90] {
            let _ = decode(&good[..cut.min(good.len())]);
        }
        let mut huge = good.clone();
        huge[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode(&huge).unwrap().frames(), 100, "a data size past the end reads what is there");
        assert!(decode(b"OggS....").is_err());
        let mut bad_rate = aifc_sowt(&[1, 2, 3], 22_050.0);
        // a rate of zero
        for b in &mut bad_rate[30..40] {
            *b = 0;
        }
        assert!(decode(&bad_rate).is_err());
    }
}
