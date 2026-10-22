"""Stochastic differential equations on a fixed time grid, seeded: the same paths in every frame, export worker and
run (the shared integrator contract of the math pack's flows).

    X = sp.integrate(x0, drift, g, ts, seed=0, method="em")   # (len(ts), n, d)
    drift(x, t) → (n, d);  g: a number, g(t) (scalar noise), or noise(x, t, dW) → the noise increment (any
    state-dependent diffusion, e.g. Wright–Fisher's on the simplex); ``project(x)``: applied after every step.

Brownian increments come from :func:`brownian_table` (seed, key), so two integrations with the same seed and grid
share their noise exactly — an SDE and its probability-flow ODE can start from the same draws, and a deterministic
drift (g = 0) gives an ODE solve. :class:`Schedule` holds the noise schedules of diffusion models (variance
preserving, linear or cosine; variance exploding, geometric). ``method``: "em" (Euler–Maruyama) or "heun" (predictor–corrector on the drift,
the same noise; second order for the ODE part). The calculus pack's ``sm.flow_paths`` (gradient and Langevin flows
in the plane) is the 2D special case drift = field, g = √(2·noise), with its own random stream.
"""
from __future__ import annotations

import numpy as np

from ._rng import brownian_table

__all__ = ["integrate", "Schedule"]


def integrate(x0, drift, g=0.0, ts=None, seed: int = 0, method: str = "em", project=None, key="sde"):
    """Integrate dX = drift(X, t) dt + noise on the grid ``ts`` from ``x0`` (n, d) (see the module docs); returns
    every state, (len(ts), n, d). The grid may run backwards in time (a reverse-time SDE)."""
    X = np.array(x0, float)
    if X.ndim == 1:
        X = X[:, None]
    ts = np.asarray(ts, float)
    if ts.ndim != 1 or len(ts) < 2:
        raise ValueError("integrate: a time grid of at least two points")
    if method not in ("em", "heun"):
        raise ValueError("integrate: method 'em' or 'heun'")
    stochastic = callable(g) or (np.ndim(g) == 0 and float(g) != 0.0)
    dW = brownian_table(seed, ts, X.shape, key) if stochastic else None
    out = np.empty((len(ts),) + X.shape)
    out[0] = X
    for k in range(len(ts) - 1):
        t, dt = ts[k], ts[k + 1] - ts[k]
        f = drift(X, t)
        if method == "heun":
            Xp = X + f * dt
            f = 0.5 * (f + drift(Xp, ts[k + 1]))
        step = f * dt
        if stochastic:
            w = dW[k]
            if callable(g):
                try:
                    inc = g(X, t, w)
                except TypeError:
                    inc = np.asarray(g(t), float) * w
            else:
                inc = float(g) * w
            step = step + inc
        X = X + step
        if project is not None:
            X = project(X)
        out[k + 1] = X
    return out


class Schedule:
    """A diffusion noise schedule: x_t = α(t) x₀ + σ(t) ε, t ∈ [0, 1] (t = 0 the data, t = 1 the noise), with the
    forward SDE dx = f(t) x dt + g(t) dW, f = d log α / dt, g² = dσ²/dt − 2 f σ².

    ``Schedule.vp_linear(beta_min=0.1, beta_max=20)``: variance preserving, β(t) = β_min + t (β_max − β_min),
    α = exp(−½ ∫β), σ² = 1 − α².  ``Schedule.vp_cosine(s=0.008)``: α = cos(((t + s)/(1 + s)) π/2) / cos((s/(1 + s))
    π/2), σ² = 1 − α² (α clipped near t = 1).  ``Schedule.ve_geometric(sigma_min=0.01, sigma_max=10)``: variance
    exploding, α = 1, σ = σ_min (σ_max / σ_min)^t."""

    def __init__(self, kind: str, **params):
        self.kind, self.params = kind, params

    def __repr__(self):
        return f"Schedule.{self.kind}({', '.join(f'{k}={v}' for k, v in self.params.items())})"

    @classmethod
    def vp_linear(cls, beta_min: float = 0.1, beta_max: float = 20.0) -> "Schedule":
        return cls("vp_linear", beta_min=float(beta_min), beta_max=float(beta_max))

    @classmethod
    def vp_cosine(cls, s: float = 0.008) -> "Schedule":
        return cls("vp_cosine", s=float(s))

    @classmethod
    def ve_geometric(cls, sigma_min: float = 0.01, sigma_max: float = 10.0) -> "Schedule":
        return cls("ve_geometric", sigma_min=float(sigma_min), sigma_max=float(sigma_max))

    def alpha(self, t):
        t = np.asarray(t, float)
        p = self.params
        if self.kind == "vp_linear":
            return np.exp(-0.5 * (p["beta_min"] * t + 0.5 * (p["beta_max"] - p["beta_min"]) * t ** 2))
        if self.kind == "vp_cosine":
            s = p["s"]
            a = np.cos((t + s) / (1 + s) * np.pi / 2) / np.cos(s / (1 + s) * np.pi / 2)
            return np.clip(a, 1e-4, 1.0)
        return np.ones_like(t)

    def sigma(self, t):
        t = np.asarray(t, float)
        if self.kind == "ve_geometric":
            p = self.params
            return p["sigma_min"] * (p["sigma_max"] / p["sigma_min"]) ** t
        return np.sqrt(np.clip(1 - self.alpha(t) ** 2, 0, None))

    def f(self, t, h: float = 1e-5):
        """d log α / dt (the drift coefficient)."""
        t = np.asarray(t, float)
        if self.kind == "vp_linear":
            p = self.params
            return -0.5 * (p["beta_min"] + t * (p["beta_max"] - p["beta_min"]))
        if self.kind == "ve_geometric":
            return np.zeros_like(t)
        lo, hi = np.clip(t - h, 0, 1), np.clip(t + h, 0, 1)
        return (np.log(self.alpha(hi)) - np.log(self.alpha(lo))) / (hi - lo)

    def g2(self, t, h: float = 1e-5):
        """g(t)² = dσ²/dt − 2 f σ²."""
        t = np.asarray(t, float)
        if self.kind == "vp_linear":
            return -2 * self.f(t)
        if self.kind == "ve_geometric":
            p = self.params
            return 2 * np.log(p["sigma_max"] / p["sigma_min"]) * self.sigma(t) ** 2
        lo, hi = np.clip(t - h, 0, 1), np.clip(t + h, 0, 1)
        ds2 = (self.sigma(hi) ** 2 - self.sigma(lo) ** 2) / (hi - lo)
        return np.clip(ds2 - 2 * self.f(t) * self.sigma(t) ** 2, 0, None)

    def g(self, t):
        return np.sqrt(self.g2(t))
