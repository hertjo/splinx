r"""Geometric queries on diagram shapes, such as signed distances, closest points and ray hits.

The queries are the signed distance, the closest point, the closest silhouette point (seen from a point), where a
ray first hits a shape (and the normal there), and the distance between two shapes. Style programs call them by
name to place labels, attach arrows and keep shapes apart; the constraint library uses them for general shapes.
Each comes for any shape (``signedDistance(s, p)``) and for raw descriptions (``signedDistanceCircle(c, r, p)``…).
Differentiable where it can be (see :mod:`splinx.diagram.ad`); "no such point" is $(\infty, \infty)$.

The functions here read a shape as a :class:`Geom` (kind and numbers in one coordinate frame); signs and
orientations don't depend on the frame's handedness, so the Style language's frame (y up) and the page's (y down)
give the same answers.
"""
from __future__ import annotations

import math

import numpy as np

from . import ad

__all__ = ["Geom", "FUNCTIONS"]

INF = float("inf")


def _v(x) -> ad.Var:
    if isinstance(x, (list, tuple)):
        return ad.stack([_v(c) for c in x])
    return ad.lift(x)


def _inf2():
    return ad.lift(np.array([INF, INF]))


def _cross(u, v):
    return u[0] * v[1] - u[1] * v[0]


class Geom:
    """A shape reduced to what the queries need, its ``kind`` (circle, ellipse, box, line, poly, group) and its numbers."""

    def __init__(self, kind, **kw):
        self.kind = kind
        self.__dict__.update(kw)


def circle(c, r):
    return Geom("circle", c=_v(c), r=ad.lift(r))


def ellipse(c, rx, ry):
    return Geom("ellipse", c=_v(c), rx=ad.lift(rx), ry=ad.lift(ry))


def box(lo, hi):
    """An axis-aligned box from corner ``lo`` to ``hi``."""
    return Geom("box", lo=_v(lo), hi=_v(hi))


def line(a, b):
    return Geom("line", a=_v(a), b=_v(b))


def poly(points, closed=True):
    P = points if isinstance(points, ad.Var) else ad.stack([_v(p) for p in points])
    return Geom("poly", P=P, closed=bool(closed))


def group(items):
    return Geom("group", items=list(items))


def _box_corners(g):
    lo, hi = g.lo, g.hi
    return ad.stack([lo, ad.stack([hi[0], lo[1]]), hi, ad.stack([lo[0], hi[1]])])


# ---------------------------------------------------------------- signed distance
def _seg(p, a, b):
    ab = b - a
    t = ad.minimum(ad.maximum(ad.dot(p - a, ab) / (ad.dot(ab, ab) + 1e-12), 0.0), 1.0)
    return a + ab * t


def _segments(g):
    P = g.P
    n = len(P.value)
    m = n if g.closed else n - 1
    return [(P[i], P[(i + 1) % n]) for i in range(m)]


def _inside_poly(p, P):
    x, y = p
    inside = False
    n = len(P)
    for i in range(n):
        (ax, ay), (bx, by) = P[i], P[i - 1]
        if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
            inside = not inside
    return inside


def signed_distance(g, p) -> ad.Var:
    p = _v(p)
    if g.kind == "circle":
        return ad.norm(p - g.c) - g.r
    if g.kind == "ellipse":   # a close approximation (exact on the axes and on circles)
        q = p - g.c
        r = ad.stack([g.rx, g.ry])
        k0 = ad.norm(q / r)
        k1 = ad.norm(q / (r * r))
        return k0 * (k0 - 1) / (k1 + 1e-12)
    if g.kind == "box":
        c, h = (g.lo + g.hi) * 0.5, (g.hi - g.lo) * 0.5
        q = ad.abs_(p - c) - h
        outside = ad.norm(ad.maximum(q, 0.0), eps=1e-18)
        return outside + ad.minimum(ad.maximum(q[0], q[1]), 0.0)
    if g.kind == "line":
        return ad.norm(p - _seg(p, g.a, g.b))
    if g.kind == "poly":
        d = None
        for a, b in _segments(g):
            e = ad.norm(p - _seg(p, a, b))
            d = e if d is None else ad.minimum(d, e)
        if g.closed and _inside_poly(p.value, g.P.value):
            d = -d
        return d
    out = None
    for it in g.items:
        e = signed_distance(it, p)
        out = e if out is None else ad.minimum(out, e)
    return out


