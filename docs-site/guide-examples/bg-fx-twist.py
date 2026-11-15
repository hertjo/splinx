import numpy as np
from splinx import draw as sx

# A square grid drawn as one compound path, left as it is and right with the live Twist effect at 120 degrees
# (distort.twist): each point turns about the centre of the bounds by 120 (1 - r/R) degrees, R half the
# diagonal. The dashed circle has radius R; the corners lie on it and stay put, the centre turns the full angle.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
S, N = 150, 8


def grid(cx, cy):
    out = []
    for i in range(N + 1):
        u = -S / 2 + S * i / N
        out.append(np.array([[cx + u, cy - S / 2], [cx + u, cy + S / 2]]))
        out.append(np.array([[cx - S / 2, cy + u], [cx + S / 2, cy + u]]))
    return out


with sx.doc("bg-fx-twist", 640, 270):
    R = S / np.sqrt(2)
    for cx, fx in [(160, None), (480, [("distort.twist", {"angle": 120})])]:
        cy = 122
        a = np.linspace(0, 2 * np.pi, 160)
        sx.poly(np.c_[cx + R * np.cos(a), cy + R * np.sin(a)], closed=True, fill=None, stroke=DIM, width=0.8, dash=[3, 3])
        sx.multi(grid(cx, cy), stroke=BLUE, width=1.1, **({"effects": fx} if fx else {}))
        sx.dot(cx, cy, 2.8, col=ORANGE)
    sx.text("before", 160, 258, 14, DIM, anchor="center")
    sx.tex(r"$\theta = 120^\circ$", 480, 258, 15, INK, anchor="center")
