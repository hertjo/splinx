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
           "HeatMethod", "heat_method", "edge_length", "geodesic_path", "neighbours", "mean_curvature_flow",
           "sphere_coordinates", "checkerboard", "fill_holes", "stereographic", "conformal_flatten", "angle_distortion", "fit_sphere", "tangent_frames", "direction_field",
           "DirectionField", "singularities", "smooth", "streamlines",
           "locate", "on_surface"]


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


def mean_curvature_flow(V, F, steps: int = 24, h: float | None = None, conformal: bool = True, keep: int | None = None):
    """Mean curvature flow, implicit: each step (M_t + h L) V' = M_t V. ``conformal`` (Kazhdan, Solomon & Ben-Chen
    2012): L stays the first shape's, only the mass follows, so the flow doesn't pinch and a genus-0 surface relaxes
    to a round sphere, mapped to it conformally. Each step is centred and rescaled to the first surface area. Returns
    the snapshots (steps + 1 of them, the first the input; ``keep``: that many, evenly spaced)."""
    V0, F = np.asarray(V, float), np.asarray(F)
    L = laplacian(V0, F)
    area0 = mass(V0, F).sum()
    if h is None:   # a step in units of the surface's area: 24 such steps round the bunny
        h = 0.05 * area0
    X = V0.copy()
    snaps = [X.copy()]
    for _ in range(steps):
        Lt = L if conformal else laplacian(X, F)
        Mt = mass(X, F)
        X = solve(Sparse.diagonal(Mt) + Lt * h, Mt[:, None] * X)
        X -= (mass(X, F)[:, None] * X).sum(0) / mass(X, F).sum()
        X *= np.sqrt(area0 / mass(X, F).sum())
        snaps.append(X.copy())
    if keep is not None and keep < len(snaps):
        idx = np.round(np.linspace(0, len(snaps) - 1, keep)).astype(int)
        snaps = [snaps[i] for i in idx]
    return snaps


def sphere_coordinates(X) -> np.ndarray:
    """Points on (about) a sphere as (longitude, latitude) in radians, about its centre."""
    X = np.asarray(X, float)
    D = X - fit_sphere(X)[0]
    D /= np.maximum(np.linalg.norm(D, axis=1, keepdims=True), 1e-30)
    return np.c_[np.arctan2(D[:, 1], D[:, 0]), np.arcsin(np.clip(D[:, 2], -1, 1))]


def fit_sphere(X):
    """The sphere through points (least squares, |x|² = 2 c·x + d): its centre and radius. Not the points' mean,
    which leans towards where they crowd."""
    X = np.asarray(X, float)
    A = np.c_[2 * X, np.ones(len(X))]
    sol, *_ = np.linalg.lstsq(A, (X * X).sum(1), rcond=None)
    c = sol[:3]
    return c, float(np.sqrt(max(sol[3] + c @ c, 0.0)))


def checkerboard(uv, cells=(16, 8), colors=((236, 233, 255), (59, 57, 144))) -> np.ndarray:
    """Per-point colours (n, 3) of a checkerboard on (longitude, latitude): ``cells`` squares round and up."""
    uv = np.asarray(uv, float)
    a = np.floor((uv[:, 0] + np.pi) / (2 * np.pi) * cells[0]).astype(int)
    b = np.floor((uv[:, 1] + np.pi / 2) / np.pi * cells[1]).astype(int)
    pick = (a + b) % 2
    return np.asarray(colors, float)[pick]


