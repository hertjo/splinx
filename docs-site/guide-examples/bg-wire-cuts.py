import numpy as np
from splinx import draw as sx

# One step of the hidden-line search, with the engine's rules, on a square face (blue) and one edge. The edge is cut
# where it crosses the face's outline on the page (orange rings) and where it passes through the face's plane in space
# (orange disc, from n . p = c along the edge). Between two cuts nothing changes, so one test point per piece (small
# open dots) decides it: hidden when it lies inside the face on the page and the face's plane is nearer the eye there.
# (a) An edge behind the face: seen, hidden, seen. (b) An edge that pierces it: hidden until it comes through.
INK, DIM, BLUE, ORANGE, PAPER = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#EEF1FB"


def rot(x, y, z):
    x, y, z = np.radians([x, y, z])
    rx = np.array([[1, 0, 0], [0, np.cos(x), -np.sin(x)], [0, np.sin(x), np.cos(x)]])
    ry = np.array([[np.cos(y), 0, np.sin(y)], [0, 1, 0], [-np.sin(y), 0, np.cos(y)]])
    rz = np.array([[np.cos(z), -np.sin(z), 0], [np.sin(z), np.cos(z), 0], [0, 0, 1]])
    return rz @ ry @ rx


R = rot(-22, 30, 0)
S = 64.0
FACE = np.array([[-S, -S, 0], [S, -S, 0], [S, S, 0], [-S, S, 0]]) @ R.T     # view space
N = R @ np.array([0, 0, 1.0])
C0 = N @ FACE[0]


def crossing(p, d, a, b):
    e = b - a
    den = d[0] * e[1] - d[1] * e[0]
    if abs(den) < 1e-12:
        return None
    w = a - p
    u = (w[0] * e[1] - w[1] * e[0]) / den
    s = (w[0] * d[1] - w[1] * d[0]) / den
    return u if 0 <= s <= 1 and 0 < u < 1 else None


def inside(p, poly):
    c = False
    for k in range(len(poly)):
        a, b = poly[k], poly[k - 1]
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]:
            c = not c
    return c


def panel(cx, cy, a3, b3, label):
    a, b = a3 @ R.T, b3 @ R.T
    off = np.array([cx, cy])
    page = FACE[:, :2] + off
    sx.poly(page, closed=True, fill=PAPER, stroke=BLUE, width=1.2)
    pa, pb = a[:2] + off, b[:2] + off
    d = pb - pa
    outline = sorted(u for k in range(4) if (u := crossing(pa, d, page[k], page[(k + 1) % 4])) is not None)
    fa, fb = N @ a - C0, N @ b - C0
    plane = [fa / (fa - fb)] if (fa < 0) != (fb < 0) else []     # parallel projection: t = u
    cuts = sorted([0.0, 1.0] + outline + plane)
    last = None
    for u0, u1 in zip(cuts, cuts[1:]):
        um = (u0 + u1) / 2
        z = a[2] + um * (b[2] - a[2])
        p = pa + um * d
        zf = (C0 - N[0] * (p[0] - cx) - N[1] * (p[1] - cy)) / N[2]
        hid = inside(p, page) and zf > z + 1e-9
        q0, q1 = pa + u0 * d, pa + u1 * d
        sx.line(*q0, *q1, stroke=DIM if hid else INK, width=1.0 if hid else 1.8, dash=[3.4, 2.6] if hid else None)
        sx.circle(*p, 2.3, fill="#FFFFFF", stroke=DIM, width=0.9)  # lint-ok: the test point sits on its piece
        if hid != last and (u1 - u0) * np.hypot(*d) > 40:
            sx.text("hidden" if hid else "seen", p[0], p[1] - 12, 12, DIM if hid else INK, anchor="center")
        last = hid
    for u in outline:
        sx.circle(*(pa + u * d), 4.2, fill=None, stroke=ORANGE, width=1.6)  # lint-ok: the cut is on the edge
    for u in plane:
        sx.circle(*(pa + u * d), 3.4, fill=ORANGE, stroke=None)  # lint-ok: the cut is on the edge
    sx.text(label, cx, 222, 13, DIM, anchor="center")


with sx.doc("bg-wire-cuts", 640, 236):
    # behind: the edge runs under the face, 40 points back
    panel(160, 112, np.array([-118.0, 10, -40]), np.array([120.0, -30, -40]), "(a) an edge behind the face")
    # through: from 50 behind to 50 in front, crossing the plane inside the face
    panel(480, 112, np.array([-120.0, 30, -50]), np.array([110.0, -20, 50]), "(b) an edge through the face")
