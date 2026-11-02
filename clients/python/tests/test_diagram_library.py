"""Penrose's whole function library in diagrams: every computation, constraint and objective by its name; the
geometric queries; random values sampled once; colours; and the walk-on-spheres trio built from them."""
import os
import time

import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram import ad, queries as Q
from splinx.diagram.lang import COMPUTE, RANDOM
from splinx.diagram.library import CONSTRAINTS, OBJECTIVES

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "trios")

PENROSE_COMPUTE = """makePath get rgba selectColor hsva none oneBasedElement setOpacity sampleColor TeXify repeat
noClip clip bboxPts rectPts acosh acos asin asinh mod atan atan2 atanh cbrt ceil cos cosh exp expm1 floor log log2
log10 log1p pow round sign sin sinh tan tanh trunc sqr sqrt max min abs toRadians toDegrees MathE MathPI mul sum
sumVectors maxList minList count average average2 dot identity diagonal trace determinant inverse outerProduct
crossProductMatrix matrix length normalize norm normsq vdist vdistsq vmul unit unitVector rot90 rotateBy angleOf
cross2D cross rotate rotate2d rotate3d rotate3dh scale scale2d scale3d scale3dh skew skew2d shear shear2d shear3d
translate translate3dh lookAt perspective ortho project projectDepth projectList matrixMultiplyList fromHomogeneous
fromHomogeneousList toHomogeneous toHomogeneousList toHomogeneousMatrix pathFromPoints quadraticCurveFromPoints
interpolateQuadraticFromPoints cubicCurveFromPoints connectPaths concatenatePaths joinPaths firstPoint lastPoint
averagePoint interpolatingSpline diffusionProcess unitMark unitMark2 arc circularArc repeatedArcs wedge ptOnLine
arcSweepFlag angleBetween angleFrom lineLineIntersection midpoint midpointOffset chevron innerPointOffset
ticksOnLine orientedSquare triangle barycenter circumcenter circumradius incenter inradius random unitRandom
diskRandom circleRandom sphereRandom normalRandom triangleRandom randomIndex signedDistance signedDistanceRect
signedDistanceCircle signedDistancePolygon signedDistanceEllipse signedDistanceLine signedDistancePolyline
signedDistanceGroup closestPoint closestPointCircle closestPointRect closestPointLine closestPointEllipse
closestPointPoly closestPointGroup closestSilhouettePoint closestSilhouetteDistance closestSilhouettePointCircle
closestSilhouettePointEllipse closestSilhouettePointLine closestSilhouettePointRect closestSilhouettePointPolyline
closestSilhouettePointPolygon closestSilhouettePointGroup rayIntersect rayIntersectCircle rayIntersectEllipse
rayIntersectLine rayIntersectRect rayIntersectPoly rayIntersectGroup rayIntersectDistance rayIntersectCircleDistance
rayIntersectEllipseDistance rayIntersectLineDistance rayIntersectRectDistance rayIntersectPolyDistance
rayIntersectGroupDistance rayIntersectNormal rayIntersectNormalCircle rayIntersectNormalEllipse
rayIntersectNormalLine rayIntersectNormalRect rayIntersectNormalPoly rayIntersectNormalGroup shapeDistance
shapeDistanceCircles shapeDistanceRects shapeDistanceRectLine shapeDistanceRectlikePolyline shapeDistancePolys
shapeDistanceRectCircle shapeDistancePolyEllipse shapeDistanceCircleLine shapeDistanceLines rectLineDist
signedArea turningNumber perimeter isoperimetricRatio elasticEnergy totalCurvature lengthK maxCurvature
pElasticEnergy inflectionEnergy tangentVectors normalVectors binormalVectors evoluteCurve offsetCurve curvatures
centerOfMass tsneEnergy Penrose""".split()
PENROSE_CONSTRAINTS = """equal lessThan greaterThan lessThanSq greaterThanSq inRange contains1D disjointScalar
perpendicular collinear collinearOrdered onCanvas overlapping overlappingEllipses overlappingCircleEllipse disjoint
touching contains containsCircles containsPolys containsPolyCircle containsPolyPoint containsCirclePoint
containsCirclePoly containsCircleRect containsRectCircle containsRects distributeHorizontally distributeVertically
disjointIntervals isLocallyConvex isConvex isEquilateral isEquiangular""".split()
PENROSE_OBJECTIVES = """minimal maximal equal nearVec greaterThan lessThan repelPt repelScalar inDirection below
above leftwards rightwards sameCenter notTooClose near nearPt nonDegenerateAngle centerLabelAbove centerLabel
pointLineDist isRegular isEquilateral isEquiangular""".split()