def fill_holes(V, F):
    """The mesh with every hole closed: each boundary loop fanned to a new vertex at its centroid, the new triangles
    turning the same way as their neighbours. Returns (V, F, n) with the first n vertices the originals."""
    V, F = np.asarray(V, float), np.asarray(F)
    half = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])       # directed, as the faces go round
    key = np.sort(half, 1)
    u, inv, cnt = np.unique(key, axis=0, return_inverse=True, return_counts=True)
    border = half[cnt[inv.ravel()] == 1]                                    # boundary edges, in face order a → b
    nxt = {int(a): int(b) for a, b in border}
    newV, newF, done = [V], [F], set()
    n = len(V)
    for start in list(nxt):
        if start in done:
            continue
        loop, x = [], start
        while x not in done:
            done.add(x)
            loop.append(x)
            x = nxt.get(x, start)
            if x == start:
                break
        if len(loop) < 3:
            continue
        c = n + sum(len(v) for v in newV[1:])
        newV.append(V[loop].mean(0)[None])
        # the faces go a → b along the hole; the filling goes b → a, so it turns the same way
        newF.append(np.array([[loop[(k + 1) % len(loop)], loop[k], c] for k in range(len(loop))]))
    return np.concatenate(newV), np.concatenate(newF), n


def stereographic(X, pole=None) -> np.ndarray:
    """Points on (about) a sphere projected to the plane from the ``pole`` (a unit direction; default the point
    farthest from where the points crowd), conformally: (n, 2), the sphere's unit radius as unit length."""
    X = np.asarray(X, float)
    c, _ = fit_sphere(X)
    D = X - c
    D /= np.maximum(np.linalg.norm(D, axis=1, keepdims=True), 1e-30)
    if pole is None:
        m = D.mean(0)
        pole = -m / max(np.linalg.norm(m), 1e-12) if np.linalg.norm(m) > 1e-9 else np.array([0, 0, 1.0])
    p = np.asarray(pole, float) / np.linalg.norm(pole)
    # a frame with p as its third axis
    a = np.array([1.0, 0, 0]) if abs(p[0]) < 0.9 else np.array([0, 1.0, 0])
    e1 = np.cross(p, a)
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(p, e1)
    z = D @ p
    return np.c_[D @ e1, D @ e2] / np.maximum(1 - z, 1e-9)[:, None]


def conformal_flatten(V, F, steps: int = 24, snaps=None):
    """The whole closed genus-0 surface onto the plane, angles kept: conformalized mean curvature flow to a sphere,
    then a stereographic projection from the point farthest from where the surface crowds. (n, 2)."""
    S = mean_curvature_flow(V, F, steps=steps) if snaps is None else snaps
    return stereographic(S[-1])


def angle_distortion(V, F, uv) -> np.ndarray:
    """Per triangle, the largest change of an angle (radians) from the surface to its flattening: 0 is conformal."""
    V, F = np.asarray(V, float), np.asarray(F)
    U = np.c_[np.asarray(uv, float), np.zeros(len(uv))]

    def angles(P):
        T = P[F]
        out = []
        for c in range(3):
            a, b = T[:, (c + 1) % 3] - T[:, c], T[:, (c + 2) % 3] - T[:, c]
            cos = (a * b).sum(1) / np.maximum(np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1), 1e-30)
            out.append(np.arccos(np.clip(cos, -1, 1)))
        return np.stack(out, 1)
    return np.abs(angles(V) - angles(U)).max(1)


# ---------------------------------------------------------------- direction fields
def tangent_frames(V, F):
    """Per vertex an orthonormal tangent frame (e1, e2) and the normal N, e1 along the first edge out of it."""
    V, F = np.asarray(V, float), np.asarray(F)
    N = _vertex_normals(V, F)
    first = np.full(len(V), -1)
    for c in range(3):
        i, j = F[:, c], F[:, (c + 1) % 3]
        unset = first[i] < 0
        first[i[unset]] = j[unset]
    e = V[np.maximum(first, 0)] - V
    e1 = e - (e * N).sum(1, keepdims=True) * N
    e1 /= np.maximum(np.linalg.norm(e1, axis=1, keepdims=True), 1e-30)
    return e1, np.cross(N, e1), N


