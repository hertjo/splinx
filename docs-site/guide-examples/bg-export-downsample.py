import numpy as np
from splinx import draw as sx

# The resolution an image is written at in a PDF, against its resolution as placed (its pixels over its placed size
# in inches), for the print presets (resampled to 300 ppi above 450 ppi) and Smallest File Size (to 100 ppi above
# 150 ppi). Below the threshold an image is kept as it is.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, X1, Y0, Y1, M = 90.0, 600.0, 20.0, 200.0, 800.0

def P(a, b):
    return (X0 + a / M * (X1 - X0), Y1 - b / 500.0 * (Y1 - Y0))

def written(p, ppi, above):
    return ppi if p > above else p

with sx.doc("bg-export-downsample", 640, 270):
    sx.line(X0, Y1, X1, Y1, stroke=DIM, width=1.0)
    sx.line(X0, Y1, X0, Y0, stroke=DIM, width=1.0)
    for v in (0, 100, 200, 300, 400, 500):
        sx.text(str(v), X0 - 8, P(0, v)[1] + 4.5, 13, DIM, anchor="right")
    for v in (0, 150, 300, 450, 600, 800):
        sx.line(P(v, 0)[0], Y1, P(v, 0)[0], Y1 + 4, stroke=DIM, width=0.8)
        sx.text(str(v), P(v, 0)[0], Y1 + 20, 13, DIM, anchor="center")
    sx.line(*P(0, 0), *P(500, 500), stroke="#C9CCDA", width=0.8, dash=[3, 3])
    for ppi, above, col, label, at in [(300, 450, BLUE, "print presets", 300), (100, 150, ORANGE, "Smallest File Size", 100)]:
        xs = np.linspace(0, M, 801)
        left = [P(x, x) for x in xs if x <= above]
        right = [P(x, ppi) for x in xs if x > above]
        sx.poly(left, fill=None, stroke=col, width=1.8)
        sx.poly(right, fill=None, stroke=col, width=1.8)
        sx.line(*P(above, above), *P(above, ppi), stroke=col, width=0.8, dash=[2, 2])
        sx.text(label, P(M, at)[0], P(M, at)[1] - 8, 13, col, anchor="right")
    sx.text("as placed (ppi)", (X0 + X1) / 2, Y1 + 44, 13, INK, anchor="center")
    sx.text("written (ppi)", X0 + 10, Y0 + 5, 13, INK)
