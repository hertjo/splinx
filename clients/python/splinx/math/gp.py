"""Geometry processing on triangle meshes: the operators of discrete differential geometry and the algorithms built
on them, computed (not just drawn): the cotan Laplacian and mass, gradient and divergence, sparse solves and
eigenmodes, heat-method geodesic distance and more.

    L, M = gp.laplacian(V, F), gp.mass(V, F)       # L positive semidefinite (sparse), M lumped (a vector)
    d = gp.geodesic_distance(V, F, source=0)        # the heat method: distance along the surface
    lam, phi = gp.eigenmodes(V, F, 50)              # manifold harmonics: L φ = λ M φ

Solves and eigenmodes run in the native helper (sparse Cholesky, shift-invert Lanczos) when it's there, and in numpy
otherwise (preconditioned conjugate gradients; a dense eigensolver for small meshes), so results never depend on it;
only speed does. Conventions as in Crane's notes: L = ½ Σ (cot α + cot β) on edges, so ⟨u, L u⟩ = ∫ |∇u|².
"""
from __future__ import annotations

import numpy as np

from .. import native

__all__ = ["Sparse", "laplacian", "mass", "gradient", "divergence", "solve", "eigenmodes", "geodesic_distance",
           "HeatMethod", "heat_method", "edge_length", "geodesic_path", "neighbours"]


# ---------------------------------------------------------------- a small sparse matrix
class Sparse:
    """A sparse n × n matrix in coordinate form, duplicates summed: ``rows``, ``cols``, ``vals``."""

    def __init__(self, n, rows, cols, vals):
        rows, cols, vals = np.asarray(rows, np.int64), np.asarray(cols, np.int64), np.asarray(vals, float)
        key = rows * n + cols
        uniq, inv = np.unique(key, return_inverse=True)
        self.n = n
        self.rows, self.cols = uniq // n, uniq % n
        self.vals = np.bincount(inv, vals, minlength=len(uniq))

    @classmethod
    def diagonal(cls, d):
        d = np.asarray(d, float)
        i = np.arange(len(d))
        return cls(len(d), i, i, d)

    def __matmul__(self, x):
        x = np.asarray(x, float)
        if x.ndim == 1:
            return np.bincount(self.rows, self.vals * x[self.cols], minlength=self.n)
        return np.stack([self @ x[:, j] for j in range(x.shape[1])], 1)

    def __add__(self, other):
        return Sparse(self.n, np.r_[self.rows, other.rows], np.r_[self.cols, other.cols], np.r_[self.vals, other.vals])

    def __mul__(self, c):
        return Sparse(self.n, self.rows, self.cols, self.vals * float(c))

    __rmul__ = __mul__

    def diag(self):
        on = self.rows == self.cols
        return np.bincount(self.rows[on], self.vals[on], minlength=self.n)

    def lower(self):
        """The lower triangle (rows ≥ cols), as the native solver takes it."""
        keep = self.rows >= self.cols
        return self.rows[keep], self.cols[keep], self.vals[keep]

    def dense(self):
        A = np.zeros((self.n, self.n))
        np.add.at(A, (self.rows, self.cols), self.vals)
        return A


# ---------------------------------------------------------------- operators
def _cotangents(V, F):
    """The cotangent of each triangle's angle at each corner (m × 3), and its doubled area (m)."""
    V, F = np.asarray(V, float), np.asarray(F)
    P = V[F]                                              # m × 3 × 3
    out = np.empty((len(F), 3))
    for c in range(3):
        a, b = P[:, (c + 1) % 3] - P[:, c], P[:, (c + 2) % 3] - P[:, c]
        cr = np.linalg.norm(np.cross(a, b), axis=1)
        out[:, c] = (a * b).sum(1) / np.maximum(cr, 1e-30)
    area2 = np.linalg.norm(np.cross(P[:, 1] - P[:, 0], P[:, 2] - P[:, 0]), axis=1)
    return out, area2