# ---------------------------------------------------------------- closest point
def closest_point(g, p) -> ad.Var:
    p = _v(p)
    if g.kind == "circle":
        d = p - g.c
        return g.c + d / ad.norm(d) * g.r
    if g.kind == "line":
        return _seg(p, g.a, g.b)
    if g.kind == "box":
        return closest_point(poly(_box_corners(g), True), p)
    if g.kind == "poly":
        best, bd = None, INF
        for a, b in _segments(g):
            q = _seg(p, a, b)
            d = float(np.linalg.norm(q.value - p.value))
            if d < bd:
                best, bd = q, d
        return best
    if g.kind == "ellipse":   # the nearest of fine samples, then exact on its little arc
        t = np.linspace(0, 2 * np.pi, 256, endpoint=False)
        pts = g.c.value + np.c_[float(g.rx.value) * np.cos(t), float(g.ry.value) * np.sin(t)]
        i = int(np.argmin(np.linalg.norm(pts - p.value, axis=1)))
        th = ad.lift(t[i])
        for _ in range(4):   # Newton on the angle (values only: the point keeps its gradient through c, rx, ry)
            th0 = float(th.value)
            x, y = float(g.rx.value) * math.cos(th0), float(g.ry.value) * math.sin(th0)
            dx, dy = -float(g.rx.value) * math.sin(th0), float(g.ry.value) * math.cos(th0)
            qx, qy = g.c.value[0] + x - p.value[0], g.c.value[1] + y - p.value[1]
            f = qx * dx + qy * dy
            fp = dx * dx + dy * dy + qx * (-x) + qy * (-y)
            th = ad.lift(th0 - f / fp if abs(fp) > 1e-12 else th0)
        return g.c + ad.stack([g.rx * ad.cos(th), g.ry * ad.sin(th)])
    best, bd = None, INF
    for it in g.items:
        q = closest_point(it, p)
        d = float(np.linalg.norm(q.value - p.value))
        if d < bd:
            best, bd = q, d
    return best


# ---------------------------------------------------------------- silhouettes
def _corner(p, a, b, c):
    r"""``b`` if it is a silhouette point of the corner a–b–c seen from p, else $(\infty, \infty)$."""
    s = float(_cross(b - a, p - a).value) * float(_cross(c - b, p - b).value)
    return b if s < 0 else _inf2()


def _nearest(p, cands):
    best, bd = _inf2(), INF
    for q in cands:
        d = float(np.linalg.norm(q.value - p.value)) if np.all(np.isfinite(q.value)) else INF
        if d < bd:
            best, bd = q, d
    return best


def _ellipse_silhouette(p0, a0, b0):
    b = b0 / a0
    b2 = b * b
    p = p0 / a0
    x, y = p[0], p[1]
    x2, y2 = x * x, y * y
    d = b2 * x2 + y2
    e = b2 * (x2 - 1) * y2 + y2 * y2
    if float(e.value) < 0:
        return _inf2()
    f, g = b2 * x, b2 * y2
    se = ad.sqrt(e)
    u = ad.stack([a0 * (f - se) / d, a0 * (g + x * b2 * se) / (d * y)])
    v = ad.stack([a0 * (f + se) / d, a0 * (g - x * b2 * se) / (d * y)])
    return _nearest(p0, [u, v])