def test_every_name_penrose_has():
    have = set(COMPUTE) | set(RANDOM) | {"clip", "noClip"}
    assert sorted(set(PENROSE_COMPUTE) - have) == []
    assert sorted(set(PENROSE_CONSTRAINTS) - set(CONSTRAINTS)) == []
    assert sorted(set(PENROSE_OBJECTIVES) - set(OBJECTIVES)) == []


def val(v):
    return np.asarray(v.value, float)


def test_queries():
    c = Q.circle((0, 0), 10)
    assert float(Q.signed_distance(c, (13, 4)).value) == pytest.approx(np.hypot(13, 4) - 10)
    b = Q.box((0, 0), (4, 2))
    assert float(Q.signed_distance(b, (2, 1)).value) == pytest.approx(-1)
    assert float(Q.signed_distance(b, (7, 6)).value) == pytest.approx(5)
    sq = Q.poly([(0, 0), (4, 0), (4, 4), (0, 4)])
    assert float(Q.signed_distance(sq, (1, 2)).value) == pytest.approx(-1)
    assert np.allclose(val(Q.closest_point(sq, (6, 1))), [4, 1])
    assert np.allclose(val(Q.closest_point(c, (0, 30))), [0, 10])
    e = Q.ellipse((0, 0), 20, 10)
    assert np.allclose(val(Q.closest_point(e, (0, 25))), [0, 10], atol=1e-6)
    q = val(Q.closest_silhouette_point(c, (30, 7)))   # (Penrose's closed form is singular on the axis, y = 0)
    assert np.dot(q, q - [30, 7]) == pytest.approx(0, abs=1e-6) and np.linalg.norm(q) == pytest.approx(10), \
        "a tangent point"
    dart = Q.poly([(0, 0), (6, 3), (0, 6), (2, 3)])
    assert np.allclose(val(Q.closest_silhouette_point(dart, (-5, 3))), [0, 0]) or \
        np.allclose(val(Q.closest_silhouette_point(dart, (-5, 3))), [0, 6])
    hit, n = Q.ray_hit(c, (-30, 0), (1, 0))
    assert np.allclose(val(hit), [-10, 0]) and np.allclose(val(n), [-1, 0])
    assert np.all(np.isinf(val(Q.ray_hit(c, (-30, 20), (1, 0))[0]))), "a miss: (∞, ∞)"
    assert np.allclose(val(Q.ray_hit(sq, (2, -5), (0, 1))[0]), [2, 0])
    assert float(Q.shape_distance(Q.circle((0, 0), 1), Q.circle((5, 0), 2)).value) == pytest.approx(2)
    assert float(Q.shape_distance(sq, Q.poly([(6, 0), (8, 0), (8, 2)])).value) == pytest.approx(2)


def test_queries_in_style_use_penroses_frame():
    sty = """canvas { width = 400  height = 300 }
forall T t {
  t.c = Circle { center: (50, 20)  r: 10 }
  t.p = closestPoint(t.c, (50, 100))
  t.d = signedDistance(t.c, (50, 100))
  t.mark = Circle { center: t.p  r: 2 }
  t.ray = rayIntersect(t.c, (-100, 20), (1, 0))
  t.hit = Circle { center: t.ray  r: 2 }
}
"""
    D = sx.penrose("type T\n", "T a\n", sty, solve=False)
    sh = {s.name: s for s in D.shapes}
    cx, cy = D.x + 200, D.y + 150
    assert np.allclose(sh["a.mark"].num("center"), [cx + 50, cy - 30]), "(50, 30): above the circle, y up"
    assert np.allclose(sh["a.hit"].num("center"), [cx + 40, cy - 20])


