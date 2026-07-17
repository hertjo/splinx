//! Untrusted splat files never panic: random bytes, mutated and truncated PLY (binary and ASCII)
//! and `.splat` files, and hostile headers (huge counts, odd types, lists) read as an error or as a
//! scene that projects, renders and vectorizes.
//!
//! `PROPTEST_CASES=20000 cargo test -p jonzier-splat --test reader_props` runs a deeper search.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use jonzier_splat::{Camera, Splats, ply, project, read, render, splatfmt, vectorize};
use proptest::prelude::*;

fn config() -> ProptestConfig {
    let mut c = ProptestConfig { failure_persistence: None, ..ProptestConfig::default() };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        c.cases = 128;
    }
    c
}

/// Whatever reads must also survive the rest of the pipeline.
fn exercise(name: &str, bytes: &[u8]) {
    if let Ok((s, _)) = read(name, bytes) {
        s.validate().unwrap();
        use_scene(&s);
    }
}

fn use_scene(s: &Splats) {
    let cam = match s.robust_bounds(0.01, 0.99) {
        Some(b) => Camera { azimuth: 20.0, elevation: 10.0, ..Camera::default() }.fit(&b, 1.0, 1.1),
        None => Camera::default(),
    };
    let v = cam.view(48, 32);
    let p = project(s, &v);
    let _ = vectorize(&p, 10, 48.0, 32.0);
    let _ = render(s, &cam, 48, 32, None).unwrap();
}

fn sample_ply(n: usize) -> Vec<u8> {
    let means: Vec<[f32; 3]> = (0..n).map(|i| [i as f32 * 0.1, (i % 3) as f32, 1.0]).collect();
    let mut attrs = BTreeMap::new();
    attrs.insert("f_lang_0".to_string(), (0..n).map(|i| i as f32).collect());
    ply::write_gaussians(&means, &vec![[-2.0, -2.5, -3.0]; n], &vec![[1.0, 0.1, 0.2, 0.3]; n], &vec![[0.3, -0.2, 0.1]; n], &vec![1.0; n], &attrs)
}

fn ascii_ply(n: usize) -> Vec<u8> {
    let mut s = format!(
        "ply\nformat ascii 1.0\nelement vertex {n}\nproperty float x\nproperty float y\nproperty float z\nproperty float opacity\nproperty float scale_0\nproperty float scale_1\nproperty float scale_2\nend_header\n"
    );
    for i in 0..n {
        s.push_str(&format!("{i} 0 1 0.5 -2 -2 -2\n"));
    }
    s.into_bytes()
}

const TYPES: [&str; 10] = ["char", "uchar", "short", "ushort", "int", "uint", "float", "double", "int8", "float64"];

proptest! {
    #![proptest_config(config())]

    #[test]
    fn random_bytes(bytes in proptest::collection::vec(any::<u8>(), 0..512), splat_ext in any::<bool>()) {
        exercise(if splat_ext { "x.splat" } else { "x.ply" }, &bytes);
        let mut ply = b"ply\n".to_vec();
        ply.extend(&bytes);
        exercise("x.ply", &ply);
    }

    #[test]
    fn mutated_binary_ply(flips in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..16), cut in any::<prop::sample::Index>()) {
        let mut b = sample_ply(6);
        for (at, v) in flips {
            let i = at.index(b.len());
            b[i] = v;
        }
        exercise("x.ply", &b);
        let n = cut.index(b.len());
        exercise("x.ply", &b[..n]);
    }

    #[test]
    fn mutated_ascii_ply(flips in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..8)) {
        let mut b = ascii_ply(4);
        for (at, v) in flips {
            let i = at.index(b.len());
            b[i] = v;
        }
        exercise("x.ply", &b);
    }

    #[test]
    fn hostile_headers(count in prop_oneof![Just(u64::MAX), Just(0u64), 0u64..10, Just(1u64 << 40)],
                       types in proptest::collection::vec(0usize..TYPES.len(), 1..6),
                       list in any::<bool>(), big_endian in any::<bool>(), body in proptest::collection::vec(any::<u8>(), 0..256)) {
        let mut h = format!("ply\nformat {} 1.0\n", if big_endian { "binary_big_endian" } else { "binary_little_endian" });
        if list {
            h.push_str(&format!("element face {count}\nproperty list uchar int vertex_indices\n"));
        }
        h.push_str(&format!("element vertex {count}\nproperty float x\nproperty float y\nproperty float z\n"));
        for (k, t) in types.iter().enumerate() {
            h.push_str(&format!("property {} extra_{k}\n", TYPES[*t]));
        }
        h.push_str("end_header\n");
        let mut b = h.into_bytes();
        b.extend(body);
        exercise("x.ply", &b);
    }

    #[test]
    fn splat_records(records in proptest::collection::vec(any::<[u8; 32]>(), 1..20), tail in 0usize..32) {
        let mut b: Vec<u8> = records.concat();
        exercise("x.splat", &b);
        b.extend(std::iter::repeat_n(7u8, tail));
        exercise("x.splat", &b);
    }
}

#[test]
fn nan_and_inf_values_are_tamed() {
    let means = vec![[f32::NAN, f32::INFINITY, 1.0], [0.0, 0.0, 0.0]];
    let b = ply::write_gaussians(
        &means,
        &[[f32::INFINITY, -1e30, 0.0], [0.0; 3]],
        &[[f32::NAN; 4], [0.0; 4]],
        &[[f32::NAN; 3], [0.0; 3]],
        &[f32::NAN, 1.0],
        &BTreeMap::new(),
    );
    let (s, _) = read("x.ply", &b).unwrap();
    assert!(s.means.iter().flatten().all(|v| v.is_finite()));
    assert!(s.covariances.iter().flatten().all(|v| v.is_finite()));
    use_scene(&s);
    let r = splatfmt::record([f32::NAN; 3], [f32::INFINITY; 3], [1, 2, 3, 4], [0; 4]);
    let (s, _) = read("y.splat", &r).unwrap();
    use_scene(&s);
}
