r"""Smooth bump functions and partitions of unity, with drawing functions that show how they are built.

This module holds the smooth functions that differential topology uses to glue local constructions together: the
exponential that is flat at the origin, the smooth step built from it, radial and standard bumps, and partitions of
unity subordinate to covers of an interval, the circle, the plane or the sphere. Use it to compute weights and
blended colours, or to animate the construction of a partition of unity on a slide. The charts in
:mod:`splinx.math.manifold.charts` and the integrals of :mod:`splinx.math.manifold.stokes` rest on the same idea of
splitting a global object into chart-sized pieces.

    mf.flat_exp(t)                      # zero on the left, flat at the origin to every order
    mf.smooth_step(t)                   # rises smoothly from 0 to 1 across the unit interval
    mf.radial_bump(r, r0, r1)           # 1 inside the inner radius, 0 outside the outer one
    pu = mf.PartitionOfUnity.circle(4, half_width=1.1)     # four arcs covering the circle (angles in radians)
    pu = mf.PartitionOfUnity.sphere(centres, radius)       # geodesic caps on the sphere
    pu.weights(x)                       # (n, k): the k weights at the points, summing to 1
    pu.blend(x, colors)                 # (n, 3) RGB: the colours mixed by the weights
    ring = mf.StackedBumps(cx, cy, r, pu, colors); sx.add(ring)
    sx.play(ring.rise(1)); sx.play(ring.normalise(1))      # raw bumps grow, then normalise and stack to a full ring
    b = mf.BumpBuild(P); sx.add(b); sx.play(b.to(1)); sx.play(b.to(2))   # the flat exponential, its mirror, the step

A partition of unity is built from raw bumps $\psi_i \ge 0$, each supported in one set of the cover and positive
on smaller sets that still cover, by normalising them:

$$\rho_i = \frac{\psi_i}{\sum_j \psi_j}.$$"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["flat_exp", "smooth_step", "radial_bump", "standard_bump", "PartitionOfUnity", "StackedBumps",
           "BumpBuild"]


# ---------------------------------------------------------------- the functions
def flat_exp(t):
    r"""The flat exponential, smooth on the whole line and vanishing to every order at the origin.

    It is $e^{-1/t}$ for $t > 0$ and $0$ for $t \le 0$: a $C^\infty$ function on $\mathbb{R}$ with
    $f^{(k)}(0) = 0$ for every $k$, although it is not identically zero. Works on numbers and arrays."""
    t = np.asarray(t, float)
    with np.errstate(divide="ignore", over="ignore", invalid="ignore"):
        return np.where(t > 0, np.exp(-1.0 / np.where(t > 0, t, 1.0)), 0.0)


def smooth_step(t):
    r"""A smooth step from 0 to 1, built from two flat exponentials.

    With $f$ = :func:`flat_exp` it is

    $$g(t) = \frac{f(t)}{f(t) + f(1 - t)},$$

    which is $0$ for $t \le 0$, $1$ for $t \ge 1$, and smooth and increasing in between."""
    a, b = flat_exp(t), flat_exp(1.0 - np.asarray(t, float))
    return a / (a + b)


def radial_bump(r, r0: float, r1: float):
    r"""A smooth function of the radius that is 1 near the centre and 0 far away.

    It equals $1$ for $r \le r_0$ and $0$ for $r \ge r_1$, with $0 < r_0 < r_1$, and passes through
    :func:`smooth_step` in between."""
    return smooth_step((r1 - np.asarray(r, float)) / (r1 - r0))


def standard_bump(s):
    r"""The classic bump function, equal to 1 at the origin and supported on the closed unit interval.

    $$\phi(s) = \begin{cases} \exp\!\left(1 - \dfrac{1}{1 - s^2}\right) & \lvert s \rvert < 1, \\
    0 & \text{otherwise,} \end{cases}$$

    so $\phi(0) = 1$ and $\operatorname{supp} \phi = [-1, 1]$."""
    s = np.asarray(s, float)
    q = 1.0 - s * s
    with np.errstate(divide="ignore", over="ignore", invalid="ignore"):
        return np.where(q > 0, np.exp(1.0 - 1.0 / np.where(q > 0, q, 1.0)), 0.0)


# ---------------------------------------------------------------- partitions of unity
class PartitionOfUnity:
    r"""A partition of unity built from raw bumps on a cover, with weights and colour blending.

    The raw bumps $\psi_1, \dots, \psi_k$ are given by ``raw(x)``, which returns an array $(n, k)$; each $\psi_i \ge 0$ is supported in the
    $i$-th set of the cover. The partition is

    $$\rho_i = \frac{\psi_i}{\sum_j \psi_j}.$$

    Points where every $\psi_j$ vanishes are not covered; there :meth:`weights` gives NaN.

    Constructors: :meth:`interval` (centres and half-widths on $\mathbb{R}$), :meth:`circle` ($k$ equal arcs of $S^1$
    or given centres, angles in radians), :meth:`plane` (discs) and :meth:`sphere` (geodesic caps; points $(n, 3)$).
    ``supports`` holds each set's (centre, radius) in its own units."""

    def __init__(self, raw, k: int, supports=None, kind: str = "custom"):
        self._raw, self.k, self.supports, self.kind = raw, int(k), supports or [], kind

    def raw(self, x) -> np.ndarray:
        r"""The raw bumps evaluated at the points.

        Returns an array $(n, k)$ of values $\psi_i(x) \ge 0$."""
        return np.asarray(self._raw(x), float)

    def total(self, x) -> np.ndarray:
        r"""The sum of the raw bumps at the points, zero where the cover misses.

        Returns $\sum_j \psi_j(x)$ for each point."""
        return self.raw(x).sum(-1)

    def weights(self, x) -> np.ndarray:
        r"""The partition evaluated at the points, as weights that sum to 1.

        Returns an array $(n, k)$ whose row for $x$ holds $\rho_1(x), \dots, \rho_k(x)$; rows of uncovered points are
        NaN."""
        R = self.raw(x)
        s = R.sum(-1, keepdims=True)
        with np.errstate(invalid="ignore", divide="ignore"):
            return np.where(s > 0, R / np.where(s > 0, s, 1.0), np.nan)

    def blend(self, x, colors) -> np.ndarray:
        r"""The colours mixed by the weights at the points, as RGB values from 0 to 255.

        Returns $(n, 3)$ with row $x$ equal to $\sum_i \rho_i(x)\, c_i$ for the colours $c_i$; uncovered points are
        black."""
        from ...anim.morphs import _rgb
        C = np.array([_rgb(c) for c in colors], float)[: self.k]
        C = C * (255.0 if C.max() <= 1.0 else 1.0)
        Wt = np.nan_to_num(self.weights(x))
        return Wt @ C

    # -- covers
    @classmethod
    def interval(cls, centres, half_widths):
        """A partition of unity on the line from intervals with the given centres and half-widths.

        Bump $i$ is the :func:`standard_bump` rescaled to $[c_i - w_i, c_i + w_i]$; one half-width serves for all."""
        c = np.asarray(centres, float)
        w = np.broadcast_to(np.asarray(half_widths, float), c.shape).copy()

        def raw(x):
            x = np.asarray(x, float)[..., None]
            return standard_bump((x - c) / w)
        return cls(raw, len(c), list(zip(c, w)), "interval")

    @classmethod
    def circle(cls, k: int = 4, half_width: float | None = None, centres=None, offset: float = 0.0):
        r"""A partition of unity on the circle from ``k`` arcs, evenly spaced or at given centres.

        Angles are in radians. The arcs are centred evenly from ``offset`` or at ``centres``; the half-width defaults to
        $0.75 \cdot 2\pi / k$, so neighbouring arcs overlap."""
        c = np.asarray(centres, float) if centres is not None else offset + 2 * np.pi * np.arange(k) / k
        w = float(half_width if half_width is not None else 0.75 * 2 * np.pi / len(c))

        def raw(th):
            th = np.asarray(th, float)[..., None]
            d = np.angle(np.exp(1j * (th - c)))
            return standard_bump(d / w)
        return cls(raw, len(c), [(float(a), w) for a in c], "circle")

    @classmethod
    def plane(cls, centres, radii):
        r"""A partition of unity on the plane from discs with the given centres and radii.

        Bump $i$ is the :func:`standard_bump` of $\lvert x - c_i \rvert / r_i$; one radius serves for all."""
        c = np.asarray(centres, float).reshape(-1, 2)
        r = np.broadcast_to(np.asarray(radii, float), (len(c),)).copy()

        def raw(x):
            x = np.asarray(x, float)
            d = np.linalg.norm(x[..., None, :] - c, axis=-1)
            return standard_bump(d / r)
        return cls(raw, len(c), [(tuple(a), b) for a, b in zip(c, r)], "plane")

    @classmethod
    def sphere(cls, centres, radius):
        """A partition of unity on the sphere from geodesic caps about unit centres.

        The caps of $S^2$ have angular ``radius`` (radians, one value or one per cap) about the ``centres``, an array
        $(k, 3)$ normalised to unit length. Points are given as $(n, 3)$."""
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
        r"""Four unit centres at the vertices of a regular tetrahedron, turned about the vertical axis by ``turn``.

        Caps about these centres cover $S^2$ once their angular radius exceeds $\arccos(-1/3)/2 \approx 54.7^\circ$ by a
        margin; any radius above $70.53^\circ$ covers the sphere."""
        C = np.array([[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]], float) / np.sqrt(3)
        c, s = np.cos(turn), np.sin(turn)
        return C @ np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]]).T


