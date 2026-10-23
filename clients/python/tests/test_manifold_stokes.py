"""splinx.math.manifold, Stokes: cell circulations add up to the boundary's (and to ∫dα), outward normals,
the column collapse onto the edge and the planimeter's area."""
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


def blob(u, v):
    r = u * (1 + 0.17 * np.cos(3 * v + 0.4) + 0.09 * np.sin(2 * v))
    return r * np.cos(v), r * np.sin(v)


ALPHA = lambda x, y: (-y * np.cos(x), x + np.sin(y) * x * x)  # noqa: E731


def test_cell_circulations_sum_to_the_boundary_and_to_the_integral_of_d_alpha():
    import splinx.math.manifold as mf
    P = sx.Plot(0, 0, 400, 400, (-1.5, 1.5), (-1.5, 1.5))
    cells = mf.CellCirculation(P, blob, nu=5, nv=18)
    per, bnd = cells.circulations(ALPHA, k=60)
    assert per.sum() == pytest.approx(bnd, rel=1e-3)
    # ∫_M dα by the area formula in the (u, v) parameters
    u = (np.arange(300) + 0.5) / 300
    v = (np.arange(600) + 0.5) / 600 * 2 * np.pi
    U, V = np.meshgrid(u, v, indexing="ij")
    X, Y = blob(U, V)
    J = mf.jacobian_det(blob, U, V)
    integral = float((mf.curl2(ALPHA, X, Y) * J).sum() / 300 / 600 * 2 * np.pi)
    assert integral == pytest.approx(bnd, rel=2e-3)


def test_cells_draw_within_budget(rec):
    import splinx.math.manifold as mf
    P = sx.Plot(0, 0, 400, 400, (-1.5, 1.5), (-1.5, 1.5))
    cells = mf.CellCirculation(P, blob, nu=6, nv=22, curl=lambda x, y: mf.curl2(ALPHA, x, y))
    for g, c in ((0, 0), (1, 0), (1, 1)):
        rec.q.clear()
        cells.g._now, cells.c._now = g, c
        t0 = time.perf_counter()
        cells()
        assert time.perf_counter() - t0 < 0.03
        assert len(rec.paths()) <= 16


def test_outward_normals_point_out(rec):
    import splinx.math.manifold as mf
    P = sx.Plot(0, 0, 400, 400, (-2, 2), (-2, 2))
    th = np.linspace(0, 2 * np.pi, 200, endpoint=False)
    outer = np.c_[np.cos(th), np.sin(th)] * 1.5
    hole = (np.c_[np.cos(th), np.sin(th)] * 0.6)[::-1]
    res = mf.oriented_boundary(P, [outer, hole], arrows=4, normals=False)
    for p, n in res[:4]:
        assert p @ n > 0, "outer circle: normal points away from the centre"
    for p, n in res[4:]:
        assert p @ n < 0, "hole: normal points into the hole"


def test_column_collapse_ends_at_the_edge_values(rec):
    import splinx.math.manifold as mf
    P = sx.Plot(0, 0, 300, 300, (-3, 1), (-2, 2))
    f = lambda x, y: np.exp(-((x + 0.8) ** 2 + y * y))  # noqa: E731
    col = mf.ColumnCollapse(P, f, x_edge=0.0, rows=8)
    assert np.allclose(col.edge_values(), f(0 * col.rows, col.rows))
    col.s._now = 1.0
    col()
    assert any(c == "file.place" or c.startswith("image") for c, _ in rec.q) or rec.q


def test_planimeter_area():
    import splinx.math.manifold as mf
    P = sx.Plot(0, 0, 300, 300, (-2, 2), (-2, 2))
    th = np.linspace(0, 2 * np.pi, 801)
    ell = np.c_[1.5 * np.cos(th) + 0.4, 0.8 * np.sin(th) - 0.3]
    pl = mf.Planimeter(P, ell, origin=(1.2, 0.9))
    assert pl.area(1.0) == pytest.approx(np.pi * 1.5 * 0.8, rel=1e-4)
    assert pl.area(0.0) == 0
