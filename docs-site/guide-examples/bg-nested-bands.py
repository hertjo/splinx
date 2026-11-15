import numpy as np
from splinx import draw as sx

# A field with two bumps and its superlevel sets for three levels, each filled on its own (first three panels), then
# all three painted lowest first (right). Every set holds the next one, so each paint covers the band above it and
# the visible rings are exactly the bands between levels, with every edge drawn once.
INK, DIM = "#16143C", "#6B6F86"
COLS = ["#DCE3FA", "#9AAEF0", "#3B5BDB"]
LEV = [0.25, 0.5, 0.8]

def f(x, y):
    return np.exp(-((x + 0.45) ** 2 + (y - 0.1) ** 2) / 0.18) + 0.85 * np.exp(-((x - 0.5) ** 2 + (y + 0.15) ** 2) / 0.12)

with sx.doc("bg-nested-bands", 660, 210):
    for i in range(4):
        P = sx.Plot(14 + 162 * i, 12, 144, 144, (-1.2, 1.2), (-1.2, 1.2))
        if i < 3:
            sx.iso_bands(P, f, [LEV[i]], [COLS[i]], n=120, stroke=INK, width=0.6)
            sx.tex(f"$S_{i} = \\{{f \\ge {LEV[i]:g}\\}}$", P.x0 + P.w / 2, 182, 13, INK, anchor="center")
        else:
            sx.iso_bands(P, f, LEV, COLS, n=120)
            sx.text("painted in order", P.x0 + P.w / 2, 182, 13, INK, anchor="center")
            sx.tex(r"$S_0,\ S_1,\ S_2$", P.x0 + P.w / 2, 202, 13, DIM, anchor="center")
        sx.rect(P.x0, P.y0, P.w, P.h, fill=None, stroke=DIM, width=0.6)
