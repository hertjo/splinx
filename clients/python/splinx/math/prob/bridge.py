r"""Brownian bridges, the Schrödinger bridge between point clouds and a toy image-to-image bridge.

A bridge is a random process pinned at both ends. This module provides seeded Brownian bridges, the Schrödinger
bridge between two point clouds (entropic optimal transport with a Brownian reference, which tightens into the
optimal transport plan and McCann's straight paths as the noise vanishes) and a toy of image-to-image Schrödinger
bridges (I2SB) with an exact posterior. It builds on the Sinkhorn plans of :mod:`otviz` and the Gaussian mixtures of
:mod:`measures`, and complements the diffusion and flow-matching modules.

    X = sp.brownian_bridge(a, b, ts, sigma=0.3, seed=0)    # (len(ts), n, d), pinned at a (t = 0) and b (t = 1)
    sb = sp.SchrodingerBridge(mu, nu, sigma_max=1.0, sigma_min=0.03)   # sb.s: 0 at sigma_max, 1 at sigma_min
    sb.plan()  sb.sigma()  sb.paths(ts)  sb.lines(P)  sb.bridges(P)
    toy = sp.I2SBToy(clean_gmm, tau=0.5)                   # observations degraded by Gaussian noise of size tau
    y = toy.degrade(n);  x0 = toy.posterior_sample(y)      # the exact posterior; toy.paths(y, x0, ts)

Time conventions (each its own): Brownian bridges and the Schrödinger bridge run from $\mu$ ($t = 0$) to $\nu$
($t = 1$); the I2SB toy runs from the clean sample ($t = 0$) to the degraded observation ($t = 1$), and generation
goes backwards.

For the Brownian reference with diffusion $\sigma$ (so $W_t$ has variance $\sigma^2 t$), the static Schrödinger
bridge is the entropic optimal transport plan for the cost $\lvert x - y \rvert^2$ with $\varepsilon = 2\sigma^2$
(Léonard, 2014); its dynamics are Brownian bridges between the plan's pairs."""
from __future__ import annotations

import numpy as np

from ...anim.timeline import Animation, Value
from ..theme import T
from ._rng import brownian_table, substream
from .measures import GMM

__all__ = ["brownian_bridge", "SchrodingerBridge", "I2SBToy", "path_length"]


