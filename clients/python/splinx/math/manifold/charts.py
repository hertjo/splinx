r"""Charts, atlases and transition maps, with chart windows that move a point and a small cell in step.

A manifold is described by charts that map pieces of it to the plane, and by the transition maps between
overlapping charts. This module provides the stereographic charts of the sphere and angle charts of the circle,
collects charts into an atlas with its transition maps and their Jacobian determinants, and draws two chart
windows side by side so that a lecture can show one point and its cell seen in both. The bars of
:class:`IntegralBars` add chart-local integrals, as in the definition of an integral with a partition of unity
from :mod:`splinx.math.manifold.bump`.

    N, S = mf.stereographic(+1), mf.stereographic(-1, flip=True)   # from the north / south pole; flip=True composes
                                                                   # with a reflection so the atlas is oriented
    A = mf.Atlas([N, S]); A.transition(0, 1)(x, y); A.det(0, 1, x, y)   # the transition map and its Jacobian
    cp = mf.ChartPair(PA, PB, A, 0, 1, point=(0.8, 0.3)); sx.add(cp)
    sx.play(cp.move((1.6, -0.4)))                                  # the point and its cell travel in both charts
    mf.chart_grid_3d(S3, N, radius=2, step=0.5)                    # a chart's coordinate grid on a Scene3D sphere
    bars = mf.IntegralBars(x, y, w, h, values, colors); sx.play(bars.fill(len(values))); sx.play(bars.stack(1))

Charts map points of the manifold (arrays $(\dots, 3)$ for the sphere, angles for the circle) to coordinates
$(\dots, 2)$ and back; ``contains`` says which points lie in the chart's domain. The transition from chart $a$ to
chart $b$ is $\varphi_b \circ \varphi_a^{-1}$."""
from __future__ import annotations

from dataclasses import dataclass, field

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..sampling import clip_polyline
from ..theme import T
from .forms import jacobian_det

__all__ = ["Chart", "Atlas", "stereographic", "angle_chart", "ChartPair", "chart_grid_3d", "IntegralBars"]


@dataclass
class Chart:
    r"""A chart of a manifold, holding the coordinate map, its inverse and a domain test.

    ``phi`` maps manifold points to coordinates $(\dots, 2)$, ``inv`` maps coordinates back to points, and
    ``contains`` maps points to booleans. A chart also carries a ``name``, a ``color`` (None: the theme's) and a
    ``meta`` dictionary."""

    phi: object
    inv: object
    contains: object
    name: str = "φ"
    color: str | None = None
    meta: dict = field(default_factory=dict)


def stereographic(pole: int = 1, flip: bool = False, name: str | None = None, color: str | None = None,
                  margin: float = 1e-9) -> Chart:
    r"""The stereographic chart of the sphere from the north or the south pole onto the equatorial plane.

    ``pole`` is $+1$ for the north pole and $-1$ for the south pole; with $s = \pm 1$ the chart is

    $$\varphi(p) = \frac{(p_1, p_2)}{1 - s\, p_3},$$

    defined on $S^2$ minus that pole. With ``flip`` the chart is composed with $(x, y) \mapsto (x, -y)$, which makes the
    north and south charts an oriented atlas; on their own, their transition $x \mapsto x / \lvert x \rvert^2$ reverses
    orientation."""
    s = 1.0 if pole > 0 else -1.0
    fy = -1.0 if flip else 1.0

    def phi(p):
        p = np.asarray(p, float)
        with np.errstate(divide="ignore", invalid="ignore"):
            d = 1.0 - s * p[..., 2]
            return np.stack([p[..., 0] / d, fy * p[..., 1] / d], -1)

    def inv(x):
        x = np.asarray(x, float)
        a, b = x[..., 0], fy * x[..., 1]
        q = a * a + b * b
        return np.stack([2 * a, 2 * b, s * (q - 1)], -1) / (q + 1)[..., None]

    def contains(p):
        return s * np.asarray(p, float)[..., 2] < 1.0 - margin

    return Chart(phi, inv, contains, name or ("φ_N" if s > 0 else "φ_S"), color, {"pole": s, "flip": flip})


def angle_chart(centre: float, half_width: float, name: str | None = None, color: str | None = None) -> Chart:
    r"""An angle chart of the circle on an open arc about a given centre.

    Points are angles $\theta$ in radians. The coordinates are $(\theta - c, 0)$ with the difference wrapped into
    $(-\pi, \pi]$, where $c$ is ``centre``; the domain is the open arc of half-width ``half_width`` about $c$."""
    c, w = float(centre), float(half_width)

    def phi(th):
        d = np.angle(np.exp(1j * (np.asarray(th, float) - c)))
        return np.stack([d, 0 * d], -1)

    def inv(x):
        return c + np.asarray(x, float)[..., 0]

    def contains(th):
        return np.abs(np.angle(np.exp(1j * (np.asarray(th, float) - c)))) < w

    return Chart(phi, inv, contains, name or "θ", color, {"centre": c, "half_width": w})


