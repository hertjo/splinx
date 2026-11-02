//! `splinx-cli raster-serve`: the triangle rasteriser for Python's `Scene3D`, as a long-lived helper
//! speaking a small binary protocol on stdin/stdout (all numbers little-endian).
//!
//! Request: `SXR1`, then u32 width, u32 height, u32 triangles, u32 flags (bit 0: the current
//! image and depth follow; otherwise both start empty), [image: w·h·4 bytes, depth: w·h f64],
//! then x, y, z (3 f64 per triangle each) and colours (9 f64 per triangle).
//! Reply: `SXR1`, u32 status (0 ok), then the image (w·h·4 bytes) and depth (w·h f64).
//!
//! Depth of field: `SXD1`, u32 width, u32 height, u32 0, u32 0, then f64 focus, range and largest
//! radius (pixels), the image (w·h·4 bytes, straight alpha) and its depth (w·h f64). Reply: `SXR1`,
//! u32 status, the blurred image.
//!
//! Ambient occlusion: `SXA1`, u32 width, u32 height, u32 0, u32 0, then f64 radius (pixels), reach
//! (depth units) and strength, the image and its depth as for depth of field. Reply: `SXR1`, u32
//! status, the shaded image.
//!
//! Sparse symmetric solves and eigenmodes (geometry processing): `SXS1`, see [`crate::sparse`].
//!
//! 2D liquid (Position Based Fluids, `splinx_sim::Fluid`): `SXF1`, u32 particles, u32 frames, u32 flags (bit 0: a
//! shelf follows), u32 0, then f64 spacing, left, right, floor, gravity, seconds per frame, mixing, [shelf x0, x1,
//! y], the particles' positions (2 f64 each) and dyes (3 f64 each, linear RGB). Reply: `SXR1`, u32 status, then per
//! frame the positions and dyes. The helper ends when stdin closes.

use std::io::{BufReader, BufWriter, Read, Write};

use splinx_three::ao::{Occlusion, ambient_occlusion};
use splinx_three::dof::depth_of_field;
use splinx_three::raster::{Triangles, rasterize};

/// The largest image a request may ask for (pixels): 16k × 16k.
const MAX_PIXELS: usize = 1 << 28;
/// The most triangles one request may carry.
const MAX_TRIANGLES: usize = 1 << 25;

fn u32_at(b: &[u8]) -> usize {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize
}

fn read_f64s(r: &mut impl Read, n: usize) -> std::io::Result<Vec<f64>> {
    let mut bytes = vec![0u8; n * 8];
    r.read_exact(&mut bytes)?;
    Ok(bytes.as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c)).collect())
}

fn write_f64s(w: &mut impl Write, v: &[f64]) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(v.len() * 8);
    for x in v {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    w.write_all(&bytes)
}

pub fn run(_args: &[String]) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut input = BufReader::with_capacity(1 << 20, std::io::stdin().lock());
    let mut output = BufWriter::with_capacity(1 << 20, std::io::stdout().lock());
    loop {
        let mut head = [0u8; 20];
        match input.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(format!("raster-serve: {e}")),
        }
        if &head[0..4] == b"SXS1" {
            crate::sparse::serve(&head, &mut input, &mut output)?;
            continue;
        }
        if &head[0..4] == b"SXF1" {
            let (n, frames, flags) = (u32_at(&head[4..]), u32_at(&head[8..]), u32_at(&head[12..]));
            if n > splinx_sim::MAX_PARTICLES || frames > 100_000 || n.saturating_mul(frames) > 1 << 26 {
                return Err(format!("raster-serve: liquid too large ({n} particles, {frames} frames)"));
            }
            let io = |e: std::io::Error| format!("raster-serve: {e}");
            let p = read_f64s(&mut input, 7).map_err(io)?;
            let shelf = if flags & 1 == 1 { read_f64s(&mut input, 3).map_err(io)? } else { vec![] };
            let pos = read_f64s(&mut input, 2 * n).map_err(io)?;
            let dye = read_f64s(&mut input, 3 * n).map_err(io)?;
            let mut fluid = splinx_sim::Fluid {
                pos: pos.as_chunks::<2>().0.to_vec(),
                vel: vec![[0.0; 2]; n],
                spacing: p[0].clamp(0.5, 1e4),
                left: p[1],
                right: p[2],
                floor: p[3],
                shelf: (shelf.len() == 3).then(|| (shelf[0], shelf[1], shelf[2])),
                container: None,
                gravity: p[4],
                time: 0.0,
                dye: dye.as_chunks::<3>().0.to_vec(),
                mixing: p[6].max(0.0),
            };
            output.write_all(b"SXR1").map_err(io)?;
            output.write_all(&0u32.to_le_bytes()).map_err(io)?;
            for k in 0..frames {
                if k > 0 {
                    fluid.advance_to(k as f64 * p[5]);
                }
                let flat: Vec<f64> = fluid.pos.iter().flatten().chain(fluid.dye.iter().flatten()).copied().collect();
                write_f64s(&mut output, &flat).map_err(io)?;
            }
            output.flush().map_err(io)?;
            continue;
        }
        let kind = match &head[0..4] {
            b"SXR1" => 0,
            b"SXD1" => 1,
            b"SXA1" => 2,
            _ => return Err("raster-serve: not a raster request".into()),
        };
        let (w, h, n, flags) = (u32_at(&head[4..]), u32_at(&head[8..]), u32_at(&head[12..]), u32_at(&head[16..]));
        if w.saturating_mul(h) > MAX_PIXELS || n > MAX_TRIANGLES {
            return Err(format!("raster-serve: request too large ({w}×{h}, {n} triangles)"));
        }
        let io = |e: std::io::Error| format!("raster-serve: {e}");
        if kind > 0 {
            let p = read_f64s(&mut input, 3).map_err(io)?;
            let mut rgba = vec![0u8; w * h * 4];
            input.read_exact(&mut rgba).map_err(io)?;
            let depth = read_f64s(&mut input, w * h).map_err(io)?;
            if kind == 1 {
                depth_of_field(&mut rgba, &depth, w, h, p[0], p[1], p[2]);
            } else {
                ambient_occlusion(&mut rgba, &depth, w, h, Occlusion { radius: p[0], reach: p[1], strength: p[2] }, threads);
            }
            output.write_all(b"SXR1").map_err(io)?;
            output.write_all(&0u32.to_le_bytes()).map_err(io)?;
            output.write_all(&rgba).map_err(io)?;
            output.flush().map_err(io)?;
            continue;
        }
        let (mut rgba, mut depth) = if flags & 1 == 1 {
            let mut rgba = vec![0u8; w * h * 4];
            input.read_exact(&mut rgba).map_err(io)?;
            (rgba, read_f64s(&mut input, w * h).map_err(io)?)
        } else {
            (vec![0u8; w * h * 4], vec![f64::NEG_INFINITY; w * h])
        };
        let x = read_f64s(&mut input, 3 * n).map_err(io)?;
        let y = read_f64s(&mut input, 3 * n).map_err(io)?;
        let z = read_f64s(&mut input, 3 * n).map_err(io)?;
        let rgb = read_f64s(&mut input, 9 * n).map_err(io)?;
        rasterize(&Triangles { x: &x, y: &y, z: &z, rgb: &rgb }, &mut rgba, &mut depth, w, h, threads);
        output.write_all(b"SXR1").map_err(io)?;
        output.write_all(&0u32.to_le_bytes()).map_err(io)?;
        output.write_all(&rgba).map_err(io)?;
        write_f64s(&mut output, &depth).map_err(io)?;
        output.flush().map_err(io)?;
    }
}
