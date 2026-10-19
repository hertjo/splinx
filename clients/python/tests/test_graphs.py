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