class Atlas:
    r"""A collection of charts of one manifold, with their transition maps and Jacobian determinants.

    ``transition(a, b)`` is $\varphi_b \circ \varphi_a^{-1}$ as a map $(x, y) \mapsto (u, v)$, NaN outside the overlap;
    ``det(a, b, X, Y)`` is its Jacobian determinant; ``overlap(a, b, x)`` says which coordinates of chart $a$ lie in
    the domain of chart $b$."""

    def __init__(self, charts):
        self.charts = list(charts)

    def __len__(self):
        return len(self.charts)

    def __getitem__(self, i):
        return self.charts[i]

    def transition(self, a: int, b: int):
        A, B = self.charts[a], self.charts[b]

        def F(x, y):
            xy = np.stack(np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float)), -1)
            p = A.inv(xy)
            uv = B.phi(p)
            bad = ~B.contains(p)
            u, v = uv[..., 0], uv[..., 1]
            return np.where(bad, np.nan, u), np.where(bad, np.nan, v)
        return F

    def det(self, a: int, b: int, X, Y) -> np.ndarray:
        return jacobian_det(self.transition(a, b), X, Y)

    def overlap(self, a: int, b: int, x) -> np.ndarray:
        return self.charts[b].contains(self.charts[a].inv(np.asarray(x, float)))


def _grid_lines(radius, step, n):
    ks = np.arange(-np.floor(radius / step), np.floor(radius / step) + 1) * step
    s = np.linspace(-radius, radius, n)
    out = []
    for k in ks:
        for a, b in ((np.full_like(s, k), s), (s, np.full_like(s, k))):
            ok = a * a + b * b <= radius * radius + 1e-12
            if ok.sum() > 1:
                out.append(np.c_[a[ok], b[ok]])
    return out


def _runs(mask):
    idx = np.flatnonzero(mask)
    if len(idx) < 2:
        return []
    return [r for r in np.split(idx, np.flatnonzero(np.diff(idx) > 1) + 1) if len(r) > 1]


class ChartPair:
    r"""A drawing function with two chart windows that show one point and its cell in both charts at once.

    The windows are the plots ``PA`` and ``PB`` for the charts ``a`` and ``b`` of ``atlas``. Each shows its own
    coordinate grid, straight and in its chart's colour, on the disc of ``radius``, and the other chart's grid bent
    into it by the transition map, in the other colour; the overlap is tinted.

    A point (``point``, a Value in the coordinates of chart $a$; animated by :meth:`move`) with a small square cell of
    side ``cell`` around it is drawn in the first window, filled ``pos`` as a positively oriented square. Its image
    under $\varphi_b \circ \varphi_a^{-1}$ is drawn in the second window, filled by the sign of the transition's
    Jacobian determinant (``pos`` or ``neg``). ``cp.det()`` gives that determinant now."""

    def __init__(self, PA, PB, atlas: Atlas, a: int = 0, b: int = 1, point=(0.8, 0.3), cell: float = 0.3,
                 radius: float = 2.0, step: float = 0.5, n: int = 400, width: float = 0.6, colors=None,
                 tint: float = 9, grids: bool = True):
        self.PA, self.PB, self.atlas, self.a, self.b = PA, PB, atlas, int(a), int(b)
        self.point = Value(np.asarray(point, float))
        self.cell, self.radius, self.step, self.n, self.width = float(cell), float(radius), float(step), int(n), width
        t = T()
        self.colors = colors or [atlas[a].color or t.pos, atlas[b].color or t.neg]
        self.tint, self.grids = tint, grids
        self._lines = _grid_lines(self.radius, self.step, self.n)
        self._bent = {}
        for src, dst in ((self.b, self.a), (self.a, self.b)):
            F = atlas.transition(src, dst)
            runs = []
            for L in self._lines:
                u, v = F(L[:, 0], L[:, 1])
                ok = np.isfinite(u) & np.isfinite(v) & (u * u + v * v <= self.radius ** 2)
                for r in _runs(ok):
                    runs.append(np.c_[u[r], v[r]])
            self._bent[dst] = runs
        self.__name__ = "ChartPair"

    def move(self, to, ease=None) -> Animation:
        return self.point.to(np.asarray(to, float), ease)

    def det(self) -> float:
        p = np.asarray(self.point(), float)
        return float(self.atlas.det(self.a, self.b, np.array([p[0]]), np.array([p[1]]))[0])

    def _window(self, P, own, other, which):
        t = T()
        th = np.linspace(0, 2 * np.pi, 200)
        disc = P.P(self.radius * np.cos(th), self.radius * np.sin(th))
        _draw.poly(disc, True, fill=own, stroke=None, opacity=self.tint * 0.6)
        if self.grids:
            box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
            _draw.multi([P.P(L[:, 0], L[:, 1]) for L in self._lines], stroke=own, width=self.width, fill=None)
            bent = []
            for R in self._bent[which]:
                bent += clip_polyline(P.P(R[:, 0], R[:, 1]), box)
            if bent:
                _draw.multi(bent, stroke=other, width=self.width, fill=None, opacity=85)
        _draw.poly(disc, True, fill=None, stroke=t.ink, width=0.8)

    def __call__(self):
        PA, PB = self.PA, self.PB
        ca, cb = self.colors
        self._window(PA, ca, cb, self.a)
        self._window(PB, cb, ca, self.b)
        p = np.asarray(self.point(), float)
        h = self.cell / 2
        u = np.linspace(-h, h, 12)
        sq = np.r_[np.c_[u, -h + 0 * u], np.c_[h + 0 * u, u], np.c_[u[::-1], h + 0 * u], np.c_[-h + 0 * u, u[::-1]]]
        sq = sq + p
        col = T().pos if self.det() >= 0 else T().neg
        _draw.poly(PA.P(sq[:, 0], sq[:, 1]), True, fill=T().pos, stroke=T().ink, width=0.9, opacity=None)
        _draw.dot(float(PA.X(p[0])), float(PA.Y(p[1])), 2.4, T().ink)
        F = self.atlas.transition(self.a, self.b)
        U, V = F(sq[:, 0], sq[:, 1])
        if np.all(np.isfinite(U)) and np.all(np.isfinite(V)):
            _draw.poly(PB.P(U, V), True, fill=col, stroke=T().ink, width=0.9)
            q = F(np.array([p[0]]), np.array([p[1]]))
            _draw.dot(float(PB.X(q[0][0])), float(PB.Y(q[1][0])), 2.4, T().ink)


