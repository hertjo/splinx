"""splinx.math.prob, transport drawn: coupling lines in at most 6 opacity classes, McCann's interpolation (end
points are the two measures, paths of an optimal plan never cross, OKLab colour mix), path budgets."""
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


P = sx.Plot(0, 0, 400, 300, (-3, 3), (-2, 2))


def test_mass_classes_log_binned():
    m = np.array([1e-4, 1e-3, 1e-2, 1e-1, 1.0])
    c = sp.mass_classes(m, 4)
    assert c[0] == 0 and c[-1] == 3 and (np.diff(c) >= 0).all()
    assert set(sp.mass_classes(np.ones(5), 6)) == {5}


def test_coupling_lines_at_most_six_paths_and_progress(rec):
    g = np.random.default_rng(0)
    mu = sp.Cloud(g.normal(size=(40, 2)), g.random(40) ** 3)
    nu = sp.Cloud(g.normal(size=(30, 2)) + 1, g.random(30))
    plan = sp.ot_exact(mu, nu)
    L = sp.CouplingLines(P, plan, progress=0.5)
    L()
    paths = rec.paths()
    assert 1 <= len(paths) <= 6
    assert sum(p["d"].count("M") for p in paths) == (plan.P > 1e-9 * plan.P.max()).sum()
    ops = [p["appearance"]["opacity"] for p in paths]
    assert ops == sorted(ops), "heavier classes drawn later and stronger"
    # half way: every segment ends at the midpoint of its line
    i, j = L.i, L.j
    first = paths[0]["d"].split("M")[1]
    a, b = [np.array([float(v) for v in q.split(",")]) for q in first.replace(" L", "|").strip().split("|")]
    k = np.flatnonzero(L.cls == L.cls.min())[0]
    A = np.array([P.X(plan.X[i[k], 0]), P.Y(plan.X[i[k], 1])])
    B = np.array([P.X(plan.Y[j[k], 0]), P.Y(plan.Y[j[k], 1])])
    assert np.allclose(a, A, atol=0.01) and np.allclose(b, (A + B) / 2, atol=0.01)
    rec.q.clear()
    L.progress._now = 0.0
    L()
    assert not rec.paths()


def test_mccann_end_points_are_the_measures_and_paths_never_cross():
    X = sp.Cloud.crescent(120, seed=1)
    Y = sp.Cloud.ring(120, seed=2)
    plan = sp.ot_exact(X, Y)
    mc = sp.McCann(P, plan)
    assert np.allclose(np.sort(mc.positions(0.0), 0), np.sort(X.x, 0))
    assert np.allclose(np.sort(mc.positions(1.0), 0), np.sort(Y.x, 0))
    for t in (0.25, 0.5, 0.75):
        Z = mc.positions(t)
        D = np.linalg.norm(Z[:, None] - Z[None], axis=2) + np.eye(len(Z)) * 9
        assert D.min() > 1e-6, "an optimal plan's lines don't cross, so atoms never meet before t = 1"
    # cyclical monotonicity of the support (what makes that true)
    x, y = mc.x, mc.y
    c_ii = ((x - y) ** 2).sum(1)
    c_ij = ((x[:, None] - y[None]) ** 2).sum(2)
    assert (c_ii[:, None] + c_ii[None] <= c_ij + c_ij.T + 1e-9).all()


def test_mccann_colour_mix_and_size_classes(rec):
    g = np.random.default_rng(3)
    plan = sp.ot_exact(sp.Cloud(g.normal(size=(8, 2)), g.random(8)), sp.Cloud(g.normal(size=(9, 2)), g.random(9)))
    import splinx.math as sm
    mc = sp.McCann(sx.Plot(0, 0, 400, 400, (-9, 9), (-9, 9)), plan, paths=True)
    t = sm.math_theme()
    assert mc.color(0).upper() == t.sky.upper() and mc.color(1).upper() == t.violet.upper()
    mc()
    paths = rec.paths()
    assert len(paths) <= 1 + 4, "the faint paths and up to 4 size classes"
    assert sum(p["d"].count("M") for p in paths[1:]) == len(mc.m) <= 8 + 9 - 1
