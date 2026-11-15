import numpy as np
from splinx import draw as sx

# The layered auto-layout's placement step on the same graph, boxes 50 x 26 pt, gap 40, layer gap 60. Left: each
# layer packed with the gaps and centred, in the order the sweeps chose. Right: after the sweeps that pull every
# box towards the mean of its neighbours (links to a long edge's points pulling eight times as hard), solved as an
# isotonic regression so order and gaps hold. A line-for-line port of doc/src/autolayout.rs; the box positions
# match the engine's diagram.layout.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
LONG = 8.0


def acyclic(n, edges):
    out = [[] for _ in range(n)]
    for a, b in edges:
        out[a].append(b)
    state = [0] * n
    back = set()
    for root in range(n):
        if state[root]:
            continue
        stack = [[root, 0]]
        state[root] = 1
        while stack:
            v, i = stack[-1]
            if i < len(out[v]):
                stack[-1][1] += 1
                w = out[v][i]
                if state[w] == 0:
                    state[w] = 1
                    stack.append([w, 0])
                elif state[w] == 1:
                    back.add((v, w))
            else:
                state[v] = 2
                stack.pop()
    return [(b, a) if (a, b) in back else (a, b) for a, b in edges]


def ranks(n, edges):
    indeg = [0] * n
    out = [[] for _ in range(n)]
    for a, b in edges:
        out[a].append(b)
        indeg[b] += 1
    rank = [0] * n
    q = [v for v in range(n) if indeg[v] == 0]
    while q:
        v = q.pop(0)
        for w in out[v]:
            rank[w] = max(rank[w], rank[v] + 1)
            indeg[w] -= 1
            if indeg[w] == 0:
                q.append(w)
    return rank


def pack(order, w, want, weight, gap):
    off = [0.0] * len(order)
    for i in range(1, len(order)):
        off[i] = off[i - 1] + w[order[i - 1]] / 2 + gap + w[order[i]] / 2
    pools = []
    for i in range(len(order)):
        k = weight[order[i]]
        pools.append([(want[i] - off[i]) * k, k, 1])
        while len(pools) >= 2:
            s1, k1, c1 = pools[-1]
            s0, k0, c0 = pools[-2]
            if s0 / k0 > s1 / k1:
                pools[-2:] = [[s0 + s1, k0 + k1, c0 + c1]]
            else:
                break
    out = []
    for s, k, c in pools:
        for _ in range(c):
            out.append(s / k + off[len(out)])
    return out


