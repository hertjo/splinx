"""Curves for diagrams (Penrose's curve functions), Style stages, and the syntax curve trios use."""
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram import ad, curves as C
from splinx.diagram.lang import parse_style

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "trios")
R, n = 50.0, 400
t = np.linspace(0, 2 * np.pi, n, endpoint=False)
CIRCLE = np.c_[R * np.cos(t), R * np.sin(t)]   # counter-clockwise


def test_a_circle_measured():
    assert float(C.perimeter(CIRCLE, True).value) == pytest.approx(2 * np.pi * R, rel=1e-4)
    assert float(C.signedArea(CIRCLE, True).value) == pytest.approx(np.pi * R * R, rel=1e-3)
    assert float(C.turningNumber(CIRCLE, True).value) == pytest.approx(1.0)
    assert float(C.turningNumber(CIRCLE[::-1], True).value) == pytest.approx(-1.0)
    k = C.curvatures(CIRCLE, True).value
    assert np.allclose(k, 1 / R, rtol=1e-3), "finite differences: 1/R"
    for mode in ("OsculatingCircle",):
        assert np.allclose(C.curvatures(CIRCLE, True, mode).value, 1 / R, rtol=1e-3)
    T, N = C.tangentVectors(CIRCLE, True).value, C.normalVectors(CIRCLE, True).value
    assert np.allclose(np.linalg.norm(T, axis=1), 1) and np.allclose((T * N).sum(1), 0)
    assert np.allclose(N, -CIRCLE / R, atol=1e-3), "the normal turns left: inwards on a counter-clockwise circle"
    assert np.allclose(np.linalg.norm(C.offsetCurve(CIRCLE, True, 10).value, axis=1), R - 10, atol=1e-3)
    assert np.allclose(C.evoluteCurve(CIRCLE, True).value, 0, atol=0.05), "a circle's evolute: its centre"
    assert np.allclose(C.centerOfMass(CIRCLE).value, 0, atol=1e-9)


def test_shape_energies():
    sq = np.array([[0, 0], [1, 0], [1, 1], [0, 1]], float)
    assert float(C.isEquilateral(sq, True).value) == pytest.approx(0)
    assert float(C.isEquiangular(sq, True).value) == pytest.approx(0)
    assert float(C.isConvex(sq, True).value) == pytest.approx(0)
    dart = np.array([[0, 0], [2, 1], [0, 2], [0.8, 1]], float)
    assert float(C.isLocallyConvex(dart, True).value) > 0
    star = np.array([[np.cos(a), np.sin(a)] for a in 4 * np.pi * np.arange(5) / 5])
    assert float(C.isConvex(star, True).value) == pytest.approx(1.0), "turning number 2: (2 − 1)²"
    h, th = 2 * R * np.sin(np.pi / n), 2 * np.pi / n
    assert float(C.elasticEnergy(CIRCLE, True).value) == pytest.approx(n * (2 * np.sin(th / 2)) ** 2 * 0.5 * h * h), \
        "Penrose's discrete elastic energy"


@pytest.mark.parametrize("f", [lambda x: C.signedArea(x, True), lambda x: C.perimeter(x, True),
                               lambda x: C.curvatures(x, True), lambda x: C.tangentVectors(x, False),
                               lambda x: C.isEquilateral(x, True), lambda x: C.elasticEnergy(x, True),
                               lambda x: C.offsetCurve(x, True, 3.0), lambda x: C.lerpList(x, 2.4, True)])
def test_curve_gradients(f):
    rng = np.random.default_rng(1)
    x0 = np.c_[np.cos(np.arange(7)), np.sin(np.arange(7) * 1.0 + 0.3)] * 40 + rng.normal(size=(7, 2))
    x = ad.Var(x0.copy())
    y = f(x)
    w = rng.normal(size=np.shape(y.value))
    (y * ad.lift(w)).sum().backward()
    fd = np.zeros_like(x0)
    for i in np.ndindex(x0.shape):
        h = np.zeros_like(x0)
        h[i] = 1e-6
        fd[i] = ((f(ad.Var(x0 + h)).value * w).sum() - (f(ad.Var(x0 - h)).value * w).sum()) / 2e-6
    assert np.allclose(x.grad, fd, rtol=1e-4, atol=1e-6)


def test_stages_and_layering_syntax():
    st = parse_style("""canvas { width = 300  height = 300 }
layout = [first, second]
forall T t {
  t.a = Circle { r: 5  fillColor: #0000 }
  t.b = Circle { r: 6 }
  t.a above t.b
  ensure t.a.r < 3 in first
  ensure t.a.r < 3 in [first, second]
  t.e = Equation { string: "\\theta_i" }
}
""")
    assert st.layout == ["first", "second"]
    body = st.blocks[0].body
    assert [b[0] for b in body].count("layer") == 1
    rels = [b for b in body if b[0] == "ensure"]
    assert rels[0][5] == ("first",) and rels[1][5] == ("first", "second")
    D = sx.penrose("type T\n", "T x\n", """canvas { width = 300  height = 300 }
layout = [wide, narrow]
forall T t {
  t.c = Circle { r: ?  fillColor: #0000  center: (0, 0) }
  ensure t.c.r > 60 in wide
  ensure t.c.r < 30 in narrow
  t.e = Equation { string: "\\theta_i" }
}
""")
    c, e = D.shapes
    assert float(c.num("r")) < 30 + 0.5, "the last stage decides: its constraints, not the earlier one's"
    assert c.style.get("fill") is None and e.style["text"] == "$\\theta_i$", "transparent fill; TeX kept"


def test_curvature_trio():
    d, s, st = (open(os.path.join(HERE, "curvature" + e)).read() for e in (".domain", ".substance", ".style"))
    D = sx.penrose(d, s, st, seed=3)
    assert D.solution.ok
    sh = {x.name: x for x in D.shapes}
    curve = sh["gamma.curve"]
    assert curve.style.get("fill") is None and len(curve.points().value) > 150
    p, m, r = sh["gamma.dot"].num("center"), sh["gamma.circle"].num("center"), float(sh["gamma.circle"].num("r"))
    assert np.linalg.norm(p - m) == pytest.approx(r, rel=1e-6), "the osculating circle passes through the point"
    poly = sh["polygon.poly"].points().value
    e = np.linalg.norm(np.roll(poly, -1, 0) - poly, axis=1)
    assert np.ptp(e) < 2 and e.sum() == pytest.approx(900, abs=2)
    D.params["s"] = 40.0
    assert not np.allclose(sh["gamma.dot"].num("center"), p), "the point glides with params.s"
