import numpy as np
from splinx import draw as sx

# The midpoint of two neighbouring stops, as Splinx samples a gradient: the local position u between
# the stops is mapped piecewise linearly so that u = m gives the half-way colour. Left, the mapped
# fraction against u for three midpoints; right, the ramps they give between the same two colours.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
A, B = np.array([59, 91, 219]), np.array([253, 240, 231])

def v(u, m):
    m = min(max(m, 0.01), 0.99)
    return np.where(u < m, 0.5 * u / m, 0.5 + 0.5 * (u - m) / (1 - m))

MS = [(0.25, ORANGE), (0.5, DIM), (0.75, BLUE)]
with sx.doc("bg-grad-midpoint", 640, 250):
    x0, y0, S = 60, 30, 170
    X = lambda u: x0 + S * u
    Y = lambda w: y0 + S * (1 - w)
    sx.rect(x0, y0, S, S, fill=None, stroke=DIM, width=0.8)
    sx.line(X(0), Y(0.5), X(1), Y(0.5), stroke="#D9DCE8", width=0.8, dash=[2, 2])
    u = np.linspace(0, 1, 201)
    for m, col in MS:
        sx.poly([(X(a), Y(b)) for a, b in zip(u, v(u, m))], stroke=col, width=1.6)
        sx.dot(X(m), Y(0.5), 2.8, col=col)
    sx.tex("$u$", X(1) + 8, Y(0) + 4, 14, INK)
    sx.tex("$v(u)$", x0 - 44, Y(1) + 10, 14, INK)
    sx.text("0", X(0), Y(0) + 18, 13, DIM, anchor="center")
    sx.text("1", X(1), Y(0) + 18, 13, DIM, anchor="center")
    sx.text("½", x0 - 12, Y(0.5) + 5, 13, DIM, anchor="center")
    # ramps
    rx, rw, rh = 330, 280, 34
    for k, (m, col) in enumerate(MS):
        ry = 40 + k * 64
        n = 280
        w = v(np.linspace(0, 1, n), m)
        arr = np.clip((1 - w)[:, None] * A + w[:, None] * B, 0, 255).astype(np.uint8)
        arr = np.repeat(arr[None, :, :], 4, axis=0)
        sx.image(arr, rx, ry, rw, rh, name=f"ramp{k}", smooth=True)
        sx.rect(rx, ry, rw, rh, fill=None, stroke=DIM, width=0.6)
        dx = rx + rw * m
        sx.poly([(dx, ry - 3), (dx + 5, ry - 9), (dx, ry - 15), (dx - 5, ry - 9)], closed=True, fill=col, stroke=None)
        sx.text(f"midpoint {round(m * 100)} %", rx + rw + 0, ry + rh + 16, 13, DIM, anchor="right")
