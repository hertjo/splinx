"""Dynamic geometry, with constructions whose free points can move while everything built from them follows.

A construction starts from free points (numbers, ``sx.Value``s or functions of time) and builds lines, circles,
midpoints, feet, intersections and angles from them, as in a ruler-and-compass geometry program. Moving a free
point drags the whole figure along, which makes animated constructions and proofs straightforward: Euclid's
propositions, loci, invariants under motion. The figure can live on a :class:`~splinx.draw.Plot` in data
coordinates or directly on the page.

    G = sm.Construction(P)                       # on plot P (data coordinates, y up); none: page points
    A, B = G.point(-2, 0, "A"), G.point(2, 0, "B")
    x = sx.Value(0.5)
    C = G.point(lambda: (x(), 2.5), "C")         # a free point that moves when x does
    ab = G.segment(A, B); circ = G.circumcircle(A, B, C)
    M = G.midpoint(A, B, "M"); F = G.foot(C, G.line(A, B), "F")
    X = G.intersect(G.circle(A, B), G.circle(B, A), 0, "X")   # Euclid I.1's apex
    ang = G.angle(A, C, B, label=True)           # an arc and a live readout in degrees
    sx.add(ab, circ, M, F, ang); sx.play(x.to(2.0))           # every object is a drawing function
    sx.play(sx.Create(circ))                     # drawn like a compass stroke

Each object computes its geometry from its parents when it is drawn (or ``obj.value()``), so a moving point drags
the whole figure along; an object whose construction fails (two lines that don't meet) draws nothing.
``G.locus(point, x, a, b)`` is the path a point draws while the value ``x`` it depends on runs from ``a`` to ``b``,
and ``G.equal_ticks``, ``G.parallel_marks`` and ``G.angle(…, arcs=n)`` mark equal and parallel parts. To play a
construction as a proof, step by step with narration, see :class:`~splinx.math.proof.Proof`.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from .theme import math_theme

__all__ = ["Construction"]


def _num(v):
    return float(v() if callable(v) else v)


class _Obj:
    """A constructed object: ``value()`` its geometry (None when undefined), calling it draws it."""

    kind = "obj"

    def __init__(self, G, compute, label=None, style=None):
        self.G, self._compute, self.label, self.style = G, compute, label, dict(style or {})
        self.__name__ = label or self.kind

    def value(self):
        try:
            return self._compute()
        except (ZeroDivisionError, FloatingPointError, ValueError, TypeError):
            return None

    def __call__(self):
        v = self.value()
        if v is not None:
            self._draw(v)

    def styled(self, **style):
        """This object with ``style`` options changed (``col``, ``w``, ``dash``, ``glow``, ``r``, ``size``…)."""
        self.style.update(style)
        return self


class _Point(_Obj):
    kind = "point"

    def _draw(self, p):
        t = math_theme()
        G, st = self.G, self.style
        x, y = G._px(p)
        r = st.get("r", 3.6 * G.scale)
        _draw.circle(x, y, r, fill=st.get("col", t.ink), stroke=None, glow=st.get("glow"))
        if self.label and st.get("label", True):
            dx, dy = st.get("offset", (6.0, -6.0))
            _draw.tex(f"${self.label}$", x + dx * G.scale, y + dy * G.scale, st.get("size", 15) * G.scale,
                      st.get("label_col", t.ink), st.get("anchor", "left"))


class _Line(_Obj):
    """A line (through two points, drawn across the window), a ray or a segment."""

    kind = "line"

    def __init__(self, G, compute, label=None, style=None, extent="line"):
        super().__init__(G, compute, label, style)
        self.extent = extent

    def _draw(self, v):
        t = math_theme()
        p, q = v
        G, st = self.G, self.style
        if self.extent == "segment":
            a, b = p, q
        else:
            d = q - p
            n = np.hypot(*d)
            if n < 1e-12:
                return
            L = G.reach
            a = p if self.extent == "ray" else p - d / n * L
            b = p + d / n * L
        pts = np.array([G._px(a), G._px(b)])
        _draw.poly(pts, stroke=st.get("col", t.soft if self.extent == "line" else t.sky), width=st.get("w", 1.6 * G.scale),
                   fill=None, dash=st.get("dash"), glow=st.get("glow"))


class _Circle(_Obj):
    kind = "circle"

    def _draw(self, v):
        t = math_theme()
        c, r = v
        G, st = self.G, self.style
        th = np.linspace(0, 2 * np.pi, 180)
        pts = np.array([G._px(c + r * np.array([np.cos(a), np.sin(a)])) for a in th])
        _draw.poly(pts, True, stroke=st.get("col", t.violet), width=st.get("w", 1.6 * G.scale), fill=st.get("fill"),
                   dash=st.get("dash"), glow=st.get("glow"))


class _Polygon(_Obj):
    kind = "polygon"

    def _draw(self, pts):
        t = math_theme()
        G, st = self.G, self.style
        _draw.poly(np.array([G._px(p) for p in pts]), True, stroke=st.get("col", t.sky), width=st.get("w", 1.6 * G.scale),
                   fill=st.get("fill"), opacity=st.get("opacity"), glow=st.get("glow"))


class _Angle(_Obj):
    kind = "angle"

    def __init__(self, G, A, V, B, label=None, style=None, readout=False, arcs=1):
        super().__init__(G, lambda: (A.value(), V.value(), B.value()), label, style)
        self.A, self.V, self.B, self.readout, self.arcs = A, V, B, readout, arcs

    def degrees(self) -> float | None:
        """The angle $AVB$ in degrees (0 to 180), or None."""
        v = self.value()
        if v is None or any(x is None for x in v):
            return None
        a, o, b = v
        u, w = a - o, b - o
        c = np.dot(u, w) / max(np.hypot(*u) * np.hypot(*w), 1e-300)
        return float(np.degrees(np.arccos(np.clip(c, -1, 1))))

    def _draw(self, v):
        if any(x is None for x in v):
            return
        t = math_theme()
        a, o, b = v
        G, st = self.G, self.style
        r = st.get("radius", 0.55)
        col = st.get("col", t.lilac)
        a0, a1 = np.arctan2(*(a - o)[::-1]), np.arctan2(*(b - o)[::-1])
        span = (a1 - a0 + np.pi) % (2 * np.pi) - np.pi
        right = st.get("right")
        if right is None:
            right = abs(abs(np.degrees(span)) - 90) < 0.5
        if right:   # a small square in the corner
            ua, ub = (a - o) / np.hypot(*(a - o)), (b - o) / np.hypot(*(b - o))
            k = r / np.sqrt(2)
            sq = np.array([G._px(o), G._px(o + ua * k), G._px(o + (ua + ub) * k), G._px(o + ub * k)])
            _draw.poly(sq, True, stroke=None, fill=col, opacity=st.get("opacity", 28))
            _draw.poly(sq[1:], stroke=col, width=st.get("w", 1.4 * G.scale), fill=None, glow=st.get("glow"))
            reach = r
        else:
            th = a0 + span * np.linspace(0, 1, 40)
            ring = lambda rad: np.array([G._px(o + rad * np.array([np.cos(x), np.sin(x)])) for x in th])  # noqa: E731
            pts = ring(r)
            _draw.poly(np.vstack([G._px(o), pts]), True, stroke=None, fill=col, opacity=st.get("opacity", 28))
            n = max(1, int(self.arcs))
            step = st.get("spacing", 4.5) * G.scale / G._ppu()
            for i in range(n):
                _draw.poly(pts if i == 0 else ring(r + i * step), stroke=col, width=st.get("w", 1.4 * G.scale),
                           fill=None, glow=st.get("glow"))
            reach = r + (n - 1) * step
        if self.readout or self.label:
            mid = a0 + span / 2
            x, y = G._px(o + (reach + st.get("gap", 0.32)) * np.array([np.cos(mid), np.sin(mid)]))
            text = self.label if isinstance(self.label, str) else ""
            if self.readout:
                text = (text + " = " if text else "") + f"{self.degrees():.1f}°"
            if self.readout:
                _draw.text(text, x, y + 5 * G.scale, st.get("size", 14) * G.scale, col, anchor="center")
            elif text:   # a name alone is math text (\alpha, \theta…)
                _draw.tex(f"${text}$", x, y, st.get("size", 14) * G.scale, st.get("label_col", col), anchor="center",
                          valign="middle")


class _Mark(_Obj):
    """Equal-length ticks or parallel arrowheads on a segment (page-sized, so they read the same at any zoom)."""

    def __init__(self, G, compute, kind, n, style):
        super().__init__(G, compute, None, style)
        self.kind, self.n = kind, int(n)

    def _draw(self, v):
        from ..geo.shapes import equal_ticks, parallel_marks
        if self.kind == "ticks":
            self.G._check_ticks(self, v)
        t = math_theme()
        G, st = self.G, self.style
        a, b = G._px(v[0]), G._px(v[1])
        col, w = st.get("col", t.ink), st.get("w", 1.4 * G.scale)
        at = st.get("at", 0.5)
        if self.kind == "ticks":
            equal_ticks(a, b, self.n, size=st.get("size", 12.0) * G.scale, spacing=st.get("spacing", 4.6) * G.scale,
                        at=at, col=col, w=w, slant=st.get("slant", 0.0))
        else:
            parallel_marks(a, b, self.n, size=st.get("size", 11.0) * G.scale, spacing=st.get("spacing", 5.6) * G.scale,
                           at=at, col=col, w=w)


class _Locus(_Obj):
    """The path a point draws while a value it depends on runs over a range."""

    kind = "locus"

    def _draw(self, pts):
        t = math_theme()
        G, st = self.G, self.style
        for run in pts:
            if len(run) > 1:
                _draw.poly(np.array([G._px(q) for q in run]), stroke=st.get("col", t.lilac),
                           width=st.get("w", 1.6 * G.scale), fill=None, dash=st.get("dash"), glow=st.get("glow"))


class Construction:
    """A dynamic construction of points, lines, circles and angles that follow their free points as they move.

    It lives on the plot ``P`` (data coordinates, y up; None: page points, y down). ``scale`` is the size of points,
    lines and labels (1 for a 960 × 540 canvas). Every method returns an object that draws itself when called (pass
    it to ``sx.add``, ``sx.Create``, ``sx.FadeIn``…) and has ``value()``; objects take ``label`` (math text) and style
    keywords (``col``, ``w``, ``dash``, ``glow``, ``fill``, ``r``, ``size``…).

    With ``live=True`` the construction is the document's own Construction effect instead
    (:func:`~splinx.math.live.construction`): the same builders return names, its free points can be dragged in the
    app and keyed on the Timeline, and :meth:`~splinx.math.live.LiveConstruction.proof` plays a proof on it."""

    def __new__(cls, P=None, scale: float = 1.0, live: bool = False, **settings):
        # live: the document's own Construction effect (splinx.math.live.construction), draggable in the app
        if live:
            from .live import construction
            return construction(P, **settings)
        return super().__new__(cls)

    def __init__(self, P=None, scale: float = 1.0, live: bool = False, **settings):
        self.P, self.scale = P, float(scale)
        self._ticks: dict = {}       # ticks count → {id: mark}, to catch one count on unequal segments
        self._warned: set = set()
        self.reach = 1e4 if P is None else 4 * max(abs(P.xb - P.xa), abs(P.yb - P.ya))

    def _check_ticks(self, mark, v):
        """Warn (once) when segments with the same number of ticks are not equal: by convention the count names a
        class of equal lengths, so each class needs its own count."""
        group = self._ticks.setdefault(mark.n, {})
        group[id(mark)] = mark
        if mark.n in self._warned or len(group) < 2:
            return
        lengths = []
        for m in group.values():   # measured now, so a moving figure is compared at one instant
            w = v if m is mark else m.value()
            if w is not None:
                lengths.append(float(np.hypot(*(np.asarray(w[1], float) - np.asarray(w[0], float)))))
        if not lengths:
            return
        lo, hi = min(lengths), max(lengths)
        if mark.n not in self._warned and hi - lo > 1e-6 * max(hi, 1e-12) + 1e-9:
            import warnings
            self._warned.add(mark.n)
            warnings.warn(f"segments marked with {mark.n} tick(s) have different lengths ({lo:.4g} and {hi:.4g}): "
                          "give each class of equal segments its own number of ticks", stacklevel=4)

    def _ppu(self) -> float:
        """Page points per data unit (along x)."""
        return 1.0 if self.P is None else float(abs(self.P.X(1.0) - self.P.X(0.0))) or 1.0

    def _px(self, p):
        if self.P is None:
            return float(p[0]), float(p[1])
        return float(self.P.X(p[0])), float(self.P.Y(p[1]))

    # ---------------------------------------------------------------- points
    def point(self, x, y=None, label=None, **style) -> _Point:
        """A free point at (x, y): numbers, ``sx.Value``s or functions, or one function returning (x, y)
        (``G.point(f, "C")``: the second argument is then the label)."""
        if callable(x) and not hasattr(x, "to") and (y is None or isinstance(y, str)):
            label = y if isinstance(y, str) else label
            f = x
            compute = lambda: np.array([float(c) for c in f()])  # noqa: E731
        else:
            compute = lambda: np.array([_num(x), _num(y)])  # noqa: E731
        return _Point(self, compute, label, style)

    def midpoint(self, A, B, label=None, **style) -> _Point:
        return _Point(self, lambda: (A.value() + B.value()) / 2, label, style)

    def on(self, obj, t, label=None, **style) -> _Point:
        """A point gliding on a circle, a segment or a line.

        On a circle ``t`` is an angle in radians; on a segment or line it runs over $[0, 1]$ from its first point. ``t``
        is a number, ``sx.Value`` or function."""
        def compute():
            v, s = obj.value(), _num(t)
            if isinstance(obj, _Circle):
                c, r = v
                return c + r * np.array([np.cos(s), np.sin(s)])
            p, q = v
            return p + (q - p) * s
        return _Point(self, compute, label, style)

    def foot(self, Q, line, label=None, **style) -> _Point:
        """The foot of the perpendicular from ``Q`` to ``line``."""
        def compute():
            p, q = line.value()
            d = q - p
            return p + d * np.dot(Q.value() - p, d) / np.dot(d, d)
        return _Point(self, compute, label, style)

    def intersect(self, a, b, which: int = 0, label=None, **style) -> _Point:
        """An intersection of two lines or circles (``which``: 0 or 1 of two, ordered so the choice stays the same
        as the figure moves); undefined (draws nothing) where they don't meet."""
        def compute():
            va, vb = a.value(), b.value()
            pts = _meet(a, va, b, vb)
            return pts[min(which, len(pts) - 1)] if pts else None
        return _Point(self, compute, label, style)

    def centroid(self, A, B, C, label=None, **style) -> _Point:
        return _Point(self, lambda: (A.value() + B.value() + C.value()) / 3, label, style)

    def circumcenter(self, A, B, C, label=None, **style) -> _Point:
        return _Point(self, lambda: _circum(A.value(), B.value(), C.value())[0], label, style)

    def orthocenter(self, A, B, C, label=None, **style) -> _Point:
        def compute():
            a, b, c = A.value(), B.value(), C.value()
            o = _circum(a, b, c)[0]
            return a + b + c - 2 * o
        return _Point(self, compute, label, style)

    # ---------------------------------------------------------------- lines and circles
    def line(self, A, B, label=None, **style) -> _Line:
        return _Line(self, lambda: (A.value(), B.value()), label, style, "line")

    def segment(self, A, B, label=None, **style) -> _Line:
        return _Line(self, lambda: (A.value(), B.value()), label, style, "segment")

    def ray(self, A, B, label=None, **style) -> _Line:
        return _Line(self, lambda: (A.value(), B.value()), label, style, "ray")

    def perpendicular(self, line, Q, label=None, **style) -> _Line:
        """The line through ``Q`` perpendicular to ``line``."""
        def compute():
            p, q = line.value()
            d = q - p
            o = Q.value()
            return o, o + np.array([-d[1], d[0]])
        return _Line(self, compute, label, style, "line")

    def parallel(self, line, Q, label=None, **style) -> _Line:
        def compute():
            p, q = line.value()
            o = Q.value()
            return o, o + (q - p)
        return _Line(self, compute, label, style, "line")

    def bisector(self, A, B, label=None, **style) -> _Line:
        """The perpendicular bisector of $AB$."""
        def compute():
            a, b = A.value(), B.value()
            m, d = (a + b) / 2, b - a
            return m, m + np.array([-d[1], d[0]])
        return _Line(self, compute, label, style, "line")

    def angle_bisector(self, A, V, B, label=None, **style) -> _Line:
        def compute():
            a, o, b = A.value(), V.value(), B.value()
            u, w = (a - o) / np.hypot(*(a - o)), (b - o) / np.hypot(*(b - o))
            return o, o + u + w
        return _Line(self, compute, label, style, "ray")

    def circle(self, center, through, label=None, **style) -> _Circle:
        """The circle about ``center`` through the point ``through`` (or of radius ``through``, a number,
        ``sx.Value`` or function)."""
        if isinstance(through, _Obj):
            compute = lambda: (center.value(), float(np.hypot(*(through.value() - center.value()))))  # noqa: E731
        else:
            compute = lambda: (center.value(), _num(through))  # noqa: E731
        return _Circle(self, compute, label, style)

    def circumcircle(self, A, B, C, label=None, **style) -> _Circle:
        return _Circle(self, lambda: _circum(A.value(), B.value(), C.value()), label, style)

    def polygon(self, *points, label=None, **style) -> _Polygon:
        def compute():
            pts = [p.value() for p in points]
            return None if any(q is None for q in pts) else pts
        return _Polygon(self, compute, label, style)

    def angle(self, A, V, B, label=None, readout: bool = False, arcs: int = 1, **style) -> _Angle:
        """The angle $AVB$: a filled arc of ``radius`` (data units) and, with ``label`` and/or ``readout``, its name
        and live value in degrees (``ang.degrees()``).

        ``arcs`` draws that many concentric arcs (``spacing`` pt apart), the mark of equal angles: angles with the
        same number of arcs are equal. A right angle is marked with a small square (``right=True`` or ``False``
        forces it either way)."""
        return _Angle(self, A, V, B, label, style, readout, arcs)

    def locus(self, point, driver, start: float, end: float, n: int = 240, trace: bool = False, **style) -> _Locus:
        """The locus of ``point`` as the ``sx.Value`` ``driver`` it depends on runs from ``start`` to ``end``: a
        curve through ``n`` positions, broken where the point is undefined. With ``trace=True`` it is drawn only
        from ``start`` up to the driver's current value, so it grows behind the point as the driver is played."""
        def compute():
            now = driver._now
            stop = float(np.clip(float(np.asarray(now)), min(start, end), max(start, end))) if trace else end
            if stop == start:
                return []
            runs, run = [], []
            try:
                for v in np.linspace(start, stop, max(2, int(n * abs(stop - start) / max(abs(end - start), 1e-12)))):
                    driver._now = float(v)
                    q = point.value()
                    if q is None or not np.all(np.isfinite(q)):
                        if run:
                            runs.append(run)
                        run = []
                    else:
                        run.append(np.asarray(q, float))
            finally:
                driver._now = now
            if run:
                runs.append(run)
            return runs
        return _Locus(self, compute, None, style)

    # ---------------------------------------------------------------- marks
    def _ends(self, seg, B=None):
        if B is not None:
            return lambda: (seg.value(), B.value())
        return lambda: seg.value()

    def equal_ticks(self, seg, n: int = 1, B=None, **style) -> _Mark:
        """``n`` short ticks across a segment (or across $AB$: ``G.equal_ticks(A, n, B=B)``), the mark of equal
        lengths. Each class of equal segments takes its own ``n``: drawing segments of different lengths with the same
        count warns. Style: ``size`` and ``spacing`` in pt, ``at`` (the share of the way along it, 0.5), ``slant``
        in degrees, ``col``, ``w``."""
        return _Mark(self, self._ends(seg, B), "ticks", n, style)

    def parallel_marks(self, seg, n: int = 1, B=None, **style) -> _Mark:
        """``n`` open arrowheads on a segment or line (or on $AB$), pointing from its first point to its second:
        the mark of parallel lines. Style as :meth:`equal_ticks`."""
        return _Mark(self, self._ends(seg, B), "parallel", n, style)


