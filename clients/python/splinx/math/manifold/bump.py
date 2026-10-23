"""Smooth bump functions and partitions of unity: the function e^(−1/t) that is flat at 0, the smooth step, radial
bumps, and partitions of unity subordinate to covers of an interval, the circle, the plane or the sphere.

    mf.flat_exp(t)                      # e^(−1/t) for t > 0, 0 for t ≤ 0: smooth, every derivative 0 at 0
    mf.smooth_step(t)                   # 0 for t ≤ 0, 1 for t ≥ 1, smooth in between
    mf.radial_bump(r, r0, r1)           # 1 on r ≤ r0, 0 on r ≥ r1
    pu = mf.PartitionOfUnity.circle(4, half_width=1.1)     # four arcs covering S¹ (angles in radians)
    pu = mf.PartitionOfUnity.sphere(centres, radius)       # geodesic caps on S²
    pu.weights(x)                       # (n, k): ρ_1 … ρ_k at the points, summing to 1
    pu.blend(x, colors)                 # (n, 3) RGB: Σ ρ_i · colour_i
    ring = mf.StackedBumps(cx, cy, r, pu, colors); sx.add(ring)
    sx.play(ring.rise(1)); sx.play(ring.normalise(1))      # raw bumps grow, then become ρ_i, stacked to a ring "1"
    b = mf.BumpBuild(P); sx.add(b); sx.play(b.to(1)); sx.play(b.to(2))   # e^(−1/t) → with its mirror → the step

A partition of unity is built from raw bumps ψ_i ≥ 0 (supported in the cover's sets, positive on smaller ones that
still cover) by ρ_i = ψ_i / Σ_j ψ_j.
"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["flat_exp", "smooth_step", "radial_bump", "standard_bump", "PartitionOfUnity", "StackedBumps",
           "BumpBuild"]


# ---------------------------------------------------------------- the functions
def flat_exp(t):
    """e^(−1/t) for t > 0 and 0 for t ≤ 0: C^∞ on R, with every derivative 0 at t = 0."""
    t = np.asarray(t, float)
    with np.errstate(divide="ignore", over="ignore", invalid="ignore"):
        return np.where(t > 0, np.exp(-1.0 / np.where(t > 0, t, 1.0)), 0.0)


def smooth_step(t):
    """f(t) / (f(t) + f(1 − t)) with f = :func:`flat_exp`: 0 for t ≤ 0, 1 for t ≥ 1, smooth and increasing."""
    a, b = flat_exp(t), flat_exp(1.0 - np.asarray(t, float))
    return a / (a + b)


def radial_bump(r, r0: float, r1: float):
    """A smooth function of the radius: 1 for r ≤ r0, 0 for r ≥ r1 (0 < r0 < r1)."""
    return smooth_step((r1 - np.asarray(r, float)) / (r1 - r0))


def standard_bump(s):
    """exp(1 − 1/(1 − s²)) for |s| < 1, 0 otherwise: the classic bump, 1 at s = 0, support [−1, 1]."""
    s = np.asarray(s, float)
    q = 1.0 - s * s
    with np.errstate(divide="ignore", over="ignore", invalid="ignore"):
        return np.where(q > 0, np.exp(1.0 - 1.0 / np.where(q > 0, q, 1.0)), 0.0)


# ---------------------------------------------------------------- partitions of unity
class PartitionOfUnity:
    """Raw bumps ψ_1 … ψ_k (``raw(x) → (n, k)``, each ≥ 0, ψ_i supported in the cover's i-th set) and the partition
    ρ_i = ψ_i / Σψ_j. Points where every ψ vanishes are not covered: there :meth:`weights` gives NaN.

    Constructors: :meth:`interval` (centres and half-widths on R), :meth:`circle` (k equal arcs of S¹ or given
    centres, angles in radians), :meth:`plane` (discs), :meth:`sphere` (geodesic caps; points (n, 3)). ``supports``
    holds each set's (centre, radius) in its own units."""

    def __init__(self, raw, k: int, supports=None, kind: str = "custom"):
        self._raw, self.k, self.supports, self.kind = raw, int(k), supports or [], kind

    def raw(self, x) -> np.ndarray:
        return np.asarray(self._raw(x), float)

    def total(self, x) -> np.ndarray:
        return self.raw(x).sum(-1)

    def weights(self, x) -> np.ndarray:
        R = self.raw(x)
        s = R.sum(-1, keepdims=True)
        with np.errstate(invalid="ignore", divide="ignore"):
            return np.where(s > 0, R / np.where(s > 0, s, 1.0), np.nan)

    def blend(self, x, colors) -> np.ndarray:
        """(n, 3) RGB 0–255: the colours mixed by the weights (uncovered points black)."""
        from ...anim.morphs import _rgb
        C = np.array([_rgb(c) for c in colors], float)[: self.k]
        C = C * (255.0 if C.max() <= 1.0 else 1.0)
        Wt = np.nan_to_num(self.weights(x))
        return Wt @ C

    # -- covers
    @classmethod
    def interval(cls, centres, half_widths):
        c = np.asarray(centres, float)
        w = np.broadcast_to(np.asarray(half_widths, float), c.shape).copy()

        def raw(x):
            x = np.asarray(x, float)[..., None]
            return standard_bump((x - c) / w)
        return cls(raw, len(c), list(zip(c, w)), "interval")

    @classmethod
    def circle(cls, k: int = 4, half_width: float | None = None, centres=None, offset: float = 0.0):
        """k arcs of S¹ (angle units, radians), centred evenly from ``offset`` or at ``centres``; half-width
        default 0.75 · 2π/k (neighbours overlap)."""
        c = np.asarray(centres, float) if centres is not None else offset + 2 * np.pi * np.arange(k) / k
        w = float(half_width if half_width is not None else 0.75 * 2 * np.pi / len(c))

        def raw(th):
            th = np.asarray(th, float)[..., None]
            d = np.angle(np.exp(1j * (th - c)))
            return standard_bump(d / w)
        return cls(raw, len(c), [(float(a), w) for a in c], "circle")

    @classmethod
    def plane(cls, centres, radii):
        c = np.asarray(centres, float).reshape(-1, 2)
        r = np.broadcast_to(np.asarray(radii, float), (len(c),)).copy()

        def raw(x):
            x = np.asarray(x, float)
            d = np.linalg.norm(x[..., None, :] - c, axis=-1)
            return standard_bump(d / r)
        return cls(raw, len(c), [(tuple(a), b) for a, b in zip(c, r)], "plane")

    @classmethod
    def sphere(cls, centres, radius):
        """Geodesic caps of S² of angular ``radius`` (radians, one or one per cap) about unit ``centres`` (k, 3)."""
        c = np.asarray(centres, float).reshape(-1, 3)
        c = c / np.linalg.norm(c, axis=1, keepdims=True)
        r = np.broadcast_to(np.asarray(radius, float), (len(c),)).copy()

        def raw(p):
            p = np.asarray(p, float)
            a = np.arccos(np.clip(p @ c.T, -1.0, 1.0))
            return standard_bump(a / r)
        return cls(raw, len(c), [(tuple(a), b) for a, b in zip(c, r)], "sphere")

    @staticmethod
    def tetrahedral(turn: float = 0.5) -> np.ndarray:
        """Four unit centres at the vertices of a regular tetrahedron (turned about z by ``turn``): caps of radius
        > arccos(−1/3)/2 ≈ 54.7° … any radius > 70.53° covers S²."""
        C = np.array([[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]], float) / np.sqrt(3)
        c, s = np.cos(turn), np.sin(turn)
        return C @ np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]]).T


