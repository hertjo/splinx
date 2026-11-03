//! The compressed formats (`.spz`, compressed PLY, `.sog`) read back what files written to their specs here hold.

use crate::{Layout, SH_C0, Splats, covariance, detect, read};

/// One splat: mean, σ, rotation (w, x, y, z), colour (0–1), opacity (0–1).
pub(crate) type Gaussian = ([f32; 3], [f32; 3], [f32; 4], [f32; 3], f32);

/// Three splats: (mean, σ, rotation (w, x, y, z), colour, opacity).
fn scene() -> Vec<Gaussian> {
    let h = std::f32::consts::FRAC_1_SQRT_2;
    vec![
        ([0.5, -1.25, 2.0], [0.05, 0.1, 0.02], [1.0, 0.0, 0.0, 0.0], [0.9, 0.2, 0.1], 0.8),
        ([-1.0, 0.25, -0.75], [0.2, 0.04, 0.08], [h, 0.0, 0.0, h], [0.1, 0.6, 0.9], 0.5),
        ([2.5, 1.5, 0.125], [0.03, 0.03, 0.12], [0.5, 0.5, 0.5, 0.5], [0.4, 0.4, 0.4], 0.25),
    ]
}

/// `got` holds `want`'s splats, within the formats' quantization.
fn same(got: &Splats, want: &[Gaussian], tol: (f32, f32, f32)) {
    assert_eq!(got.len(), want.len());
    for (i, (m, sigma, q, c, o)) in want.iter().enumerate() {
        for k in 0..3 {
            assert!((got.means[i][k] - m[k]).abs() < tol.0, "splat {i} mean {:?} vs {m:?}", got.means[i]);
            assert!((got.colours[i][k] - c[k]).abs() < tol.1, "splat {i} colour {:?} vs {c:?}", got.colours[i]);
        }
        assert!((got.opacities[i] - o).abs() < tol.1, "splat {i} opacity {} vs {o}", got.opacities[i]);
        // the covariance: size and turn together, relative to its scale
        let cov = covariance(*sigma, *q);
        let big = cov.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        for (a, b) in got.covariances[i].iter().zip(cov) {
            assert!((a - b).abs() < tol.2 * big, "splat {i} covariance {:?} vs {cov:?}", got.covariances[i]);
        }
    }
}

#[test]
fn spz_version_2_reads_back_what_it_holds() {
    let bytes = crate::spz::write_v2(&scene());
    assert_eq!(detect("scene.spz", &bytes), Some(Layout::Spz));
    let (s, layout) = read("scene.spz", &bytes).unwrap();
    assert_eq!(layout, Layout::Spz);
    // positions to 1/4096, colours and opacity to a byte, sizes to e^(1/32), rotations to 1/127
    same(&s, &scene(), (1e-3, 0.02, 0.15));
}

