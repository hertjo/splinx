r"""The library of named constraints and objectives that diagrams use to say how their shapes relate.

These are the relations behind ``D.ensure(name, …)`` and ``D.encourage(name, …)`` and behind ``ensure`` and
``encourage`` in a Style program, under the names the Style language uses, so programs read the same in both. The
tables ``CONSTRAINTS`` and ``OBJECTIVES`` map each name to its function.

A **constraint** $f$ returns its violation: a value (or vector of values) that is $\le 0$ exactly when it holds;
the optimiser drives $\max(0, f)^2$ to zero. An **objective** returns an energy $\ge 0$ that the optimiser makes
small.
Arguments are shapes, numbers, points or the values of shape parameters (``A.center``, ``A.r``). Any two kinds of shape
work together: the general cases use each shape's signed distance and boundary samples, and circles, rectangles and
text have exact fast paths.
"""
from __future__ import annotations

import numpy as np

from . import ad
from .shapes import Circle, Shape

__all__ = ["CONSTRAINTS", "OBJECTIVES"]


def _is_circle(s):
    return isinstance(s, Circle)


def _is_box(s):
    """Shapes the axis-aligned box describes exactly (rectangles, text, equations)."""
    return type(s).__name__ in ("Rect", "Text", "Equation")


def _val(x) -> ad.Var:
    return x.center_v() if isinstance(x, Shape) else ad.lift(x)


def _dist(a, b) -> ad.Var:
    return ad.norm(_val(a) - _val(b))


def _unit(v: np.ndarray) -> np.ndarray:
    n = np.linalg.norm(v)
    return v / n if n > 1e-9 else np.array([1.0, 0.0])


# ---------------------------------------------------------------- constraints (≤ 0 when they hold)
def contains(a: Shape, b: Shape, pad: float = 0.0):
    """``b`` lies inside ``a``, at least ``pad`` from its edge."""
    if _is_circle(a) and _is_circle(b):
        return _dist(a, b) + b.v("r") + pad - a.v("r")
    if _is_box(a) and (_is_box(b) or _is_circle(b)):
        A, B = a.bbox_v(), b.bbox_v()
        return ad.concat([A[0:2] - B[0:2] + pad, B[2:4] - A[2:4] + pad])
    return a.sdf_v(b.boundary_v()) + pad


def _convex(s):
    r"""A closed convex path's corners ($n \times 2$), else None."""
    if getattr(s, "kind", None) != "path":
        return None
    pieces = s.pieces()
    if len(pieces) != 1 or not pieces[0][1] or len(pieces[0][0].value) < 3:
        return None
    P = pieces[0][0]
    e = np.roll(P.value, -1, 0) - P.value
    turn = e[:, 0] * np.roll(e, -1, 0)[:, 1] - e[:, 1] * np.roll(e, -1, 0)[:, 0]
    turn = turn[np.abs(turn) > 1e-9]
    return P if len(turn) and (np.all(turn > 0) or np.all(turn < 0)) else None


def _convex_points(g):
    r"""A query shape's corners ($n \times 2$) if it is a convex polygon or a box, else None."""
    if g.kind == "box":
        from .queries import _box_corners
        return _box_corners(g)
    if g.kind != "poly" or not g.closed or len(g.P.value) < 3:
        return None
    e = np.roll(g.P.value, -1, 0) - g.P.value
    turn = e[:, 0] * np.roll(e, -1, 0)[:, 1] - e[:, 1] * np.roll(e, -1, 0)[:, 0]
    turn = turn[np.abs(turn) > 1e-9]
    return g.P if len(turn) and (np.all(turn > 0) or np.all(turn < 0)) else None


def _expand(v, axis):
    """``v`` with a new axis (for broadcasting), keeping the gradient."""
    return ad.Var(np.expand_dims(v.value, axis), [(v, lambda g: np.asarray(g).sum(axis))])


