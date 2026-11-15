import numpy as np
from splinx import draw as sx

# The every-line composer's badness b = 100 |r|^3 against the adjustment ratio r, with the width a word space has
# at that ratio (stretch up to half a space per unit of r, shrink up to a fifth). The first pass accepts lines up
# to r = 1; no line may shrink beyond r = -1.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, X1, Y0, Y1 = 128.0, 600.0, 30.0, 200.0          # plot box
R0, R1, B1 = -1.7, 2.2, 1100.0

def P(r, b):
    return (X0 + (r - R0) / (R1 - R0) * (X1 - X0), Y1 - b / B1 * (Y1 - Y0))

with sx.doc("bg-linebreak-badness", 640, 290):
    # Region beyond the first pass's tolerance, and the shrink limit.
    a, b = P(1.0, B1), P(R1, 0)
    sx.rect(a[0], a[1], b[0] - a[0], b[1] - a[1], fill="#FDF0E7", stroke=None)
    a, b = P(R0, B1), P(-1.0, 0)
    sx.rect(a[0], a[1], b[0] - a[0], b[1] - a[1], fill="#EEF1FB", stroke=None)
    sx.line(X0, Y1, X1, Y1, stroke=DIM, width=1.0)
    sx.line(*P(0, 0), *P(0, B1), stroke=DIM, width=0.8)
    r = np.linspace(-1.0, R1, 300)
    bad = np.minimum(100 * np.abs(r) ** 3, 10000)
    sx.poly([P(x, y) for x, y in zip(r, bad) if y <= B1], fill=None, stroke=BLUE, width=1.8)
    for rv in (-1, 1, 2):
        q = P(rv, 100 * abs(rv) ** 3)
        sx.circle(q[0], q[1], 3, fill=BLUE, stroke=None)
    sx.tex(r"$b = 100\,\lvert r \rvert^3$", P(1.45, 520)[0], P(1.45, 520)[1], 14, BLUE, anchor="right")
    sx.text("b = 100", P(1, 100)[0] - 8, P(1, 100)[1] - 8, 13, INK, anchor="right")
    sx.text("b = 800", P(2, 800)[0] - 8, P(2, 800)[1], 13, INK, anchor="right")
    sx.text("past the first pass", P(1.6, 1000)[0], P(1.6, 1000)[1] + 4, 13, ORANGE, anchor="center")
    sx.text("too tight", P(-1.35, 1000)[0], P(-1.125, 1000)[1] + 4, 13, BLUE, anchor="center")
    # r axis and the space width it means.
    for rv in (-1, 0, 1, 2):
        x = P(rv, 0)[0]
        sx.line(x, Y1, x, Y1 + 4, stroke=DIM, width=0.8)
        sx.text(f"{rv}", x, Y1 + 18, 13, INK, anchor="center")
        f = 1 + (0.5 * rv if rv > 0 else 0.2 * rv)
        sx.text(f"{f:g}×", x, Y1 + 52, 13, DIM, anchor="center")
    sx.tex(r"$r$", X1 + 14, Y1 + 18, 14, INK, anchor="center")
    sx.text("adjustment ratio", X0 - 10, Y1 + 18, 13, DIM, anchor="right")
    sx.text("word space", X0 - 10, Y1 + 52, 13, DIM, anchor="right")
    sx.text("badness", X0 - 10, Y0 + 6, 13, DIM, anchor="right")  # lint-ok: axis title beside the plot box
