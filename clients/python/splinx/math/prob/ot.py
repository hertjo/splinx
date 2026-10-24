"""Optimal transport: exact plans with dual certificates, entropic plans (log-domain Sinkhorn with ε-scaling),
Wasserstein distances, the exact 1D formula and the Gaussian closed forms.

    plan = sp.ot_exact(mu, nu)                  # mu, nu: Clouds or (n, d) points; cost |x − y|^p (p = 2)
    plan.P plan.cost plan.u plan.v plan.support # the plan, ⟨P, C⟩, dual potentials, its atoms (i, j, mass)
    plan = sp.sinkhorn(mu, nu, eps=0.05, history=True)   # plan.history: one entry per ε of the annealing
    sp.wasserstein(mu, nu, p=2)                 # W_p (exact)
    sp.wp_1d(x, y, p=1, a=None, b=None)         # exact in 1D, from the quantile functions
    sp.w2_gaussian(m1, S1, m2, S2)  sp.brenier_gaussian(m1, S1, m2, S2) → (A, b)  sp.gaussian_geodesic(…, t)
    col, u, v = sp.assignment(C)                # the linear assignment problem, with duals

Conventions: the cost of moving x to y is |x − y|^p (``p=2``: squared Euclidean, so ``plan.cost`` is W_2²);
weights are normalised; an exact plan between uniform clouds of the same size is a permutation (the assignment
problem), otherwise the network simplex (exact up to a size cap; above it use :func:`sinkhorn`).
"""
from __future__ import annotations

import numpy as np

from . import _lp
from .measures import Cloud

__all__ = ["OTPlan", "assignment", "cost_matrix", "ot_exact", "sinkhorn", "wasserstein", "wp_1d", "w2_gaussian",
           "brenier_gaussian", "gaussian_geodesic", "c_transform", "sqrtm_psd"]

assignment = _lp.assignment


def _measure(m):
    """(points (n, d) or None, weights (n,)) of a Cloud, an array of points, or a weight vector."""
    if isinstance(m, Cloud):
        return m.x, m.w
    if hasattr(m, "x") and hasattr(m, "w"):
        return np.asarray(m.x, float), np.asarray(m.w, float)
    x = np.asarray(m, float)
    if x.ndim == 1:
        x = x[:, None]
    return x, np.full(len(x), 1.0 / len(x))


def cost_matrix(X, Y, p: float = 2) -> np.ndarray:
    """|x_i − y_j|^p for points X (n, d), Y (m, d) (p = 2: squared Euclidean distances, computed exactly)."""
    X = np.asarray(X, float)
    Y = np.asarray(Y, float)
    X = X[:, None] if X.ndim == 1 else X
    Y = Y[:, None] if Y.ndim == 1 else Y
    D2 = ((X[:, None, :] - Y[None, :, :]) ** 2).sum(-1)
    if p == 2:
        return D2
    return np.sqrt(D2) ** p


class OTPlan:
    """A transport plan ``P`` (n × m) between weights ``a`` and ``b`` with costs ``C``: ``cost`` = ⟨P, C⟩, dual
    potentials ``u``, ``v`` (exact: u_i + v_j ≤ C_ij, equal on the support; Sinkhorn: the entropic potentials
    f, g), the points ``X``, ``Y`` when it came from clouds, ``eps`` (0 for exact) and ``history`` (Sinkhorn's
    annealing: dicts with eps, P, cost, err)."""

    def __init__(self, P, C, a, b, u=None, v=None, X=None, Y=None, eps: float = 0.0, method: str = "exact",
                 history=None, p: float = 2):
        self.P, self.C, self.a, self.b = P, C, a, b
        self.u, self.v, self.X, self.Y = u, v, X, Y
        self.eps, self.method, self.history, self.p = float(eps), method, history or [], p

    def __repr__(self):
        return f"OTPlan({self.method}, {self.P.shape[0]}×{self.P.shape[1]}, cost={self.cost:.6g}, eps={self.eps:g})"

    @property
    def cost(self) -> float:
        """⟨P, C⟩ (for p = 2 and an exact plan: W_2²)."""
        return float((self.P * self.C).sum())

    @property
    def distance(self) -> float:
        """⟨P, C⟩^(1/p): W_p for an exact plan."""
        return max(self.cost, 0.0) ** (1.0 / self.p)

    @property
    def dual(self) -> float:
        """Σ a u + Σ b v (equal to the cost for an exact plan: the certificate)."""
        return float(self.a @ self.u + self.b @ self.v) if self.u is not None else float("nan")

    def support(self, tol: float = 1e-12):
        """The atoms of the plan: (i, j, mass) arrays with P_ij > tol·max P, heaviest first."""
        thr = tol * self.P.max() if self.P.size else 0
        i, j = np.nonzero(self.P > thr)
        m = self.P[i, j]
        o = np.argsort(-m, kind="stable")
        return i[o], j[o], m[o]

    def marginal_error(self) -> float:
        """|P 1 − a|₁ + |Pᵀ 1 − b|₁."""
        return float(np.abs(self.P.sum(1) - self.a).sum() + np.abs(self.P.sum(0) - self.b).sum())

    def barycentric_map(self) -> np.ndarray:
        """T(x_i) = Σ_j P_ij y_j / a_i: where each source point goes on average (needs the points)."""
        if self.Y is None:
            raise ValueError("barycentric_map: the plan has no target points")
        row = self.P.sum(1)
        return (self.P @ self.Y) / np.where(row > 0, row, 1.0)[:, None]


