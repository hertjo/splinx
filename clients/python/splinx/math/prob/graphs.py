"""Transport on graphs: Beckmann's problem (1952) — the cheapest flux J on the edges with divergence μ − ν — which on a
graph with edge lengths equals the Wasserstein-1 distance for the shortest-path metric.

    G = sp.grid_graph(12, 7)                    # also complete_graph(k), path_graph(n), knn_graph(pos, k), TransportGraph
    res = sp.beckmann(G, mu, nu)                # mu, nu: masses on the nodes (same total)
    res.J res.cost res.W1 res.plan res.phi     # flux per edge (along its direction), Σ w|J|, W₁, the node plan, a
                                                # 1-Lipschitz potential certifying the optimum
    sp.divergence(G, J)                         # B J: out-flow minus in-flow at every node (= μ − ν)

Conventions: edge e = (a, b) points from a to b; J_e > 0 is flow along it. The divergence is out − in, so a
source (μ > ν) has positive divergence. Exact: optimal transport between the nodes with the shortest-path cost, each
atom of the plan routed along a shortest path (no cancellation is possible at the optimum, so Σ w|J| = W₁).
``method="entropic"``: the Sinkhorn plan for that cost, routed the same way — the mass spreads over more routes.
"""
from __future__ import annotations

import numpy as np

__all__ = ["TransportGraph", "grid_graph", "complete_graph", "path_graph", "knn_graph", "beckmann", "divergence",
           "BeckmannResult"]


class TransportGraph:
    """An undirected graph with node positions ``pos`` (V, 2), edges ``edges`` (E, 2) (each with a direction for
    the sign of the flux, a → b) and positive lengths ``w`` (default: Euclidean lengths of the drawn edges)."""

    def __init__(self, pos, edges, w=None, labels=None):
        self.pos = np.asarray(pos, float)
        self.edges = np.asarray(edges, np.int64).reshape(-1, 2)
        V = len(self.pos)
        if self.edges.size and (self.edges.min() < 0 or self.edges.max() >= V):
            raise ValueError("TransportGraph: edge endpoints must be node indices")
        if w is None:
            w = np.linalg.norm(self.pos[self.edges[:, 0]] - self.pos[self.edges[:, 1]], axis=1)
        self.w = np.asarray(w, float).ravel()
        if self.w.shape != (len(self.edges),) or (self.w <= 0).any():
            raise ValueError("TransportGraph: one positive length per edge")
        self.labels = labels
        self._D = self._nxt = None

    def __repr__(self):
        return f"TransportGraph(V={self.V}, E={self.E})"

    @property
    def V(self) -> int:
        return len(self.pos)

    @property
    def E(self) -> int:
        return len(self.edges)

    def incidence(self) -> np.ndarray:
        """B (V × E): +1 at an edge's tail a, −1 at its head b; (B J)_v = out-flow − in-flow."""
        B = np.zeros((self.V, self.E))
        B[self.edges[:, 0], np.arange(self.E)] = 1.0
        B[self.edges[:, 1], np.arange(self.E)] = -1.0
        return B

    def _shortest(self):
        """All-pairs shortest paths (Floyd–Warshall, vectorised over pairs): distances and next hops."""
        if self._D is None:
            V = self.V
            D = np.full((V, V), np.inf)
            np.fill_diagonal(D, 0.0)
            nxt = np.full((V, V), -1, np.int64)
            a, b = self.edges[:, 0], self.edges[:, 1]
            for u, v, w in ((a, b, self.w), (b, a, self.w)):
                better = w < D[u, v]
                D[u[better], v[better]] = w[better]
                nxt[u[better], v[better]] = v[better]
            np.fill_diagonal(nxt, np.arange(V))
            for k in range(V):
                via = D[:, k, None] + D[None, k, :]
                better = via < D - 1e-12
                if better.any():
                    D = np.where(better, via, D)
                    nxt = np.where(better, nxt[:, k, None], nxt)
            self._D, self._nxt = D, nxt
        return self._D, self._nxt

    def distances(self) -> np.ndarray:
        """The shortest-path metric (V × V); inf between components."""
        return self._shortest()[0]

    def path(self, i: int, j: int) -> list:
        """The nodes of a shortest path from i to j (inclusive)."""
        D, nxt = self._shortest()
        if not np.isfinite(D[i, j]):
            raise ValueError(f"no path from {i} to {j}")
        out = [int(i)]
        while out[-1] != j:
            out.append(int(nxt[out[-1], j]))
        return out

    def edge_index(self) -> dict:
        """{(a, b): (edge, sign)} for both directions of every edge."""
        idx = {}
        for k, (a, b) in enumerate(self.edges.tolist()):
            idx[(a, b)] = (k, 1.0)
            idx[(b, a)] = (k, -1.0)
        return idx


