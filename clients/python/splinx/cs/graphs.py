"""Graphs, or networks, with vertices and edges laid out in a box and drawn as dots, lines or arrows and labels.

A graph is given by its vertices and edges; a layout places the vertices, and the drawing keeps every part
addressable, so a single vertex or edge can be indicated and a whole graph can move to another layout with its
edges following the vertices.

    G = sx.Graph([1, 2, 3, 4], [(1, 2), (2, 3), (3, 1), (3, 4)], 20, 20, 200, 160, layout="spring")
    sx.add(G)                                              # all of it
    sx.play(sx.Transform(G, G.relayout("circular")))       # the same graph, laid out anew (its vertices glide;
                                                           # each edge stays on its two vertices)
    sx.play(sx.Indicate(G.vertex(3)))                      # one vertex (G.edge(1, 2): one edge)
"""
from __future__ import annotations

import math

import numpy as np

from .. import draw as _draw

__all__ = ["Graph", "layout"]


def _fit(P: dict, x, y, w, h, margin) -> dict:
    """Positions scaled (keeping their proportions) and centred into the box, ``margin`` pt in."""
    if not P:
        return {}
    A = np.array(list(P.values()), float)
    lo, hi = A.min(0), A.max(0)
    span = np.maximum(hi - lo, 1e-9)
    k = min((w - 2 * margin) / span[0] if span[0] > 1e-9 else np.inf, (h - 2 * margin) / span[1] if span[1] > 1e-9 else np.inf)
    if not np.isfinite(k):
        k = 1.0
    centre = np.array([x + w / 2, y + h / 2])
    mid = (lo + hi) / 2
    return {v: centre + (np.asarray(p, float) - mid) * k for v, p in P.items()}


