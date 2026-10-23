"""splinx.math.manifold, forms: registration and lazy loading, oriented areas, the Jacobian, pullback grids, 2-form
tiles, covector strokes and circulations, with their path budgets and frame costs."""
import os
import pathlib
import subprocess
import sys
import time

import numpy as np
import pytest

import splinx
from splinx import draw as sx

MF = pathlib.Path(splinx.__file__).parent / "math" / "manifold"


class Rec:
    def __init__(self):
        self.q = []

    def queue(self, command, **params):
        self.q.append((command, params))

    def paths(self):
        return [p for c, p in self.q if c == "path.create"]


@pytest.fixture
def rec(monkeypatch):
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(400, 400)
    return r


def P():
    return sx.Plot(0, 0, 400, 400, (-2, 2), (-2, 2))


# ---------------------------------------------------------------- the pack
def test_reached_as_sm_manifold_and_on_sx():
    import splinx.math as sm
    import splinx.math.manifold as mf
    assert sm.manifold is mf
    for name in mf.__all__:
        assert getattr(sx, name) is getattr(mf, name), name
    assert "FORMS AND MANIFOLDS" in sx.help("math-manifold")


def test_loads_only_when_used_and_without_scipy():
    code = ("import sys; import splinx.math as sm; a = 'splinx.math.manifold' in sys.modules; "
            "import splinx.math.manifold as mf; mf.signed_area((1, 0), (0, 1)); print(a, 'scipy' in sys.modules)")
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True,
                         env={**os.environ, "PYTHONPATH": str(MF.parent.parent.parent)}).stdout.split()
    assert out == ["False", "False"]
    for f in MF.glob("*.py"):
        assert "scipy" not in f.read_text(), f.name


# ---------------------------------------------------------------- numbers
def test_signed_area_is_the_determinant_and_alternating():
    import splinx.math.manifold as mf
    rng = np.random.default_rng(1)
    for _ in range(20):
        v, w = rng.normal(size=2), rng.normal(size=2)
        assert mf.signed_area(v, w) == pytest.approx(np.linalg.det(np.c_[v, w]))
        assert mf.signed_area(v, w) == pytest.approx(-mf.signed_area(w, v))
        assert mf.signed_area(v, v) == 0


def test_jacobian_of_polar_coordinates_is_r():
    import splinx.math.manifold as mf
    F = lambda r, t: (r * np.cos(t), r * np.sin(t))  # noqa: E731
    r = np.linspace(0.2, 2, 7)
    assert np.allclose(mf.jacobian_det(F, r, 0.3 + 0 * r), r, atol=1e-6)


def test_curl_of_rotation_form_is_two():
    import splinx.math.manifold as mf
    alpha = lambda x, y: (-y, x)  # noqa: E731   x dy − y dx: d = 2 dx∧dy
    X = np.linspace(-1, 1, 5)
    assert np.allclose(mf.curl2(alpha, X, X[::-1]), 2.0, atol=1e-6)


def test_circulation_over_area_tends_to_d_alpha():
    import splinx.math.manifold as mf
    alpha = lambda x, y: (np.sin(y) * x, x * x * y + np.cos(x))  # noqa: E731
    c = (0.4, -0.3)
    lim = float(mf.curl2(alpha, np.array([c[0]]), np.array([c[1]]))[0])
    errs = [abs(mf.circulation(alpha, c, h) / h ** 2 - lim) for h in (0.8, 0.4, 0.2, 0.1)]
    assert errs[-1] < 1e-3 and all(a > b for a, b in zip(errs, errs[1:]))
    sq = mf.CirculationSquare(P(), alpha, c, h=0.05)
    assert sq.ratio() == pytest.approx(sq.limit, abs=1e-3)


def test_exact_forms_have_zero_circulation():
    import splinx.math.manifold as mf
    alpha = lambda x, y: (2 * x * y, x * x + 3 * y * y)  # noqa: E731   d(x²y + y³)
    assert abs(mf.circulation(alpha, (0.3, 0.2), 1.3)) < 1e-9