def _setup(mu, nu, C, p):
    if C is not None:
        C = np.asarray(C, float)
        a = np.asarray(mu, float).ravel()
        b = np.asarray(nu, float).ravel()
        if a.shape != (C.shape[0],) or b.shape != (C.shape[1],):
            raise ValueError("with C given, mu and nu are weight vectors of its row and column counts")
        return None, None, a / a.sum(), b / b.sum(), C
    X, a = _measure(mu)
    Y, b = _measure(nu)
    return X, Y, a, b, cost_matrix(X, Y, p)


def ot_exact(mu, nu, C=None, p: float = 2, max_cells: int = 40000) -> OTPlan:
    """The exact optimal plan between ``mu`` and ``nu`` (Clouds or (n, d) point arrays, cost |x − y|^p; or weight
    vectors with your own cost matrix ``C``), with dual potentials certifying it. Uniform clouds of equal size go
    to the assignment problem (a permutation, n = 500 in ~0.2 s), the rest to the network simplex (up to
    ``max_cells`` = n·m)."""
    X, Y, a, b, C = _setup(mu, nu, C, p)
    n, m = C.shape
    if n == m and np.allclose(a, 1.0 / n) and np.allclose(b, 1.0 / m):
        col, u, v = _lp.assignment(C)
        P = np.zeros((n, m))
        P[np.arange(n), col] = 1.0 / n
        return OTPlan(P, C, a, b, u, v, X, Y, 0.0, "assignment", p=p)
    P, u, v = _lp.transport_simplex(a, b, C, max_cells=max_cells)
    return OTPlan(P, C, a, b, u, v, X, Y, 0.0, "simplex", p=p)


def _lse(M, axis):
    mx = np.max(M, axis=axis, keepdims=True)
    mx = np.where(np.isfinite(mx), mx, 0.0)
    return (mx + np.log(np.exp(M - mx).sum(axis=axis, keepdims=True))).squeeze(axis)


def sinkhorn(mu, nu, eps=None, C=None, p: float = 2, scaling: float = 0.5, eps0=None, tol: float = 1e-9,
             max_iter: int = 5000, history: bool = False, init=None) -> OTPlan:
    """The entropic plan P_ε = argmin ⟨P, C⟩ − ε H(P) between ``mu`` and ``nu`` (as :func:`ot_exact`), by Sinkhorn
    iterations in the log domain (stable for small ε) with ε-scaling: ε runs from ``eps0`` (default max C) down
    to ``eps`` (default 0.01·max C) by the factor ``scaling``, each stage warm-started from the last. The plan is
    P_ij = a_i b_j exp((f_i + g_j − C_ij)/ε); ``plan.u, plan.v`` are f, g (they tend to Kantorovich potentials as
    ε → 0). ``history=True`` keeps every stage (eps, P, cost, err, f, g): an annealing to animate. ``tol``: the
    marginal error |P1 − a|₁ at the final ε. ``init``: potentials (f, g) to start from (a warm start; then ``eps0``
    defaults to ``eps``)."""
    X, Y, a, b, C = _setup(mu, nu, C, p)
    scale = float(np.abs(C).max()) or 1.0
    eps = 0.01 * scale if eps is None else float(eps)
    if not eps > 0:
        raise ValueError("sinkhorn: eps > 0 (use ot_exact for ε = 0)")
    e = max(eps, (scale if init is None else eps) if eps0 is None else float(eps0))
    stages = []
    while e > eps * (1 + 1e-12):
        stages.append(e)
        e *= scaling
    stages.append(eps)
    with np.errstate(divide="ignore"):
        la, lb = np.log(a), np.log(b)
    f = np.zeros(len(a)) if init is None else np.asarray(init[0], float).copy()
    g = np.zeros(len(b)) if init is None else np.asarray(init[1], float).copy()
    hist = []
    err = np.inf
    for k, e in enumerate(stages):
        last = k == len(stages) - 1
        stol = tol if last else max(tol, 1e-4)
        for it in range(max_iter):
            f = -e * _lse((g[None, :] - C) / e + lb[None, :], 1)
            g = -e * _lse((f[:, None] - C) / e + la[:, None], 0)
            if it % 5 == 4 or it == max_iter - 1:
                lP = (f[:, None] + g[None, :] - C) / e + la[:, None] + lb[None, :]
                err = float(np.abs(np.exp(lP).sum(1) - a).sum())
                if err < stol:
                    break
        if history or last:
            P = np.exp((f[:, None] + g[None, :] - C) / e + la[:, None] + lb[None, :])
            if history:
                hist.append({"eps": e, "P": P, "cost": float((P * C).sum()), "err": err, "f": f.copy(),
                             "g": g.copy()})
    return OTPlan(P, C, a, b, f, g, X, Y, eps, "sinkhorn", hist, p=p)


