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


# ---------------------------------------------------------------- matrix, annealing, potentials
def _rect_area(d):
    import re
    nums = [float(v) for v in re.findall(r"-?\d+\.\d+", d)]
    w = np.array(nums[2::5])
    h = np.array(nums[3::5])
    return float((np.abs(w) * h).sum())


def test_coupling_matrix_runs_nested_and_within_budget(rec):
    g = np.random.default_rng(4)
    M = g.random((64, 64)) ** 6
    M[g.random((64, 64)) < 0.5] = 0
    cm = sp.CouplingMatrix(M, 0, 0, 128, 128, levels=10)
    cm()
    paths = rec.paths()
    cells = [p for p in paths if p["appearance"].get("fill") not in (None,) and "h" in p["d"] and "v" in p["d"]]
    assert len(paths) <= 10 + 2 + 1, "levels + two marginals + the frame"
    areas = [_rect_area(p["d"]) for p in cells]
    assert areas[0] == pytest.approx((M > 0).sum() * 4.0, rel=1e-6), "level ≥ 1 covers exactly the non-zero cells"
    assert all(x >= y - 1e-9 for x, y in zip(areas, areas[1:])), "nested: each level inside the one below"


def test_sinkhorn_anneal_schedule_cost_and_limit():
    xs = np.linspace(-2, 2, 30)
    a = sp.GMM([0.5, 0.5], [[-1.0], [1.0]], [0.1, 0.2]).pdf(xs)
    b = np.exp(-xs ** 2)
    A = sp.SinkhornAnneal(sp.Cloud(xs, a), sp.Cloud(xs + 0.05, b), eps_hi=2.0, eps_lo=1e-3, stages=20)
    assert A.eps(0) == pytest.approx(2.0) and A.eps(1) == pytest.approx(1e-3)
    costs = [A.cost(s) for s in np.linspace(0, 1, 21)]
    assert all(c1 >= c2 - 1e-4 * c2 for c1, c2 in zip(costs, costs[1:])), "the cost falls along the anneal"
    assert costs[-1] - A.exact.cost < 0.02 * A.exact.cost
    assert A.P(0.37).sum() == pytest.approx(1.0)
    K = sp.KantorovichPotentials(P, A)
    A.s._now = 0.0
    g0 = K.gaps_now().max()
    A.s._now = 1.0
    g1 = K.gaps_now().max()
    assert g1 < 0.05 * g0 and g1 < 1e-2, "the gaps close on the support as ε → 0"
    assert sp.KantorovichPotentials(P, A.exact).gaps_now().max() < 1e-9, "exact duals: no gaps on the support"


def test_potentials_and_lines_budgets(rec):
    xs = np.linspace(-2, 2, 24)
    A = sp.SinkhornAnneal(xs[:, None], (xs + 0.3)[:, None], stages=8)
    sp.KantorovichPotentials(P, A)()
    assert len(rec.paths()) <= 4 + 1
    rec.q.clear()
    A = sp.SinkhornAnneal(np.c_[xs, np.sin(xs)], np.c_[xs, np.cos(xs)], stages=8)
    A.lines(P)()
    assert 1 <= len(rec.paths()) <= 6


# ---------------------------------------------------------------- quantiles and the Gaussian Brenier map
def test_quantile_view_area_is_w1_and_mix_ends(rec):
    g = np.random.default_rng(8)
    x, y = g.normal(size=37), g.normal(size=23) * 0.5 + 1
    a, b = g.random(37), g.random(23)
    q = sp.QuantileView(sx.Plot(0, 0, 100, 100, (0, 1), (-4, 4)), x, y, a, b)
    assert q.distance() == pytest.approx(sp.wp_1d(x, y, 1, a, b), abs=1e-12)
    area = (np.diff(q.s) * np.abs(q.qx - q.qy)).sum()
    assert area == pytest.approx(q.distance())
    q.t._now = 0.5
    q()
    assert len(rec.paths()) == 4, "shade, two quantile functions, the mix"
    q2 = sp.QuantileView(P, x, y, a, b, p=2)
    assert q2.distance() == pytest.approx(sp.wp_1d(x, y, 2, a, b), abs=1e-12)


def test_gaussian_brenier_costs_and_pushforwards(rec):
    m1, S1 = np.array([0.0, 0.0]), np.array([[0.6, 0.2], [0.2, 0.3]])
    th = np.radians(110)
    A = np.array([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]]) @ np.diag([1.3, 0.7])
    m2, S2 = np.array([1.0, 0.5]), A @ S1 @ A.T
    gb = sp.GaussianBrenier(P, m1, S1, m2, S2, n=4000)
    assert gb.cost() == pytest.approx(gb.w2 ** 2, rel=1e-9), "the Brenier map costs W2²"
    Y = gb.positions(1.0)
    assert np.allclose(np.cov(Y.T), S2, atol=0.05) and np.allclose(Y.mean(0), m2, atol=0.05)
    lin = sp.GaussianBrenier(P, m1, S1, m2, S2, n=4000, map=(A, m2 - A @ m1))
    assert lin.cost() > gb.cost() + 0.1
    Z = lin.positions(1.0)
    assert np.allclose(np.cov(Z.T), S2, atol=0.05), "the other map pushes the source onto the target too"
    emp = np.mean(((gb.positions(1.0) - gb.x) ** 2).sum(1))
    assert emp == pytest.approx(gb.w2 ** 2, rel=0.05)
    errs = []
    for k in (40, 400):
        x, y = gb.empirical(k)
        errs.append(np.mean(((x @ gb.A.T + gb.b - y) ** 2).sum(1)))
    assert errs[1] < errs[0] and errs[1] < 0.25 * gb.w2 ** 2, "the empirical plan approaches the Brenier map"
    gb.t._now = 0.5
    gb()
    assert len(rec.paths()) <= 4, "two ellipse pairs, the current ellipse, the samples"