def laplacian(V, F) -> Sparse:
    """The cotan Laplacian, positive semidefinite: L_ij = −½ (cot α_ij + cot β_ij), L_ii = −Σ_j L_ij."""
    F = np.asarray(F)
    cot, _ = _cotangents(V, F)
    rows, cols, vals = [], [], []
    for c in range(3):   # the corner c faces the edge (c+1, c+2)
        i, j = F[:, (c + 1) % 3], F[:, (c + 2) % 3]
        w = 0.5 * cot[:, c]
        rows += [i, j, i, j]
        cols += [j, i, i, j]
        vals += [-w, -w, w, w]
    return Sparse(len(V), np.concatenate(rows), np.concatenate(cols), np.concatenate(vals))


def mass(V, F) -> np.ndarray:
    """Lumped (barycentric) vertex areas: a third of each incident triangle's area."""
    F = np.asarray(F)
    _, area2 = _cotangents(V, F)
    return np.bincount(F.ravel(), np.repeat(area2 / 6.0, 3), minlength=len(V))


def edge_length(V, F) -> float:
    """The mean edge length."""
    V, F = np.asarray(V, float), np.asarray(F)
    e = np.concatenate([V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 1]], V[F[:, 0]] - V[F[:, 2]]])
    return float(np.linalg.norm(e, axis=1).mean())


def gradient(V, F, u) -> np.ndarray:
    """The gradient of a vertex function u, constant on each face (m × 3): (1 / 2A) Σ u_i (N × e_i)."""
    V, F, u = np.asarray(V, float), np.asarray(F), np.asarray(u, float)
    P = V[F]
    N = np.cross(P[:, 1] - P[:, 0], P[:, 2] - P[:, 0])
    area2 = np.linalg.norm(N, axis=1)
    N = N / np.maximum(area2, 1e-30)[:, None]
    g = np.zeros((len(F), 3))
    for c in range(3):
        e = P[:, (c + 2) % 3] - P[:, (c + 1) % 3]          # the edge facing corner c, anticlockwise
        g += u[F[:, c]][:, None] * np.cross(N, e)
    return g / np.maximum(area2, 1e-30)[:, None]


def divergence(V, F, X) -> np.ndarray:
    """The integrated divergence at each vertex of a face vector field X (m × 3):
    ½ Σ_faces (cot θ₁ ⟨e₁, X⟩ + cot θ₂ ⟨e₂, X⟩), e₁, e₂ the face's edges leaving the vertex."""
    V, F, X = np.asarray(V, float), np.asarray(F), np.asarray(X, float)
    cot, _ = _cotangents(V, F)
    P = V[F]
    out = np.zeros(len(V))
    for c in range(3):
        i, j, k = c, (c + 1) % 3, (c + 2) % 3
        e1, e2 = P[:, j] - P[:, i], P[:, k] - P[:, i]       # leaving corner i
        val = 0.5 * (cot[:, k] * (e1 * X).sum(1) + cot[:, j] * (e2 * X).sum(1))
        out += np.bincount(F[:, i], val, minlength=len(V))
    return out


# ---------------------------------------------------------------- solving
def _cg(A: Sparse, b, tol=1e-10, iters=20_000):
    """Jacobi-preconditioned conjugate gradients (the fallback for A x = b)."""
    d = np.maximum(np.abs(A.diag()), 1e-30)
    x = np.zeros_like(b)
    r = b - A @ x
    z = r / d
    p = z.copy()
    rz = r @ z
    nb = max(np.linalg.norm(b), 1e-300)
    for _ in range(iters):
        Ap = A @ p
        a = rz / (p @ Ap)
        x += a * p
        r -= a * Ap
        if np.linalg.norm(r) < tol * nb:
            break
        z = r / d
        rz2 = r @ z
        p = z + (rz2 / rz) * p
        rz = rz2
    return x


def solve(A: Sparse, b):
    """x with A x = b, A sparse symmetric positive definite; b (n,) or (n, k)."""
    b = np.asarray(b, float)
    x = native.sparse_solve(A.n, *A.lower(), b)
    if x is not None:
        return x
    if b.ndim == 1:
        return _cg(A, b)
    return np.stack([_cg(A, b[:, j]) for j in range(b.shape[1])], 1)