def _edge_angles(V, F, e1, e2, N):
    """For each directed edge i → j of the mesh (once per undirected edge, both ways): the edge's angle in i's frame
    and in j's frame, and its cotan weight."""
    L = laplacian(V, F)
    off = L.rows < L.cols
    i, j, w = L.rows[off], L.cols[off], -L.vals[off]
    d = V[j] - V[i]

    def ang(at, vec):
        v = vec - (vec * N[at]).sum(1, keepdims=True) * N[at]
        return np.arctan2((v * e2[at]).sum(1), (v * e1[at]).sum(1))
    return i, j, w, ang(i, d), ang(j, -d)


class DirectionField:
    """A smooth field of n-directions (n = 1 vectors, 2 lines, 4 crosses) on a mesh, one per vertex: ``angle`` in the
    vertex's tangent frame, ``vectors`` (n_vertices × n × 3) its directions in space, ``energy`` (the eigenvalue),
    ``surface`` the vertices it was solved on (a smoothed copy when asked for)."""

    def __init__(self, V, F, n, z, frames, energy):
        self.n, self.z, self.energy = n, z, energy
        self.surface, self.F = V, F
        e1, e2, self.N = frames
        self.angle = np.angle(z) / n
        dirs = []
        for k in range(n):
            a = self.angle + 2 * np.pi * k / n
            dirs.append(np.cos(a)[:, None] * e1 + np.sin(a)[:, None] * e2)
        self.vectors = np.stack(dirs, 1)

    @property
    def direction(self):
        """The first of each vertex's n directions (n_vertices × 3)."""
        return self.vectors[:, 0]


def smooth(V, F, steps: int = 3, h: float | None = None) -> np.ndarray:
    """The surface lightly smoothed (implicit steps (M + h L) V' = M V, the connectivity kept): scans' fine noise
    gone, the shape kept. ``h`` defaults to a few edge lengths squared."""
    X, F = np.asarray(V, float), np.asarray(F)
    h = 4 * edge_length(X, F) ** 2 if h is None else h
    L = laplacian(X, F)
    for _ in range(steps):
        M = mass(X, F)
        X = solve(Sparse.diagonal(M) + L * h, M[:, None] * X)
    return X


def direction_field(V, F, n: int = 1, smooth_steps: int = 0) -> DirectionField:
    """The smoothest field of n-directions on the surface (Knöppel, Crane, Pinkall & Schröder 2013, "Globally
    Optimal Direction Fields"): the eigenvector of the smallest eigenvalue of the connection Laplacian, whose
    off-diagonal entries carry the discrete parallel transport e^{i n ρ_ij} across each edge. Complex Hermitian,
    solved as its real symmetric double. ``smooth_steps``: work on a lightly smoothed copy (:func:`smooth`; for
    noisy scans, whose bumps otherwise seed spurious singularities); the directions are then laid on the given
    surface's tangent planes."""
    V, F = np.asarray(V, float), np.asarray(F)
    if smooth_steps:
        fld = direction_field(smooth(V, F, smooth_steps), F, n)
        Nv = _vertex_normals(V, F)
        vec = fld.vectors - (fld.vectors * Nv[:, None]).sum(-1, keepdims=True) * Nv[:, None]
        fld.vectors = vec / np.maximum(np.linalg.norm(vec, axis=-1, keepdims=True), 1e-30)
        fld.N = Nv
        return fld
    frames = tangent_frames(V, F)
    i, j, w, a_ij, a_ji = _edge_angles(V, F, *frames)
    rho = n * (a_ji - a_ij + np.pi)                    # transport from i's frame to j's, times n
    c, s = np.cos(rho), np.sin(rho)
    nv = len(V)
    # real form of A (A_ii = Σ w, A_ij = −w e^{-iρ_ij}, A_ji = conj): z = x + i y ↦ (x, y) stacked [0..n), [n..2n)
    deg = np.bincount(i, w, minlength=nv) + np.bincount(j, w, minlength=nv)
    rows = [np.arange(nv), np.arange(nv) + nv]
    cols = [np.arange(nv), np.arange(nv) + nv]
    vals = [deg, deg]
    for (a, b, cc, ss) in ((i, j, c, s), (j, i, c, -s)):   # A_ab = −w (cos ρ − i sin ρ); A_ba its conjugate
        re, im = -w * cc, w * ss
        rows += [a, a + nv, a, a + nv]
        cols += [b, b + nv, b + nv, b]
        vals += [re, re, -im, im]
    A = Sparse(2 * nv, np.concatenate(rows), np.concatenate(cols), np.concatenate(vals))
    M = mass(V, F)
    lam, phi = eigenmodes(None, None, 1, L=A, M=np.r_[M, M])
    z = phi[:nv, 0] + 1j * phi[nv:, 0]
    return DirectionField(V, F, n, z, frames, float(lam[0]))


