"""Diagram shapes: circles, rectangles, ellipses, lines, arrows, polygons, text and LaTeX, whose parameters may be
fixed numbers, free (``"?"``: the optimiser chooses them) or formulas of other shapes' parameters (a function of no
arguments, read each time the energy is computed). Every shape answers the questions constraints ask: its centre and
size, its bounding box, its signed distance at points (negative inside) and points along its boundary.

Coordinates are the page's: points, y down.
"""
from __future__ import annotations

import numpy as np

from . import ad

__all__ = ["FreeInit", "Shape", "Circle", "Rect", "Ellipse", "Line", "Arrow", "Polygon", "Path", "Text", "Equation", "is_point"]

FREE = "?"


class FreeInit(float):
    """A free parameter that starts at this value (Penrose's ``?[init]``)."""


def is_point(key: str) -> bool:
    """Whether parameter ``key`` is a point (two numbers): centre, ends, a path's points p0, p1…"""
    return key in ("center", "start", "end") or (key[:1] == "p" and key[1:].isdigit())


class Shape:
    """A shape of a diagram. ``params``: name → number, tuple, ``"?"`` (free) or a function returning a value;
    ``style``: how it is drawn (``fill``, ``stroke``, ``stroke_width``, ``opacity``, ``glow``, ``dash``…)."""

    kind = "shape"
    samples = 16

    def __init__(self, diagram, name: str, params: dict, style: dict):
        self.diagram, self.name, self.style = diagram, name, dict(style)
        self.spec = {}
        for k, v in params.items():
            self.spec[k] = diagram._declare(self, k, v)

    # ---------------------------------------------------------------- values
    def v(self, key: str) -> ad.Var:
        """Parameter ``key`` now: during solving a function of the free parameters, else the solved value."""
        return self.diagram._value(self, key)

    def num(self, key: str) -> np.ndarray:
        """Parameter ``key`` as numbers (the current solution)."""
        return np.asarray(self.v(key).value, float)

    def __getitem__(self, key):
        return self.v(key)

    def __getattr__(self, key):
        spec = self.__dict__.get("spec")
        if spec is not None and key in spec:
            return self.v(key)
        raise AttributeError(f"{type(self).__name__} {self.__dict__.get('name')!r} has no {key!r}")

    # ---------------------------------------------------------------- geometry (overridden)
    def center_v(self) -> ad.Var:
        return self.v("center")

    def size_v(self) -> ad.Var:
        """A characteristic radius (half the larger extent)."""
        b = self.bbox_v()
        return ad.maximum(b[2] - b[0], b[3] - b[1]) * 0.5

    def bbox_v(self) -> ad.Var:
        p = self.boundary_v()
        return ad.stack([_min(p[:, 0]), _min(p[:, 1]), _max(p[:, 0]), _max(p[:, 1])])

    def sdf_v(self, p) -> ad.Var:
        raise NotImplementedError

    def boundary_v(self, k: int | None = None) -> ad.Var:
        raise NotImplementedError

    def extent_v(self, u) -> ad.Var:
        """How far the boundary reaches from the centre in the unit direction ``u`` (a 2-vector, numbers)."""
        b = self.boundary_v() - self.center_v()
        return _max(ad.dot(b, ad.lift(np.asarray(u, float))))

    def draw(self):
        raise NotImplementedError

    def _paint(self, draw_fn, fill_default=None, stroke_default=None):
        """Draw with ``draw_fn(**look)``; a fill with its own opacity (``fill_opacity``, as Penrose's rgba alpha) is
        drawn first, faded, and the outline over it at full strength."""
        look = self._look(fill_default, stroke_default)
        fo = self.style.get("fill_opacity")
        if fo is None or look.get("fill") is None:
            return draw_fn(**look)
        draw_fn(**dict(look, stroke=None, opacity=fo * look.get("opacity", 100) / 100))
        if look.get("stroke"):
            draw_fn(**dict(look, fill=None))

    def _look(self, fill_default=None, stroke_default=None):
        s = self.style
        out = {"fill": s.get("fill", fill_default), "stroke": s.get("stroke", stroke_default)}
        if s.get("stroke_width") is not None:
            out["width"] = s["stroke_width"]
        for k in ("opacity", "glow", "dash", "shadow"):
            if s.get(k) is not None:
                out[k] = s[k]
        return out


