"""Bridges: Brownian bridges, the Schrödinger bridge between two point clouds (entropic optimal transport with a
Brownian reference, which tightens into the OT plan and McCann's straight paths as σ → 0), and a toy of
image-to-image Schrödinger bridges (I2SB) with an exact posterior.

    X = sp.brownian_bridge(a, b, ts, sigma=0.3, seed=0)    # (len(ts), n, d), pinned at a (t = 0) and b (t = 1)
    sb = sp.SchrodingerBridge(mu, nu, sigma_max=1.0, sigma_min=0.03)   # sb.s: 0 (σ_max) … 1 (σ_min)
    sb.plan()  sb.sigma()  sb.paths(ts)  sb.lines(P)  sb.bridges(P)
    toy = sp.I2SBToy(clean_gmm, tau=0.5)                   # degraded observations y = x + τ ε
    y = toy.degrade(n);  x0 = toy.posterior_sample(y)      # exact p(x | y); toy.paths(y, x0, ts)

Time conventions (each its own): Brownian bridges and the Schrödinger bridge run from μ (t = 0) to ν (t = 1); the
I2SB toy runs from the clean sample (t = 0) to the degraded observation (t = 1), and generation goes backwards.
For the Brownian reference with diffusion σ (W_t has variance σ² t), the static Schrödinger bridge is the entropic
OT plan for the cost |x − y|² with ε = 2σ² (Léonard, 2014); its dynamics are Brownian bridges between the plan's
pairs.
"""
from __future__ import annotations

import numpy as np

from ...anim.timeline import Animation, Value
from ..theme import T
from ._rng import brownian_table, substream
from .measures import GMM

__all__ = ["brownian_bridge", "SchrodingerBridge", "I2SBToy", "path_length"]


def brownian_bridge(a, b, ts, sigma: float = 1.0, seed: int = 0, key="bridge") -> np.ndarray:
    """Brownian bridges from ``a`` (n, d) at t = 0 to ``b`` (n, d) at t = 1 on the grid ``ts`` ⊂ [0, 1]:
    X_t = (1 − t) a + t b + σ (W_t − t W₁) — mean on the straight line, variance σ² t (1 − t) per coordinate.
    Seeded: the same draws for any σ, so changing σ moves the paths continuously."""
    a, b = np.atleast_2d(np.asarray(a, float)), np.atleast_2d(np.asarray(b, float))
    ts = np.asarray(ts, float)
    grid = np.unique(np.r_[0.0, ts, 1.0])
    dW = brownian_table(seed, grid, a.shape, key)
    W = np.concatenate([np.zeros((1,) + a.shape), np.cumsum(dW, 0)])
    Wt = W[np.searchsorted(grid, ts)]
    W1 = W[-1]
    t = ts[:, None, None]
    return (1 - t) * a[None] + t * b[None] + sigma * (Wt - t * W1[None])


