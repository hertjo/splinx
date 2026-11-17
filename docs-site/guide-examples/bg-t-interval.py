import numpy as np
from scipy import stats
from splinx import draw as sx

# Left: Student's t density with n - 1 = 7 degrees of freedom (blue) against the normal density (grey), with the
# central 95 % of t shaded; its 97.5th percentile is 2.36, the normal's 1.96. Right: the multiplier t_{0.975, n-1}
# against the number of cells n, falling towards 1.96; eight cells give 2.36.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
N = 8
tq, zq = stats.t.ppf(0.975, N - 1), stats.norm.ppf(0.975)

with sx.doc("bg-t-interval", 660, 250):
    P = sx.Plot(30, 30, 330, 168, (-4.4, 4.4), (0, 0.43))
    g = np.linspace(-4.4, 4.4, 600)
    inner = g[np.abs(g) <= tq]
    P.area(inner, 0 * inner, stats.t.pdf(inner, N - 1), BLUE, op=14)
    for s in (-1, 1):
        tail = np.sort(s * g[g >= tq])
        P.area(tail, 0 * tail, stats.t.pdf(tail, N - 1), ORANGE, op=30)
    P.line(g, stats.norm.pdf(g), col=DIM, w=1.1, dash=[3, 2])
    P.line(g, stats.t.pdf(g, N - 1), col=BLUE, w=1.6)
    sx.line(P.x0, P.Y(0), P.x0 + P.w, P.Y(0), stroke=INK, width=0.7)
    for v, col in ((zq, DIM), (tq, BLUE)):
        for s in (-1, 1):
            sx.line(P.X(s * v), P.Y(0), P.X(s * v), P.Y(0) + 5, stroke=col, width=0.9)
    sx.tex(f"${zq:.2f}$", P.X(zq) - 2, P.Y(0) + 19, 12, DIM, anchor="right")
    sx.tex(f"${tq:.2f}$", P.X(tq) + 2, P.Y(0) + 19, 12, BLUE, anchor="left")
    sx.tex(f"$-{zq:.2f}$", P.X(-zq) + 2, P.Y(0) + 19, 12, DIM, anchor="left")
    sx.tex(f"$-{tq:.2f}$", P.X(-tq) - 2, P.Y(0) + 19, 12, BLUE, anchor="right")
    sx.text("95 %", P.X(0), P.Y(0.12), 13, BLUE, anchor="center")
    tail_x = 3.3
    sx.line(P.X(tail_x), P.Y(stats.t.pdf(tail_x, N - 1)) - 3, P.X(tail_x), P.Y(0.085), stroke=FAINT, width=0.7)
    sx.text("2.5 %", P.X(tail_x), P.Y(0.085) - 5, 12, ORANGE, anchor="center")
    for x, lab, col, dash in ((P.x0, "normal", DIM, [3, 2]), (P.x0 + 92, f"t, {N - 1} degrees of freedom", BLUE, None)):
        sx.line(x, 16, x + 20, 16, stroke=col, width=1.6 if dash is None else 1.1, dash=dash)
        sx.text(lab, x + 27, 16, 12, INK, valign="middle")
    sx.text("(a) the two densities", P.x0 + P.w / 2, 240, 13, DIM, anchor="center")

    Q = sx.Plot(440, 30, 190, 168, (1.5, 30.5), (1.6, 4.6))
    ns = np.arange(2, 31)
    m = stats.t.ppf(0.975, ns - 1)
    Q.frame(xt=[(v, f"${v}$") for v in (2, 10, 20, 30)], yt=[(v, f"${v}$") for v in (2, 3, 4)], grid=False, size=11)
    sx.line(Q.x0, Q.Y(zq), Q.x0 + Q.w, Q.Y(zq), stroke=DIM, width=0.9, dash=[3, 2])
    sx.tex(f"${zq:.2f}$", Q.x0 + Q.w, Q.Y(zq) + 15, 12, DIM, anchor="right")
    Q.line(ns[1:], m[1:], col=BLUE, w=1.4)
    Q.dots(ns[1:], m[1:], r=1.6, col=BLUE)
    Q.dots([N], [tq], r=3.4, col=ORANGE)
    sx.tex(rf"$n = {N}$:  ${tq:.2f}$", Q.X(N) + 8, Q.Y(tq) - 8, 12, ORANGE)
    sx.tex(r"$t_{0.975,\,n-1}$", Q.x0 + 6, Q.y0 + 6, 12, INK)
    sx.tex(r"$n$", Q.x0 + Q.w + 6, Q.y0 + Q.h + 4, 12, DIM)
    sx.text("(b) the multiplier", Q.x0 + Q.w / 2, 240, 13, DIM, anchor="center")
