import numpy as np
from splinx import draw as sx

# Where a point sits on a gradient. Linear: the projection of p onto the vector from start s to end e,
# so every line across the vector has one colour. Radial: the distance from the centre in units of
# the radius, circles of one colour. With a focal point f the level t is the circle of radius t about
# f(1 - t) (in the unit frame), so the circles crowd on the side the focal point moves to.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
GREY = "#C9CCDA"

def circle(cx, cy, r, n=72):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    return [(cx + r * np.cos(t), cy + r * np.sin(t)) for t in a]

with sx.doc("bg-grad-geometry", 660, 250):
    # linear
    s, e = np.array([40.0, 150.0]), np.array([190.0, 80.0])
    u = (e - s) / np.linalg.norm(e - s)
    nrm = np.array([-u[1], u[0]])
    for k in range(6):
        c = s + (e - s) * k / 5
        a, b = c + nrm * 62, c - nrm * 62
        sx.line(a[0], a[1], b[0], b[1], stroke=GREY, width=0.8)
    sx.arrow(tuple(s), tuple(e), col=BLUE, w=1.6)
    p = np.array([118.0, 178.0])
    t = np.dot(p - s, e - s) / np.dot(e - s, e - s)
    foot = s + (e - s) * t
    sx.line(p[0], p[1], foot[0], foot[1], stroke=ORANGE, width=1.2, dash=[3, 2])
    sx.dot(p[0], p[1], 3, col=ORANGE)
    sx.dot(foot[0], foot[1], 2.6, col=ORANGE)
    sx.tex("$\\mathbf{p}$", p[0] - 4, p[1] + 20, 14, ORANGE)
    sx.tex("$\\mathbf{s}$", s[0] - 4, s[1] + 20, 14, BLUE)
    sx.tex("$\\mathbf{e}$", e[0] + 6, e[1] - 4, 14, BLUE)
    sx.text("linear", 115, 240, 13, DIM, anchor="center")

    # radial, centred
    cx, cy, R = 335, 120, 85
    for k in range(1, 6):
        sx.poly(circle(cx, cy, R * k / 5), closed=True, fill=None, stroke=GREY if k < 5 else BLUE, width=0.8 if k < 5 else 1.4)
    sx.dot(cx, cy, 2.8, col=BLUE)
    sx.text("radial", cx, 240, 13, DIM, anchor="center")

    # radial with focal point
    cx, cy = 555, 120
    f = np.array([-0.55, -0.25])
    for k in range(1, 6):
        tt = k / 5
        c = f * (1 - tt)
        sx.poly(circle(cx + R * c[0], cy + R * c[1], R * tt), closed=True, fill=None,
                stroke=GREY if k < 5 else BLUE, width=0.8 if k < 5 else 1.4)
    sx.dot(cx, cy, 2.8, col=BLUE)
    sx.dot(cx + R * f[0], cy + R * f[1], 3, col=ORANGE)
    sx.tex("$\\mathbf{f}$", cx + R * f[0] + 5, cy + R * f[1] + 4, 13, ORANGE)
    sx.text("radial with a focal point", cx, 240, 13, DIM, anchor="center")
