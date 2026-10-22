"""splinx.math.prob, diffusion with exact marginals: schedules (VP: α² + σ² = 1; g² = dσ²/dt − 2fσ²), the
marginals against the forward SDE, the Fokker–Planck residual, the score, coherent forward particles."""
import numpy as np
import pytest

import splinx.math.prob as sp

SCHEDULES = [sp.Schedule.vp_linear(), sp.Schedule.vp_cosine(), sp.Schedule.ve_geometric(0.02, 5.0)]


@pytest.mark.parametrize("S", SCHEDULES, ids=lambda s: s.kind)
def test_schedule_identities(S):
    t = np.linspace(0.02, 0.95, 30)
    if S.kind.startswith("vp"):
        assert np.allclose(S.alpha(t) ** 2 + S.sigma(t) ** 2, 1)
    h = 1e-5
    dlog = (np.log(S.alpha(t + h)) - np.log(S.alpha(t - h))) / (2 * h)
    assert np.allclose(S.f(t), dlog, rtol=1e-4, atol=1e-6)
    ds2 = (S.sigma(t + h) ** 2 - S.sigma(t - h) ** 2) / (2 * h)
    assert np.allclose(S.g2(t), ds2 - 2 * S.f(t) * S.sigma(t) ** 2, rtol=1e-4, atol=1e-6)
    assert (np.diff(S.sigma(t) / S.alpha(t)) > 0).all(), "the noise-to-signal ratio grows"


@pytest.mark.parametrize("S", SCHEDULES[::2], ids=lambda s: s.kind)
def test_marginals_match_the_forward_sde(S):
    g = sp.GMM([0.3, 0.7], [[-1.0, 0.0], [1.0, 0.5]], [0.05, 0.1])
    D = sp.Diffusion(g, S)
    x0 = g.sample(20000, seed=1)
    ts = np.linspace(0, 0.6, 1201)
    X = sp.integrate(x0, lambda x, t: S.f(t) * x, lambda t: np.sqrt(S.g2(t)), ts, seed=2)[-1]
    m = D.marginal(0.6)
    assert np.allclose(X.mean(0), m.mean, atol=0.03) and np.allclose(np.cov(X.T), m.cov, rtol=0.05, atol=0.02)


def test_fokker_planck_residual_vanishes():
    g = sp.GMM([0.5, 0.5], [[-0.8, 0.2], [0.7, -0.3]], [0.2, 0.3])
    S = sp.Schedule.vp_cosine()
    D = sp.Diffusion(g, S)
    x = np.array([[0.1, 0.2], [-0.9, 0.0], [0.5, -0.6]])
    t, h, e = 0.4, 1e-4, 1e-3
    p = lambda X, s: D.marginal(s).pdf(X)  # noqa: E731
    dpdt = (p(x, t + h) - p(x, t - h)) / (2 * h)
    f, g2 = float(S.f(t)), float(S.g2(t))
    # ∂p/∂t = −∇·(f x p) + ½ g² Δp
    div = 0.0
    lap = 0.0
    for k in range(2):
        d = np.zeros(2)
        d[k] = e
        div += ((f * (x + d) * p(x + d, t)[:, None])[:, k] - (f * (x - d) * p(x - d, t)[:, None])[:, k]) / (2 * e)
        lap += (p(x + d, t) - 2 * p(x, t) + p(x - d, t)) / e ** 2
    rhs = -div + 0.5 * g2 * lap
    assert np.allclose(dpdt, rhs, rtol=2e-4, atol=1e-5)


def test_score_and_probability_flow():
    D = sp.Diffusion(sp.Cloud.moons(60, seed=0), sp.Schedule.vp_linear(), kde=0.1)
    x = np.random.default_rng(0).normal(size=(6, 2))
    m = D.marginal(0.3)
    h = 1e-5
    fd = np.stack([(m.logpdf(x + [h, 0]) - m.logpdf(x - [h, 0])) / (2 * h),
                   (m.logpdf(x + [0, h]) - m.logpdf(x - [0, h])) / (2 * h)], 1)
    assert np.allclose(D.score(x, 0.3), fd, atol=1e-5)
    S = D.schedule
    assert np.allclose(D.pf_velocity(x, 0.3), S.f(0.3) * x - 0.5 * S.g2(0.3) * fd, atol=1e-4)
    assert np.allclose(D.drift(x, 0.3), S.f(0.3) * x - S.g2(0.3) * fd, atol=1e-4)
    assert D.marginal(1.0).cov == pytest.approx(np.eye(2), abs=1e-3), "VP ends at N(0, I)"