def grid_graph(nx: int, ny: int, spacing: float = 1.0, origin=(0.0, 0.0)) -> TransportGraph:
    """An nx × ny grid of nodes (node i·nx + j at (origin + spacing·(j, i))), edges right and up."""
    j, i = np.meshgrid(np.arange(nx), np.arange(ny))
    pos = np.asarray(origin, float) + spacing * np.c_[j.ravel(), i.ravel()]
    ids = (i * nx + j)
    right = np.c_[ids[:, :-1].ravel(), ids[:, 1:].ravel()]
    up = np.c_[ids[:-1, :].ravel(), ids[1:, :].ravel()]
    return TransportGraph(pos, np.r_[right, up])


def complete_graph(k: int, radius: float = 1.0, center=(0.0, 0.0), phase: float = np.pi / 2, w=1.0) -> TransportGraph:
    """The complete graph K_k (the 1-skeleton of the simplex Δ^{k−1}) with its nodes on a circle; every edge of
    length ``w`` (the simplex's vertices are all equally far apart), not the drawn length."""
    a = phase + 2 * np.pi * np.arange(k) / k
    pos = np.asarray(center, float) + radius * np.c_[np.cos(a), np.sin(a)]
    E = np.array([(i, j) for i in range(k) for j in range(i + 1, k)], np.int64).reshape(-1, 2)
    return TransportGraph(pos, E, np.full(len(E), float(w)))


def path_graph(n: int, spacing: float = 1.0, origin=(0.0, 0.0)) -> TransportGraph:
    """n nodes on a line, consecutive ones joined."""
    pos = np.asarray(origin, float) + spacing * np.c_[np.arange(n), np.zeros(n)]
    return TransportGraph(pos, np.c_[np.arange(n - 1), np.arange(1, n)])


def knn_graph(pos, k: int = 5) -> TransportGraph:
    """Each node joined to its ``k`` nearest neighbours (symmetrised; Euclidean lengths): an irregular network whose
    shortest paths are unique in general, so routed fluxes look like river networks."""
    pos = np.asarray(pos, float)
    D = np.linalg.norm(pos[:, None] - pos[None], axis=2)
    np.fill_diagonal(D, np.inf)
    nb = np.argsort(D, axis=1)[:, :k]
    pairs = {(min(i, int(j)), max(i, int(j))) for i in range(len(pos)) for j in nb[i]}
    return TransportGraph(pos, np.array(sorted(pairs), np.int64))


def divergence(G: TransportGraph, J) -> np.ndarray:
    """(B J)_v = out-flow − in-flow at every node, for a flux J (E,) along the edges' directions."""
    J = np.asarray(J, float)
    out = np.zeros(G.V)
    np.add.at(out, G.edges[:, 0], J)
    np.add.at(out, G.edges[:, 1], -J)
    return out


