import numpy as np
from splinx import draw as sx

# A compound path of two nested squares, the inner one running the same way as the outer one or the opposite
# way, filled by the renderer under each fill rule (path.setFillRule). The numbers are the winding numbers of the
# two regions, computed from the outlines by summing the turning of the direction to each subpath.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
A, B = 56, 26


def sq(cx, cy, h, reverse=False):
    # anticlockwise on the page
    P = np.array([[cx - h, cy - h], [cx - h, cy + h], [cx + h, cy + h], [cx + h, cy - h]], float)
    return P[::-1] if reverse else P


def winding(subs, q):
    w = 0.0
    for P in subs:
        v = (P - q) * (1, -1)  # y up: anticlockwise on the page counts +1
        ang = np.arctan2(v[:, 1], v[:, 0])
        d = np.diff(np.r_[ang, ang[0]])
        w += ((d + np.pi) % (2 * np.pi) - np.pi).sum() / (2 * np.pi)
    return int(round(w))


def arrows(P):
    for a, b in zip(P, np.roll(P, -1, axis=0)):
        m, u = (a + b) / 2, (b - a) / np.linalg.norm(b - a)
        n = np.array([-u[1], u[0]])
        sx.poly([m + 5 * u, m - 4 * u + 4 * n, m - 4 * u - 4 * n], closed=True, fill=INK, stroke=None)


CASES = [(False, "nonZero", "same way", "non-zero"), (True, "nonZero", "opposite ways", "non-zero"),
         (False, "evenOdd", "same way", "even-odd"), (True, "evenOdd", "opposite ways", "even-odd")]

with sx.doc("bg-fill-rings", 640, 215):
    for k, (rev, rule, l1, l2) in enumerate(CASES):
        cx, cy = 80 + 160 * k, 82
        subs = [sq(cx, cy, A), sq(cx, cy, B, rev)]
        h = sx.multi(subs, closed=True, fill="#BFCBF4", stroke=BLUE, width=1.2)
        if rule != "nonZero":
            sx.session().queue("path.setFillRule", rule=rule, ids=[h.id])
        for P in subs:
            arrows(P)
        w_out = winding(subs, np.array([cx - (A + B) / 2, cy]))
        w_in = winding(subs, np.array([cx, cy]))
        sx.tex(f"${w_out}$", cx - (A + B) / 2, cy, 15, INK, anchor="center", valign="middle")
        sx.tex(f"${w_in}$", cx, cy, 15, INK, anchor="center", valign="middle")
        sx.text(l1, cx, 172, 14, DIM, anchor="center")
        sx.text(l2, cx, 194, 14, INK, anchor="center")
