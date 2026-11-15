import numpy as np
from splinx import chem
from splinx import draw as sx
from splinx.chem.proteins import _hbonds

# The backbone hydrogen bonds Splinx finds in ubiquitin (1UBQ) with DSSP's energy: a dot at (i, j) for the C=O of
# residue i accepting from the N-H of residue j, coloured by the secondary structure Splinx assigns from them
# (strip on top). The helix is a short line at j = i + 4; the sheet's ladders run along the diagonal's direction
# (parallel strands) or across it (antiparallel strands).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
p = chem.protein("1ubq.cif.gz")
ss = p.assign_ss()
R = len(p.ca)
hb = _hbonds(p.coords, p._bb, p.segments)
I, J = hb // R, hb % R
COL = {"H": ORANGE, "G": "#F2A36F", "E": BLUE, "C": "#B9BDCC"}
x0, y0, S = 70, 50, 3.0
X = lambda i: x0 + S * (i + 0.5)
Y = lambda j: y0 + S * (j + 0.5)

with sx.doc("bg-hbond-map", 660, 326):
    sx.rect(x0, y0, S * R, S * R, fill=None, stroke=INK, width=0.8)
    sx.line(x0, y0, x0 + S * R, y0 + S * R, stroke="#E1E3EC", width=0.8)
    for k in range(R):
        sx.rect(x0 + S * k, y0 - 12, S, 7, fill=COL[ss[k]], stroke=None)
        sx.rect(x0 - 12, y0 + S * k, 7, S, fill=COL[ss[k]], stroke=None)
    for i, j in zip(I, J):
        c = COL[ss[i]] if ss[i] == ss[j] else "#9094A8"
        sx.dot(X(i), Y(j), 1.9, col=c)
    for v in (1, 25, 50, 76):
        sx.tex(f"${v}$", X(v - 1), y0 + S * R + 16, 13, INK, anchor="center")
        sx.tex(f"${v}$", x0 - 18, Y(v - 1), 13, INK, anchor="right", valign="middle")
    sx.tex(r"acceptor C=O, residue $i$", x0 + S * R / 2, y0 + S * R + 38, 13, DIM, anchor="center")
    sx.tex(r"donor N--H, $j$", 8, y0 - 26, 13, DIM)

    lx = 368
    for k, (name, col, words) in enumerate((
            ("alpha helix", ORANGE, "bonds from i to i + 4, beside the diagonal"),
            ("3-10 helix", "#F2A36F", "bonds from i to i + 3"),
            ("beta strands", BLUE, "ladders across the diagonal (antiparallel)"),
            (None, None, "or along its direction (parallel)"),
            ("other bonds", "#9094A8", "loops, turns, between elements"))):
        y = 72 + 46 * k - (24 if k >= 3 else 0)
        if name:
            sx.rect(lx, y - 9, 10, 10, fill=col, stroke=None)
            sx.text(name, lx + 18, y, 13, INK)
        sx.text(words, lx + 18, y + 18, 12, DIM)
