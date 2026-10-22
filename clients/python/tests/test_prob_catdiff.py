"""splinx.math.prob, the SDE integrator and diffusion on categories: seeded and shared noise, convergence orders,
Wright–Fisher's stationary Dirichlet moments, the Dirichlet path's normalisation and limits, CTMC transition
matrices, marginals and jump samples."""
import numpy as np
import pytest

import splinx.math.prob as sp


def test_integrate_is_seeded_and_shares_noise():
    ts = np.linspace(0, 1, 101)
    x0 = np.zeros((500, 2))
    a = sp.integrate(x0, lambda x, t: -x, 0.5, ts, seed=3)
    b = sp.integrate(x0, lambda x, t: -x, 0.5, ts, seed=3)
    assert a.shape == (101, 500, 2) and np.array_equal(a, b)
    c = sp.integrate(x0, lambda x, t: -x, lambda t: 0.5, ts, seed=3)
    assert np.allclose(a, c), "g(t) and a constant g share the same Brownian table"
    # Ornstein–Uhlenbeck dX = −X dt + σ dW: Var X_1 = σ²(1 − e^{−2})/2
    big = sp.integrate(np.zeros((20000, 1)), lambda x, t: -x, 0.5, np.linspace(0, 1, 201), seed=1)
    assert big[-1].var() == pytest.approx(0.25 * (1 - np.exp(-2)) / 2, rel=0.04)


def test_integrate_ode_orders():
    x0 = np.ones((1, 1))
    err = {}
    for m in ("em", "heun"):
        e = []
        for n in (20, 40):
            X = sp.integrate(x0, lambda x, t: -x, 0.0, np.linspace(0, 1, n + 1), method=m)
            e.append(abs(X[-1, 0, 0] - np.exp(-1)))
        err[m] = e[0] / e[1]
    assert 1.8 < err["em"] < 2.2 and 3.6 < err["heun"] < 4.4


def test_wright_fisher_relaxes_to_dirichlet():
    alpha = np.array([2.0, 3.0, 1.5])
    wf = sp.WrightFisher(alpha, np.tile([0.9, 0.05, 0.05], (4000, 1)), np.linspace(0, 12, 1201), seed=1)
    X = wf.paths[-1]
    assert np.allclose(X.sum(1), 1) and (X >= 0).all()
    d = sp.Dirichlet(alpha)
    assert np.allclose(X.mean(0), d.mean, atol=0.01) and np.allclose(X.var(0), d.var, rtol=0.08)
    assert np.allclose(wf.at(6.0), wf.paths[600])


def test_dirichlet_path_normalises_and_concentrates():
    dp = sp.DirichletPath(3)
    V, F = sp.simplex_mesh(300)
    n = 600
    g = (np.arange(n) + 0.5) / n
    P1, P2 = np.meshgrid(g, g)
    ok = P1 + P2 < 1
    p = np.stack([P1[ok], P2[ok], 1 - P1[ok] - P2[ok]], 1)
    for t in (0.0, 2.0, 6.0):
        assert dp.pdf(p, t).sum() / n ** 2 == pytest.approx(1.0, abs=5e-3)
    assert np.allclose(dp.pdf(p[:5], 0.0), 2.0), "uniform at t = 0"
    x, c = dp.sample(20000, 30.0, seed=1)
    assert (x[np.arange(len(x)), c] > 0.8).mean() > 0.95, "near its vertex for large t"


@pytest.mark.parametrize("kind", ["uniform", "absorbing"])
def test_ctmc_transitions_marginals_and_samples(kind):
    q = sp.CategoricalCTMC(3, kind, rate=0.7)
    Q = q.generator()
    assert np.allclose(Q.sum(1), 0)
    # exp(tQ) by a series against the closed form
    t = 0.9
    E, term = np.eye(q.S), np.eye(q.S)
    for k in range(1, 40):
        term = term @ (t * Q) / k
        E = E + term
    assert np.allclose(q.transition(t), E)
    p0 = np.array([0.6, 0.3, 0.1])
    lim = q.marginal(p0, 50.0)
    assert np.allclose(lim, np.full(3, 1 / 3) if kind == "uniform" else [0, 0, 0, 1], atol=1e-12)
    s0 = np.random.default_rng(0).choice(3, 20000, p=p0)
    S = q.sample(s0, [0.0, t], seed=2)
    freq = np.bincount(S[1], minlength=q.S) / len(s0)
    assert np.allclose(freq, q.marginal(p0, t), atol=0.012)
