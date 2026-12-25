import numpy as np
from splinx import draw as sx

# (a) The barycentric weights of a point in a triangle as areas. (b) The same surface point at three rotations of a torus:
# its triangle's corners turn with the solid, its weights stay, and the region is centred on its projection.
INK, DIM, BLUE, SKY, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#1EAAF3", "#E8590C"

with sx.doc("bg-detail-anchor", 690, 270):
    a, b, d = np.array([40.0, 196]), np.array([196.0, 214]), np.array([116.0, 44])
    w = np.array([0.24, 0.34, 0.42])
    p = w[0] * a + w[1] * b + w[2] * d
    for q, r, col, op in ((b, d, SKY, 0.30), (a, d, BLUE, 0.30), (a, b, ORANGE, 0.26)):
        sx.poly(np.array([p, q, r]), closed=True, fill=col, stroke=None, opacity=op)
    sx.poly(np.array([a, b, d]), closed=True, stroke=INK, width=1.4, fill=None)
    for q in (a, b, d):
        sx.line(*p, *q, stroke=INK, width=0.7)
        sx.circle(*q, 2.6, fill=INK, stroke=None)
    sx.circle(*p, 4.0, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    for s, q in ((r"$\mathbf{a}$", a + [-11, 12]), (r"$\mathbf{b}$", b + [11, 12]), (r"$\mathbf{d}$", d + [0, -8])):
        sx.tex(s, *q, 15, INK, anchor="center")
    for s, q in (("$u$", (p + b + d) / 3), ("$v$", (p + a + d) / 3), ("$w$", (p + a + b) / 3)):
        sx.tex(s, q[0], q[1] + 5, 15, INK, anchor="center")
    sx.text("(a) weights", 118, 256, 13, DIM, anchor="center")

    for k, turn in enumerate((-24, 0, 24)):
        x = 300 + 145 * k
        torus = sx.revolve(sx.circle(x, 120, 17, fill="#A9D8F5"), offset=22, turn=(-52, 0, 0), segments=36,
                           lights="soft", ambient=62)
        torus.detail(at=(x + 8, 134), rect=(x - 26, 186, 52, 52), zoom=2.6, shape="circle", stroke=BLUE, width=1.2, edge_color=INK,
                     edge_width=0.5, label=False, halo=False)
        torus.turn(-52, turn, 0)                  # pinned at 0 degrees, then turned
    sx.text("(b) one patch, three rotations", 470, 256, 13, DIM, anchor="center")