def _min(v: ad.Var) -> ad.Var:
    """A smooth-enough minimum of a vector (exact; its gradient goes to the smallest entry)."""
    i = int(np.argmin(v.value))
    return v[i]


def _max(v: ad.Var) -> ad.Var:
    i = int(np.argmax(v.value))
    return v[i]


def _ring(k: int) -> np.ndarray:
    a = np.linspace(0, 2 * np.pi, k, endpoint=False)
    return np.c_[np.cos(a), np.sin(a)]


# ---------------------------------------------------------------- shapes
class Circle(Shape):
    kind = "circle"

    def size_v(self):
        return self.v("r")

    def bbox_v(self):
        c, r = self.v("center"), self.v("r")
        return ad.concat([c - r, c + r])

    def sdf_v(self, p):
        return ad.norm(ad.lift(p) - self.v("center")) - self.v("r")

    def boundary_v(self, k=None):
        return self.v("center") + self.v("r") * ad.lift(_ring(k or self.samples))

    def extent_v(self, u):
        return self.v("r")

    def draw(self):
        from .. import draw as sx
        c, r = self.num("center"), float(self.num("r"))
        self._paint(lambda **k: sx.circle(c[0], c[1], r, **k), "#C9C6FF", None)


class Rect(Shape):
    kind = "rect"

    def half(self):
        return ad.stack([self.v("width"), self.v("height")]) * 0.5

    def bbox_v(self):
        c, h = self.v("center"), self.half()
        return ad.concat([c - h, c + h])

    def sdf_v(self, p):
        q = ad.abs_(ad.lift(p) - self.v("center")) - self.half()
        outside = ad.norm(ad.relu(q))
        inside = ad.minimum(ad.maximum(q[..., 0], q[..., 1]), 0.0)
        return outside + inside

    def boundary_v(self, k=None):
        u = np.array([[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0],
                      [-0.5, -1], [0.5, -1], [1, -0.5], [1, 0.5], [0.5, 1], [-0.5, 1], [-1, 0.5], [-1, -0.5]], float)
        return self.v("center") + self.half() * ad.lift(u)

    def extent_v(self, u):
        u = np.abs(np.asarray(u, float))
        h = self.half()
        return h[0] * u[0] + h[1] * u[1]

    def draw(self):
        from .. import draw as sx
        c, w, h = self.num("center"), float(self.num("width")), float(self.num("height"))
        self._paint(lambda **k: sx.rect(c[0] - w / 2, c[1] - h / 2, w, h, radius=self.style.get("radius", 0), **k),
                    "#C9C6FF", None)


class Ellipse(Shape):
    kind = "ellipse"

    def axes(self):
        return ad.stack([self.v("rx"), self.v("ry")])

    def bbox_v(self):
        c, a = self.v("center"), self.axes()
        return ad.concat([c - a, c + a])

    def sdf_v(self, p):
        a = self.axes()
        q = (ad.lift(p) - self.v("center")) / a
        return (ad.norm(q) - 1.0) * ad.minimum(a[0], a[1])

    def boundary_v(self, k=None):
        return self.v("center") + self.axes() * ad.lift(_ring(k or self.samples))

    def draw(self):
        from .. import draw as sx
        c, rx, ry = self.num("center"), float(self.num("rx")), float(self.num("ry"))
        t = np.linspace(0, 2 * np.pi, 72)
        self._paint(lambda **k: sx.poly(np.c_[c[0] + rx * np.cos(t), c[1] + ry * np.sin(t)], closed=True, **k),
                    "#C9C6FF", None)


class Line(Shape):
    kind = "line"

    def center_v(self):
        return (self.v("start") + self.v("end")) * 0.5

    def bbox_v(self):
        a, b = self.v("start"), self.v("end")
        return ad.concat([ad.minimum(a, b), ad.maximum(a, b)])

    def sdf_v(self, p):
        a, b = self.v("start"), self.v("end")
        p = ad.lift(p)
        ab = b - a
        t = ad.minimum(ad.maximum(ad.dot(p - a, ab) / (ad.dot(ab, ab) + 1e-9), 0.0), 1.0)
        q = a + _col(t) * ab
        return ad.norm(p - q) - self.style.get("stroke_width", 1.5) / 2

    def boundary_v(self, k=None):
        a, b = self.v("start"), self.v("end")
        t = np.linspace(0, 1, k or 9)[:, None]
        return a * ad.lift(1 - t) + b * ad.lift(t)

    def size_v(self):
        return ad.norm(self.v("end") - self.v("start")) * 0.5

    def draw(self):
        from .. import draw as sx
        a, b = self.num("start"), self.num("end")
        look = self._look(None, "#ECE9FF")
        sx.line(a[0], a[1], b[0], b[1], stroke=look["stroke"], width=look.get("width", 1.5),
                **{k: v for k, v in look.items() if k in ("opacity", "dash", "glow")})


