"""splinx.math.phase: fixed points found and classified by the eigenvalues of known systems, nullclines on f = 0,
separatrices along a saddle's eigenvectors, and the portrait drawn."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
import splinx.math as sm


@pytest.mark.parametrize("J, kind, stable", [
    ([[-1, 0], [0, -2]], "node", True),
    ([[1, 0], [0, 3]], "node", False),
    ([[1, 0], [0, -1]], "saddle", False),
    ([[0, 1], [-1, 0]], "centre", None),
    ([[-1, 2], [-2, -1]], "spiral", True),
    ([[0.5, -3], [3, 0.5]], "spiral", False),
    ([[-2, 0], [0, -2]], "star", True),
    ([[-1, 1], [0, -1]], "degenerate node", True),
    ([[1, 2], [2, 4]], "non-isolated", None),
])
def test_known_linearisations_are_classified(J, kind, stable):
    assert sm.classify(J) == (kind, stable)


def test_the_kind_agrees_with_the_eigenvalues_of_random_matrices():
    rng = np.random.default_rng(7)
    for J in rng.normal(size=(2000, 2, 2)):
        kind, stable = sm.classify(J)
        w = np.linalg.eigvals(J)
        real = abs(w[0].imag) < 1e-12
        if kind == "saddle":
            assert real and w.real.min() < 0 < w.real.max()
        elif kind == "node":
            assert real and np.sign(w.real[0]) == np.sign(w.real[1])
        elif kind == "spiral":
            assert not real and abs(w[0].real) > 0
        if stable is True:
            assert w.real.max() < 0
        elif stable is False:
            assert w.real.max() > 0


def pendulum(g=0.25):
    return lambda x, y: (y, -g * y - np.sin(x))


def test_the_pendulums_fixed_points_alternate_spiral_and_saddle():
    fps = sm.fixed_points(pendulum(), ((-7.0, 7.0), (-3.0, 3.0)))
    assert len(fps) == 5
    for k, fp in zip(range(-2, 3), fps):
        assert fp.x == pytest.approx(k * np.pi, abs=1e-9) and fp.y == pytest.approx(0.0, abs=1e-9)
        if k % 2 == 0:
            assert fp.name == "stable spiral"
            np.testing.assert_allclose(sorted(fp.eigenvalues, key=lambda z: z.imag),
                                       np.roots([1, 0.25, 1])[np.argsort(np.roots([1, 0.25, 1]).imag)], atol=1e-6)
        else:
            assert fp.kind == "saddle"
            np.testing.assert_allclose(fp.eigenvalues, np.sort(np.roots([1, 0.25, -1])), atol=1e-6)


def test_strong_damping_turns_the_spiral_into_a_node():
    fp = [q for q in sm.fixed_points(pendulum(3.0), ((-1.0, 1.0), (-1.0, 1.0)))][0]
    assert fp.name == "stable node" and abs(fp.x) < 1e-9


@pytest.mark.parametrize("seed", range(6))
def test_an_affine_field_has_its_one_fixed_point_and_its_matrix_as_jacobian(seed):
    rng = np.random.default_rng(seed)
    A = rng.normal(size=(2, 2))
    c = rng.normal(size=2)
    p = -np.linalg.solve(A, c)
    f = lambda x, y: (A[0, 0] * x + A[0, 1] * y + c[0], A[1, 0] * x + A[1, 1] * y + c[1])  # noqa: E731
    box = ((p[0] - 2, p[0] + 3), (p[1] - 3, p[1] + 2))
    fps = sm.fixed_points(f, box, n=8)
    assert len(fps) == 1
    np.testing.assert_allclose(fps[0].xy, p, atol=1e-8)
    np.testing.assert_allclose(fps[0].J, A, atol=1e-6)
    assert (fps[0].kind, fps[0].stable) == sm.classify(A)


def test_lotka_volterra_has_a_saddle_and_a_centre():
    a, b, g, d = 1.0, 0.5, 0.75, 0.25
    f = lambda x, y: (a * x - b * x * y, d * x * y - g * y)  # noqa: E731
    fps = sm.fixed_points(f, ((-0.5, 6.0), (-0.5, 6.0)))
    assert [q.kind for q in fps] == ["saddle", "centre"]
    assert fps[1].xy == pytest.approx([g / d, a / b], abs=1e-8)


def test_an_analytic_jacobian_gives_the_same_points():
    f = pendulum()
    jac = lambda x, y: [[0.0, 1.0], [-np.cos(x), -0.25]]  # noqa: E731
    a = sm.fixed_points(f, ((-4.0, 4.0), (-2.0, 2.0)))
    b = sm.fixed_points(f, ((-4.0, 4.0), (-2.0, 2.0)), jac=jac)
    assert [q.name for q in a] == [q.name for q in b]
    np.testing.assert_allclose([q.xy for q in a], [q.xy for q in b], atol=1e-9)


def test_nullclines_lie_where_each_component_vanishes():
    f = lambda x, y: (y - x ** 2 + 1, x + y - 1)  # noqa: E731
    box = ((-2.0, 2.0), (-2.0, 3.0))
    nu, nv = sm.nullclines(f, box, n=150)
    assert nu and nv
    h = 5.0 / 150
    for lines, k in ((nu, 0), (nv, 1)):
        P = np.vstack(lines)
        val = np.asarray(f(P[:, 0], P[:, 1])[k], float)
        assert np.abs(val).max() < 4 * h * h + 1e-9, "linear interpolation: exact up to the curvature"
    # where the two nullclines cross is a fixed point
    for fp in sm.fixed_points(f, box):
        assert min(np.hypot(*(np.vstack(nu) - fp.xy).T)) < 2 * h


def test_a_pole_is_not_a_nullcline():
    f = lambda x, y: (np.tan(x), y)  # noqa: E731
    nu, _ = sm.nullclines(f, ((-1.0, 4.0), (-1.0, 1.0)), n=101)
    xs = np.concatenate([L[:, 0] for L in nu])
    assert np.all(np.abs(np.sin(xs)) < 0.05), "only x = 0 and x = π, not the pole at π/2"


def test_a_saddles_separatrices_follow_its_eigenvectors():
    f = lambda x, y: (x + 0 * y, -y + 0.3 * x)  # noqa: E731
    fp, = sm.fixed_points(f, ((-1.0, 1.0), (-1.0, 1.0)))
    sp = sm.separatrices(f, fp, ((-1.0, 1.0), (-1.0, 1.0)), t=12)
    assert len(sp["stable"]) == len(sp["unstable"]) == 2
    for path in sp["stable"]:
        assert np.abs(path[:, 0]).max() < 1e-6 and np.abs(path[:, 1]).max() > 0.9, "the y axis"
    for path in sp["unstable"]:
        x, y = path[:, 0], path[:, 1]
        np.testing.assert_allclose(y, 0.15 * x, atol=1e-5)       # the eigenvector (1, 0.15) of eigenvalue 1
        assert np.abs(x).max() > 0.9
    node, = sm.fixed_points(lambda x, y: (-x, -2 * y), ((-1.0, 1.0), (-1.0, 1.0)))
    assert sm.separatrices(lambda x, y: (-x, -2 * y), node) == {"stable": [], "unstable": []}


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_the_portrait_draws_its_layers_and_returns_them(engine):
    from splinx.morph import capture
    P = sx.Plot(20, 20, 300, 200, (-7.0, 7.0), (-3.0, 3.0))
    out = {}
    d = capture(lambda: out.update(sm.phase_portrait(P, pendulum(), starts=[(0.5, 2.3), (-4.0, 2.5)], t=20,
                                                     arrows=8)))
    assert len(out["points"]) == 5 and out["paths"].shape == (1001, 2, 2)
    assert len(out["separatrices"]) == 5 and sum(len(s["stable"]) for s in out["separatrices"]) == 4
    x0, y0, x1, y1 = d.bbox()
    assert x0 >= 20 - 4 and x1 <= 320 + 4 and y0 >= 20 - 4 and y1 <= 220 + 4, "everything inside the window"
    # the paths end near the stable points they spiral into
    ends = out["paths"][-1]
    assert np.all(np.min(np.abs(ends[:, :1] - np.array([[-2 * np.pi, 0, 2 * np.pi]])), 1) < 0.2)