# ---------------------------------------------------------------- drawings
def test_parallelogram_colour_follows_the_sign(rec):
    import splinx.math as sm
    import splinx.math.manifold as mf
    t = sm.math_theme()
    assert mf.oriented_parallelogram(P(), (1, 0), (0, 1), arrows=False) == 1
    assert rec.paths()[0]["appearance"]["fill"] == t.pos
    rec.q.clear()
    assert mf.oriented_parallelogram(P(), (1, 0), (0, -1), arrows=False) == -1
    assert rec.paths()[0]["appearance"]["fill"] == t.neg


def test_fan_area_follows_sine_and_draws_few_paths(rec):
    import splinx.math.manifold as mf
    fan = mf.SignedFan(P(), v=(2, 0), r=1.0, theta0=0.0, ghosts=16)
    for th in np.linspace(0, 2 * np.pi, 9):
        assert fan.area(th) == pytest.approx(2 * np.sin(th), abs=1e-12)
    fan.theta._now = 5.0
    fan()
    fan.graph(sx.Plot(0, 300, 200, 80, (0, 7), (-2, 2)))()
    assert len(rec.paths()) <= 16


def test_pullback_grid_folds_and_marks_the_fold(rec):
    import splinx.math.manifold as mf
    F = lambda x, y: (x, y ** 3 - (1 - x * x) * y)  # noqa: E731
    g = mf.PullbackGrid(P(), F, n=10)
    g.s._now = 1.0
    d = g.det(np.array([0.0, 0.0]), np.array([0.0, 1.2]))
    assert d[0] == pytest.approx(-1.0, abs=1e-5) and d[1] == pytest.approx(3 * 1.44 - 1, abs=1e-4)
    g()
    paths = rec.paths()
    fills = {p["appearance"].get("fill") for p in paths}
    import splinx.math as sm
    t = sm.math_theme()
    assert t.pos in fills and t.neg in fills, "a fold has cells of both signs"
    assert any(p["appearance"].get("stroke") == t.ink and p["appearance"].get("width") == 1.6 for p in paths)
    assert len(paths) <= 12


def test_identity_grid_has_no_fold_and_one_sign(rec):
    import splinx.math.manifold as mf
    g = mf.PullbackGrid(P(), lambda x, y: (x, y), n=8)
    g.s._now = 1.0
    g()
    import splinx.math as sm
    assert {p["appearance"].get("fill") for p in rec.paths()} - {None} == {sm.math_theme().pos}


def test_tiles_group_by_sign_and_class(rec):
    import splinx.math.manifold as mf
    tiles = mf.FormTiles(P(), lambda x, y: x * np.exp(-y * y), n=20, classes=4)
    tiles()
    assert len(rec.paths()) <= 8
    moved = mf.FormTiles(P(), lambda x, y: 1 + 0 * x, n=6, F=lambda x, y: (0.5 * x, 0.5 * y))
    moved.s._now = 1.0
    C = moved.corners()
    assert np.abs(C).max() <= 1.0 + 1e-9


def test_covector_strokes_lie_in_the_kernel(rec):
    import splinx.math.manifold as mf
    Pl = P()
    mf.covector_strokes(Pl, lambda x, y: (1.0 + 0 * x, 0 * y), n=6, k=2)
    d = rec.paths()[0]["d"]
    nums = [float(s) for s in d.replace("M", " ").replace("L", " ").replace(",", " ").split()]
    pts = np.array(nums).reshape(-1, 4)
    assert np.allclose(pts[:, 0], pts[:, 2]), "dx's kernel is vertical: strokes keep x"


def test_frames_stay_cheap(rec):
    import splinx.math.manifold as mf
    F = lambda x, y: (x + 0.3 * np.sin(2 * y), y + 0.3 * np.sin(2 * x))  # noqa: E731
    g = mf.PullbackGrid(P(), F, n=14)
    tiles = mf.FormTiles(P(), lambda x, y: np.sin(2 * x) * np.cos(y), n=24, F=F)
    g.s._now = tiles.s._now = 0.6
    g(), tiles()
    t0 = time.perf_counter()
    for _ in range(10):
        g(), tiles()
        mf.covector_strokes(P(), lambda x, y: (np.sin(y), np.cos(x)), n=14)
    assert (time.perf_counter() - t0) / 10 < 0.03