#[test]
fn spz_version_3_rotations_are_the_smallest_three() {
    // one splat turned 90° about z, written as version 3 (uncompressed, which the reader also takes)
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let mut raw = Vec::new();
    raw.extend(0x5053_474eu32.to_le_bytes());
    raw.extend(3u32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    raw.extend([0u8, 8, 0, 0]);
    raw.extend([0u8; 9]); // at the origin
    raw.push(255);
    raw.extend([128u8; 3]);
    raw.extend([(((0.1f32).ln() + 10.0) * 16.0) as u8, (((0.02f32).ln() + 10.0) * 16.0) as u8, (((0.02f32).ln() + 10.0) * 16.0) as u8]);
    // (x, y, z, w) in right-up-back = (0, 0, −h, h) for +90° about our z (their z is −ours): largest w (index 3);
    // the others from index 2 down to 0 in the low bits up, 10 bits each (9 of magnitude, then the sign)
    let comp = |v: f32| ((v.abs() / h * 511.0).round() as u32) | (u32::from(v < 0.0) << 9);
    let packed = (3u32 << 30) | (comp(0.0) << 20) | (comp(0.0) << 10) | comp(-h);
    raw.extend(packed.to_le_bytes());
    let s = crate::spz::read(&raw).unwrap();
    let want = covariance([0.1, 0.02, 0.02], [h, 0.0, 0.0, h]);
    for (a, b) in s.covariances[0].iter().zip(want) {
        assert!((a - b).abs() < 2e-4, "{:?} vs {want:?}", s.covariances[0]);
    }
}

/// A compressed PLY of `splats` (one chunk), as SuperSplat writes it.
fn compressed_ply(splats: &[Gaussian]) -> Vec<u8> {
    let n = splats.len();
    let mut out = format!(
        "ply\nformat binary_little_endian 1.0\nelement chunk 1\n{}element vertex {n}\nproperty uint packed_position\nproperty uint packed_rotation\nproperty uint packed_scale\nproperty uint packed_color\nend_header\n",
        ["min_x", "min_y", "min_z", "max_x", "max_y", "max_z", "min_scale_x", "min_scale_y", "min_scale_z", "max_scale_x", "max_scale_y", "max_scale_z"]
            .map(|p| format!("property float {p}\n"))
            .concat()
    )
    .into_bytes();
    let (lo, hi) = ([-3.0f32; 3], [3.0f32; 3]);
    let (slo, shi) = ([-5.0f32; 3], [0.0f32; 3]);
    for v in lo.iter().chain(&hi).chain(&slo).chain(&shi) {
        out.extend(v.to_le_bytes());
    }
    let pack = |t: [f32; 3]| {
        let q = |v: f32, bits: u32| (v.clamp(0.0, 1.0) * ((1u32 << bits) - 1) as f32).round() as u32;
        (q(t[0], 11) << 21) | (q(t[1], 10) << 11) | q(t[2], 11)
    };
    for (m, sigma, q, c, o) in splats {
        let pos = pack([0, 1, 2].map(|k| (m[k] - lo[k]) / (hi[k] - lo[k])));
        let scale = pack([0, 1, 2].map(|k| (sigma[k].ln() - slo[k]) / (shi[k] - slo[k])));
        // the largest component of (w, x, y, z), made positive; the others ×1/√2 about ½, 10 bits each
        let largest = (0..4).max_by(|a, b| q[*a].abs().total_cmp(&q[*b].abs())).unwrap_or(0);
        let q = if q[largest] < 0.0 { q.map(|v| -v) } else { *q };
        let mut rot = (largest as u32) << 30;
        let mut shift = 20;
        for (j, v) in q.iter().enumerate() {
            if j != largest {
                rot |= (((v * std::f32::consts::FRAC_1_SQRT_2 + 0.5) * 1023.0).round().clamp(0.0, 1023.0) as u32) << shift;
                shift -= 10;
            }
        }
        let byte = |v: f32| (v * 255.0).round() as u32;
        let col = (byte(c[0]) << 24) | (byte(c[1]) << 16) | (byte(c[2]) << 8) | byte(*o);
        for v in [pos, rot, scale, col] {
            out.extend(v.to_le_bytes());
        }
    }
    out
}

#[test]
fn a_compressed_ply_reads_back_what_it_holds() {
    let bytes = compressed_ply(&scene());
    let (s, layout) = read("scene.compressed.ply", &bytes).unwrap();
    assert_eq!(layout, Layout::Ply);
    // positions to 6/2047 of the chunk, colours to a byte, sizes to e^(5/1023), rotations to 1/1023
    same(&s, &scene(), (4e-3, 0.01, 0.05));
}

/// A stored (uncompressed) zip of `files`.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = out.len() as u32;
        let head = |sig: &[u8; 4], central: bool| {
            let mut h = sig.to_vec();
            if central {
                h.extend([20u8, 0]);
            }
            h.extend([20u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend([0u8, 0]);
            if central {
                h.extend([0u8; 10]);
                h.extend(at.to_le_bytes());
            }
            h.extend(name.as_bytes());
            h
        };
        out.extend(head(b"PK\x03\x04", false));
        out.extend(data);
        dir.extend(head(b"PK\x01\x02", true));
    }
    let start = out.len() as u32;
    out.extend(&dir);
    out.extend(b"PK\x05\x06");
    out.extend([0u8; 4]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((dir.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0u8, 0]);
    out
}

/// A lossless WebP of RGBA `px` (`w` × 1).
fn webp(px: &[u8], w: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image_webp::WebPEncoder::new(&mut out).encode(px, w, 1, image_webp::ColorType::Rgba8).unwrap();
    out
}

#[test]
fn a_sog_bundle_reads_back_what_it_holds() {
    let sc = scene();
    let n = sc.len();
    let log = |x: f32| x.signum() * (x.abs() + 1.0).ln();
    let (mins, maxs) = ([-3.0f32; 3].map(log), [3.0f32; 3].map(log));
    // codebooks: log σ from −6 to 0, SH DC from −2 to 2, 256 steps each
    let scode: Vec<f32> = (0..256).map(|i| -6.0 + 6.0 * i as f32 / 255.0).collect();
    let ccode: Vec<f32> = (0..256).map(|i| -2.0 + 4.0 * i as f32 / 255.0).collect();
    let nearest = |code: &[f32], v: f32| (0..256).min_by(|a, b| (code[*a] - v).abs().total_cmp(&(code[*b] - v).abs())).unwrap_or(0) as u8;
    let (mut lo, mut hi, mut quats, mut scales, mut sh0) = (vec![], vec![], vec![], vec![], vec![]);
    for (m, sigma, q, c, o) in &sc {
        let v = [0, 1, 2].map(|k| ((log(m[k]) - mins[k]) / (maxs[k] - mins[k]) * 65535.0).round() as u16);
        lo.extend([v[0] as u8, v[1] as u8, v[2] as u8, 255]);
        hi.extend([(v[0] >> 8) as u8, (v[1] >> 8) as u8, (v[2] >> 8) as u8, 255]);
        let largest = (0..4).max_by(|a, b| q[*a].abs().total_cmp(&q[*b].abs())).unwrap_or(0);
        let q = if q[largest] < 0.0 { q.map(|v| -v) } else { *q };
        let others: Vec<u8> =
            (0..4).filter(|j| *j != largest).map(|j| ((q[j] * std::f32::consts::SQRT_2 + 1.0) / 2.0 * 255.0).round() as u8).collect();
        quats.extend([others[0], others[1], others[2], 252 + largest as u8]);
        scales.extend([0, 1, 2].map(|k| nearest(&scode, sigma[k].ln())));
        scales.push(255);
        sh0.extend([0, 1, 2].map(|k| nearest(&ccode, (c[k] - 0.5) / SH_C0)));
        sh0.push((o * 255.0).round() as u8);
    }
    let meta = serde_json::json!({
        "version": 2, "count": n,
        "means": {"mins": mins, "maxs": maxs, "files": ["means_l.webp", "means_u.webp"]},
        "scales": {"codebook": scode, "files": ["scales.webp"]},
        "quats": {"files": ["quats.webp"]},
        "sh0": {"codebook": ccode, "files": ["sh0.webp"]},
    });
    let w = n as u32;
    let bytes = zip(&[
        ("meta.json", meta.to_string().into_bytes()),
        ("means_l.webp", webp(&lo, w)),
        ("means_u.webp", webp(&hi, w)),
        ("quats.webp", webp(&quats, w)),
        ("scales.webp", webp(&scales, w)),
        ("sh0.webp", webp(&sh0, w)),
    ]);
    assert_eq!(detect("fly.sog", &bytes), Some(Layout::Sog));
    let (s, layout) = read("fly.sog", &bytes).unwrap();
    assert_eq!(layout, Layout::Sog);
    // positions to 16 bits of a log range, colours to the codebook's step (×C0), sizes to its step (e^(3/255))
    same(&s, &scene(), (1e-3, 0.01, 0.06));
}

#[test]
fn broken_compressed_files_are_errors_not_crashes() {
    let spz = crate::spz::write_v2(&scene());
    for cut in [10, 40, spz.len() - 3] {
        assert!(read("x.spz", &spz[..cut]).is_err(), "spz cut at {cut}");
    }
    let ply = compressed_ply(&scene());
    assert!(read("x.ply", &ply[..ply.len() - 5]).is_err());
    assert!(read("x.sog", b"PK\x03\x04 not really a zip").is_err());
    let mut bad = 0x5053_474eu32.to_le_bytes().to_vec();
    bad.extend(9u32.to_le_bytes());
    bad.extend([0u8; 8]);
    assert!(read("x.spz", &bad).is_err(), "an unknown version");
}
