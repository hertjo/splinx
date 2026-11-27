//! Imported members that deform as they move: a glTF mesh's morph targets (Blender's shape keys) and its skin (an
//! armature's bones), evaluated every frame from numbers the Timeline animates.
//!
//! A deforming member's model keeps the mesh as the file has it (the base shape, in the bind pose). Its `deform`
//! parameter names the data that bends it, a blob in the document ([`register_deform`]), and holds the numbers that
//! say how much: `morph` (one weight per target) and `joints` (per joint the 3 × 4 matrix, row by row, that takes the
//! bind pose to where that joint holds it now: the joint's place in the scene times its inverse bind matrix). A point
//! p of the base shape lands at
//!
//! p′ = Σⱼ wⱼ Mⱼ (p + Σₖ mₖ Δₖ(p)),
//!
//! the morph targets' offsets Δₖ weighted by mₖ, then the joints' matrices Mⱼ weighted by the vertex's skin weights wⱼ
//! (made to sum to 1). Without a skin the second sum is p itself. The importer keys `morph` and `joints` from the
//! file's animation; anything else can key them too.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;
use splinx_three::V3;

/// The blob's first bytes.
const MAGIC: &[u8; 4] = b"SXDF";
/// At most this many targets and joints.
pub const MAX_TARGETS: usize = 256;
pub const MAX_JOINTS: usize = 1024;

/// What bends a mesh: per target, per vertex, its offset; per vertex, its four joints and their weights.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deform {
    pub vertices: usize,
    pub targets: Vec<Vec<[f32; 3]>>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

impl Deform {
    /// The blob: `SXDF`, version 1, then vertices, targets and influences (0 or 4) as little-endian u32, the targets'
    /// offsets (f32 x, y, z per vertex), the joints (u16 × 4 per vertex) and the weights (f32 × 4 per vertex).
    pub fn to_bytes(&self) -> Vec<u8> {
        let skin = !self.joints.is_empty() && self.joints.len() == self.vertices && self.weights.len() == self.vertices;
        let mut out = Vec::with_capacity(20 + self.targets.len() * self.vertices * 12 + if skin { self.vertices * 24 } else { 0 });
        out.extend_from_slice(MAGIC);
        for v in [1, self.vertices, self.targets.len(), if skin { 4 } else { 0 }] {
            out.extend_from_slice(&u32::try_from(v).unwrap_or(0).to_le_bytes());
        }
        for t in &self.targets {
            for d in t.iter().take(self.vertices) {
                d.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
            }
        }
        if skin {
            for j in &self.joints {
                j.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
            }
            for w in &self.weights {
                w.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
            }
        }
        out
    }

