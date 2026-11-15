"""Number lines, polar grids and implicit curves.

This module draws the one-dimensional and curved axes of a figure: a number line that other drawings can ride on,
a polar grid about a plot's origin, and level curves of a function of two variables traced by marching squares.
Polar grids and implicit curves are also methods of ``sx.Plot``.

    L = sx.NumberLine(30, 80, 240, (-3, 3), step=1)       # ticks every 1, numbers under them
    sx.add(L, lambda: sx.circle(*L.n2p(x()), 4))          # a dot riding on it
    P.polar(rings=4, spokes=12)                           # a polar grid about P's data origin
    P.implicit(lambda x, y: x**2 + y**2 - 1)              # the unit circle, as the zero set of a function
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw

__all__ = ["NumberLine", "polar", "implicit", "contour_lines"]


class NumberLine:
    """A number line with ticks and numbers, which maps numbers to points and back.

    It runs from ``a`` to ``b`` (``span=(a, b)``), drawn from ``(x0, y)`` ``length`` pt long, horizontal (or
    upwards with ``vertical=True``), with ticks every ``step`` (``0``: none), numbers under them (``numbers``: True,
    False or a list of values; ``fmt`` turns a value into LaTeX), an arrow tip at the far end with ``tip=True``.
    Callable: ``sx.add(L)`` shows it; :meth:`n2p` maps a number to its point, :meth:`p2n` back."""

    def __init__(self, x0, y, length, span, step=1.0, numbers=True, tip=False, size=None, col=_draw.INK, w=1.0,
                 tick=4.0, vertical=False, fmt=None):
        self.x0, self.y, self.length = float(x0), float(y), float(length)
        self.a, self.b = map(float, span)
        size = _draw.label_size(size, 8.0)
        self.step, self.numbers, self.tip, self.size, self.col, self.w = step, numbers, tip, size, col, w
        self.tick, self.vertical = tick, vertical
        self.fmt = fmt or (lambda v: f"${v:g}$")
        self.__name__ = "NumberLine"

    def _dir(self):
        return np.array([0.0, -1.0]) if self.vertical else np.array([1.0, 0.0])

    def n2p(self, v):
        """The point of number ``v``; an array of numbers gives points of shape ``(n, 2)``."""
        v = np.asarray(v, float)
        s = (v - self.a) / (self.b - self.a) * self.length
        p = np.array([self.x0, self.y]) + np.multiply.outer(s, self._dir())
        return p

    def p2n(self, p):
        """The number at point ``p`` (projected onto the line)."""
        d = np.asarray(p, float) - [self.x0, self.y]
        return self.a + float(d @ self._dir()) / self.length * (self.b - self.a)

    def values(self):
        if not self.step:
            return []
        k0, k1 = int(np.ceil(self.a / self.step - 1e-9)), int(np.floor(self.b / self.step + 1e-9))
        return [k * self.step for k in range(k0, k1 + 1)]

    def __call__(self):
        d = self._dir()
        n = np.array([-d[1], d[0]]) if not self.vertical else np.array([1.0, 0.0])
        start, end = self.n2p(self.a), self.n2p(self.b)
        if self.tip:
            _draw.arrow(start, end + d * self.w * 4, self.col, self.w, head=self.w * 5 + 2)
        else:
            _draw.poly([start, end], stroke=self.col, width=self.w, cap="butt")
        vals = self.values()
        if vals:
            _draw.multi([[self.n2p(v) - n * self.tick / 2, self.n2p(v) + n * self.tick / 2] for v in vals],
                        stroke=self.col, width=self.w * 0.8)
        shown = vals if self.numbers is True else (list(self.numbers) if self.numbers else [])
        for v in shown:
            p = self.n2p(v)
            if self.vertical:
                _draw.tex(self.fmt(v), p[0] - self.tick - 3, p[1], self.size, self.col, anchor="right", valign="middle")
            else:
                _draw.tex(self.fmt(v), p[0], p[1] + self.tick / 2 + 3, self.size, self.col, anchor="center", valign="top")


def polar(P, rings=4, spokes=12, rmax=None, col="#9AA0B5", w=0.6, labels=False, size=None, density=120):
    """A polar grid of circles and rays about the data origin of plot ``P``.

    ``rings`` circles reach out to ``rmax`` (default: the window's half-width) and ``spokes`` rays divide the full
    turn; ``labels`` writes the angle of each ray in degrees, or in multiples of $\\pi$ with ``labels="pi"``."""
    size = _draw.label_size(size)
    rmax = rmax if rmax is not None else min(P.xb - P.xa, P.yb - P.ya) / 2
    t = np.linspace(0, 2 * np.pi, density)
    rings_ = [P.P(r * np.cos(t), r * np.sin(t)) for r in np.linspace(rmax / rings, rmax, rings)]
    a = 2 * np.pi * np.arange(spokes) / spokes
    rays = [P.P([0, rmax * np.cos(x)], [0, rmax * np.sin(x)]) for x in a]
    _draw.multi(rings_ + rays, stroke=col, width=w)
    if labels:
        from fractions import Fraction
        for x in a:
            q = P.P([1.12 * rmax * np.cos(x)], [1.12 * rmax * np.sin(x)])[0]
            if labels == "pi":
                f = Fraction(x / np.pi).limit_denominator(24)
                s = "$0$" if f == 0 else rf"$\pi$" if f == 1 else rf"${f.numerator}\pi$" if f.denominator == 1 else \
                    rf"$\frac{{{f.numerator if f.numerator != 1 else ''}\pi}}{{{f.denominator}}}$"
            else:
                s = rf"${np.degrees(x):g}^\circ$"
            _draw.tex(s, q[0], q[1], size, _draw.MUTED, anchor="center", valign="middle")


def _cell_segments(F, xs, ys) -> list:
    """Marching squares over every cell at once: the crossing segments ``[(x, y), (x, y)]`` cell by cell (row by
    row), each cell's in the order of its edges (bottom, right, top, left; a saddle paired by its centre value)."""
    f = np.stack([F[:-1, :-1], F[:-1, 1:], F[1:, 1:], F[1:, :-1]])  # the corners, counter-clockwise
    ny, nx = F.shape[0] - 1, F.shape[1] - 1
    if ny <= 0 or nx <= 0:
        return []
    X0, X1 = np.broadcast_to(xs[:-1], (ny, nx)), np.broadcast_to(xs[1:], (ny, nx))
    Y0, Y1 = np.broadcast_to(ys[:-1, None], (ny, nx)), np.broadcast_to(ys[1:, None], (ny, nx))
    cx = [X0, X1, X1, X0]
    cy = [Y0, Y0, Y1, Y1]
    up = f > 0
    ok = np.isfinite(f).all(0)
    hit = np.stack([up[k] != up[(k + 1) % 4] for k in range(4)]) & ok  # edge k: corner k → k + 1
    n = hit.sum(0)
    if not n.any():
        return []
    # each edge's crossing, as the cell-by-cell loop computed it: p + t (q − p), t = fp / (fp − fq)
    px, py = [], []
    with np.errstate(all="ignore"):
        for k in range(4):
            q = (k + 1) % 4
            fp, fq = f[k], f[q]
            t = np.where(fp != fq, fp / np.where(fp != fq, fp - fq, 1.0), 0.5)
            px.append(cx[k] + t * (cx[q] - cx[k]))
            py.append(cy[k] + t * (cy[q] - cy[k]))
    px, py = np.stack(px), np.stack(py)
    cells = np.flatnonzero((n == 2) | (n == 4))  # row by row, as the loop visited them
    hit = hit.reshape(4, -1)[:, cells]
    px, py = px.reshape(4, -1)[:, cells], py.reshape(4, -1)[:, cells]
    four = n.ravel()[cells] == 4
    # two crossings: the first and the last edge crossed
    first = np.argmax(hit, 0)
    last = 3 - np.argmax(hit[::-1], 0)
    a, b = first.copy(), last.copy()
    # a saddle: (0, 3), (1, 2) when the centre is on corner 0's side, else (0, 1), (2, 3)
    fc = f.reshape(4, -1)[:, cells]
    mean = (fc[0] + fc[1] + fc[2] + fc[3]) / 4
    same = (mean > 0) == (fc[0] > 0)
    a2, b2 = np.where(same, 1, 2), np.where(same, 2, 3)
    a[four], b[four] = 0, np.where(same, 3, 1)[four]
    col = np.arange(len(cells))
    seg = np.stack([px[a, col], py[a, col], px[b, col], py[b, col]], 1)
    if four.any():
        extra = np.stack([px[a2, col], py[a2, col], px[b2, col], py[b2, col]], 1)[four]
        at = np.flatnonzero(four) + 1  # right after its cell's first segment
        seg = np.insert(seg, at, extra, axis=0)
    return [[(x0, y0), (x1, y1)] for x0, y0, x1, y1 in seg.tolist()]


def contour_lines(F, xs, ys, level=0.0):
    """Polylines, in data coordinates, where a sampled field crosses a given level.

    The field ``F[i, j]`` is sampled with ``i`` along ``ys`` and ``j`` along ``xs``; marching squares finds the
    crossing segments of ``level`` cell by cell and joins them into curves."""
    F = np.asarray(F, float) - level
    # a sample exactly on the level would make crossings at both its edges meet in one point: nudge it off
    F = np.where(F == 0, 1e-12, F)
    segs = _cell_segments(F, np.asarray(xs, float), np.asarray(ys, float))
    # a crossing at a sample point gives zero-length pieces in the cells around it: drop them
    segs = [sg for sg in segs if abs(sg[0][0] - sg[1][0]) + abs(sg[0][1] - sg[1][1]) > 1e-9]
    # join segments that share end points into polylines
    key = lambda p: (round(p[0], 9), round(p[1], 9))  # noqa: E731
    ends: dict = {}
    for k, (p, q) in enumerate(segs):
        ends.setdefault(key(p), []).append((k, 0))
        ends.setdefault(key(q), []).append((k, 1))
    used, lines = [False] * len(segs), []
    for k in range(len(segs)):
        if used[k]:
            continue
        used[k] = True
        line = list(segs[k])
        for grow_front in (False, True):
            while True:
                tip = line[0] if grow_front else line[-1]
                nxt = next(((m, e) for m, e in ends.get(key(tip), []) if not used[m]), None)
                if nxt is None:
                    break
                m, e = nxt
                used[m] = True
                other = segs[m][1 - e]
                if grow_front:
                    line.insert(0, other)
                else:
                    line.append(other)
        lines.append(np.array(line))
    return lines


def implicit(P, f, level=0.0, col=_draw.INK, w=1.2, n=160, dash=None):
    """Draws the level curve of a function of two variables in plot ``P``.

    The curve is $f(x, y) = c$ with $c$ given by ``level``; ``f`` takes numpy arrays and is sampled on an
    $n \\times n$ grid over the window."""
    xs = np.linspace(P.xa, P.xb, n)
    ys = np.linspace(P.ya, P.yb, n)
    X, Y = np.meshgrid(xs, ys)
    with np.errstate(all="ignore"):
        F = f(X, Y)
    lines = contour_lines(F, xs, ys, level)
    return _draw.multi([P.P(L[:, 0], L[:, 1]) for L in lines if len(L) > 1], stroke=col, width=w, dash=dash)
