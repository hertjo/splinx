"""splinx.math.prob, optimal transport solvers: the assignment problem and the network simplex against brute
force, dual certificates, Sinkhorn (marginals, monotone cost, the ε → 0 limit), the exact 1D formula and the
Gaussian closed forms against empirical plans."""
import itertools
import time

import numpy as np
import pytest

import splinx.math.prob as sp
from splinx.math.prob import _lp


def _brute_assignment(C):
    n, m = C.shape
    return min(sum(C[i, p[i]] for i in range(n)) for p in itertools.permutations(range(m), n))


@pytest.mark.parametrize("n", range(1, 8))
def test_assignment_matches_brute_force_with_a_certificate(n):
    C = np.random.default_rng(n).random((n, n))
    col, u, v = sp.assignment(C)
    best = _brute_assignment(C)
    assert sorted(col) == list(range(n))
    assert abs(C[np.arange(n), col].sum() - best) < 1e-12
    assert (C - u[:, None] - v[None]).min() > -1e-12, "dual feasible"
    assert abs(u.sum() + v.sum() - best) < 1e-10, "no duality gap"


@pytest.mark.parametrize("n, m", [(2, 5), (3, 6), (4, 7)])
def test_rectangular_assignment_both_ways(n, m):
    C = np.random.default_rng(n * m).random((n, m))
    best = _brute_assignment(C)
    col, u, v = sp.assignment(C)
    assert len(set(col)) == n and abs(C[np.arange(n), col].sum() - best) < 1e-12
    assert (C - u[:, None] - v[None]).min() > -1e-12 and (v <= 1e-12).all() and abs(u.sum() + v.sum() - best) < 1e-10
    colT, _, _ = sp.assignment(C.T)
    r = np.flatnonzero(colT >= 0)
    assert len(r) == n and abs(C.T[r, colT[r]].sum() - best) < 1e-12


def test_assignment_of_500_points_is_quick():
    g = np.random.default_rng(0)
    C = sp.cost_matrix(g.normal(size=(500, 2)), g.normal(size=(500, 2)) + 1)
    t = time.perf_counter()
    col, u, v = sp.assignment(C)
    dt = time.perf_counter() - t
    assert abs(C[np.arange(500), col].sum() - (u.sum() + v.sum())) < 1e-8
    assert dt < 1.5, f"{dt:.2f} s (about 0.2 s expected)"


def _brute_transport(a, b, C):
    """Tiny transport problems by enumerating vertices: every basis of n + m − 1 cells that is a spanning tree."""
    n, m = C.shape
    best = np.inf
    cells = [(i, j) for i in range(n) for j in range(m)]
    for basis in itertools.combinations(cells, n + m - 1):
        A = np.zeros((n + m, n + m - 1))
        for k, (i, j) in enumerate(basis):
            A[i, k] = 1
            A[n + j, k] = 1
        if np.linalg.matrix_rank(A) < n + m - 1:
            continue
        x, *_ = np.linalg.lstsq(A, np.r_[a, b], rcond=None)
        if (x >= -1e-12).all() and np.allclose(A @ x, np.r_[a, b]):
            best = min(best, sum(C[c] * q for c, q in zip(basis, x)))
    return best


@pytest.mark.parametrize("n, m", [(2, 3), (3, 3), (3, 4)])
def test_network_simplex_matches_brute_force(n, m):
    g = np.random.default_rng(n + 10 * m)
    a, b = g.random(n) + 0.1, g.random(m) + 0.1
    a, b = a / a.sum(), b / b.sum()
    C = g.random((n, m))
    plan = sp.ot_exact(a, b, C)
    assert abs(plan.cost - _brute_transport(a, b, C)) < 1e-10


@pytest.mark.parametrize("n, m", [(5, 9), (30, 20), (64, 64)])
def test_network_simplex_certificate(n, m):
    g = np.random.default_rng(n)
    X, Y = g.normal(size=(n, 2)), g.normal(size=(m, 2)) + 0.4
    a, b = g.random(n), g.random(m)
    plan = sp.ot_exact(sp.Cloud(X, a), sp.Cloud(Y, b))
    assert plan.method == "simplex" and plan.marginal_error() < 1e-12 and (plan.P >= 0).all()
    R = plan.C - plan.u[:, None] - plan.v[None]
    assert R.min() > -1e-10, "dual feasible"
    assert abs(R[plan.P > 1e-14]).max() < 1e-10, "complementary slackness"
    assert abs(plan.cost - plan.dual) < 1e-10
    assert (plan.P > 1e-14).sum() <= n + m - 1, "a vertex: at most n + m − 1 atoms"


