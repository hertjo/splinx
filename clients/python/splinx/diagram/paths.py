"""Differentiable paths for diagrams, built from lines, Bézier curves and arcs, plus marks for angles and ticks.

A path is made of lines, quadratic and cubic Bézier curves (with their smooth joins), SVG elliptical arcs and
closing, in one or more pieces. Everything is differentiable (see :mod:`splinx.diagram.ad`), so a path made from
other shapes' points deforms with them and constraints can read it. Curves are sampled into points. A Style program
reaches these helpers through a Path shape's ``d``.

The path helpers of the Style language are here under their names (``pathFromPoints``, ``arc``, ``circularArc``, ``wedge``,
``repeatedArcs``, ``orientedSquare``, ``ticksOnLine``, ``interpolatingSpline``…), with the geometry ones angle marks
and meshes need (``angleBetween``, ``angleFrom``, ``lineLineIntersection``, ``circumcenter``, ``incenter``…).
They work in the Style language's coordinates (y up); arcs follow SVG's flags as read on the screen (y down).
"""
from __future__ import annotations

import math

import numpy as np

from . import ad

__all__ = ["PathData", "PathBuilder", "Seg", "HELPERS"]

CURVE_SAMPLES = 16


class PathData:
    r"""A differentiable path made of pieces, each a pair of points (an $n \times 2$ Var) and a closed flag."""

    def __init__(self, pieces):
        self.pieces = [(ad.lift(p), bool(c)) for p, c in pieces]

    def map(self, f) -> "PathData":
        r"""The same path with ``f`` applied to every piece's points (an $n \times 2$ array to an $n \times 2$ array)."""
        return PathData([(f(p), c) for p, c in self.pieces])

    @property
    def closed(self) -> bool:
        return any(c for _, c in self.pieces)


class Seg:
    """A line segment given by its two ends, as the path helpers read Line shapes."""

    def __init__(self, start, end):
        self.start, self.end = ad.lift(start), ad.lift(end)


def _pt(p) -> ad.Var:
    p = ad.lift(p) if not isinstance(p, (list, tuple)) else ad.stack([ad.lift(c) for c in p])
    return p


def _line(s):
    if isinstance(s, Seg):
        return s.start, s.end
    s = ad.lift(s) if not isinstance(s, (list, tuple)) else s
    return _pt(s[0]), _pt(s[1])


def _unit(v):
    return v / ad.norm(v)


def _cross(u, v):
    return u[0] * v[1] - u[1] * v[0]


def _move(p, d, u):
    return p + u * d


