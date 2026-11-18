import numpy as np
from splinx import draw as sx

# Monge's theorem: for three circles, the two outer common tangents of each pair meet in a point, and the three
# meeting points lie on one line. Every line here comes from the Common Tangents tool (sx.common_tangents); the
# meeting points are where its lines cross, and the dashed stretches run the tangents on to them.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SHAPE = "#E9EBF2"
CIRCLES = {"A": (455.0, 141.0, 79.0), "B": (273.0, 163.0, 43.0), "C": (349.0, 222.0, 25.0)}


def disc(name):
    x, y, r = CIRCLES[name]
    return lambda: sx.circle(x, y, r)


def meet(t1, t2):
    """Where the lines through two tangents cross."""
    p, q = np.array(t1.start), np.array(t2.start)
    d, e = np.array(t1.end) - p, np.array(t2.end) - q
    cross = lambda a, b: a[0] * b[1] - a[1] * b[0]  # noqa: E731
    s = cross(q - p, e) / cross(d, e)
    return p + s * d


with sx.doc("drawing-monge", 660, 400):
    for name, (x, y, r) in CIRCLES.items():
        sx.circle(x, y, r, fill=SHAPE, stroke=INK, width=1.3)
    points, touches = {}, []
    for a, b in [("A", "B"), ("A", "C"), ("B", "C")]:
        outer = sx.common_tangents(disc(a), disc(b), kind="external")
        x = meet(*outer)
        points[a + b] = x
        for t in outer:
            near = min((t.start, t.end), key=lambda p: np.hypot(*(np.array(p) - x)))
            sx.line(t.start, t.end, stroke=BLUE, width=1.2)                      # the tangent itself
            sx.line(near, tuple(x), stroke=BLUE, width=0.8, dash=[3, 3])          # run on to the meeting point
            touches += [t.start, t.end]
    # the Monge line, through the three meeting points and a little past them
    P = np.array(list(points.values()))
    u = (P[-1] - P[0]) / np.hypot(*(P[-1] - P[0]))
    ends = sorted(P, key=lambda p: p @ u)
    sx.line(tuple(ends[0] - 22 * u), tuple(ends[-1] + 22 * u), stroke=ORANGE, width=1.6)
    for p in touches:                                                       # where each tangent touches
        sx.dot(p[0], p[1], 2.4, col=BLUE)
    for name, (x, y, r) in CIRCLES.items():
        sx.tex(f"${name}$", x, y, 15, INK, anchor="center", valign="middle")
    n = np.array([-u[1], u[0]])
    for key, p in points.items():
        sx.dot(p[0], p[1], 3.6, col=ORANGE)
        q = p + 16 * n
        sx.tex(f"$X_{{{key}}}$", q[0], q[1], 13, ORANGE, anchor="center", valign="middle")