def eigenmodes(V, F, k: int = 32, L: Sparse | None = None, M=None):
    """The k smallest eigenpairs of L φ = λ M φ (manifold harmonics): λ ascending (λ₀ ≈ 0, the constant) and φ (n × k),
    M-orthonormal. Native shift-invert Lanczos; a dense solve for small meshes without the helper."""
    L = laplacian(V, F) if L is None else L
    M = mass(V, F) if M is None else np.asarray(M, float)
    n = L.n
    k = min(k, n)
    sigma = -1e-6 * float(L.diag().max() / max(M.min(), 1e-30)) ** 0.5
    out = native.sparse_eigen(n, *L.lower(), M, sigma, k)
    if out is not None:
        return out
    if n > 6000:
        raise RuntimeError(f"eigenmodes of {n} vertices need the native helper (splinx-cli); simplify the mesh first")
    r = 1 / np.sqrt(M)
    B = r[:, None] * L.dense() * r[None, :]
    lam, psi = np.linalg.eigh(B)
    return lam[:k], r[:, None] * psi[:, :k]


# ---------------------------------------------------------------- the heat method
class HeatMethod:
    """Geodesic distance by the heat method (Crane, Weischedel & Wardetzky 2013): diffuse heat from the source for a
    short time t, take the direction it flows (the normalised gradient, reversed), and find the function whose
    gradient fits those directions best (a Poisson problem). Factor once (``prepare``), query many sources."""

    def __init__(self, V, F, t: float | None = None):
        self.V, self.F = np.asarray(V, float), np.asarray(F)
        self.L, self.M = laplacian(V, F), mass(V, F)
        h = edge_length(V, F)
        self.t = h * h if t is None else t
        self.heat_op = Sparse.diagonal(self.M) + self.L * self.t
        self.poisson_op = self.L + Sparse.diagonal(self.M) * 1e-8 * float(self.L.diag().mean() / self.M.mean())

    def heat(self, sources) -> np.ndarray:
        """u = (M + t L)⁻¹ δ: heat after time t from the source vertices."""
        d = np.zeros(len(self.V))
        d[np.atleast_1d(sources)] = 1.0
        return solve(self.heat_op, d)

    def directions(self, u) -> np.ndarray:
        """X = −∇u / |∇u| on each face: where distance increases."""
        g = gradient(self.V, self.F, u)
        return -g / np.maximum(np.linalg.norm(g, axis=1), 1e-30)[:, None]

    def distance(self, sources) -> np.ndarray:
        u = self.heat(sources)
        X = self.directions(u)
        phi = solve(self.poisson_op, -divergence(self.V, self.F, X))
        return phi - phi[np.atleast_1d(sources)].min()


def heat_method(V, F, t: float | None = None) -> HeatMethod:
    return HeatMethod(V, F, t)


def geodesic_distance(V, F, source=0, t: float | None = None) -> np.ndarray:
    """Distance along the surface from the source vertex (or vertices) to every vertex: the heat method."""
    return HeatMethod(V, F, t).distance(source)


def neighbours(F, n: int) -> list:
    """Each vertex's neighbours (by an edge)."""
    F = np.asarray(F)
    E = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])
    E = np.unique(np.sort(E, 1), axis=0)
    out = [[] for _ in range(n)]
    for a, b in E:
        out[a].append(b)
        out[b].append(a)
    return out


def geodesic_path(V, F, distance, start: int, smooth: int = 12, nbrs=None) -> np.ndarray:
    """The path from ``start`` down the distance to its source: steepest descent over the mesh's edges, then smoothed
    (each point pulled to its neighbours' midpoint and back onto the nearest vertex's tangent plane), as points (k, 3)."""
    V, d = np.asarray(V, float), np.asarray(distance, float)
    nbrs = neighbours(F, len(V)) if nbrs is None else nbrs
    path, v = [start], start
    while True:
        nb = nbrs[v]
        if not nb:
            break
        w = min(nb, key=lambda j: d[j])
        if d[w] >= d[v]:
            break
        path.append(w)
        v = w
    P = V[path].copy()
    if len(P) > 2:
        N = _vertex_normals(V, np.asarray(F))[path]
        for _ in range(smooth):
            mid = 0.5 * (P[:-2] + P[2:])
            dlt = mid - P[1:-1]
            dlt -= (dlt * N[1:-1]).sum(1, keepdims=True) * N[1:-1]     # along the surface, not off it
            P[1:-1] += dlt
    return P


def _vertex_normals(V, F):
    N = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    out = np.zeros_like(V)
    for c in range(3):
        np.add.at(out, F[:, c], N)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-30)