    /// Read a blob written by [`Self::to_bytes`] (untrusted: sizes checked against its length).
    pub fn parse(b: &[u8]) -> Result<Deform, String> {
        let bad = || "not a deformation blob".to_string();
        if b.get(..4) != Some(MAGIC.as_slice()) {
            return Err(bad());
        }
        let word = |i: usize| b.get(4 + 4 * i..8 + 4 * i).and_then(|s| <[u8; 4]>::try_from(s).ok()).map(|w| u32::from_le_bytes(w) as usize);
        let (version, n, targets, influences) =
            (word(0).ok_or_else(bad)?, word(1).ok_or_else(bad)?, word(2).ok_or_else(bad)?, word(3).ok_or_else(bad)?);
        if version != 1 || targets > MAX_TARGETS || n > splinx_three::MAX_READ || !(influences == 0 || influences == 4) {
            return Err(bad());
        }
        // (saturating: on 32-bit targets the product of untrusted counts may not fit)
        let need =
            targets.saturating_mul(n).saturating_mul(12).saturating_add(if influences == 4 { n.saturating_mul(24) } else { 0 }).saturating_add(20);
        if b.len() < need {
            return Err("the deformation blob is cut short".into());
        }
        let f32_at = |o: usize| b.get(o..o + 4).and_then(|s| <[u8; 4]>::try_from(s).ok()).map_or(0.0, |w| finite(f32::from_le_bytes(w)));
        let mut at = 20;
        let mut out = Deform { vertices: n, ..Default::default() };
        for _ in 0..targets {
            out.targets.push((0..n).map(|i| [0, 1, 2].map(|k| f32_at(at + i * 12 + k * 4))).collect());
            at += n * 12;
        }
        if influences == 4 {
            out.joints = (0..n)
                .map(|i| [0, 1, 2, 3].map(|k| b.get(at + i * 8 + k * 2..at + i * 8 + k * 2 + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]]))))
                .collect();
            at += n * 8;
            out.weights = (0..n).map(|i| [0, 1, 2, 3].map(|k| f32_at(at + i * 16 + k * 4).max(0.0))).collect();
        }
        Ok(out)
    }

    /// `base` (as many points as the blob has vertices) bent by `morph` weights and `joints` matrices (3 × 4, row by
    /// row); `None` when the counts don't match.
    pub fn apply(&self, base: &[V3], morph: &[f64], joints: &[[f64; 12]]) -> Option<Vec<V3>> {
        if base.len() != self.vertices {
            return None;
        }
        let mut out: Vec<V3> = base.to_vec();
        for (t, w) in self.targets.iter().zip(morph) {
            if *w != 0.0 && w.is_finite() {
                for (p, d) in out.iter_mut().zip(t) {
                    for k in 0..3 {
                        p[k] += w * f64::from(d[k]);
                    }
                }
            }
        }
        if !self.joints.is_empty() && !joints.is_empty() {
            for ((p, js), ws) in out.iter_mut().zip(&self.joints).zip(&self.weights) {
                let total: f64 = ws.iter().map(|w| f64::from(*w)).sum();
                if total <= 1e-9 {
                    continue;
                }
                let mut q = [0.0; 3];
                for (j, w) in js.iter().zip(ws) {
                    let (Some(m), w) = (joints.get(usize::from(*j)), f64::from(*w) / total) else { continue };
                    if w == 0.0 {
                        continue;
                    }
                    for r in 0..3 {
                        q[r] += w * (m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3]);
                    }
                }
                *p = q;
            }
        }
        Some(out)
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn registry() -> &'static Mutex<HashMap<String, Arc<Deform>>> {
    static R: OnceLock<Mutex<HashMap<String, Arc<Deform>>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Make the deformation blob `bytes` known under `key` (its key in the document's blobs).
pub fn register_deform(key: &str, bytes: &[u8]) -> Result<(), String> {
    if registry().lock().is_ok_and(|r| r.contains_key(key)) {
        return Ok(());
    }
    let d = Deform::parse(bytes)?;
    if let Ok(mut r) = registry().lock() {
        r.insert(key.to_string(), Arc::new(d));
    }
    Ok(())
}

/// A deformation's data, its morph weights and its joint matrices.
pub(super) type Bending = (Arc<Deform>, Vec<f64>, Vec<[f64; 12]>);

/// A model effect's deformation now: its data and its numbers (`deform: {key, morph, joints}`), if it has one whose
/// data is registered.
pub(super) fn deform_of(p: &Value) -> Option<Bending> {
    let d = p.get("deform").filter(|d| d.is_object())?;
    let key = d.get("key").and_then(Value::as_str)?;
    let data = registry().lock().ok()?.get(key).cloned()?;
    let num = |v: &Value| v.as_f64().filter(|x| x.is_finite()).unwrap_or(0.0);
    let morph: Vec<f64> = d.get("morph").and_then(Value::as_array).map(|a| a.iter().take(MAX_TARGETS).map(num).collect()).unwrap_or_default();
    let joints: Vec<[f64; 12]> = d
        .get("joints")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(MAX_JOINTS)
                .map(|m| {
                    let m = m.as_array();
                    std::array::from_fn(|k| m.and_then(|m| m.get(k)).map_or(if k % 5 == 0 { 1.0 } else { 0.0 }, num))
                })
                .collect()
        })
        .unwrap_or_default();
    Some((data, morph, joints))
}

/// A hash of a deformation's numbers, for the solid cache.
pub(super) fn signature(p: &Value) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let d = p.get("deform").filter(|d| d.is_object())?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    d.to_string().hash(&mut h);
    Some(h.finish())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_blob_reads_back_and_bends_as_morph_then_skin() {
        let d = Deform {
            vertices: 2,
            targets: vec![vec![[0.0, 0.0, 1.0], [0.0, 0.0, 0.0]], vec![[1.0, 0.0, 0.0], [0.0, 2.0, 0.0]]],
            joints: vec![[0, 1, 0, 0], [1, 0, 0, 0]],
            weights: vec![[0.5, 0.5, 0.0, 0.0], [2.0, 0.0, 0.0, 0.0]],
        };
        let back = Deform::parse(&d.to_bytes()).unwrap();
        assert_eq!(back, d);
        assert!(Deform::parse(&d.to_bytes()[..30]).is_err());
        assert!(Deform::parse(b"nope").is_err());
        // joint 0 still, joint 1 moved 10 along x
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let mut moved = id;
        moved[3] = 10.0;
        let base = [[0.0; 3], [1.0, 1.0, 1.0]];
        let p = d.apply(&base, &[0.5, 1.0], &[id, moved]).unwrap();
        // vertex 0: morphed (1, 0, 0.5), then half on each joint: + 5 along x
        assert_eq!(p[0], [6.0, 0.0, 0.5]);
        // vertex 1: morphed (1, 3, 1), weights normalised: all on joint 1
        assert_eq!(p[1], [11.0, 3.0, 1.0]);
        assert!(d.apply(&base[..1], &[], &[]).is_none());
    }

    /// Untrusted blobs: any bytes after the magic read as a deformation or an error, never a panic; huge counts are
    /// refused before anything is allocated.
    #[test]
    fn broken_blobs_are_refused() {
        let mut h: u64 = 0x9e37_79b9_7f4a_7c15;
        for len in 0..400 {
            let mut b = MAGIC.to_vec();
            b.extend((0..len).map(|_| {
                h ^= h << 13;
                h ^= h >> 7;
                h ^= h << 17;
                (h & 0xff) as u8
            }));
            let _ = Deform::parse(&b);
        }
        let mut big = MAGIC.to_vec();
        for v in [1u32, u32::MAX, 3, 4] {
            big.extend_from_slice(&v.to_le_bytes());
        }
        assert!(Deform::parse(&big).is_err());
    }
}
