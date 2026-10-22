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


# ---------------------------------------------------------------- 3D: tetrahedron, products
def test_view3_is_orthographic():
    v = sp.View3(0, 0, 1.0, az=37, el=21)
    X = np.random.default_rng(0).normal(size=(30, 3))
    Q, d = v.proj(X)
    # an orthographic view is a rotation followed by dropping depth: lengths are kept in (x, −y, depth)
    R = np.c_[Q[:, 0], -Q[:, 1], d]
    assert np.allclose(np.linalg.norm(R, axis=1), np.linalg.norm(X, axis=1))


def test_tetrahedron_is_regular_and_slices_are_scaled_triangles(rec):
    from splinx.math.prob.simplex import _TET
    D = np.linalg.norm(_TET[:, None] - _TET[None], axis=2)
    assert np.allclose(D[np.triu_indices(4, 1)], D[0, 1])
    tet = sp.Tetrahedron(200, 150, 200, slice=0.3)
    S = tet.slice_points(0.3)
    assert np.allclose(S.sum(1), 1) and np.allclose(S[:, 3], 0.3)
    X = tet.xyz(S)
    assert np.allclose(np.linalg.norm(X[0] - X[1]), 0.7 * D[0, 1])
    tet()
    assert len(rec.paths()) <= 4 + 1 + 1 + 1, "faces, hidden edges, the slice, visible edges"


@pytest.mark.parametrize("sizes", [(2, 2), (3, 2), (3, 3)])
def test_product_simplex_skeleton_and_layouts(rec, sizes):
    X = sp.ProductSimplex(sizes)
    v1, v2 = sizes
    assert len(X.vertices) == v1 * v2
    assert len(X.edges) == v1 * v2 * (v1 - 1 + v2 - 1) // 2, "the product of two complete graphs"
    # the layouts are affine in (p, q): midpoints map to midpoints
    g = np.random.default_rng(1)
    a = np.c_[sp.Dirichlet(np.ones(v1)).sample(5, g), sp.Dirichlet(np.ones(v2)).sample(5, g)]
    b = np.c_[sp.Dirichlet(np.ones(v1)).sample(5, g), sp.Dirichlet(np.ones(v2)).sample(5, g)]
    assert np.allclose(X.xyz((a + b) / 2), (X.xyz(a) + X.xyz(b)) / 2)
    X()
    assert len(rec.paths()) <= 5 + 3 + 2


def test_duoprism_uses_the_papers_map():
    X = sp.ProductSimplex((3, 3), phi=0.4, beta=0.55)
    p, q = np.array([0.2, 0.5, 0.3]), np.array([0.6, 0.1, 0.3])
    TRI = np.array([[0.0, 1.0], [-0.866, -0.5], [0.866, -0.5]])
    u1 = np.array([0.7 * np.cos(0.4), 0.7 * np.sin(0.4), 0.45])
    u2 = np.array([-0.7 * np.sin(0.4), 0.7 * np.cos(0.4), 0.45 * 0.35])
    Q = q @ TRI
    want = np.r_[p @ TRI, 0.0] + 0.55 * (Q[0] * u1 + Q[1] * u2)
    assert np.allclose(X.xyz(np.r_[p, q]), want)


# ---------------------------------------------------------------- Fisher–Rao and Hellinger
def _fr_length(path):
    """Length of a path in the Fisher metric Σ dp² / p (midpoint rule)."""
    d = np.diff(path, axis=0)
    m = 0.5 * (path[1:] + path[:-1])
    return np.sqrt((d ** 2 / m).sum(1)).sum()


def test_fisher_rao_distance_is_the_length_of_its_geodesic():
    g = np.random.default_rng(5)
    for _ in range(5):
        p, q = sp.Dirichlet([2, 2, 2]).sample(2, g)
        path = sp.fisher_rao_geodesic(p, q, np.linspace(0, 1, 4001))
        assert np.allclose(path[0], p) and np.allclose(path[-1], q)
        assert _fr_length(path) == pytest.approx(sp.fisher_rao(p, q), rel=1e-5)
        # constant speed, and shorter than the straight mixture path in this metric
        half = sp.fisher_rao_geodesic(p, q, np.array([0.5]))[0]
        assert sp.fisher_rao(p, half) == pytest.approx(sp.fisher_rao(p, q) / 2, rel=1e-9)
        straight = p + (q - p) * np.linspace(0, 1, 4001)[:, None]
        assert _fr_length(straight) >= sp.fisher_rao(p, q) - 1e-9


def test_hellinger_is_the_chord_and_bounds():
    p, q = np.array([0.7, 0.2, 0.1]), np.array([0.1, 0.3, 0.6])
    chord = np.linalg.norm(sp.sqrt_lift(p) - sp.sqrt_lift(q))
    assert sp.hellinger(p, q) == pytest.approx(chord / np.sqrt(2))
    assert sp.fisher_rao(np.eye(3)[0], np.eye(3)[1]) == pytest.approx(np.pi)
    assert sp.hellinger(np.eye(3)[0], np.eye(3)[1]) == pytest.approx(1.0)
    # chord ≤ arc: 2·√2 H ≤ d_FR
    assert 2 * np.sqrt(2) * sp.hellinger(p, q) <= sp.fisher_rao(p, q) + 1e-12


def test_fisher_rao_grid_is_curved_and_evenly_spaced(rec):
    T = sp.Ternary(200, 150, 180, grid=4, geometry="fisher_rao")
    lines = T.fisher_rao_lines()
    assert len(lines) == 3 * 3
    e1 = np.eye(3)[0]
    ends = [T.bary(L[[0, -1]]) for L in lines[:3]]
    d = [sp.fisher_rao(e1, E[0]) for E in ends]
    assert np.allclose(d, [np.pi / 4, np.pi / 2, 3 * np.pi / 4]), "endpoints evenly spaced in FR distance"
    mid = T.bary(lines[1][len(lines[1]) // 2])
    assert abs(mid[0] - ends[1][0][0]) > 0.02, "not the straight line p₁ = const"
    T()
    assert len(rec.paths()) == 2
    with pytest.raises(ValueError):
        sp.Ternary(0, 0, 10, geometry="hyperbolic")