def closest_silhouette_point(g, p) -> ad.Var:
    p = _v(p)
    if g.kind == "circle":
        return _ellipse_silhouette(p - g.c, g.r, g.r) + g.c
    if g.kind == "ellipse":
        return _ellipse_silhouette(p - g.c, g.rx, g.ry) + g.c
    if g.kind == "line":
        return g.a if float(ad.dot(p - g.a, p - g.a).value) < float(ad.dot(p - g.b, p - g.b).value) else g.b
    if g.kind == "box":
        return closest_silhouette_point(poly(_box_corners(g), True), p)
    if g.kind == "poly":
        P = g.P
        n = len(P.value)
        if g.closed:
            cands = [_corner(p, P[i], P[(i + 1) % n], P[(i + 2) % n]) for i in range(n)]
        else:
            cands = [_corner(p, P[i], P[i + 1], P[i + 2]) for i in range(n - 2)] + [P[0], P[n - 1]]
        return _nearest(p, cands)
    return _nearest(p, [closest_silhouette_point(it, p) for it in g.items])


# ---------------------------------------------------------------- rays
def ray_hit(g, p, v):
    r"""Where a ray first meets a shape, and the unit normal there facing the ray.

    The ray is $p + t v$ for $t \ge 0$. Returns the point and the normal, or two copies of $(\infty, \infty)$ when
    the ray misses ``g``."""
    p, v = _v(p), _v(v)
    none = (_inf2(), _inf2())
    if g.kind in ("circle", "ellipse"):
        r = ad.stack([g.r, g.r]) if g.kind == "circle" else ad.stack([g.rx, g.ry])
        q, w = (p - g.c) / r, v / r                    # the unit circle
        A, B, C = ad.dot(w, w), 2 * ad.dot(q, w), ad.dot(q, q) - 1
        disc = B * B - 4 * A * C
        if float(disc.value) < 0:
            return none
        s = ad.sqrt(disc)
        t0, t1 = (-B - s) / (2 * A), (-B + s) / (2 * A)
        t = t0 if float(t0.value) >= 0 else t1
        if float(t.value) < 0:
            return none
        hit = p + v * t
        n = (hit - g.c) / (r * r)
        n = n / ad.norm(n)
        return hit, (-n if float(ad.dot(n, v).value) > 0 else n)
    if g.kind in ("line", "poly", "box"):
        segs = [(g.a, g.b)] if g.kind == "line" else _segments(g) if g.kind == "poly" else \
            _segments(poly(_box_corners(g), True))
        best, bt = none, INF
        for a, b in segs:
            e = b - a
            den = _cross(v, e)
            if abs(float(den.value)) < 1e-12:
                continue
            t = _cross(a - p, e) / den
            u = _cross(a - p, v) / den
            if float(t.value) >= 0 and -1e-12 <= float(u.value) <= 1 + 1e-12 and float(t.value) < bt:
                n = ad.stack([-e[1], e[0]])
                n = n / ad.norm(n)
                best, bt = (p + v * t, -n if float(ad.dot(n, v).value) > 0 else n), float(t.value)
        return best
    best, bd = none, INF
    for it in g.items:
        h = ray_hit(it, p, v)
        if np.all(np.isfinite(h[0].value)):
            d = float(np.linalg.norm(h[0].value - p.value))
            if d < bd:
                best, bd = h, d
    return best


# ---------------------------------------------------------------- shape distance
def shape_distance(g1, g2) -> ad.Var:
    """The signed distance between two shapes: the gap, or minus how deep they overlap (exact for circles and convex
    polygons; otherwise along the first shape's outline)."""
    if g1.kind == "circle" and g2.kind == "circle":
        return ad.norm(g1.c - g2.c) - g1.r - g2.r
    from .library import _convex_points, _separation
    A, B = _convex_points(g1), _convex_points(g2)
    if A is not None and B is not None:
        return _separation(A, B)
    pts = _outline(g1)
    d = None
    for i in range(len(pts.value)):
        e = signed_distance(g2, pts[i])
        d = e if d is None else ad.minimum(d, e)
    return d


