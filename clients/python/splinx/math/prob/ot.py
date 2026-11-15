r"""Optimal transport between discrete measures, with exact and entropic plans and Gaussian closed forms.

This module computes how to move one distribution of mass onto another at least cost. It gives exact plans with dual
certificates (the assignment problem or the network simplex), entropic plans by log-domain Sinkhorn iterations with
$\varepsilon$-scaling, Wasserstein distances, the exact one-dimensional formula and the closed forms between
Gaussians. The drawing classes in :mod:`otviz`, the graph version in :mod:`graphs` and the Schrödinger bridge in
:mod:`bridge` all start from the plans made here.

    plan = sp.ot_exact(mu, nu)                  # mu, nu: Clouds or (n, d) points; squared distances by default
    plan.P plan.cost plan.u plan.v plan.support # the plan, its cost, dual potentials, its atoms (i, j, mass)
    plan = sp.sinkhorn(mu, nu, eps=0.05, history=True)   # plan.history: one entry per stage of the annealing
    sp.wasserstein(mu, nu, p=2)                 # the exact Wasserstein distance
    sp.wp_1d(x, y, p=1, a=None, b=None)         # exact in 1D, from the quantile functions
    sp.w2_gaussian(m1, S1, m2, S2)  sp.brenier_gaussian(m1, S1, m2, S2)  sp.gaussian_geodesic(m1, S1, m2, S2, t)
    col, u, v = sp.assignment(C)                # the linear assignment problem, with duals

Conventions: the cost of moving $x$ to $y$ is $\lvert x - y \rvert^p$; the default $p = 2$ is the squared Euclidean
distance, so ``plan.cost`` is $W_2^2$. Weights are normalised. An exact plan between uniform clouds of the same size
is a permutation (the assignment problem); otherwise the network simplex is used, exact up to a size cap, above
which :func:`sinkhorn` is the tool."""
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
    r"""The cost matrix $C_{ij} = \lvert x_i - y_j \rvert^p$ for points ``X`` (n, d) and ``Y`` (m, d).

    For $p = 2$ these are the squared Euclidean distances, computed without a square root."""
    X = np.asarray(X, float)
    Y = np.asarray(Y, float)
    X = X[:, None] if X.ndim == 1 else X
    Y = Y[:, None] if Y.ndim == 1 else Y
    D2 = ((X[:, None, :] - Y[None, :, :]) ** 2).sum(-1)
    if p == 2:
        return D2
    return np.sqrt(D2) ** p


class OTPlan:
    r"""A transport plan between two weight vectors, with its costs, duals and points.

    ``P`` ($n \times m$) is the plan between the weights ``a`` and ``b`` for the costs ``C``, and ``cost`` is
    $\langle P, C \rangle = \sum_{ij} P_{ij} C_{ij}$. The dual potentials ``u``, ``v`` are, for an exact plan,
    Kantorovich potentials with $u_i + v_j \le C_{ij}$ and equality on the support; for a Sinkhorn plan they are the
    entropic potentials $f$, $g$.

    ``X`` and ``Y`` are the points when the plan came from clouds, ``eps`` is the entropic parameter (0 for exact
    plans) and ``history`` holds Sinkhorn's annealing stages as dicts with ``eps``, ``P``, ``cost`` and ``err``."""

    def __init__(self, P, C, a, b, u=None, v=None, X=None, Y=None, eps: float = 0.0, method: str = "exact",
                 history=None, p: float = 2):
        self.P, self.C, self.a, self.b = P, C, a, b
        self.u, self.v, self.X, self.Y = u, v, X, Y
        self.eps, self.method, self.history, self.p = float(eps), method, history or [], p

    def __repr__(self):
        return f"OTPlan({self.method}, {self.P.shape[0]}×{self.P.shape[1]}, cost={self.cost:.6g}, eps={self.eps:g})"

    @property
    def cost(self) -> float:
        r"""The total cost $\langle P, C \rangle$; for $p = 2$ and an exact plan this is $W_2^2$."""
        return float((self.P * self.C).sum())

    @property
    def distance(self) -> float:
        r"""The distance $\langle P, C \rangle^{1/p}$, which is $W_p$ for an exact plan."""
        return max(self.cost, 0.0) ** (1.0 / self.p)

    @property
    def dual(self) -> float:
        r"""The dual value $\sum_i a_i u_i + \sum_j b_j v_j$.

        For an exact plan it equals the cost, which certifies optimality."""
        return float(self.a @ self.u + self.b @ self.v) if self.u is not None else float("nan")

    def support(self, tol: float = 1e-12):
        r"""The atoms of the plan as arrays (i, j, mass), heaviest first.

        Only entries with $P_{ij} > \mathrm{tol} \cdot \max P$ are kept."""
        thr = tol * self.P.max() if self.P.size else 0
        i, j = np.nonzero(self.P > thr)
        m = self.P[i, j]
        o = np.argsort(-m, kind="stable")
        return i[o], j[o], m[o]

    def marginal_error(self) -> float:
        r"""The marginal error $\lVert P \mathbf{1} - a \rVert_1 + \lVert P^\top \mathbf{1} - b \rVert_1$."""
        return float(np.abs(self.P.sum(1) - self.a).sum() + np.abs(self.P.sum(0) - self.b).sum())

    def barycentric_map(self) -> np.ndarray:
        r"""Where each source point goes on average under the plan (needs the target points).

        $$ T(x_i) = \frac{1}{a_i} \sum_j P_{ij} \, y_j. $$"""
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
    r"""The exact optimal transport plan between two measures, with dual potentials certifying it.

    ``mu`` and ``nu`` are Clouds or (n, d) point arrays with the cost $\lvert x - y \rvert^p$, or weight vectors
    together with your own cost matrix ``C``. Uniform clouds of equal size go to the assignment problem (the plan is
    a permutation; $n = 500$ takes about 0.2 s); everything else goes to the network simplex, for up to
    ``max_cells`` $= n m$ entries."""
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
    r"""The entropic optimal transport plan, by log-domain Sinkhorn iterations with $\varepsilon$-scaling.

    The plan solves

    $$ P_\varepsilon = \operatorname*{arg\,min}_P \; \langle P, C \rangle - \varepsilon H(P) $$

    between ``mu`` and ``nu`` (given as for :func:`ot_exact`). The iterations run in the log domain, which keeps
    them stable for small $\varepsilon$, and $\varepsilon$ is lowered from ``eps0`` (default $\max C$) to ``eps``
    (default $0.01 \max C$) by the factor ``scaling``, each stage warm-started from the last.

    The result is $P_{ij} = a_i b_j \exp\big((f_i + g_j - C_{ij})/\varepsilon\big)$, and ``plan.u``, ``plan.v`` are
    $f$ and $g$; they tend to Kantorovich potentials as $\varepsilon \to 0$.

    - ``history=True`` keeps every stage (``eps``, ``P``, ``cost``, ``err``, ``f``, ``g``), an annealing to animate.
    - ``tol`` is the marginal error $\lVert P \mathbf{1} - a \rVert_1$ to reach at the final $\varepsilon$.
    - ``init`` is a pair of potentials $(f, g)$ to warm-start from; ``eps0`` then defaults to ``eps``."""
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
    r"""The exact Wasserstein distance $W_p$ between ``mu`` and ``nu``.

    It is computed with :func:`ot_exact` as

    $$ W_p(\mu, \nu) = \Big( \min_{P} \sum_{ij} P_{ij} \lvert x_i - y_j \rvert^p \Big)^{1/p}. $$"""
    return ot_exact(mu, nu, C, p).distance


