"""Graphs: layouts, fitting into the box, parts, relayout."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.graphs import layout
from splinx.morph import capture

V = list(range(6))
E = [(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 5)]


def test_layouts():
    c = layout(V, E, "circular")
    assert np.allclose([np.hypot(*p) for p in c.values()], 1)
    t = layout(V, E, "tree", root=0)
    assert t[0][1] == 0 and t[1][1] == 1 and t[3][1] == 2 and t[5][1] == 4, "levels from the root"
    g = layout(V, E, "grid")
    assert tuple(g[4]) == (1, 1)
    s = layout(V, E, "spring")
    d = lambda a, b: np.hypot(*(s[a] - s[b]))  # noqa: E731
    assert d(0, 1) < d(0, 5), "neighbours end up closer than far vertices"
    assert layout(V, E, "spring")[3].tolist() == s[3].tolist(), "deterministic"
    sh = layout(V, E, "shell", shells=[[0], [1, 2, 3, 4, 5]])
    assert np.allclose(sh[0], 0) and np.allclose(np.hypot(*sh[3]), 1)
    with pytest.raises(ValueError, match="layout"):
        layout(V, E, "galaxy")


def test_graph_fits_its_box_and_draws_parts():
    G = sx.Graph(V, E, 10, 20, 200, 100, layout="circular", r=6)
    P = np.array(list(G.pos.values()))
    assert P[:, 0].min() >= 10 + 6 and P[:, 0].max() <= 210 - 6 and P[:, 1].min() >= 20 + 6 and P[:, 1].max() <= 120 - 6
    items = capture(G).items
    assert len(items) >= len(E) + len(V)
    dot = capture(G.vertex(2)).bbox()
    assert np.allclose(((dot[0] + dot[2]) / 2, (dot[1] + dot[3]) / 2), G.pos[2], atol=0.01)
    edge = capture(G.edge(2, 3)).bbox()
    assert edge[2] - edge[0] > 0 or edge[3] - edge[1] > 0
    D = sx.Graph(V, E, 0, 0, 200, 200, directed=True, labels=False)
    assert capture(D).items
    T = G.relayout("tree", root=0)
    assert T.pos[0][1] < T.pos[5][1] and G.pos is not T.pos and T.vertices == G.vertices


def _edge_ends(items, n):
    """The first and last points of the first n items (the edges)."""
    return [(it.points()[0], it.points()[-1]) for it in items[:n]]


@pytest.mark.parametrize("how", ["morph", "transform"])
def test_relayout_morphs_keep_every_edge_on_its_two_vertices(how):
    G = sx.Graph(V, E, 0, 0, 200, 120, layout="spring", r=6, labels=False)
    C = G.relayout("circular")
    for t in np.linspace(0, 1, 13)[1:-1]:
        if how == "morph":
            items = capture(lambda: sx.morph(G, C, t)).items
        else:
            items = capture(lambda: sx.Transform(G, C).draw(t)).items
        M = G.between(C, t)
        assert len(items) == len(E) + len(V), "the same edges and vertices: none added, dropped or swapped"
        for (a, b), (p, q) in zip(E, _edge_ends(items, len(E))):
            P, Q = M.pos[a], M.pos[b]
            d = (Q - P) / np.hypot(*(Q - P))
            assert np.allclose(p, P + d * 3, atol=0.02) and np.allclose(q, Q - d * 3, atol=0.02), (t, a, b)
        for v, it in zip(V, items[len(E):]):
            assert np.allclose(it.center(), M.pos[v], atol=0.01)
            assert np.allclose(M.pos[v], (1 - t) * G.pos[v] + t * C.pos[v])
    with pytest.raises(ValueError):
        G.between(sx.Graph(V, E[:-1], 0, 0, 200, 120), 0.5)


def test_edges_are_under_the_vertices_and_labels_and_the_marker_on_top():
    G = sx.Graph(V, E, 0, 0, 200, 120, layout="circular", r=6)
    M = G.between(G.relayout("spring"), 0.4)
    trail = lambda: sx.poly([M.pos[0], M.pos[1]], stroke="#C9C6FF", width=2)  # noqa: E731
    marker = lambda: sx.circle(*M.pos[2], 3, fill="#ECE9FF", stroke=None)  # noqa: E731
    items = capture(lambda: M.draw({2: "#1EAAF3"}, over_edges=trail, on_top=marker)).items
    n = len(E)
    edges, rest = items[:n], items[n:]
    assert all(it.look.get("fill") in (None, "none") for it in edges), "the edges first"
    assert rest[0].look.get("stroke") == "#C9C6FF", "then what runs along them"
    dots = rest[1:1 + len(V)]
    assert [np.allclose(d.center(), M.pos[v], atol=0.01) for v, d in zip(V, dots)] == [True] * len(V)
    assert dots[2].look.get("fill") == "#1EAAF3" and dots[0].look.get("fill") == G.fill
    assert rest[-1].look.get("fill") == "#ECE9FF" and len(rest) > 2 + len(V), "labels over the dots, the marker last"
