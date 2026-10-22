"""splinx.math.prob, bridges: Brownian bridge end points and variance, the Schrödinger bridge's marginals and its
σ → 0 limit (the OT plan), the I2SB toy's exact posterior."""
import numpy as np
import pytest

import splinx.math.prob as sp


def test_brownian_bridge_pins_and_variance():
    a = np.zeros((20000, 2))
    b = np.ones((20000, 2))
    ts = np.linspace(0, 1, 11)
    X = sp.brownian_bridge(a, b, ts, sigma=0.7, seed=1)
    assert np.allclose(X[0], a) and np.allclose(X[-1], b)
    for k in (3, 5, 8):
        t = ts[k]
        assert np.allclose(X[k].mean(0), t, atol=0.01)
        assert np.allclose(X[k].var(0), 0.49 * t * (1 - t), rtol=0.04)
    Y = sp.brownian_bridge(a[:5], b[:5], ts, sigma=0.0, seed=1)
    assert np.allclose(Y, (1 - ts)[:, None, None] * a[:5] + ts[:, None, None] * b[:5]), "σ = 0: straight lines"
    fwd = sp.brownian_bridge(a[:5], b[:5], ts, sigma=0.7, seed=1)
    back = sp.brownian_bridge(a[:5], b[:5], ts[::-1], sigma=0.7, seed=1)
    assert np.allclose(back, fwd[::-1]), "a reversed grid gives the same paths backwards"


def test_schrodinger_bridge_marginals_and_ot_limit():
    mu = sp.Cloud.crescent(30, seed=1)
    nu = sp.Cloud.ring(30, seed=2)
    sb = sp.SchrodingerBridge(mu, nu, sigma_max=1.0, sigma_min=0.02, stages=24)
    for s, tol in ((0.0, 1e-6), (1.0, 1e-6), (0.5, 0.01 / 30)):  # between stages the plan is interpolated
        pl = sb.plan(s)
        assert np.allclose(pl.P.sum(1), mu.w, atol=tol) and np.allclose(pl.P.sum(0), nu.w, atol=tol)
    assert sb.sigma(0) == pytest.approx(1.0) and sb.sigma(1) == pytest.approx(0.02)
    assert sb.plan(1.0).cost == pytest.approx(sp.ot_exact(mu, nu).cost, rel=0.01), "σ → 0: the OT plan"
    ts = np.linspace(0, 1, 9)
    Z = sb.paths(ts, 1.0)
    x, y = sb.pairs(1.0)
    assert np.allclose(Z[0], x) and np.allclose(Z[-1], y)


def test_i2sb_toy_posterior_is_exact():
    clean = sp.GMM([0.3, 0.7], [[-1.0, 0.0], [1.0, 0.5]], [0.05, 0.1])
    toy = sp.I2SBToy(clean, tau=0.5)
    y = np.array([[0.2, 0.1]])
    post = toy.posterior(y)[0]
    # importance check: E[x | y] with prior samples weighted by the likelihood
    x = clean.sample(400000, seed=3)
    w = np.exp(-((x - y) ** 2).sum(1) / (2 * 0.25))
    assert np.allclose((w[:, None] * x).sum(0) / w.sum(), post.mean, atol=0.01)
    one = sp.I2SBToy(sp.GMM(None, [[0.0, 0.0]], 1.0), tau=1.0)
    assert np.allclose(one.posterior_mean(np.array([[2.0, -2.0]])), [[1.0, -1.0]]), "Gaussian: shrink halfway"
    xs, ys = toy.degrade(500, seed=1)
    x0 = toy.posterior_sample(ys, seed=2)
    P = toy.paths(ys, x0, np.linspace(1, 0, 21))
    assert np.allclose(P[0], ys) and np.allclose(P[-1], x0)
    assert sp.path_length(np.stack([np.zeros((3, 2)), np.ones((3, 2))])) == pytest.approx(np.sqrt(2))