class SchrodingerBridge:
    """The Schrödinger bridge between clouds ``mu`` and ``nu`` for a Brownian reference of diffusion σ, for σ from
    ``sigma_max`` down to ``sigma_min`` (log spaced, ``stages``): the static plans are Sinkhorn plans for |x − y|²
    with ε = 2σ² (precomputed with :class:`SinkhornAnneal`; frames interpolate), the dynamics Brownian bridges
    between the pairs. ``s`` (a Value): 0 = σ_max … 1 = σ_min; ``sb.to(1)`` sweeps σ down, the plan tightening to
    the OT plan and the bridges to straight lines (the McCann interpolation). Time t: μ at 0, ν at 1."""

    def __init__(self, mu, nu, sigma_max: float = 1.0, sigma_min: float = 0.03, stages: int = 30):
        from .otviz import SinkhornAnneal
        self.anneal = SinkhornAnneal(mu, nu, eps_hi=2 * sigma_max ** 2, eps_lo=2 * sigma_min ** 2, stages=stages)
        self.s = self.anneal.s
        self.X, self.Y = self.anneal.X, self.anneal.Y
        self.u = substream(7, "sb-pairs").random(len(self.X))
        self.__name__ = "SchrodingerBridge"

    def to(self, s: float = 1.0, ease=None) -> Animation:
        return self.s.to(float(s), ease)

    def sigma(self, s=None) -> float:
        return float(np.sqrt(self.anneal.eps(s) / 2))

    def plan(self, s=None):
        """The static bridge (an OTPlan with the points) at σ(s)."""
        return self.anneal.plan(s)

    def pairs(self, s=None):
        """One target per source atom, drawn from the plan's rows by fixed uniforms (inverse CDF): (x, y)."""
        P = self.anneal.P(s)
        rows = P / P.sum(1, keepdims=True)
        j = np.minimum((rows.cumsum(1) < self.u[:, None]).sum(1), P.shape[1] - 1)
        return self.X, self.Y[j]

    def paths(self, ts, s=None, seed: int = 0) -> np.ndarray:
        """Bridges between :meth:`pairs` at σ(s) on the grid ``ts``: (len(ts), n, d)."""
        x, y = self.pairs(s)
        return brownian_bridge(x, y, ts, self.sigma(s), seed)

    def lines(self, P, **kw):
        """A drawing function: the static plan's coupling lines (≤ 6 opacity classes; atoms above ``tol`` = 5% of the
        heaviest) at the current σ."""
        from .otviz import CouplingLines

        def draw():
            CouplingLines(P, self.plan(), tol=kw.pop("tol", 0.05), **kw)()
        draw.__name__ = "SchrodingerLines"
        return draw

    def bridges(self, P, n: int = 40, steps: int = 48, color=None, width: float = 0.7, opacity: float = 70,
                seed: int = 0):
        """A drawing function: ``n`` bridge paths at the current σ (the same Brownian draws throughout)."""
        from ...plot.fields import _emit
        ts = np.linspace(0, 1, steps + 1)

        def draw():
            Z = self.paths(ts, seed=seed)[:, :n]
            Q = np.stack([P.X(Z[..., 0]), P.Y(Z[..., 1])], -1)
            _emit(np.swapaxes(Q, 0, 1), False, {"stroke": color or T().sky, "width": width, "fill": None,
                                                "opacity": opacity, "cap": "round"})
        draw.__name__ = "SchrodingerBridges"
        return draw


class I2SBToy:
    """A toy of image-to-image Schrödinger bridges (I2SB): clean data from the GMM ``clean``, observations degraded
    by noise, y = x + τ ε. The bridge between a clean x₀ (t = 0) and its observation y (t = 1) is a Brownian bridge
    of diffusion ``sigma`` (I2SB with a constant schedule); restoring an observation means sampling x₀ from the
    posterior p(x₀ | y) — here exact (a GMM: each component's Gaussian posterior, weighted by w_k N(y; μ_k,
    Σ_k + τ² I)), where I2SB trains a network — and running the bridge back from y."""

    def __init__(self, clean: GMM, tau: float = 0.5, sigma: float = 0.25):
        self.clean, self.tau, self.sigma = clean, float(tau), float(sigma)

    def degrade(self, n: int, seed=0):
        """(clean x (n, d), observations y (n, d))."""
        x = self.clean.sample(n, seed)
        return x, x + self.tau * substream(seed, "i2sb-noise").standard_normal(x.shape)

    def posterior(self, y) -> list:
        """p(x₀ | y) for each observation: a list of GMMs (exact)."""
        g, I = self.clean, np.eye(self.clean.d)
        out = []
        for yy in np.atleast_2d(y):
            ws, ms, Vs = [], [], []
            for k in range(g.K):
                S = g.S[k]
                C = S + self.tau ** 2 * I
                Ci = np.linalg.inv(C)
                d = yy - g.mu[k]
                lw = np.log(g.w[k]) - 0.5 * (d @ Ci @ d + np.linalg.slogdet(C)[1])
                ws.append(lw)
                ms.append(g.mu[k] + S @ Ci @ d)
                Vs.append(S - S @ Ci @ S)
            ws = np.exp(np.array(ws) - max(ws))
            out.append(GMM(ws, np.array(ms), np.array(Vs)))
        return out

    def posterior_sample(self, y, seed=0) -> np.ndarray:
        """One draw of p(x₀ | y) per observation, (n, d)."""
        return np.array([p.sample(1, seed=substream(seed, "i2sb-post", i))[0]
                         for i, p in enumerate(self.posterior(y))])

    def posterior_mean(self, y) -> np.ndarray:
        return np.array([p.mean for p in self.posterior(y)])

    def paths(self, y, x0, ts, seed: int = 0) -> np.ndarray:
        """Bridges from the observations y (t = 1) back to x₀ (t = 0) on the grid ``ts`` (given from 1 down to 0 for
        generation, or any order): (len(ts), n, d)."""
        return brownian_bridge(x0, y, ts, self.sigma, seed, key="i2sb")


def path_length(paths) -> float:
    """Mean length of paths (T, n, d)."""
    return float(np.linalg.norm(np.diff(np.asarray(paths, float), axis=0), axis=-1).sum(0).mean())

