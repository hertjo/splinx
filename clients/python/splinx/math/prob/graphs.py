r"""Transport on graphs through Beckmann's problem, the cheapest flux that moves one node measure onto another.

Beckmann's problem (1952) asks for the cheapest flux $J$ on the edges of a graph whose divergence is $\mu - \nu$. On
a graph with edge lengths its optimal cost equals the Wasserstein-1 distance for the shortest-path metric. This
module builds graphs (grids, complete graphs, paths, nearest-neighbour networks), solves the problem exactly or
entropically with the solvers of :mod:`ot`, and returns a result that :mod:`fluxes` draws.

    G = sp.grid_graph(12, 7)                    # also complete_graph, path_graph, knn_graph
    res = sp.beckmann(G, mu, nu)                # mu, nu: masses on the nodes (same total)
    res.J res.cost res.W1 res.plan res.phi      # flux per edge (along its direction), its cost, the distance,
                                                # the node plan, a 1-Lipschitz potential certifying the optimum
    sp.divergence(G, J)                         # out-flow minus in-flow at every node (equal to mu - nu)

Conventions: an edge $e = (a, b)$ points from $a$ to $b$, and $J_e > 0$ is flow along it. The divergence is out-flow
minus in-flow, so a source ($\mu > \nu$) has positive divergence.

The exact method solves optimal transport between the nodes with the shortest-path cost and routes each atom of the
plan along a shortest path. No cancellation is possible at the optimum, so $\sum_e w_e \lvert J_e \rvert = W_1$.
With ``method="entropic"`` the Sinkhorn plan for that cost is routed the same way, and the mass spreads over more
routes."""
from __future__ import annotations

import numpy as np

__all__ = ["TransportGraph", "grid_graph", "complete_graph", "path_graph", "knn_graph", "beckmann", "divergence",
           "BeckmannResult"]


class TransportGraph:
    r"""An undirected graph with node positions, oriented edges and positive edge lengths.

    ``pos`` (V, 2) are the node positions and ``edges`` (E, 2) the edges, each with a direction $a \to b$ that fixes
    the sign of the flux. ``w`` are the positive lengths (default the Euclidean lengths of the drawn edges)."""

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
        r"""The incidence matrix $B$ ($V \times E$), with $+1$ at an edge's tail $a$ and $-1$ at its head $b$.

        So $(B J)_v$ is the out-flow minus the in-flow at node $v$."""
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
        r"""The shortest-path metric as a $V \times V$ matrix, infinite between components."""
        return self._shortest()[0]

    def path(self, i: int, j: int) -> list:
        """The nodes of a shortest path from ``i`` to ``j``, both included."""
        D, nxt = self._shortest()
        if not np.isfinite(D[i, j]):
            raise ValueError(f"no path from {i} to {j}")
        out = [int(i)]
        while out[-1] != j:
            out.append(int(nxt[out[-1], j]))
        return out

    def edge_index(self) -> dict:
        """A dictionary mapping ``(a, b)`` to ``(edge, sign)``, for both directions of every edge."""
        idx = {}
        for k, (a, b) in enumerate(self.edges.tolist()):
            idx[(a, b)] = (k, 1.0)
            idx[(b, a)] = (k, -1.0)
        return idx


def grid_graph(nx: int, ny: int, spacing: float = 1.0, origin=(0.0, 0.0)) -> TransportGraph:
    r"""A grid graph of ``nx`` by ``ny`` nodes with edges to the right and upwards.

    Node $i \cdot n_x + j$ sits at ``origin`` $+$ ``spacing`` $\cdot (j, i)$."""
    j, i = np.meshgrid(np.arange(nx), np.arange(ny))
    pos = np.asarray(origin, float) + spacing * np.c_[j.ravel(), i.ravel()]
    ids = (i * nx + j)
    right = np.c_[ids[:, :-1].ravel(), ids[:, 1:].ravel()]
    up = np.c_[ids[:-1, :].ravel(), ids[1:, :].ravel()]
    return TransportGraph(pos, np.r_[right, up])


