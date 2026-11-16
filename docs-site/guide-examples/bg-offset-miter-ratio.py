import numpy as np
from splinx import draw as sx

# How far a miter tip reaches, in units of the offset distance d, against the turning angle at the corner:
# 1 / cos(theta / 2). The two limits Splinx uses by default cut it off: 4 for Offset Path, 10 for strokes.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
x0, y0, w, h = 70, 30, 520, 230
X = lambda th: x0 + w * th / 180
Y = lambda r: y0 + h - h * (r - 1) / 11

with sx.doc("bg-offset-miter-ratio", 640, 320):
    for r in (1, 4, 7, 10):
        sx.line(x0, Y(r), x0 + w, Y(r), stroke="#E3E5EE", width=0.7)
        sx.text(f"{r}", x0 - 10, Y(r) + 5, 13, DIM, anchor="right")
    for th in (0, 45, 90, 135, 180):
        sx.text(f"{th}°", X(th), y0 + h + 22, 13, DIM, anchor="center")
    sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=DIM, width=0.9)
    sx.line(x0, y0, x0, y0 + h, stroke=DIM, width=0.9)
    th = np.linspace(0, 2 * np.degrees(np.arccos(1 / 11.6)), 400)
    r = 1 / np.cos(np.radians(th) / 2)
    sx.poly(np.c_[X(th), Y(r)], stroke=INK, width=1.8, fill=None)
    for lim, col, name in [(4, ORANGE, "Offset Path"), (10, BLUE, "strokes")]:
        a = 2 * np.degrees(np.arccos(1 / lim))
        sx.line(x0, Y(lim), X(a), Y(lim), stroke=col, width=1.2, dash=[4, 3])
        sx.line(X(a), Y(lim), X(a), y0 + h, stroke=col, width=1.0, dash=[2, 3])
        sx.dot(X(a), Y(lim), 3.2, col)
        sx.text(f"{name}: limit {lim}, bevel past {a:.0f}°", X(a) - 10, Y(lim) - 9, 13, col, anchor="right")
    sx.tex(r"$\dfrac{1}{\cos(\theta/2)}$", X(62), Y(2.6), 14, INK, anchor="center")
    sx.text("turning angle at the corner", x0 + w / 2, y0 + h + 44, 13, DIM, anchor="center")