def brownian_bridge(a, b, ts, sigma: float = 1.0, seed: int = 0, key="bridge") -> np.ndarray:
    r"""Seeded Brownian bridges from ``a`` (n, d) at $t = 0$ to ``b`` (n, d) at $t = 1$, on the grid ``ts``.

    The grid lies in $[0, 1]$ and the bridge is

    $$ X_t = (1 - t)\, a + t\, b + \sigma \big( W_t - t W_1 \big), $$

    with mean on the straight line and variance $\sigma^2 t (1 - t)$ per coordinate. The draws do not depend on
    $\sigma$, so changing $\sigma$ moves the paths continuously. Returns shape (len(ts), n, d)."""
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
    r"""The Schrödinger bridge between two clouds for a Brownian reference, swept from large to small noise.

    The bridge between ``mu`` and ``nu`` is computed for diffusions $\sigma$ from ``sigma_max`` down to
    ``sigma_min`` (``stages`` values, log-spaced). The static plans are Sinkhorn plans for $\lvert x - y \rvert^2$
    with $\varepsilon = 2\sigma^2$, precomputed with :class:`SinkhornAnneal` so that frames interpolate; the
    dynamics are Brownian bridges between the paired points.

    ``s`` (a Value) runs from 0 ($\sigma_{\max}$) to 1 ($\sigma_{\min}$). ``sb.to(1)`` sweeps $\sigma$ down: the
    plan tightens to the optimal transport plan and the bridges to straight lines (the McCann interpolation). Time
    $t$: $\mu$ at 0, $\nu$ at 1."""

    def __init__(self, mu, nu, sigma_max: float = 1.0, sigma_min: float = 0.03, stages: int = 30):
        from .otviz import SinkhornAnneal
        self.anneal = SinkhornAnneal(mu, nu, eps_hi=2 * sigma_max ** 2, eps_lo=2 * sigma_min ** 2, stages=stages)
        self.s = self.anneal.s
        self.X, self.Y = self.anneal.X, self.anneal.Y
        self.u = substream(7, "sb-pairs").random(len(self.X))
        self.__name__ = "SchrodingerBridge"

    def to(self, s: float = 1.0, ease=None) -> Animation:
        """Animate the schedule position ``s`` to the given value."""
        return self.s.to(float(s), ease)

    def sigma(self, s=None) -> float:
        r"""The diffusion $\sigma = \sqrt{\varepsilon / 2}$ at schedule position ``s`` (default now)."""
        return float(np.sqrt(self.anneal.eps(s) / 2))

    def plan(self, s=None):
        r"""The static bridge at $\sigma(s)$, as an OTPlan with the points."""
        return self.anneal.plan(s)

    def pairs(self, s=None):
        """One target per source atom, drawn from the plan's rows by fixed uniforms (inverse CDF), as ``(x, y)``."""
        P = self.anneal.P(s)
        rows = P / P.sum(1, keepdims=True)
        j = np.minimum((rows.cumsum(1) < self.u[:, None]).sum(1), P.shape[1] - 1)
        return self.X, self.Y[j]

    def paths(self, ts, s=None, seed: int = 0) -> np.ndarray:
        r"""Brownian bridges between the :meth:`pairs` at $\sigma(s)$ on the grid ``ts``, shape (len(ts), n, d)."""
        x, y = self.pairs(s)
        return brownian_bridge(x, y, ts, self.sigma(s), seed)

    def lines(self, P, **kw):
        r"""A drawing function for the static plan's coupling lines at the current $\sigma$.

        The lines come in at most 6 opacity classes; atoms above ``tol`` (default 5% of the heaviest) are drawn."""
        from .otviz import CouplingLines

        def draw():
            CouplingLines(P, self.plan(), tol=kw.pop("tol", 0.05), **kw)()
        draw.__name__ = "SchrodingerLines"
        return draw

    def bridges(self, P, n: int = 40, steps: int = 48, color=None, width: float = 0.7, opacity: float = 70,
                seed: int = 0):
        r"""A drawing function for ``n`` bridge paths at the current $\sigma$, with the same Brownian draws
        throughout."""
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
    r"""A toy of image-to-image Schrödinger bridges with an exact posterior in place of a trained network.

    Clean data come from the GMM ``clean``, and observations are degraded by noise, $y = x + \tau \varepsilon$ with
    $\varepsilon$ standard normal. The bridge between a clean $x_0$ ($t = 0$) and its observation $y$ ($t = 1$) is a
    Brownian bridge of diffusion ``sigma`` (I2SB with a constant schedule).

    Restoring an observation means sampling $x_0$ from the posterior $p(x_0 \mid y)$ and running the bridge back
    from $y$. Here the posterior is exact: a GMM whose components are the Gaussian posteriors of the clean
    components, weighted by $w_k \, \mathcal{N}(y; \mu_k, \Sigma_k + \tau^2 I)$. I2SB trains a network for this
    step."""

    def __init__(self, clean: GMM, tau: float = 0.5, sigma: float = 0.25):
        self.clean, self.tau, self.sigma = clean, float(tau), float(sigma)

    def degrade(self, n: int, seed=0):
        """Draw ``n`` clean samples and their noisy observations, as ``(x, y)`` with both (n, d)."""
        x = self.clean.sample(n, seed)
        return x, x + self.tau * substream(seed, "i2sb-noise").standard_normal(x.shape)

    def posterior(self, y) -> list:
        r"""The exact posterior $p(x_0 \mid y)$ for each observation, as a list of GMMs."""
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
        r"""One draw of $p(x_0 \mid y)$ per observation, shape (n, d)."""
        return np.array([p.sample(1, seed=substream(seed, "i2sb-post", i))[0]
                         for i, p in enumerate(self.posterior(y))])

    def posterior_mean(self, y) -> np.ndarray:
        r"""The posterior mean $\mathbb{E}[x_0 \mid y]$ for each observation, shape (n, d)."""
        return np.array([p.mean for p in self.posterior(y)])

    def paths(self, y, x0, ts, seed: int = 0) -> np.ndarray:
        """Bridges from the observations $y$ ($t = 1$) back to $x_0$ ($t = 0$) on the grid ``ts``.

        Give ``ts`` from 1 down to 0 for generation, or in any order. Returns shape (len(ts), n, d)."""
        return brownian_bridge(x0, y, ts, self.sigma, seed, key="i2sb")


def path_length(paths) -> float:
    """The mean length of paths given as an array (T, n, d)."""
    return float(np.linalg.norm(np.diff(np.asarray(paths, float), axis=0), axis=-1).sum(0).mean())

