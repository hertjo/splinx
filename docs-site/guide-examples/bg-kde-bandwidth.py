import numpy as np
from scipy.stats import gaussian_kde
from splinx import draw as sx

# One sample of 120 sizes from two overlapping groups, its density histogram, and its Gaussian kernel density
# estimate at a third of Scott's bandwidth, at Scott's, and at three times it. The narrow kernel follows every
# clump of samples, the wide one merges the two groups into one hump.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

rng = np.random.default_rng(7)
x = np.r_[rng.normal(3.0, 0.55, 70), rng.normal(5.2, 0.7, 50)]
scott = gaussian_kde(x).factor            # n^(-1/5) for one dimension
g = np.linspace(0.5, 8.0, 400)
edges = np.arange(0.5, 8.01, 0.5)
counts, _ = np.histogram(x, edges)
dens = counts / (len(x) * 0.5)

with sx.doc("bg-kde-bandwidth", 660, 240):
    for i, (k, name) in enumerate([(1 / 3, "a third of Scott's"), (1, "Scott's rule"), (3, "three times Scott's")]):
        P = sx.Plot(20 + 215 * i, 34, 190, 150, (0.5, 8.0), (0, 0.62))
        for a, b, d in zip(edges[:-1], edges[1:], dens):
            if d > 0:
                sx.rect(P.X(a), P.Y(d), P.X(b) - P.X(a), P.Y(0) - P.Y(d), fill="#EEF1FB", stroke="#FFFFFF", width=0.6)
        sx.line(P.X(0.5), P.Y(0), P.X(8.0), P.Y(0), stroke=DIM, width=0.8)
        for xi in x:
            sx.line(P.X(xi), P.Y(0) + 3, P.X(xi), P.Y(0) + 9, stroke=DIM, width=0.5, opacity=60)
        f = gaussian_kde(x, bw_method=scott * k)(g)
        P.line(g, f, col=ORANGE if k == 1 else BLUE, w=1.8)
        sx.text(name, P.x0 + P.w / 2, 212, 13, INK, anchor="center")
        h = scott * k * x.std(ddof=1)
        sx.tex(f"$h = {h:.2f}$", P.x0 + P.w / 2, 232, 13, DIM, anchor="center")
