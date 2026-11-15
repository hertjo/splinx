r"""Discrete curves for diagrams, with their tangents, curvatures, lengths, areas, energies and shape constraints.

This module gives the diagram language its curve functions: a polygonal curve's tangents, normals and curvatures,
its length, enclosed area and turning number, offset curves and evolutes, and energies and constraints that shape
it (convex, equilateral, equiangular, elastic). Diagram programs call them by name inside a Style, so a curve can be
asked to be convex or to bend as little as possible while the optimiser lays it out.

Points are an $n \times 2$ (or $n \times 3$) array or a list of points; ``closed`` says whether the last joins the
first. Everything is differentiable (see :mod:`splinx.diagram.ad`) and computed for all points at once.

Discrete curvature comes in the usual flavours (``mode``), with $\theta$ the turning angle at a vertex and
$p_1, p_2, p_3$ the vertex and its neighbours:

* "Angle": the turning angle $\theta$;
* "SteinerLineSegment": $2 \sin(\theta/2)$;
* "SteinerCorner": $2 \tan(\theta/2)$;
* "OsculatingCircle": one over the radius of the circle through three neighbours,
  $2 \sin\theta / \lVert p_3 - p_1 \rVert$ (another common definition uses
  $2 \sin(\theta/2) / \lVert p_3 - p_1 \rVert$, half that on a circle);
* "FiniteDifferences": the change of unit tangent over length.

``elasticEnergy`` is $\sum_i \bigl(2 \sin(\theta_i/2)\bigr)^2 \cdot \tfrac{1}{2} \lVert e_1 \rVert \lVert e_2 \rVert$,
with $e_1, e_2$ the two edges at vertex $i$.
"""
from __future__ import annotations

import math

import numpy as np

from . import ad

__all__ = ["FUNCTIONS", "CONSTRAINTS", "OBJECTIVES"]


def _P(points) -> ad.Var:
    if isinstance(points, ad.Var):
        return points
    if hasattr(points, "pieces"):   # a path: its points
        return ad.concat([p for p, _ in points.pieces])
    return ad.stack([ad.lift(p) if not isinstance(p, (list, tuple)) else ad.stack([ad.lift(c) for c in p])
                     for p in points])


def _closed(c) -> bool:
    return bool(float(ad.lift(c).value)) if not isinstance(c, str) else c == "closed"


def _rows(V, idx):
    return V[np.asarray(idx)]


def _norm(V):
    return ad.norm(V)


def _unit(V):
    return V / _col(_norm(V))


def _col(v):
    return ad.Var(v.value[..., None], [(v, lambda g: np.asarray(g)[..., 0])])


def _cross2(u, v):
    return u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]


def _triples(n, closed):
    i = np.arange(n)
    if closed:
        return (i - 1) % n, i, (i + 1) % n
    return i[:-2], i[1:-1], i[2:]


def _tuples(n, closed):
    i = np.arange(n if closed else n - 1)
    return i, (i + 1) % n


def _angles(P, closed):
    a, b, c = _triples(len(P.value), closed)
    u, v = _rows(P, b) - _rows(P, a), _rows(P, c) - _rows(P, b)
    if P.value.shape[1] == 2:
        return ad.atan2(_cross2(u, v), (u * v).sum(axis=-1)), u, v
    cr = ad.norm(_cross3(u, v))
    return ad.atan2(cr, (u * v).sum(axis=-1)), u, v


def _cross3(u, v):
    return ad.stack([u[:, 1] * v[:, 2] - u[:, 2] * v[:, 1], u[:, 2] * v[:, 0] - u[:, 0] * v[:, 2],
                     u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]]).T


def _curvature(P, closed, mode="Angle"):
    """The discrete curvature at each interior vertex (each vertex, closed)."""
    th, u, v = _angles(P, closed)
    if mode == "Angle":
        return th
    if mode == "SteinerLineSegment":
        return 2 * ad.sin(th * 0.5)
    if mode == "SteinerCorner":
        return 2 * ad.sin(th * 0.5) / ad.cos(th * 0.5)
    if mode == "FiniteDifferences":
        t1, t2 = _unit(u), _unit(v)
        l123 = ad.norm((u + v) * 0.5)
        s = ad.lift(np.sign(th.value))
        return s * ad.norm(t2 - t1) / l123
    w = ad.norm(u + v)   # OsculatingCircle: one over the radius of the circle through the three, 2 sin θ / |p3 − p1|
    return 2 * ad.sin(th) / w


# ---------------------------------------------------------------- measures
def perimeter(points, closed=True):
    P = _P(points)
    a, b = _tuples(len(P.value), _closed(closed))
    return ad.norm(_rows(P, b) - _rows(P, a)).sum()


def signedArea(points, closed=True):
    P = _P(points)
    a, b = _tuples(len(P.value), _closed(closed))
    return _cross2(_rows(P, a), _rows(P, b)).sum() * 0.5


def totalCurvature(points, closed=True, signed=True):
    k = _curvature(_P(points), _closed(closed))
    return k.sum() if signed else ad.abs_(k).sum()


def turningNumber(points, closed=True):
    return totalCurvature(points, closed) / (2 * math.pi)


def isoperimetricRatio(points, closed=True):
    L = perimeter(points, closed)
    return L * L / signedArea(points, closed)


def elasticEnergy(points, closed=True):
    return pElasticEnergy(points, closed, 2)


def pElasticEnergy(points, closed=True, p=2):
    P = _P(points)
    closed = _closed(closed)
    k = _curvature(P, closed, "SteinerLineSegment")
    a, b, c = _triples(len(P.value), closed)
    w = ad.norm(_rows(P, b) - _rows(P, a)) * ad.norm(_rows(P, c) - _rows(P, b)) * 0.5
    return (ad.abs_(k) ** float(p) * w).sum()


