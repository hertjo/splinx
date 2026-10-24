"""splinx.math.prob, the simplex: barycentric round trips, the lattice mesh, Dirichlet normalisation and moments,
ternary drawing budgets and mesh bands."""
import math

import numpy as np
import pytest

from splinx import draw as sx
import splinx.math.prob as sp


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


def test_barycentric_round_trip_and_vertices():
    T = sp.Ternary(200, 150, 180)
    p = sp.Dirichlet([1, 1, 1]).sample(50)
    assert np.allclose(T.bary(T.pt(p)), p)
    assert np.allclose(T.pt(np.eye(3)), T.V)
    assert np.allclose(T.pt([1 / 3, 1 / 3, 1 / 3]), [200, 150]), "the centroid is the centre"
    side = np.linalg.norm(T.V[0] - T.V[1])
    assert side == pytest.approx(180) and np.linalg.norm(T.V[2] - T.V[0]) == pytest.approx(180)


@pytest.mark.parametrize("n", [1, 2, 7, 20])
def test_simplex_mesh_covers_the_triangle(n):
    V, F = sp.simplex_mesh(n)
    assert len(V) == (n + 1) * (n + 2) // 2 and len(F) == n * n
    assert np.allclose(V.sum(1), 1) and (V >= 0).all()
    xy = V[:, :2] @ np.array([[0, 0], [1, 0]], float) + V[:, 2:3] * np.array([0.5, math.sqrt(3) / 2])
    a, b, c = xy[F[:, 0]], xy[F[:, 1]], xy[F[:, 2]]
    cross = (b - a)[:, 0] * (c - a)[:, 1] - (b - a)[:, 1] * (c - a)[:, 0]
    assert (cross > 0).all() or (cross < 0).all(), "one orientation"
    assert abs(np.abs(cross).sum() / 2 - math.sqrt(3) / 4) < 1e-12, "the triangles tile it exactly"


def test_dirichlet_normalises_and_matches_its_moments():
    for alpha in ([2.0, 3.0, 4.0], [0.7, 1.5, 2.5], [1, 1, 1]):
        d = sp.Dirichlet(alpha)
        # ∫ over Δ²: in coordinates (p1, p2) the density integrates to 1
        n = 600
        g = (np.arange(n) + 0.5) / n
        P1, P2 = np.meshgrid(g, g)
        ok = P1 + P2 < 1
        p = np.stack([P1[ok], P2[ok], 1 - P1[ok] - P2[ok]], 1)
        assert d.pdf(p).sum() / n ** 2 == pytest.approx(1.0, abs=2e-3 if min(alpha) >= 1 else 3e-2)
        x = d.sample(40000, seed=1)
        assert np.allclose(x.mean(0), d.mean, atol=0.006) and np.allclose(x.var(0), d.var, atol=0.004)
    assert sp.Dirichlet([1, 1, 1]).pdf([0.2, 0.3, 0.5]) == pytest.approx(2.0)
    assert sp.Dirichlet([2, 2]).logpdf([0.5, 0.6]) == -np.inf
    with pytest.raises(ValueError):
        sp.Dirichlet([1, 0, 1])


def test_ternary_draws_within_budget(rec):
    T = sp.Ternary(200, 150, 180, labels=None, grid=5)
    T()
    assert len(rec.paths()) == 2, "grid and outline"
    rec.q.clear()
    d = sp.Dirichlet([3, 2, 5])
    vals = T.bands(d.pdf, levels=8, n=40)
    paths = rec.paths()
    assert 1 <= len(paths) <= 8 and len(vals) == 41 * 42 // 2


def test_mesh_bands_area_on_a_triangle():
    from splinx.plot.fields import mesh_band_paths
    V, F = sp.simplex_mesh(60)
    xy = V[:, :2] @ np.array([[0, 0], [100, 0]], float) + V[:, 2:3] * np.array([50, 50 * math.sqrt(3)])
    vals = V[:, 2]  # {p3 ≥ ½}: the top triangle, a quarter of the area
    d = mesh_band_paths(xy, F, vals, [0.5], tol=0, min_area=0)[0]
    nums = np.array([float(v) for v in __import__("re").findall(r"-?\d+(?:\.\d+)?", d)]).reshape(-1, 2)
    x, y = nums[:, 0], nums[:, 1]
    area = 0.5 * abs((x * np.roll(y, -1) - np.roll(x, -1) * y).sum())
    assert area == pytest.approx(0.25 * 0.5 * 100 * 50 * math.sqrt(3), rel=1e-3)
