"""splinx.math.manifold, bumps: the flat function, the smooth step and bumps, partitions of unity on the interval,
circle, plane and sphere (non-negative, sum 1, supports inside the cover), the stacked ring and the build-up."""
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


def test_flat_exp_is_flat_at_zero():
    import splinx.math.manifold as mf
    assert mf.flat_exp(-1.0) == 0 and mf.flat_exp(0.0) == 0
    h = np.array([1e-1, 5e-2, 2.5e-2])
    # f(h)/h^n → 0 for every n: the one-sided derivatives at 0 vanish
    for n in (1, 3, 6):
        q = mf.flat_exp(h) / h ** n
        assert q[-1] < q[0] and q[-1] < 1e-6


def test_smooth_step_and_radial_bump():
    import splinx.math.manifold as mf
    t = np.linspace(-1, 2, 301)
    g = mf.smooth_step(t)
    assert np.all(g[t <= 0] == 0) and np.all(g[t >= 1] == 1)
    assert np.all(np.diff(g) >= -1e-15) and mf.smooth_step(0.5) == pytest.approx(0.5)
    r = np.linspace(0, 3, 61)
    b = mf.radial_bump(r, 1.0, 2.0)
    assert np.all(b[r <= 1] == 1) and np.all(b[r >= 2] == 0)
    assert mf.standard_bump(0.0) == 1 and mf.standard_bump(1.0) == 0 and mf.standard_bump(-1.2) == 0


@pytest.mark.parametrize("kind", ["interval", "circle", "plane", "sphere"])
def test_partitions_sum_to_one_inside_their_supports(kind):
    import splinx.math.manifold as mf
    rng = np.random.default_rng(0)
    if kind == "interval":
        pu = mf.PartitionOfUnity.interval([0, 1, 2, 3], 0.8)
        x = rng.uniform(0, 3, 500)
        inside = lambda i, x: np.abs(x - pu.supports[i][0]) < pu.supports[i][1]  # noqa: E731
    elif kind == "circle":
        pu = mf.PartitionOfUnity.circle(5)
        x = rng.uniform(0, 2 * np.pi, 500)
        inside = lambda i, x: np.abs(np.angle(np.exp(1j * (x - pu.supports[i][0])))) < pu.supports[i][1]  # noqa: E731
    elif kind == "plane":
        g = np.array([(a, b) for a in range(3) for b in range(3)], float)
        pu = mf.PartitionOfUnity.plane(g, 0.9)
        x = rng.uniform(0, 2, (500, 2))
        inside = lambda i, x: np.linalg.norm(x - np.array(pu.supports[i][0]), axis=-1) < pu.supports[i][1]  # noqa: E731
    else:
        pu = mf.PartitionOfUnity.sphere(mf.PartitionOfUnity.tetrahedral(), np.radians(80))
        x = rng.normal(size=(500, 3))
        x /= np.linalg.norm(x, axis=1, keepdims=True)
        inside = lambda i, x: np.arccos(np.clip(x @ np.array(pu.supports[i][0]), -1, 1)) < pu.supports[i][1]  # noqa: E731
    W = pu.weights(x)
    assert np.all(np.isfinite(W)), "the cover covers"
    assert np.allclose(W.sum(-1), 1) and W.min() >= 0
    for i in range(pu.k):
        assert np.all(W[~inside(i, x), i] == 0), "supp ρ_i lies in U_i"


def test_uncovered_points_are_nan_and_blend_mixes():
    import splinx.math.manifold as mf
    pu = mf.PartitionOfUnity.interval([0, 1], 0.6)
    assert np.isnan(pu.weights(np.array([5.0]))).all()
    c = pu.blend(np.array([0.0, 0.5, 1.0]), ["#FF0000", "#0000FF"])
    assert c[0] == pytest.approx([255, 0, 0]) and c[1] == pytest.approx([127.5, 0, 127.5])


def test_ring_stacks_to_full_height_and_stays_cheap(rec):
    import splinx.math.manifold as mf
    pu = mf.PartitionOfUnity.circle(4)
    ring = mf.StackedBumps(200, 200, 100, pu)
    ring.amp._now = ring.norm._now = 1.0
    assert np.allclose(ring.values().sum(1), 1)
    t0 = time.perf_counter()
    ring()
    assert time.perf_counter() - t0 < 0.03
    assert len(rec.paths()) <= 2 * pu.k + 2


def test_bump_build_stages(rec):
    import splinx.math.manifold as mf
    b = mf.BumpBuild(sx.Plot(0, 0, 300, 200, (-0.5, 1.5), (-0.1, 1.1)))
    b()
    assert not rec.paths()
    for s, n in ((0.5, 1), (1.5, 2), (2.5, 2), (3.0, 1)):
        rec.q.clear()
        b.stage._now = s
        b()
        assert len(rec.paths()) == n, s
