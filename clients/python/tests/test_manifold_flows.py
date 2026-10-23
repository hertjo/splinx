"""splinx.math.manifold, flows and homotopies: rk4 flows, tiles dragged by a flow (areas grow by div X), the swept
ribbon (∫γ₁α − ∫γ₀α = ∫ dα), ray potentials and the cube lemma."""
import time

import numpy as np
import pytest

from splinx import draw as sx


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


P = lambda: sx.Plot(0, 0, 400, 400, (-2, 2), (-2, 2))  # noqa: E731


def test_flow_of_a_rotation():
    import splinx.math.manifold as mf
    rot = lambda x, y: (-y, x)  # noqa: E731
    X = mf.flow_map(rot, np.array([[1.0, 0.0]]), t=np.pi / 2)
    assert np.allclose(X, [[0, 1]], atol=1e-6)


def test_tiles_grow_by_the_divergence(rec):
    import splinx.math.manifold as mf
    field = lambda x, y: (0.3 * x, 0.3 * y)  # noqa: E731   div = 0.6: areas grow by e^{0.6 t}
    d = mf.FormTransport(P(), field, n=6, T=1.0, window=(-1, 1, -1, 1))
    assert np.allclose(d.areas(1.0) / d.area0, np.exp(0.6), rtol=1e-3)
    swirl = lambda x, y: (-y, x)  # noqa: E731
    d2 = mf.FormTransport(P(), swirl, n=6, T=1.0, window=(-1, 1, -1, 1))
    assert np.allclose(d2.areas(1.0) / d2.area0, 1, rtol=1e-3)
    assert mf.divergence2(field, np.array([0.3]), np.array([0.1]))[0] == pytest.approx(0.6)
    d.time._now = 0.5
    t0 = time.perf_counter()
    d()
    assert time.perf_counter() - t0 < 0.03 and len(rec.paths()) <= 10


def test_ribbon_difference_equals_swept_integral(rec):
    import splinx.math.manifold as mf
    alpha = lambda x, y: (-y * np.cos(x), x + 0.4 * x * x * y)  # noqa: E731

    def H(s, t):
        a = 2 * np.pi * s
        r = 0.6 + 0.8 * t + 0.2 * np.cos(3 * a) * t
        return r * np.cos(a) + 0.2 * t, r * np.sin(a)
    rib = mf.SweptRibbon(P(), H, alpha)
    for t in (0.3, 1.0):
        assert rib.swept(t) == pytest.approx(rib.difference(t), rel=2e-3)
    rib.t._now = 0.6
    rib()
    assert len(rec.paths()) <= 14


def test_ray_potential_is_a_primitive():
    import splinx.math.manifold as mf
    f = lambda x, y: x * x * y + np.sin(y)  # noqa: E731
    alpha = lambda x, y: (2 * x * y, x * x + np.cos(y))  # noqa: E731
    X, Y = np.meshgrid(np.linspace(-1, 1, 7), np.linspace(-1, 1, 7))
    assert np.allclose(mf.ray_potential(alpha, X, Y, (0.2, 0.1)), f(X, Y) - f(0.2, 0.1), atol=1e-3)


def test_cube_lemma_stages(rec):
    import splinx.math.manifold as mf
    f = lambda x, y: np.exp(-((x - .35) ** 2 + (y - .6) ** 2) / .01) - np.exp(-((x - .65) ** 2 + (y - .35) ** 2) / .012)  # noqa: E731
    c = mf.CubeLemma(sx.Plot(0, 0, 300, 300, (0, 1), (0, 1)), f)
    assert abs(c.f.mean()) < 1e-12
    assert np.allclose(c.h.mean(1), 0, atol=1e-12), "every column of h integrates to 0"
    assert np.allclose(c.u[:, -1], 0, atol=1e-12), "u vanishes at the top"
    assert np.allclose(np.diff(c.u, axis=1) * len(c.ys), c.h[:, 1:], atol=1e-9)
    for s in (0, 0.5, 1.5, 2.5, 3):
        c.stage._now = s
        c()