class BeckmannResult:
    """Beckmann's problem solved on a graph: ``J`` (E,) the flux, ``cost`` = Σ w|J|, ``W1`` the Wasserstein-1
    distance for the shortest-path metric (exact; equal to ``cost`` for the exact method, below it for the entropic
    flux), ``plan`` (V × V masses routed), ``routes`` [(i, j, mass, nodes)], ``phi`` (V,) a 1-Lipschitz potential
    with Σ φ (μ − ν) = W₁ (the certificate), ``mu``, ``nu``, ``method``."""

    def __init__(self, G, mu, nu, J, plan, routes, W1, phi, method, eps=0.0):
        self.G, self.mu, self.nu, self.J, self.plan, self.routes = G, mu, nu, J, plan, routes
        self.W1, self.phi, self.method, self.eps = W1, phi, method, eps

    def __repr__(self):
        return f"BeckmannResult({self.method}, cost={self.cost:.6g}, W1={self.W1:.6g})"

    @property
    def cost(self) -> float:
        return float((self.G.w * np.abs(self.J)).sum())

    def conservation_error(self) -> float:
        """max |B J − (μ − ν)|."""
        return float(np.abs(divergence(self.G, self.J) - (self.mu - self.nu)).max())


def beckmann(G: TransportGraph, mu, nu, method: str = "exact", eps=None) -> BeckmannResult:
    """The cheapest flux J with divergence μ − ν on the graph ``G`` (``mu``, ``nu``: node masses, same total):
    exact — min Σ w|J| = W₁ for the shortest-path metric, the optimal node plan routed along shortest paths;
    "entropic" — the Sinkhorn plan for that metric (``eps``, default 5% of the diameter) routed the same way (an
    admissible flux that spreads the mass, cost ≥ W₁)."""
    from .ot import ot_exact, sinkhorn
    mu = np.asarray(mu, float).ravel()
    nu = np.asarray(nu, float).ravel()
    if mu.shape != (G.V,) or nu.shape != (G.V,):
        raise ValueError("beckmann: one mass per node for mu and nu")
    if (mu < 0).any() or (nu < 0).any() or abs(mu.sum() - nu.sum()) > 1e-9 * max(mu.sum(), 1e-300):
        raise ValueError("beckmann: non-negative masses with the same total")
    D, _ = G._shortest()
    S, Tn = np.flatnonzero(mu > 0), np.flatnonzero(nu > 0)
    C = D[np.ix_(S, Tn)]
    if not np.isfinite(C).all():
        raise ValueError("beckmann: some mass cannot reach the sinks (the graph is disconnected)")
    total = mu.sum()
    if method == "exact":
        pl = ot_exact(mu[S] / total, nu[Tn] / total, C)
    elif method == "entropic":
        pl = sinkhorn(mu[S] / total, nu[Tn] / total, 0.05 * float(C.max() or 1) if eps is None else eps, C=C)
    else:
        raise ValueError(f"beckmann: method 'exact' or 'entropic', not {method!r}")
    Pn = pl.P * total
    plan = np.zeros((G.V, G.V))
    plan[np.ix_(S, Tn)] = Pn
    idx = G.edge_index()
    J = np.zeros(G.E)
    routes = []
    thr = 1e-12 * total
    for a, b in zip(*np.nonzero(Pn > thr)):
        i, j, m = int(S[a]), int(Tn[b]), float(Pn[a, b])
        nodes = G.path(i, j)
        for u, v in zip(nodes, nodes[1:]):
            k, sgn = idx[(u, v)]
            J[k] += sgn * m
        routes.append((i, j, m, nodes))
    routes.sort(key=lambda r: -r[2])
    ex = pl if method == "exact" else ot_exact(mu[S] / total, nu[Tn] / total, C)
    W1 = float(ex.cost * total)
    # φ(x) = min_j (D(x, t_j) − v_j): 1-Lipschitz for the path metric and ≥ u_i at the sources, so by
    # Kantorovich–Rubinstein Σ φ (μ − ν) = Σ μ u + Σ ν v = W₁: the certificate
    phi = (D[:, Tn] - ex.v[None, :]).min(1)
    return BeckmannResult(G, mu, nu, J, plan, routes, W1, phi, method, 0.0 if method == "exact" else pl.eps)
