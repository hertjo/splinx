//! Sparse symmetric solves for `raster-serve` (geometry processing: Laplacians, heat flow, eigenmodes).
//!
//! Request: `SXS1`, u32 n, u32 nnz, u32 op, u32 k, then the matrix's lower triangle as nnz u32 rows, nnz u32
//! columns and nnz f64 values (duplicates summed by the client).
//! - op 0, solve: then n·k f64 right-hand sides (column by column). Reply: `SXR1`, u32 status (0 ok), the n·k
//!   solutions.
//! - op 1, eigenmodes of K φ = λ M φ for a diagonal M: then n f64 masses and f64 σ (below the smallest λ). Reply:
//!   `SXR1`, u32 status, k f64 eigenvalues (ascending), n·k f64 M-orthonormal eigenvectors (column by column).
//!
//! The matrix (K − σM for op 1) is factored once by sparse Cholesky (faer: AMD ordering, supernodal); op 1 then runs
//! shift-invert Lanczos on M^½ (K − σM)⁻¹ M^½ with full reorthogonalisation, so the k smallest eigenvalues come out
//! first.

use std::io::{Read, Write};

use faer::prelude::*;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};

/// The largest system served (unknowns) and the most eigenmodes asked for at once.
const MAX_N: usize = 4_000_000;
const MAX_MODES: usize = 1_000;

