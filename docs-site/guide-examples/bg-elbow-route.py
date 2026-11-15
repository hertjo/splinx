import heapq
import math
from splinx import draw as sx

# An elbow connector from box A to box B around three obstacles, routed by a port of Splinx's A* search
# (crates/doc/src/connector.rs): padded obstacles (dashed), the grid of candidate turning lines their edges make
# (dotted), the route with the bend charge 0.15 (d + 40) pt (blue) and the route with no bend charge (orange).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
def route_around(frm, to, obstacles, bend_scale=0.15):
    def inside(p):
        return any(p[0] > r[0] + 1e-9 and p[0] < r[2] - 1e-9 and p[1] > r[1] + 1e-9 and p[1] < r[3] - 1e-9 for r in obstacles)
    xs = sorted(set([frm[0], to[0]] + [v for r in obstacles for v in (r[0], r[2])]))
    ys = sorted(set([frm[1], to[1]] + [v for r in obstacles for v in (r[1], r[3])]))
    nx, ny = len(xs), len(ys)
    si, sj, ti, tj = xs.index(frm[0]), ys.index(frm[1]), xs.index(to[0]), ys.index(to[1])
    bend = bend_scale * (math.dist(frm, to) + 40.0)
    key = lambda i, j, d: (i * ny + j) * 5 + d
    best = {}; prev = {}
    h = lambda i, j: abs(xs[i] - to[0]) + abs(ys[j] - to[1])
    start = key(si, sj, 4); best[start] = 0.0
    heap = [(h(si, sj), -start)]
    while heap:
        _, nk0 = heapq.heappop(heap); k = -nk0
        cell, d = k // 5, k % 5; i, j = cell // ny, cell % ny
        if i == ti and j == tj:
            out = []; cur = k
            while cur is not None:
                c = cur // 5; out.append((xs[c // ny], ys[c % ny])); cur = prev.get(cur)
            return out[::-1], xs, ys
        g0 = best[k]
        for di, dj, nd in ((1, 0, 0), (-1, 0, 1), (0, 1, 2), (0, -1, 3)):
            ni, nj = i + di, j + dj
            if ni < 0 or nj < 0 or ni >= nx or nj >= ny: continue
            a, b = (xs[i], ys[j]), (xs[ni], ys[nj])
            if inside(b) or inside(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)): continue
            turn = 0.0 if d in (4, nd) else bend
            g = g0 + math.dist(a, b) + turn
            kk = key(ni, nj, nd)
            if g + 1e-9 < best.get(kk, math.inf):
                best[kk] = g; prev[kk] = k
                heapq.heappush(heap, (g + h(ni, nj), -kk))
    return None, xs, ys
def simplify(pts):
    out = []
    for p in pts:
        if out and math.dist(out[-1], p) < 1e-9: continue
        if len(out) >= 2:
            a, b = out[-2], out[-1]
            if abs((b[0] - a[0]) * (p[1] - b[1]) - (b[1] - a[1]) * (p[0] - b[0])) < 1e-6: out.pop()
        out.append(p)
    return out

M = 12.0
OBS = [(140, 0, 200, 95), (260, 70, 320, 165), (140, 150, 200, 250)]
PAD = [(a - M, b - M, c + M, d + M) for a, b, c, d in OBS]
A, B = (30, 40, 90, 80), (380, 180, 440, 220)
pa, pb = (A[2] + 4, (A[1] + A[3]) / 2), (B[0] - 4, (B[1] + B[3]) / 2)
qa, qb = (pa[0] + M, pa[1]), (pb[0] - M, pb[1])
r0, xs, ys = route_around(qa, qb, PAD, 0.0)
r1, _, _ = route_around(qa, qb, PAD, 0.15)
stairs, chosen = simplify([pa] + r0 + [pb]), simplify([pa] + r1 + [pb])
OX, OY = 30, 22
T = lambda p: (p[0] + OX, p[1] + OY)

def bends(path):
    return len(path) - 2

with sx.doc("bg-elbow-route", 660, 300):
    for x in xs:
        sx.line(x + OX, -14 + OY, x + OX, 262 + OY, stroke="#C9CCDA", width=0.6, dash=[1, 2.5])
    for y in ys:
        sx.line(10 + OX, y + OY, 460 + OX, y + OY, stroke="#C9CCDA", width=0.6, dash=[1, 2.5])
    for (a, b, c, d), (pa_, pb_, pc_, pd_) in zip(OBS, PAD):
        sx.rect(pa_ + OX, pb_ + OY, pc_ - pa_, pd_ - pb_, fill=None, stroke=DIM, width=0.8, dash=[3, 2])
        sx.rect(a + OX, b + OY, c - a, d - b, radius=2, fill="#F1F2F6", stroke=DIM, width=0.9)
    for (x0, y0, x1, y1), name in ((A, "A"), (B, "B")):
        sx.rect(x0 + OX, y0 + OY, x1 - x0, y1 - y0, radius=3, fill="#EEF1FB", stroke=BLUE, width=1.0)
        sx.text(name, (x0 + x1) / 2 + OX, (y0 + y1) / 2 + OY + 5.5, 16, INK, anchor="center")
    sx.poly([T(p) for p in stairs], stroke=ORANGE, width=1.5, dash=[4, 2.5])
    sx.poly([T(p) for p in chosen], stroke=BLUE, width=1.8)
    sx.arrow(T(chosen[-2]), T(chosen[-1]), BLUE, 1.8, head=6)
    lx = 510
    sx.line(lx, 70, lx + 26, 70, stroke=BLUE, width=1.8)
    sx.text("with the bend", lx, 92, 16, INK)
    sx.text("charge: %d bends" % bends(chosen), lx, 113, 16, INK)
    sx.line(lx, 150, lx + 26, 150, stroke=ORANGE, width=1.5, dash=[4, 2.5])
    sx.text("no charge:", lx, 172, 16, INK)
    sx.text("%d bends" % bends(stairs), lx, 193, 16, INK)
    sx.text("dotted: candidate", lx, 232, 16, DIM)
    sx.text("turning lines", lx, 253, 16, DIM)