def complete_graph(k: int, radius: float = 1.0, center=(0.0, 0.0), phase: float = np.pi / 2, w=1.0) -> TransportGraph:
    r"""The complete graph on ``k`` nodes, drawn on a circle, with every edge of the same length ``w``.

    It is $K_k$, the 1-skeleton of the simplex $\Delta^{k-1}$. The edge lengths are ``w``, not the drawn lengths,
    because the vertices of the simplex are all equally far apart."""
    a = phase + 2 * np.pi * np.arange(k) / k
    pos = np.asarray(center, float) + radius * np.c_[np.cos(a), np.sin(a)]
    E = np.array([(i, j) for i in range(k) for j in range(i + 1, k)], np.int64).reshape(-1, 2)
    return TransportGraph(pos, E, np.full(len(E), float(w)))


def path_graph(n: int, spacing: float = 1.0, origin=(0.0, 0.0)) -> TransportGraph:
    """A path graph of ``n`` nodes on a line, consecutive nodes joined."""
    pos = np.asarray(origin, float) + spacing * np.c_[np.arange(n), np.zeros(n)]
    return TransportGraph(pos, np.c_[np.arange(n - 1), np.arange(1, n)])


def knn_graph(pos, k: int = 5) -> TransportGraph:
    """Join each node to its ``k`` nearest neighbours, giving an irregular network with Euclidean edge lengths.

    The neighbour relation is symmetrised. Shortest paths in such a network are unique in general, so routed fluxes
    look like river networks."""
    pos = np.asarray(pos, float)
    D = np.linalg.norm(pos[:, None] - pos[None], axis=2)
    np.fill_diagonal(D, np.inf)
    nb = np.argsort(D, axis=1)[:, :k]
    pairs = {(min(i, int(j)), max(i, int(j))) for i in range(len(pos)) for j in nb[i]}
    return TransportGraph(pos, np.array(sorted(pairs), np.int64))


def divergence(G: TransportGraph, J) -> np.ndarray:
    """The divergence $(B J)_v$, out-flow minus in-flow at every node, of a flux ``J`` (E,) along the edges."""
    J = np.asarray(J, float)
    out = np.zeros(G.V)
    np.add.at(out, G.edges[:, 0], J)
    np.add.at(out, G.edges[:, 1], -J)
    return out


class BeckmannResult:
    r"""Beckmann's problem solved on a graph, with the flux, its cost, the distance and a certificate.

    - ``J`` (E,): the flux; ``cost``: $\sum_e w_e \lvert J_e \rvert$.
    - ``W1``: the Wasserstein-1 distance for the shortest-path metric (exact; equal to ``cost`` for the exact
      method, below it for the entropic flux).
    - ``plan``: the routed node plan ($V \times V$ masses); ``routes``: a list of ``(i, j, mass, nodes)``.
    - ``phi`` (V,): a 1-Lipschitz potential with $\sum_v \varphi_v (\mu_v - \nu_v) = W_1$, the certificate.
    - ``mu``, ``nu``, ``method``: the inputs."""

    def __init__(self, G, mu, nu, J, plan, routes, W1, phi, method, eps=0.0):
        self.G, self.mu, self.nu, self.J, self.plan, self.routes = G, mu, nu, J, plan, routes
        self.W1, self.phi, self.method, self.eps = W1, phi, method, eps

    def __repr__(self):
        return f"BeckmannResult({self.method}, cost={self.cost:.6g}, W1={self.W1:.6g})"

    @property
    def cost(self) -> float:
        r"""The cost $\sum_e w_e \lvert J_e \rvert$ of the flux."""
        return float((self.G.w * np.abs(self.J)).sum())

    def conservation_error(self) -> float:
        r"""The conservation error $\max_v \lvert (B J)_v - (\mu_v - \nu_v) \rvert$."""
        return float(np.abs(divergence(self.G, self.J) - (self.mu - self.nu)).max())


def beckmann(G: TransportGraph, mu, nu, method: str = "exact", eps=None) -> BeckmannResult:
    r"""Solve Beckmann's problem on a graph, the cheapest flux $J$ with divergence $\mu - \nu$.

    ``mu`` and ``nu`` are node masses with the same total.

    - ``method="exact"``: the minimum of $\sum_e w_e \lvert J_e \rvert$, which equals $W_1$ for the shortest-path
      metric, found as the optimal node plan routed along shortest paths.
    - ``method="entropic"``: the Sinkhorn plan for that metric (``eps``, default 5% of the diameter) routed the same
      way, an admissible flux that spreads the mass, with cost at least $W_1$."""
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
