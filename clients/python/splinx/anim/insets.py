"""A magnifying inset (picture in picture): part of the picture shown enlarged in a window of its own.

    sx.inset((100, 60, 140, 90), (220, 20, 140, 105))      # region (x0, y0, x1, y1) → window (x, y, w, h)

From the moment it is added, every frame draws the region's content again, scaled into the window and cut to
it, with the window's frame, the region's outline and lines joining their corners. ``sx.remove`` takes it off.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw

__all__ = ["Inset", "clip_polygon"]


def clip_polygon(P, x0, y0, x1, y1):
    """The polygon ``P`` (n, 2) cut to the box (Sutherland–Hodgman), or an empty array."""
    P = np.asarray(P, float)
    for axis, bound, keep_low in ((0, x0, False), (0, x1, True), (1, y0, False), (1, y1, True)):
        if not len(P):
            break
        out = []
        n = len(P)
        for i in range(n):
            a, b = P[i - 1], P[i]
            ina = a[axis] <= bound if keep_low else a[axis] >= bound
            inb = b[axis] <= bound if keep_low else b[axis] >= bound
            if inb:
                if not ina:
                    t = (bound - a[axis]) / (b[axis] - a[axis])
                    out.append(a + t * (b - a))
                out.append(b)
            elif ina:
                t = (bound - a[axis]) / (b[axis] - a[axis])
                out.append(a + t * (b - a))
        P = np.array(out)
    return P


def _sample(segs, per=12):
    """A cubic Bézier subpath (n, 4, 2) as a dense polyline."""
    t = np.linspace(0, 1, per, endpoint=False)
    B = np.stack([(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t ** 2, t ** 3], 1)
    pts = np.einsum("tk,nkd->ntd", B, segs).reshape(-1, 2)
    return np.r_[pts, segs[-1:, 3]]


class Inset:
    """A magnifying inset: the content of ``region`` ``(x0, y0, x1, y1)`` drawn again, scaled to fit the window
    ``(x, y, w, h)`` (keeping proportions, centred) and cut to it; a frame in ``color`` around the window (on
    ``fill``), the region outlined, and its corners joined to the window's (``lines=False``: not)."""

    def __init__(self, region, window, color="#3B5BDB", fill="#FFFFFF", width=1.2, lines=True):
        self.region, self.window = tuple(map(float, region)), tuple(map(float, window))
        self.color, self.fill, self.width, self.lines = color, fill, width, lines
        self.__name__ = "Inset"

    def __call__(self):
        pass  # drawn by the sequence with the moment's picture (see Sequence.at)

    def matrix(self):
        x0, y0, x1, y1 = self.region
        wx, wy, ww, wh = self.window
        k = min(ww / max(x1 - x0, 1e-9), wh / max(y1 - y0, 1e-9))
        cx, cy = wx + ww / 2, wy + wh / 2
        return k, np.array([cx - k * (x0 + x1) / 2, cy - k * (y0 + y1) / 2])

    def draw(self, items):
        """Draw the inset of the picture made of ``items`` (captured shapes)."""
        from .morphs import Item, emit, path_d  # noqa: F401
        k, off = self.matrix()
        wx, wy, ww, wh = self.window
        x0, y0, x1, y1 = self.region
        if self.lines:
            corners_r = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            corners_w = [(wx, wy), (wx + ww, wy), (wx + ww, wy + wh), (wx, wy + wh)]
            _draw.multi([[a, b] for a, b in zip(corners_r, corners_w)], stroke=self.color, width=self.width * 0.6,
                        opacity=55)
        _draw.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke=self.color, width=self.width)
        _draw.rect(wx, wy, ww, wh, fill=self.fill, stroke=None)
        box = (wx, wy, wx + ww, wy + wh)
        for it in items:
            look = dict(it.look)
            fill, stroke = look.get("fill"), look.get("stroke")
            width = (look.get("width") or 1.0) * k
            ap = {"opacity": look.get("opacity", 100)}
            if fill:
                polys = []
                for segs, _ in it.subs:
                    P = clip_polygon(_sample(segs) * k + off, *box)
                    if len(P) >= 3:
                        polys.append(P)
                if polys:
                    _draw.multi(polys, closed=True, fill=fill, stroke=None, **ap)
            if stroke:
                pieces = []
                for segs, closed in it.subs:
                    P = _sample(segs) * k + off
                    if closed:
                        P = np.r_[P, P[:1]]
                    pieces += _draw._clip(P, *box)
                if pieces:
                    _draw.multi(pieces, stroke=stroke, width=width, dash=look.get("dash"), cap=look.get("cap", "butt"), **ap)
        _draw.rect(wx, wy, ww, wh, fill=None, stroke=self.color, width=self.width * 1.5)
