"""splinx.math.prob, discrete Beckmann transport on products of simplices (J. Herter, [H]): the field against the
integral of Prop. 3.3, Lemma 3.6 (common speed), Prop. 3.4 (hull attraction, forward invariance), Thm. 3.8
(absorption), Thm. 4.9 (the map is the blockwise argmax), Eq. 15 / 17 (commitment times), Prop. 4.1 (softmax
posteriors), Cor. 4.13 (coarse first), the code, drawing budgets."""
import itertools

import numpy as np
import pytest

from splinx import draw as sx
import splinx.math.prob as sp


def _field_direct(x, sizes, a, sigma, ts):
    """Prop. 3.3 written out term by term (as the paper's figure code does)."""
    J = list(itertools.product(*[range(v) for v in sizes]))
    offs = np.r_[0, np.cumsum(sizes)][:-1]
    logw = np.zeros((len(ts), len(J)))
    vel = np.zeros((len(ts), len(J), sum(sizes)))
    for jj, j in enumerate(J):
        for k, (o, v) in enumerate(zip(offs, sizes)):
            al = (1 - ts) ** a[k]
            e = np.eye(v)[j[k]]
            d2 = ((x[o:o + v][None] - (1 - al)[:, None] * e[None]) ** 2).sum(1)
            logw[:, jj] += -v * np.log(al * sigma) - d2 / (2 * (al * sigma) ** 2)
            vel[:, jj, o:o + v] = a[k] * (e[None] - x[o:o + v][None]) / (1 - ts)[:, None]
    w = np.exp(logw - logw.max())
    w /= w.sum()
    return (w[..., None] * vel).sum((0, 1))


@pytest.mark.parametrize("sizes, a", [((3, 3), (5.0, 1.0)), ((3, 2), (5.0, 1.0)), ((4,), (1.0,)), ((3, 3), (1.0, 1.0))])
def test_field_is_the_integral_of_prop_3_3(sizes, a):
    F = sp.DBTMField(sizes, a=a, sigma=0.55, ts=150)
    g = np.random.default_rng(0)
    for _ in range(5):
        x = g.normal(size=F.D) * 0.6 + 0.3
        assert np.allclose(F.b(x), _field_direct(x, sizes, a, 0.55, F.ts), rtol=1e-8, atol=1e-10)


def test_common_speed_and_hull_attraction():
    F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)
    X = np.random.default_rng(1).normal(size=(40, 6))
    M, pbar = F.M_pbar(X)
    assert (M >= 1 - 1e-12).all(), "M is a mean of 1/(1 − t) ≥ 1 [Lemma 3.6]"
    for blk in F.blocks(pbar):
        assert (blk >= -1e-12).all() and np.allclose(blk.sum(1), 1), "p̄ lies in each block's simplex"
    B = F.b(X)
    for k, (bb, xb) in enumerate(zip(F.blocks(B), F.blocks(X))):
        # Prop. 3.4 (ii): d/ds (1ᵀx_k − 1) = −C_k (1ᵀx_k − 1) with C_k = a_k M
        assert np.allclose(bb.sum(1), -F.a[k] * M * (xb.sum(1) - 1))


def test_forward_invariance_on_faces():
    F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)
    g = np.random.default_rng(2)
    for _ in range(20):
        p = sp.Dirichlet([1, 1, 1]).sample(1, g)[0]
        q = sp.Dirichlet([1, 1, 1]).sample(1, g)[0]
        i = g.integers(3)
        p[i] = 0.0
        p /= p.sum()
        b = F.b(np.r_[p, q])
        assert b[i] >= -1e-12, "on the face x_i = 0 the field points inwards [Prop. 3.4 (iii)]"