def wp_1d(x, y, p: float = 1, a=None, b=None) -> float:
    r"""The exact Wasserstein distance $W_p$ between two measures on the line, from their quantile functions.

    The atoms are ``x`` with weights ``a`` and ``y`` with weights ``b`` (uniform by default). With the quantile
    functions $F^{-1}$ and $G^{-1}$,

    $$ W_p = \Big( \int_0^1 \lvert F^{-1}(s) - G^{-1}(s) \rvert^p \, ds \Big)^{1/p}. $$"""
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
    r"""The Wasserstein distance $W_2$ between two Gaussians, in closed form.

    For $\mathcal{N}(m_1, S_1)$ and $\mathcal{N}(m_2, S_2)$,

    $$ W_2^2 = \lvert m_1 - m_2 \rvert^2
    + \operatorname{tr}\Big( S_1 + S_2 - 2 \big( S_2^{1/2} S_1 S_2^{1/2} \big)^{1/2} \Big). $$"""
    m1, m2 = np.atleast_1d(np.asarray(m1, float)), np.atleast_1d(np.asarray(m2, float))
    S1, S2 = np.atleast_2d(np.asarray(S1, float)), np.atleast_2d(np.asarray(S2, float))
    r2 = sqrtm_psd(S2)
    cross = sqrtm_psd(r2 @ S1 @ r2)
    return float(np.sqrt(max(((m1 - m2) ** 2).sum() + np.trace(S1 + S2 - 2 * cross), 0.0)))


def brenier_gaussian(m1, S1, m2, S2):
    r"""The optimal (Brenier) map between two Gaussians, returned as the pair ``(A, b)``.

    The map from $\mathcal{N}(m_1, S_1)$ to $\mathcal{N}(m_2, S_2)$, with $S_1$ invertible, is $T(x) = A x + b$ with

    $$ A = S_1^{-1/2} \big( S_1^{1/2} S_2 S_1^{1/2} \big)^{1/2} S_1^{-1/2}, \qquad b = m_2 - A m_1, $$

    and $A$ is symmetric positive definite."""
    m1, m2 = np.atleast_1d(np.asarray(m1, float)), np.atleast_1d(np.asarray(m2, float))
    S1, S2 = np.atleast_2d(np.asarray(S1, float)), np.atleast_2d(np.asarray(S2, float))
    r1 = sqrtm_psd(S1)
    ir1 = np.linalg.inv(r1)
    A = ir1 @ sqrtm_psd(r1 @ S2 @ r1) @ ir1
    A = 0.5 * (A + A.T)
    return A, m2 - A @ m1


def gaussian_geodesic(m1, S1, m2, S2, t: float):
    r"""The point at time ``t`` on the $W_2$ geodesic between two Gaussians, as the pair $(m_t, S_t)$.

    This is McCann's interpolation between $\mathcal{N}(m_1, S_1)$ and $\mathcal{N}(m_2, S_2)$ for $t \in [0, 1]$:

    $$ m_t = (1 - t) m_1 + t m_2, \qquad S_t = A_t S_1 A_t, \qquad A_t = (1 - t) I + t A, $$

    with $A$ from :func:`brenier_gaussian`."""
    A, _ = brenier_gaussian(m1, S1, m2, S2)
    m1, m2 = np.atleast_1d(np.asarray(m1, float)), np.atleast_1d(np.asarray(m2, float))
    At = (1 - t) * np.eye(len(m1)) + t * A
    return (1 - t) * m1 + t * m2, At @ np.atleast_2d(np.asarray(S1, float)) @ At


def c_transform(phi, C) -> np.ndarray:
    r"""The $c$-transform of a potential, the best dual partner of ``phi`` (n,) for the costs ``C`` ($n \times m$).

    $$ \varphi^c(y_j) = \min_i \big( C_{ij} - \varphi_i \big). $$"""
    return (np.asarray(C, float) - np.asarray(phi, float)[:, None]).min(0)
