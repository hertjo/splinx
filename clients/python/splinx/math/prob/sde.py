"""Stochastic differential equations on a fixed time grid, seeded: the same paths in every frame, export worker and
run (the shared integrator contract of the math pack's flows).

    X = sp.integrate(x0, drift, g, ts, seed=0, method="em")   # (len(ts), n, d)
    drift(x, t) → (n, d);  g: a number, g(t) (scalar noise), or noise(x, t, dW) → the noise increment (any
    state-dependent diffusion, e.g. Wright–Fisher's on the simplex); ``project(x)``: applied after every step.

Brownian increments come from :func:`brownian_table` (seed, key), so two integrations with the same seed and grid
share their noise exactly — an SDE and its probability-flow ODE can start from the same draws, and a deterministic
drift (g = 0) gives an ODE solve. ``method``: "em" (Euler–Maruyama) or "heun" (predictor–corrector on the drift,
the same noise; second order for the ODE part). The calculus pack's ``sm.flow_paths`` (gradient and Langevin flows
in the plane) is the 2D special case drift = field, g = √(2·noise), with its own random stream.
"""
from __future__ import annotations

import numpy as np

from ._rng import brownian_table

__all__ = ["integrate"]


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