def _vertex_faces(F, n):
    """Each vertex's triangles, padded (repeating its first) into an (n, width) array."""
    F = np.asarray(F)
    vf = [[] for _ in range(n)]
    for f, tri in enumerate(F):
        for v in tri:
            vf[v].append(f)
    width = max(len(a) for a in vf)
    return np.array([a + [a[0]] * (width - len(a)) if a else [0] * width for a in vf])


def locate(V, F, P, near, VF=None):
    """Points P (k, 3) on (or by) the surface, each pinned to one of its nearest vertex ``near``'s triangles: returns
    (triangle, barycentric (k, 3)). :func:`on_surface` puts them back on any shape with the same triangles."""
    V, F, P = np.asarray(V, float), np.asarray(F), np.asarray(P, float)
    VF = _vertex_faces(F, len(V)) if VF is None else VF
    T = VF[near]                                                   # (k, w) candidate triangles
    A, B, C = (V[F[T, c]] for c in range(3))                       # (k, w, 3)
    e0, e1, d = B - A, C - A, P[:, None] - A
    d00, d01, d11 = (e0 * e0).sum(-1), (e0 * e1).sum(-1), (e1 * e1).sum(-1)
    d20, d21 = (d * e0).sum(-1), (d * e1).sum(-1)
    den = np.where(np.abs(d00 * d11 - d01 ** 2) > 1e-300, d00 * d11 - d01 ** 2, 1e-300)
    v = (d11 * d20 - d01 * d21) / den
    w = (d00 * d21 - d01 * d20) / den
    bary = np.stack([1 - v - w, v, w], -1)
    k = np.argmax(bary.min(-1), 1)                                 # the triangle it's most inside
    b = np.clip(bary[np.arange(len(P)), k], 0, None)
    return T[np.arange(len(P)), k], b / np.maximum(b.sum(1, keepdims=True), 1e-30)


def on_surface(X, F, anchor):
    """Pinned points (:func:`locate`) on the shape X (same triangles, any positions: a flow's snapshot, a
    flattening …)."""
    tri, bary = anchor
    return (np.asarray(X)[np.asarray(F)[tri]] * bary[..., None]).sum(-2)