class StackedBumps:
    """A partition of unity on the circle (``pu`` from :meth:`PartitionOfUnity.circle`) drawn around the circle of
    radius ``r`` at (cx, cy) pt: band i stacked outwards from the circle with thickness ``h`` · (its weight), in
    ``colors[i]``. ``amp`` (a Value, ``rise``) scales the raw bumps from 0; ``norm`` (a Value, ``normalise``) goes
    from the raw bumps (scaled to peak 1) to the partition ρ_i, whose stack is the full ring of thickness h — the
    dashed outer circle marks Σ = 1. ``arcs``: each set U_i as a thin arc outside, in its colour."""

    def __init__(self, cx, cy, r, pu, colors=None, h: float | None = None, n: int = 360, arcs: bool = True,
                 base: bool = True, opacity: float = 85, gap: float = 6.0):
        if pu.kind != "circle":
            raise ValueError("StackedBumps: give a PartitionOfUnity.circle")
        self.cx, self.cy, self.r, self.pu = float(cx), float(cy), float(r), pu
        self.h = float(h if h is not None else 0.35 * r)
        t = T()
        self.colors = colors or [t.sky, t.violet, t.lilac, t.deep, t.soft][: pu.k]
        self.amp, self.norm = Value(0.0), Value(0.0)
        self.th = np.linspace(0, 2 * np.pi, n + 1)
        R = pu.raw(self.th)
        self._raw = R / max(R.max(), 1e-12)
        self._rho = np.nan_to_num(pu.weights(self.th))
        self.arcs, self.base, self.opacity, self.gap = arcs, base, opacity, gap
        self.__name__ = "StackedBumps"

    def rise(self, to: float = 1.0, ease=None) -> Animation:
        return self.amp.to(float(to), ease)

    def normalise(self, to: float = 1.0, ease=None) -> Animation:
        return self.norm.to(float(to), ease)

    def values(self) -> np.ndarray:
        """(n + 1, k) band thicknesses (as fractions of h) now."""
        s = float(self.norm())
        return float(self.amp()) * ((1 - s) * self._raw + s * self._rho)

    def _pt(self, rad, th):
        return np.c_[self.cx + rad * np.cos(th), self.cy - rad * np.sin(th)]

    def __call__(self):
        t = T()
        V = self.values()
        cum = np.cumsum(V, 1)
        lo = np.c_[np.zeros(len(V)), cum[:, :-1]]
        th = self.th
        for i in range(self.pu.k):
            if V[:, i].max() <= 1e-4:
                continue
            outer = self._pt(self.r + self.h * cum[:, i], th)
            inner = self._pt(self.r + self.h * lo[:, i], th)[::-1]
            _draw.poly(np.r_[outer, inner], True, fill=self.colors[i], stroke=None, opacity=self.opacity)
        if self.base:
            _draw.poly(self._pt(np.full_like(th, self.r), th), True, fill=None, stroke=t.ink, width=1.0)
            if float(self.norm()) > 0:
                _draw.poly(self._pt(np.full_like(th, self.r + self.h), th), True, fill=None, stroke=t.ink,
                           width=0.6, dash=[2.5, 2.5], opacity=100 * float(self.norm()))
        if self.arcs:
            for i, (c, w) in enumerate(self.pu.supports):
                s = np.linspace(c - w, c + w, 80)
                rr = self.r + self.h + self.gap * (1.6 + 0.9 * (i % 2))
                _draw.polyline(self._pt(np.full_like(s, rr), s), stroke=self.colors[i], width=1.4)


