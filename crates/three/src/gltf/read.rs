//! The binary side of a glTF file: the GLB container, buffers (the GLB's binary chunk, `data:` URIs, files beside
//! the document), buffer views and accessors (every component type, normalized integers, strides, sparse
//! substitution). Every size and index comes from the file and is checked before it is used.

use serde_json::Value;

use super::MAX_ELEMENTS;

/// The largest file (or external buffer, or image) read: 1 GiB.
pub const MAX_FILE: usize = 1 << 30;

/// A GLB split into its JSON text and its binary chunk (if any).
pub(super) fn split_glb(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>), String> {
    let word = |at: usize| -> Option<u32> { bytes.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) };
    if word(4) != Some(2) {
        return Err("only glTF 2.0 binary files (GLB version 2) are read".into());
    }
    let total = (word(8).ok_or("the GLB header is cut short")? as usize).min(bytes.len());
    let mut at = 12usize;
    let (mut json, mut bin) = (None, None);
    while at + 8 <= total {
        let len = word(at).ok_or("a GLB chunk header is cut short")? as usize;
        let kind = word(at + 4).ok_or("a GLB chunk header is cut short")?;
        let body = bytes.get(at + 8..(at + 8).saturating_add(len)).ok_or("a GLB chunk runs past the end of the file")?;
        match kind {
            0x4E4F_534A if json.is_none() => json = Some(body), // "JSON"
            0x004E_4942 if bin.is_none() => bin = Some(body),   // "BIN\0"
            _ => {}                                             // unknown chunks are skipped, as the spec says
        }
        // chunks are padded to 4 bytes
        at = at.saturating_add(8).saturating_add(len.div_ceil(4) * 4);
    }
    Ok((json.ok_or("the GLB file has no JSON chunk")?, bin))
}

/// Decode standard or URL-safe base64 (padding optional, whitespace skipped); `None` on any other character.
pub(super) fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// A `data:` URI's bytes and MIME type (base64 only: glTF stores binary data that way), or `None` for another URI.
pub(super) fn data_uri(uri: &str) -> Option<Result<(Vec<u8>, String), String>> {
    let rest = uri.strip_prefix("data:")?;
    let Some((head, data)) = rest.split_once(',') else { return Some(Err("a data URI without a comma".into())) };
    let Some(mime) = head.strip_suffix(";base64") else { return Some(Err("only base64 data URIs are read".into())) };
    if data.len() / 4 * 3 > MAX_FILE {
        return Some(Err("a data URI is larger than 1 GiB".into()));
    }
    Some(base64(data).map(|b| (b, mime.to_string())).ok_or_else(|| "a data URI holds invalid base64".into()))
}

/// Undo percent-encoding in a relative URI (`my%20mesh.bin` → `my mesh.bin`).
pub(super) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        let hex = |k: usize| b.get(k).and_then(|c| (*c as char).to_digit(16));
        match (c, hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A relative file reference that stays inside the document's folder (no absolute paths, no `..`, no URLs), decoded.
pub fn safe_relative(uri: &str) -> Option<String> {
    let p = percent_decode(uri);
    let bad = p.starts_with('/') || p.starts_with('\\') || p.contains(':') || p.split(['/', '\\']).any(|s| s == "..");
    (!bad && !p.is_empty()).then_some(p)
}

pub(super) fn usize_of(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok())
}

pub(super) fn f64_of(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64).filter(|x| x.is_finite())
}

pub(super) fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

pub(super) fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// A fixed-length array of finite numbers, or `None`.
pub(super) fn nums<const N: usize>(v: &Value, key: &str) -> Option<[f64; N]> {
    let a = v.get(key)?.as_array()?;
    if a.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x.as_f64().filter(|x| x.is_finite())?;
    }
    Some(out)
}

/// Component types (WebGL enums).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Component {
    I8,
    U8,
    I16,
    U16,
    U32,
    F32,
}