def _separation(A, B):
    """The signed separation of two convex polygons (separating axes): the gap between them, or minus how deep
    they overlap. Exact, and differentiable almost everywhere."""
    def side(P, Q):
        E = ad.concat([P[1:], P[0:1]]) - P                                    # edges
        N = ad.stack([E[:, 1], -E[:, 0]]).T                                   # their normals
        inward = float(np.dot(N.value[0], P.value.mean(0) - P.value[0])) > 0
        N = N * (-1.0 if inward else 1.0) / _expand(ad.norm(N), 1)           # outward, unit
        D = _expand(Q, 0) - _expand(P, 1)                                     # n × m × 2
        proj = (D * _expand(N, 1)).sum(axis=-1)                               # n × m
        return -ad.amin(-ad.amin(proj, axis=-1), axis=-1)                     # max over edges of min over Q
    return ad.maximum(side(A, B), side(B, A))


def disjoint(a: Shape, b: Shape, pad: float = 0.0):
    """``a`` and ``b`` don't overlap, at least ``pad`` apart."""
    if _is_circle(a) and _is_circle(b):
        return a.v("r") + b.v("r") + pad - _dist(a, b)
    A, B = _convex(a), _convex(b)
    if A is not None and B is not None:   # two convex polygons: exactly
        return pad - _separation(A, B)
    if _is_box(a) and _is_box(b):
        A, B = a.bbox_v(), b.bbox_v()
        ox = ad.minimum(A[2], B[2]) - ad.maximum(A[0], B[0]) + pad
        oy = ad.minimum(A[3], B[3]) - ad.maximum(A[1], B[1]) + pad
        return ad.minimum(ox, oy)
    return ad.concat([pad - a.sdf_v(b.boundary_v()), pad - b.sdf_v(a.boundary_v())])


def overlapping(a: Shape, b: Shape, pad: float = 0.0):
    """``a`` and ``b`` overlap by at least ``pad``."""
    if _is_circle(a) and _is_circle(b):
        return _dist(a, b) - (a.v("r") + b.v("r")) + pad
    d = a.sdf_v(b.boundary_v())
    return d[int(np.argmin(d.value))] + pad


def touching(a: Shape, b: Shape, pad: float = 0.0):
    """``a`` and ``b`` just touch (``pad`` apart)."""
    if _is_circle(a) and _is_circle(b):
        g = _dist(a, b) - (a.v("r") + b.v("r")) - pad
    else:
        d = a.sdf_v(b.boundary_v())
        g = d[int(np.argmin(d.value))] - pad
    return ad.stack([g, -g])


def equal(x, y):
    d = ad.lift(x) - ad.lift(y)
    return ad.concat([d, -d])


def lessThan(x, y, pad: float = 0.0):
    return ad.lift(x) - ad.lift(y) + pad


def greaterThan(x, y, pad: float = 0.0):
    return ad.lift(y) - ad.lift(x) + pad


def inRange(x, lo, hi):
    x = ad.lift(x)
    return ad.concat([lo - x, x - hi])


def atDist(a: Shape, b: Shape, dist: float):
    """The gap between ``a`` and ``b`` is exactly ``dist``."""
    return touching(a, b, dist)


def smallerThan(a: Shape, b: Shape, ratio: float = 1.0):
    return a.size_v() - b.size_v() * ratio


def maxSize(a: Shape, s: float):
    return a.size_v() - s


def minSize(a: Shape, s: float):
    return s - a.size_v()


def onCanvas(a: Shape, canvas, pad: float = 0.0):
    """``a`` stays inside the canvas box (x0, y0, x1, y1)."""
    B = a.bbox_v()
    x0, y0, x1, y1 = canvas
    return ad.concat([x0 + pad - B[0:1], y0 + pad - B[1:2], B[2:3] - x1 + pad, B[3:4] - y1 + pad])


def _dir(l) -> ad.Var:
    return l.v("end") - l.v("start")


