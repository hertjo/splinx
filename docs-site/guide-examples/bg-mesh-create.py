import numpy as np
from splinx import draw as sx

# Create Gradient Mesh with 4 rows and 4 columns, done as Splinx does it: the outline is split at the
# points nearest the corners of its bounding box (orange), each side resampled at 65 points, and the mesh
# points placed on the Coons surface of the four sides at u = j/4, v = i/4.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SIDE = 65

def resample(poly, m):
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(poly, axis=0).T))]
    s = np.linspace(0, d[-1], m)
    return np.c_[np.interp(s, d, poly[:, 0]), np.interp(s, d, poly[:, 1])]

def coons_of(poly):
    lo, hi = poly.min(0), poly.max(0)
    near = lambda c: int(np.argmin(((poly - c) ** 2).sum(1)))
    tl, tr, br, bl = near(lo), near((hi[0], lo[1])), near(hi), near((lo[0], hi[1]))
    n = len(poly)
    arc = lambda i, j: np.array([poly[(i + k) % n] for k in range(((j - i) % n) + 1)])
    top, right = resample(arc(tl, tr), SIDE), resample(arc(tr, br), SIDE)
    bottom, left = resample(arc(br, bl), SIDE)[::-1], resample(arc(bl, tl), SIDE)[::-1]
    samp = lambda side, u: side[min(int(u * (SIDE - 1)), SIDE - 2)] + (side[min(int(u * (SIDE - 1)), SIDE - 2) + 1] - side[min(int(u * (SIDE - 1)), SIDE - 2)]) * (u * (SIDE - 1) - min(int(u * (SIDE - 1)), SIDE - 2))
    p00, p10, p01, p11 = top[0], top[-1], bottom[0], bottom[-1]
    def S(u, v):
        return ((1 - v) * samp(top, u) + v * samp(bottom, u) + (1 - u) * samp(left, v) + u * samp(right, v)
                - ((1 - u) * (1 - v) * p00 + u * (1 - v) * p10 + (1 - u) * v * p01 + u * v * p11))
    return S, [poly[tl], poly[tr], poly[br], poly[bl]]

def shape_circle(cx, cy, r):
    a = np.linspace(0, 2 * np.pi, 400, endpoint=False)
    return np.c_[cx + r * np.cos(a), cy + r * np.sin(a)]

def shape_drop(cx, cy):
    a = np.linspace(0, 2 * np.pi, 400, endpoint=False)
    return np.c_[cx + 95 * np.cos(a), cy + 52 * np.sin(a) * (1 + 0.5 * np.cos(a))]

with sx.doc("bg-mesh-create", 640, 240):
    for poly, x in [(shape_circle(170, 110, 85), 170), (shape_drop(430, 110), 470)]:
        S, corners = coons_of(poly)
        sx.poly([tuple(p) for p in poly], closed=True, fill="#EEF1FB", stroke=None)
        ts = np.linspace(0, 1, 60)
        for k in range(1, 4):
            g = k / 4
            sx.poly([tuple(S(g, t)) for t in ts], stroke=BLUE, width=1.0)
            sx.poly([tuple(S(t, g)) for t in ts], stroke=BLUE, width=1.0)
        sx.poly([tuple(p) for p in poly], closed=True, fill=None, stroke=INK, width=1.4)
        for c in corners:
            sx.poly([(c[0] + 7 * np.cos(t), c[1] + 7 * np.sin(t)) for t in np.linspace(0, 2 * np.pi, 24, endpoint=False)],
                    closed=True, fill=None, stroke=ORANGE, width=2.0)
        for i in range(5):
            for j in range(5):
                p = S(j / 4, i / 4)
                sx.rect(p[0] - 2.5, p[1] - 2.5, 5, 5, fill="#FFFFFF", stroke=INK, width=0.9)
        lo, hi = poly.min(0), poly.max(0)
        sx.rect(lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1], fill=None, stroke=DIM, width=0.7, dash=[3, 3])
    sx.text("a circle", 170, 228, 13, DIM, anchor="center")
    sx.text("a teardrop", 470, 228, 13, DIM, anchor="center")