class PathBuilder:
    """Build a path step by step with pen commands, giving a :class:`PathData`.

    The commands are ``moveTo``, ``lineTo``, ``quadraticCurveTo``, ``quadraticCurveJoin``, ``bezierCurveTo``,
    ``cubicCurveJoin``, ``arcTo`` and ``closePath``, as in the Style language."""

    def __init__(self):
        self.pieces: list[list] = []      # each [chunks of points (Vars k × 2), closed]
        self.last_ctrl = None
        self.cur = None

    def _cur(self):
        return self.cur

    def _add(self, pts: ad.Var, last):
        self.pieces[-1][0].append(pts)
        self.cur = last

    def moveTo(self, p):
        p = _pt(p)
        self.pieces.append([[ad.stack([p])], False])
        self.cur, self.last_ctrl = p, None
        return self

    def lineTo(self, p):
        p = _pt(p)
        self._add(ad.stack([p]), p)
        self.last_ctrl = None
        return self

    def _blend(self, ctrl, weights):
        r"""The sum $\sum_i c_i \, w_i(t)$ of control points times weights over the samples, as one array expression ($k \times 2$)."""
        out = None
        for c, w in zip(ctrl, weights):
            term = ad.lift(np.asarray(w, float)[:, None]) * c
            out = term if out is None else out + term
        return out

    def quadraticCurveTo(self, c, p):
        a, c, p = self._cur(), _pt(c), _pt(p)
        t = np.linspace(0, 1, CURVE_SAMPLES + 1)[1:]
        self._add(self._blend((a, c, p), ((1 - t) ** 2, 2 * t * (1 - t), t * t)), p)
        self.last_ctrl = ("q", c)
        return self

    def quadraticCurveJoin(self, p):
        a = self._cur()
        c = a * 2 - self.last_ctrl[1] if self.last_ctrl and self.last_ctrl[0] == "q" else a
        return self.quadraticCurveTo(c, p)

    def bezierCurveTo(self, c1, c2, p):
        a, c1, c2, p = self._cur(), _pt(c1), _pt(c2), _pt(p)
        t = np.linspace(0, 1, CURVE_SAMPLES + 1)[1:]
        s = 1 - t
        self._add(self._blend((a, c1, c2, p), (s ** 3, 3 * s * s * t, 3 * s * t * t, t ** 3)), p)
        self.last_ctrl = ("c", c2)
        return self

    def cubicCurveJoin(self, c2, p):
        a = self._cur()
        c1 = a * 2 - self.last_ctrl[1] if self.last_ctrl and self.last_ctrl[0] == "c" else a
        return self.bezierCurveTo(c1, c2, p)

    def arcTo(self, radius, end, flags=(0, 0, 0)):
        """SVG's elliptical arc to ``end``: ``radius`` (rx, ry), flags (x-rotation in degrees, large arc, sweep),
        read on the screen (y down)."""
        a, b = self._cur(), _pt(end)
        rot, large, sweep = (float(ad.lift(f).value) for f in flags)
        r = _pt(radius) if isinstance(radius, (list, tuple)) or np.ndim(ad.lift(radius).value) else None
        rx, ry = (ad.abs_(r[0]), ad.abs_(r[1])) if r is not None else (ad.abs_(ad.lift(radius)),) * 2
        flip = ad.lift(np.array([1.0, -1.0]))
        p1, p2 = a * flip, b * flip                       # to the screen's orientation
        phi = math.radians(rot)
        cph, sph = math.cos(phi), math.sin(phi)
        h = (p1 - p2) * 0.5
        x1p = h[0] * cph + h[1] * sph
        y1p = -h[0] * sph + h[1] * cph
        lam = (x1p * x1p) / (rx * rx + 1e-12) + (y1p * y1p) / (ry * ry + 1e-12)
        if lam.value > 1:                                 # radii too small: scaled up just enough
            s = ad.sqrt(lam)
            rx, ry = rx * s, ry * s
        num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
        den = rx * rx * y1p * y1p + ry * ry * x1p * x1p + 1e-12
        coef = ad.sqrt(ad.maximum(num / den, 0.0)) * (1.0 if large != sweep else -1.0)
        cxp, cyp = coef * rx * y1p / ry, -coef * ry * x1p / rx
        m = (p1 + p2) * 0.5
        cx, cy = cxp * cph - cyp * sph + m[0], cxp * sph + cyp * cph + m[1]
        ux, uy = (x1p - cxp) / rx, (y1p - cyp) / ry
        vx, vy = (-x1p - cxp) / rx, (-y1p - cyp) / ry
        th1 = ad.atan2(uy, ux)
        dth = ad.atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        if sweep == 0 and dth.value > 0:
            dth = dth - 2 * math.pi
        elif sweep == 1 and dth.value < 0:
            dth = dth + 2 * math.pi
        n = max(6, int(np.ceil(abs(float(dth.value)) / (2 * math.pi) * 48)))
        th = th1 + dth * ad.lift(np.linspace(0, 1, n + 1)[1:])      # every sample at once
        co, si = ad.cos(th), ad.sin(th)
        x = rx * co * cph - ry * si * sph + cx
        y = rx * co * sph + ry * si * cph + cy
        self._add(ad.stack([x, -y]).T, b)                     # back to y up
        self.last_ctrl = None
        return self

    def closePath(self):
        self.pieces[-1][1] = True
        return self

    def getPath(self) -> PathData:
        return PathData([(ad.concat(ch) if len(ch) > 1 else ch[0], closed) for ch, closed in self.pieces])