def perpendicular(l1, l2, r=None):
    """Two lines at right angles, or three points, with $q - p$ perpendicular to $r - p$."""
    if r is not None:
        q, p, r = _val(l1), _val(l2), _val(r)
        a, b = q - p, r - p
    else:
        a, b = _dir(l1), _dir(l2)
    g = ad.dot(a, b) / (ad.norm(a) * ad.norm(b))
    return ad.stack([g - 0.01, -g - 0.01])


def parallel(l1, l2):
    a, b = _dir(l1), _dir(l2)
    g = (a[0] * b[1] - a[1] * b[0]) / (ad.norm(a) * ad.norm(b))
    return ad.stack([g - 0.01, -g - 0.01])


def collinear(p, q, r):
    """Three points (or shapes' centres) on one line."""
    p, q, r = _val(p), _val(q), _val(r)
    u, v = q - p, r - p
    g = (u[0] * v[1] - u[1] * v[0]) / (ad.norm(u) * ad.norm(v))
    return ad.stack([g - 0.01, -g - 0.01])


def notCrossing(l1, l2, pad: float = 0.0):
    """Two lines (or arrows) don't cross: their sample points keep ``pad`` from each other."""
    return pad - l1.sdf_v(l2.boundary_v())


def outsideOf(a: Shape, b: Shape, pad: float = 0.0):
    return disjoint(a, b, pad)


def above(a: Shape, b: Shape, pad: float = 0.0):
    """``a`` wholly above ``b``."""
    return a.bbox_v()[3] - b.bbox_v()[1] + pad


def below(a: Shape, b: Shape, pad: float = 0.0):
    return b.bbox_v()[3] - a.bbox_v()[1] + pad


def leftOf(a: Shape, b: Shape, pad: float = 0.0):
    return a.bbox_v()[2] - b.bbox_v()[0] + pad


def rightOf(a: Shape, b: Shape, pad: float = 0.0):
    return b.bbox_v()[2] - a.bbox_v()[0] + pad


CONSTRAINTS = {f.__name__: f for f in (contains, disjoint, overlapping, touching, equal, lessThan, greaterThan, inRange,
                                       atDist, smallerThan, maxSize, minSize, onCanvas, perpendicular, parallel,
                                       collinear, notCrossing, outsideOf, above, below, leftOf, rightOf)}


# ---------------------------------------------------------------- objectives (≥ 0, made small)
def near(a, b, offset: float = 0.0):
    """``a``'s centre near ``b`` (``offset`` from ``b``'s boundary when ``b`` is a shape, else from the point)."""
    if isinstance(b, Shape):
        return (b.sdf_v(_val(a)) - offset) ** 2
    return (_dist(a, b) - offset) ** 2


def nearPt(a, p):
    return ((_val(a) - ad.lift(np.asarray(p, float))) ** 2).sum()


def sameCenter(a, b):
    return ((_val(a) - _val(b)) ** 2).sum()


def repel(a, b, weight: float = 1.0, scale: float = 100.0):
    """Push ``a`` and ``b`` apart (a soft inverse square)."""
    return weight * scale ** 4 / ((((_val(a) - _val(b)) ** 2).sum() + 1.0))


def repelPt(a, p, weight: float = 1.0, scale: float = 100.0):
    return repel(a, np.asarray(p, float), weight, scale)


def notTooClose(a: Shape, b: Shape, pad: float = 10.0):
    """Soft: keep at least ``pad`` between ``a`` and ``b``."""
    return (ad.relu(disjoint(a, b, pad)) ** 2).sum()


def centerArrow(arrow, a: Shape, b: Shape, gap: float = 6.0):
    """The arrow runs from ``a`` to ``b``: its ends just outside each, on the line between their centres."""
    ca, cb = a.center_v(), b.center_v()
    u = _unit(cb.value - ca.value)
    start = ca + ad.lift(u) * (a.extent_v(u) + gap)
    end = cb - ad.lift(u) * (b.extent_v(-u) + gap)
    return ((arrow.v("start") - start) ** 2).sum() + ((arrow.v("end") - end) ** 2).sum()


