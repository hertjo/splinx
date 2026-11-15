import numpy as np
from splinx import draw as sx

# A 2 x 2 gradient mesh drawn as Splinx draws it: each patch cut into 16 x 16 small quadrilaterals by its
# Coons surface, each filled with the bilinear mix of its patch's corner colours at its centre. Right, the
# middle point moved: its orange travels with it and the mesh lines carry the colour's contours.
INK, DIM = "#16143C", "#6B6F86"
BLUE, ORANGE, CREAM = np.array([59, 91, 219]), np.array([232, 89, 12]), np.array([253, 240, 231])
N = 16

def grid(mid):
    pts = np.array([[(c * 100.0, r * 80.0) for c in range(3)] for r in range(3)])
    pts[1, 1] = mid
    cols = np.array([[BLUE, CREAM, BLUE], [CREAM, ORANGE, CREAM], [BLUE, CREAM, BLUE]], float)
    return pts, cols

def handles(pts):
    """Handles from the straight grid's tangents (a third of the way to the neighbour), as a new mesh has."""
    hu = np.zeros_like(pts); hv = np.zeros_like(pts)
    hu[:, :] = (100 / 3, 0); hv[:, :] = (0, 80 / 3)
    return hu, hv

def edge(a, b):
    return lambda t: (1 - t) ** 3 * a[0] + 3 * (1 - t) ** 2 * t * a[1] + 3 * (1 - t) * t ** 2 * b[1] + t ** 3 * b[0]

def patch(pts, hu, hv, r, c):
    top = edge((pts[r, c], pts[r, c] + hu[r, c]), (pts[r, c + 1], pts[r, c + 1] - hu[r, c + 1]))
    bot = edge((pts[r + 1, c], pts[r + 1, c] + hu[r + 1, c]), (pts[r + 1, c + 1], pts[r + 1, c + 1] - hu[r + 1, c + 1]))
    lef = edge((pts[r, c], pts[r, c] + hv[r, c]), (pts[r + 1, c], pts[r + 1, c] - hv[r + 1, c]))
    rig = edge((pts[r, c + 1], pts[r, c + 1] + hv[r, c + 1]), (pts[r + 1, c + 1], pts[r + 1, c + 1] - hv[r + 1, c + 1]))
    p00, p10, p01, p11 = pts[r, c], pts[r, c + 1], pts[r + 1, c], pts[r + 1, c + 1]
    def S(u, v):
        return ((1 - v) * top(u) + v * bot(u) + (1 - u) * lef(v) + u * rig(v)
                - ((1 - u) * (1 - v) * p00 + u * (1 - v) * p10 + (1 - u) * v * p01 + u * v * p11))
    return S, (top, bot, lef, rig)

def hexc(c):
    return "#%02X%02X%02X" % tuple(int(round(x)) for x in np.clip(c, 0, 255))

def draw(o, mid):
    pts, cols = grid(np.array(mid, float))
    hu, hv = handles(pts)
    for r in range(2):
        for c in range(2):
            S, sides = patch(pts, hu, hv, r, c)
            g = np.array([[S(i / N, j / N) for i in range(N + 1)] for j in range(N + 1)])
            q = [cols[r, c], cols[r, c + 1], cols[r + 1, c], cols[r + 1, c + 1]]
            for j in range(N):
                for i in range(N):
                    u, v = (i + 0.5) / N, (j + 0.5) / N
                    col = (1 - u) * (1 - v) * q[0] + u * (1 - v) * q[1] + (1 - u) * v * q[2] + u * v * q[3]
                    quad = [g[j, i], g[j, i + 1], g[j + 1, i + 1], g[j + 1, i]]
                    sx.poly([tuple(p + o) for p in quad], closed=True, fill=hexc(col), stroke=hexc(col), width=0.4)
            ts = np.linspace(0, 1, 30)
            for side in sides:
                sx.poly([tuple(side(t) + o) for t in ts], stroke=INK, width=0.8, opacity=55)
    for row in pts:
        for p in row:
            sx.rect(p[0] + o[0] - 3, p[1] + o[1] - 3, 6, 6, fill="#FFFFFF", stroke=INK, width=1.0)

with sx.doc("bg-mesh-colour", 640, 230):
    draw(np.array([60.0, 20.0]), (100, 80))
    sx.text("points on a regular grid", 160, 214, 13, DIM, anchor="center")
    draw(np.array([380.0, 20.0]), (140, 50))
    sx.text("the middle point moved", 480, 214, 13, DIM, anchor="center")
