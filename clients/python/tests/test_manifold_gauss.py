"""splinx.math.manifold, curvature and degree: K of sphere, torus and a surface of revolution, total curvature,
discrete Gauss–Bonnet on meshes, circle degrees, preimage signs and ∫f*ω = deg f · ∫ω."""
import numpy as np
import pytest

from splinx import draw as sx


def test_curvature_of_sphere_and_torus():
    import splinx.math.manifold as mf
    s = mf.ParamSurface.sphere(2.0)
    U, V = s.params(7, 7)
    assert np.allclose(mf.gauss_curvature(s, U, V), 0.25, rtol=1e-3)
    t = mf.ParamSurface.torus(1.0, 0.4)
    U, V = t.params(9, 9)
    assert np.allclose(mf.gauss_curvature(t, U, V), np.cos(V) / (0.4 * (1 + 0.4 * np.cos(V))), atol=1e-3)
    assert mf.total_curvature(s) == pytest.approx(4 * np.pi, rel=2e-3)
    assert abs(mf.total_curvature(t)) < 1e-3
    assert mf.total_curvature(mf.ParamSurface.peanut()) == pytest.approx(4 * np.pi, rel=1e-2)


def test_normal_patch_lies_on_the_sphere():
    import splinx.math.manifold as mf
    pts, nrm = mf.normal_patch(mf.ParamSurface.torus(), 0.3, 0.2, 0.4, 0.4, n=6)
    assert pts.shape == nrm.shape == (6, 6, 3) and np.allclose(np.linalg.norm(nrm, axis=-1), 1)


def icosphere():
    t = (1 + 5 ** 0.5) / 2
    V = np.array([[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t],
                  [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]], float)
    F = np.array([[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2],
                  [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11],
                  [6, 2, 10], [8, 6, 7], [9, 8, 1]])
    return V, F


def torus_mesh(n=24, m=12):
    u, v = np.meshgrid(np.arange(n) * 2 * np.pi / n, np.arange(m) * 2 * np.pi / m, indexing="ij")
    V = np.stack([(1 + .4 * np.cos(v)) * np.cos(u), (1 + .4 * np.cos(v)) * np.sin(u), .4 * np.sin(v)], -1).reshape(-1, 3)
    idx = lambda i, j: (i % n) * m + (j % m)  # noqa: E731
    F = [[idx(i, j), idx(i + 1, j), idx(i + 1, j + 1)] for i in range(n) for j in range(m)]
    F += [[idx(i, j), idx(i + 1, j + 1), idx(i, j + 1)] for i in range(n) for j in range(m)]
    return V, np.array(F)


def test_discrete_gauss_bonnet():
    import splinx.math.manifold as mf
    V, F = icosphere()
    assert mf.euler_characteristic(V, F) == 2
    assert mf.angle_defects(V, F).sum() == pytest.approx(4 * np.pi)
    V, F = torus_mesh()
    assert mf.euler_characteristic(V, F) == 0
    assert abs(mf.angle_defects(V, F).sum()) < 1e-9


def test_circle_degrees_and_preimages():
    import splinx.math.manifold as mf
    assert mf.circle_degree(lambda t: 3 * t) == 3
    fold = lambda t: t + 1.6 * np.sin(t)  # noqa: E731   degree 1, three preimages near the fold
    assert mf.circle_degree(fold) == 1
    pre = mf.preimages(fold, q=np.pi + 0.3)
    assert sum(s for _, s in pre) == 1
    assert sorted(s for _, s in pre) == [-1, 1, 1]
    for th, _ in pre:
        assert np.angle(np.exp(1j * (fold(th) - (np.pi + 0.3)))) == pytest.approx(0, abs=1e-3)


def test_pullback_integral_is_degree_times_integral(monkeypatch):
    import splinx.math.manifold as mf
    for f, d in ((lambda t: 3 * t, 3), (lambda t: -2 * t + 0.4 * np.sin(t), -2), (lambda t: t + 1.6 * np.sin(t), 1)):
        sp = mf.SignedPreimages(200, 200, 60, f, q=2.0)
        assert sp.signed_integral() == pytest.approx(d * sp.integral(), rel=1e-3)

    class Rec:
        q = []

        def queue(self, command, **params):
            self.q.append((command, params))
    monkeypatch.setattr(sx, "session", lambda: Rec())
    sx._check.begin(400, 400)
    sp.amount._now = 1.0
    sp()