def streamlines(V, F, field: DirectionField, count: int = 600, steps: int = 40, step: float | None = None,
                seed: int = 0, anchors: bool = False) -> list:
    """Curves traced along the field from ``count`` seeds spread by area (each both ways): each step moves along the
    nearest vertex's direction closest to the heading (n > 1: any of its n), then back onto that vertex's tangent
    plane. A curve stops where the field turns sharply (at singularities). Returns arrays (k, 3); ``anchors``: also
    each curve's points pinned to the triangles (:func:`locate`), to carry it along as the surface moves."""
    V, F = np.asarray(V, float), np.asarray(F)
    step = 0.6 * edge_length(V, F) if step is None else step
    nb = neighbours(F, len(V))
    width = max(len(a) for a in nb) + 1
    NB = np.array([[v, *a] + [v] * (width - 1 - len(a)) for v, a in enumerate(nb)])
    rng = np.random.default_rng(seed)
    area = mass(V, F)
    start = rng.choice(len(V), count, replace=False, p=area / area.sum())
    D, N = field.vectors, field.N
    halves = []
    for sign in (1.0, -1.0):
        idx = start.copy()
        P = V[idx].copy()
        Hd = sign * D[idx, 0]
        alive = np.ones(count, bool)
        pts, near = [P.copy()], [idx.copy()]
        for _ in range(steps):
            cand = D[idx] if field.n > 1 else D[idx] * sign
            if field.n == 2:
                cand = np.concatenate([cand, -cand], 1)
            k = np.argmax((cand * Hd[:, None]).sum(-1), 1)
            d = cand[np.arange(count), k]
            turn = (d * Hd).sum(1)
            alive &= turn > 0.5
            Hd = np.where(alive[:, None], d, Hd)
            P = np.where(alive[:, None], P + step * d, P)
            for _ in range(2):   # the nearest vertex, searched among the current one's neighbours
                C = NB[idx]
                idx = C[np.arange(count), np.argmin(((V[C] - P[:, None]) ** 2).sum(-1), 1)]
            P = P - ((P - V[idx]) * N[idx]).sum(1, keepdims=True) * N[idx]
            pts.append(np.where(alive[:, None], P, np.nan))
            near.append(idx.copy())
        halves.append((np.stack(pts, 1), np.stack(near, 1)))
    VF = _vertex_faces(F, len(V)) if anchors else None
    out, pins = [], []
    for (a, ia), (b, ib) in zip(zip(*halves[0]), zip(*halves[1])):
        line, idx = np.concatenate([b[::-1], a[1:]]), np.concatenate([ib[::-1], ia[1:]])
        ok = ~np.isnan(line[:, 0])
        line, idx = line[ok], idx[ok]
        if anchors and len(line) > 3:   # keep the longest run pinned well (a point that slipped its one-ring breaks it)
            pin = locate(V, F, line, idx, VF)
            good = np.r_[False, np.linalg.norm(on_surface(V, F, pin) - line, axis=1) < 0.5 * step, False]
            edges = np.flatnonzero(np.diff(good.astype(np.int8)))
            a0, b0 = max(zip(edges[::2], edges[1::2]), key=lambda r: r[1] - r[0])
            line, pin = line[a0:b0], (pin[0][a0:b0], pin[1][a0:b0])
            if len(line) > 3:
                out.append(on_surface(V, F, pin))
                pins.append(pin)
        elif len(line) > 3:
            out.append(line)
    return (out, pins) if anchors else out


def singularities(field: DirectionField):
    """The field's singular triangles and their indices (multiples of 1/n): the turning of the field round each
    triangle, transported, over 2π. Their sum is the Euler characteristic (Poincaré–Hopf)."""
    V, F = field.surface, field.F
    e1, e2, N = tangent_frames(V, F)
    n = field.n
    total, hol = np.zeros(len(F)), np.zeros(len(F))
    for c in range(3):
        a, b = F[:, c], F[:, (c + 1) % 3]
        d = V[b] - V[a]

        def ang(at, vec):
            v = vec - (vec * N[at]).sum(1, keepdims=True) * N[at]
            return np.arctan2((v * e2[at]).sum(1), (v * e1[at]).sum(1))
        rho = ang(b, -d) - ang(a, d) + np.pi           # transport a → b
        dphi = n * field.angle[b] - (n * field.angle[a] + n * rho)
        total += np.angle(np.exp(1j * dphi))           # wrapped to (−π, π]
        hol += rho
    hol = np.angle(np.exp(1j * hol))                  # the transport round the triangle: its holonomy (curvature)
    index = np.round((total + n * hol) / (2 * np.pi)) / n
    sing = np.flatnonzero(np.abs(index) > 1e-9)
    return sing, index[sing]
