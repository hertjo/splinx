import numpy as np
from splinx import draw as sx

# Field lines of an electric dipole, each with arrowheads at equal arc lengths. The lines are traced by stepping
# along the unit field direction; the arrows are attached to each line (Objects on Path), so they turn with it.
W, H = 560, 300
plus, minus = np.array([200.0, 150.0]), np.array([360.0, 150.0])


def field(p):
    e = np.zeros(2)
    for c, q in ((plus, 1.0), (minus, -1.0)):
        r = p - c
        e += q * r / np.linalg.norm(r) ** 3
    return e


def trace(angle, step=1.5):
    p = plus + 9 * np.array([np.cos(angle), np.sin(angle)])
    pts = [p]
    for _ in range(900):
        e = field(p)
        p = p + step * e / np.linalg.norm(e)
        pts.append(p)
        if np.linalg.norm(p - minus) < 9 or not (8 < p[0] < W - 8 and 8 < p[1] < H - 8):
            break
    return np.array(pts)


with sx.doc("drawing-objects-on-path", W, H):
    for a in np.linspace(0, 2 * np.pi, 12, endpoint=False) + np.pi / 12:
        P = trace(a)
        line = sx.polyline(P, stroke="#3B5BDB", width=1.1)
        L = np.sum(np.linalg.norm(np.diff(P, axis=0), axis=1))
        m = max(1, int(round(L / 70)))
        # one arrowhead every L/m points, the first half a gap from the charge
        sx.markers_along(line, positions=[(k + 0.5) / m for k in range(m)], fractions=True, shape="arrow",
                         size=7, color="#3B5BDB")
    for c, sign, col in ((plus, "+", "#E8590C"), (minus, "−", "#16143C")):
        sx.circle(c[0], c[1], 8, fill=col, stroke=None)
        sx.text(sign, c[0], c[1], 12, "#FFFFFF", anchor="center", valign="middle")
