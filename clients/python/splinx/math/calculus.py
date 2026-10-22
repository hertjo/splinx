"""Calculus: function plots with clean cuts at poles and jumps.

    P = sx.Plot(40, 20, 400, 240, (-6, 6), (-4, 4))
    sm.fplot(P, np.tan)                         # adaptive, cut at every pole, clipped to the window
    sm.fplot(P, lambda x: np.sin(1 / x), color=sm.math_theme().violet)
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from .sampling import clip_polyline, sample_function
from .theme import T

__all__ = ["fplot"]


def fplot(P, f, a: float | None = None, b: float | None = None, color: str | None = None, width: float = 1.4,
          tol: float = 0.25, dash=None, opacity=None, clip: bool = True) -> list:
    """y = f(x) on ``P`` (a :class:`~splinx.draw.Plot`) from ``a`` to ``b`` (default: the window), sampled
    adaptively (``tol`` pt off the true curve at most), cut at poles and jumps, clipped to the window; one path.
    ``f`` takes numpy arrays. Returns the drawn runs in pt."""
    a = P.xa if a is None else a
    b = P.xb if b is None else b
    pieces = sample_function(f, a, b, P, tol=tol)
    box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
    runs = []
    for xs, ys in pieces:
        pts = np.c_[P.X(xs), P.Y(np.clip(ys, P.ya - 1e3 * (P.yb - P.ya), P.yb + 1e3 * (P.yb - P.ya)))]
        runs += clip_polyline(pts, box) if clip else [pts]
    if runs:
        look = {"stroke": color or T().sky, "width": width, "fill": None}
        if dash is not None:
            look["dash"] = dash
        if opacity is not None:
            look["opacity"] = opacity
        _draw.multi(runs, **look)
    return runs