def test_uniform_clouds_go_to_the_assignment_and_agree_with_the_simplex():
    g = np.random.default_rng(3)
    X, Y = g.normal(size=(40, 2)), g.normal(size=(40, 2))
    a = sp.ot_exact(X, Y)
    assert a.method == "assignment" and set(np.count_nonzero(a.P, 1)) == {1}
    P, u, v = _lp.transport_simplex(np.full(40, 1 / 40), np.full(40, 1 / 40), a.C)
    assert abs((P * a.C).sum() - a.cost) < 1e-12 and abs(a.cost - a.dual) < 1e-10
    assert abs(sp.wasserstein(X, Y) - np.sqrt(a.cost)) < 1e-12


def test_size_cap_points_to_sinkhorn():
    with pytest.raises(ValueError, match="sinkhorn"):
        sp.ot_exact(np.ones(300), np.ones(200), np.zeros((300, 200)))


def test_sinkhorn_marginals_monotone_cost_and_limit():
    g = np.random.default_rng(5)
    mu = sp.Cloud(g.normal(size=(30, 2)), g.random(30))
    nu = sp.Cloud(g.normal(size=(25, 2)) + [1, 0], g.random(25))
    exact = sp.ot_exact(mu, nu).cost
    costs = []
    for eps in (1.0, 0.3, 0.1, 0.03, 0.01, 0.003):
        pl = sp.sinkhorn(mu, nu, eps, tol=1e-10)
        assert abs(pl.P.sum(1) - mu.w).sum() < 1e-9 and abs(pl.P.sum(0) - nu.w).sum() < 1e-9
        assert pl.cost >= exact - 1e-9
        costs.append(pl.cost)
    assert all(c1 >= c2 - 1e-9 for c1, c2 in zip(costs, costs[1:])), "the cost falls with ε"
    assert costs[-1] - exact < 0.01 * exact
    h = sp.sinkhorn(mu, nu, 0.01, history=True).history
    assert len(h) >= 5 and h[-1]["eps"] == pytest.approx(0.01)
    assert [e["eps"] for e in h] == sorted((e["eps"] for e in h), reverse=True)


def test_sinkhorn_potentials_approach_a_kantorovich_pair():
    g = np.random.default_rng(6)
    X, Y = g.normal(size=(20, 2)), g.normal(size=(20, 2)) + 1
    pl = sp.sinkhorn(X, Y, 1e-3, tol=1e-11)
    exact = sp.ot_exact(X, Y)
    f = pl.u
    fc = sp.c_transform(f, pl.C)
    assert abs(pl.a @ f + pl.b @ fc - exact.cost) < 0.02 * exact.cost
    assert (pl.C - f[:, None] - fc[None] >= -1e-12).all()


def test_exact_1d_formula():
    g = np.random.default_rng(7)
    x, y = g.normal(size=50), g.normal(size=50) + 2
    for p in (1, 2, 3):
        want = (np.mean(np.abs(np.sort(x) - np.sort(y)) ** p)) ** (1 / p)
        assert abs(sp.wp_1d(x, y, p) - want) < 1e-12
    a, b = g.random(12), g.random(7)
    x, y = g.normal(size=12), g.normal(size=7)
    for p in (1, 2):
        plan = sp.ot_exact(sp.Cloud(x, a), sp.Cloud(y, b), p=p)
        assert abs(sp.wp_1d(x, y, p, a, b) - plan.distance) < 1e-10
    # W1 in 1D is the area between the CDFs
    assert abs(sp.wp_1d([0.0], [3.0], 1) - 3.0) < 1e-15


def test_gaussian_closed_forms_against_empirical_plans():
    m1, S1 = np.array([0.0, 0.0]), np.array([[1.0, 0.3], [0.3, 0.5]])
    m2, S2 = np.array([2.0, -1.0]), np.array([[0.4, -0.2], [-0.2, 1.2]])
    A, b = sp.brenier_gaussian(m1, S1, m2, S2)
    assert np.allclose(A, A.T) and (np.linalg.eigvalsh(A) > 0).all()
    assert np.allclose(A @ S1 @ A, S2) and np.allclose(A @ m1 + b, m2)
    w = sp.w2_gaussian(m1, S1, m2, S2)
    # the Brenier map's cost is W2²
    L = np.linalg.cholesky(S1)
    z = sp.substream(0, "g").standard_normal((20000, 2))
    x = m1 + z @ L.T
    assert abs(np.mean(((x @ A.T + b - x) ** 2).sum(1)) - w ** 2) < 0.03 * w ** 2
    # an empirical exact plan between samples agrees (up to sampling error)
    xs = x[:300]
    ys = m2 + sp.substream(1, "g").standard_normal((300, 2)) @ np.linalg.cholesky(S2).T
    emp = sp.wasserstein(xs, ys)
    assert abs(emp - w) < 0.15
    mt, St = sp.gaussian_geodesic(m1, S1, m2, S2, 0.5)
    assert abs(sp.w2_gaussian(m1, S1, mt, St) - w / 2) < 1e-9 and abs(sp.w2_gaussian(mt, St, m2, S2) - w / 2) < 1e-9
    assert abs(sp.w2_gaussian([0.0], [[4.0]], [1.0], [[1.0]]) - np.sqrt(2.0)) < 1e-12