def centerLabel(label, shape: Shape, offset=(0.0, 0.0)):
    """A label at its shape's centre (plus ``offset``)."""
    return ((_val(label) - (shape.center_v() + ad.lift(np.asarray(offset, float)))) ** 2).sum()


def labelNear(label, shape: Shape, gap: float = 6.0):
    """A label just outside its shape: its box ``gap`` from the shape's edge."""
    d = shape.sdf_v(label.center_v()) - (label.size_v() * 0.7 + gap)
    return d ** 2


def encourageAbove(a, b, pad: float = 0.0):
    return ad.relu(above(a, b, pad)) ** 2


def encourageBelow(a, b, pad: float = 0.0):
    return ad.relu(below(a, b, pad)) ** 2


def encourageLeftOf(a, b, pad: float = 0.0):
    return ad.relu(leftOf(a, b, pad)) ** 2


def encourageRightOf(a, b, pad: float = 0.0):
    return ad.relu(rightOf(a, b, pad)) ** 2


def minimal(x):
    return ad.lift(x)


def maximal(x, scale: float = 1e4):
    return scale / (ad.lift(x) + 1.0)


def equalSoft(x, y):
    return ((ad.lift(x) - ad.lift(y)) ** 2).sum()


def horizontal(l):
    d = _dir(l)
    return d[1] ** 2


def vertical(l):
    d = _dir(l)
    return d[0] ** 2


OBJECTIVES = {
    "near": near, "nearPt": nearPt, "sameCenter": sameCenter, "repel": repel, "repelPt": repelPt,
    "notTooClose": notTooClose, "centerArrow": centerArrow, "centerLabel": centerLabel, "labelNear": labelNear,
    "above": encourageAbove, "below": encourageBelow, "leftOf": encourageLeftOf, "rightOf": encourageRightOf,
    "minimal": minimal, "maximal": maximal, "equal": equalSoft, "horizontal": horizontal, "vertical": vertical,
}

# Penrose's curve constraints and objectives (convex, equilateral, equiangular, regular): see splinx.diagram.curves
from .curves import CONSTRAINTS as _CURVE_CONSTRAINTS, OBJECTIVES as _CURVE_OBJECTIVES   # noqa: E402

CONSTRAINTS.update(_CURVE_CONSTRAINTS)
OBJECTIVES.update(_CURVE_OBJECTIVES)


# ---------------------------------------------------------------- the rest of Penrose's constraints and objectives
def collinearOrdered(c1, c2, c3):
    """Three points on a line, in this order (c2 between c1 and c3)."""
    a, b, c = _val(c1), _val(c2), _val(c3)
    return ad.norm(a - b) + ad.norm(b - c) - ad.norm(a - c) - 0.01


def contains1D(i1, i2):
    """The interval $[l_1, r_1]$ contains $[l_2, r_2]$."""
    (l1, r1), (l2, r2) = i1, i2
    return ad.stack([ad.lift(l1) - l2, ad.lift(r2) - r1])


def disjointScalar(c, left, right):
    """The number $c$ lies outside the interval from ``left`` to ``right``."""
    c, lo, hi = ad.lift(c), ad.lift(left), ad.lift(right)
    return ad.minimum(c - lo, hi - c)


def disjointIntervals(s1, s2):
    """Two horizontal segments whose x-ranges don't overlap."""
    a0, a1 = s1.v("start")[0], s1.v("end")[0]
    b0, b1 = s2.v("start")[0], s2.v("end")[0]
    return ad.minimum(ad.maximum(a0, a1), ad.maximum(b0, b1)) - ad.maximum(ad.minimum(a0, a1), ad.minimum(b0, b1))


def lessThanSq(x, y):
    return ad.lift(x) - y


def greaterThanSq(x, y):
    return ad.lift(y) - x


def _point_in(shape, p, pad=0.0):
    return shape.sdf_v(_val(p)) + pad


