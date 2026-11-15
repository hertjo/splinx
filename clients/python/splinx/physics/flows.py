"""Stream lines of a vector field, and a flow running along them.

A field $f(x, y) = (u, v)$ over a plot window is drawn as evenly spaced lines that follow it, and a flow animates
fading streaks along those lines. Together with the arrows of :func:`vector_field` this is how a velocity field,
a gradient or a score field is shown in motion.

    f = lambda x, y: (-y, x)                         # numpy arrays in, two arrays out
    P.streamlines(f, density=1.2)                    # evenly spaced lines following the field
    sx.play(sx.Flow(P, f), duration=4, ease="linear")   # streaks running along them
"""
from __future__ import annotations

import math

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation

__all__ = ["streamlines", "Flow", "vector_field"]


_TRACED: dict = {}  # (field's code, window, settings) → (probe, lines in data coordinates)


def _probe(f, xa, xb, ya, yb):
    """The field sampled on a fixed 48 × 48 grid over the window (what tells a field from another with the same
    code), or None when it can't be sampled with arrays."""
    try:
        X, Y = np.meshgrid(np.linspace(xa, xb, 48), np.linspace(ya, yb, 48))
        with np.errstate(all="ignore"):
            u, v = f(X, Y)
        return np.broadcast_to(np.asarray(u, float), X.shape).copy(), np.broadcast_to(np.asarray(v, float), X.shape).copy()
    except Exception:
        return None


def streamlines(P, f, density: float = 1.0, min_length: float = 0.05, step: float = 0.004, max_steps: int = 2000,
                seed_offset: float = 0.5):
    """Evenly spaced stream lines of a vector field over a plot window, as polylines in pt.

    The field $f(x, y) = (u, v)$ is given in the data coordinates of plot ``P``. Lines are seeded on a grid and
    traced both ways with second-order steps of ``step`` times the window's size; each stops where it runs into
    another (cells of about $1 / (30\\,d)$ of the window, with $d$ the ``density``), leaves the window or reaches a
    point where the field vanishes. Lines shorter than ``min_length`` times the window's size are dropped.

    The result is deterministic: the lines of a field are traced once and kept, so a scene redrawing them every
    frame does not trace them again. A field that changes, or another one with the same code, is told apart by its
    values on a $48 \\times 48$ grid."""
    code = getattr(f, "__code__", None)
    key = (code, float(P.xa), float(P.xb), float(P.ya), float(P.yb), density, min_length, step, max_steps, seed_offset)
    probe = _probe(f, P.xa, P.xb, P.ya, P.yb) if code is not None else None
    hit = _TRACED.get(key) if probe is not None else None
    if hit is not None and all(np.array_equal(a, b, equal_nan=True) for a, b in zip(hit[0], probe)):
        return [P.P(A[:, 0], A[:, 1]) for A in hit[1]]
    data = _trace_all(P, f, density, min_length, step, max_steps, seed_offset)
    if probe is not None:
        if len(_TRACED) > 32:
            _TRACED.clear()
        _TRACED[key] = (probe, data)
    return [P.P(A[:, 0], A[:, 1]) for A in data]


def _trace_all(P, f, density, min_length, step, max_steps, seed_offset):
    """The stream lines of :func:`streamlines` in data coordinates."""
    n = max(4, int(round(30 * density)))
    sx_, sy_ = (P.xb - P.xa), (P.yb - P.ya)
    taken = np.zeros((n, n), bool)

    def cell(p):
        i = int((p[0] - P.xa) / sx_ * n)
        j = int((p[1] - P.ya) / sy_ * n)
        return (min(max(i, 0), n - 1), min(max(j, 0), n - 1))

    # The tracing runs on Python floats (with the arithmetic numpy did on 2-vectors, so the lines are the same):
    # numpy's per-call overhead on two numbers was most of the time.
    def vel(x, y):
        u, v = f(np.float64(x), np.float64(y))
        dx, dy = float(u) / sx_, float(v) / sy_
        L = float(np.hypot(dx, dy))
        if not math.isfinite(L) or L < 1e-12:
            return None
        return dx / L, dy / L

    def trace(p0, sign):
        pts, mine = [], set()
        px, py = float(p0[0]), float(p0[1])
        for _ in range(max_steps):
            d1 = vel(px, py)
            if d1 is None:
                break
            d2 = vel(px + sign * d1[0] * step * 0.5 * sx_, py + sign * d1[1] * step * 0.5 * sy_)
            if d2 is None:
                break
            qx, qy = px + sign * d2[0] * step * sx_, py + sign * d2[1] * step * sy_
            if not (P.xa <= qx <= P.xb and P.ya <= qy <= P.yb):
                break
            c = cell((qx, qy))
            if taken[c] and c not in mine:
                break
            mine.add(c)
            pts.append((qx, qy))
            px, py = qx, qy
        return pts, mine

    lines = []
    with np.errstate(all="ignore"):
        for j in range(n):
            for i in range(n):
                if taken[i, j]:
                    continue
                p0 = np.array([P.xa + (i + seed_offset) / n * sx_, P.ya + (j + seed_offset) / n * sy_])
                if vel(p0[0], p0[1]) is None:
                    continue
                fwd, c1 = trace(p0, 1)
                back, c2 = trace(p0, -1)
                pts = back[::-1] + [(float(p0[0]), float(p0[1]))] + fwd
                if len(pts) < 3:
                    continue
                A = np.array(pts)
                L = np.hypot(np.diff(A[:, 0]) / sx_, np.diff(A[:, 1]) / sy_).sum()
                if L < min_length:
                    continue
                for c in c1 | c2 | {cell(p0)}:
                    taken[c] = True
                lines.append(A)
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
    """An animation of fading streaks running along the stream lines of a field.

    The streaks follow the stream lines of ``f`` (see :func:`streamlines`) over plot ``P``, each a ``length``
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
    """Draws arrows of a vector field on a grid over a plot, and returns their scale.

    The field $f(x, y) = (u, v)$ takes and returns numpy arrays and is sampled on an $n \\times n$ grid over plot
    ``P``. The arrows are scaled so that the longest is about a cell long, unless ``scale`` gives one, as
    :meth:`~splinx.draw.Plot.quiver` takes it; the returned scale lets frames share it."""
    xs = np.linspace(P.xa, P.xb, n + 2)[1:-1]
    ys = np.linspace(P.ya, P.yb, n + 2)[1:-1]
    X, Y = np.meshgrid(xs, ys)
    with np.errstate(all="ignore"):
        U, V = f(X, Y)
    U, V = np.nan_to_num(np.broadcast_to(U, X.shape)), np.nan_to_num(np.broadcast_to(V, X.shape))
    return P.quiver(X, Y, U, V, col, scale=scale)