# ---------------------------------------------------------------- Penrose's path helpers
def pathFromPoints(pathType, pts):
    pts = list(_rows(pts))
    b = PathBuilder().moveTo(pts[0])
    for p in pts[1:]:
        b.lineTo(p)
    return (b.closePath() if pathType == "closed" else b).getPath()


def quadraticCurveFromPoints(pathType, pts):
    start, cp, second, *tail = _rows(pts)
    b = PathBuilder().moveTo(start).quadraticCurveTo(cp, second)
    for p in tail:
        b.quadraticCurveJoin(p)
    return (b.closePath() if pathType == "closed" else b).getPath()


def interpolateQuadraticFromPoints(pathType, p0, p1, p2):
    p0, p1, p2 = _pt(p0), _pt(p1), _pt(p2)
    b = PathBuilder().moveTo(p0).quadraticCurveTo(p1 * 2 - (p0 + p2) * 0.5, p2)
    return (b.closePath() if pathType == "closed" else b).getPath()


def cubicCurveFromPoints(pathType, pts):
    start, c1, c2, second, *tail = _rows(pts)
    b = PathBuilder().moveTo(start).bezierCurveTo(c1, c2, second)
    for i in range(0, len(tail) - 1, 2):
        b.cubicCurveJoin(tail[i], tail[i + 1])
    return (b.closePath() if pathType == "closed" else b).getPath()


def interpolatingSpline(pathType, points, tension=0.25):
    """A Catmull–Rom spline through ``points`` (``tension`` 0: straight, 0.25 the default)."""
    P = list(_rows(points))
    n = len(P)
    T = [(P[(j + 1) % n] - P[(j - 1) % n]) * tension for j in range(n)]
    if pathType == "open":
        T[0], T[-1] = (P[1] - P[0]) * tension, (P[-1] - P[-2]) * tension
    b = PathBuilder().moveTo(P[0])
    for i in range(n - 1 if pathType == "open" else n):
        j = (i + 1) % n
        b.bezierCurveTo(P[i] + T[i], P[j] - T[j], P[j])
    return (b.closePath() if pathType == "closed" else b).getPath()


catmullRom = interpolatingSpline


def arc(pathType, start, end, radius, rotation=0.0, largeArc=0.0, arcSweep=0.0):
    b = PathBuilder().moveTo(start).arcTo(radius, end, (rotation, largeArc, arcSweep))
    return (b.closePath() if pathType == "closed" else b).getPath()


def circularArc(pathType, center, r, theta0, theta1):
    r"""The arc $c + r(\cos t, \sin t)$ about the centre $c$, for $t$ from ``theta0`` to ``theta1`` (radians;
    "closed": a pie slice)."""
    c, r = _pt(center), ad.lift(r)
    t0, t1 = ad.lift(theta0), ad.lift(theta1)
    n = max(6, int(np.ceil(abs(float(t1.value - t0.value)) / (2 * math.pi) * 48)))
    t = t0 + (t1 - t0) * ad.lift(np.linspace(0, 1, n + 1))
    P = ad.stack([ad.cos(t) * r, ad.sin(t) * r]).T + c
    b = PathBuilder()
    b.pieces.append([[P], False])
    b.cur = P[n]
    if pathType == "closed":
        b.lineTo(c).closePath()
    return b.getPath()


def wedge(center, start, end, radius, rotation=0.0, largeArc=0.0, arcSweep=0.0):
    """An arc from ``start`` to ``end`` joined to ``center`` and closed: a filled angle mark."""
    return PathBuilder().moveTo(start).arcTo(radius, end, (rotation, largeArc, arcSweep)).lineTo(center) \
        .closePath().getPath()


