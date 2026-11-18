import numpy as np
from splinx import draw as sx

# The two projections of a 3D effect, on one cube turned by the camera's rotation R = Rz Ry Rx (the same matrix as
# the engine). (a) Parallel: a point q in view space lands at (q_x, q_y); parallel edges stay parallel. (b) Perspective
# with a 64 degree field of view: q lands at s (q_x, q_y) with s = d / (d - q_z), the eye d in front of the centre; the
# four edges of each direction meet at a vanishing point (the depth family's is marked). Hidden edges are dashed:
# for a convex solid, those whose two faces both turn away from the eye. (c) Along a projected edge the page fraction u
# is not the fraction t along the edge in space: t = u k / (u k + 1 - u), k = s_b / s_a, the curves for k = 1, 2, 4.
INK, DIM, BLUE, ORANGE, GREY = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#C9CCD8"


def rot(x, y, z):
    x, y, z = np.radians([x, y, z])
    rx = np.array([[1, 0, 0], [0, np.cos(x), -np.sin(x)], [0, np.sin(x), np.cos(x)]])
    ry = np.array([[np.cos(y), 0, np.sin(y)], [0, 1, 0], [-np.sin(y), 0, np.cos(y)]])
    rz = np.array([[np.cos(z), -np.sin(z), 0], [np.sin(z), np.cos(z), 0], [0, 0, 1]])
    return rz @ ry @ rx


A = 100.0
C = np.array([[A * (k & 1), A * (k >> 1 & 1), -A * (k >> 2 & 1)] for k in range(8)]) - [A / 2, A / 2, -A / 2]
EDGES = [(a, a ^ b) for a in range(8) for b in (1, 2, 4) if a < a ^ b]
# each face: its corners' fixed bit and value, and its outward normal
FACES = [(bit, v, n) for bit, n0 in ((1, [1, 0, 0]), (2, [0, 1, 0]), (4, [0, 0, -1])) for v, n in ((0, -np.array(n0)), (1, np.array(n0)))]
R = rot(-24, -34, 0)
Q = C @ R.T                                # view space: x right, y down, z towards the viewer
NQ = [(bit, v, R @ n) for bit, v, n in FACES]


def draw_cube(cx, cy, d=None):
    s = np.ones(8) if d is None else d / (d - Q[:, 2])
    P = np.c_[cx + Q[:, 0] * s, cy + Q[:, 1] * s]
    front = []
    for bit, v, n in NQ:
        corner = Q[[k for k in range(8) if bool(k & bit) == bool(v)][0]]
        eye = np.array([0, 0, 1.0]) if d is None else np.array([0, 0, d]) - corner
        front.append((bit, v, n @ eye > 0))
    for a, b in EDGES:
        on = [f for bit, v, f in front if bool(a & bit) == bool(v) and bool(b & bit) == bool(v)]
        hidden = not any(on)
        sx.line(*P[a], *P[b], stroke=DIM if hidden else INK, width=0.9 if hidden else 1.4, dash=[3.2, 2.4] if hidden else None)
    return P


with sx.doc("bg-wire-projection", 690, 300):
    # (a) parallel
    draw_cube(112, 168)
    sx.text("(a) parallel", 112, 288, 13, DIM, anchor="center")
    # (b) perspective: the edges along the depth run on to their vanishing point
    d = (np.sqrt(3) * A / 2) / np.tan(np.radians(32)) + np.sqrt(3) * A / 2
    cx, cy = 300, 172
    P = draw_cube(cx, cy, d)
    v = R @ np.array([0, 0, -1.0])               # the depth direction, away from the viewer
    vp = np.array([cx + d * v[0] / -v[2], cy + d * v[1] / -v[2]])
    for a in range(8):
        if not a & 4:
            sx.line(*P[a | 4], *vp, stroke=GREY, width=0.7, dash=[1.2, 2.2])
    sx.circle(*vp, 3.0, fill=ORANGE, stroke=None)
    sx.text("vanishing point", vp[0] + 9, vp[1] + 4, 12, ORANGE)
    sx.text("(b) perspective", cx, 288, 13, DIM, anchor="center")
    # (c) t against u
    x0, y0, w, h = 520, 70, 150, 150
    sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=INK, width=0.8)
    sx.line(x0, y0 + h, x0, y0, stroke=INK, width=0.8)
    sx.line(x0 + w, y0 + h, x0 + w, y0 + h + 4, stroke=INK, width=0.8)
    sx.line(x0 - 4, y0, x0, y0, stroke=INK, width=0.8)
    sx.tex("$0$", x0 - 7, y0 + h + 15, 12, DIM, anchor="center")
    sx.tex("$1$", x0 + w, y0 + h + 17, 12, DIM, anchor="center")
    sx.tex("$1$", x0 - 11, y0 + 4, 12, DIM, anchor="center")
    sx.tex("$u$", x0 + w / 2, y0 + h + 22, 14, INK, anchor="center")
    sx.tex("$t$", x0 - 13, y0 + h / 2 + 4, 14, INK, anchor="center")
    u = np.linspace(0, 1, 121)
    for k, col in ((1, GREY), (2, BLUE), (4, ORANGE)):
        t = u * k / (u * k + 1 - u)
        sx.poly(np.c_[x0 + u * w, y0 + h - t * h], stroke=col, width=1.6)
    sx.tex("$k = 4$", x0 + 10, y0 + 0.22 * h, 13, ORANGE)
    sx.tex("$k = 2$", x0 + 0.62 * w + 6, y0 + 0.42 * h + 16, 13, BLUE)
    sx.tex("$k = 1$", x0 + 0.80 * w + 8, y0 + 0.20 * h + 16 + 0.0, 13, DIM)
    sx.text("(c) along one edge", x0 + w / 2, 288, 13, DIM, anchor="center")
