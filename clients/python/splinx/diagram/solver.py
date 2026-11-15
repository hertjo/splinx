r"""The diagram optimiser, which treats constraints as penalties with a growing weight.

This module finds the layout of a diagram from its energy and constraint violation. :class:`~splinx.diagram.core.Penrose`
calls it when a diagram is solved; you would use it directly only to minimise an energy of your own. Each stage is
minimised by L-BFGS with exact gradients (see :mod:`splinx.diagram.ad`) on the energy

$$ E(x) = \sum_i f_i(x) + \mu \sum_j \max\bigl(0, g_j(x)\bigr)^2, $$

where the $f_i$ are the objectives and the $g_j$ the constraints ($g_j \le 0$ when the constraint holds).

The weight $\mu$ starts at 1 and grows tenfold until every constraint holds (to ``tol`` points), $\mu$ reaches its
limit or a heavier weight stops helping (the violation no longer falls); each stage starts where the last ended. The
path is kept (``history``) so the layout's settling can be played back.
"""
from __future__ import annotations

import numpy as np

__all__ = ["lbfgs", "solve"]


def lbfgs(f, x0: np.ndarray, iterations: int = 300, memory: int = 10, gtol: float = 1e-6, history=None):
    """Minimise a function from a starting point by limited-memory BFGS with a backtracking line search.

    ``f`` maps ``x`` to ``(value, gradient)``; the search starts at ``x0``. ``history``: a list that receives a copy
    of ``x`` after each step."""
    x = np.array(x0, float)
    fx, g = f(x)
    S, Y = [], []
    for _ in range(iterations):
        if not np.isfinite(fx) or np.abs(g).max() < gtol * (1 + abs(fx)):
            break
        # two-loop recursion: d = −H g
        q = g.copy()
        alphas = []
        for s, y in reversed(list(zip(S, Y))):
            rho = 1.0 / max(y @ s, 1e-300)
            a = rho * (s @ q)
            alphas.append((a, rho, s, y))
            q -= a * y
        if S:
            s, y = S[-1], Y[-1]
            q *= (s @ y) / max(y @ y, 1e-300)
        else:
            q *= 1.0 / max(np.abs(g).max(), 1e-12)   # first step: a unit move in the steepest coordinate
        for a, rho, s, y in reversed(alphas):
            b = rho * (y @ q)
            q += (a - b) * s
        d = -q
        if g @ d >= 0:   # not a descent direction: fall back to the gradient
            d = -g / max(np.abs(g).max(), 1e-12)
            S, Y = [], []
        step, gd = 1.0, g @ d
        while True:
            xn = x + step * d
            fn, gn = f(xn)
            if np.isfinite(fn) and fn <= fx + 1e-4 * step * gd:
                break
            step *= 0.5
            if step < 1e-12:
                return x, fx
        s, y = xn - x, gn - g
        if s @ y > 1e-12:
            S.append(s)
            Y.append(y)
            if len(S) > memory:
                S.pop(0)
                Y.pop(0)
        if abs(fx - fn) < 1e-12 * (1 + abs(fx)):
            x, fx, g = xn, fn, gn
            break
        x, fx, g = xn, fn, gn
        if history is not None:
            history.append(x.copy())
    return x, fx


def solve(energy, violation, x0: np.ndarray, tol: float = 0.25, mu0: float = 1.0, mu_max: float = 1e7,
          iterations: int = 300, history=None, state: dict | None = None):
    r"""Minimise a penalised energy in stages, raising the penalty weight until the constraints hold.

    ``energy(x, mu)`` returns ``(value, gradient)`` for the penalty weight $\mu$; starting from ``x0``, $\mu$ is
    raised until ``violation(x)`` (the largest constraint violation, in points) is under ``tol``. Returns (x, the final violation); ``state`` (a dict) receives
    the last weight ``mu``, to start a following stage there."""
    x, mu, last = np.array(x0, float), mu0, np.inf
    if history is not None:
        history.append(x.copy())
    while True:
        x, _ = lbfgs(lambda z: energy(z, mu), x, iterations=iterations, history=history)
        v = violation(x)
        if state is not None:
            state["mu"] = mu
        if v <= tol or mu >= mu_max:
            return x, v
        if mu >= 100 and v > 0.95 * last:   # a heavier weight no longer helps: stuck (infeasible from here)
            return x, v
        last = v
        mu *= 10.0