def repeatedArcs(innerStart, innerEnd, outerStart, outerEnd, innerRadius, repeat, spacing, arcSweep=0.0):
    """``repeat`` concentric arcs ``spacing`` apart (equal angles marked twice, three times…)."""
    s, e = _pt(innerStart), _pt(innerEnd)
    ds, de = _unit(_pt(outerStart) - s), _unit(_pt(outerEnd) - e)
    r = _pt(innerRadius) if isinstance(innerRadius, (list, tuple)) else ad.lift(innerRadius)
    b = PathBuilder()
    for _ in range(int(float(ad.lift(repeat).value))):
        b.moveTo(s).arcTo(r, e, (0, 0, arcSweep))
        s, e, r = _move(s, spacing, ds), _move(e, spacing, de), r + spacing
    return b.getPath()


def orientedSquare(s1, s2, intersection, len_):
    """A right-angle mark: a square of side ``len_`` in the corner where segments ``s1`` and ``s2`` meet."""
    (a1, b1), (a2, b2) = _line(s1), _line(s2)
    dR, dL = _unit(b1 - a1), _unit(b2 - a2)
    pL, pR = _move(a1, len_, dL), _move(a1, len_, dR)
    pLR = pL + dR * len_
    return PathBuilder().moveTo(pL).lineTo(pLR).lineTo(pR).lineTo(intersection).closePath().getPath()


def rightAngleMark(vertex, a, b, size=10.0):
    """A right-angle mark at ``vertex`` between the directions to ``a`` and ``b`` (an open corner)."""
    v = _pt(vertex)
    u, w = _unit(_pt(a) - v) * size, _unit(_pt(b) - v) * size
    return PathBuilder().moveTo(v + u).lineTo(v + u + w).lineTo(v + w).getPath()


def angleMark(vertex, a, b, r=18.0, closed=False):
    """An arc marking the angle at ``vertex`` from the direction to ``a`` to the direction to ``b`` (the smaller
    one; ``closed``: a filled wedge)."""
    v = _pt(vertex)
    u, w = _pt(a) - v, _pt(b) - v
    t0 = ad.atan2(u[1], u[0])
    t1 = t0 + ad.atan2(_cross(u, w), ad.dot(u, w))
    return circularArc("closed" if closed else "open", v, r, t0, t1)


def ticksOnLine(pt1, pt2, spacing, numTicks, tickLength):
    """``numTicks`` short ticks across the middle of a segment (equal lengths marked)."""
    p1, p2 = _pt(pt1), _pt(pt2)
    n = int(float(ad.lift(numTicks).value))
    mults = [spacing / 2] if n % 2 == 0 else [0.0]
    m = 1.0
    for i in range(1, n):
        if n % 2 == 0 and i == 1:
            m = -m
        mults.append(mults[i - 1] + (spacing * (-i * m) if i % 2 == 0 else spacing * (i * m)))
    u = _unit(p2 - p1)
    nd = -ad.stack([-u[1], u[0]])
    mid = (p1 + p2) * 0.5
    b = PathBuilder()
    for k in mults:
        b.moveTo(_move(_move(mid, tickLength, nd), k, u)).lineTo(_move(_move(mid, tickLength, -nd), k, u))
    return b.getPath()


def chevron(s1, padding):
    """A chevron at a segment's midpoint pointing along it (edges identified with each other)."""
    a, b = _line(s1)
    d = _unit(b - a)
    c = (a + b) * 0.5
    return [_move(c, padding, _rot(d, 135)), c, _move(c, padding, _rot(d, 225))]


def _rot(v, deg):
    t = math.radians(deg)
    return ad.stack([v[0] * math.cos(t) - v[1] * math.sin(t), v[0] * math.sin(t) + v[1] * math.cos(t)])


def midpointOffset(s1, padding):
    a, b = _line(s1)
    d = _unit(b - a)
    return (a + b) * 0.5 + ad.stack([-d[1], d[0]]) * padding


def unitMark(s1, s2, padding):
    (a1, b1), (a2, b2) = _line(s1), _line(s2)
    nd = -_unit(b2 - a2)
    return [_move(a1, padding, nd), _move(b1, padding, nd)]


