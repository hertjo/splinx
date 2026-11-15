r"""Seeded integration of stochastic differential equations on a fixed time grid, and diffusion noise schedules.

This module is the shared integrator of the pack's stochastic flows. It integrates an SDE with Euler–Maruyama or a
Heun predictor–corrector on a given grid, drawing its noise from seeded tables so that every frame, export worker
and run sees the same paths. :class:`Schedule` holds the noise schedules of diffusion models, used by
:mod:`diffusion`; the Wright–Fisher diffusion of :mod:`catdiff` also runs on this integrator.

    X = sp.integrate(x0, drift, g, ts, seed=0, method="em")   # (len(ts), n, d)
    drift(x, t) -> (n, d);  g: a number, g(t) (scalar noise), or noise(x, t, dW) -> the noise increment (any
    state-dependent diffusion, such as Wright–Fisher's on the simplex);  project(x): applied after every step.

The equation is $dX = f(X, t)\, dt + g\, dW$ with the drift $f$ = ``drift``. Brownian increments come from
:func:`brownian_table` (seed, key), so two integrations with the same seed and grid share their noise exactly: an
SDE and its probability-flow ODE can start from the same draws, and a deterministic drift ($g = 0$) gives an ODE
solve.

``method`` is ``"em"`` (Euler–Maruyama) or ``"heun"`` (a predictor–corrector on the drift with the same noise,
second order for the ODE part). The calculus pack's ``sm.flow_paths`` (gradient and Langevin flows in the plane) is
the 2D special case with drift equal to the field and $g = \sqrt{2 \cdot \mathrm{noise}}$, with its own random
stream."""
from __future__ import annotations

import numpy as np

from ._rng import brownian_table

__all__ = ["integrate", "Schedule"]


def integrate(x0, drift, g=0.0, ts=None, seed: int = 0, method: str = "em", project=None, key="sde"):
    r"""Integrate the SDE $dX = f(X, t)\, dt + \text{noise}$ on the grid ``ts`` from ``x0`` (n, d), returning every
    state.

    The drift $f$ is ``drift``; the noise is given by ``g`` as described in the module documentation. Returns shape
    (len(ts), n, d). The grid may run backwards in time, for a reverse-time SDE."""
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
    r"""A diffusion noise schedule, giving $\alpha(t)$ and $\sigma(t)$ with the matching forward SDE.

    The noised state is $x_t = \alpha(t)\, x_0 + \sigma(t)\, \varepsilon$ for $t \in [0, 1]$ ($t = 0$ the data,
    $t = 1$ the noise), with the forward SDE

    $$ dx = f(t)\, x \, dt + g(t)\, dW,
    \qquad f = \frac{d \log \alpha}{dt}, \qquad g^2 = \frac{d\sigma^2}{dt} - 2 f \sigma^2. $$

    The constructors are:

    - ``Schedule.vp_linear(beta_min=0.1, beta_max=20)``: variance preserving, with
      $\beta(t) = \beta_{\min} + t (\beta_{\max} - \beta_{\min})$, $\alpha = \exp\big(-\tfrac12 \int_0^t \beta\big)$
      and $\sigma^2 = 1 - \alpha^2$.
    - ``Schedule.vp_cosine(s=0.008)``: variance preserving, with
      $\alpha = \cos\big(\tfrac{t + s}{1 + s} \tfrac{\pi}{2}\big) / \cos\big(\tfrac{s}{1 + s} \tfrac{\pi}{2}\big)$
      and $\sigma^2 = 1 - \alpha^2$ ($\alpha$ clipped near $t = 1$).
    - ``Schedule.ve_geometric(sigma_min=0.01, sigma_max=10)``: variance exploding, with $\alpha = 1$ and
      $\sigma = \sigma_{\min} (\sigma_{\max} / \sigma_{\min})^t$."""

    def __init__(self, kind: str, **params):
        self.kind, self.params = kind, params

    def __repr__(self):
        return f"Schedule.{self.kind}({', '.join(f'{k}={v}' for k, v in self.params.items())})"

    @classmethod
    def vp_linear(cls, beta_min: float = 0.1, beta_max: float = 20.0) -> "Schedule":
        r"""The variance-preserving schedule with a linear $\beta(t)$ from ``beta_min`` to ``beta_max``."""
        return cls("vp_linear", beta_min=float(beta_min), beta_max=float(beta_max))

    @classmethod
    def vp_cosine(cls, s: float = 0.008) -> "Schedule":
        """The variance-preserving cosine schedule with offset ``s``."""
        return cls("vp_cosine", s=float(s))

    @classmethod
    def ve_geometric(cls, sigma_min: float = 0.01, sigma_max: float = 10.0) -> "Schedule":
        r"""The variance-exploding schedule with $\sigma$ geometric from ``sigma_min`` to ``sigma_max``."""
        return cls("ve_geometric", sigma_min=float(sigma_min), sigma_max=float(sigma_max))

    def alpha(self, t):
        r"""The signal scale $\alpha(t)$."""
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
        r"""The noise scale $\sigma(t)$."""
        t = np.asarray(t, float)
        if self.kind == "ve_geometric":
            p = self.params
            return p["sigma_min"] * (p["sigma_max"] / p["sigma_min"]) ** t
        return np.sqrt(np.clip(1 - self.alpha(t) ** 2, 0, None))

    def f(self, t, h: float = 1e-5):
        r"""The drift coefficient $f(t) = d \log \alpha / dt$."""
        t = np.asarray(t, float)
        if self.kind == "vp_linear":
            p = self.params
            return -0.5 * (p["beta_min"] + t * (p["beta_max"] - p["beta_min"]))
        if self.kind == "ve_geometric":
            return np.zeros_like(t)
        lo, hi = np.clip(t - h, 0, 1), np.clip(t + h, 0, 1)
        return (np.log(self.alpha(hi)) - np.log(self.alpha(lo))) / (hi - lo)

    def g2(self, t, h: float = 1e-5):
        r"""The squared diffusion coefficient $g(t)^2 = d\sigma^2/dt - 2 f \sigma^2$."""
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
        """The diffusion coefficient $g(t)$."""
        return np.sqrt(self.g2(t))
