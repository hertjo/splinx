//! The compact `.splat` layout: 32 bytes per splat, little-endian — position `f32 × 3`, scale
//! (linear standard deviations) `f32 × 3`, colour and opacity `u8 × 4` (RGBA), rotation `u8 × 4`
//! (quaternion `w x y z`, each `(byte − 128) / 128`).

use crate::{MAX_SPLATS, Result, SplatError, Splats, push_gaussian};

/// Bytes per record.
pub const RECORD: usize = 32;

/// Read a `.splat` file.
pub fn read(bytes: &[u8]) -> Result<Splats> {
    if bytes.is_empty() {
        return Err(SplatError::Format("an empty .splat file".into()));
    }
    if !bytes.len().is_multiple_of(RECORD) {
        return Err(SplatError::Truncated(format!(".splat files are whole 32-byte records; this one has {} bytes", bytes.len())));
    }
    let n = bytes.len() / RECORD;
    if n > MAX_SPLATS {
        return Err(SplatError::TooLarge(format!("{n} splats (at most {MAX_SPLATS})")));
    }
    let mut s = Splats::default();
    s.means.reserve(n);
    s.covariances.reserve(n);
    s.colours.reserve(n);
    s.opacities.reserve(n);
    for rec in bytes.as_chunks::<RECORD>().0 {
        let f = |i: usize| rec.get(i * 4..i * 4 + 4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map_or(0.0, f32::from_le_bytes);
        let byte = |i: usize| rec.get(i).copied().unwrap_or(0);
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        let mean = [finite(f(0)), finite(f(1)), finite(f(2))];
        let scale = [f(3), f(4), f(5)].map(|v| finite(v).abs());
        let colour = [byte(24), byte(25), byte(26)].map(|c| c as f32 / 255.0);
        let opacity = byte(27) as f32 / 255.0;
        let rot = [byte(28), byte(29), byte(30), byte(31)].map(|c| (c as f32 - 128.0) / 128.0);
        push_gaussian(&mut s, mean, scale, rot, colour, opacity);
    }
    Ok(s)
}

/// One `.splat` record (for tests).
pub fn record(mean: [f32; 3], scale: [f32; 3], rgba: [u8; 4], rot: [u8; 4]) -> [u8; RECORD] {
    let mut r = [0u8; RECORD];
    for (i, v) in mean.iter().chain(scale.iter()).enumerate() {
        if let Some(d) = r.get_mut(i * 4..i * 4 + 4) {
            d.copy_from_slice(&v.to_le_bytes());
        }
    }
    if let Some(d) = r.get_mut(24..28) {
        d.copy_from_slice(&rgba);
    }
    if let Some(d) = r.get_mut(28..32) {
        d.copy_from_slice(&rot);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_records() {
        let mut b = record([1.0, 2.0, 3.0], [2.0, 1.0, 1.0], [255, 0, 0, 128], [255, 128, 128, 128]).to_vec();
        b.extend(record([0.0; 3], [1.0; 3], [0, 0, 255, 255], [128, 128, 128, 255]));
        let s = read(&b).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s.means[0], [1.0, 2.0, 3.0]);
        assert_eq!(s.colours[0], [1.0, 0.0, 0.0]);
        assert!((s.opacities[0] - 128.0 / 255.0).abs() < 1e-6);
        assert!((s.covariances[0][0] - 4.0).abs() < 1e-4, "{:?}", s.covariances[0]);
        assert!(read(&b[..40]).is_err() && read(&[]).is_err());
    }
}