class BumpBuild:
    """The construction of the smooth step in the plot ``P`` (t on the x axis), as a drawing function driven by
    ``stage`` (a Value; ``b.to(s)``): 0 → 1 draws f(t) = e^(−1/t) from left to right; 1 → 2 brings in its mirror
    f(1 − t) (dashed); 2 → 3 morphs f into the step g = f / (f(t) + f(1 − t)). Colours: f ``pos``, mirror
    ``soft``, step ``ink``."""

    def __init__(self, P, n: int = 400, width: float = 1.6):
        self.P = P
        self.stage = Value(0.0)
        self.t = np.linspace(P.xa, P.xb, n)
        self.f = flat_exp(self.t)
        self.m = flat_exp(1.0 - self.t)
        self.g = smooth_step(self.t)
        self.width = width
        self.__name__ = "BumpBuild"

    def to(self, s: float, ease=None) -> Animation:
        return self.stage.to(float(s), ease)

    def __call__(self):
        t = T()
        P, s = self.P, float(self.stage())
        if s <= 0:
            return
        k = max(2, int(len(self.t) * min(s, 1.0)))
        if s < 2:
            _draw.polyline(P.P(self.t[:k], self.f[:k]), stroke=t.pos, width=self.width)
        if 1 < s < 3:
            a = min(1.0, s - 1) if s < 2 else max(0.0, 3 - s)
            _draw.polyline(P.P(self.t, self.m), stroke=t.soft, width=self.width * 0.8, dash=[4, 3], opacity=100 * a)
        if s >= 2:
            u = min(1.0, s - 2)
            y = (1 - u) * self.f + u * self.g
            _draw.polyline(P.P(self.t, y), stroke=t.ink if u > 0.5 else t.pos, width=self.width)
