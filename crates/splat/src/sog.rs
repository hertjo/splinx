//! PlayCanvas's SOG (SuperSplat's format; <https://github.com/playcanvas/splat-transform>): a zip of `meta.json` and
//! lossless WebP images, one texel per splat (row by row), with the attributes quantized:
//!
//! - means: two images, the low and high byte of a 16-bit value per axis, between `mins` and `maxs` of
//!   `sign(x) · ln(|x| + 1)` (undone with `sign(v) · (e^|v| − 1)`);
//! - quats: RGB the three smallest components (×√½, `c / 255 · 2 − 1`), A `252 + ` the largest's index in (w, x, y, z)
//!   (rebuilt, non-negative, to unit length);
//! - scales: RGB index a 256-entry codebook of log σ (version 2), or lerp each axis between `mins` and `maxs` (1);
//! - sh0: RGB index a codebook of SH DC terms (2), or lerp between `mins` and `maxs` (1); A the opacity after the
//!   sigmoid (2), or a lerped logit (1).
//!
//! Higher SH bands (`shN`) are left out: only the DC colour is drawn. Coordinates are 3DGS PLY's.

use std::io::Read;

use crate::{MAX_SPLATS, Result, SH_C0, SplatError, Splats, push_gaussian, sigmoid};

fn err(m: impl Into<String>) -> SplatError {
    SplatError::Format(m.into())
}

/// Most bytes one zip entry may decompress to.
const MAX_ENTRY: u64 = 1 << 30;

/// Is `bytes` a zip (a `.sog` bundle)?
pub fn looks_like(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The zip's entries by name (stored or deflated), from its central directory.
fn unzip(bytes: &[u8]) -> Result<std::collections::HashMap<String, Vec<u8>>> {
    let trunc = || SplatError::Truncated("the zip".into());
    // the end of central directory record: within the last 64 KB + 22 bytes
    let from = bytes.len().saturating_sub(65_557);
    let eocd = (from..bytes.len().saturating_sub(21)).rev().find(|&i| bytes.get(i..i + 4) == Some(b"PK\x05\x06")).ok_or_else(trunc)?;
    let entries = u16_at(bytes, eocd + 10).ok_or_else(trunc)?;
    let mut at = u32_at(bytes, eocd + 16).ok_or_else(trunc)?;
    let mut out = std::collections::HashMap::new();
    for _ in 0..entries.min(4096) {
        if bytes.get(at..at + 4) != Some(b"PK\x01\x02") {
            return Err(trunc());
        }
        let method = u16_at(bytes, at + 10).ok_or_else(trunc)?;
        let packed = u32_at(bytes, at + 20).ok_or_else(trunc)?;
        let (name_len, extra, comment) = (u16_at(bytes, at + 28), u16_at(bytes, at + 30), u16_at(bytes, at + 32));
        let (Some(name_len), Some(extra), Some(comment)) = (name_len, extra, comment) else { return Err(trunc()) };
        let local = u32_at(bytes, at + 42).ok_or_else(trunc)?;
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name_len).ok_or_else(trunc)?).to_string();
        at += 46 + name_len + extra + comment;
        // the local header: its own name and extra lengths, then the data
        if bytes.get(local..local + 4) != Some(b"PK\x03\x04") {
            return Err(trunc());
        }
        let start = local + 30 + u16_at(bytes, local + 26).ok_or_else(trunc)? + u16_at(bytes, local + 28).ok_or_else(trunc)?;
        let data = bytes.get(start..start.checked_add(packed).ok_or_else(trunc)?).ok_or_else(trunc)?;
        let body = match method {
            0 => data.to_vec(),
            8 => {
                let mut v = Vec::new();
                flate2::read::DeflateDecoder::new(data).take(MAX_ENTRY).read_to_end(&mut v).map_err(|e| err(format!("{name}: {e}")))?;
                v
            }
            m => return Err(err(format!("{name}: zip compression method {m}"))),
        };
        // by its name without folders (a bundle may keep its files in one)
        out.insert(name.rsplit('/').next().unwrap_or(&name).to_string(), body);
    }
    Ok(out)
}

/// An image's pixels as RGBA8, row by row.
fn webp(bytes: &[u8], name: &str) -> Result<(usize, Vec<u8>)> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| err(format!("{name}: {e}")))?;
    let (w, h) = d.dimensions();
    if u64::from(w) * u64::from(h) > MAX_SPLATS as u64 * 2 {
        return Err(SplatError::TooLarge(format!("{name}: {w} × {h} px")));
    }
    let size = d.output_buffer_size().ok_or_else(|| err(format!("{name}: too large")))?;
    let mut buf = vec![0u8; size];
    d.read_image(&mut buf).map_err(|e| err(format!("{name}: {e}")))?;
    let rgba = if d.has_alpha() { buf } else { buf.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
    Ok((w as usize * h as usize, rgba))
}

