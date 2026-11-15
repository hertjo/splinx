import numpy as np
from splinx import draw as sx

# De Casteljau's construction at t = 0.4: three rounds of linear interpolation between the control points
# reach the point B(t) on the curve, and the points met on the way are the control points of the two halves.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
P = np.array([(60.0, 250.0), (140.0, 50.0), (470.0, 40.0), (580.0, 240.0)])
t = 0.4
lerp = lambda a, b: (1 - t) * a + t * b
Q = [lerp(P[i], P[i + 1]) for i in range(3)]
R = [lerp(Q[i], Q[i + 1]) for i in range(2)]
S = lerp(R[0], R[1])


def bez(c, n=80):
    u = np.linspace(0, 1, n)[:, None]
    return (1 - u) ** 3 * c[0] + 3 * (1 - u) ** 2 * u * c[1] + 3 * (1 - u) * u ** 2 * c[2] + u ** 3 * c[3]


with sx.doc("bg-pen-decasteljau", 640, 290):
    sx.poly(P, stroke="#C9CCDA", width=1.0, fill=None, dash=[3, 3])
    sx.poly([Q[0], Q[1], Q[2]], stroke=DIM, width=0.9, fill=None)
    sx.poly([R[0], R[1]], stroke=DIM, width=0.9, fill=None)
    sx.poly(bez([P[0], Q[0], R[0], S]), stroke=BLUE, width=2.2, fill=None)
    sx.poly(bez([S, R[1], Q[2], P[3]]), stroke=ORANGE, width=2.2, fill=None)
    for p in P:
        sx.dot(p[0], p[1], 3.2, INK)
    for p in Q:
        sx.dot(p[0], p[1], 2.8, DIM)
    for p in R:
        sx.dot(p[0], p[1], 2.8, DIM)
    sx.dot(S[0], S[1], 4.2, INK)
    lab = [(P[0], r"$\mathbf{P}_0$", -10, 18, "right"), (P[1], r"$\mathbf{P}_1$", -8, -6, "right"),
           (P[2], r"$\mathbf{P}_2$", 8, -6, "left"), (P[3], r"$\mathbf{P}_3$", 10, 18, "left"),
           (Q[0], r"$\mathbf{Q}_0$", -10, 4, "right"), (Q[1], r"$\mathbf{Q}_1$", 0, -10, "center"),
           (Q[2], r"$\mathbf{Q}_2$", 10, 4, "left"), (R[0], r"$\mathbf{R}_0$", -8, -8, "right"),
           (R[1], r"$\mathbf{R}_1$", 8, -8, "left"), (S, r"$\mathbf{B}(0.4)$", 0, 26, "center")]
    for p, s, dx, dy, an in lab:
        sx.tex(s, p[0] + dx, p[1] + dy, 14, INK, anchor=an)