def layered(sizes, edges, gap=40.0, layer_gap=60.0):
    n = len(sizes)
    edges = sorted(set((a, b) for a, b in edges if a != b))
    dag = acyclic(n, edges)
    rank = ranks(n, dag)
    w = [s[0] for s in sizes]
    links, chain = [], [None] * n
    for a, b in dag:
        prev = a
        for r in range(rank[a] + 1, rank[b]):
            v = len(w)
            w.append(0.0)
            rank.append(r)
            chain.append((a, b))
            links.append((prev, v))
            prev = v
        links.append((prev, b))
    m = len(w)
    L = max(rank) + 1
    up = [[] for _ in range(m)]
    down = [[] for _ in range(m)]
    for a, b in links:
        down[a].append(b)
        up[b].append(a)
    layers = [[] for _ in range(L)]
    seen = [False] * m

    def visit(root):
        stack = [root]
        while stack:
            v = stack.pop()
            if seen[v]:
                continue
            seen[v] = True
            layers[rank[v]].append(v)
            stack.extend(reversed(down[v]))

    for v in range(m):
        if not up[v]:
            visit(v)
    for v in range(m):
        visit(v)

    def crossings(layers):
        pos = [0] * m
        for l in layers:
            for i, v in enumerate(l):
                pos[v] = i
        tot = 0
        for l in layers:
            es = [(pos[v], pos[u]) for v in l for u in down[v]]
            for i in range(len(es)):
                for j in range(i + 1, len(es)):
                    a, b = es[i], es[j]
                    if (a[0] < b[0] and a[1] > b[1]) or (a[0] > b[0] and a[1] < b[1]):
                        tot += 1
        return tot

    first = [list(l) for l in layers]
    best, best_x = [list(l) for l in layers], crossings(layers)
    for sweep in range(16):
        downward = sweep % 2 == 0
        order = list(range(1, L)) if downward else list(range(L - 2, -1, -1))
        for l in order:
            pos = [0.0] * m
            near = l - 1 if downward else l + 1
            for i, v in enumerate(layers[near]):
                pos[v] = float(i)
            keyed = []
            for i, v in enumerate(layers[l]):
                nb = up[v] if downward else down[v]
                b = i if not nb else sum(pos[u] for u in nb) / len(nb)
                keyed.append((b, i, v))
            keyed.sort(key=lambda k: (k[0], k[1]))
            layers[l] = [k[2] for k in keyed]
        x = crossings(layers)
        if x < best_x:
            best_x, best = x, [list(l) for l in layers]
    layers = best
    depth = [0.0] * L
    tall = [max([sizes[v][1] for v in layers[l] if v < n] or [0.0]) for l in range(L)]
    for l in range(1, L):
        depth[l] = depth[l - 1] + tall[l - 1] / 2 + layer_gap + tall[l] / 2
    weight = [LONG if c is not None else 1.0 for c in chain]
    x = [0.0] * m
    packed = [0.0] * m
    for l in layers:
        for v, xv in zip(l, pack(l, w, [0.0] * len(l), weight, gap)):
            x[v] = xv
            packed[v] = xv
    for sweep in range(48):
        downward = sweep % 2 == 0
        order = list(range(1, L)) if downward else list(range(L - 2, -1, -1))
        for l in order:
            want = []
            for v in layers[l]:
                if sweep >= 8:
                    nb = up[v] + down[v]
                elif downward:
                    nb = up[v]
                else:
                    nb = down[v]
                k = lambda u: LONG if (chain[u] is not None or chain[v] is not None) else 1.0
                tot = sum(k(u) for u in nb)
                want.append(x[v] if not nb else sum(k(u) * x[u] for u in nb) / tot)
            for v, xv in zip(layers[l], pack(layers[l], w, want, weight, gap)):
                x[v] = xv
    return dict(first=first, best=best, first_x=crossings(first), best_x=best_x, rank=rank, depth=depth,
                x=x, packed=packed, links=links, chain=chain, n=n, w=w, dag=dag)



E = [(0, 3), (0, 5), (1, 3), (1, 4), (2, 3), (3, 7), (4, 7), (5, 6), (6, 7)]
r = layered([(50, 26)] * 8, E)
n = r["n"]
NAMES = "abcdefgh"
K = 0.62


def panel(xs, x0, title):
    lo = min(xs[v] - r["w"][v] / 2 for v in range(len(xs)))
    pos = {v: (x0 + K * (xs[v] - lo) + 10, 22 + K * r["depth"][r["rank"][v]]) for v in range(len(xs))}
    for a, b in r["links"]:
        long = r["chain"][a] is not None or r["chain"][b] is not None
        sx.line(*pos[a], *pos[b], stroke=ORANGE if long else DIM, width=1.1)
    for v, (x, y) in pos.items():
        if v < n:
            sx.rect(x - 25 * K, y - 13 * K, 50 * K, 26 * K, radius=3, fill="#EEF1FB", stroke=BLUE, width=1.2)
            sx.tex(f"${NAMES[v]}$", x, y, 13, INK, anchor="center", valign="middle")
        else:
            sx.poly([(x + 4 * np.cos(t), y + 4 * np.sin(t)) for t in np.linspace(0, 2 * np.pi, 16)], closed=True,
                    fill="#FFFFFF", stroke=ORANGE, width=1.2)
    sx.text(title, x0 + 150, 214, 13, DIM, anchor="center")


with sx.doc("bg-layout-place", 640, 226):
    panel(r["packed"], 10, "each layer packed, centred")
    panel(r["x"], 330, "pulled towards the neighbours")
