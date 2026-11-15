# Examples for splinx.cs.graphs. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Graph
from splinx import draw as sx

V = list(range(1, 9))
E = [(1, 2), (1, 3), (2, 4), (2, 5), (3, 6), (3, 7), (5, 8), (6, 8), (4, 8), (7, 8)]
with sx.doc("cs-graphs-graph", 400, 180):
    G = sx.Graph(V, E, 10, 10, 180, 160, layout="spring", r=9)
    G.draw(fills={1: "#E8862A"})                       # edges, dots and labels
    T = sx.Graph(V, E, 210, 10, 180, 160, layout="tree", root=1, r=9)   # the same graph as a tree
    T.draw(fills={1: "#E8862A"})
    sx.text("spring", 100, 176, 9, "#6C6A8E", anchor="center")
    sx.text("tree from 1", 300, 176, 9, "#6C6A8E", anchor="center")

# %% layout
from splinx import draw as sx
from splinx.cs.graphs import layout

V = list("abcdefgh")
E = [(V[i], V[(i + 1) % 8]) for i in range(8)] + [("a", "e"), ("c", "g")]
with sx.doc("cs-graphs-layout", 420, 150):
    for k, kind in enumerate(["circular", "spring", "grid"]):
        pos = layout(V, E, kind)                       # {vertex: (x, y)} in arbitrary units
        xs = [p[0] for p in pos.values()]
        ys = [p[1] for p in pos.values()]
        sc = 100 / max(max(xs) - min(xs), max(ys) - min(ys), 1e-9)
        P = {v: (20 + 140 * k + (x - min(xs)) * sc, 15 + (y - min(ys)) * sc) for v, (x, y) in pos.items()}
        for a, b in E:
            sx.line(*P[a], *P[b], stroke="#16143C", width=0.8)
        for v, p in P.items():
            sx.circle(*p, 4, fill="#3B5BDB", stroke=None)
        sx.text(kind, 70 + 140 * k, 140, 9, "#6C6A8E", anchor="center")
