import numpy as np
from splinx import draw as sx

# An Art brush bends its art along the path by arc length (brush/warp.rs): the art's x becomes a distance s(x)
# along the path, its y an offset along the path's normal. Left, the art (an arrow) with a grid of its own
# coordinates; right, the same art and grid bent along a curve, each vertical grid line along one normal.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
W, H = 200.0, 44.0
arrow = np.array([(0, -6), (150, -6), (150, -18), (200, 0), (150, 18), (150, 6), (0, 6)], float)

# the path: one cubic, measured by arc length
C = np.array([(345, 175), (420, 20), (520, 250), (610, 80)], float)
u = np.linspace(0, 1, 2001)[:, None]
P = (1 - u) ** 3 * C[0] + 3 * (1 - u) ** 2 * u * C[1] + 3 * (1 - u) * u ** 2 * C[2] + u ** 3 * C[3]
D = 3 * (1 - u) ** 2 * (C[1] - C[0]) + 6 * (1 - u) * u * (C[2] - C[1]) + 3 * u ** 2 * (C[3] - C[2])
S = np.r_[0, np.cumsum(np.hypot(*np.diff(P, axis=0).T))]
L = S[-1]
T = D / np.hypot(D[:, 0], D[:, 1])[:, None]
N = np.c_[T[:, 1], -T[:, 0]]  # the left normal on screen (y down)


def bend(q):
    s = q[0] / W * L
    i = np.clip(np.searchsorted(S, s), 1, len(S) - 1)
    f = (s - S[i - 1]) / max(S[i] - S[i - 1], 1e-12)
    p = P[i - 1] * (1 - f) + P[i] * f
    n = N[i - 1] * (1 - f) + N[i] * f
    return p - q[1] * n


def dense(poly, closed, step=1.5):
    pts = list(poly) + ([poly[0]] if closed else [])
    out = []
    for a, b in zip(pts, pts[1:]):
        k = max(1, int(np.ceil(np.hypot(*(b - a)) / step)))
        out += [a + (b - a) * j / k for j in range(k)]
    out.append(pts[-1])
    return np.array(out)


with sx.doc("bg-brush-art-warp", 640, 240):
    o = np.array([30.0, 130.0])
    for x in np.linspace(0, W, 9):
        sx.line(o[0] + x, o[1] - H / 2, o[0] + x, o[1] + H / 2, stroke="#D5D8E5", width=0.8)
        b = np.array([bend((x, y)) for y in np.linspace(-H / 2, H / 2, 20)])
        sx.poly(b, stroke="#D5D8E5", width=0.8, fill=None)
    for y in (-H / 2, 0, H / 2):
        sx.line(o[0], o[1] + y, o[0] + W, o[1] + y, stroke="#D5D8E5", width=0.8)
        b = np.array([bend((x, y)) for x in np.linspace(0, W, 200)])
        sx.poly(b, stroke="#D5D8E5", width=0.8, fill=None)
    sx.poly(arrow + o, closed=True, fill="#C8D2F5", stroke=BLUE, width=1.2)
    sx.poly(np.array([bend(q) for q in dense(arrow, True)]), closed=True, fill="#C8D2F5", stroke=BLUE, width=1.2)
    sx.poly(P, stroke=ORANGE, width=1.0, fill=None, dash=[4, 3])
    sx.tex(r"$x$", o[0] + W / 2, o[1] + H / 2 + 22, 14, INK, anchor="center")
    sx.tex(r"$y$", o[0] - 10, o[1] + 5, 14, INK, anchor="right")
    sx.text("the art", o[0] + W / 2, 228, 13, DIM, anchor="center")
    sx.text("bent along the path", 480, 228, 13, DIM, anchor="center")
