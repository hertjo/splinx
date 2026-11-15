import numpy as np
from splinx import draw as sx

# The Coons patch of four curved sides, built as Splinx builds it. Left: blending top and bottom alone
# gives straight lines between them, which miss the curved left and right sides. Middle: left and right
# alone miss the top and bottom. Right: their sum less the bilinear blend of the corners matches all four.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def cubic(p0, p1, p2, p3):
    P = [np.array(p, float) for p in (p0, p1, p2, p3)]
    return lambda t: (1 - t) ** 3 * P[0] + 3 * (1 - t) ** 2 * t * P[1] + 3 * (1 - t) * t ** 2 * P[2] + t ** 3 * P[3]

C00, C10, C01, C11 = (0, 0), (160, 10), (10, 150), (170, 140)
T = cubic(C00, (50, -30), (110, 40), C10)
Bm = cubic(C01, (60, 120), (120, 190), C11)
L = cubic(C00, (-25, 50), (35, 100), C01)
R = cubic(C10, (195, 50), (150, 100), C11)
P = {k: np.array(v, float) for k, v in dict(p00=C00, p10=C10, p01=C01, p11=C11).items()}

def ruled_tb(u, v):
    return (1 - v) * T(u) + v * Bm(u)

def ruled_lr(u, v):
    return (1 - u) * L(v) + u * R(v)

def coons(u, v):
    bil = (1 - u) * (1 - v) * P["p00"] + u * (1 - v) * P["p10"] + (1 - u) * v * P["p01"] + u * v * P["p11"]
    return ruled_tb(u, v) + ruled_lr(u, v) - bil

ts = np.linspace(0, 1, 41)
with sx.doc("bg-mesh-coons", 680, 260):
    for k, (S, label, col) in enumerate([(ruled_tb, "top and bottom blended", BLUE),
                                         (ruled_lr, "left and right blended", ORANGE),
                                         (coons, "sum less the corners", INK)]):
        o = np.array([40 + k * 220, 45])
        for g in np.linspace(0, 1, 7):
            sx.poly([tuple(S(g, t) + o) for t in ts], stroke=col, width=0.7, opacity=60)
            sx.poly([tuple(S(t, g) + o) for t in ts], stroke=col, width=0.7, opacity=60)
        for side in (T, Bm, L, R):
            sx.poly([tuple(side(t) + o) for t in ts], stroke=INK, width=1.6)
        sx.text(label, o[0] + 85, 238, 13, DIM, anchor="center")