def test_forward_particles_are_exactly_marginal():
    from splinx import draw as sx
    D = sp.Diffusion(sp.GMM([0.4, 0.6], [[-1, 0], [1, 1]], [0.05, 0.08]), sp.Schedule.vp_linear())
    fw = sp.ForwardNoising(sx.Plot(0, 0, 100, 100, (-3, 3), (-3, 3)), D, n=30000, seed=1)
    X = fw.positions(0.35)
    m = D.marginal(0.35)
    assert np.allclose(X.mean(0), m.mean, atol=0.02) and np.allclose(np.cov(X.T), m.cov, atol=0.02)
    assert np.allclose(fw.positions(0.0), fw.x0)


# ---------------------------------------------------------------- generation
def test_continuity_equation_for_the_probability_flow():
    D = sp.Diffusion(sp.GMM([0.5, 0.5], [[-0.8, 0.2], [0.7, -0.3]], [0.2, 0.3]), sp.Schedule.vp_linear())
    x = np.array([[0.1, 0.2], [-0.9, 0.0], [0.5, -0.6]])
    t, h, e = 0.3, 1e-4, 1e-3
    p = lambda X, s: D.marginal(s).pdf(X)  # noqa: E731
    dpdt = (p(x, t + h) - p(x, t - h)) / (2 * h)
    div = 0.0
    for k in range(2):
        d = np.zeros(2)
        d[k] = e
        div += ((p(x + d, t)[:, None] * D.pf_velocity(x + d, t))[:, k]
                - (p(x - d, t)[:, None] * D.pf_velocity(x - d, t))[:, k]) / (2 * e)
    assert np.allclose(dpdt, -div, rtol=2e-4, atol=1e-5), "∂p/∂t + ∇·(p v) = 0"


def test_sde_and_ode_share_draws_and_reach_the_data():
    from splinx import draw as sx
    g = sp.GMM([0.3, 0.7], [[-1.0, 0.0], [1.0, 0.5]], [0.04, 0.06])
    D = sp.Diffusion(g, sp.Schedule.vp_linear())
    P = sx.Plot(0, 0, 100, 100, (-3, 3), (-3, 3))
    a = sp.ReverseSDE(P, D, n=3000, seed=4, steps=400)
    b = sp.ProbabilityFlow(P, D, n=3000, seed=4, steps=400)
    assert np.array_equal(a.paths[0], b.paths[0]), "the same draws of p₁"
    for gen in (a, b):
        X = gen.end()
        assert np.allclose(X.mean(0), g.mean, atol=0.05) and np.allclose(np.cov(X.T), g.cov, atol=0.06)
        assert sp.mode_masses(X, g.mu)[0] == pytest.approx(0.3, abs=0.03)
    # mid-way both follow the exact marginal
    m = D.marginal(0.3)
    for gen in (a, b):
        X = gen.positions(0.3)
        assert np.allclose(X.mean(0), m.mean, atol=0.05) and np.allclose(np.cov(X.T), m.cov, atol=0.06)
    b2 = sp.ProbabilityFlow(P, D, n=3000, seed=4, steps=400)
    assert np.array_equal(b.paths, b2.paths), "deterministic"


def test_score_field_budget(monkeypatch):
    from splinx import draw as sx

    class Rec:
        q = []

        def queue(self, command, **params):
            self.q.append((command, params))
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(200, 200)
    D = sp.Diffusion(sp.GMM.ring(4, 1.0, 0.2), sp.Schedule.vp_linear())
    P = sx.Plot(0, 0, 200, 200, (-2, 2), (-2, 2))
    sp.ScoreField(P, D, 0.05, n=15)()
    paths = [p for c, p in r.q if c == "path.create"]
    assert len(paths) <= 6
