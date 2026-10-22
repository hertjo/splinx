"""splinx.math.prob, Beckmann's problem on graphs: conservation (div J = μ − ν), the cost equals W₁ for the
shortest-path metric with a Lipschitz certificate, the path-graph formula (the flux on a tree is the cumulative
difference), the complete graph (total variation), shortest paths, the entropic flux, drawing budgets."""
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


def _masses(V, seed, k=4):
    g = np.random.default_rng(seed)
    mu, nu = np.zeros(V), np.zeros(V)
    mu[g.choice(V, k, replace=False)] = g.random(k) + 0.1
    nu[g.choice(V, k, replace=False)] = g.random(k) + 0.1
    return mu / mu.sum(), nu / nu.sum()


def test_shortest_paths_on_a_grid_are_l1():
    G = sp.grid_graph(6, 4, spacing=0.5)
    D = G.distances()
    dx = np.abs(G.pos[:, None, 0] - G.pos[None, :, 0])
    dy = np.abs(G.pos[:, None, 1] - G.pos[None, :, 1])
    assert np.allclose(D, dx + dy)
    p = G.path(0, 23)
    assert p[0] == 0 and p[-1] == 23 and len(p) == 5 + 3 + 1


@pytest.mark.parametrize("seed", range(4))
def test_beckmann_conserves_mass_and_costs_exactly_w1(seed):
    grid = sp.grid_graph(7, 5).pos
    G = sp.knn_graph(grid + np.random.default_rng(seed).uniform(-0.3, 0.3, grid.shape), 4)
    mu, nu = _masses(G.V, seed)
    res = sp.beckmann(G, mu, nu)
    assert res.conservation_error() < 1e-12
    assert np.allclose(G.incidence() @ res.J, mu - nu)
    D = G.distances()
    assert res.cost == pytest.approx(sp.ot_exact(mu[mu > 0], nu[nu > 0], D[np.ix_(mu > 0, nu > 0)]).cost, rel=1e-10)
    assert res.cost == pytest.approx(res.W1, rel=1e-12)
    # the certificate: φ is 1-Lipschitz on every edge and Σ φ (μ − ν) equals the cost, so no flux is cheaper
    phi = res.phi
    assert (np.abs(phi[G.edges[:, 0]] - phi[G.edges[:, 1]]) <= G.w + 1e-12).all()
    assert phi @ (mu - nu) == pytest.approx(res.cost, rel=1e-10)


def test_path_graph_flux_is_the_cumulative_difference():
    G = sp.path_graph(9, spacing=0.7)
    g = np.random.default_rng(1)
    mu, nu = g.random(9), g.random(9)
    mu, nu = mu / mu.sum(), nu / nu.sum()
    res = sp.beckmann(G, mu, nu)
    F = np.cumsum(mu - nu)[:-1]
    assert np.allclose(res.J, F, atol=1e-12), "on a tree the flux is unique: what has to cross each edge"
    assert res.cost == pytest.approx(0.7 * np.abs(F).sum(), rel=1e-12)
    assert res.cost == pytest.approx(sp.wp_1d(G.pos[:, 0], G.pos[:, 0], 1, mu + 1e-300, nu + 1e-300), rel=1e-9)


def test_complete_graph_gives_total_variation():
    G = sp.complete_graph(5)
    g = np.random.default_rng(2)
    mu, nu = g.random(5), g.random(5)
    mu, nu = mu / mu.sum(), nu / nu.sum()
    res = sp.beckmann(G, mu, nu)
    assert res.cost == pytest.approx(np.clip(mu - nu, 0, None).sum(), rel=1e-12)
    assert res.conservation_error() < 1e-12


def test_entropic_flux_is_admissible_spread_and_dearer():
    grid = sp.grid_graph(8, 5).pos
    G = sp.knn_graph(grid + np.random.default_rng(5).uniform(-0.3, 0.3, grid.shape), 5)
    mu, nu = _masses(G.V, 7, k=5)
    ex = sp.beckmann(G, mu, nu)
    en = sp.beckmann(G, mu, nu, method="entropic", eps=1.0)
    assert en.conservation_error() < 1e-9
    assert en.cost >= ex.cost - 1e-12 and en.W1 == pytest.approx(ex.W1)
    assert (np.abs(en.J) > 1e-9).sum() >= (np.abs(ex.J) > 1e-9).sum(), "the mass spreads over more edges"


def test_bad_inputs():
    G = sp.path_graph(3)
    with pytest.raises(ValueError):
        sp.beckmann(G, [1, 0, 0], [0, 0, 2])
    H = sp.TransportGraph([[0, 0], [1, 0], [5, 5]], [[0, 1]])
    with pytest.raises(ValueError, match="disconnected"):
        sp.beckmann(H, [1, 0, 0], [0, 0, 1])


def test_flow_and_packets_budgets(rec):
    G = sp.grid_graph(6, 4)
    mu, nu = _masses(G.V, 3)
    res = sp.beckmann(G, mu, nu)
    P = sx.Plot(0, 0, 300, 200, (-1, 6), (-1, 4))
    sp.BeckmannFlow(P, res)()
    paths = rec.paths()
    assert len(paths) <= 1 + 6 + 1 + 12, "graph, width classes, chevrons, node dots"
    rec.q.clear()
    pk = sp.MassPackets(P, res, per_route=2)
    Z, m = pk.positions(0.3)
    assert len(Z) and np.isfinite(Z).all() and (m > 0).all()
    # every packet sits on an edge of its route
    seg = G.pos[G.edges]
    for z in Z:
        d = seg[:, 1] - seg[:, 0]
        s = np.clip(((z - seg[:, 0]) * d).sum(1) / (d * d).sum(1), 0, 1)
        assert np.min(np.linalg.norm(seg[:, 0] + s[:, None] * d - z, axis=1)) < 1e-9
    pk()
    assert len(rec.paths()) <= 4