def chart_grid_3d(S, chart: Chart, radius: float = 2.0, step: float = 0.5, color: str | None = None,
                  width: float = 0.7, n: int = 240, hidden: bool = True):
    """Draw a chart's coordinate grid on the manifold in a 3D scene.

    The grid covers the disc of ``radius`` in chart coordinates, with lines every ``step``, and every line is mapped by
    ``chart.inv`` into the Scene3D ``S``. Call it after the surface is placed, so that hidden parts are cut."""
    curves = []
    for L in _grid_lines(radius, step, n):
        p = chart.inv(L)
        curves.append((p[:, 0], p[:, 1], p[:, 2]))
    S.lines(curves, color or chart.color or T().pos, w=width, hidden=hidden)


class IntegralBars:
    """A drawing function that shows chart-local integrals as bars and stacks them into their sum.

    The bars sit in the box (``x``, ``y``, ``w``, ``h``) pt. Bar $i$ (``values[i]``, in ``colors[i]``) fills while
    ``progress`` (a Value; ``fill(to)``) runs from $i$ to $i + 1$; ``merge`` (a Value; ``stack(1)``) slides the bars
    into one stacked column on the right whose height is the total of the values. ``vmax`` is the value of a
    full-height bar (default: the sum of the absolute values). Negative values hang below the baseline."""

    def __init__(self, x, y, w, h, values, colors=None, vmax: float | None = None, gap: float = 0.35,
                 labels=None, size: float = 9.0, total_label: str | None = None):
        self.x, self.y, self.w, self.h = float(x), float(y), float(w), float(h)
        self.values = np.asarray(values, float)
        k = len(self.values)
        t = T()
        self.colors = colors or [[t.sky, t.violet, t.lilac, t.deep, t.soft][i % 5] for i in range(k)]
        self.vmax = float(vmax or max(np.abs(self.values).sum(), 1e-12))
        self.progress, self.merge = Value(0.0), Value(0.0)
        self.gap, self.labels, self.size, self.total_label = gap, labels, size, total_label
        self.__name__ = "IntegralBars"

    def fill(self, to: float | None = None, ease=None) -> Animation:
        return self.progress.to(float(len(self.values) if to is None else to), ease)

    def stack(self, to: float = 1.0, ease=None) -> Animation:
        return self.merge.to(float(to), ease)

    def total(self) -> float:
        return float(self.values.sum())

    def __call__(self):
        t = T()
        k = len(self.values)
        slot = self.w / (k + 1.5)
        bw = slot * (1 - self.gap)
        base = self.y + self.h
        m = float(self.merge())
        pr = float(self.progress())
        sx_ = self.x + self.w - bw
        _draw.line(self.x, base, self.x + self.w, base, stroke=t.soft, width=0.6)
        cum = 0.0
        for i, v in enumerate(self.values):
            f = float(np.clip(pr - i, 0, 1))
            if f <= 0:
                continue
            hh = v * f / self.vmax * self.h
            x0 = self.x + i * slot
            y0 = base - hh
            ys = base - (cum + v * f) / self.vmax * self.h
            xx = (1 - m) * x0 + m * sx_
            yy = (1 - m) * y0 + m * ys
            _draw.rect(xx, min(yy, yy + hh), bw, abs(hh), fill=self.colors[i], stroke=None)
            if self.labels and m < 0.5:
                _draw.tex(self.labels[i], x0 + bw / 2, base + self.size + 3, self.size, t.ink, "center")
            cum += v * f
        if self.total_label and m > 0.5:
            _draw.tex(self.total_label, sx_ + bw / 2, base + self.size + 3, self.size, t.ink, "center")