def _col(t: ad.Var) -> ad.Var:
    """A vector of weights (k,) as a column (k, 1), keeping the gradient."""
    v = t.value
    return ad.Var(v[..., None], [(t, lambda g: g.sum(-1))])


class Arrow(Line):
    kind = "arrow"

    def draw(self):
        from .. import draw as sx
        a, b = self.num("start"), self.num("end")
        look = self._look(None, "#ECE9FF")
        sx.arrow(a, b, look["stroke"], look.get("width", 1.5), head=self.style.get("head", 6),
                 bend=self.style.get("bend", 0.0), both=self.style.get("both", False),
                 glow=look.get("glow"))


class Polygon(Shape):
    """A polygon of fixed shape (``points`` about its centre, (n, 2)) placed at ``center``, scaled by ``scale``."""

    kind = "polygon"

    def corners(self):
        return self.v("center") + ad.lift(np.asarray(self.style["points"], float)) * self.v("scale")

    def boundary_v(self, k=None):
        P = self.corners()
        Q = np.asarray(self.style["points"], float)
        mids = (np.roll(Q, -1, 0) + Q) / 2
        return ad.concat([P, self.v("center") + ad.lift(mids) * self.v("scale")])

    def sdf_v(self, p):
        p = ad.lift(p)
        P = self.corners()
        n = len(P.value)
        ds = []
        for i in range(n):   # distance to each edge
            a, b = P[i], P[(i + 1) % n]
            ab = b - a
            t = ad.minimum(ad.maximum(ad.dot(p - a, ab) / (ad.dot(ab, ab) + 1e-9), 0.0), 1.0)
            ds.append(ad.norm(p - (a + _col(t) * ab)))
        d = ds[0]
        for x in ds[1:]:
            d = ad.minimum(d, x)
        inside = _inside(np.atleast_2d(p.value), P.value)
        return d * ad.lift(np.where(inside, -1.0, 1.0).reshape(d.value.shape))

    def draw(self):
        from .. import draw as sx
        P = self.corners().value
        self._paint(lambda **k: sx.poly(P, closed=True, **k), "#C9C6FF", None)


