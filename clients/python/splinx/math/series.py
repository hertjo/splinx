"""Series: power series and their discs of convergence in the complex plane.

    D = sm.PowerSeriesDisc(Q, f, a=0, poles=[1j, -1j])   # |z − a| < R shaded, the poles that set R ringed
    D = sm.PowerSeriesDisc(Q, f, series=ts)              # with the domain colouring of T_n (a TaylorSeries) moving
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ._glyphs import label as _label
from .sampling import clip_polyline
from .theme import T

__all__ = ["PowerSeriesDisc"]


def _box(P) -> tuple:
    return (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)


class PowerSeriesDisc:
    """The disc of convergence |z − a| < R of a power series in the complex plane ``Q`` (a Plot: real part along x,
    imaginary up), as a drawing function: the axes, the disc (sky, faint) with its circle dashed (lilac), the real
    interval (a − R, a + R) lit (the one a TaylorSeries shades), the ``poles`` ringed (lilac) and the radius to the
    nearest one dashed with its length. ``R``: default the distance to the nearest pole, else from f's coefficients.

    ``domain``: paint the domain colouring of f underneath (True), or of the partial sum of ``series`` (a
    :class:`TaylorSeries`, following its order: inside the disc it settles to f's colours, outside it swirls)."""

    def __init__(self, Q, f=None, a: float = 0.0, R: float | None = None, poles=(), series=None, domain=None,
                 label: bool = True, size: float = 9.0):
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
                domain_color(Q, g, brightness=0.62, strength=0.4, name="series-disc")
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
