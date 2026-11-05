//! WAV files: 16-bit mono out (what speech-to-text services take), 8/16/24/32-bit integer or 32-bit float in (what
//! the computer's voices write), any number of channels (mixed to mono).

use crate::Pcm;

/// `pcm` as a 16-bit mono WAV file.
pub fn encode(pcm: &Pcm) -> Vec<u8> {
    let data = pcm.samples.len() * 2;
    let mut out = Vec::with_capacity(44 + data);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&pcm.rate.to_le_bytes());
    out.extend_from_slice(&(pcm.rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data as u32).to_le_bytes());
    for s in &pcm.samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    out
}

/// Raw 16-bit little-endian mono samples (what the cloud voices send) at `rate`.
pub fn from_pcm16(bytes: &[u8], rate: u32) -> Pcm {
    Pcm { rate, samples: bytes.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect() }
}

/// A WAV file's sound, mixed to mono.
pub fn decode(bytes: &[u8]) -> Result<Pcm, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut format, mut channels, mut rate, mut bits) = (0u16, 0u16, 0u32, 0u16);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]) as usize;
        let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
        if id == b"fmt " && body.len() >= 16 {
            format = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits = u16::from_le_bytes([body[14], body[15]]);
            // WAVE_FORMAT_EXTENSIBLE: the real format in the sub-format's first two bytes
            if format == 0xFFFE && body.len() >= 26 {
                format = u16::from_le_bytes([body[24], body[25]]);
            }
        } else if id == b"data" {
            if channels == 0 || rate == 0 {
                return Err("a WAV file without a format".into());
            }
            let width = usize::from(bits / 8);
            let frame = width * usize::from(channels);
            if width == 0 || frame == 0 {
                return Err(format!("a {bits}-bit WAV file"));
            }
            let sample = |b: &[u8]| -> f32 {
                match (format, bits) {
                    (3, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                    (1, 8) => (f32::from(b[0]) - 128.0) / 128.0,
                    (1, 16) => f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0,
                    (1, 24) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
                    (1, 32) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
                    _ => 0.0,
                }
            };
            if !matches!((format, bits), (3, 32) | (1, 8 | 16 | 24 | 32)) {
                return Err(format!("WAV format {format}, {bits}-bit"));
            }
            let samples = body
                .chunks_exact(frame)
                .map(|f| f.chunks_exact(width).map(sample).sum::<f32>() / f32::from(channels))
                .collect();
            return Ok(Pcm { rate, samples });
        }
        at += 8 + size + (size & 1);
    }
    Err("a WAV file without sound".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_reads_back_as_it_was_written() {
        let pcm = Pcm { rate: 16_000, samples: (0..800).map(|i| ((i as f32) * 0.05).sin() * 0.7).collect() };
        let back = decode(&encode(&pcm)).unwrap();
        assert_eq!(back.rate, 16_000);
        assert_eq!(back.samples.len(), 800);
        assert!(back.samples.iter().zip(&pcm.samples).all(|(a, b)| (a - b).abs() < 1e-4));
    }

    #[test]
    fn stereo_float_is_mixed_to_mono() {
        let mut f = encode(&Pcm { rate: 22_050, samples: vec![0.0; 2] });
        // rewrite as 2-channel 32-bit float: one frame of (0.5, -0.25)
        f.truncate(44);
        f[20..22].copy_from_slice(&3u16.to_le_bytes());
        f[22..24].copy_from_slice(&2u16.to_le_bytes());
        f[34..36].copy_from_slice(&32u16.to_le_bytes());
        f[40..44].copy_from_slice(&8u32.to_le_bytes());
        f.extend_from_slice(&0.5f32.to_le_bytes());
        f.extend_from_slice(&(-0.25f32).to_le_bytes());
        let p = decode(&f).unwrap();
        assert_eq!(p.samples, vec![0.125]);
    }

    #[test]
    fn raw_cloud_audio_becomes_samples() {
        let p = from_pcm16(&[0x00, 0x40, 0x00, 0xC0], 24_000);
        assert_eq!(p.samples, vec![0.5, -0.5]);
    }
}