def _outline(g, k=48):
    if g.kind == "circle":
        t = np.linspace(0, 2 * np.pi, k, endpoint=False)
        return g.c + ad.lift(np.c_[np.cos(t), np.sin(t)]) * g.r
    if g.kind == "ellipse":
        t = np.linspace(0, 2 * np.pi, k, endpoint=False)
        return g.c + ad.stack([g.rx * ad.lift(np.cos(t)), g.ry * ad.lift(np.sin(t))]).T
    if g.kind == "box":
        return _box_corners(g)
    if g.kind == "line":
        return ad.stack([g.a, (g.a + g.b) * 0.5, g.b])
    if g.kind == "poly":
        return g.P
    return ad.concat([_outline(it) for it in g.items])


def rect_line_dist(bottomLeft, topRight, start, end):
    return shape_distance(box(bottomLeft, topRight), line(start, end))


# ---------------------------------------------------------------- Penrose's names
def _rect(rect):
    """Raw rectangles of the Style language, given by [topRight, topLeft, bottomLeft, bottomRight] corners (or a Geom)."""
    if isinstance(rect, Geom):
        return rect
    R = _v(rect) if not isinstance(rect, ad.Var) else rect
    lo = ad.stack([ad.amin(R[:, 0], axis=-1), ad.amin(R[:, 1], axis=-1)])
    hi = ad.stack([-ad.amin(-R[:, 0], axis=-1), -ad.amin(-R[:, 1], axis=-1)])
    return box(lo, hi)


