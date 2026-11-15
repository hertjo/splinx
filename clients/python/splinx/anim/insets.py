"""A magnifying inset, showing part of the picture enlarged and live in a window of its own.

An inset (picture in picture, a zoomed view) lets a viewer see detail without losing the whole: a small region of
the scene is drawn again, magnified, in a framed window joined to the region by two lines. The region, the
magnification and the window can all be animated on the timeline like any other drawing.

    z = sx.inset((100, 60, 140, 90), (220, 20, 140, 105))      # region (x0, y0, x1, y1) → window (x, y, w, h)
    sx.play(z.show())                                           # the window grows out of the region
    sx.play(z.move((180, 120)), z.zoom(5))                      # pan the region, magnify more
    sx.play(z.window_to((20, 20, 120, 90)))                     # move / resize the window

From the moment it is added, every frame draws the region's content again (the shapes themselves, transformed and
cut to the window, with no raster), with the window's frame, the region's outline and the two lines joining them that
clear both boxes. ``region`` may also be a function returning the box (it follows something that moves).
``sx.remove`` takes it off.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw

__all__ = ["Inset", "clip_polygon"]

SKY, NIGHT = "#1EAAF3", "#08072A"


def clip_polygon(P, x0, y0, x1, y1):
    """Return the polygon ``P`` of shape (n, 2) cut to the box, or an empty array.

    Sutherland–Hodgman clipping, each edge of the box applied to all points at once."""
    P = np.asarray(P, float)
    for axis, bound, keep_low in ((0, x0, False), (0, x1, True), (1, y0, False), (1, y1, True)):
        if not len(P):
            break
        Q = np.roll(P, 1, axis=0)  # the point before each
        inb = P[:, axis] <= bound if keep_low else P[:, axis] >= bound
        ina = np.roll(inb, 1)
        if inb.all():
            continue
        cross = ina != inb
        with np.errstate(all="ignore"):
            t = (bound - Q[:, axis]) / (P[:, axis] - Q[:, axis])
        X = Q + np.where(cross, t, 0.0)[:, None] * (P - Q)
        # per point: the crossing into / out of the box (if any), then the point itself (if inside)
        slots = np.stack([X, P], 1).reshape(-1, 2)
        keep = np.stack([cross, inb], 1).ravel()
        P = slots[keep]
    return P


def _sample(segs, per=12):
    """Return a cubic Bézier subpath of shape (n, 4, 2) as a polyline.

    Curved segments are split into ``per`` steps and straight ones kept as they are, so a polygon of many sides
    stays as cheap as it is."""
    p0, p1, p2, p3 = segs[:, 0], segs[:, 1], segs[:, 2], segs[:, 3]
    straight = np.abs(p1 - (2 * p0 + p3) / 3).max(1) + np.abs(p2 - (p0 + 2 * p3) / 3).max(1) < 1e-6
    if straight.all():
        return np.r_[p0, p3[-1:]]
    t = np.linspace(0, 1, per, endpoint=False)
    B = np.stack([(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t ** 2, t ** 3], 1)
    pts = np.einsum("tk,nkd->ntd", B, segs)
    pts[straight, 1:] = np.nan  # a straight segment: its start only
    pts = pts.reshape(-1, 2)
    return np.r_[pts[~np.isnan(pts[:, 0])], p3[-1:]]


def _box(v) -> tuple:
    v = v() if callable(v) else v
    return tuple(float(x) for x in np.asarray(v, float).ravel()[:4])


def _connectors(r, w) -> list:
    """Return the lines joining corresponding corners of the region and the window that pass through neither box.

    ``r`` and ``w`` are both (x0, y0, x1, y1); usually two lines remain, the outline of the pair."""
    cr = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
    cw = [(w[0], w[1]), (w[2], w[1]), (w[2], w[3]), (w[0], w[3])]
    t = np.linspace(0.03, 0.97, 24)[:, None]
    out = []
    for a, b in zip(cr, cw):
        a, b = np.array(a), np.array(b)
        P = a + (b - a) * t
        inside = False
        for x0, y0, x1, y1 in (r, w):
            e = 1e-6
            if ((P[:, 0] > x0 + e) & (P[:, 0] < x1 - e) & (P[:, 1] > y0 + e) & (P[:, 1] < y1 - e)).any():
                inside = True
        if not inside and np.hypot(*(b - a)) > 1e-6:
            out.append([tuple(a), tuple(b)])
    return out


class Inset:
    """A magnifying inset that draws the content of a region again, enlarged, in a window.

    The content of ``region`` ``(x0, y0, x1, y1)`` is scaled to fit the window ``(x, y, w, h)`` (keeping
    proportions, centred) and cut to it, with a frame in ``color`` around the window (on
    ``fill``: default the sequence's background, else the night blue), the region outlined, and the corners
    joined by the lines that clear both boxes (``lines=False``: none). ``shown=False``: hidden until
    :meth:`show` grows it out of the region.

    Animatable: :meth:`move` (the region's centre), :meth:`zoom` (magnification), :meth:`region_to`,
    :meth:`window_to`, :meth:`show` / :meth:`hide`; each returns an animation for ``sx.play``, and they combine.
    ``region`` may be a function returning the box, evaluated every frame (then :meth:`move` / :meth:`zoom`
    don't apply)."""

    def __init__(self, region, window, color=SKY, fill=None, width=1.2, lines=True, shown: bool = True):
        from .timeline import Value
        self._follow = region if callable(region) and not isinstance(region, Value) else None
        r = (0.0, 0.0, 1.0, 1.0) if self._follow else _box(region)
        self.center = Value(((r[0] + r[2]) / 2, (r[1] + r[3]) / 2))
        self.size = Value((r[2] - r[0], r[3] - r[1]))
        self.frame = Value(_box(window))
        self.shown = Value(1.0 if shown else 0.0)
        self.color, self.fill, self.width, self.lines = color, fill, width, lines
        self.__name__ = "Inset"

    def __call__(self):
        pass  # drawn by the sequence with the moment's picture (see Sequence.at)

    # ------------------------------------------------------------ where it is now
    @property
    def region(self) -> tuple:
        """Return the region now, as (x0, y0, x1, y1)."""
        if self._follow:
            return _box(self._follow)
        (cx, cy), (w, h) = self.center(), self.size()
        return (cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2)

    @property
    def window(self) -> tuple:
        """Return the window now, as (x, y, w, h), growing out of the region while :meth:`show` plays."""
        wx, wy, ww, wh = self.frame()
        s = float(np.clip(self.shown(), 0.0, 1.0))
        if s >= 1:
            return (wx, wy, ww, wh)
        x0, y0, x1, y1 = self.region
        a, b = np.array([x0, y0, x1 - x0, y1 - y0]), np.array([wx, wy, ww, wh])
        return tuple(float(v) for v in a + (b - a) * s)

    def matrix(self):
        r"""Return the magnification $k$ and the offset $o$ that place the region in the window.

        A point $p$ of the region shows at $k\,p + o$ in the window."""
        x0, y0, x1, y1 = self.region
        wx, wy, ww, wh = self.window
        k = min(ww / max(x1 - x0, 1e-9), wh / max(y1 - y0, 1e-9))
        cx, cy = wx + ww / 2, wy + wh / 2
        return k, np.array([cx - k * (x0 + x1) / 2, cy - k * (y0 + y1) / 2])

    # ------------------------------------------------------------ animations
    def move(self, to, ease=None):
        """Animate the region gliding to be centred on ``to`` (x, y)."""
        return self.center.to(to, ease)

    def zoom(self, k: float, ease=None):
        """Animate the magnification to ``k``; the region shrinks or grows about its centre to fit the window."""
        from .timeline import ValueTo
        frame = self.frame

        class ZoomTo(ValueTo):
            def update(self, u):  # the window as it is when the zoom plays
                _, _, ww, wh = frame()
                self.target = np.array([ww / k, wh / k])
                super().update(u)
        return ZoomTo(self.size, (1.0, 1.0), ease)

    def region_to(self, region, ease=None):
        """Animate the region to ``(x0, y0, x1, y1)``."""
        from .timeline import Together
        x0, y0, x1, y1 = _box(region)
        return Together(self.center.to(((x0 + x1) / 2, (y0 + y1) / 2)), self.size.to((x1 - x0, y1 - y0)), ease=ease)

    def window_to(self, window, ease=None):
        """Animate the window moving and resizing to ``(x, y, w, h)``."""
        return self.frame.to(_box(window), ease)

    def show(self, ease=None):
        """Animate the window growing out of the region into its place, with the lines."""
        return self.shown.to(1.0, ease)

    def hide(self, ease=None):
        """Animate the window shrinking back into the region and disappearing."""
        return self.shown.to(0.0, ease)

    # ------------------------------------------------------------ drawing
    def draw(self, items, bg=None):
        """Draw the inset of the picture made of ``items`` (captured shapes).

        Shapes wholly inside the region are
        drawn again exactly (transformed outlines), shapes across its edge are cut to the window, the rest is
        skipped."""
        from .morphs import emit
        s = float(np.clip(self.shown(), 0.0, 1.0))
        x0, y0, x1, y1 = self.region
        if s <= 0:
            return
        k, off = self.matrix()
        wx, wy, ww, wh = self.window
        box = (wx, wy, wx + ww, wy + wh)
        op = 100 * min(1.0, s / 0.35)
        if self.lines:
            segs = _connectors((x0, y0, x1, y1), box)
            if segs:
                _draw.multi(segs, stroke=self.color, width=self.width * 0.6, opacity=55 * op / 100)
        _draw.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke=self.color, width=self.width, opacity=op)
        _draw.rect(wx, wy, ww, wh, fill=self.fill or bg or NIGHT, stroke=None, opacity=op)
        M = [[k, 0, off[0]], [0, k, off[1]]]
        whole = []
        for it in items:
            if not it.subs:
                continue
            bx0, by0, bx1, by1 = it.bbox()
            pad = (it.look.get("width") or 0) / 2 if it.look.get("stroke") else 0
            if bx1 + pad < x0 or bx0 - pad > x1 or by1 + pad < y0 or by0 - pad > y1:
                continue  # nothing of it shows
            if bx0 - pad >= x0 and bx1 + pad <= x1 and by0 - pad >= y0 and by1 + pad <= y1:
                whole.append(it.transformed(M))  # all of it shows: its own outlines, curves kept
                continue
            if whole:
                emit(whole)
                whole = []
            self._cut(it, k, off, box)
        if whole:
            emit(whole)
        _draw.rect(wx, wy, ww, wh, fill=None, stroke=self.color, width=self.width * 1.5, opacity=op)

    def _cut(self, it, k, off, box):
        look = dict(it.look)
        fill, stroke = look.get("fill"), look.get("stroke")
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
                _draw.multi(pieces, stroke=stroke, width=(look.get("width") or 1.0) * k, dash=look.get("dash"),
                            cap=look.get("cap", "butt"), **ap)