fn floats(v: Option<&serde_json::Value>) -> Vec<f32> {
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(serde_json::Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default()
}

fn files(meta: &serde_json::Value, key: &str) -> Vec<String> {
    meta.get(key)
        .and_then(|m| m.get("files"))
        .and_then(|f| f.as_array())
        .map(|a| a.iter().filter_map(|s| s.as_str().map(|s| s.rsplit('/').next().unwrap_or(s).to_string())).collect())
        .unwrap_or_default()
}

/// Read a `.sog` bundle.
pub fn read(bytes: &[u8]) -> Result<Splats> {
    let zip = unzip(bytes)?;
    let meta: serde_json::Value =
        serde_json::from_slice(zip.get("meta.json").ok_or_else(|| err("no meta.json in the bundle"))?).map_err(|e| err(format!("meta.json: {e}")))?;
    let v2 = meta.get("version").and_then(serde_json::Value::as_u64) == Some(2);
    let count =
        if v2 { meta.get("count").and_then(serde_json::Value::as_u64) } else { meta.pointer("/means/shape/0").and_then(serde_json::Value::as_u64) }
            .ok_or_else(|| err("meta.json: no splat count"))? as usize;
    if count > MAX_SPLATS {
        return Err(SplatError::TooLarge(format!("{count} splats (at most {MAX_SPLATS})")));
    }
    let image = |key: &str, k: usize| -> Result<Vec<u8>> {
        let names = files(&meta, key);
        let name = names.get(k).ok_or_else(|| err(format!("meta.json: no {key} image")))?;
        let (texels, px) = webp(zip.get(name).ok_or_else(|| err(format!("{name} isn't in the bundle")))?, name)?;
        if texels < count {
            return Err(err(format!("{name}: {texels} texels for {count} splats")));
        }
        Ok(px)
    };
    let (lo, hi, quats, scales, sh0) = (image("means", 0)?, image("means", 1)?, image("quats", 0)?, image("scales", 0)?, image("sh0", 0)?);
    let (mins, maxs) = (floats(meta.pointer("/means/mins")), floats(meta.pointer("/means/maxs")));
    if mins.len() < 3 || maxs.len() < 3 {
        return Err(err("meta.json: means need mins and maxs"));
    }
    let inv_log = |v: f32| v.signum() * (v.abs().exp() - 1.0);
    // version 2: codebooks; version 1: per-channel ranges
    let (s_code, c_code) = (floats(meta.pointer("/scales/codebook")), floats(meta.pointer("/sh0/codebook")));
    let (s_min, s_max) = (floats(meta.pointer("/scales/mins")), floats(meta.pointer("/scales/maxs")));
    let (c_min, c_max) = (floats(meta.pointer("/sh0/mins")), floats(meta.pointer("/sh0/maxs")));
    if v2 && (s_code.len() < 256 || c_code.len() < 256) {
        return Err(err("meta.json: version 2 needs 256-entry codebooks"));
    }
    if !v2 && (s_min.len() < 3 || s_max.len() < 3 || c_min.len() < 4 || c_max.len() < 4) {
        return Err(err("meta.json: scales and sh0 need mins and maxs"));
    }
    let lerp = |lo: f32, hi: f32, b: u8| lo + (hi - lo) * f32::from(b) / 255.0;
    let mut s = Splats::default();
    for i in 0..count {
        let o = i * 4;
        let mean = [0, 1, 2].map(|k| {
            let q = f32::from(u16::from(lo[o + k]) | (u16::from(hi[o + k]) << 8)) / 65535.0;
            inv_log(mins[k] + (maxs[k] - mins[k]) * q)
        });
        // the smallest three, and the largest's index in (w, x, y, z)
        let tag = quats[o + 3];
        let rot = if (252..=255).contains(&tag) {
            let largest = usize::from(tag - 252);
            let others = [[1, 2, 3], [0, 2, 3], [0, 1, 3], [0, 1, 2]][largest];
            let mut q = [0.0f32; 4];
            for (j, &c) in others.iter().enumerate() {
                q[c] = (f32::from(quats[o + j]) / 255.0 * 2.0 - 1.0) * std::f32::consts::FRAC_1_SQRT_2;
            }
            q[largest] = (1.0 - q.iter().map(|v| v * v).sum::<f32>()).max(0.0).sqrt();
            q
        } else {
            [1.0, 0.0, 0.0, 0.0]
        };
        let (log_sigma, dc, opacity) = if v2 {
            ([0, 1, 2].map(|k| s_code[usize::from(scales[o + k])]), [0, 1, 2].map(|k| c_code[usize::from(sh0[o + k])]), f32::from(sh0[o + 3]) / 255.0)
        } else {
            (
                [0, 1, 2].map(|k| lerp(s_min[k], s_max[k], scales[o + k])),
                [0, 1, 2].map(|k| lerp(c_min[k], c_max[k], sh0[o + k])),
                sigmoid(lerp(c_min[3], c_max[3], sh0[o + 3])),
            )
        };
        push_gaussian(&mut s, mean, log_sigma.map(f32::exp), rot, dc.map(|d| 0.5 + SH_C0 * d), opacity);
    }
    Ok(s)
}
