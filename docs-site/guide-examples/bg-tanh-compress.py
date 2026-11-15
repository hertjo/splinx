import numpy as np
from splinx import draw as sx

# Left: the drawn length l' = c tanh(l / c) against the true length l, with the cap c; short arrows keep their
# length, long ones approach c. Right: one row of arrows whose true lengths grow geometrically, drawn as they are
# (top, the longest run into their neighbours) and compressed (bottom).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
c = 1.0
x0, y0, S = 60, 20, 170
X = lambda v: x0 + S * v / 3.0
Y = lambda v: y0 + S * (1 - v / 1.5)

with sx.doc("bg-tanh-compress", 660, 240):
    sx.line(X(0), Y(0), X(3), Y(0), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(0), Y(1.5), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(1.5), Y(1.5), stroke=DIM, width=0.8, dash=[3, 2])
    sx.line(X(0), Y(c), X(3), Y(c), stroke=DIM, width=0.8, dash=[1.5, 2])
    u = np.linspace(0, 3, 200)
    sx.poly([(X(a), Y(c * np.tanh(a / c))) for a in u], stroke=BLUE, width=1.8)
    sx.tex("$c$", X(0) - 8, Y(c), 13, INK, anchor="right", valign="middle")
    sx.tex("$c$", X(c), Y(0) + 18, 13, INK, anchor="center")
    sx.tex("$\\ell$", X(3), Y(0) + 18, 13, INK, anchor="center")
    sx.tex("$\\ell'$", X(0) - 8, Y(1.5), 13, INK, anchor="right", valign="middle")
    sx.tex("$\\ell' = \\ell$", X(1.15) - 6, Y(1.3), 13, DIM, anchor="right")
    sx.tex("$c\\tanh(\\ell / c)$", X(2.0), Y(c) + 22, 13, BLUE, anchor="center")

    gap = 52
    lens = [5 * 1.85 ** k for k in range(6)]        # pt: 5 … 109
    cap = 0.9 * gap
    for row, (name, f, col) in enumerate([("as they are", lambda l: l, ORANGE),
                                          ("compressed", lambda l: cap * np.tanh(l / cap), BLUE)]):
        y = 70 + 100 * row
        sx.text(name, 290, y - 26, 13, DIM)
        for k, l in enumerate(lens):
            ax = 290 + gap * k
            sx.dot(ax, y, 1.8, col=DIM)
            sx.arrow((ax, y), (ax + float(f(l)), y), col=col, w=1.2, head=5)
