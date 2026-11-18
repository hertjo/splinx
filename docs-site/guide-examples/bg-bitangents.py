import numpy as np
from splinx import draw as sx

# (a) A disc and a turned ellipse with the lines the engine finds touching both (path.commonTangents): two outer
# tangents (blue, both shapes on one side) and two inner ones (orange, between them); dots at the touching points.
# (b) The support functions behind them, computed here in closed form: h(θ) = c·n + ‖Mᵀn‖ for the ellipse (M maps
# the unit circle onto it) and c·n + r for the disc. The outer tangents are the roots of h_A(θ) − h_B(θ), the inner
# ones the roots of h_A(θ) + h_B(θ + π); the dots on the curves are the normals of the lines in (a).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SHAPE = "#E9EBF2"

A = (92.0, 160.0, 34.0)                          # disc: centre, radius
B = (238.0, 144.0, 62.0, 28.0, 32.0)              # ellipse: centre, semi-axes, turn (degrees)


def ellipse_d(cx, cy, rx, ry, deg):
    k = 0.5522847498
    t = np.radians(deg)
    R = np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]])
    q = lambda x, y: R @ np.array([x, y]) + [cx, cy]  # noqa: E731
    pts = [(rx, 0), (0, ry), (-rx, 0), (0, -ry)]
    ctrl = [((rx, k * ry), (k * rx, ry)), ((-k * rx, ry), (-rx, k * ry)), ((-rx, -k * ry), (-k * rx, -ry)),
            ((k * rx, -ry), (rx, -k * ry))]
    s0 = q(*pts[0])
    d = f"M{s0[0]:.9f},{s0[1]:.9f}"
    for i, (c1, c2) in enumerate(ctrl):
        a, b, e = q(*c1), q(*c2), q(*pts[(i + 1) % 4])
        d += f" C{a[0]:.9f},{a[1]:.9f} {b[0]:.9f},{b[1]:.9f} {e[0]:.9f},{e[1]:.9f}"
    return d + " Z"


def h_disc(th):
    n = np.c_[np.cos(th), np.sin(th)]
    return n @ np.array(A[:2]) + A[2]


def h_ellipse(th):
    cx, cy, rx, ry, deg = B
    t = np.radians(deg)
    M = np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]]) @ np.diag([rx, ry])
    n = np.c_[np.cos(th), np.sin(th)]
    return n @ np.array([cx, cy]) + np.hypot(*(n @ M).T)


E = ellipse_d(*B)
lines = sx.common_tangents(lambda: sx.circle(*A), lambda: sx.path_data(E))

with sx.doc("bg-bitangents", 660, 260):
    # (a) the shapes and their four common tangents, run on a little past the touching points
    for t in lines:
        p, q = np.array(t.start), np.array(t.end)
        u = (q - p) / np.hypot(*(q - p))
        col = BLUE if t.kind == "external" else ORANGE
        sx.line(*(p - 18 * u), *(q + 18 * u), stroke=col, width=1.3)
    sx.circle(*A, fill=SHAPE, stroke=INK, width=1.2)
    sx.path_data(E, fill=SHAPE, stroke=INK, width=1.2)
    for t in lines:
        col = BLUE if t.kind == "external" else ORANGE
        for p in (t.start, t.end):
            sx.dot(p[0], p[1], 2.6, col=col)
    # the normal of the upper outer tangent, at its touching point on A
    top = min((t for t in lines if t.kind == "external"), key=lambda t: t.start[1] + t.end[1])
    p, q = np.array(top.start), np.array(top.end)
    n = np.array([q[1] - p[1], p[0] - q[0]]) / np.hypot(*(q - p))
    if n @ (p - np.array(A[:2])) < 0:
        n = -n
    sx.arrow(tuple(p), tuple(p + 26 * n), col=INK, w=1.1, head=5)
    sx.tex(r"$\mathbf{n}$", *(p + 34 * n), 13, INK, anchor="center", valign="middle")
    sx.tex("$A$", A[0], A[1], 14, INK, anchor="center", valign="middle")
    sx.tex("$B$", B[0], B[1], 14, INK, anchor="center", valign="middle")
    sx.text("(a) outer and inner tangents", 150, 250, 13, DIM, anchor="center")

    # (b) the two functions of the normal's angle, with the roots that give the lines in (a)
    x0, x1, y0, ymid = 372.0, 640.0, 30.0, 122.0
    th = np.linspace(0, 2 * np.pi, 721)
    fo = h_disc(th) - h_ellipse(th)
    fi = h_disc(th) + h_ellipse(th + np.pi)
    scale = 88.0 / max(np.abs(fo).max(), np.abs(fi).max())
    X = lambda a: x0 + (x1 - x0) * a / (2 * np.pi)  # noqa: E731
    Y = lambda v: ymid - scale * v  # noqa: E731
    sx.line(x0, ymid, x1, ymid, stroke=DIM, width=0.8)
    for a, lab, an in [(0, "0", "right"), (np.pi, r"\pi", "center"), (2 * np.pi, r"2\pi", "left")]:
        sx.line(X(a), ymid - 3, X(a), ymid + 3, stroke=DIM, width=0.8)
        dx = {"right": -5, "center": 0, "left": 5}[an]
        sx.tex(f"${lab}$", X(a) + dx, ymid - 6 if an != "center" else ymid + 18, 12, DIM, anchor=an)
    sx.poly(np.c_[X(th), Y(fo)], stroke=BLUE, width=1.5)
    sx.poly(np.c_[X(th), Y(fi)], stroke=ORANGE, width=1.5)
    for t in lines:
        p, q = np.array(t.start), np.array(t.end)
        d = q - p
        n = np.array([-d[1], d[0]]) / np.hypot(*d)
        # the normal pointing away from A, so that A's support value is reached on the line
        if n @ (p - np.array(A[:2])) < 0:
            n = -n
        a = np.arctan2(n[1], n[0]) % (2 * np.pi)
        sx.dot(X(a), ymid, 2.8, col=BLUE if t.kind == "external" else ORANGE)
    # a legend under the plot: the outer condition, then the inner one
    for k, (col, lab) in enumerate([(BLUE, r"$h_A(\theta) - h_B(\theta) = 0$: outer"),
                                    (ORANGE, r"$h_A(\theta) + h_B(\theta + \pi) = 0$: inner")]):
        y = 198 + 20 * k
        sx.line(x0 + 30, y - 4, x0 + 52, y - 4, stroke=col, width=1.5)
        sx.tex(lab, x0 + 60, y, 12, col, anchor="left")
    sx.tex(r"$\theta$", x1 + 8, ymid + 18, 13, DIM, anchor="left")
    sx.text("(b) every tangent is a root", (x0 + x1) / 2, 250, 13, DIM, anchor="center")
