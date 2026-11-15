import numpy as np
from splinx import draw as sx

# The same two anchors and handle directions, with three handle lengths: the direction sets where the curve
# leaves, the length how long it keeps that heading before it turns.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
P0, P3 = np.array([70.0, 250.0]), np.array([570.0, 250.0])
d0 = np.array([np.cos(np.radians(-60)), np.sin(np.radians(-60))])
d3 = np.array([np.cos(np.radians(-120)), np.sin(np.radians(-120))])


def bez(c, m=80):
    u = np.linspace(0, 1, m)[:, None]
    return (1 - u) ** 3 * c[0] + 3 * (1 - u) ** 2 * u * c[1] + 3 * (1 - u) * u ** 2 * c[2] + u ** 3 * c[3]


with sx.doc("bg-pen-handle-length", 640, 290):
    for L, col, w, lab in [(60, "#9AA6E8", 1.4, "short"), (130, BLUE, 2.0, "medium"), (220, ORANGE, 1.6, "long")]:
        P1, P2 = P0 + L * d0, P3 + L * d3
        sx.line(P0[0], P0[1], P1[0], P1[1], stroke=col, width=0.9, dash=[3, 3])
        sx.line(P3[0], P3[1], P2[0], P2[1], stroke=col, width=0.9, dash=[3, 3])
        sx.dot(P1[0], P1[1], 2.8, col)
        sx.dot(P2[0], P2[1], 2.8, col)
        sx.poly(bez([P0, P1, P2, P3]), stroke=col, width=w, fill=None)
        top = bez([P0, P1, P2, P3])[40]
        sx.text(lab, 320, top[1] - 8, 13, col, anchor="center")
    sx.dot(P0[0], P0[1], 3.6, INK)
    sx.dot(P3[0], P3[1], 3.6, INK)
    sx.tex(r"$\mathbf{P}_0$", P0[0], P0[1] + 24, 14, INK, anchor="center")
    sx.tex(r"$\mathbf{P}_3$", P3[0], P3[1] + 24, 14, INK, anchor="center")
