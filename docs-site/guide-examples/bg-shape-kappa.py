import numpy as np
from splinx import draw as sx

# Left: one quarter of a Splinx circle, a cubic whose handles are kappa = 0.5523 radii long, against the true arc.
# Right: how far the cubic's distance from the centre strays from the radius along the quarter, in parts per ten
# thousand: zero at the ends and in the middle, at most about +2.7 in between.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
K = 0.5522847498307936
R = 170
O = np.array([40.0, 215.0])  # the centre, y up drawn as y down
P = np.array([(R, 0), (R, K * R), (K * R, R), (0, R)], float)
to = lambda q: np.c_[O[0] + q[:, 0], O[1] - q[:, 1]]

t = np.linspace(0, 1, 401)[:, None]
B = (1 - t) ** 3 * P[0] + 3 * (1 - t) ** 2 * t * P[1] + 3 * (1 - t) * t ** 2 * P[2] + t ** 3 * P[3]
err = (np.hypot(B[:, 0], B[:, 1]) / R - 1) * 1e4

with sx.doc("bg-shape-kappa", 640, 260):
    a = np.linspace(0, np.pi / 2, 100)
    sx.poly(to(np.c_[R * np.cos(a), R * np.sin(a)]), stroke="#D5D8E5", width=4, fill=None)
    sx.poly(to(B), stroke=BLUE, width=1.6, fill=None)
    Q = to(P)
    sx.line(Q[0][0], Q[0][1], Q[1][0], Q[1][1], stroke=DIM, width=1.0, dash=[3, 3])
    sx.line(Q[3][0], Q[3][1], Q[2][0], Q[2][1], stroke=DIM, width=1.0, dash=[3, 3])
    sx.line(O[0], O[1], Q[0][0], Q[0][1], stroke="#C9CCDA", width=0.8)
    sx.line(O[0], O[1], Q[3][0], Q[3][1], stroke="#C9CCDA", width=0.8)
    for q in Q:
        sx.dot(q[0], q[1], 3.0, INK)
    sx.tex(r"$\kappa r$", Q[0][0] + 8, (Q[0][1] + Q[1][1]) / 2, 14, DIM, anchor="left", valign="middle")
    sx.tex(r"$\kappa r$", (Q[3][0] + Q[2][0]) / 2, Q[3][1] - 10, 14, DIM, anchor="center")
    sx.tex(r"$r$", O[0] + R / 2, O[1] + 18, 14, DIM, anchor="center")
    # the error curve
    x0, y0, w, h = 330, 40, 270, 160
    Y = lambda e: y0 + h - h * (e + 0.5) / 3.5
    sx.line(x0, Y(0), x0 + w, Y(0), stroke=DIM, width=0.9)
    sx.line(x0, y0, x0, y0 + h, stroke=DIM, width=0.9)
    sx.poly(np.c_[x0 + w * t[:, 0], Y(err)], stroke=BLUE, width=1.8, fill=None)
    for e in (0, 1, 2, 3):
        sx.line(x0 - 4, Y(e), x0, Y(e), stroke=DIM, width=0.9)
        sx.text(f"{e}", x0 - 8, Y(e) + 5, 13, DIM, anchor="right")
    for v in (0, 0.5, 1):
        sx.text(f"{v:g}", x0 + w * v, y0 + h + 20, 13, DIM, anchor="center")
    sx.tex(r"$t$", x0 + w + 12, Y(0) + 5, 14, DIM, anchor="left")
    sx.tex(r"$10^4 \left( \lVert \mathbf{B}(t) \rVert / r - 1 \right)$", x0 + w / 2, y0 - 12, 14, INK, anchor="center")
