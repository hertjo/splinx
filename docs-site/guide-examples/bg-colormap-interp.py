import numpy as np
from splinx import draw as sx

# The default sequential colour map sx.SEQ: its red, green and blue channels against t, each piecewise linear between
# the four stops (vertical lines), and the bar sx.cmap paints from them. A value v = 62 on a range [0, 100] scales to
# t = 0.62 and takes the colour where the dashed line meets the bar.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
stops = sx.SEQ
t = np.linspace(0, 1, 300)
# the channels before rounding to bytes: np.interp between the stops, exactly as sx.cmap computes them
ts_ = np.array([s for s, _ in stops])
cs_ = np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for _, c in stops], float)
rgb = np.stack([np.interp(t, ts_, cs_[:, i]) for i in range(3)], -1)

with sx.doc("bg-colormap-interp", 660, 300):
    P = sx.Plot(96, 16, 480, 170, (0, 1), (0, 272))
    sx.line(P.x0, P.y0 + P.h, P.x0 + P.w, P.y0 + P.h, stroke=INK, width=0.9)
    sx.line(P.x0, P.y0, P.x0, P.y0 + P.h, stroke=INK, width=0.9)
    for ts, _ in stops:
        sx.line(P.X(ts), P.y0, P.X(ts), P.y0 + P.h + 52, stroke="#D5D8E3", width=0.7)
    for v in (0, 128, 255):
        sx.tex(f"${v}$", P.x0 - 8, P.Y(v), 13, INK, anchor="right", valign="middle")
    for i, (name, col, dash) in enumerate([("R", ORANGE, None), ("G", DIM, [4, 3]), ("B", BLUE, None)]):
        P.line(t, rgb[:, i], col=col, w=1.7, dash=dash)
        cs = [int(c[1 + 2 * i:3 + 2 * i], 16) for _, c in stops]
        P.dots([s for s, _ in stops], cs, r=2.6, col=col)
        sx.tex(f"${name}$", P.x0 + P.w + 10, P.Y(rgb[-1, i]) + [0, -9, 9][i], 13, col, valign="middle")
    # the bar
    bar = sx.cmap(np.tile(np.linspace(0, 1, 400), (8, 1)), 0, 1, stops)
    sx.image(bar, P.x0, P.y0 + P.h + 24, P.w, 26, smooth=True)
    sx.rect(P.x0, P.y0 + P.h + 24, P.w, 26, fill=None, stroke=DIM, width=0.6)
    tv = 0.62
    sx.line(P.X(tv), P.y0 + 4, P.X(tv), P.y0 + P.h + 50, stroke=INK, width=0.9, dash=[3, 2])
    for ts, _ in stops:
        sx.tex(f"${ts:g}$", P.X(ts), P.y0 + P.h + 72, 13, INK, anchor="center")
    sx.tex(r"$t = 0.62$", P.X(tv) - 6, P.Y(24), 13, INK, anchor="right", valign="middle")
    sx.text("stops at t =", P.x0 - 12, P.y0 + P.h + 72, 13, DIM, anchor="right")
    sx.tex(r"$v = 62$ on $[0, 100]$ gives $t = 0.62$", P.x0 + P.w / 2, 292, 13, DIM, anchor="center")
