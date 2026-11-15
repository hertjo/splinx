import numpy as np
from splinx import draw as sx

# A square grid in a plane, its image under an affine map (parallels stay parallel) and under a homography
# (one family of parallels meets at a vanishing point, and equal steps shrink with distance).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
N = 4

def homography(src, dst):
    A = []
    for (x, y), (u, v) in zip(src, dst):
        A.append([x, y, 1, 0, 0, 0, -u * x, -u * y, -u])
        A.append([0, 0, 0, x, y, 1, -v * x, -v * y, -v])
    return np.linalg.svd(np.array(A, float))[2][-1].reshape(3, 3)

def apply(H, p):
    u, v, w = H @ np.array([p[0], p[1], 1.0])
    return (u / w, v / w)

def grid(H, **look):
    for k in range(N + 1):
        t = k / N
        sx.line(apply(H, (t, 0)), apply(H, (t, 1)), **look)
        sx.line(apply(H, (0, t)), apply(H, (1, t)), **look)

unit = [(0, 0), (1, 0), (1, 1), (0, 1)]
with sx.doc("bg-projective-grid", 680, 250):
    G = homography(unit, [(30, 90), (150, 90), (150, 210), (30, 210)])
    sx.poly([apply(G, p) for p in unit], closed=True, fill="#EEF1FB", stroke=None)
    grid(G, stroke=BLUE, width=1.0)
    sx.text("the plane", 90, 236, 13, DIM, anchor="center")

    A = homography(unit, [(270, 96), (380, 70), (406, 182), (296, 208)])
    sx.poly([apply(A, p) for p in unit], closed=True, fill="#EEF1FB", stroke=None)
    grid(A, stroke=BLUE, width=1.0)
    sx.text("affine", 340, 236, 13, DIM, anchor="center")

    # trapezoid whose two sides meet at a vanishing point above
    vp = (570, 26)
    bl, br = (480, 214), (660, 214)
    f = 0.62
    tl = (bl[0] + f * (vp[0] - bl[0]), bl[1] + f * (vp[1] - bl[1]))
    tr = (br[0] + f * (vp[0] - br[0]), br[1] + f * (vp[1] - br[1]))
    P = homography(unit, [tl, tr, br, bl])
    for k in range(N + 1):
        a = apply(P, (k / N, 0))
        sx.line(a, vp, stroke=DIM, width=0.8, dash=[2, 3])
    sx.poly([apply(P, p) for p in unit], closed=True, fill="#EEF1FB", stroke=None)
    grid(P, stroke=BLUE, width=1.0)
    sx.dot(vp[0], vp[1], 3.0, col=ORANGE)
    sx.text("vanishing point", vp[0] + 10, vp[1] + 4, 13, ORANGE, valign="middle")
    sx.text("projective", 570, 236, 13, DIM, anchor="center")
    sx.arrow((176, 150), (236, 150), col=INK, w=1.0)
    sx.tex("$A$", 206, 138, 14, INK, anchor="center")
    sx.arrow((428, 150), (476, 150), col=INK, w=1.0)
    sx.tex("$H$", 452, 138, 14, INK, anchor="center")
