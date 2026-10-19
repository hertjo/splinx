"""Stream lines of a vector field, and a flow running along them.

    f = lambda x, y: (-y, x)                         # numpy arrays in, two arrays out
    P.streamlines(f, density=1.2)                    # evenly spaced lines following the field
    sx.play(sx.Flow(P, f), duration=4, ease="linear")   # streaks running along them
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation

__all__ = ["streamlines", "Flow", "vector_field"]


def streamlines(P, f, density: float = 1.0, min_length: float = 0.05, step: float = 0.004, max_steps: int = 2000,
                seed_offset: float = 0.5):
    """Stream lines of the field ``f(x, y) → (u, v)`` over plot ``P``'s window (data coordinates), as polylines
    in pt: seeded on a grid and traced both ways (second-order steps of ``step`` × the window's size), each stops
    where it runs into another (cells of about 1 / (30 × density) of the window), leaves the window or where the
    field vanishes. Lines shorter than ``min_length`` × the window's size are dropped. Deterministic."""
    n = max(4, int(round(30 * density)))
    sx_, sy_ = (P.xb - P.xa), (P.yb - P.ya)
    taken = np.zeros((n, n), bool)

    def cell(p):
        i = int((p[0] - P.xa) / sx_ * n)
        j = int((p[1] - P.ya) / sy_ * n)
        return (min(max(i, 0), n - 1), min(max(j, 0), n - 1))

    def inside(p):
        return P.xa <= p[0] <= P.xb and P.ya <= p[1] <= P.yb

    def vel(p):
        with np.errstate(all="ignore"):
            u, v = f(np.asarray(p[0], float), np.asarray(p[1], float))
        d = np.array([float(u) / sx_, float(v) / sy_])
        L = float(np.hypot(*d))
        if not np.isfinite(L) or L < 1e-12:
            return None
        return d / L

    def trace(p0, sign):
        pts, mine = [], set()
        p = np.array(p0, float)
        for _ in range(max_steps):
            d1 = vel(p)
            if d1 is None:
                break
            mid = p + sign * d1 * step * 0.5 * np.array([sx_, sy_])
            d2 = vel(mid)
            if d2 is None:
                break
            q = p + sign * d2 * step * np.array([sx_, sy_])
            if not inside(q):
                break
            c = cell(q)
            if taken[c] and c not in mine:
                break
            mine.add(c)
            pts.append(q)
            p = q
        return pts, mine

    lines = []
    for j in range(n):
        for i in range(n):
            if taken[i, j]:
                continue
            p0 = np.array([P.xa + (i + seed_offset) / n * sx_, P.ya + (j + seed_offset) / n * sy_])
            if vel(p0) is None:
                continue
            fwd, c1 = trace(p0, 1)
            back, c2 = trace(p0, -1)
            pts = back[::-1] + [p0] + fwd
            if len(pts) < 3:
                continue
            A = np.array(pts)
            L = np.hypot(np.diff(A[:, 0]) / sx_, np.diff(A[:, 1]) / sy_).sum()
            if L < min_length:
                continue
            for c in c1 | c2 | {cell(p0)}:
                taken[c] = True
            lines.append(P.P(A[:, 0], A[:, 1]))
    return lines


def _window(L, cum, a, b):
    """The piece of polyline ``L`` (cumulative lengths ``cum``) between lengths ``a`` and ``b``."""
    a, b = max(a, 0.0), min(b, cum[-1])
    if b <= a:
        return None
    inner = (cum > a) & (cum < b)
    pa = np.array([np.interp(a, cum, L[:, 0]), np.interp(a, cum, L[:, 1])])
    pb = np.array([np.interp(b, cum, L[:, 0]), np.interp(b, cum, L[:, 1])])
    return np.r_[[pa], L[inner], [pb]]


class Flow(Animation):
    """Streaks run along the stream lines of ``f`` (see :func:`streamlines`) over plot ``P``: each a ``length``
    share of its line, fading towards its tail, passing ``cycles`` times over the play (every line starts at its
    own moment, so the field looks alive). ``lines=True`` also draws the lines faintly underneath. Nothing stays
    afterwards; play it with ``ease="linear"`` for an even flow."""

    def __init__(self, P, f, density: float = 1.0, color: str = "#3B5BDB", width: float = 1.6, length: float = 0.3,
                 cycles: float = 2.0, lines: bool = False, ease=None):
        self.P, self.f, self.density, self.color, self.width = P, f, density, color, width
        self.length, self.cycles, self.lines, self.ease = length, cycles, lines, ease
        self._lines = None

    def prepare(self, seq=None):
        if self._lines is None:
            ls = streamlines(self.P, self.f, self.density)
            self._lines = [(L, np.r_[0, np.cumsum(np.hypot(*np.diff(L, axis=0).T))]) for L in ls]

    def draw(self, u):
        self.prepare()
        if self.lines:
            _draw.multi([L for L, _ in self._lines], stroke=self.color, width=self.width * 0.35, opacity=35)
        pieces = {0: [], 1: [], 2: []}
        for k, (L, cum) in enumerate(self._lines):
            phase = (u * self.cycles + (k * 0.6180339887) % 1.0) % 1.0
            total = cum[-1]
            head = phase * total * (1 + self.length)
            span = self.length * total
            for s in range(3):  # the streak in three parts, fainter towards the tail
                w = _window(L, cum, head - span * (s + 1) / 3, head - span * s / 3)
                if w is not None and len(w) > 1:
                    pieces[s].append(w)
        for s, ps in pieces.items():
            if ps:
                _draw.multi(ps, stroke=self.color, width=self.width, opacity=[100, 60, 25][s], cap="round")


def vector_field(P, f, n: int = 15, col: str = "#3B5BDB", scale=None):
    """Arrows of the field ``f(x, y) → (u, v)`` (numpy arrays in and out) on an ``n`` × ``n`` grid over plot ``P``,
    scaled so the longest is about a cell long (``scale``: your own, as :meth:`~splinx.draw.Plot.quiver` takes);
    returns the scale, so frames can share it."""
    xs = np.linspace(P.xa, P.xb, n + 2)[1:-1]
    ys = np.linspace(P.ya, P.yb, n + 2)[1:-1]
    X, Y = np.meshgrid(xs, ys)
    with np.errstate(all="ignore"):
        U, V = f(X, Y)
    U, V = np.nan_to_num(np.broadcast_to(U, X.shape)), np.nan_to_num(np.broadcast_to(V, X.shape))
    return P.quiver(X, Y, U, V, col, scale=scale)