def test_flow_absorbs_at_the_blockwise_argmax_coarse_first():
    F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)
    x0 = np.random.default_rng(3).normal(size=(40, 6)) * 0.55
    r = F.flow(x0)
    assert np.isfinite(r["tau"]).all(), "every path reaches the data [Thm. 3.8]"
    assert r["tau"].mean() < 1.2
    xp = F.project(x0)
    am = np.concatenate([np.eye(3)[xp[:, :3].argmax(1)], np.eye(3)[xp[:, 3:].argmax(1)]], 1)
    assert (F.support[r["end"]] == am).all(), "the one-step map is the blockwise argmax [Thm. 4.9]"
    # the order of each block's coordinates never changes along a path [Thm. 4.9]
    Xs = r["X"]
    for o in (0, 3):
        order0 = np.argsort(-xp[:, o:o + 3], 1)[:, 0]
        live = Xs[:-1]
        assert (np.argmax(live[..., o:o + 3], -1) == order0[None]).all()
    view = sp.CoarseToFine(sp.ProductSimplex((3, 3)), F, n=40, seed=3)
    first_c = np.argmax(view.resolved[0], 0)
    first_w = np.argmax(view.resolved[1], 0)
    assert (first_c < first_w).mean() >= 0.95, "clusters resolve before words [Cor. 4.13]"


def test_commitment_times_and_posteriors():
    F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)
    s = np.sqrt(2 * np.log(2))
    assert np.allclose(F.commit_times(), 1 - (1 + 0.55 * s) ** (-1 / np.array([5.0, 1.0])))
    assert F.commit_times()[0] < F.commit_times()[1]
    assert np.allclose(1 - np.exp(-F.flow_times()), F.commit_times()), "ς* = −ln(1 − t*) [Eq. 17]"
    # the threshold is crossed at ρ = s [Cor. 4.4]
    assert np.allclose(np.diag(F.snr(F.commit_times())), F.thresholds())
    # Prop. 4.1: at fixed t the posterior over j is the product of per-block softmaxes
    x = np.random.default_rng(4).normal(size=6) * 0.5 + 0.2
    t = 0.4
    post = F.posterior(x, t)
    lik = []
    for j in F.J:
        lp = 0.0
        for k, (o, v) in enumerate(zip(F.offsets, F.sizes)):
            al = (1 - t) ** F.a[k]
            lp += -((x[o:o + v] - (1 - al) * np.eye(v)[j[k]]) ** 2).sum() / (2 * (al * F.sigma[k]) ** 2)
        lik.append(lp)
    lik = np.exp(np.array(lik) - max(lik))
    joint = lik / lik.sum()
    prod = np.array([post[0][0, j[0]] * post[1][0, j[1]] for j in F.J])
    assert np.allclose(joint, prod)
    H = F.posterior_entropy([0.01, 0.2, 0.6, 0.99], draws=300)
    assert H[0].min() > 0.95 and H[-1].max() < 0.05
    assert H[1, 0] < H[1, 1], "the cluster is decided before the word"


def test_hierarchical_code():
    words = ["flow", "stream", "current", "map", "chart", "atlas", "model", "network", "graph"]
    c = sp.HierarchicalCode((3, 3), words)
    assert c.code("network") == (2, 1), "network is (3, 2) in the paper's 1-based numbering"
    assert np.array_equal(c.vertex("network"), [0, 0, 1, 0, 1, 0])
    assert all(c.decode(c.vertex(w)) == w for w in words)
    F = sp.DBTMField((3, 3), weights=sp.HierarchicalCode((3, 3), words[:7]))
    assert (F.pi > 0).sum() == 7 and len(F.support) == 7


def test_drawing_budgets(monkeypatch):
    class Rec:
        q = []

        def queue(self, command, **params):
            self.q.append((command, params))
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(480, 270)
    F = sp.DBTMField((3, 2), a=(5, 1), sigma=0.55)
    X = sp.ProductSimplex((3, 2))
    view = sp.CoarseToFine(X, F, n=30, seed=0)
    view.s._now = 0.4
    X()
    view()
    paths = [p for c, p in r.q if c == "path.create"]
    assert len(paths) <= 5 + 2 + 2 + 1 + 3
    P = sx.Plot(0, 0, 100, 80, (0, 1), (0, 1))
    r.q.clear()
    sp.CommitmentPlot(P, F, n_t=11, draws=50)()
    assert len([1 for c, _ in r.q if c == "path.create"]) <= 1 + 2 * 2