def inflectionEnergy(points, closed=True, p=2):
    P = _P(points)
    closed = _closed(closed)
    k = _curvature(P, closed, "SteinerLineSegment")
    a, b = _tuples(len(k.value), closed)
    return (ad.abs_(_rows(k, b) - _rows(k, a)) ** float(p)).sum()


def lengthK(points, closed=True, k=1):
    P = _P(points)
    a, b = _tuples(len(P.value), _closed(closed))
    return (ad.norm(_rows(P, b) - _rows(P, a)) ** float(k)).sum()


def maxCurvature(points, closed=True):
    k = ad.abs_(_curvature(_P(points), _closed(closed), "OsculatingCircle"))
    return -ad.amin(-k, axis=-1)


def centerOfMass(points):
    return _P(points).mean(axis=0)


# ---------------------------------------------------------------- per point
def _pad(V, closed, n):
    """Interior values extended to every point (open: the ends repeat their neighbours)."""
    if closed:
        return V
    return ad.concat([V[0:1], V, V[len(V.value) - 1:len(V.value)]])


def tangentVectors(points, closed=True):
    P = _P(points)
    n = len(P.value)
    i = np.arange(n)
    if _closed(closed):
        a, b = (i - 1) % n, (i + 1) % n
    else:
        a, b = np.clip(i - 1, 0, n - 1), np.clip(i + 1, 0, n - 1)
    return _unit(_rows(P, b) - _rows(P, a))


def normalVectors(points, closed=True):
    P = _P(points)
    if P.value.shape[1] == 2:
        T = tangentVectors(P, closed)
        return ad.stack([-T[:, 1], T[:, 0]]).T
    return principalNormalVectors(P, closed)


def principalNormalVectors(points, closed=True):
    T = tangentVectors(points, closed)
    n = len(T.value)
    i = np.arange(n)
    if _closed(closed):
        a, b = (i - 1) % n, (i + 1) % n
        return _unit(_rows(T, b) - _rows(T, a))
    inner = _unit(_rows(T, i[2:]) - _rows(T, i[:-2]))
    return _pad(inner, False, n)


def binormalVectors(points, closed=True):
    return _cross3(tangentVectors(points, closed), principalNormalVectors(points, closed))


def curvatures(points, closed=True, mode="FiniteDifferences"):
    P = _P(points)
    closed = _closed(closed)
    return _pad(_curvature(P, closed, mode), closed, len(P.value))


def evoluteCurve(points, closed=True):
    r"""Centres of curvature, each point moved $1/\kappa$ along its principal normal."""
    P = _P(points)
    N = principalNormalVectors(P, closed)
    k = ad.abs_(curvatures(P, closed, "FiniteDifferences"))
    return P + N / _col(k)


def offsetCurve(points, closed=True, magnitude=10.0):
    P = _P(points)
    return P + normalVectors(P, closed) * magnitude


def lerpList(xs, t, closed=True):
    r"""The value ``t`` of the way along a list ($t \in [0, n - 1]$, or $[0, n)$ when closed), linearly between neighbours:
    a point gliding along a curve's samples (an extension)."""
    X = _P(xs) if not isinstance(xs, ad.Var) or xs.value.ndim > 1 else xs
    n = len(X.value)
    t = float(ad.lift(t).value)
    t = t % n if _closed(closed) else min(max(t, 0.0), n - 1)
    i = int(math.floor(t))
    j = (i + 1) % n if _closed(closed) else min(i + 1, n - 1)
    f = t - i
    return X[i] * (1 - f) + X[j] * f


def samplePath(path):
    """A path's points, in order (a closed curve's repeated end dropped): curve functions then work on the curve as
    drawn (a spline), not on its control points (an extension)."""
    pieces = path.pieces if hasattr(path, "pieces") else [(_P(path), False)]
    P, closed = pieces[0]
    n = len(P.value)
    if closed and n > 1 and np.allclose(P.value[0], P.value[-1]):
        P = P[0:n - 1]
    return P


FUNCTIONS = {f.__name__: f for f in (samplePath, 
    perimeter, signedArea, totalCurvature, turningNumber, isoperimetricRatio, elasticEnergy, pElasticEnergy,
    inflectionEnergy, lengthK, maxCurvature, centerOfMass, tangentVectors, normalVectors, principalNormalVectors,
    binormalVectors, curvatures, evoluteCurve, offsetCurve, lerpList)}


# ---------------------------------------------------------------- constraints and objectives (0 when they hold)
def _equivalued(x):
    return ((x - x.mean()) ** 2).sum()


def isLocallyConvex(points, closed=True):
    th, _, _ = _angles(_P(points), _closed(closed))
    s = float(np.sign(th.value.sum())) or 1.0
    return (ad.relu(th * -s) ** 2).sum()


def isConvex(points, closed=True):
    tn = turningNumber(points, closed)
    d = ad.abs_(tn) - 1
    return isLocallyConvex(points, closed) + d * d


def isEquilateral(points, closed=True):
    P = _P(points)
    a, b = _tuples(len(P.value), _closed(closed))
    return _equivalued(ad.norm(_rows(P, b) - _rows(P, a)))


def isEquiangular(points, closed=True):
    th, _, _ = _angles(_P(points), _closed(closed))
    return _equivalued(th)


def isRegular(points, closed=True):
    return isEquilateral(points, closed) + isEquiangular(points, closed)


CONSTRAINTS = {f.__name__: f for f in (isLocallyConvex, isConvex, isEquilateral, isEquiangular)}
OBJECTIVES = {f.__name__: f for f in (isEquilateral, isEquiangular, isRegular)}
