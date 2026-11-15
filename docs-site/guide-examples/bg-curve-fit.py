import math
import numpy as np
from splinx import draw as sx

# Freehand samples q_i and the cubic Bézier fitted to them: the end points and end tangent directions are fixed,
# the two handle lengths minimise the sum of squared distances (the short orange segments).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(7)

def bez(P, t):
    t = np.asarray(t)[:, None]
    s = 1 - t
    return s ** 3 * P[0] + 3 * s * s * t * P[1] + 3 * s * t * t * P[2] + t ** 3 * P[3]

# samples along a gentle S stroke, with hand jitter
true = np.array([(60, 190), (170, 40), (420, 230), (580, 70)], float)
u = np.linspace(0, 1, 19)
q = bez(true, u) + rng.normal(0, 3.5, (19, 2))
q[0], q[-1] = bez(true, [0])[0], bez(true, [1])[0]

# fit: ends and tangent directions fixed, handle lengths by least squares, then Newton steps on t_i
p0, p3 = q[0], q[-1]
# end tangent directions from the first and last few samples
t0 = (q[3] - q[0]) / np.linalg.norm(q[3] - q[0])
t3 = (q[-4] - q[-1]) / np.linalg.norm(q[-4] - q[-1])
d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
t = d / d[-1]
for _ in range(4):
    s = 1 - t
    b0, b1, b2, b3 = s ** 3, 3 * s * s * t, 3 * s * t * t, t ** 3
    A1, A2 = b1[:, None] * t0, b2[:, None] * t3
    rhs = q - (b0 + b1)[:, None] * p0 - (b2 + b3)[:, None] * p3
    M = np.array([[np.sum(A1 * A1), np.sum(A1 * A2)], [np.sum(A1 * A2), np.sum(A2 * A2)]])
    v = np.array([np.sum(A1 * rhs), np.sum(A2 * rhs)])
    a1, a2 = np.linalg.solve(M, v)
    P = np.array([p0, p0 + a1 * t0, p3 + a2 * t3, p3])
    # one Newton step per sample towards the closest point
    s = 1 - t
    B = bez(P, t)
    d1 = 3 * (s ** 2)[:, None] * (P[1] - P[0]) + 6 * (s * t)[:, None] * (P[2] - P[1]) + 3 * (t ** 2)[:, None] * (P[3] - P[2])
    d2 = 6 * s[:, None] * (P[2] - 2 * P[1] + P[0]) + 6 * t[:, None] * (P[3] - 2 * P[2] + P[1])
    num = np.sum((B - q) * d1, axis=1)
    den = np.sum(d1 * d1, axis=1) + np.sum((B - q) * d2, axis=1)
    t = np.clip(t - num / den, 0, 1)

with sx.doc("bg-curve-fit", 640, 240):
    sx.line(P[0], P[1], stroke=DIM, width=1.0, dash=[3, 2])
    sx.line(P[3], P[2], stroke=DIM, width=1.0, dash=[3, 2])
    sx.poly(bez(P, np.linspace(0, 1, 160)), stroke=BLUE, width=1.6)
    B = bez(P, t)
    for qi, bi in zip(q[1:-1], B[1:-1]):
        sx.line(qi, bi, stroke=ORANGE, width=1.4)
    sx.dots(q, 2.6, col=INK)
    for p in (P[1], P[2]):
        sx.dot(p[0], p[1], 3.0, col=ORANGE)
    sx.tex(r"$\mathbf{P}_0$", P[0][0] - 10, P[0][1] + 6, 14, INK, anchor="right", valign="middle")
    sx.tex(r"$\mathbf{P}_3$", P[3][0] + 10, P[3][1], 14, INK, valign="middle")
    sx.tex(r"$\mathbf{P}_1$", P[1][0] + 10, P[1][1] - 8, 14, INK, valign="middle")
    sx.tex(r"$\mathbf{P}_2$", P[2][0] - 10, P[2][1] + 4, 14, INK, anchor="right", valign="middle")
    k = 11
    sx.tex(r"$\mathbf{q}_i$", q[k][0], q[k][1] + 10, 14, INK, anchor="center", valign="top")
