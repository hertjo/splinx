import heapq
import numpy as np
from splinx import draw as sx

# Dijkstra's algorithm on a weighted road network: the shortest path from s to t, and every distance found
V = ["s", "a", "b", "c", "d", "e", "f", "t"]
E = {("s", "a"): 4, ("s", "b"): 2, ("a", "b"): 1, ("a", "c"): 5, ("b", "d"): 9, ("b", "e"): 12, ("c", "d"): 2,
     ("c", "f"): 7, ("d", "e"): 2, ("d", "f"): 5, ("e", "t"): 3, ("f", "t"): 1}
adj = {v: [] for v in V}
for (u, v), wt in E.items():
    adj[u].append((v, wt)); adj[v].append((u, wt))
dist, prev, heap = {"s": 0}, {}, [(0, "s")]
while heap:
    d, u = heapq.heappop(heap)
    for v, wt in adj[u]:
        if d + wt < dist.get(v, np.inf):
            dist[v], prev[v] = d + wt, u
            heapq.heappush(heap, (d + wt, v))
path = ["t"]
while path[-1] != "s":
    path.append(prev[path[-1]])
on_path = {frozenset(e) for e in zip(path, path[1:])}

POS = {"s": (0, 1), "a": (1, 2), "b": (1, 0), "c": (2, 2), "d": (2.2, 1), "e": (3, 0), "f": (3, 2), "t": (4, 1)}
ORANGE, BLUE, GREY = "#E8590C", "#3B5BDB", "#ADB5BD"
SRC = '''def dijkstra(adj, s):
    dist, heap = {s: 0}, [(0, s)]
    while heap:
        d, u = heappop(heap)
        if d > dist[u]:
            continue
        for v, w in adj[u]:
            if d + w < dist.get(v, inf):
                dist[v] = d + w
                heappush(heap, (d + w, v))
    return dist'''

with sx.doc("science-figures-cs-graph", 540, 214):
    G = sx.Graph(V, list(E), 14, 28, 270, 150, layout={v: (x, -y) for v, (x, y) in POS.items()}, r=9,
                 fill=BLUE, edge_color=GREY, width=1.0)

    def highlight():                                     # the shortest path, over the plain edges
        for a, b in zip(path, path[1:]):
            sx.line(*G.pos[a], *G.pos[b], color=ORANGE, width=3)
    G.draw(fills={v: ORANGE for v in path}, over_edges=highlight)
    for (u, v), wt in E.items():                         # weights at the middle of each edge
        m = (np.asarray(G.pos[u]) + np.asarray(G.pos[v])) / 2
        col = ORANGE if frozenset((u, v)) in on_path else "#495057"
        b = sx.texbox(f"${wt}$", 9)
        sx.rect(m[0] - b["w"] / 2 - 3, m[1] - b["h"] / 2 - 2.5, b["w"] + 6, b["h"] + 5, radius=3, fill="#FFFFFF",
                stroke=col, width=0.7)                   # a plate, outlined in the edge's colour
        sx.tex(f"${wt}$", m[0], m[1], 9, col, anchor="center", valign="middle")
    for v in V:                                          # the distance from s, beside each vertex
        x, y = G.pos[v]
        dx, dy = (18, 3) if v == "d" else (0, -14) if POS[v][1] >= 1 else (0, 19)
        sx.tex(rf"${dist[v]}$", x + dx, y + dy, 9, "#495057", anchor="center")
    sx.tex(r"shortest $s \to t$: $" + r" \to ".join(reversed(path)) + rf"$, length ${dist['t']}$", 150, 204, 9,
           anchor="center")
    sx.code(SRC, 320, 24, 6.4, language="python")
