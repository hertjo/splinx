"""Paths, angle marks and triangle geometry for diagrams (Penrose's path helpers), in Python and in Style."""
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram import ad, paths as P

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "trios")


def cross(u, v):
    return u[0] * v[1] - u[1] * v[0]


def pts(path):
    return np.concatenate([p.value for p, _ in path.pieces])


def test_circular_arc_lies_on_its_circle_between_its_angles():
    a = P.circularArc("open", (10, 20), 30, 0.2, 1.4)
    q = pts(a) - [10, 20]
    assert np.allclose(np.hypot(q[:, 0], q[:, 1]), 30)
    t = np.arctan2(q[:, 1], q[:, 0])
    assert t[0] == pytest.approx(0.2) and t[-1] == pytest.approx(1.4) and np.all(np.diff(t) > 0)
    assert P.circularArc("closed", (0, 0), 5, 0, 1).closed


@pytest.mark.parametrize("large,sweep", [(0, 0), (0, 1), (1, 0), (1, 1)])
def test_svg_arc_flags_pick_the_four_arcs(large, sweep):
    a = pts(P.arc("open", (10, 0), (0, 10), (10, 10), 0, large, sweep))
    assert np.allclose(a[0], [10, 0]) and np.allclose(a[-1], [0, 10], atol=1e-9)
    centers = [np.array([0, 0]), np.array([10, 10])]
    on = [np.allclose(np.linalg.norm(a - c, axis=1), 10, atol=1e-6) for c in centers]
    assert any(on)
    span = np.abs(np.diff(np.unwrap(np.arctan2(*(a - centers[on.index(True)]).T[::-1])))).sum()
    assert (span > np.pi) == bool(large)


