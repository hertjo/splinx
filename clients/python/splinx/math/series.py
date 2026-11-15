"""Series and their convergence, from partial sums on a number line to power series and their discs of convergence.

This module shows infinite sums converging, or failing to. Partial sums hop along a number line towards their
limit, the geometric series fills a square piece by piece, and a power series is shown in the complex plane with
its disc of convergence and the poles that bound it. It pairs with the Taylor series of
:mod:`~splinx.math.calculus` and the domain colouring of :mod:`~splinx.math.domain`.

    L = sx.NumberLine(40, 200, 400, (0, 1.2), step=0.25, col=sm.math_theme().soft)
    ps = sm.PartialSums(L, lambda k: 0.5 ** k, limit=1)  # hops (sky forwards, violet back), limit ticked
    sx.add(ps); sx.play(ps.to(8))
    gs = sm.GeometricSquares(40, 20, 200, ratio=0.5)     # a half, a quarter, an eighth, … filling the square
    sx.add(gs); sx.play(gs.to(10))
    D = sm.PowerSeriesDisc(Q, f, a=0, poles=[1j, -1j])   # the disc of convergence shaded, the poles that set it ringed
    D = sm.PowerSeriesDisc(Q, f, series=ts)              # with a TaylorSeries' colouring moving
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value
from ._glyphs import label as _label
from .sampling import clip_polyline
from .theme import T

__all__ = ["PowerSeriesDisc", "PartialSums", "GeometricSquares"]


def _box(P) -> tuple:
    return (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)


class PowerSeriesDisc:
    r"""The disc of convergence of a power series in the complex plane, with the poles that bound it, as a drawing
    function.

    In the complex plane ``Q`` (a Plot: real part along x, imaginary up) it draws the axes, the disc
    $\lvert z - a\rvert < R$ (sky, faint) with its circle dashed (lilac), the real interval $(a - R, a + R)$ lit (the
    one a TaylorSeries shades), the ``poles`` ringed (lilac) and the radius to the nearest one dashed with its
    length. ``R`` defaults to the distance to the nearest pole, else comes from the coefficients of $f$.

    ``domain`` paints the domain colouring of $f$ underneath (True), or of the partial sum of ``series`` (a
    :class:`TaylorSeries`, following its order: inside the disc it settles to the colours of $f$, outside it swirls).
    Its colouring takes :func:`~splinx.math.domain.domain_color`'s options (default dimmed: brightness 0.62,
    strength 0.4): ``stops``, ``modulus``, ``base``, ``line_width``, ``strength``, ``phase_lines``, ``brightness``
    (``modulus=False``: no lines), or ``colouring=sm.colouring(…)``."""

    def __init__(self, Q, f=None, a: float = 0.0, R: float | None = None, poles=(), series=None, domain=None,
                 label: bool = True, size: float = 9.0, stops=None, modulus=None, base: float | None = None,
                 line_width: float | None = None, strength: float | None = None, phase_lines: int | None = None,
                 brightness: float | None = None, colouring=None):
        from .domain import colouring_options
        self.colouring = colouring_options("PowerSeriesDisc", {"brightness": 0.62, "strength": 0.4}, colouring,
                                           stops=stops, modulus=modulus, base=base, line_width=line_width,
                                           strength=strength, phase_lines=phase_lines, brightness=brightness)
        self.Q, self.f, self.a, self.series = Q, f, complex(a), series
        self.poles = np.atleast_1d(np.asarray(poles, complex))
        if R is None:
            if series is not None and np.isfinite(series.R):
                R = series.R
            else:
                from .calculus import convergence_radius
                R = convergence_radius(f, self.a.real, poles=self.poles if len(self.poles) else None)
        self.R = float(R)
        self.domain = (series is not None or f is not None) if domain is None else domain
        self.label, self.size = label, size
        self.__name__ = "PowerSeriesDisc"

    def __call__(self):
        t = T()
        Q = self.Q
        box = _box(Q)
        if self.domain:
            from .domain import domain_color
            g = self.series.poly() if self.series is not None else self.f
            if g is not None:
                domain_color(Q, g, name="series-disc", **self.colouring)
        axes = []
        if Q.ya <= 0 <= Q.yb:
            axes.append([(Q.x0, float(Q.Y(0))), (Q.x0 + Q.w, float(Q.Y(0)))])
        if Q.xa <= 0 <= Q.xb:
            axes.append([(float(Q.X(0)), Q.y0), (float(Q.X(0)), Q.y0 + Q.h)])
        if axes:
            _draw.multi(axes, stroke=t.axis, width=0.8, fill=None, opacity=70)
        a, R = self.a, self.R
        if np.isfinite(R) and R > 0:
            th = np.linspace(0, 2 * np.pi, 181)
            z = a + R * np.exp(1j * th)
            ring = np.c_[Q.X(z.real), Q.Y(z.imag)]
            inside = clip_polyline(ring, box)
            if not self.domain:
                from ..anim.insets import clip_polygon
                poly = clip_polygon(ring[:-1], *box)
                if len(poly) >= 3:
                    _draw.poly(poly, True, fill=t.sky, stroke=None, opacity=12)
            if inside:
                _draw.multi(inside, stroke=t.lilac, width=1.2, fill=None, dash=[4, 3])
            seg = clip_polyline(np.array([[Q.X(a.real - R), Q.Y(a.imag)], [Q.X(a.real + R), Q.Y(a.imag)]]), box)
            if seg:
                _draw.multi(seg, stroke=t.sky, width=2.4, fill=None)
        if len(self.poles):
            near = self.poles[np.argmin(np.abs(self.poles - a))]
            p0, p1 = (float(Q.X(a.real)), float(Q.Y(a.imag))), (float(Q.X(near.real)), float(Q.Y(near.imag)))
            run = clip_polyline(np.array([p0, p1]), box)
            if run:
                _draw.multi(run, stroke=t.soft, width=1.0, fill=None, dash=[2.5, 2.5])
            if self.label and np.isfinite(R):
                mx, my = (p0[0] + p1[0]) / 2, (p0[1] + p1[1]) / 2
                _label(rf"$R = {R:.3g}$", mx + 5, my, self.size, t.soft, "left", valign="middle")
            pts = [(float(Q.X(p.real)), float(Q.Y(p.imag))) for p in self.poles]
            pts = [p for p in pts if box[0] <= p[0] <= box[2] and box[1] <= p[1] <= box[3]]
            for x, y in pts:
                _draw.circle(x, y, 5.0, fill=None, stroke=t.lilac, width=1.2)
            if pts:
                _draw.dots(pts, 2.2, t.lilac)
        px, py = float(Q.X(a.real)), float(Q.Y(a.imag))
        if box[0] <= px <= box[2] and box[1] <= py <= box[3]:
            _draw.dots([(px, py)], 2.6, t.ink)


# ---------------------------------------------------------------- partial sums on a number line
class PartialSums:
    r"""The partial sums of a series hopping along a number line towards their limit, as a drawing function.

    The partial sums

    $$S_n = \sum_{k=s}^{s+n-1} a_k \qquad (s = \texttt{start})$$

    hop along the number line ``L`` (an :class:`~splinx.plot.axes.NumberLine`). Each term is an arc from $S_{k-1}$ to
    $S_k$ (sky when it moves forwards, above the line; violet backwards, below), the arcs flattening as the terms
    shrink. There is a dot at $S_n$, the earlier sums as small ticks, the ``limit`` (when given) ticked in lilac with
    ``limit_label``, and a readout of $S_n$ (``readout``: True above the line's left end, (x, y) or False). ``line``
    draws ``L`` too.

    ``terms`` is a function of $k$ ($k = s, s + 1, \dots$) or a sequence. ``ps.n`` is a Value (fractional while a hop
    is under way): ``ps.to(n)`` animates it; ``ps.S`` holds the partial sums $S_0 = 0, S_1, \dots$"""

    def __init__(self, L, terms, start: int = 1, count: int = 200, limit: float | None = None, limit_label=None,
                 n: float = 0, line: bool = True, readout=True, size: float = 10.0, hop: float = 36.0):
        self.L = L
        if callable(terms):
            a = np.array([float(terms(k)) for k in range(start, start + count)])
        else:
            a = np.asarray(terms, float)
        self.a = a
        self.S = np.r_[0.0, np.cumsum(a)]
        self.limit, self.limit_label = limit, limit_label
        self.n = Value(float(n))
        self.line, self.readout, self.size, self.hop = line, readout, size, hop
        self.__name__ = "PartialSums"

    def to(self, n: float, ease=None) -> Animation:
        """Animate $n$ gliding to ``n`` (one hop after another)."""
        if n > len(self.a):
            raise ValueError(f"only {len(self.a)} terms")
        return self.n.to(float(n), ease)

    def value(self, n: float | None = None) -> float:
        """$S$ at a fractional $n$ (the hop under way part done)."""
        n = float(self.n()) if n is None else float(n)
        k = int(np.floor(n + 1e-9))
        k = min(k, len(self.a))
        u = n - k if k < len(self.a) else 0.0
        return float(self.S[k] + (u * self.a[k] if u > 0 else 0.0))

    def _arc(self, s0, s1, u=1.0, m=14):
        p0, p1 = self.L.n2p(s0), self.L.n2p(s1)
        d = p1 - p0
        dist = float(np.hypot(*d))
        if dist < 1e-6:
            return None
        h = min(self.hop, 0.45 * dist) * (1 if s1 >= s0 else -1)
        nrm = np.array([d[1], -d[0]]) / dist  # left of travel on screen (up for a forward hop)
        if s1 < s0:
            nrm = -nrm
        t = np.linspace(0.0, u, m)
        return p0 + np.outer(t, d) + np.outer(4 * t * (1 - t), nrm) * abs(h) * np.sign(h)

    def __call__(self):
        t = T()
        if self.line:
            self.L()
        n = float(self.n())
        k = min(int(np.floor(n + 1e-9)), len(self.a))
        recent = 3  # the last hops bright, the earlier ones faint
        groups: dict = {}
        for j in range(k + 1):
            if j >= len(self.a):
                break
            u = 1.0 if j < k else n - k
            if u <= 1e-6:
                continue
            arc = self._arc(self.S[j], self.S[j + 1], u)
            if arc is not None:
                groups.setdefault((self.a[j] >= 0, j >= k - recent), []).append(arc)
        for (fwd, bright), arcs in groups.items():
            _draw.multi(arcs, stroke=t.sky if fwd else t.violet, width=1.4 if bright else 1.0, fill=None,
                        opacity=100 if bright else 35)
        tick = 4.0
        if k > 0:
            ps = self.L.n2p(self.S[1:k + 1])
            _draw.multi([[(x, y - tick / 2), (x, y + tick / 2)] for x, y in ps], stroke=t.soft, width=1.0,
                        fill=None, opacity=80)
        if self.limit is not None:
            x, y = self.L.n2p(self.limit)
            _draw.multi([[(x, y - 8), (x, y + 8)]], stroke=t.lilac, width=1.6, fill=None)
            if self.limit_label:
                _label(self.limit_label, x, y + 9 + self.size * 1.9, self.size * 0.9, t.lilac, "center")
        cur = self.value(n)
        x, y = self.L.n2p(cur)
        _draw.dots([(x, y)], 3.2, t.ink)
        if self.readout:
            from ..anim.timeline import decimal
            p0 = self.L.n2p(self.L.a)
            rx, ry = (p0[0], p0[1] - self.hop - self.size * 1.2) if self.readout is True else self.readout
            w = decimal(round(n) if abs(n - round(n)) < 1e-6 else n, rx, ry, self.size, 0, t.soft, prefix=r"$n = $")
            decimal(cur, rx + w + self.size, ry, self.size, 4, t.sky, prefix=r"$S_n = $")


# ---------------------------------------------------------------- the geometric series as squares
class GeometricSquares:
    r"""The geometric series drawn as pieces filling a square, as a drawing function.

    The square has side ``size`` at (x, y) (top left). With ``ratio=0.5`` it shows
    $\tfrac12 + \tfrac14 + \tfrac18 + \cdots = 1$: each piece is half of what is left, cut in turn from the left,
    top, right and bottom, spiralling in until the square is full. With ``ratio=0.25`` each term splits what is left
    into quarters and colours three of them (sky, violet, lilac), going on in the fourth, so every colour gets

    $$\frac14 + \frac1{16} + \cdots = \frac13.$$

    Pieces are labelled while there is room, with a readout of $S_n$ below (each colour's share for 0.25;
    ``readout``: True, (x, y) or False).

    ``gs.n`` is a Value: ``gs.to(n)`` animates it, each new piece growing out of the edge it is cut from."""

    def __init__(self, x: float, y: float, size: float, ratio: float = 0.5, n: float = 0, readout=True,
                 labels: bool = True, font: float = 10.0):
        if ratio not in (0.5, 0.25):
            raise ValueError("GeometricSquares: ratio 0.5 or 0.25")
        self.x, self.y, self.size, self.ratio = float(x), float(y), float(size), ratio
        self.n = Value(float(n))
        self.readout, self.labels, self.font = readout, labels, font
        self.__name__ = "GeometricSquares"

    def to(self, n: float, ease=None) -> Animation:
        return self.n.to(float(n), ease)

    def pieces(self, n: int):
        """The pieces of the first n terms as (x, y, w, h, side, level, colour index), side the edge it grows
        from (ratio 0.25: three per term)."""
        x, y, w, h = self.x, self.y, self.size, self.size
        out = []
        if self.ratio == 0.5:
            for k in range(n):
                side = ("left", "top", "right", "bottom")[k % 4]
                if side == "left":
                    out.append((x, y, w / 2, h, side, k, k % 2))
                    x, w = x + w / 2, w / 2
                elif side == "top":
                    out.append((x, y, w, h / 2, side, k, k % 2))
                    y, h = y + h / 2, h / 2
                elif side == "right":
                    out.append((x + w / 2, y, w / 2, h, side, k, k % 2))
                    w = w / 2
                else:
                    out.append((x, y + h / 2, w, h / 2, side, k, k % 2))
                    h = h / 2
        else:
            for level in range(n):
                hw, hh = w / 2, h / 2
                out += [(x, y, hw, hh, "left", level, 0), (x + hw, y, hw, hh, "top", level, 1),
                        (x, y + hh, hw, hh, "left", level, 2)]
                x, y, w, h = x + hw, y + hh, hw, hh
        return out

    def sum(self, n: float | None = None) -> float:
        r"""$S_n = r + r^2 + \cdots + r^n$ (fractional $n$: the next term part way): the area filled (ratio 0.5), or
        each colour's area (ratio 0.25), in units of the square."""
        n = float(self.n()) if n is None else float(n)
        k = int(np.floor(n + 1e-9))
        u = n - k
        r = self.ratio
        return float(r * (1 - r ** k) / (1 - r) + u * r ** (k + 1))

    def __call__(self):
        t = T()
        cols = (t.sky, t.violet, t.lilac)
        n = float(self.n())
        k = int(np.floor(n + 1e-9))
        u = n - k
        ps = self.pieces(k + (1 if u > 1e-6 else 0))
        groups: dict = {}
        for i, (x, y, w, h, side, level, c) in enumerate(ps):
            if level == k:  # growing out of its edge
                if side == "left":
                    w = w * u
                elif side == "right":
                    x, w = x + w * (1 - u), w * u
                elif side == "top":
                    h = h * u
                else:
                    y, h = y + h * (1 - u), h * u
            groups.setdefault(c, []).append([(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
        for c, polys in sorted(groups.items()):
            _draw.multi(polys, closed=True, fill=cols[c], stroke=t.bg, width=0.8, opacity=78)
        _draw.rect(self.x, self.y, self.size, self.size, fill=None, stroke=t.soft, width=1.0)
        if self.labels:
            for x, y, w, h, side, level, c in ps:
                if level >= k or min(w, h) < 2.2 * self.font:
                    continue
                den = int(round(1 / self.ratio ** (level + 1)))
                _label(rf"$\frac{{1}}{{{den}}}$", x + w / 2, y + h / 2, self.font, t.bg, "center", valign="middle")
        if self.readout:
            from ..anim.timeline import decimal
            rx, ry = ((self.x, self.y + self.size + self.font * 1.6) if self.readout is True else self.readout)
            decimal(self.sum(n), rx, ry, self.font, 4, t.sky, prefix=r"$S_n = $")
