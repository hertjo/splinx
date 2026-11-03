//! Niantic's `.spz` (Scaniverse and others; <https://github.com/nianticlabs/spz>): a header, then each attribute for
//! all splats in turn, quantized. Versions 2 and 3 gzip the whole file; version 4 compresses each attribute stream
//! with zstd behind a 32-byte header and a table of contents.
//!
//! - header (16 bytes, little-endian): magic `NGSP`, version, splat count, SH degree, fractional bits, flags, reserved
//!   (v4: 32 bytes, its byte 15 the stream count and bytes 16–19 the table of contents' offset);
//! - positions: 3 × 24-bit signed fixed point (`fractional bits` after the point);
//! - alphas: u8, the opacity after the sigmoid (`a / 255`);
//! - colours: u8 × 3, the SH DC term as `(c / 255 − 0.5) / 0.15`;
//! - scales: u8 × 3, the log σ as `s / 16 − 10`;
//! - rotations: v2 three u8 (x, y, z as `r / 127.5 − 1`, w ≥ 0 from them); v3+ a u32 "smallest three": the largest
//!   component's index in the top 2 bits, the other three as 9-bit magnitudes with a sign bit each, ×√½;
//! - SH coefficients (ignored here: only the DC colour is drawn).
//!
//! SPZ stores right-up-back coordinates (OpenGL's); 3DGS PLY files, and this crate, use right-down-forward: y and z
//! are negated, and the rotations with them.

use std::io::Read;

use crate::{MAX_SPLATS, Result, SH_C0, SplatError, Splats, push_gaussian};

const MAGIC: u32 = 0x5053_474e;
/// Most bytes a decompressed file (or stream) may have.
const MAX_BYTES: u64 = 2 << 30;

fn err(m: impl Into<String>) -> SplatError {
    SplatError::Format(m.into())
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn gunzip(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes).take(MAX_BYTES).read_to_end(&mut out).map_err(|e| err(format!("gzip: {e}")))?;
    Ok(out)
}

fn unzstd(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut src = bytes;
    let dec = ruzstd::decoding::StreamingDecoder::new(&mut src).map_err(|e| err(format!("zstd: {e}")))?;
    dec.take(MAX_BYTES).read_to_end(&mut out).map_err(|e| err(format!("zstd: {e}")))?;
    Ok(out)
}

/// Is `bytes` an `.spz` file (gzipped, or a version-4 file with its magic up front)?
pub fn looks_like(bytes: &[u8]) -> bool {
    u32_at(bytes, 0) == Some(MAGIC)
}