def test_beziers_and_splines_meet_their_points():
    q = pts(P.quadraticCurveFromPoints("open", [(0, 0), (10, 20), (20, 0)]))
    assert np.allclose(q[-1], [20, 0]) and np.isclose(q[:, 1].max(), 10)
    c = pts(P.cubicCurveFromPoints("open", [(0, 0), (0, 10), (10, 10), (10, 0)]))
    assert np.allclose(c[len(c) // 2], [5, 7.5])
    knots = [(0, 0), (40, 30), (80, -10), (120, 20)]
    s = pts(P.interpolatingSpline("open", knots, 0.25))
    for k in knots:
        assert np.min(np.linalg.norm(s - k, axis=1)) < 1e-9, "a Catmull–Rom spline passes through its points"


def test_triangle_centres():
    a, b, c = np.array([0.0, 0]), np.array([4.0, 0]), np.array([1.0, 3])
    cc = P.circumcenter(a, b, c).value
    assert np.allclose([np.linalg.norm(cc - v) for v in (a, b, c)], P.circumradius(a, b, c).value)
    ic, r = P.incenter(a, b, c).value, float(P.inradius(a, b, c).value)
    for u, v in ((a, b), (b, c), (c, a)):
        d = abs(cross(v - u, ic - u)) / np.linalg.norm(v - u)
        assert d == pytest.approx(r)
    assert np.allclose(P.barycenter(a, b, c).value, (a + b + c) / 3)
    assert np.allclose(P.lineLineIntersection((0, 0), (2, 2), (0, 2), (2, 0)).value, [1, 1])


def test_angles_and_marks():
    assert float(P.angleBetween((1, 0), (0, -1)).value) == pytest.approx(np.pi / 2)
    assert float(P.angleFrom((1, 0), (0, -1)).value) == pytest.approx(-np.pi / 2)
    m = pts(P.angleMark((0, 0), (10, 0), (0, 10), r=5))
    assert np.allclose(np.linalg.norm(m, axis=1), 5) and np.allclose(m[0], [5, 0]) and np.allclose(m[-1], [0, 5])
    sq = pts(P.orientedSquare(P.Seg((0, 0), (10, 0)), P.Seg((0, 0), (0, 10)), (0, 0), 3))
    assert {tuple(np.round(v, 9)) for v in sq} == {(0, 3), (3, 3), (3, 0), (0, 0)}
    ticks = P.ticksOnLine((0, 0), (10, 0), 4, 3, 2)
    assert len(ticks.pieces) == 3


def test_a_path_on_other_shapes_deforms_and_its_gradient_is_exact():
    D = sx.Penrose(400, 300, seed=1)
    a, b, c = (D.circle(r=4) for _ in range(3))
    tri = D.polyline([lambda: a.center, lambda: b.center, lambda: c.center], closed=True)
    arc = D.polyline(lambda: P.circularArc("open", a.center, 30, 0.0, 2.0))
    dot = D.circle(r=8)
    D.ensure("contains", tri, dot, 4)
    D.ensure("disjoint", arc, dot, 3)
    for u, v in ((a, b), (b, c), (c, a)):
        D.ensure("atDist", u, v, 140)
    x = D._start(3)
    e, g = D._energy(x, 10.0)
    for i in range(len(x)):
        h = np.zeros_like(x)
        h[i] = 1e-5
        fd = (D._energy(x + h, 10.0)[0] - D._energy(x - h, 10.0)[0]) / 2e-5
        assert g[i] == pytest.approx(fd, rel=1e-4, abs=1e-4)
    s = D.solve()
    assert s.ok
    T = tri.points().value
    assert np.allclose(T[0], a.num("center")), "the triangle follows its vertices"


def test_compiling_a_trio_does_not_solve_it():
    d, s, st = (open(os.path.join(HERE, "cotan" + e)).read() for e in (".domain", ".substance", ".style"))
    D = sx.penrose(d, s, st, solve=False)
    assert D.solution is None


def test_the_cotan_figure_from_a_trio():
    d, s, st = (open(os.path.join(HERE, "cotan" + e)).read() for e in (".domain", ".substance", ".style"))
    D = sx.penrose(d, s, st, seed=2)
    assert D.solution.ok
    sh = {x.name: x for x in D.shapes}
    i, j, k, l = (sh[f"{n}.icon"].num("center") for n in "ijkl")
    face = sh["s.face"].points().value
    assert np.allclose(face, [i, j, k]), "the face is built on its vertices"
    cs, ct = sh["s.cc"].num("center"), sh["t.cc"].num("center")
    assert np.ptp([np.linalg.norm(cs - v) for v in (i, j, k)]) < 1e-6, "circumcentre"
    dual, edge = ct - cs, j - i
    assert abs(dual @ edge) / (np.linalg.norm(dual) * np.linalg.norm(edge)) < 1e-6, "the dual edge ⟂ ij"
    assert cross(j - i, k - i) * cross(i - j, l - j) > 0, "both triangles turn the same way"
    alpha = np.arccos((i - k) @ (j - k) / np.linalg.norm(i - k) / np.linalg.norm(j - k))
    beta = np.arccos((i - l) @ (j - l) / np.linalg.norm(i - l) / np.linalg.norm(j - l))
    ratio = np.linalg.norm(dual) / np.linalg.norm(edge)
    assert ratio == pytest.approx(0.5 * (1 / np.tan(alpha) + 1 / np.tan(beta)), rel=1e-6), "the cotan formula"
    assert sh["d.line"].style["dash"] == [5.0, 4.0]
    mark = sh["alpha.mark"].points().value
    assert np.allclose(np.linalg.norm(mark - k, axis=1), 26), "the angle mark is an arc about k"


def test_style_paths_and_mid_arrows():
    dom = "type P\npredicate E(P a, P b)\n"
    sub = "P a, b\nE(a, b)\n"
    sty = """canvas { width = 400  height = 300 }
forall P p { p.icon = Circle { r: 4 } }
forall P a; P b where E(a, b) {
  ensure greaterThan(vdist(a.icon.center, b.icon.center), 120)
  e.line = Line { start: a.icon.center  end: b.icon.center  midArrowhead: true }
  e.curve = Path { d: interpolateQuadraticFromPoints("open", a.icon.center, (0, 100), b.icon.center)  endArrowhead: "straight" }
  e.ticks = Path { d: ticksOnLine(a.icon.center, b.icon.center, 5, 2, 6) }
}
"""
    sty = sty.replace("e.line", "a.edge").replace("e.curve", "a.curve").replace("e.ticks", "a.ticks")
    D = sx.penrose(dom, sub, sty, seed=1)
    sh = {x.name: x for x in D.shapes}
    assert D.solution.ok
    assert sh["a.edge"].style["arrow"] == "mid" and sh["a.curve"].style["arrow"] == "end"
    assert len(sh["a.ticks"].pieces()) == 2
    curve = sh["a.curve"].points().value
    assert np.min(np.linalg.norm(curve - [D.x + 200, D.y + 50], axis=1)) < 1.0, "through (0, 100), y up"
