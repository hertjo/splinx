"""Diffusion models with exact marginals: data a Gaussian mixture, so every noised law is a Gaussian mixture too and
its score and probability-flow velocity are exact.

    D = sp.Diffusion(g, sp.Schedule.vp_linear())     # g: a GMM (or a Cloud: a narrow Gaussian on every atom)
    D.marginal(t)  D.score(x, t)  D.pf_velocity(x, t)  D.drift(x, t)  D.sample_prior(n)
    fw = sp.ForwardNoising(P, D, n=1500)             # coherent particles x_t = α x₀ + σ ε over the marginal's bands
    sx.add(fw); sx.play(fw.to(1))
    sde, ode = sp.ReverseSDE(P, D, seed=1), sp.ProbabilityFlow(P, D, seed=1)   # generation from the same draws of p₁
    sx.play(sde.run(), ode.run())                    # t: 1 → t_min;  sp.ScoreField(P, D, t), sp.DensityEvolution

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

__all__ = ["Diffusion", "ForwardNoising", "ReverseSDE", "ProbabilityFlow", "ScoreField", "DensityEvolution",
           "mode_masses"]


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


def _grid(t_min: float, steps: int) -> np.ndarray:
    """A time grid from 1 down to t_min, denser near the data (u² spacing)."""
    u = np.linspace(1.0, 0.0, int(steps) + 1)
    return t_min + (1.0 - t_min) * u ** 2


class _Generation:
    """Shared machinery: paths (T, N, 2) on a grid running from t = 1 down to t_min; ``t`` a Value in diffusion time
    (``run()`` takes it to t_min); particles at the current time and trails of the last ``trail`` of the grid."""

    def __init__(self, P, D, paths, ts, r, color, trail, trails_n):
        self.P, self.D, self.paths, self.ts = P, D, paths, ts
        self.r, self.color, self.trail, self.trails_n = r, color, trail, trails_n
        self.t = Value(1.0)

    def run(self, to=None, ease=None) -> Animation:
        return self.t.to(float(self.ts[-1] if to is None else to), ease)

    def _k(self, t=None) -> float:
        """Fractional grid index of time t (the grid decreases)."""
        t = float(self.t() if t is None else t)
        return float(np.interp(-t, -self.ts, np.arange(len(self.ts))))

    def positions(self, t=None) -> np.ndarray:
        k = self._k(t)
        i = min(int(k), len(self.ts) - 2)
        u = k - i
        return (1 - u) * self.paths[i] + u * self.paths[i + 1]

    def end(self) -> np.ndarray:
        return self.paths[-1]

    def __call__(self):
        from .bands import particles, trails
        k = self._k()
        col = self.color or T().lilac
        if self.trail > 0 and k > 0:
            trails(self.P, self.paths[:, :self.trails_n], k, length=self.trail * len(self.ts), color=T().soft,
                   width=0.6, opacity=60)
        particles(self.P, self.positions(), r=self.r, color=col, opacity=90)


class ReverseSDE(_Generation):
    """Generation by the reverse SDE dx = (f x − g² ∇log p_t) dt + g dW̄ with the exact score, from ``n`` draws of
    p₁ (``seed``; the same draws as a :class:`ProbabilityFlow` with that seed), Euler–Maruyama on a grid from t = 1
    down to t_min (``steps`` steps, denser near the data). Time: t runs 1 → t_min (the diffusion's own clock); draw
    it (particles, ``trail`` = the fraction of the grid shown as trails for the first ``trails_n`` paths)."""

    def __init__(self, P, D: Diffusion, n: int = 800, seed=0, steps: int = 250, r: float = 1.0, color=None,
                 trail: float = 0.0, trails_n: int = 120, noise_seed=None):
        x1 = D.sample_prior(n, seed)
        ts = _grid(D.t_min, steps)
        from .sde import integrate
        paths = integrate(x1, lambda x, t: D.drift(x, t), lambda t: np.sqrt(float(D.schedule.g2(t))), ts,
                          seed=seed if noise_seed is None else noise_seed, key="reverse-sde")
        super().__init__(P, D, paths, ts, r, color, trail, trails_n)
        self.__name__ = "ReverseSDE"


class ProbabilityFlow(_Generation):
    """Generation by the probability-flow ODE dx/dt = f x − ½ g² ∇log p_t (exact score, Heun), from the same draws
    of p₁ as a :class:`ReverseSDE` with the same ``seed``: deterministic, smooth paths with the same marginals."""

    def __init__(self, P, D: Diffusion, n: int = 800, seed=0, steps: int = 250, r: float = 1.0, color=None,
                 trail: float = 0.0, trails_n: int = 120):
        x1 = D.sample_prior(n, seed)
        ts = _grid(D.t_min, steps)
        from .sde import integrate
        paths = integrate(x1, lambda x, t: D.pf_velocity(x, t), 0.0, ts, method="heun")
        super().__init__(P, D, paths, ts, r, color, trail, trails_n)
        self.__name__ = "ProbabilityFlow"


class ScoreField:
    """The score ∇log p_t of a :class:`Diffusion` as arrows on an ``n`` × ``n`` grid over the plot ``P``, lengths
    compressed by tanh (huge near the modes at small t) and split into three colour classes by length (soft,
    violet, sky); ``t`` a Value or a number (diffusion time)."""

    def __init__(self, P, D: Diffusion, t=1.0, n: int = 17, cap=None, width: float = 0.7, colors=None,
                 opacity: float = 80):
        self.P, self.D = P, D
        self.t = t if isinstance(t, Value) else Value(float(t))
        self.n, self.cap, self.width, self.colors, self.opacity = n, cap, width, colors, opacity
        P_ = P
        self.X, self.Y = np.meshgrid(np.linspace(P_.xa, P_.xb, n + 2)[1:-1], np.linspace(P_.ya, P_.yb, n + 2)[1:-1])
        self.__name__ = "ScoreField"

    def __call__(self):
        t = T()
        S = self.D.score(np.c_[self.X.ravel(), self.Y.ravel()], float(self.t()))
        cap = self.cap or 0.8 * min(self.P.w, self.P.h) / (self.n + 1)
        # the scale: one unit of score ~ 0.3 cap, so moderate scores read and huge ones saturate at the cap
        unit = self.P.w / (self.P.xb - self.P.xa)  # pt per data unit
        self.P.quiver(self.X, self.Y, S[:, 0], S[:, 1], w=self.width, scale=0.3 * cap / unit, compress="tanh",
                      cap=cap, colors=self.colors or [t.ghost, t.violet, t.sky], opacity=self.opacity)


class DensityEvolution:
    """The marginal density p_t of a :class:`Diffusion` as bands on the plot ``P`` at the Value ``t`` (colour scale
    fixed at ``vmax``, default the data's peak)."""

    def __init__(self, P, D: Diffusion, t, levels: int = 7, n: int = 72, vmax=None, opacity=None):
        self.P, self.D, self.t, self.levels, self.n, self.opacity = P, D, t, levels, n, opacity
        self.vmax = float(np.max(D.marginal(0.0).grid(P, n)[0])) if vmax is None else vmax
        self.__name__ = "DensityEvolution"

    def __call__(self):
        from .bands import density
        density(self.P, self.D.marginal(float(self.t())), levels=self.levels, n=self.n, vmax=self.vmax,
                opacity=self.opacity)


def mode_masses(X, centers) -> np.ndarray:
    """The fraction of the points X (n, d) nearest to each of ``centers`` (k, d) (e.g. the modes of the data):
    how a sampler splits its mass between modes."""
    X = np.asarray(X, float)
    C = np.asarray(centers, float)
    k = np.argmin(((X[:, None] - C[None]) ** 2).sum(-1), 1)
    return np.bincount(k, minlength=len(C)) / len(X)