/// Read an `.spz` file.
pub fn read(bytes: &[u8]) -> Result<Splats> {
    let data = if bytes.starts_with(&[0x1f, 0x8b]) { gunzip(bytes)? } else { bytes.to_vec() };
    if u32_at(&data, 0) != Some(MAGIC) {
        return Err(err("no `NGSP` magic: not an .spz file"));
    }
    let version = u32_at(&data, 4).unwrap_or(0);
    if !(2..=4).contains(&version) {
        return Err(err(format!("version {version} (2–4 are read)")));
    }
    let n = u32_at(&data, 8).unwrap_or(0) as usize;
    if n > MAX_SPLATS {
        return Err(SplatError::TooLarge(format!("{n} splats (at most {MAX_SPLATS})")));
    }
    let sh_degree = usize::from(*data.get(12).unwrap_or(&0));
    let frac = *data.get(13).unwrap_or(&0);
    let sh_coeffs = [0usize, 9, 24, 45, 72].get(sh_degree).copied().ok_or_else(|| err(format!("SH degree {sh_degree}")))?;
    let rot_size = if version == 2 { 3 } else { 4 };
    let sizes = [n * 9, n, n * 3, n * 3, n * rot_size, n * sh_coeffs];
    let streams: Vec<Vec<u8>> = if version >= 4 {
        // a table of contents: per stream its compressed and decompressed size, the streams after it in order
        let count = usize::from(*data.get(15).unwrap_or(&0));
        let toc = u32_at(&data, 16).unwrap_or(0) as usize;
        let expected = if sh_coeffs == 0 { 5 } else { 6 };
        if count != expected || toc < 32 {
            return Err(err(format!("{count} streams (expected {expected})")));
        }
        let mut at = toc.checked_add(count * 16).ok_or_else(|| err("bad table of contents"))?;
        let mut out = Vec::with_capacity(count);
        for (i, want) in sizes.iter().take(count).enumerate() {
            let (packed, unpacked) = (u64_at(&data, toc + i * 16), u64_at(&data, toc + i * 16 + 8));
            let (Some(packed), Some(unpacked)) = (packed, unpacked) else { return Err(SplatError::Truncated("the table of contents".into())) };
            if unpacked != *want as u64 {
                return Err(err(format!("stream {i} holds {unpacked} bytes, expected {want}")));
            }
            let end = at.checked_add(packed as usize).filter(|e| *e <= data.len()).ok_or_else(|| SplatError::Truncated(format!("stream {i}")))?;
            let s = unzstd(data.get(at..end).unwrap_or_default())?;
            if s.len() != *want {
                return Err(SplatError::Truncated(format!("stream {i}")));
            }
            out.push(s);
            at = end;
        }
        out
    } else {
        let mut at = 16usize;
        let mut out = Vec::with_capacity(6);
        for (i, size) in sizes.iter().enumerate() {
            let end = at.checked_add(*size).filter(|e| *e <= data.len()).ok_or_else(|| SplatError::Truncated(format!("attribute {i}")))?;
            out.push(data.get(at..end).unwrap_or_default().to_vec());
            at = end;
        }
        out
    };
    let (pos, alpha, col, scale, rot) = (&streams[0], &streams[1], &streams[2], &streams[3], &streams[4]);
    let unit = 1.0 / (1u32 << frac.min(30)) as f32;
    let fixed = |i: usize| {
        let b = &pos[i * 3..i * 3 + 3];
        let mut v = i32::from(b[0]) | (i32::from(b[1]) << 8) | (i32::from(b[2]) << 16);
        if v & 0x80_0000 != 0 {
            v |= !0xff_ffff;
        }
        v as f32 * unit
    };
    let mut s = Splats::default();
    for i in 0..n {
        // right-up-back to right-down-forward: y and z negated
        let mean = [fixed(i * 3), -fixed(i * 3 + 1), -fixed(i * 3 + 2)];
        let opacity = f32::from(alpha[i]) / 255.0;
        let colour = [0, 1, 2].map(|k| 0.5 + SH_C0 * ((f32::from(col[i * 3 + k]) / 255.0 - 0.5) / 0.15));
        let sigma = [0, 1, 2].map(|k| (f32::from(scale[i * 3 + k]) / 16.0 - 10.0).exp());
        // (x, y, z, w)
        let q = if version == 2 {
            let [x, y, z] = [0, 1, 2].map(|k| f32::from(rot[i * 3 + k]) / 127.5 - 1.0);
            [x, y, z, (1.0 - (x * x + y * y + z * z)).max(0.0).sqrt()]
        } else {
            let mut packed = u32::from_le_bytes([rot[i * 4], rot[i * 4 + 1], rot[i * 4 + 2], rot[i * 4 + 3]]);
            let largest = (packed >> 30) as usize;
            let mut q = [0.0f32; 4];
            let mut sum = 0.0;
            for j in (0..4).rev() {
                if j != largest {
                    let mag = (packed & 0x1ff) as f32;
                    let neg = (packed >> 9) & 1 == 1;
                    packed >>= 10;
                    let v = std::f32::consts::FRAC_1_SQRT_2 * mag / 511.0;
                    q[j] = if neg { -v } else { v };
                    sum += v * v;
                }
            }
            q[largest] = (1.0 - sum).max(0.0).sqrt();
            q
        };
        // the rotation in the flipped frame: (w, x, −y, −z)
        push_gaussian(&mut s, mean, sigma, [q[3], q[0], -q[1], -q[2]], colour, opacity);
    }
    Ok(s)
}

/// An `.spz` file (version 2, gzipped) of `splats` given as (mean, σ, (w, x, y, z), colour 0–1, opacity 0–1), in
/// this crate's right-down-forward frame: for the tests.
#[cfg(test)]
pub(crate) fn write_v2(splats: &[crate::tests_formats::Gaussian]) -> Vec<u8> {
    use std::io::Write;
    let n = splats.len();
    let frac = 12u8;
    let mut raw = Vec::new();
    raw.extend(MAGIC.to_le_bytes());
    raw.extend(2u32.to_le_bytes());
    raw.extend((n as u32).to_le_bytes());
    raw.extend([0u8, frac, 0, 0]);
    let q8 = |v: f32| ((v + 1.0) * 127.5).round().clamp(0.0, 255.0) as u8;
    for (m, ..) in splats {
        for v in [m[0], -m[1], -m[2]] {
            let f = (v * f32::from(1u16 << frac)).round() as i32;
            raw.extend(&f.to_le_bytes()[..3]);
        }
    }
    raw.extend(splats.iter().map(|s| (s.4 * 255.0).round() as u8));
    for s in splats {
        raw.extend(s.3.map(|c| (((c - 0.5) / SH_C0 * 0.15 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8));
    }
    for s in splats {
        raw.extend(s.1.map(|v| ((v.ln() + 10.0) * 16.0).round().clamp(0.0, 255.0) as u8));
    }
    for s in splats {
        // (w, x, y, z) in our frame → (x, y, z) in theirs (w ≥ 0)
        let [w, x, y, z] = if s.2[0] < 0.0 { s.2.map(|v| -v) } else { s.2 };
        let _ = w;
        raw.extend([q8(x), q8(-y), q8(-z)]);
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let _ = gz.write_all(&raw);
    gz.finish().unwrap_or_default()
}
