"""Diffusion on categories, seen on the simplex: the Wright–Fisher diffusion (whose stationary law is Dirichlet),
the Dirichlet flow-matching path, and continuous-time Markov chains that corrupt a category (uniform or absorbing
into a mask state).

    wf = sp.WrightFisher([2, 2, 2], x0, ts)     # paths on Δ^{K−1}; wf.at(t) → (n, K); stationary Dir(α)
    dp = sp.DirichletPath(3)                    # p_t(x | x₁ = e_i) = Dir(1 + t e_i): t = 0 uniform, t → ∞ the vertex
    dp.pdf(x, t)  dp.conditional(i, t)
    q = sp.CategoricalCTMC(3, "absorbing", rate=1)  # K categories + a mask state; q.marginal(p0, t), q.sample(…)

Time conventions (each class keeps its own): Wright–Fisher runs forward in t from its start; the Dirichlet path
goes from noise (t = 0, uniform) to data (t large), as in Dirichlet flow matching (Stark et al., 2024); the CTMCs
corrupt data forward in t (t = 0 data, t → ∞ uniform or all masked).
"""
from __future__ import annotations

import math

import numpy as np

from ._rng import substream
from .sde import integrate
from .simplex import Dirichlet

__all__ = ["WrightFisher", "DirichletPath", "CategoricalCTMC"]


def _to_simplex(X):
    X = np.abs(X)  # reflect off a face, then back onto the plane Σ x = 1
    return X / X.sum(-1, keepdims=True)


class WrightFisher:
    """The K-type Wright–Fisher diffusion with mutation: dX = ½ (α − |α| X) dt + B(X) dW, B Bᵀ = diag(X) − X Xᵀ
    (B = diag √X − X √Xᵀ), whose stationary law is Dir(α). Paths from ``x0`` (n, K) on the grid ``ts`` (Euler–
    Maruyama, seeded; a step that leaves the simplex is reflected back). ``at(t)``: the states at time t."""

    def __init__(self, alpha, x0, ts, seed: int = 0):
        self.alpha = np.asarray(alpha, float).ravel()
        x0 = np.atleast_2d(np.asarray(x0, float))
        if x0.shape[1] != len(self.alpha):
            raise ValueError("WrightFisher: x0 has one column per type")
        self.ts = np.asarray(ts, float)
        a0 = self.alpha.sum()

        def drift(X, t):
            return 0.5 * (self.alpha[None] - a0 * X)

        def noise(X, t, dW):
            r = np.sqrt(np.clip(X, 0, None))
            return r * dW - X * (r * dW).sum(1, keepdims=True)

        self.paths = integrate(_to_simplex(x0), drift, noise, self.ts, seed, "em", _to_simplex, key="wright-fisher")
        self.stationary = Dirichlet(self.alpha)

    def at(self, t: float) -> np.ndarray:
        """States at time t (linear between grid points), (n, K)."""
        i = int(np.clip(np.searchsorted(self.ts, t) - 1, 0, len(self.ts) - 2))
        u = float(np.clip((t - self.ts[i]) / (self.ts[i + 1] - self.ts[i]), 0, 1))
        return (1 - u) * self.paths[i] + u * self.paths[i + 1]


class DirichletPath:
    """The Dirichlet probability path of Dirichlet flow matching on Δ^{K−1}: conditionally on the category i,
    x_t ~ Dir(1 + t e_i) (all ones but 1 + t at i); the marginal is Σ_i π_i Dir(1 + t e_i). At t = 0 it is
    uniform, and it concentrates on the vertices as t grows."""

    def __init__(self, K: int = 3, weights=None):
        self.K = int(K)
        self.pi = np.full(self.K, 1 / self.K) if weights is None else np.asarray(weights, float) / np.sum(weights)

    def conditional(self, i: int, t: float) -> Dirichlet:
        a = np.ones(self.K)
        a[i] += float(t)
        return Dirichlet(a)

    def pdf(self, x, t: float) -> np.ndarray:
        """The marginal density at points x (…, K)."""
        return sum(w * self.conditional(i, t).pdf(x) for i, w in enumerate(self.pi))

    def sample(self, n: int, t: float, seed=0):
        """(x (n, K), categories (n,))."""
        g = substream(seed, "dirichlet-path")
        c = g.choice(self.K, size=int(n), p=self.pi)
        a = np.ones((int(n), self.K))
        a[np.arange(int(n)), c] += float(t)
        x = g.gamma(a)
        return x / x.sum(1, keepdims=True), c


class CategoricalCTMC:
    """A continuous-time Markov chain corrupting one of K categories at ``rate`` β: ``"uniform"`` — jumps to a
    uniformly random category, Q = β (11ᵀ/K − I); ``"absorbing"`` — jumps once into an extra mask state (index K),
    Q = β (e_mask 1ᵀ − I) on the K + 1 states. Distributions over the states are points of a simplex (Δ^{K−1}, or
    Δ^K with the mask as its last vertex). Time runs forward from the data."""

    def __init__(self, K: int = 3, kind: str = "uniform", rate: float = 1.0):
        if kind not in ("uniform", "absorbing"):
            raise ValueError("CategoricalCTMC: kind 'uniform' or 'absorbing'")
        self.K, self.kind, self.rate = int(K), kind, float(rate)
        self.S = self.K + (kind == "absorbing")

    def generator(self) -> np.ndarray:
        """Q (S × S), rows summing to 0 (Q_ij: the rate of i → j)."""
        S, b = self.S, self.rate
        if self.kind == "uniform":
            return b * (np.ones((S, S)) / S - np.eye(S))
        Q = -b * np.eye(S)
        Q[:, -1] += b
        Q[-1, -1] = 0.0
        return Q

    def transition(self, t: float) -> np.ndarray:
        """exp(tQ) in closed form: e^{−βt} I + (1 − e^{−βt}) × (rows uniform, or all to the mask)."""
        e = math.exp(-self.rate * t)
        S = self.S
        if self.kind == "uniform":
            return e * np.eye(S) + (1 - e) * np.ones((S, S)) / S
        M = e * np.eye(S)
        M[:, -1] += 1 - e
        M[-1, -1] = 1.0
        return M

    def marginal(self, p0, t: float) -> np.ndarray:
        """The law at time t from the law ``p0`` (…, K) (padded with mask mass 0): p0 exp(tQ) — a straight path from
        p0 towards the uniform law or the mask vertex."""
        p0 = np.asarray(p0, float)
        if p0.shape[-1] == self.K and self.S > self.K:
            p0 = np.concatenate([p0, np.zeros(p0.shape[:-1] + (1,))], -1)
        return p0 @ self.transition(t)

    def sample(self, states0, ts, seed=0) -> np.ndarray:
        """Jump paths: the state of each chain (from ``states0``, (n,) ints) at every time in ``ts``, (len(ts), n),
        exact (exponential holding times)."""
        g = substream(seed, "ctmc")
        s = np.array(states0, int)
        ts = np.asarray(ts, float)
        out = np.empty((len(ts), len(s)), int)
        t_next = g.exponential(1 / self.rate, len(s))
        clock = np.zeros(len(s))
        for k, t in enumerate(ts):
            while True:
                due = (clock + t_next <= t) & ~((self.kind == "absorbing") & (s == self.K))
                if not due.any():
                    break
                idx = np.flatnonzero(due)
                clock[idx] += t_next[idx]
                if self.kind == "uniform":
                    s[idx] = g.integers(0, self.S, len(idx))
                else:
                    s[idx] = self.K
                t_next[idx] = g.exponential(1 / self.rate, len(idx))
            out[k] = s
        return out
