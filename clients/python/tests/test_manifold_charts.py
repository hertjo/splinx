"""splinx.math.manifold, charts: stereographic charts and their inversion transition (orientation reversing
unless flipped), angle charts, the chart pair and the integral bars."""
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
    sx._check.begin(600, 300)
    return r


def test_stereographic_round_trip_and_domain():
    import splinx.math.manifold as mf
    rng = np.random.default_rng(3)
    p = rng.normal(size=(200, 3))
    p /= np.linalg.norm(p, axis=1, keepdims=True)
    for pole in (1, -1):
        for flip in (False, True):
            c = mf.stereographic(pole, flip)
            assert np.allclose(c.inv(c.phi(p)), p, atol=1e-9)
            assert not c.contains(np.array([0, 0, pole]))
    # agrees with the math pack's own stereographic projection from N
    import splinx.math as sm
    z = sm.stereo(p)
    assert np.allclose(mf.stereographic(1).phi(p), np.c_[z.real, z.imag])


def test_transition_is_inversion_and_reverses_orientation():
    import splinx.math.manifold as mf
    A = mf.Atlas([mf.stereographic(1), mf.stereographic(-1)])
    x, y = np.array([0.5, 1.0, -2.0]), np.array([0.3, -1.0, 0.7])
    u, v = A.transition(0, 1)(x, y)
    q = x * x + y * y
    assert np.allclose(u, x / q) and np.allclose(v, y / q)
    assert np.allclose(A.det(0, 1, x, y), -1 / q ** 2, rtol=1e-5)
    B = mf.Atlas([mf.stereographic(1), mf.stereographic(-1, flip=True)])
    assert np.all(B.det(0, 1, x, y) > 0), "the flipped south chart makes an oriented atlas"
    u, v = A.transition(0, 1)(np.array([0.0]), np.array([0.0]))
    assert np.isnan(u[0]), "the south pole is not in the south chart"


def test_angle_charts_overlap_with_translations():
    import splinx.math.manifold as mf
    A = mf.Atlas([mf.angle_chart(0, 2.0), mf.angle_chart(np.pi, 2.0)])
    u, _ = A.transition(0, 1)(np.array([1.5, -1.5]), np.zeros(2))
    assert np.allclose(u, [1.5 - np.pi, -1.5 + np.pi])
    assert A.overlap(0, 1, np.array([[1.5, 0.0], [0.0, 0.0]])).tolist() == [True, False]


def test_chart_pair_draws_both_windows_cheaply(rec):
    import splinx.math as sm
    import splinx.math.manifold as mf
    A = mf.Atlas([mf.stereographic(1), mf.stereographic(-1)])
    cp = mf.ChartPair(sx.Plot(0, 0, 280, 280, (-2.2, 2.2), (-2.2, 2.2)),
                      sx.Plot(300, 0, 280, 280, (-2.2, 2.2), (-2.2, 2.2)), A, point=(0.8, 0.4))
    assert cp.det() < 0
    t0 = time.perf_counter()
    cp()
    assert time.perf_counter() - t0 < 0.03
    paths = rec.paths()
    assert len(paths) <= 16
    fills = [p["appearance"].get("fill") for p in paths]
    assert sm.math_theme().neg in fills, "the image cell is reversed"
    assert sm.math_theme().pos in fills, "the source cell is a positive square"


def test_bars_fill_and_stack(rec):
    import splinx.math.manifold as mf
    bars = mf.IntegralBars(0, 0, 200, 100, [1.0, 2.0, 1.0])
    assert bars.total() == 4.0
    bars.progress._now = 3.0
    bars.merge._now = 1.0
    bars()
    rects = [p for c, p in rec.q if c == "shape.rectangle"]
    assert len(rects) == 3
    assert sum(r["height"] for r in rects) == pytest.approx(100.0)
    tops = sorted(r["y"] for r in rects)
    assert tops[0] == pytest.approx(0.0), "the stack reaches the top: the sum"