class Path(Shape):
    """A path: a polyline through points (``closed``: a polygon), each point fixed, free or computed from other
    shapes, so it deforms with them, or curves in pieces (a :class:`~splinx.diagram.paths.PathData`: arcs, Béziers,
    ticks). Constraints see its segments."""

    kind = "path"

    def pieces(self) -> list:
        """[(points n × 2, closed)], one per piece."""
        if "data" in self.spec:
            d = self.v("data")
            if hasattr(d, "pieces"):
                return d.pieces
            return [(d, bool(self.style.get("closed")))]
        return [(ad.stack([self.v(f"p{i}") for i in range(self.style["count"])]), bool(self.style.get("closed")))]

    def points(self) -> ad.Var:
        ps = self.pieces()
        return ps[0][0] if len(ps) == 1 else ad.concat([p for p, _ in ps])

    def center_v(self):
        return self.points().mean(axis=0)

    def bbox_v(self):
        P = self.points()
        xs, ys = P[:, 0], P[:, 1]
        return ad.stack([_min(xs), _min(ys), _max(xs), _max(ys)])

    def boundary_v(self, k=None):
        out = []
        for P, closed in self.pieces():
            Q = ad.concat([P[1:], P[0:1]]) if closed else P[1:]
            out += [P, (P[:len(Q.value)] + Q) * 0.5]
        return ad.concat(out)

    def sdf_v(self, p):
        p = ad.lift(p)
        A, B, sign = [], [], None
        for P, closed in self.pieces():
            n = len(P.value)
            i = np.arange(n if closed else n - 1)
            A.append(P[i])
            B.append(P[(i + 1) % n])
            if closed:
                inside = _inside(np.atleast_2d(p.value), P.value)
                sign = inside if sign is None else (sign | inside)
        d = _seg_dist(p, ad.concat(A) if len(A) > 1 else A[0], ad.concat(B) if len(B) > 1 else B[0])
        if sign is None:
            return d - self.style.get("stroke_width", 1.5) / 2
        return d * ad.lift(np.where(sign, -1.0, 1.0).reshape(d.value.shape))

    def draw(self):
        from .. import draw as sx
        pieces = [(P.value, c) for P, c in self.pieces()]
        filled = [P for P, c in pieces if c]
        opened = [P for P, c in pieces if not c]
        if filled:
            self._paint(lambda **k: sx.multi(filled, closed=True, **k) if len(filled) > 1
                        else sx.poly(filled[0], closed=True, **k), "#C9C6FF", None)
        if opened:
            look = dict(self._look(None, "#ECE9FF"), fill=None)
            if look.get("stroke"):
                sx.multi(opened, closed=False, **look) if len(opened) > 1 else sx.poly(opened[0], **look)
        heads = self.style.get("arrow")
        P = opened[-1] if opened else None
        if heads and P is not None and len(P) > 1:
            look = self._look(None, "#ECE9FF")
            w, h = look.get("width", 1.5), self.style.get("head", 6)
            ends = []
            if heads in ("end", "both"):
                ends.append((P[-2], P[-1]))
            if heads in ("start", "both"):
                ends.append((opened[0][1], opened[0][0]))
            for a, b in ends:
                u = (b - a) / max(np.linalg.norm(b - a), 1e-9)
                sx.arrow(b - u * h * 1.5, b, look["stroke"], w, head=h)
            if heads == "mid":   # one head halfway along (an oriented edge)
                L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]
                i = int(np.clip(np.searchsorted(L, L[-1] / 2), 1, len(P) - 1))
                a, b = P[i - 1], P[i]
                u = (b - a) / max(np.linalg.norm(b - a), 1e-9)
                m = P[i - 1] + u * (L[-1] / 2 - L[i - 1])
                sx.arrow(m - u * h * 0.75, m + u * h * 0.75, look["stroke"], w, head=h)


def _seg_dist(p: ad.Var, A: ad.Var, B: ad.Var) -> ad.Var:
    """Distance from each point ``p`` ((2,) or (m, 2)) to the nearest of the segments A[k]–B[k], all at once."""
    single = p.value.ndim == 1
    q = p[None, None, :] if single else ad.Var(p.value[:, None, :], [(p, lambda g: g[:, 0, :])])
    AB = B - A                                               # (k, 2)
    t = ad.dot(q - A, AB) / (ad.dot(AB, AB) + 1e-9)          # (m, k)
    t = ad.minimum(ad.maximum(t, 0.0), 1.0)
    tv = t.value
    tc = ad.Var(tv[..., None], [(t, lambda g: g.sum(-1))])
    d = ad.norm(q - (A + tc * AB))                           # (m, k)
    d = ad.amin(d, axis=-1)
    return d[0] if single else d


def _inside(P: np.ndarray, poly: np.ndarray) -> np.ndarray:
    x, y = P[:, 0], P[:, 1]
    out = np.zeros(len(P), bool)
    n = len(poly)
    for i in range(n):
        (ax, ay), (bx, by) = poly[i], poly[i - 1]
        with np.errstate(divide="ignore", invalid="ignore"):
            out ^= ((ay > y) != (by > y)) & (x < (bx - ax) * (y - ay) / (by - ay) + ax)
    return out


class Text(Rect):
    """Plain text centred at ``center``; its box (measured once) is what constraints see."""

    kind = "text"

    def half(self):
        return ad.lift(np.array([self.style["_w"] / 2 + self.style.get("pad", 2), self.style["_h"] / 2 + self.style.get("pad", 2)]))

    def draw(self):
        from .. import draw as sx
        c = self.num("center")
        sx.text(self.style["text"], c[0], c[1], self.style.get("size", 14), self.style.get("color", "#ECE9FF"),
                anchor="center", valign="middle")


class Equation(Text):
    """LaTeX centred at ``center``."""

    kind = "equation"

    def draw(self):
        from .. import draw as sx
        c = self.num("center")
        sx.tex(self.style["text"], c[0], c[1], self.style.get("size", 16), self.style.get("color", "#ECE9FF"),
               anchor="center", valign="middle")
