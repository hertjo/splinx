import numpy as np
from splinx import draw as sx

# A five-pointed star drawn as one path of five straight edges, which crosses itself. The winding number of each
# region (computed here by summing the angle the outline turns round a point inside it) is 1 in the tips and 2 in
# the middle: the non-zero rule fills both, the even-odd rule leaves the middle empty.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R = 82


def star(cx, cy):
    a = -np.pi / 2 + np.arange(5) * 4 * np.pi / 5
    return np.c_[cx + R * np.cos(a), cy + R * np.sin(a)]


def winding(P, q):
    v = P - q
    ang = np.arctan2(v[:, 1], v[:, 0])
    d = np.diff(np.r_[ang, ang[0]])
    d = (d + np.pi) % (2 * np.pi) - np.pi
    return int(round(d.sum() / (2 * np.pi)))


def inner(cx, cy):
    # the inner pentagon: where the edges cross
    r = R * np.cos(2 * np.pi / 5) / np.cos(np.pi / 5)
    a = np.pi / 2 + np.arange(5) * 2 * np.pi / 5
    return np.c_[cx + r * np.cos(a), cy + r * np.sin(a)]


def outer(cx, cy):
    r = R * np.cos(2 * np.pi / 5) / np.cos(np.pi / 5)
    pts = []
    for k in range(5):
        a = -np.pi / 2 + k * 2 * np.pi / 5
        pts.append((cx + R * np.cos(a), cy + R * np.sin(a)))
        b = a + np.pi / 5
        pts.append((cx + r * np.cos(b), cy + r * np.sin(b)))
    return np.array(pts)


with sx.doc("bg-boolean-winding", 640, 226):
    cols = [110, 320, 530]
    cy = 112
    # left: the path, its direction and the winding numbers
    P = star(cols[0], cy)
    sx.poly(P, closed=True, fill=None, stroke=INK, width=1.4)
    for i in range(5):
        a, b = P[i], P[(i + 1) % 5]
        m = a + 0.2 * (b - a)
        sx.arrow(m - 0.06 * (b - a), m + 0.06 * (b - a), col=BLUE, w=1.2, head=6)
    w_mid = winding(P, np.array([cols[0], cy]))
    sx.tex(f"${w_mid}$", cols[0], cy, 14, ORANGE, anchor="center", valign="middle")
    for k in range(5):
        a = -np.pi / 2 + k * 2 * np.pi / 5
        q = np.array([cols[0] + 0.62 * R * np.cos(a), cy + 0.62 * R * np.sin(a)])
        sx.tex(f"${winding(P, q)}$", q[0], q[1], 13, ORANGE, anchor="center", valign="middle")
    sx.text("winding numbers", cols[0], 212, 13, DIM, anchor="center")
    # middle: non-zero
    sx.poly(outer(cols[1], cy), closed=True, fill="#C8D2F5", stroke=None)
    sx.poly(star(cols[1], cy), closed=True, fill=None, stroke=BLUE, width=1.2)
    sx.text("non-zero: w ≠ 0", cols[1], 212, 13, DIM, anchor="center")
    # right: even-odd
    sx.poly(outer(cols[2], cy), closed=True, fill="#C8D2F5", stroke=None)
    sx.poly(inner(cols[2], cy), closed=True, fill="#FFFFFF", stroke=None)
    sx.poly(star(cols[2], cy), closed=True, fill=None, stroke=BLUE, width=1.2)
    sx.text("even-odd: w odd", cols[2], 212, 13, DIM, anchor="center")
