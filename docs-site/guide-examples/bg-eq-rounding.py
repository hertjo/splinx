import re
import numpy as np
from splinx import draw as sx
from splinx.tex import render

# Why equations are typeset ten times larger: the page-to-SVG converter places glyphs on its unit grid. The same
# 10 pt label with every glyph moved to the nearest point of a 1 pt grid (top) and of a 0.1 pt grid (bottom), drawn
# eight times enlarged over the exact glyphs (light blue).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SRC, K = r"$x_1 + x_2 = y_3$", 8.0

def polys(d):
    out, poly, cur = [], [], None
    toks = re.findall(r"[MCLZ]|-?[\d.]+", d)
    i = 0
    while i < len(toks):
        t = toks[i]
        if t == "M":
            if poly:
                out.append(poly)
            cur = np.array([float(toks[i + 1]), float(toks[i + 2])])
            poly, i = [cur], i + 3
        elif t == "L":
            cur = np.array([float(toks[i + 1]), float(toks[i + 2])])
            poly.append(cur)
            i += 3
        elif t == "C":
            P = [cur] + [np.array([float(toks[i + 1 + 2 * j]), float(toks[i + 2 + 2 * j])]) for j in range(3)]
            for u in np.linspace(0, 1, 6)[1:]:
                poly.append((1 - u) ** 3 * P[0] + 3 * (1 - u) ** 2 * u * P[1] + 3 * (1 - u) * u ** 2 * P[2] + u ** 3 * P[3])
            cur, i = P[3], i + 7
        else:
            i += 1
    if poly:
        out.append(poly)
    return out

glyphs = [polys(d) for d, _ in render(SRC, 10.0)["paths"]]
_all = np.concatenate([np.array(p) for g in glyphs for p in g])
TOP, LEFT = _all[:, 1].min(), _all[:, 0].min()

def snapped(g, grid):
    P = np.concatenate([np.array(p) for p in g])
    x0, y1 = P[:, 0].min(), P[:, 1].max()
    shift = np.array([round(x0 / grid) * grid - x0, round(y1 / grid) * grid - y1])
    return [[q + shift for q in p] for p in g]

def draw(ox, oy, grid, label):
    for g in glyphs:
        sx.multi([[tuple(ox + K * q) for q in p] for p in g], closed=True, fill="#C9D3F5", stroke=None)  # lint-ok: exact glyphs under the snapped ones
        sx.multi([[tuple(ox + K * q) for q in p] for p in snapped(g, grid)], closed=True, fill=None, stroke=INK, width=1.0)  # lint-ok: drawn over the exact glyphs
    sx.text(label, 30, oy[1], 13, DIM)

with sx.doc("bg-eq-rounding", 640, 240):
    draw(np.array([30.0 - K * LEFT, 40.0 - K * TOP]), np.array([0.0, 22.0]), 1.0, "typeset at 10 pt: glyphs on a 1 pt grid")
    draw(np.array([30.0 - K * LEFT, 160.0 - K * TOP]), np.array([0.0, 142.0]), 0.1, "typeset ten times larger: a 0.1 pt grid")
