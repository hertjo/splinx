"""Number lines, polar grids and implicit curves.

    L = sx.NumberLine(30, 80, 240, (-3, 3), step=1)       # ticks every 1, numbers under them
    sx.add(L, lambda: sx.circle(*L.n2p(x()), 4))          # a dot riding on it
    P.polar(rings=4, spokes=12)                           # a polar grid about P's data origin
    P.implicit(lambda x, y: x**2 + y**2 - 1)              # the curve f(x, y) = 0
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw

__all__ = ["NumberLine", "polar", "implicit", "contour_lines"]


class NumberLine:
    """A number line from ``a`` to ``b`` (``span=(a, b)``), drawn from (x0, y) ``length`` pt long, horizontal (or
    upwards with ``vertical=True``): ticks every ``step`` (``0``: none), numbers under them (``numbers``: True,
    False or a list of values; ``fmt`` turns a value into LaTeX), an arrow tip at the far end with ``tip=True``.
    Callable: ``sx.add(L)`` shows it; :meth:`n2p` maps a number to its point, :meth:`p2n` back."""

    def __init__(self, x0, y, length, span, step=1.0, numbers=True, tip=False, size=8.0, col=_draw.INK, w=1.0,
                 tick=4.0, vertical=False, fmt=None):
        self.x0, self.y, self.length = float(x0), float(y), float(length)
        self.a, self.b = map(float, span)
        self.step, self.numbers, self.tip, self.size, self.col, self.w = step, numbers, tip, size, col, w
        self.tick, self.vertical = tick, vertical
        self.fmt = fmt or (lambda v: f"${v:g}$")
        self.__name__ = "NumberLine"

    def _dir(self):
        return np.array([0.0, -1.0]) if self.vertical else np.array([1.0, 0.0])

    def n2p(self, v):
        """The point of number ``v`` (arrays too: points of shape (n, 2))."""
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


def polar(P, rings=4, spokes=12, rmax=None, col="#9AA0B5", w=0.6, labels=False, size=6.5, density=120):
    """A polar grid about the data origin of plot ``P``: ``rings`` circles out to ``rmax`` (default: the window's
    half-width), ``spokes`` rays; ``labels``: the angle of each ray in degrees (``"pi"``: in multiples of π)."""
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


def contour_lines(F, xs, ys, level=0.0):
    """Polylines (in data coordinates) where the sampled field ``F[i, j]`` (``i`` along ``ys``, ``j`` along
    ``xs``) crosses ``level``: marching squares, the segments joined into curves."""
    F = np.asarray(F, float) - level
    # a sample exactly on the level would make crossings at both its edges meet in one point: nudge it off
    F = np.where(F == 0, 1e-12, F)
    segs = []
    ny, nx = F.shape

    def cross(p, q, fp, fq):
        t = fp / (fp - fq) if fp != fq else 0.5
        return (p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]))
    for i in range(ny - 1):
        for j in range(nx - 1):
            c = [(xs[j], ys[i]), (xs[j + 1], ys[i]), (xs[j + 1], ys[i + 1]), (xs[j], ys[i + 1])]
            f = [F[i, j], F[i, j + 1], F[i + 1, j + 1], F[i + 1, j]]
            if not all(np.isfinite(f)):
                continue
            pts = [cross(c[k], c[(k + 1) % 4], f[k], f[(k + 1) % 4]) for k in range(4)
                   if (f[k] > 0) != (f[(k + 1) % 4] > 0)]
            if len(pts) == 2:
                segs.append(pts)
            elif len(pts) == 4:
                # a saddle: pair the crossings by the value at the cell's centre
                if (np.mean(f) > 0) == (f[0] > 0):
                    segs += [[pts[0], pts[3]], [pts[1], pts[2]]]
                else:
                    segs += [[pts[0], pts[1]], [pts[2], pts[3]]]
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
    """The curve ``f(x, y) = level`` in plot ``P`` (``f`` takes numpy arrays), sampled on an ``n`` × ``n`` grid
    over the window."""
    xs = np.linspace(P.xa, P.xb, n)
    ys = np.linspace(P.ya, P.yb, n)
    X, Y = np.meshgrid(xs, ys)
    with np.errstate(all="ignore"):
        F = f(X, Y)
    lines = contour_lines(F, xs, ys, level)
    return _draw.multi([P.P(L[:, 0], L[:, 1]) for L in lines if len(L) > 1], stroke=col, width=w, dash=dash)
