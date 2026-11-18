import numpy as np
from splinx import draw as sx

# A Pappus chain in an arbelos. (1) How it is built: three full circles and a line, trimmed with the Trim at
# Crossings tool (sx.trim_at_crossings) so that only the half circles above the line are left; the halves it
# removed are the faint dashed ghosts. (2) The chain, grown with the Tangent Circle tool: each circle is the one
# touching the big arc, the left arc and the circle before it (sx.tangent_circles). Pappus's theorem: the n-th
# centre lies n diameters above the line, h_n = n d_n.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FAINT, SHAPE = "#B9BCCB", "#E9EBF2"


def arbelos(a, b, y, split=0.593):
    c = a + split * (b - a)
    return c, ((a + b) / 2, y, (b - a) / 2), ((a + c) / 2, y, (c - a) / 2), ((c + b) / 2, y, (b - c) / 2)


def disc(x, y, r):
    return lambda: sx.circle(x, y, r)


def trimmed(a, b, y):
    """The arbelos outline: its circles and line, each circle's half below the line clicked away."""
    _, big, left, right = arbelos(a, b, y)
    kept = [disc(*big), disc(*left), disc(*right), lambda: sx.line(a - 16, y, b + 16, y)]
    for x, cy, r in (big, left, right):
        found = sx.trim_at_crossings(*kept, at=(x, cy + r), tolerance=1)
        kept = [lambda d=d: sx.path_data(d) for d in found]
    return found


def chain(a, b, y, n):
    """P0 is the right arc's circle; each next circle touches the big one, the left one and the one before."""
    _, big, left, right = arbelos(a, b, y)
    out = [right]

    def fits(x, cy, r):
        clear = lambda c: np.hypot(x - c[0], cy - c[1]) >= c[2] + r - 0.5  # noqa: E731
        return cy < y and np.hypot(x - big[0], cy - big[1]) <= big[2] - r + 0.5 and clear(left) and clear(right)

    for _ in range(n):
        found = sx.tangent_circles(disc(*big), disc(*left), disc(*out[-1]))
        new = [c for c in found if fits(*c) and c[2] < out[-1][2] and all(np.hypot(c[0] - p[0], c[1] - p[1]) > 1 for p in out)]
        out.append(max(new, key=lambda c: c[2]))
    return out


with sx.doc("drawing-pappus-chain", 660, 300):
    # (1) how it is built
    a, b, y = 20.0, 210.0, 120.0
    c, big, left, right = arbelos(a, b, y)
    for x, cy, r in (big, left, right):
        sx.arc(x, cy, r, 180, 360, fill=None, stroke=FAINT, width=0.8, dash=[3, 3])
    for d in trimmed(a, b, y):
        sx.path_data(d, fill=None, stroke=INK, width=1.2)
    for x, cy, r in chain(a, b, y, 3)[1:]:
        sx.circle(x, cy, r, fill=None, stroke=BLUE, width=0.9, dash=[3, 2])
    sx.text("(1) trimmed circles, first steps", (a + b) / 2, 290, 12, DIM, anchor="center")

    # (2) the chain
    a, b, y = 250.0, 640.0, 232.0
    c, big, left, right = arbelos(a, b, y)
    for d in trimmed(a, b, y):
        sx.path_data(d, fill=None, stroke=INK, width=1.5)
    P = chain(a, b, y, 7)
    for n, (x, cy, r) in enumerate(P[1:], start=1):
        sx.circle(x, cy, r, fill=SHAPE, stroke=BLUE, width=1.2)
    for (x0, y0, r0), (x1, y1, r1) in zip(P, P[1:]):                    # where consecutive circles touch
        u = np.array([x1 - x0, y1 - y0]) / np.hypot(x1 - x0, y1 - y0)
        sx.dot(x0 + r0 * u[0], y0 + r0 * u[1], 1.9, col=BLUE)
    for n, (x, cy, r) in enumerate(P[1:4], start=1):                     # the heights of the first three centres
        sx.line(x, cy, x, y, stroke=ORANGE, width=0.8, dash=[2.5, 2.5])
        sx.dot(x, cy, 2.2, col=ORANGE)
        sx.tex(f"$P_{n}$", x, cy - 0.45 * r, 12, BLUE, anchor="center", valign="middle")
    for name, x in (("A", a), ("C", c), ("B", b)):
        sx.dot(x, y, 2.4, col=INK)
        sx.tex(f"${name}$", x, y + 16, 12, INK, anchor="center")
    sx.tex(r"$h_n = n\,d_n$", (a + P[3][0]) / 2 + 2, y - 22, 13, ORANGE, anchor="center")
    sx.text("(2) the chain: each circle touches both arcs and the last", (a + b) / 2, 290, 12, DIM, anchor="center")