# ---------------------------------------------------------------- geometry
def _circum(a, b, c):
    """The circumcentre and circumradius of $a, b, c$ (ValueError when collinear)."""
    d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]))
    if abs(d) < 1e-12:
        raise ValueError("collinear")
    sa, sb, sc = a @ a, b @ b, c @ c
    o = np.array([(sa * (b[1] - c[1]) + sb * (c[1] - a[1]) + sc * (a[1] - b[1])) / d,
                  (sa * (c[0] - b[0]) + sb * (a[0] - c[0]) + sc * (b[0] - a[0])) / d])
    return o, float(np.hypot(*(a - o)))


def _meet(a, va, b, vb) -> list:
    """The intersections of two objects' values (lines and circles), ordered by x then y."""
    if va is None or vb is None:
        return []
    la, lb = not isinstance(a, _Circle), not isinstance(b, _Circle)
    if la and lb:
        (p, q), (r, s) = va, vb
        d1, d2 = q - p, s - r
        den = d1[0] * d2[1] - d1[1] * d2[0]
        if abs(den) < 1e-12:
            return []
        t = ((r - p)[0] * d2[1] - (r - p)[1] * d2[0]) / den
        return [p + t * d1]
    if not la and not lb:
        (c1, r1), (c2, r2) = va, vb
        d = np.hypot(*(c2 - c1))
        if d < 1e-12 or d > r1 + r2 or d < abs(r1 - r2):
            return []
        x = (d * d + r1 * r1 - r2 * r2) / (2 * d)
        h = np.sqrt(max(r1 * r1 - x * x, 0.0))
        u = (c2 - c1) / d
        m = c1 + x * u
        n = np.array([-u[1], u[0]])
        return [m + h * n, m - h * n]  # left of c1 → c2 first, so the labels stay put as the figure moves
    (p, q), (c, r) = (va, vb) if la else (vb, va)
    d = q - p
    f = p - c
    A, B, C = d @ d, 2 * f @ d, f @ f - r * r
    disc = B * B - 4 * A * C
    if disc < 0 or A < 1e-24:
        return []
    s = np.sqrt(disc)
    return [p + (-B - s) / (2 * A) * d, p + (-B + s) / (2 * A) * d]  # in the line's direction
