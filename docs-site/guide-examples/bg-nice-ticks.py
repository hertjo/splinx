import math
from splinx import draw as sx
from splinx.plot.charts import _step, nice_ticks

# Left: the nice step s that Splinx picks for a raw step r across one decade (log axes), between the lines s = r
# and s = 2r. Right: three data ranges and the ticks nice_ticks gives them (five intervals wanted).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

x0, y0, S = 70, 22, 190
X = lambda r: x0 + S * math.log10(r)
Y = lambda s: y0 + S * (1 - math.log10(s))

with sx.doc("bg-nice-ticks", 660, 270):
    sx.rect(x0, y0, S, S, fill=None, stroke=DIM, width=0.6)
    sx.line(X(1), Y(1), X(10), Y(10), stroke=DIM, width=0.8, dash=[3, 2])
    sx.line(X(1), Y(2), X(5), Y(10), stroke=DIM, width=0.8, dash=[3, 2])
    rs = [1 + 9 * k / 900 for k in range(901)]
    pts = []
    for r in rs:
        s = _step(r, 1)
        pts.append((X(r), Y(s)))
    # draw each flat run as its own piece, so the jumps stay open
    run = [pts[0]]
    for (a, b), r in zip(pts[1:], rs[1:]):
        if abs(b - run[-1][1]) > 1e-6:
            sx.poly(run, stroke=BLUE, width=1.8)
            run = [(a, b)]
        else:
            run.append((a, b))
    sx.poly(run, stroke=BLUE, width=1.8)
    for k in (1, 2, 2.5, 5, 10):
        sx.tex(f"${k:g}$", x0 - 8, Y(k), 13, INK, anchor="right", valign="middle")
    for k in (1, 2, 5, 10):
        sx.tex(f"${k:g}$", X(k), y0 + S + 18, 13, INK, anchor="center")
    sx.tex(r"raw step $r / m$", x0 + S / 2, y0 + S + 40, 13, DIM, anchor="center")
    sx.tex(r"$s / m$", x0 - 34, y0 + 4, 13, DIM, anchor="right", valign="top")
    sx.tex("$s = r$", X(6.2), Y(6.2) + 16, 13, DIM, anchor="left")
    sx.tex("$s = 2r$", X(2.6) - 8, Y(5.2) - 6, 13, DIM, anchor="right")

    # three ranges, each with its ticks
    ax, aw = 360, 260
    for i, (a, b) in enumerate([(0, 4.6), (0.013, 0.37), (-13, 118)]):
        y = 50 + 78 * i
        sx.tex(f"$[{a:g},\\ {b:g}]$", ax, y - 16, 13, DIM)
        T = lambda v: ax + aw * (v - a) / (b - a)
        sx.line(ax, y, ax + aw, y, stroke=INK, width=0.9)
        ticks = nice_ticks(a, b)
        st = ticks[1][0] - ticks[0][0]
        sx.tex(f"$s = {st:g}$", ax + aw, y - 16, 13, ORANGE, anchor="right")
        for v, lab in ticks:
            sx.line(T(v), y, T(v), y + 5, stroke=INK, width=0.9)
            sx.tex(lab, T(v), y + 21, 13, INK, anchor="center")
