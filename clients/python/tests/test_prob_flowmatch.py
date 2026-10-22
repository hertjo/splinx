"""splinx.math.prob, flow matching: the closed-form marginal velocity against Monte Carlo, the flow pushes noise
onto the target, Gaussian targets end at the Brenier map, OT pairs are straight, reflow straightens, energies."""
import numpy as np
import pytest

import splinx.math.prob as sp


def test_closed_form_velocity_matches_monte_carlo():
    g = sp.GMM([0.4, 0.6], [[-1.5, 0.0], [1.0, 1.0]], [[[0.2, 0.05], [0.05, 0.1]], [[0.15, 0.0], [0.0, 0.3]]])
    fm = sp.FlowMatching(g)
    rs = sp.substream(1, "mc")
    n = 400000
    x0 = rs.standard_normal((n, 2))
    x1 = g.sample(n, seed=2)
    t = 0.55
    xt, v = sp.cond_path(x0, x1, t)
    for q in ([0.0, 0.3], [-0.6, 0.0], [0.5, 0.8]):
        near = ((xt - q) ** 2).sum(1) < 0.06 ** 2
        assert near.sum() > 300
        assert np.allclose(v[near].mean(0), fm.velocity(np.array(q), t), atol=0.08)


def test_flow_pushes_noise_onto_the_target():
    g = sp.GMM.ring(6, 1.5, 0.2)
    fm = sp.FlowMatching(g)
    x0 = sp.substream(3, "x0").standard_normal((4000, 2))
    X = fm.flow(x0, 100)[-1]
    assert np.allclose(X.mean(0), g.mean, atol=0.05) and np.allclose(np.cov(X.T), g.cov, atol=0.06)
    mid = fm.flow(x0, 100)[50]
    m = fm.marginal(0.5)
    assert np.allclose(np.cov(mid.T), m.cov, atol=0.05)


def test_gaussian_target_ends_at_the_brenier_map():
    m, S = np.array([1.0, -0.5]), np.array([[2.0, 0.6], [0.6, 0.8]])
    fm = sp.FlowMatching(sp.GMM(None, [m], [S]))
    x0 = sp.substream(4, "x0").standard_normal((50, 2))
    A, b = sp.brenier_gaussian([0, 0], np.eye(2), m, S)
    assert np.allclose(fm.flow(x0, 200)[-1], x0 @ A.T + b, atol=2e-3)


def test_ot_pairs_straight_and_reflow_straightens():
    g = sp.GMM.ring(8, 2.0, 0.2)
    x0 = sp.substream(5, "x0").standard_normal((300, 2))
    x1 = g.sample(300, seed=6)
    a, b = sp.ot_pairs(x0, x1)
    assert ((a - b) ** 2).sum(1).mean() == pytest.approx(sp.ot_exact(x0, x1).cost, rel=1e-12)
    ts = np.linspace(0, 1, 41)[:, None, None]
    straight = (1 - ts) * a[None] + ts * b[None]
    assert sp.straightness(straight) < 1e-20
    assert sp.path_energy(straight) == pytest.approx(sp.ot_exact(x0, x1).cost, rel=1e-9)
    fm = sp.FlowMatching(g).flow(x0, 60)
    rf = sp.RectifiedFlow(x0, fm[-1], bandwidth=0.08, steps=60)
    s = [sp.straightness(fm), sp.straightness(rf.paths), sp.straightness(rf.reflow())]
    assert s[0] > s[1] > s[2]
    e = [sp.path_energy(fm), sp.path_energy(rf.history[0]), sp.path_energy(rf.history[1])]
    assert e[0] > e[1] > e[2]
    for p in (fm, rf.paths):
        assert sp.path_energy(p) >= sp.ot_exact(p[0], p[-1]).cost - 1e-9, "energy ≥ W₂² of the ends"