FUNCTIONS = {
    "signedDistance": lambda s, p: signed_distance(s, p),
    "signedDistanceRect": lambda rect, p: signed_distance(_rect(rect), p),
    "signedDistanceCircle": lambda c, r, p: signed_distance(circle(c, r), p),
    "signedDistancePolygon": lambda pts, p: signed_distance(poly(pts, True), p),
    "signedDistanceEllipse": lambda c, rx, ry, p: signed_distance(ellipse(c, rx, ry), p),
    "signedDistanceLine": lambda a, b, p: signed_distance(line(a, b), p),
    "signedDistancePolyline": lambda pts, p: signed_distance(poly(pts, False), p),
    "signedDistanceGroup": lambda shapes, p: signed_distance(group(shapes), p),
    "closestPoint": lambda s, p: closest_point(s, p),
    "closestPointCircle": lambda c, r, p: closest_point(circle(c, r), p),
    "closestPointRect": lambda rect, p: closest_point(_rect(rect), p),
    "closestPointLine": lambda a, b, p: closest_point(line(a, b), p),
    "closestPointEllipse": lambda c, rx, ry, p: closest_point(ellipse(c, rx, ry), p),
    "closestPointPoly": lambda pts, closed, p: closest_point(poly(pts, _flag(closed)), p),
    "closestPointGroup": lambda shapes, p: closest_point(group(shapes), p),
    "closestSilhouettePoint": lambda s, p: closest_silhouette_point(s, p),
    "closestSilhouetteDistance": lambda s, p: _dist(closest_silhouette_point(s, p), p),
    "closestSilhouettePointCircle": lambda c, r, p: closest_silhouette_point(circle(c, r), p),
    "closestSilhouettePointEllipse": lambda c, rx, ry, p: closest_silhouette_point(ellipse(c, rx, ry), p),
    "closestSilhouettePointLine": lambda a, b, p: closest_silhouette_point(line(a, b), p),
    "closestSilhouettePointRect": lambda rect, p: closest_silhouette_point(_rect(rect), p),
    "closestSilhouettePointPolyline": lambda pts, p: closest_silhouette_point(poly(pts, False), p),
    "closestSilhouettePointPolygon": lambda pts, p: closest_silhouette_point(poly(pts, True), p),
    "closestSilhouettePointGroup": lambda shapes, p: closest_silhouette_point(group(shapes), p),
    "rayIntersect": lambda s, p, v: ray_hit(s, p, v)[0],
    "rayIntersectCircle": lambda c, r, p, v: ray_hit(circle(c, r), p, v)[0],
    "rayIntersectEllipse": lambda c, rx, ry, p, v: ray_hit(ellipse(c, rx, ry), p, v)[0],
    "rayIntersectLine": lambda a, b, p, v: ray_hit(line(a, b), p, v)[0],
    "rayIntersectRect": lambda rect, p, v: ray_hit(_rect(rect), p, v)[0],
    "rayIntersectPoly": lambda pts, closed, p, v: ray_hit(poly(pts, _flag(closed)), p, v)[0],
    "rayIntersectGroup": lambda shapes, p, v: ray_hit(group(shapes), p, v)[0],
    "rayIntersectDistance": lambda s, p, v: _dist(ray_hit(s, p, v)[0], p),
    "rayIntersectCircleDistance": lambda c, r, p, v: _dist(ray_hit(circle(c, r), p, v)[0], p),
    "rayIntersectEllipseDistance": lambda c, rx, ry, p, v: _dist(ray_hit(ellipse(c, rx, ry), p, v)[0], p),
    "rayIntersectLineDistance": lambda a, b, p, v: _dist(ray_hit(line(a, b), p, v)[0], p),
    "rayIntersectRectDistance": lambda rect, p, v: _dist(ray_hit(_rect(rect), p, v)[0], p),
    "rayIntersectPolyDistance": lambda pts, closed, p, v: _dist(ray_hit(poly(pts, _flag(closed)), p, v)[0], p),
    "rayIntersectGroupDistance": lambda shapes, p, v: _dist(ray_hit(group(shapes), p, v)[0], p),
    "rayIntersectNormal": lambda s, p, v: ray_hit(s, p, v)[1],
    "rayIntersectNormalCircle": lambda c, r, p, v: ray_hit(circle(c, r), p, v)[1],
    "rayIntersectNormalEllipse": lambda c, rx, ry, p, v: ray_hit(ellipse(c, rx, ry), p, v)[1],
    "rayIntersectNormalLine": lambda a, b, p, v: ray_hit(line(a, b), p, v)[1],
    "rayIntersectNormalRect": lambda rect, p, v: ray_hit(_rect(rect), p, v)[1],
    "rayIntersectNormalPoly": lambda pts, closed, p, v: ray_hit(poly(pts, _flag(closed)), p, v)[1],
    "rayIntersectNormalGroup": lambda shapes, p, v: ray_hit(group(shapes), p, v)[1],
    "shapeDistance": lambda a, b: shape_distance(a, b),
    "shapeDistanceCircles": lambda c1, r1, c2, r2: shape_distance(circle(c1, r1), circle(c2, r2)),
    "shapeDistanceRects": lambda r1, r2: shape_distance(_rect(r1), _rect(r2)),
    "shapeDistanceRectLine": lambda rect, a, b: shape_distance(_rect(rect), line(a, b)),
    "shapeDistanceRectlikePolyline": lambda rect, pts: shape_distance(_rect(rect), poly(pts, False)),
    "shapeDistancePolys": lambda p1, p2: shape_distance(poly(p1, True), poly(p2, True)),
    "shapeDistanceRectCircle": lambda rect, c, r: shape_distance(_rect(rect), circle(c, r)),
    "shapeDistancePolyEllipse": lambda pts, c, rx, ry: shape_distance(poly(pts, True), ellipse(c, rx, ry)),
    "shapeDistanceCircleLine": lambda c, r, a, b: shape_distance(circle(c, r), line(a, b)),
    "shapeDistanceLines": lambda a1, b1, a2, b2: shape_distance(line(a1, b1), line(a2, b2)),
    "rectLineDist": rect_line_dist,
}


def _flag(c):
    return bool(float(ad.lift(c).value)) if not isinstance(c, str) else c == "closed"


def _dist(q, p):
    if not np.all(np.isfinite(q.value)):
        return ad.lift(INF)
    return ad.norm(q - _v(p))
