"""The circumcentric dual (the discrete exterior calculus lectures: primal and dual meshes), drawn and animated. A
Delaunay triangulation of moving points and its dual: each triangle's circumcentre is a dual vertex, each primal
edge crossed at right angles by a dual edge joining the circumcentres on either side, each vertex surrounded by its
dual cell (its Voronoi region). As the points move the triangulation flips edges and the dual follows.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/dual_mesh.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
from splinx.diagram.shapes import _clip_polyline

W, H = 1200, 680
INK, FILL, CELL, DUAL = "#151515", "#E4E5F3", "#B9BCE4", "#3B3FA8"
BOX = (180.0, 90.0, 1020.0, 610.0)
rng = np.random.default_rng(7)
N = 26
BASE = np.c_[rng.uniform(BOX[0] + 60, BOX[2] - 60, N), rng.uniform(BOX[1] + 60, BOX[3] - 60, N)]
PHASE, FREQ = rng.uniform(0, 2 * np.pi, (N, 2)), rng.uniform(0.6, 1.4, (N, 2))
_xs, _ys = np.linspace(BOX[0], BOX[2], 8), np.linspace(BOX[1], BOX[3], 5)
CORNERS = np.unique(np.vstack([np.c_[_xs, np.full(8, BOX[1])], np.c_[_xs, np.full(8, BOX[3])],
                               np.c_[np.full(5, BOX[0]), _ys], np.c_[np.full(5, BOX[2]), _ys]]), axis=0)
FOCUS = int(np.argmin(np.linalg.norm(BASE - [(BOX[0] + BOX[2]) / 2, (BOX[1] + BOX[3]) / 2], axis=1)))
FRAME = np.array([[BOX[0], BOX[1]], [BOX[2], BOX[1]], [BOX[2], BOX[3]], [BOX[0], BOX[3]]])
time, dual_in = sx.Value(0.0), sx.Value(0.0)


def points(t):
    move = 34 * np.sin(FREQ * t * 2 * np.pi * 0.25 + PHASE)
    return np.vstack([BASE + move, CORNERS])


def circumcentre(a, b, c):
    d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]))
    ux = ((a @ a) * (b[1] - c[1]) + (b @ b) * (c[1] - a[1]) + (c @ c) * (a[1] - b[1])) / d
    uy = ((a @ a) * (c[0] - b[0]) + (b @ b) * (a[0] - c[0]) + (c @ c) * (b[0] - a[0])) / d
    return np.array([ux, uy])


def delaunay(P):
    """Bowyer–Watson: triangles (index triples) whose circumcircles hold no other point."""
    lo, hi = P.min(0), P.max(0)
    s = (hi - lo).max() * 10
    m = (lo + hi) / 2
    Q = np.vstack([P, [m + [-s, -s], m + [s, -s], m + [0, s]]])
    n = len(P)
    tris = [(n, n + 1, n + 2)]
    for i in range(n):
        p = Q[i]
        bad = []
        for t in tris:
            c = circumcentre(*Q[list(t)])
            if np.linalg.norm(p - c) < np.linalg.norm(Q[t[0]] - c) - 1e-9:
                bad.append(t)
        edges = {}
        for t in bad:
            for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
                k = tuple(sorted(e))
                edges[k] = edges.get(k, 0) + 1
        tris = [t for t in tris if t not in bad] + [(a, b, i) for (a, b), c in edges.items() if c == 1]
    return [t for t in tris if max(t) < n]


def mesh():
    P = points(time())
    T = delaunay(P)
    C = [circumcentre(*P[list(t)]) for t in T]
    for t in T:
        sx.poly(P[list(t)], closed=True, fill=FILL, stroke=INK, width=1.2)
    d = dual_in()
    if d > 0:
        # the dual cell of one vertex: its triangles' circumcentres, in turn round it
        ring = [C[k] for k, t in enumerate(T) if FOCUS in t]
        if len(ring) > 2:
            ang = [np.arctan2(*(c - P[FOCUS])[::-1]) for c in ring]
            cell = np.array([ring[k] for k in np.argsort(ang)])
            sx.poly(cell, closed=True, fill=CELL, stroke=DUAL, width=1.6, opacity=85 * d)
        # dual edges: across each interior primal edge, joining the circumcentres on its two sides
        by_edge = {}
        for k, t in enumerate(T):
            for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
                by_edge.setdefault(tuple(sorted(e)), []).append(k)
        for e, ks in by_edge.items():
            if len(ks) == 2:
                for piece in _clip_polyline(np.array([C[ks[0]], C[ks[1]]]), FRAME):   # inside the domain only
                    sx.poly(piece, stroke=DUAL, width=1.3, dash=[5, 4], opacity=100 * d)
        for c in C:
            if BOX[0] <= c[0] <= BOX[2] and BOX[1] <= c[1] <= BOX[3]:
                sx.circle(c[0], c[1], 3.2, fill=DUAL, stroke=None, opacity=100 * d)
    for p in P:
        sx.circle(p[0], p[1], 4.0, fill=INK, stroke=None)


def text():
    sx.text("primal and dual meshes", 60, 50, 24, INK)
    if dual_in() > 0:
        sx.tex(r"\textbf{circumcentric dual}: triangle $\to$ circumcentre, edge $\to$ perpendicular dual edge, "
               r"vertex $\to$ dual cell (Voronoi)", 600, 655, 20, DUAL, anchor="center")


sx.background("#FFFFFF")
sx.add(mesh, text)
sx.play(time.to(1.0), duration=1.5, ease="linear", label="a Delaunay mesh of moving points")
sx.play(time.to(2.5), dual_in.to(1.0), duration=2.0, ease="linear", label="its circumcentric dual")
sx.play(time.to(9.0), duration=9.0, ease="linear", label="the points move: edges flip, the dual follows")
sx.Anim("crane_dual_mesh", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
