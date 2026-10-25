"""splinx.math.manifold, surfaces: areas from the first fundamental form, normals, the frame round a Möbius band,
metric ellipses, Tissot's indicatrix and blended metrics."""
import numpy as np
import pytest

from splinx import draw as sx


class Rec:
    def __init__(self):
        self.q = []

    def queue(self, command, **params):
        self.q.append((command, params))


@pytest.fixture
def rec(monkeypatch):
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(300, 300)
    return r


def test_areas_of_sphere_and_torus():
    import splinx.math.manifold as mf
    assert mf.ParamSurface.sphere(1.0).area() == pytest.approx(4 * np.pi, rel=1e-3)
    assert mf.ParamSurface.torus(1.0, 0.4).area() == pytest.approx(4 * np.pi ** 2 * 0.4, rel=1e-3)


def test_torus_area_density_is_r_times_R_plus_r_cos_v():
    import splinx.math.manifold as mf
    s = mf.ParamSurface.torus(1.0, 0.4)
    U, V = s.params(7, 9)
    assert np.allclose(s.area_density(U, V), 0.4 * (1 + 0.4 * np.cos(V)), rtol=1e-6)


def test_sphere_normals_point_radially():
    import splinx.math.manifold as mf
    s = mf.ParamSurface.sphere()
    U, V = s.params(9, 9)
    n = s.normal(U, V)
    p = np.stack(s(U, V), -1)
    assert np.allclose(np.abs((n * p).sum(-1)), 1, atol=1e-6)


def test_the_frame_round_a_moebius_band_comes_back_reflected():
    import splinx.math.manifold as mf
    m = mf.ParamSurface.moebius()
    u = np.linspace(0, 2 * np.pi, 400)
    P, e1, e2, n = m.frame_along(u, 0 * u)
    assert np.allclose(P[0], P[-1], atol=1e-9)
    assert n[0] @ n[-1] == pytest.approx(-1, abs=1e-6), "the normal returns reversed"
    t = mf.ParamSurface.torus()
    P, e1, e2, n = t.frame_along(u, 0 * u)
    assert n[0] @ n[-1] == pytest.approx(1, abs=1e-6)


def test_metric_ellipse_and_blend():
    import splinx.math.manifold as mf
    G = np.array([[4.0, 0.0], [0.0, 1.0]])
    e = mf.metric_ellipse(G, 1.0)
    assert np.allclose(np.einsum("ni,ij,nj->n", e, G, e), 1)
    g1 = np.broadcast_to(np.eye(2), (5, 2, 2))
    g2 = np.broadcast_to(G, (5, 2, 2))
    w = np.c_[np.linspace(0, 1, 5), 1 - np.linspace(0, 1, 5)]
    B = mf.blend_metrics([g1, g2], w)
    assert np.all(np.linalg.eigvalsh(B) > 0)
    assert np.allclose(B[0], G) and np.allclose(B[-1], np.eye(2))


def test_tissot_draws_two_paths(rec):
    import splinx.math.manifold as mf
    P = sx.Plot(0, 0, 300, 300, (-1, 1), (-1, 1))
    mf.tissot(P, lambda x, y: np.broadcast_to(np.eye(2), x.shape + (2, 2)), n=6)
    assert len([1 for c, _ in rec.q if c == "path.create"]) == 2