impl Component {
    fn of(code: u64) -> Option<Self> {
        Some(match code {
            5120 => Self::I8,
            5121 => Self::U8,
            5122 => Self::I16,
            5123 => Self::U16,
            5125 => Self::U32,
            5126 => Self::F32,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::U32 | Self::F32 => 4,
        }
    }

    /// The value at the start of `b`, normalized as the spec says when asked (missing bytes read as 0).
    fn read(self, b: &[u8], normalized: bool) -> f64 {
        let byte = |i: usize| b.get(i).copied().unwrap_or(0);
        let v = match self {
            Self::I8 => f64::from(byte(0) as i8),
            Self::U8 => f64::from(byte(0)),
            Self::I16 => f64::from(i16::from_le_bytes([byte(0), byte(1)])),
            Self::U16 => f64::from(u16::from_le_bytes([byte(0), byte(1)])),
            Self::U32 => f64::from(u32::from_le_bytes([byte(0), byte(1), byte(2), byte(3)])),
            Self::F32 => f64::from(f32::from_le_bytes([byte(0), byte(1), byte(2), byte(3)])),
        };
        if !v.is_finite() {
            return 0.0;
        }
        if !normalized {
            return v;
        }
        match self {
            Self::I8 => (v / 127.0).max(-1.0),
            Self::U8 => v / 255.0,
            Self::I16 => (v / 32767.0).max(-1.0),
            Self::U16 => v / 65535.0,
            Self::U32 => v / 4_294_967_295.0,
            Self::F32 => v,
        }
    }
}

/// How many components an accessor type has.
fn width_of(t: &str) -> Option<usize> {
    Some(match t {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" | "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        _ => return None,
    })
}

/// An accessor read out: its elements, `width` numbers each, one after the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accessor {
    pub width: usize,
    pub values: Vec<f64>,
}

impl Accessor {
    pub fn count(&self) -> usize {
        self.values.len().checked_div(self.width).unwrap_or(0)
    }

    /// Element `i` as `N` numbers (missing ones 0).
    pub fn get<const N: usize>(&self, i: usize) -> [f64; N] {
        let mut out = [0.0; N];
        for (k, o) in out.iter_mut().enumerate().take(self.width) {
            *o = self.values.get(i * self.width + k).copied().unwrap_or(0.0);
        }
        out
    }
}

/// The document's JSON and its buffers' bytes, for reading accessors and images.
pub(super) struct Data<'a> {
    pub json: &'a Value,
    /// Each buffer's bytes (`None`: it couldn't be read).
    pub buffers: Vec<Option<Vec<u8>>>,
}

