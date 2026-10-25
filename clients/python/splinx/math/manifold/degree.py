"""The degree of a map of the circle and the signed count of preimages: a bump form ω near q downstairs, its
pullback f*ω upstairs as bumps at the preimages, in ``pos`` where f preserves orientation and ``neg`` where it
reverses it; ∫ f*ω = deg f · ∫ ω.

    f = lambda th: 3 * th                          # angles → angles (a lift of the circle map)
    mf.circle_degree(f)                            # 3
    mf.preimages(f, q)                             # [(θ, sign of f′(θ)), …]
    sp = mf.SignedPreimages(cx, cy, r, f, q=1.0); sx.add(sp); sx.play(sp.pull(1)); sx.play(sp.move(2.5))
"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T
from .bump import standard_bump

__all__ = ["circle_degree", "preimages", "SignedPreimages"]


def circle_degree(f, n: int = 4000) -> int:
    """(f(2π) − f(0)) / 2π for a lift f of a circle map (angles → angles, continuous), rounded."""
    return int(round((float(np.asarray(f(2 * np.pi))) - float(np.asarray(f(0.0)))) / (2 * np.pi)))


def preimages(f, q: float, n: int = 6000):
    """The angles θ ∈ [0, 2π) with f(θ) ≡ q (mod 2π), each with the sign of f′(θ)."""
    th = np.linspace(0, 2 * np.pi, n + 1)
    y = np.asarray(f(th), float) - q
    k = np.floor(y / (2 * np.pi))
    out = []
    for i in np.flatnonzero(k[1:] != k[:-1]):
        a, b = th[i], th[i + 1]
        level = 2 * np.pi * max(k[i], k[i + 1])
        ya, yb = y[i] - level, y[i + 1] - level
        t = a + (b - a) * ya / (ya - yb) if ya != yb else a
        out.append((float(t % (2 * np.pi)), 1 if yb > ya else -1))
    return out


class SignedPreimages:
    """Two circles of radius ``r``: the target (centre (cx, cy + gap/2)) carrying a bump 1-form ω of half-width
    ``width`` at q (a Value; ``move``), drawn as a band of height ∝ ω around the circle, and the source (centre
    (cx, cy − gap/2)) carrying f*ω: a band of height ∝ ω(f(θ))·|f′(θ)| at each preimage, ``pos`` where f′ > 0 and
    ``neg`` where f′ < 0. ``amount`` (a Value; ``pull``) grows the upstairs bands. ``signed_integral()`` = ∫ f*ω and
    ``integral()`` = ∫ ω."""

    def __init__(self, cx, cy, r, f, q: float = 0.8, width: float = 0.35, gap: float | None = None, h: float = 26.0,
                 n: int = 1440, horizontal: bool = False):
        self.cx, self.cy, self.r, self.f = float(cx), float(cy), float(r), f
        self.gap = float(gap if gap is not None else 2.6 * r)
        self.width, self.h, self.n, self.horizontal = float(width), float(h), int(n), horizontal
        self.q = Value(float(q))
        self.amount = Value(0.0)
        self.th = np.linspace(0, 2 * np.pi, n + 1)
        self.fth = np.asarray(f(self.th), float)
        self.df = np.gradient(self.fth, self.th)
        self.__name__ = "SignedPreimages"

    def move(self, q: float, ease=None) -> Animation:
        return self.q.to(float(q), ease)

    def pull(self, to: float = 1.0, ease=None) -> Animation:
        return self.amount.to(float(to), ease)

    def omega(self, th, q=None):
        q = float(self.q()) if q is None else q
        d = np.angle(np.exp(1j * (np.asarray(th) - q)))
        return standard_bump(d / self.width)

    def integral(self) -> float:
        return float(_trap(self.omega(self.th), self.th))

    def signed_integral(self) -> float:
        return float(_trap(self.omega(self.fth) * self.df, self.th))

    def centres(self):
        if self.horizontal:
            return (self.cx - self.gap / 2, self.cy), (self.cx + self.gap / 2, self.cy)
        return (self.cx, self.cy - self.gap / 2), (self.cx, self.cy + self.gap / 2)

    def _ring(self, c, base, height, th):
        x0, y0 = c
        outer = np.c_[x0 + (base + height) * np.cos(th), y0 - (base + height) * np.sin(th)]
        inner = np.c_[x0 + base * np.cos(th), y0 - base * np.sin(th)][::-1]
        return np.r_[outer, inner]

    def __call__(self):
        t = T()
        up, down = self.centres()
        for c in (up, down):
            _draw.circle(c[0], c[1], self.r, fill=None, stroke=t.ink, width=1.2)
        # downstairs: ω
        w = self.omega(self.th)
        sel = w > 1e-3
        for run in _runs(sel):
            _draw.poly(self._ring(down, self.r, self.h * w[run], self.th[run]), True, fill=t.pos, stroke=None, opacity=70)
        q = float(self.q())
        _draw.dot(down[0] + self.r * np.cos(q), down[1] - self.r * np.sin(q), 2.6, t.ink)
        # upstairs: f*ω
        a = float(self.amount())
        if a > 0:
            pw = self.omega(self.fth) * np.abs(self.df) / max(np.abs(self.df).max(), 1e-12) * 1.6
            sel = pw > 1e-3
            for run in _runs(sel):
                col = t.pos if self.df[run].mean() >= 0 else t.neg
                _draw.poly(self._ring(up, self.r, self.h * a * pw[run], self.th[run]), True, fill=col, stroke=None,
                           opacity=70)
            for th, sg in preimages(self.f, q):
                _draw.dot(up[0] + self.r * np.cos(th), up[1] - self.r * np.sin(th), 2.4, t.pos if sg > 0 else t.neg)


def _runs(mask):
    idx = np.flatnonzero(mask)
    if len(idx) < 2:
        return []
    return [r for r in np.split(idx, np.flatnonzero(np.diff(idx) > 1) + 1) if len(r) > 1]


def _trap(y, x):
    y, x = np.asarray(y, float), np.asarray(x, float)
    return float(np.sum(0.5 * (y[1:] + y[:-1]) * np.diff(x)))
