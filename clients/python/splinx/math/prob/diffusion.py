"""Diffusion models with exact marginals: data a Gaussian mixture, so every noised law is a Gaussian mixture too and
its score and probability-flow velocity are exact.

    D = sp.Diffusion(g, sp.Schedule.vp_linear())     # g: a GMM (or a Cloud: a narrow Gaussian on every atom)
    D.marginal(t)  D.score(x, t)  D.pf_velocity(x, t)  D.drift(x, t)  D.sample_prior(n)
    fw = sp.ForwardNoising(P, D, n=1500)             # coherent particles x_t = α x₀ + σ ε over the marginal's bands
    sx.add(fw); sx.play(fw.to(1))

Time convention (diffusion's own): t = 0 the data, t = 1 the noise. Forward SDE dx = f x dt + g dW; the reverse SDE
dx = (f x − g² ∇log p_t) dt + g dW̄ and the probability-flow ODE dx/dt = f x − ½ g² ∇log p_t carry p₁ back to p₀
(Song et al., 2021); with the exact score both reproduce the marginals.
"""
from __future__ import annotations

import numpy as np

from ...anim.timeline import Animation, Value
from ..theme import T
from ._rng import substream
from .measures import GMM, Cloud
from .sde import Schedule

__all__ = ["Diffusion", "ForwardNoising"]


class Diffusion:
    """A diffusion model whose data law is the GMM ``data`` (a :class:`Cloud` becomes a GMM with a Gaussian of std
    ``kde`` on every atom) and whose noise follows ``schedule`` (default VP linear). Exact: ``marginal(t)`` is the
    GMM of x_t = α x₀ + σ ε; ``score``, ``pf_velocity``, ``drift`` (of the reverse SDE) evaluate from it.
    ``t_min`` keeps evaluations off t = 0 where a narrow mixture's score is huge."""

    def __init__(self, data, schedule: Schedule | None = None, kde: float = 0.06, t_min: float = 1e-3):
        self.data = GMM.fit_cloud(data, kde) if isinstance(data, Cloud) else data
        self.schedule = schedule or Schedule.vp_linear()
        self.t_min = t_min
        self._cache: dict = {}

    def marginal(self, t: float) -> GMM:
        """The law of x_t: α(t)·data convolved with N(0, σ(t)² I) (cached per t)."""
        t = float(max(t, 0.0))
        key = round(t, 9)
        g = self._cache.get(key)
        if g is None:
            if len(self._cache) > 256:
                self._cache.clear()
            a, s = float(self.schedule.alpha(t)), float(self.schedule.sigma(t))
            g = self._cache[key] = self.data.scale(a).convolve(s * s)
        return g

    def score(self, x, t: float) -> np.ndarray:
        return self.marginal(max(t, self.t_min)).score(x)

    def pf_velocity(self, x, t: float) -> np.ndarray:
        """dx/dt of the probability-flow ODE: f(t) x − ½ g(t)² ∇log p_t(x)."""
        t = max(t, self.t_min)
        sch = self.schedule
        return float(sch.f(t)) * np.asarray(x, float) - 0.5 * float(sch.g2(t)) * self.score(x, t)

    def drift(self, x, t: float) -> np.ndarray:
        """The reverse SDE's drift (in forward time): f(t) x − g(t)² ∇log p_t(x)."""
        t = max(t, self.t_min)
        sch = self.schedule
        return float(sch.f(t)) * np.asarray(x, float) - float(sch.g2(t)) * self.score(x, t)

    def sample_prior(self, n: int, seed=0) -> np.ndarray:
        """n draws of the marginal at t = 1 (the starting law of generation)."""
        return self.marginal(1.0).sample(n, seed)


class ForwardNoising:
    """The forward process drawn on the plot ``P``: ``n`` coherent particles x_t = α(t) x₀ + σ(t) ε with fixed
    draws (x₀ from the data, ε standard normal) — exactly distributed as the marginal — over its density bands
    (``bands``; colour scale fixed at the data's peak unless ``vmax``). ``t`` (a Value, 0 = data … 1 = noise):
    ``fw.to(1)`` noises."""

    def __init__(self, P, D: Diffusion, n: int = 1500, seed=0, bands: bool = True, levels: int = 8, vmax=None,
                 r: float = 1.0, color=None, t: float = 0.0, grid: int = 80):
        self.P, self.D = P, D
        self.x0, self.k = D.data.sample(n, seed, labels=True)
        self.eps = substream(seed, "forward-eps").standard_normal(self.x0.shape)
        self.t = Value(float(t))
        self.bands, self.levels, self.r, self.color, self.grid = bands, levels, r, color, grid
        self.vmax = float(np.max(D.marginal(0.0).grid(P, grid)[0])) if vmax is None else vmax
        self.__name__ = "ForwardNoising"

    def to(self, t: float = 1.0, ease=None) -> Animation:
        return self.t.to(float(t), ease)

    def positions(self, t=None) -> np.ndarray:
        t = float(self.t() if t is None else t)
        sch = self.D.schedule
        return float(sch.alpha(t)) * self.x0 + float(sch.sigma(t)) * self.eps

    def __call__(self):
        from .bands import density, particles
        t = float(self.t())
        if self.bands:
            density(self.P, self.D.marginal(max(t, 0.0)), levels=self.levels, n=self.grid, vmax=self.vmax)
        particles(self.P, self.positions(t), r=self.r, color=self.color or T().lilac, opacity=85)
