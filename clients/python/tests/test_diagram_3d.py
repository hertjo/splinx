"""3D in diagrams: Penrose's matrices and camera (lookAt, perspective, project…), free points in space, Style
features 3D trios use (namespaces read by bare name, canvas.width, θ, p[0][1], R*q, random, label + "_i"),
exact convex-polygon separation, depth order and live params."""
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram import ad, linalg as L
from splinx.diagram.library import _separation

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "trios")
rng = np.random.default_rng(0)


def grad_ok(f, x0):
    x = ad.Var(x0.copy())
    y = f(x)
    w = rng.normal(size=np.shape(y.value))
    (y * ad.lift(w)).sum().backward()
    fd = np.zeros_like(x0)
    for i in np.ndindex(x0.shape):
        h = np.zeros_like(x0)
        h[i] = 1e-6
        fd[i] = ((f(ad.Var(x0 + h)).value * w).sum() - (f(ad.Var(x0 - h)).value * w).sum()) / 2e-6
    return np.allclose(x.grad, fd, rtol=1e-4, atol=1e-6)


M = L.lookAt([0, -10, 150], [0, 0, 0], [0, -1, 0])
P = L.perspective(60, 1.0)


@pytest.mark.parametrize("name,f,x0", [
    ("matmul", lambda x: ad.matmul(x, ad.lift(np.array([1.0, 2, 3]))), rng.normal(size=(3, 3))),
    ("matmul2", lambda x: ad.matmul(x, x), rng.normal(size=(3, 3))),
    ("rotate3d", lambda x: L.rotate3d(x[0], x[1:] / ad.norm(x[1:])), rng.normal(size=4)),
    ("lookAt", lambda x: L.lookAt(x, [0, 0, 0], [0, -1, 0]), np.array([1.0, -10, 150])),
    ("perspective", lambda x: L.perspective(x[0], x[1]), np.array([60.0, 1.3])),
    ("projectList", lambda x: L.projectList(x, M, P, [-100, -100, 200, 200]), rng.normal(size=(3, 3)) * 20),
    ("inverse", lambda x: L.inverse(x), rng.normal(size=(3, 3)) + 3 * np.eye(3)),
    ("determinant", lambda x: L.determinant(x), rng.normal(size=(3, 3))),
])
def test_gradients_are_exact(name, f, x0):
    assert grad_ok(f, x0), name


def test_project_is_glu_project():
    p = np.array([10.0, 5, -3])
    q = P.value @ M.value @ np.r_[p, 1]
    r = q[:3] / q[3] * 0.5 + 0.5
    assert np.allclose(L.project(p, M, P, [-100, -100, 200, 200]).value, [r[0] * 200 - 100, r[1] * 200 - 100])
    assert np.allclose((M.value @ [0, 0, 0, 1])[:3], [0, 0, -np.linalg.norm([0, -10, 150])]), "centre ahead, on −z"
    R = L.rotate3d(np.pi / 2, [0, 0, 1]).value
    assert np.allclose(R @ [1, 0, 0], [0, 1, 0])


def test_convex_separation_is_exact():
    sq = np.array([[0, 0], [2, 0], [2, 2], [0, 2]], float)
    assert float(_separation(ad.lift(sq), ad.lift(sq + [5, 0])).value) == pytest.approx(3)
    assert float(_separation(ad.lift(sq), ad.lift(sq + [1.5, 0])).value) == pytest.approx(-0.5)
    x1, x2 = np.array([[0, 0], [4, 1], [0, 2]], float), np.array([[2, -1], [3, 3], [1, 3]], float)
    assert float(_separation(ad.lift(x1), ad.lift(x2)).value) < 0, "crossing, no vertex inside the other"


DOM3 = "type T\n"
STY3 = """canvas { width = 300  height = 300 }
camera {
  vec3 eye = (0, -10, 150)
  mat4x4 model = lookAt(eye, (0, 0, 0), (0, -1, 0))
  mat4x4 proj = perspective(60, canvas.width / canvas.height)
  list view = [-canvas.width / 2, -canvas.height / 2, canvas.width, canvas.height]
}
global {
  scalar θ = random(0, 2) * MathPI()
  mat3x3 R = rotate3d(θ, (0, 1, 0))
}
forall T t {
  vec3 qi = (?, ?, ?)
  vec3 qj = (?, ?, ?)
  vec3 qk = (?, ?, ?)
  ensure vdist(qi, qj) > 30
  ensure vdist(qj, qk) > 30
  ensure vdist(qk, qi) > 30
  list p = projectList([global.R * qi, qj, qk], camera.model, camera.proj, camera.view)
  t.pi = (p[0][0], p[0][1])
  t.icon = Polygon { points: p  fillColor: #34379aaa  ensureOnCanvas: false }
  t.tag = Equation { string: t.label + "_i"  center: t.pi }
}
forall T s; T t { ensure disjoint(s.icon, t.icon, 5) }
"""


def test_a_3d_trio_compiles_and_solves():
    D = sx.penrose(DOM3, "T a, b\nLabel a $\\mathbf{f}$\n", STY3, seed=3)
    assert D.solution.ok
    sh = {s.name: s for s in D.shapes}
    assert sh["a.tag"].style["text"] == "$\\mathbf{f}_i$"
    a, b = (sh[f"{n}.icon"].points().value for n in "ab")
    from splinx.diagram.library import _separation as sep
    assert float(sep(ad.lift(a), ad.lift(b)).value) >= 5 - 0.5, "projected triangles kept apart"
    assert "on_canvas" in sh["a.icon"].style and not sh["a.icon"].style["on_canvas"]
    D2 = sx.penrose(DOM3, "T a, b\n", STY3, seed=3)
    assert np.allclose(D2.solution.x, D.solution.x), "random(…) is sampled once per seed, not per evaluation"


def test_labels_add_to_tex_as_in_penrose():
    D = sx.penrose(DOM3, "T a\nLabel a $\\mathbf{f}$\n", 'forall T t { t.e = Equation { string: t.label + "_i" } }\n')
    eq = D.shapes[0]
    assert eq.style["text"] == "$\\mathbf{f}_i$", "the label's TeX, added to, then typeset"
    assert eq.style["color"] == "#000000", "Penrose's default text colour"


def test_tetrahedron_depth_order_and_live_params():
    d, s, st = (open(os.path.join(HERE, "tetrahedron" + e)).read() for e in (".domain", ".substance", ".style"))
    D = sx.penrose(d, s, st, seed=4)
    assert D.solution.ok
    sh = {x.name: x for x in D.shapes}
    faces = [x for x in D.shapes if x.name.endswith(".shape")]
    assert len(faces) == 4 and all(callable(f.style["depth"]) for f in faces)
    before = sh["i.icon"].num("center").copy()
    x = D.solution.x.copy()
    D.params["turn"] = 1.0
    after = sh["i.icon"].num("center")
    assert not np.allclose(before, after), "the camera turned"
    assert np.allclose(D.solution.x, x), "without solving again"
    depths = sorted(f.style["depth"]() for f in faces)
    assert depths[0] < depths[-1]
