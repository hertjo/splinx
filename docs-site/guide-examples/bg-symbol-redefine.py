import numpy as np
from splinx import draw as sx

# A symbol's art stored in the square from -10 to 10 (left), three instances of it, each the stored art under its
# own matrix M (middle), and the same instances after the symbol is redefined with wider, flatter art (right):
# every M is multiplied on the right by S(w'/w, h'/h), as brushsym.rs does, so each instance keeps its centre and
# its turn and takes the new art's proportions.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"


def norm(P):
    lo, hi = P.min(0), P.max(0)
    return (P - (lo + hi) / 2) * (20 / (hi - lo)), tuple(hi - lo)


house, (w, h) = norm(np.array([(0, 40), (0, 16), (20, 0), (40, 16), (40, 40)], float))
flag, (w2, h2) = norm(np.array([(0, 26), (0, 0), (64, 0), (52, 13), (64, 26)], float))


def M(c, deg, k, size):
    t = np.radians(deg)
    R = np.array([[np.cos(t), np.sin(t)], [-np.sin(t), np.cos(t)]])  # counter-clockwise on screen, y down
    S = np.diag([size[0] / 20 * k, size[1] / 20 * k])
    return lambda P: P @ (R @ S).T + c


inst = [((262, 70), 0, 1.0), ((350, 110), 30, 1.3), ((265, 170), -15, 0.8)]
with sx.doc("bg-symbol-redefine", 640, 240):
    o = np.array([70.0, 110.0])
    sq = np.array([(-10, -10), (10, -10), (10, 10), (-10, 10)], float) * 3 + o
    sx.poly(sq, closed=True, fill=None, stroke="#C9CCDA", width=0.8, dash=[3, 2])
    sx.poly(house * 3 + o, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.3)
    sx.text("stored art", o[0], 225, 13, DIM, anchor="center")
    sx.tex(r"$[-10, 10]^2$", o[0], 160, 13, DIM, anchor="center")
    for c, deg, k in inst:
        f = M(np.array(c, float), deg, k, (w, h))
        sx.poly(f(house), closed=True, fill="#EEF1FB", stroke=BLUE, width=1.3)
        sx.dot(c[0], c[1], 2.2, INK)
    sx.text("instances", 300, 225, 13, DIM, anchor="center")
    for c, deg, k in inst:
        c2 = np.array(c, float) + (230, 0)
        f = M(c2, deg, k, (w, h))
        sx.poly(f(house), closed=True, fill=None, stroke="#C9CCDA", width=1.0, dash=[3, 2])
        g = M(c2, deg, k, (w, h))
        fix = np.array([w2 / w, h2 / h])
        sx.poly(g(flag * fix), closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.3)
        sx.dot(c2[0], c2[1], 2.2, INK)
    sx.text("after redefining", 530, 225, 13, DIM, anchor="center")