def layout(vertices, edges, kind="spring", root=None, seed=1, iterations=200, shells=None) -> dict:
    """Positions for the vertices of a graph under a named layout, in arbitrary units with y pointing down.

    The layout is ``"circular"``, ``"spring"`` (forces: edges pull,
    vertices push), ``"tree"`` (levels from ``root``, default the first vertex), ``"grid"``, ``"shell"``
    (concentric circles of the vertex lists in ``shells``) or ``"random"``; or a dict ``{vertex: (x, y)}``."""
    V = list(vertices)
    n = len(V)
    if isinstance(kind, dict):
        return {v: np.asarray(kind[v], float) for v in V}
    if n == 0:
        return {}
    if kind == "circular":
        return {v: np.array([math.cos(2 * math.pi * i / n - math.pi / 2), math.sin(2 * math.pi * i / n - math.pi / 2)])
                for i, v in enumerate(V)}
    if kind == "grid":
        cols = math.ceil(math.sqrt(n))
        return {v: np.array([i % cols, i // cols], float) for i, v in enumerate(V)}
    if kind == "random":
        rng = np.random.default_rng(seed)
        return {v: rng.uniform(0, 1, 2) for v in V}
    if kind == "shell":
        groups = shells or [V]
        out = {}
        for s, grp in enumerate(groups):
            r = s if len(groups[0]) == 1 else s + 1
            for i, v in enumerate(grp):
                a = 2 * math.pi * i / max(len(grp), 1) - math.pi / 2
                out[v] = np.array([r * math.cos(a), r * math.sin(a)])
        return out
    adj = {v: [] for v in V}
    for e in edges:
        a, b = e[0], e[1]
        if a in adj and b in adj:
            adj[a].append(b)
            adj[b].append(a)
    if kind == "tree":
        r = V[0] if root is None else root
        level, order, seen = {r: 0}, [r], {r}
        i = 0
        while i < len(order):
            for w in adj[order[i]]:
                if w not in seen:
                    seen.add(w)
                    level[w] = level[order[i]] + 1
                    order.append(w)
            i += 1
        for v in V:  # unreachable vertices: a level of their own below
            if v not in level:
                level[v] = max(level.values()) + 1
                order.append(v)
        rows: dict = {}
        for v in order:
            rows.setdefault(level[v], []).append(v)
        return {v: np.array([(i - (len(row) - 1) / 2), lv], float) for lv, row in rows.items() for i, v in enumerate(row)}
    if kind != "spring":
        raise ValueError(f"layout: 'circular', 'spring', 'tree', 'grid', 'shell', 'random' or a dict, not {kind!r}")
    # Forces: neighbours attract (d² / k), everyone repels (k² / d); the step cools down.
    rng = np.random.default_rng(seed)
    idx = {v: i for i, v in enumerate(V)}
    P = rng.uniform(-1, 1, (n, 2))
    E = np.array([(idx[a], idx[b]) for a in adj for b in adj[a] if idx[a] < idx[b]], int).reshape(-1, 2)
    k = math.sqrt(4.0 / n)
    t = 0.2
    for _ in range(iterations):
        D = P[:, None, :] - P[None, :, :]
        d = np.maximum(np.linalg.norm(D, axis=2), 1e-6)
        F = (D / d[..., None] * (k * k / d)[..., None]).sum(1)
        if len(E):
            Dv = P[E[:, 0]] - P[E[:, 1]]
            dv = np.maximum(np.linalg.norm(Dv, axis=1), 1e-6)
            pull = Dv / dv[:, None] * (dv * dv / k)[:, None]
            np.add.at(F, E[:, 0], -pull)
            np.add.at(F, E[:, 1], pull)
        L = np.maximum(np.linalg.norm(F, axis=1), 1e-9)
        P += F / L[:, None] * np.minimum(L, t)[:, None]
        t *= 0.985
    return {v: P[idx[v]] for v in V}


_layout = layout


class Graph:
    """A graph of vertices and edges drawn in a box, each part addressable and the layout changeable.

    It is drawn in the box ``(x, y, w, h)`` from ``vertices`` (any hashable labels), ``edges`` ``[(u, v), …]``,
    ``layout`` (see :func:`layout`), dots of radius ``r`` filled ``fill`` with LaTeX labels (``labels=False``:
    none; a dict: its own label per vertex), edges as lines (``directed=True``: arrows stopping at the dots).
    Callable (draws all of it); :meth:`vertex` and :meth:`edge` give drawing functions of one part, ``pos`` the
    vertices' points, :meth:`relayout` the same graph laid out anew (morph between them with ``sx.Transform`` or
    ``sx.morph``: the vertices glide, every edge drawn between them, see :meth:`between`). Edges are always drawn
    under the vertices, labels over them (see :meth:`draw`)."""

    def __init__(self, vertices, edges, x, y, w, h, layout="spring", r=7.0, fill="#3B5BDB", edge_color=_draw.INK,
                 width=1.2, labels=True, label_color="#FFFFFF", size=None, directed=False, margin=None, **kw):
        self.vertices, self.edges = list(vertices), [tuple(e[:2]) for e in edges]
        self.box = (x, y, w, h)
        self.layout_, self.kw = layout, kw
        self.r, self.fill, self.edge_color, self.width = r, fill, edge_color, width
        self.labels, self.label_color, self.directed = labels, label_color, directed
        self.size = size if size is not None else r * 1.15
        self.margin = margin if margin is not None else r + 2
        self.pos = _fit(_layout(self.vertices, self.edges, layout, **kw), x, y, w, h, self.margin)
        self.__name__ = "Graph"

    def relayout(self, kind, **kw) -> "Graph":
        """The same graph, its vertices placed by another layout."""
        g = Graph.__new__(Graph)
        g.__dict__.update(self.__dict__)
        g.layout_, g.kw = kind, kw
        x, y, w, h = self.box
        g.pos = _fit(_layout(self.vertices, self.edges, kind, **kw), x, y, w, h, self.margin)
        return g

    def same_graph(self, other) -> bool:
        """``other`` is this graph (the same vertices and edges), however laid out."""
        return isinstance(other, Graph) and other.vertices == self.vertices and other.edges == self.edges

    def between(self, other: "Graph", t: float) -> "Graph":
        """The graph part way to the layout of ``other``, the same graph laid out otherwise.

        At $t = 0$ it is this layout and at $t = 1$ that of ``other``; every vertex lies on the straight way
        between its two places and every edge between its two vertices."""
        if not self.same_graph(other):
            raise ValueError("between: the same graph (vertices and edges), laid out otherwise")
        g = Graph.__new__(Graph)
        g.__dict__.update(self.__dict__)
        g.pos = {v: (1 - t) * np.asarray(self.pos[v], float) + t * np.asarray(other.pos[v], float)
                 for v in self.vertices}
        return g

    def _label(self, v):
        if self.labels is False or self.labels is None:
            return None
        if isinstance(self.labels, dict):
            return self.labels.get(v)
        return f"${v}$"

    def _draw_edge(self, a, b):
        p, q = self.pos[a], self.pos[b]
        L = float(np.hypot(*(q - p)))
        if L < 1e-9:
            return
        d = (q - p) / L
        if self.directed:
            _draw.arrow(p + d * self.r, q - d * (self.r + 1), self.edge_color, self.width, head=max(4.0, self.r * 0.8))
        else:
            _draw.poly([p + d * self.r * 0.5, q - d * self.r * 0.5], stroke=self.edge_color, width=self.width)

    def _draw_dot(self, v, fill=None):
        p = self.pos[v]
        _draw.circle(p[0], p[1], self.r, fill=fill or self.fill, stroke=None)

    def _draw_label(self, v):
        s = self._label(v)
        if s:
            p = self.pos[v]
            _draw.tex(s, p[0], p[1], self.size, self.label_color, anchor="center", valign="middle")

    def _draw_vertex(self, v):
        self._draw_dot(v)
        self._draw_label(v)

    def vertex(self, v):
        """A drawing function of vertex ``v`` (its dot and label)."""
        return lambda: self._draw_vertex(v)

    def edge(self, a, b):
        """A drawing function of the edge from ``a`` to ``b``."""
        return lambda: self._draw_edge(a, b)

    def draw(self, fills: dict | None = None, over_edges=None, on_top=None):
        """Draws the whole graph, bottom to top.

        The order is the edges, ``over_edges()`` (a trail along them), the vertices (``fills``: a
        colour per vertex), their labels, then ``on_top()`` (a marker)."""
        for a, b in self.edges:
            self._draw_edge(a, b)
        if over_edges is not None:
            over_edges()
        fills = fills or {}
        for v in self.vertices:
            self._draw_dot(v, fills.get(v))
        for v in self.vertices:
            self._draw_label(v)
        if on_top is not None:
            on_top()

    def __call__(self):
        self.draw()