class StackedBumps:
    r"""A drawing function that stacks a partition of unity on the circle as coloured bands around it.

    ``pu`` comes from :meth:`PartitionOfUnity.circle` and is drawn around the circle of radius ``r`` centred at
    (``cx``, ``cy``) pt: band $i$ is stacked outwards from the circle with thickness ``h`` times its weight, in
    ``colors[i]``.

    ``amp`` (a Value, animated by :meth:`rise`) scales the raw bumps up from 0. ``norm`` (a Value, animated by
    :meth:`normalise`) goes from the raw bumps, scaled to peak 1, to the partition $\rho_i$, whose stack is the full
    ring of thickness $h$; the dashed outer circle marks $\sum_i \rho_i = 1$. With ``arcs``, each set $U_i$ of the
    cover is drawn as a thin arc outside, in its colour."""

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
        """Animate the scale of the raw bumps to ``to``; from 0 to 1 the bands grow out of the circle."""
        return self.amp.to(float(to), ease)

    def normalise(self, to: float = 1.0, ease=None) -> Animation:
        """Animate from the raw bumps to the normalised partition; at 1 the bands fill the ring exactly."""
        return self.norm.to(float(to), ease)

    def values(self) -> np.ndarray:
        """The current band thicknesses as fractions of ``h``.

        Returns an array $(n + 1, k)$, one row per sample angle."""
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
    r"""A drawing function that builds the smooth step from the flat exponential in stages on a plot.

    Draws in the plot ``P`` with $t$ on the horizontal axis, driven by ``stage`` (a Value; ``b.to(s)``). From 0 to 1 it
    traces $f(t) = e^{-1/t}$ from left to right; from 1 to 2 it brings in the mirror $f(1 - t)$, dashed; from 2 to 3 it
    morphs $f$ into the step

    $$g(t) = \frac{f(t)}{f(t) + f(1 - t)}.$$

    Colours: $f$ in ``pos``, the mirror in ``soft``, the step in ``ink``."""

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
        """Animate the stage to ``s``.

        Stage 1 draws the flat exponential, 2 adds its mirror, 3 morphs it into the step."""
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