def test_random_values_follow_their_arguments():
    sty = """canvas { width = 400  height = 300 }
forall T t {
  t.a = Circle { center: (?, ?)  r: 3 }
  t.p = triangleRandom(t.a.center, (0, 0), (100, 0))
  t.q = Circle { center: t.p  r: 2 }
  t.u = diskRandom()
}
"""
    D = sx.penrose("type T\n", "T a\n", sty, seed=1)
    sh = {s.name: s for s in D.shapes}
    a, q = sh["a.a"].num("center"), sh["a.q"].num("center")
    O, B = np.array([D.x + 200, D.y + 150]), np.array([D.x + 300, D.y + 150])
    M = np.c_[a - O, B - O]
    w = np.linalg.solve(M, q - O)
    assert np.all(w >= -1e-9) and w.sum() <= 1 + 1e-9, "inside its triangle"
    D2 = sx.penrose("type T\n", "T a\n", sty, seed=1)
    assert np.allclose({s.name: s for s in D2.shapes}["a.q"].num("center"), q), "the same per seed"


def test_colours_and_small_functions():
    assert np.allclose(COMPUTE["hsva"](0, 100, 100, 1), [1, 0, 0, 1])
    assert np.allclose(COMPUTE["hsva"](120, 100, 50, 0.5), [0, 0.5, 0, 0.5])
    assert COMPUTE["TeXify"]("x_1_2") == "x_{1_{2}}"
    assert np.allclose(COMPUTE["setOpacity"]([1, 0, 0, 0.8], 0.5), [1, 0, 0, 0.4])
    assert float(COMPUTE["mod"](ad.lift(7.5), 2).value) == pytest.approx(1.5)
    assert len(COMPUTE["Penrose"]().pieces) == 3, "the impossible triangle: three pieces"
    assert len(COMPUTE["repeat"](3, 2.0)) == 3


def test_intervals_are_not_points_and_directions_flip():
    sty = """canvas { width = 400  height = 300 }
forall T t {
  t.c = Circle { center: (?, 0)  r: 5 }
  t.d = Circle { center: (0, ?)  r: 5 }
  ensure contains1D([-50, 50], [t.c.center[0] - 5, t.c.center[0] + 5])
  encourage inDirection(t.d.center, (0, 0), (0, 1), 80)
}
"""
    D = sx.penrose("type T\n", "T a\n", sty, seed=2)
    sh = {s.name: s for s in D.shapes}
    assert abs(sh["a.c"].num("center")[0] - (D.x + 200)) <= 45 + 0.5
    assert sh["a.d"].num("center")[1] == pytest.approx(D.y + 150 - 80, abs=1.0), "(0, 1) is up"


def test_walk_on_spheres_trio():
    d, s, st = (open(os.path.join(HERE, "walk" + e)).read() for e in (".domain", ".substance", ".style"))
    D = sx.penrose(d, s, st, seed=4)
    assert D.solution.ok
    sh = {x.name: x for x in D.shapes}
    region = sh["Omega.shape"].points().value
    for i in range(12):
        c, r = sh[f"x_{i}.ball"].num("center"), float(sh[f"x_{i}.ball"].num("r"))
        seg = np.min(np.linalg.norm(region - c, axis=1))
        assert r == pytest.approx(seg, abs=3.0), "the ball reaches the boundary"
    for i in range(11):
        a, b = sh[f"x_{i}.ball"], sh[f"x_{i + 1}.ball"]
        assert np.linalg.norm(b.num("center") - a.num("center")) == pytest.approx(float(a.num("r")), rel=1e-6)
    t = time.time()
    D()
    assert time.time() - t < 1.0, "a drawing reads each value once (the walk's chain isn't recomputed)"