def innerPointOffset(pt1, pt2, pt3, padding):
    p1, p2, p3 = _pt(pt1), _pt(pt2), _pt(pt3)
    u1 = _unit(p2 - p1)
    nd = -ad.stack([-u1[1], u1[0]])
    ref = _move(p1, padding, u1)
    xp, xn = _move(ref, padding, nd), _move(ref, padding, -nd)
    endpt = _move(p1, padding, _unit(p3 - p1))
    return xp if float(ad.dot(u1, _unit(xp - endpt)).value) > 0.95 else xn


def ptOnLine(p1, p2, r):
    p1, p2 = _pt(p1), _pt(p2)
    return p1 + _unit(p2 - p1) * r


def angleBetween(u, v):
    r"""The unsigned angle between two vectors, in $[0, \pi]$."""
    u, v = _pt(u), _pt(v)
    return ad.abs_(ad.atan2(_cross(u, v), ad.dot(u, v)))


def angleFrom(u, v):
    r"""The signed angle from ``u`` to ``v``, in $[-\pi, \pi]$, counter-clockwise positive."""
    u, v = _pt(u), _pt(v)
    return ad.atan2(_cross(u, v), ad.dot(u, v))


def lineLineIntersection(a0, a1, b0, b1):
    a0, a1, b0, b1 = _pt(a0), _pt(a1), _pt(b0), _pt(b1)
    da, db = a1 - a0, b1 - b0
    t = _cross(b0 - a0, db) / (_cross(da, db) + 1e-12)
    return a0 + da * t


def barycenter(a, b, c):
    return (_pt(a) + _pt(b) + _pt(c)) * (1 / 3)


def circumcenter(a, b, c):
    a, b, c = _pt(a), _pt(b), _pt(c)
    ab, ac = b - a, c - a
    d = 2 * _cross(ab, ac) + 1e-12
    nab, nac = ad.dot(ab, ab), ad.dot(ac, ac)
    return a + ad.stack([ac[1] * nab - ab[1] * nac, ab[0] * nac - ac[0] * nab]) / d


def circumradius(a, b, c):
    return ad.norm(circumcenter(a, b, c) - _pt(a))


def incenter(a, b, c):
    a, b, c = _pt(a), _pt(b), _pt(c)
    la, lb, lc = ad.norm(b - c), ad.norm(c - a), ad.norm(a - b)
    return (a * la + b * lb + c * lc) / (la + lb + lc)


def inradius(a, b, c):
    a, b, c = _pt(a), _pt(b), _pt(c)
    la, lb, lc = ad.norm(b - c), ad.norm(c - a), ad.norm(a - b)
    s = (la + lb + lc) * 0.5
    return ad.sqrt(ad.maximum((s - la) * (s - lb) * (s - lc) / s, 1e-12))


def _rows(pts):
    if isinstance(pts, (list, tuple)):
        return [_pt(p) for p in pts]
    pts = ad.lift(pts)
    return [pts[i] for i in range(len(pts.value))]


def concatenatePaths(paths):
    return PathData([pc for p in paths for pc in p.pieces])


def joinPaths(paths):
    pts = ad.concat([p.pieces[0][0] for p in paths])
    return PathData([(pts, False)])


def firstPoint(p):
    return p.pieces[0][0][0] if isinstance(p, PathData) else _rows(p)[0]


def lastPoint(p):
    return p.pieces[-1][0][-1] if isinstance(p, PathData) else _rows(p)[-1]


def averagePoint(p):
    P = ad.concat([q for q, _ in p.pieces]) if isinstance(p, PathData) else ad.stack(_rows(p))
    return P.mean(axis=0)


HELPERS = {f.__name__: f for f in (
    pathFromPoints, quadraticCurveFromPoints, interpolateQuadraticFromPoints, cubicCurveFromPoints,
    interpolatingSpline, arc, circularArc, wedge, repeatedArcs, orientedSquare, ticksOnLine, chevron, midpointOffset,
    unitMark, innerPointOffset, ptOnLine, angleBetween, angleFrom, lineLineIntersection, barycenter, circumcenter,
    circumradius, incenter, inradius, concatenatePaths, joinPaths, firstPoint, lastPoint, averagePoint,
    rightAngleMark, angleMark)}
HELPERS["catmullRom"] = catmullRom
