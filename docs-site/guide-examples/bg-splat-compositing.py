import math
from splinx import draw as sx

# One pixel's ray passing three splats from front to back. Each takes the share alpha_i of the light that still
# reaches it, T_i; the bar splits the pixel's colour into the weights alpha_i T_i and what is left for the background.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
alphas = [0.6, 0.5, 0.7]
cols = [BLUE, ORANGE, DIM]

def oval(cx, cy, a, b, turn, **look):
    c, s = math.cos(turn), math.sin(turn)
    return sx.poly([(cx + a * math.cos(u) * c - b * math.sin(u) * s, cy + a * math.cos(u) * s + b * math.sin(u) * c)
                    for u in [2 * math.pi * k / 96 for k in range(96)]], closed=True, **look)

with sx.doc("bg-splat-compositing", 680, 220):
    ey = 96
    sx.line(36, ey, 352, ey, stroke=INK, width=1.0)
    sx.polygon(30, ey, 7, n=3, rotation=-90, fill=INK, stroke=None)
    sx.text("pixel", 30, ey + 26, 13, DIM, anchor="center")
    T = 1.0
    weights = []
    for i, (a, col, cx, rx, ry, turn) in enumerate(zip(alphas, cols, (120, 200, 290), (26, 22, 30), (54, 40, 58),
                                                        (0.3, -0.4, 0.15))):
        for k, op in ((1.0, 18), (0.7, 22), (0.4, 30)):
            oval(cx, ey, rx * k, ry * k, turn, fill=col, stroke=None, opacity=op)
        sx.tex(rf"$\alpha_{i + 1} = {a:g}$", cx, 186, 13, INK, anchor="center")
        sx.tex(rf"$T_{i + 1} = {T:.2g}$", cx, 208, 13, DIM, anchor="center")
        weights.append(a * T)
        T *= 1 - a
    sx.text("front", 120, 24, 13, DIM, anchor="center")
    sx.text("back", 290, 24, 13, DIM, anchor="center")
    sx.arrow((146, 20), (264, 20), col=DIM, w=0.8)

    # the stacked weights
    bx, bw, by, bh = 400, 230, 80, 32
    x = bx
    for i, (wgt, col) in enumerate(zip(weights + [T], cols + ["#FFFFFF"])):
        w = bw * wgt
        sx.rect(x, by, w, bh, fill=col, stroke=None)
        if i < 3:
            sx.tex(rf"${wgt:.2g}$", x + w / 2, by + bh + 20, 13, INK, anchor="center")
        x += w
    sx.rect(bx, by, bw, bh, fill=None, stroke=INK, width=0.9)
    sx.tex(rf"${T:.2g}$", bx + bw + 8, by + bh / 2, 13, DIM, valign="middle")
    sx.tex(r"$\alpha_i T_i$", bx, by - 12, 14, INK)
