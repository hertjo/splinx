import heapq
import numpy as np
from splinx import draw as sx

# Dijkstra's algorithm on a five-vertex graph, after each of the first four vertices is taken from the queue.
# Finished vertices are blue with their final distance; tentative distances are orange, infinity where no route is
# known yet. The thick edges are the current best route to each vertex. Watch a fall from 4 to 3 once b is done,
# and t from 7 to 6 once c is.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
POS = {"s": (12, 70), "a": (66, 14), "b": (66, 126), "c": (118, 48), "t": (128, 126)}
E = [("s", "a", 4), ("s", "b", 1), ("b", "a", 2), ("a", "c", 1), ("b", "c", 5), ("b", "t", 6), ("c", "t", 2)]
adj = {v: [] for v in POS}
for u, v, w in E:
    adj[u].append((v, w))
    adj[v].append((u, w))

# run it, keeping (finished, distances, parents) after each pop
d, par, done, snaps, order = {v: np.inf for v in POS}, {}, set(), [], []
d["s"] = 0
q = [(0, "s")]
while q:
    du, u = heapq.heappop(q)
    if u in done:
        continue
    done.add(u)
    for v, w in adj[u]:
        if du + w < d[v]:
            d[v], par[v] = du + w, u
            heapq.heappush(q, (d[v], v))
    snaps.append((set(done), dict(d), dict(par)))
    order.append(u)

# where each vertex's distance goes, and which side of each edge its weight goes
DOFF = {"s": (0, 30, "center"), "a": (14, -2, "left"), "b": (0, 32, "center"), "c": (14, -6, "left"),
        "t": (0, 32, "center")}

with sx.doc("bg-dijkstra-steps", 660, 214):
    for k, (fin, dist, parent) in enumerate(snaps[:4]):
        ox, oy = 14 + 160 * k, 24
        P = {v: (ox + x, oy + y) for v, (x, y) in POS.items()}
        tree = {(parent[v], v) for v in parent} | {(v, parent[v]) for v in parent}
        for u, v, w in E:
            on = (u, v) in tree
            sx.line(*P[u], *P[v], stroke=INK if on else "#C9CDD9", width=2.2 if on else 0.9)
            m = (np.array(P[u]) + np.array(P[v])) / 2
            n = np.array([P[v][1] - P[u][1], P[u][0] - P[v][0]], float)
            n /= np.hypot(*n)
            if n[1] > 0 or (n[1] == 0 and n[0] < 0):
                n = -n
            sx.tex(f"${w}$", *(m + 9 * n), 12, DIM, anchor="center", valign="middle")
        for v, (x, y) in P.items():
            col = BLUE if v in fin else ("#FFFFFF")
            sx.poly([(x + 9 * np.cos(u), y + 9 * np.sin(u)) for u in np.linspace(0, 2 * np.pi, 32)], closed=True,
                    fill=col, stroke=BLUE if v in fin else INK, width=1.1)
            sx.tex(f"${v}$", x, y, 12, "#FFFFFF" if v in fin else INK, anchor="center", valign="middle")
            dx, dy, an = DOFF[v]
            lab = r"\infty" if not np.isfinite(dist[v]) else f"{dist[v]:g}"
            sx.tex(f"${lab}$", x + dx, y + dy - 12 if dy > 0 else y + dy, 13,
                   BLUE if v in fin else ORANGE, anchor=an, valign="middle")
        sx.text(f"after taking {order[k]}", ox + 70, 204, 13, INK, anchor="center")
