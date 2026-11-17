import numpy as np
from splinx import draw as sx

# The video's own thousand lifetimes (same seed as its script), in half-lives. (a) The lifetimes sorted and stacked,
# longest at the bottom: the stack's edge is the count still alive, against N0 2^(-t). (b) The counts the video
# plots, every quarter half-life, on a log2 axis, with the binomial band N0 p +- 2 sqrt(N0 p (1 - p)): narrow in
# relative terms at first, wide once only a few dozen nuclei remain.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(39)
LIFE = rng.exponential(1 / np.log(2), 1000)
N0 = 1000
t = np.linspace(0, 5, 500)
p = 2.0 ** -t

with sx.doc("bg-decay-scatter", 660, 272):
    P = sx.Plot(52, 22, 260, 200, (0, 5), (0, 1000))
    P.frame(xt=[(v, f"${v}$") for v in range(6)], yt=[(v, f"${v}$") for v in (0, 250, 500, 750, 1000)], grid=False,
            size=12)
    life = np.sort(LIFE)[::-1]                        # longest first: row 0 at the bottom
    rows = [[(float(P.X(0)), float(P.Y(i + 0.5))), (float(P.X(min(L, 5))), float(P.Y(i + 0.5)))]
            for i, L in enumerate(life)]
    sx.multi(rows, stroke="#C6CCF3", width=0.25)
    for i in range(50, 1000, 100):                    # a few single lifetimes, each ending in its decay
        sx.line(*rows[i][0], *rows[i][1], stroke=BLUE, width=0.9)
        if life[i] < 5:
            sx.dot(*rows[i][1], 1.8, col=BLUE)
    P.line(t, N0 * p, col=ORANGE, w=1.4)
    for k in (1, 2, 3):
        sx.line(P.X(k), P.Y(0), P.X(k), P.Y(N0 / 2 ** k), stroke=DIM, width=0.7, dash=[2, 2])
    sx.tex(r"$N_0\,2^{-t/T_{1/2}}$", P.X(1.35), P.Y(560), 12, ORANGE)
    sx.tex(r"$t / T_{1/2}$", P.x0 + P.w + 6, P.y0 + P.h + 4, 12, DIM)
    sx.text("(a) 1,000 lifetimes, sorted", P.x0 + P.w / 2, 264, 13, DIM, anchor="center")

    Q = sx.Plot(400, 22, 214, 200, (0, 5), (np.log2(12), np.log2(1100)))
    Q.frame(xt=[(v, f"${v}$") for v in range(6)], yt=[(np.log2(N0 / 4 ** k), "$N_0$" if k == 0 else f"$N_0/{4 ** k}$") for k in range(4)],
            grid=False, size=12)
    sd = np.sqrt(N0 * p * (1 - p))
    Q.area(t, np.log2(np.maximum(N0 * p - 2 * sd, 1)), np.log2(N0 * p + 2 * sd), BLUE, op=14)
    Q.line(t, np.log2(N0 * p), col=ORANGE, w=1.4)
    ct = np.arange(0, 5, 0.25)
    counts = (LIFE[:, None] > ct).sum(axis=0)
    Q.dots(ct, np.log2(counts), r=2.4, col=INK)
    sx.text("± 2 standard deviations", Q.X(0.25), Q.Y(np.log2(26)), 12, BLUE)
    sx.tex(r"$t / T_{1/2}$", Q.x0 + Q.w + 6, Q.y0 + Q.h + 4, 12, DIM)
    sx.text("(b) the counts on a log scale", Q.x0 + Q.w / 2, 264, 13, DIM, anchor="center")
