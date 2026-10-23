"""Charts, atlases and transition maps: stereographic charts of the sphere, angle charts of the circle, a pair of
chart windows moving a point and a small cell in step, and bars that add chart-local integrals.

    N, S = mf.stereographic(+1), mf.stereographic(-1, flip=True)   # from the north / south pole; flip=True composes
                                                                   # with a reflection so the atlas is oriented
    A = mf.Atlas([N, S]); A.transition(0, 1)(x, y); A.det(0, 1, x, y)   # φ_S∘φ_N⁻¹ and its Jacobian determinant
    cp = mf.ChartPair(PA, PB, A, 0, 1, point=(0.8, 0.3)); sx.add(cp)
    sx.play(cp.move((1.6, -0.4)))                                  # the point and its cell travel in both charts
    mf.chart_grid_3d(S3, N, radius=2, step=0.5)                    # a chart's coordinate grid on a Scene3D sphere
    bars = mf.IntegralBars(x, y, w, h, values, colors); sx.play(bars.fill(len(values))); sx.play(bars.stack(1))

Charts map points of the manifold (arrays (…, 3) for the sphere, angles for the circle) to coordinates (…, 2) and
back; ``contains`` says which points lie in the chart's domain.
"""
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
    """A chart: ``phi`` (manifold points → coordinates (…, 2)), ``inv`` (coordinates → points), ``contains``
    (points → bool), a ``name`` and a ``color`` (None: the theme's)."""

    phi: object
    inv: object
    contains: object
    name: str = "φ"
    color: str | None = None
    meta: dict = field(default_factory=dict)


def stereographic(pole: int = 1, flip: bool = False, name: str | None = None, color: str | None = None,
                  margin: float = 1e-9) -> Chart:
    """The stereographic chart of S² from the north (``pole`` = +1) or south (−1) pole onto the plane z = 0:
    x = (p₁, p₂) / (1 − pole·p₃). Its domain is the sphere minus that pole. ``flip``: compose with (x, y) ↦ (x, −y),
    which makes the north and south charts an oriented atlas (alone, their transition x/|x|² reverses
    orientation)."""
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
    """An angle chart of the circle: points are angles θ (radians); coordinates (θ − centre wrapped into
    (−π, π], 0); the domain is the open arc of half-width ``half_width`` about ``centre``."""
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
    """Charts of one manifold. ``transition(a, b)`` is φ_b∘φ_a⁻¹ as a map (x, y) → (u, v) (NaN outside the
    overlap); ``det(a, b, X, Y)`` its Jacobian determinant; ``overlap(a, b, x)`` which coordinates of chart a lie
    in chart b's domain."""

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
    """Two chart windows (plots ``PA``, ``PB``) of the charts ``a`` and ``b`` of ``atlas``, as a drawing function:
    each shows its own coordinate grid (straight, in its chart's colour) on the disc of ``radius`` and the other
    chart's grid bent into it by the transition map (in the other colour), the overlap tinted. A point (``point``,
    a Value in chart-a coordinates; ``move``) with a small square cell of side ``cell`` around it is drawn in A,
    filled ``pos`` (a positively oriented square), and its image under φ_b∘φ_a⁻¹ in B, filled by the sign of the
    transition's Jacobian (``pos`` / ``neg``).
    ``cp.det()``: that determinant now."""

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
    """A chart's coordinate grid on the disc of ``radius`` drawn on the manifold in the Scene3D ``S`` (call after
    the surface is placed, so hidden parts are cut): every line mapped by ``chart.inv``."""
    curves = []
    for L in _grid_lines(radius, step, n):
        p = chart.inv(L)
        curves.append((p[:, 0], p[:, 1], p[:, 2]))
    S.lines(curves, color or chart.color or T().pos, w=width, hidden=hidden)


class IntegralBars:
    """Chart-local integrals as bars in the box (x, y, w, h) pt: bar i (``values[i]``, in ``colors[i]``) fills
    while ``progress`` (a Value; ``fill(to)``) runs from i to i + 1; ``merge`` (a Value; ``stack(1)``) slides the
    bars into one stacked column on the right whose height is the sum. ``vmax``: the value of a full-height bar
    (default: the sum). Negative values hang below the baseline."""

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