impl Data<'_> {
    /// The bytes of buffer view `i`, with its stride (0: tightly packed).
    fn view(&self, i: usize) -> Result<(&[u8], usize), String> {
        let v = arr(self.json, "bufferViews").get(i).ok_or_else(|| format!("buffer view {i} doesn't exist"))?;
        let b = usize_of(v, "buffer").ok_or("a buffer view names no buffer")?;
        let buf = self.buffers.get(b).and_then(Option::as_ref).ok_or_else(|| format!("buffer {b} doesn't exist or couldn't be read"))?;
        let off = usize_of(v, "byteOffset").unwrap_or(0);
        let len = usize_of(v, "byteLength").ok_or("a buffer view has no byteLength")?;
        let end = off.checked_add(len).ok_or("a buffer view overflows")?;
        let bytes = buf.get(off..end).ok_or_else(|| format!("buffer view {i} runs past its buffer"))?;
        let stride = usize_of(v, "byteStride").unwrap_or(0);
        if stride != 0 && !(4..=252).contains(&stride) {
            return Err(format!("buffer view {i}: byteStride {stride} is outside 4–252"));
        }
        Ok((bytes, stride))
    }

    /// The bytes of buffer view `i` (an image's).
    pub fn view_bytes(&self, i: usize) -> Result<&[u8], String> {
        self.view(i).map(|(b, _)| b)
    }

    /// Accessor `i` read out, sparse values substituted.
    pub fn accessor(&self, i: usize) -> Result<Accessor, String> {
        let a = arr(self.json, "accessors").get(i).ok_or_else(|| format!("accessor {i} doesn't exist"))?;
        let comp =
            a.get("componentType").and_then(Value::as_u64).and_then(Component::of).ok_or_else(|| format!("accessor {i}: unknown componentType"))?;
        let width = str_of(a, "type").and_then(width_of).ok_or_else(|| format!("accessor {i}: unknown type"))?;
        let count = usize_of(a, "count").ok_or_else(|| format!("accessor {i} has no count"))?;
        if count > MAX_ELEMENTS {
            return Err(format!("accessor {i} holds {count} elements: more than the {MAX_ELEMENTS} read"));
        }
        let normalized = a.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let size = comp.size();
        let elem = size * width;
        let mut values = vec![0.0; count * width];
        // without a buffer view the elements are zeros (sparse values may follow)
        if let Some(view) = usize_of(a, "bufferView") {
            let (bytes, stride) = self.view(view)?;
            let stride = if stride == 0 { elem } else { stride };
            let off = usize_of(a, "byteOffset").unwrap_or(0);
            if count > 0 {
                let end = stride.checked_mul(count - 1).and_then(|s| s.checked_add(off)).and_then(|e| e.checked_add(elem));
                if end.is_none_or(|e| e > bytes.len()) {
                    return Err(format!("accessor {i} runs past its buffer view"));
                }
            }
            for (e, row) in values.chunks_mut(width).enumerate() {
                let at = off + e * stride;
                for (k, v) in row.iter_mut().enumerate() {
                    let s = at + k * size;
                    *v = comp.read(bytes.get(s..s + size).unwrap_or(&[]), normalized);
                }
            }
        }
        if let Some(sp) = a.get("sparse") {
            let n = usize_of(sp, "count").ok_or("a sparse accessor has no count")?;
            if n > count {
                return Err(format!("accessor {i}: more sparse values than elements"));
            }
            let ix = sp.get("indices").ok_or("a sparse accessor has no indices")?;
            let ic = ix.get("componentType").and_then(Value::as_u64).and_then(Component::of).ok_or("sparse indices: unknown componentType")?;
            let (ib, _) = self.view(usize_of(ix, "bufferView").ok_or("sparse indices name no buffer view")?)?;
            let io = usize_of(ix, "byteOffset").unwrap_or(0);
            let vs = sp.get("values").ok_or("a sparse accessor has no values")?;
            let (vb, _) = self.view(usize_of(vs, "bufferView").ok_or("sparse values name no buffer view")?)?;
            let vo = usize_of(vs, "byteOffset").unwrap_or(0);
            for k in 0..n {
                let s = io + k * ic.size();
                let at = ic.read(ib.get(s..s + ic.size()).ok_or("sparse indices run past their view")?, false) as usize;
                let row = values.get_mut(at * width..at * width + width).ok_or("a sparse index is out of range")?;
                for (c, v) in row.iter_mut().enumerate() {
                    let s = vo + (k * width + c) * size;
                    *v = comp.read(vb.get(s..s + size).ok_or("sparse values run past their view")?, normalized);
                }
            }
        }
        Ok(Accessor { width, values })
    }

    /// Accessor `i` as vertex indices, each below `limit`.
    pub fn indices(&self, i: usize, limit: usize) -> Result<Vec<usize>, String> {
        let a = self.accessor(i)?;
        if a.width != 1 {
            return Err(format!("accessor {i}: indices must be scalars"));
        }
        a.values
            .iter()
            .map(|v| {
                let k = *v as usize;
                if *v >= 0.0 && k < limit { Ok(k) } else { Err(format!("accessor {i}: index {v} is out of range ({limit} vertices)")) }
            })
            .collect()
    }
}