def _distribute(shapes, padding, axis, forward):
    shapes = list(shapes) if forward else list(shapes)[::-1]
    gaps = []
    for a, b in zip(shapes, shapes[1:]):
        gaps.append(ad.abs_(a.bbox_v()[2 + axis] + padding - b.bbox_v()[axis]))
    out = gaps[0]
    for g in gaps[1:]:
        out = out + g
    return out - 0.25


def distributeHorizontally(shapes, padding=0.0, leftToRight=True):
    """Shapes in a row, ``padding`` apart (left to right)."""
    return _distribute(shapes, padding, 0, bool(leftToRight))


def distributeVertically(shapes, padding=0.0, topToBottom=True):
    """Shapes in a column, ``padding`` apart, from the top down (in the Style language's frame, y up)."""
    return _distribute(shapes, padding, 1, bool(topToBottom))


CONSTRAINTS.update({f.__name__: f for f in (collinearOrdered, contains1D, disjointScalar, disjointIntervals,
                                             lessThanSq, greaterThanSq, distributeHorizontally,
                                             distributeVertically)})
CONSTRAINTS.update({
    "containsCircles": contains, "containsPolys": contains, "containsPolyCircle": contains,
    "containsCirclePoly": contains, "containsCircleRect": contains, "containsRectCircle": contains,
    "containsRects": contains, "containsPolyPoint": _point_in, "containsCirclePoint": _point_in,
    "overlappingEllipses": overlapping, "overlappingCircleEllipse": overlapping,
})


def _center(s):
    return s.center_v() if hasattr(s, "center_v") else _val(s)


def inDirection(p, pRef, direction, offset):
    """p sits ``offset`` from pRef along ``direction``."""
    d = _val(direction)
    return (ad.dot(_val(p) - _val(pRef), d / ad.norm(d)) - offset) ** 2


def leftwards(left, right, offset=100.0):
    """``left`` about ``offset`` to the left of ``right``."""
    return (_center(right)[0] - _center(left)[0] - offset) ** 2


def rightwards(right, left, offset=100.0):
    """``right`` about ``offset`` to the right of ``left``."""
    return (_center(right)[0] - _center(left)[0] - offset) ** 2


def nearVec(v1, v2, offset=0.0):
    d = _val(v1) - _val(v2)
    return ad.dot(d, d) - float(offset) ** 2


def nonDegenerateAngle(s0, s1, s2, strength=20.0, range_=10.0):
    """The angle at ``s1`` kept away from 0° and 180°."""
    c0, c1, c2 = _center(s0), _center(s1), _center(s2)
    a, b = c0 - c1, c2 - c1
    cos = ad.abs_(ad.dot(a, b) / (ad.norm(a) * ad.norm(b)))
    return cos * strength if float(cos.value) >= range_ * np.pi / 180 else ad.lift(0.0)


def pointLineDist(point, s1, padding=0.0):
    p = _val(point)
    a, b = s1.v("start"), s1.v("end")
    ab = b - a
    t = ad.minimum(ad.maximum(ad.dot(p - a, ab) / (ad.dot(ab, ab) + 1e-12), 0.0), 1.0)
    return (ad.norm(p - (a + ab * t)) - padding) ** 2


def repelScalar(c, d):
    return 1 / ((ad.lift(c) - d) ** 2 + 1e-6)


def centerLabelAbove(s1, s2, w=1.0):
    """A label centred just above a line's middle."""
    m = (s1.v("start") + s1.v("end")) * 0.5
    b = s2.bbox_v()
    tx, ty, h = (b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5, b[3] - b[1]
    return ((m[0] - tx) ** 2 + (m[1] - h * 1.1 - ty) ** 2) * w


def _greater(x, y):
    return ad.relu(ad.lift(y) - x) ** 2


def _less(x, y):
    return ad.relu(ad.lift(x) - y) ** 2


OBJECTIVES.update({f.__name__: f for f in (inDirection, leftwards, rightwards, nearVec, pointLineDist, repelScalar,
                                            centerLabelAbove)})
OBJECTIVES.update({"nonDegenerateAngle": nonDegenerateAngle, "greaterThan": _greater, "lessThan": _less})