fn read_u32s(r: &mut impl Read, n: usize) -> std::io::Result<Vec<u32>> {
    let mut bytes = vec![0u8; n * 4];
    r.read_exact(&mut bytes)?;
    Ok(bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect())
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

/// The lower triangle (and diagonal) of a symmetric matrix, with `shift` added to the diagonal entry i of each
/// listed index (K − σM: the masses times −σ).
fn matrix(n: usize, rows: &[u32], cols: &[u32], vals: &[f64], shift: Option<&[f64]>) -> Result<SparseColMat<u32, f64>, String> {
    let mut trips: Vec<Triplet<u32, u32, f64>> = Vec::with_capacity(vals.len() + n);
    let mut diag = vec![0.0; n];
    for ((&r, &c), &v) in rows.iter().zip(cols).zip(vals) {
        if r as usize >= n || c as usize >= n {
            return Err("an index outside the matrix".into());
        }
        if r == c {
            diag[r as usize] += v;
        } else if r > c {
            trips.push(Triplet { row: r, col: c, val: v });
        }
    }
    if let Some(s) = shift {
        for (d, m) in diag.iter_mut().zip(s) {
            *d += m;
        }
    }
    for (i, d) in diag.into_iter().enumerate() {
        trips.push(Triplet { row: i as u32, col: i as u32, val: d });
    }
    SparseColMat::try_new_from_triplets(n, n, &trips).map_err(|e| format!("{e:?}"))
}

/// Solve A X = B (A symmetric positive definite, its lower triangle given) for k right-hand sides.
pub fn solve(n: usize, rows: &[u32], cols: &[u32], vals: &[f64], rhs: &[f64], k: usize) -> Result<Vec<f64>, String> {
    let a = matrix(n, rows, cols, vals, None)?;
    let llt = a.sp_cholesky(Side::Lower).map_err(|e| format!("not positive definite ({e:?})"))?;
    let mut b = Mat::<f64>::from_fn(n, k, |i, j| rhs[j * n + i]);
    llt.solve_in_place(b.as_mut());
    let mut out = Vec::with_capacity(n * k);
    for j in 0..k {
        out.extend((0..n).map(|i| b[(i, j)]));
    }
    Ok(out)
}

/// The k smallest eigenpairs of K φ = λ M φ (M diagonal, positive): shift-invert Lanczos.
pub fn eigen(n: usize, rows: &[u32], cols: &[u32], vals: &[f64], mass: &[f64], sigma: f64, k: usize) -> Result<(Vec<f64>, Vec<f64>), String> {
    let shift: Vec<f64> = mass.iter().map(|m| -sigma * m).collect();
    let a = matrix(n, rows, cols, vals, Some(&shift))?;
    let llt = a.sp_cholesky(Side::Lower).map_err(|e| format!("K − σM not positive definite ({e:?})"))?;
    let root: Vec<f64> = mass.iter().map(|m| m.max(1e-300).sqrt()).collect();
    // the operator: x ↦ M^½ (K − σM)⁻¹ M^½ x (symmetric; its largest eigenvalues are 1 / (λ − σ) for the smallest λ)
    let op = |x: &[f64]| -> Vec<f64> {
        let mut z = Mat::<f64>::from_fn(n, 1, |i, _| root[i] * x[i]);
        llt.solve_in_place(z.as_mut());
        (0..n).map(|i| root[i] * z[(i, 0)]).collect()
    };
    let steps = (2 * k + 40).min(n);
    let mut q: Vec<Vec<f64>> = Vec::with_capacity(steps + 1);
    // a fixed start (deterministic), not orthogonal to any mode of interest
    let mut v: Vec<f64> = (0..n).map(|i| 1.0 + 0.5 * ((i as f64 * 0.618_034).fract() - 0.5)).collect();
    let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.iter_mut().for_each(|x| *x /= norm);
    q.push(v);
    let (mut alpha, mut beta) = (Vec::with_capacity(steps), Vec::with_capacity(steps));
    for j in 0..steps {
        let mut w = op(&q[j]);
        let a_j: f64 = w.iter().zip(&q[j]).map(|(a, b)| a * b).sum();
        alpha.push(a_j);
        for _ in 0..2 {
            // full reorthogonalisation, twice ("twice is enough")
            for qi in &q {
                let c: f64 = w.iter().zip(qi).map(|(a, b)| a * b).sum();
                w.iter_mut().zip(qi).for_each(|(a, b)| *a -= c * b);
            }
        }
        let b_j = w.iter().map(|x| x * x).sum::<f64>().sqrt();
        if j + 1 == steps || b_j < 1e-12 {
            break;
        }
        beta.push(b_j);
        w.iter_mut().for_each(|x| *x /= b_j);
        q.push(w);
    }
    let m = alpha.len();
    let t = Mat::<f64>::from_fn(m, m, |i, j| {
        if i == j {
            alpha[i]
        } else if i == j + 1 {
            beta[j]
        } else if j == i + 1 {
            beta[i]
        } else {
            0.0
        }
    });
    let evd = t.self_adjoint_eigen(Side::Lower).map_err(|e| format!("{e:?}"))?;
    let (s, u) = (evd.S(), evd.U());
    let k = k.min(m);
    let mut values = Vec::with_capacity(k);
    let mut vectors = Vec::with_capacity(n * k);
    for idx in (m - k..m).rev() {
        // the largest θ first: the smallest λ = σ + 1/θ
        let theta = s[idx];
        values.push(sigma + 1.0 / theta);
        let mut phi = vec![0.0; n];
        for (r, qr) in q.iter().enumerate().take(m) {
            let c = u[(r, idx)];
            phi.iter_mut().zip(qr).for_each(|(p, x)| *p += c * x);
        }
        // ψ = Q y is orthonormal; φ = M^-½ ψ is M-orthonormal
        phi.iter_mut().zip(&root).for_each(|(p, r)| *p /= r);
        vectors.extend(phi);
    }
    Ok((values, vectors))
}

/// Serve one `SXS1` request whose 20-byte head has been read.
pub fn serve(head: &[u8; 20], input: &mut impl Read, output: &mut impl Write) -> Result<(), String> {
    let at = |o: usize| u32::from_le_bytes([head[o], head[o + 1], head[o + 2], head[o + 3]]) as usize;
    let (n, nnz, op, k) = (at(4), at(8), at(12), at(16));
    let io = |e: std::io::Error| format!("raster-serve: {e}");
    if n == 0 || n > MAX_N || nnz > 64 * MAX_N || k == 0 || k > MAX_MODES.max(n.min(64)) && op == 1 {
        return Err(format!("raster-serve: sparse system out of range (n {n}, nnz {nnz}, k {k})"));
    }
    let rows = read_u32s(input, nnz).map_err(io)?;
    let cols = read_u32s(input, nnz).map_err(io)?;
    let vals = read_f64s(input, nnz).map_err(io)?;
    let reply = match op {
        0 => {
            let rhs = read_f64s(input, n * k).map_err(io)?;
            solve(n, &rows, &cols, &vals, &rhs, k).map(|x| (vec![], x))
        }
        1 => {
            let mass = read_f64s(input, n).map_err(io)?;
            let sigma = read_f64s(input, 1).map_err(io)?[0];
            eigen(n, &rows, &cols, &vals, &mass, sigma, k)
        }
        _ => return Err(format!("raster-serve: unknown sparse operation {op}")),
    };
    output.write_all(b"SXR1").map_err(io)?;
    match reply {
        Ok((values, x)) => {
            output.write_all(&0u32.to_le_bytes()).map_err(io)?;
            write_f64s(output, &values).map_err(io)?;
            write_f64s(output, &x).map_err(io)?;
        }
        Err(e) => {
            eprintln!("raster-serve: {e}");
            output.write_all(&1u32.to_le_bytes()).map_err(io)?;
        }
    }
    output.flush().map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The path graph's Laplacian on n nodes (lower triangle).
    fn path(n: usize) -> (Vec<u32>, Vec<u32>, Vec<f64>) {
        let (mut r, mut c, mut v) = (vec![], vec![], vec![]);
        for i in 0..n {
            let deg = if i == 0 || i == n - 1 { 1.0 } else { 2.0 };
            r.push(i as u32);
            c.push(i as u32);
            v.push(deg);
            if i + 1 < n {
                r.push(i as u32 + 1);
                c.push(i as u32);
                v.push(-1.0);
            }
        }
        (r, c, v)
    }

    #[test]
    fn solves_a_shifted_laplacian() {
        let n = 200;
        let (r, c, mut v) = path(n);
        for (i, x) in v.iter_mut().enumerate() {
            if r[i] == c[i] {
                *x += 0.5;
            }
        }
        let b: Vec<f64> = (0..n).map(|i| (i as f64 * 0.1).sin()).collect();
        let x = solve(n, &r, &c, &v, &b, 1).unwrap();
        // A x = b, checked row by row
        for i in 0..n {
            let mut ax = (if i == 0 || i == n - 1 { 1.0 } else { 2.0 } + 0.5) * x[i];
            if i > 0 {
                ax -= x[i - 1];
            }
            if i + 1 < n {
                ax -= x[i + 1];
            }
            assert!((ax - b[i]).abs() < 1e-9, "row {i}: {ax} vs {}", b[i]);
        }
    }

    #[test]
    fn finds_the_path_graphs_spectrum() {
        // eigenvalues of the path graph's Laplacian: 2 − 2 cos(π j / n)
        let n = 300;
        let (r, c, v) = path(n);
        let mass = vec![1.0; n];
        let (vals, vecs) = eigen(n, &r, &c, &v, &mass, -1e-3, 12).unwrap();
        for (j, l) in vals.iter().enumerate() {
            let want = 2.0 - 2.0 * (std::f64::consts::PI * j as f64 / n as f64).cos();
            assert!((l - want).abs() < 1e-8, "λ{j} = {l}, want {want}");
        }
        // M-orthonormal
        for a in 0..12 {
            for b in 0..12 {
                let d: f64 = (0..n).map(|i| vecs[a * n + i] * vecs[b * n + i]).sum();
                assert!((d - if a == b { 1.0 } else { 0.0 }).abs() < 1e-8);
            }
        }
    }
}