def wasserstein(mu, nu, p: float = 2, C=None) -> float:
    """W_p between ``mu`` and ``nu`` (exact; :func:`ot_exact`), = (min ⟨P, |x − y|^p⟩)^(1/p)."""
    return ot_exact(mu, nu, C, p).distance


def wp_1d(x, y, p: float = 1, a=None, b=None) -> float:
    """W_p between 1D measures (atoms ``x`` with weights ``a``, ``y`` with ``b``; uniform by default), exactly:
    (∫₀¹ |F⁻¹(s) − G⁻¹(s)|^p ds)^(1/p) from the quantile functions."""
    x = np.asarray(x, float).ravel()
    y = np.asarray(y, float).ravel()
    a = np.full(len(x), 1.0 / len(x)) if a is None else np.asarray(a, float).ravel() / np.sum(a)
    b = np.full(len(y), 1.0 / len(y)) if b is None else np.asarray(b, float).ravel() / np.sum(b)
    ox, oy = np.argsort(x, kind="stable"), np.argsort(y, kind="stable")
    x, a, y, b = x[ox], a[ox], y[oy], b[oy]
    ca, cb = np.cumsum(a), np.cumsum(b)
    s = np.unique(np.r_[0.0, ca, cb].clip(0, 1))
    mid = 0.5 * (s[1:] + s[:-1])
    qx = x[np.minimum(np.searchsorted(ca, mid), len(x) - 1)]
    qy = y[np.minimum(np.searchsorted(cb, mid), len(y) - 1)]
    return float((np.diff(s) * np.abs(qx - qy) ** p).sum() ** (1.0 / p))


def sqrtm_psd(S) -> np.ndarray:
    """The symmetric square root of a positive semi-definite matrix."""
    S = 0.5 * (np.asarray(S, float) + np.asarray(S, float).T)
    w, V = np.linalg.eigh(S)
    return (V * np.sqrt(np.clip(w, 0, None))) @ V.T


def w2_gaussian(m1, S1, m2, S2) -> float:
    """W_2 between N(m1, S1) and N(m2, S2): (|m1 − m2|² + tr(S1 + S2 − 2 (S2^½ S1 S2^½)^½))^½."""
    m1, m2 = np.atleast_1d(np.asarray(m1, float)), np.atleast_1d(np.asarray(m2, float))
    S1, S2 = np.atleast_2d(np.asarray(S1, float)), np.atleast_2d(np.asarray(S2, float))
    r2 = sqrtm_psd(S2)
    cross = sqrtm_psd(r2 @ S1 @ r2)
    return float(np.sqrt(max(((m1 - m2) ** 2).sum() + np.trace(S1 + S2 - 2 * cross), 0.0)))


def brenier_gaussian(m1, S1, m2, S2):
    """The optimal (Brenier) map from N(m1, S1) to N(m2, S2) (S1 invertible) as (A, b): T(x) = A x + b with
    A = S1^-½ (S1^½ S2 S1^½)^½ S1^-½ symmetric positive definite."""
    m1, m2 = np.atleast_1d(np.asarray(m1, float)), np.atleast_1d(np.asarray(m2, float))
    S1, S2 = np.atleast_2d(np.asarray(S1, float)), np.atleast_2d(np.asarray(S2, float))
    r1 = sqrtm_psd(S1)
    ir1 = np.linalg.inv(r1)
    A = ir1 @ sqrtm_psd(r1 @ S2 @ r1) @ ir1
    A = 0.5 * (A + A.T)
    return A, m2 - A @ m1


def gaussian_geodesic(m1, S1, m2, S2, t: float):
    """The W_2 geodesic (McCann interpolation) between N(m1, S1) and N(m2, S2) at time t ∈ [0, 1]: (m_t, S_t) with
    m_t = (1 − t) m1 + t m2, S_t = A_t S1 A_t, A_t = (1 − t) I + t A (A from :func:`brenier_gaussian`)."""
    A, _ = brenier_gaussian(m1, S1, m2, S2)
    m1, m2 = np.atleast_1d(np.asarray(m1, float)), np.atleast_1d(np.asarray(m2, float))
    At = (1 - t) * np.eye(len(m1)) + t * A
    return (1 - t) * m1 + t * m2, At @ np.atleast_2d(np.asarray(S1, float)) @ At


def c_transform(phi, C) -> np.ndarray:
    """φ^c(y_j) = min_i (C_ij − φ_i): the best dual partner of ``phi`` (n,) for the costs ``C`` (n × m)."""
    return (np.asarray(C, float) - np.asarray(phi, float)[:, None]).min(0)
