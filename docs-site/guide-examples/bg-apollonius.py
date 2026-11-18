import numpy as np
from splinx import draw as sx

# (a) Three discs and the eight circles that touch all three, solved by the engine (path.tangentCircle) on the
# drawn Bézier circles: the smallest touches all three from outside, the largest holds all three. (b) The same
# construction on a disc, an ellipse and a tilted square, which no formula covers: the engine's search finds them.
# Dots mark each touching point, computed here as the point of each outline at distance r from the circle's centre.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SHAPE, FAINT = "#E9EBF2", "#A9ADC0"

DISCS = [(152.0, 150.0, 19.0), (252.0, 142.0, 25.0), (200.0, 216.0, 12.0)]


def outline_disc(x, y, r, n=720):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    return np.c_[x + r * np.cos(a), y + r * np.sin(a)]


def touch(P, c, r):
    """The point of the sampled outline P whose distance from c is nearest r (where the circle touches it)."""
    d = np.hypot(*(P - c).T)
    return P[np.argmin(np.abs(d - r))]


def ellipse_d(cx, cy, rx, ry, deg):
    """Path data of an ellipse turned `deg` degrees: four cubic quarter arcs."""
    k = 0.5522847498
    t = np.radians(deg)
    R = np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]])
    q = lambda x, y: R @ np.array([x, y]) + [cx, cy]  # noqa: E731
    pts = [(rx, 0), (0, ry), (-rx, 0), (0, -ry)]
    ctrl = [((rx, k * ry), (k * rx, ry)), ((-k * rx, ry), (-rx, k * ry)), ((-rx, -k * ry), (-k * rx, -ry)),
            ((k * rx, -ry), (rx, -k * ry))]
    segs = [(q(*c1), q(*c2), q(*pts[(i + 1) % 4])) for i, (c1, c2) in enumerate(ctrl)]
    s0 = q(*pts[0])
    d = f"M{s0[0]:.4f},{s0[1]:.4f} " + " ".join(f"C{a[0]:.4f},{a[1]:.4f} {b[0]:.4f},{b[1]:.4f} {e[0]:.4f},{e[1]:.4f}" for a, b, e in segs)
    return d + " Z"


def ellipse_pts(cx, cy, rx, ry, deg, n=1440):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    t = np.radians(deg)
    x, y = rx * np.cos(a), ry * np.sin(a)
    return np.c_[cx + x * np.cos(t) - y * np.sin(t), cy + x * np.sin(t) + y * np.cos(t)]


def square_pts(cx, cy, h, deg):
    t = np.radians(deg)
    c = np.array([[-h, -h], [h, -h], [h, h], [-h, h]])
    R = np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]])
    return c @ R.T + [cx, cy]


def dense(poly, n=400):
    out = []
    for i in range(len(poly)):
        a, b = poly[i], poly[(i + 1) % len(poly)]
        out.append(a + np.linspace(0, 1, n, endpoint=False)[:, None] * (b - a))
    return np.vstack(out)


with sx.doc("bg-apollonius", 660, 320):
    # (a) three discs and their eight Apollonius circles
    disc_fns = [(lambda x=x, y=y, r=r: sx.circle(x, y, r)) for x, y, r in DISCS]
    found = sx.tangent_circles(*disc_fns)
    found.sort(key=lambda c: c[2])
    for i, (x, y, r) in enumerate(found):
        first, last = i == 0, i == len(found) - 1
        col = ORANGE if first else BLUE if last else FAINT
        sx.circle(x, y, r, fill=None, stroke=col, width=1.5 if (first or last) else 0.8)
    for x, y, r in DISCS:
        sx.circle(x, y, r, fill=SHAPE, stroke=INK, width=1.2)
    for i in (0, len(found) - 1):
        x, y, r = found[i]
        for dx, dy, dr in DISCS:
            p = touch(outline_disc(dx, dy, dr), np.array([x, y]), r)
            sx.dot(p[0], p[1], 2.4, col=ORANGE if i == 0 else BLUE)
    sx.text("(a) three discs: eight circles", 178, 310, 13, DIM, anchor="center")

    # (b) a disc, a turned ellipse and a tilted square
    disc = (430.0, 182.0, 18.0)
    ell = (538.0, 178.0, 34.0, 15.0, 28.0)
    sq = (484.0, 246.0, 15.0, 17.0)
    E = ellipse_d(*ell)
    S = square_pts(*sq)
    shapes = [lambda: sx.circle(*disc), lambda: sx.path_data(E), lambda: sx.poly(S, closed=True)]
    found = sx.tangent_circles(*shapes)
    found.sort(key=lambda c: c[2])
    outlines = [outline_disc(*disc), ellipse_pts(*ell), dense(S)]
    for i, (x, y, r) in enumerate(found):
        first, last = i == 0, i == len(found) - 1
        col = ORANGE if first else BLUE if last else FAINT
        sx.circle(x, y, r, fill=None, stroke=col, width=1.5 if (first or last) else 0.8)
    sx.circle(*disc, fill=SHAPE, stroke=INK, width=1.2)
    sx.path_data(E, fill=SHAPE, stroke=INK, width=1.2)
    sx.poly(S, closed=True, fill=SHAPE, stroke=INK, width=1.2)
    for i in (0, len(found) - 1):
        x, y, r = found[i]
        for P in outlines:
            p = touch(P, np.array([x, y]), r)
            sx.dot(p[0], p[1], 2.4, col=ORANGE if i == 0 else BLUE)
    words = {6: "six", 7: "seven", 8: "eight", 9: "nine", 10: "ten"}
    sx.text(f"(b) a disc, an ellipse, a square: {words.get(len(found), len(found))} circles", 498, 310, 13, DIM, anchor="center")
