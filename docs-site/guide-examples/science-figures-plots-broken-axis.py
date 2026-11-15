import numpy as np
from splinx import draw as sx

# qPCR: fold change of five genes after 6 h and 24 h of treatment (mean ± s.d., n = 4 replicates)
rng = np.random.default_rng(5)
genes = ["Fos", "Egr1", "Jun", "Atf3", "Gapdh"]
true = {"6 h": [28.0, 6.1, 3.2, 4.4, 1.0], "24 h": [3.1, 2.2, 4.8, 33.5, 1.0]}
cols = {"6 h": "#3B5BDB", "24 h": "#E8590C"}

with sx.doc("science-figures-plots-broken-axis", 340, 210):
    # a cut y axis: the low part keeps its detail, the two large changes still fit
    B = sx.Broken(48, 26, 270, 150, xlim=(-0.6, 4.6), ylims=[(0, 8), (20, 40)], gap=7, ratios=[2, 1])
    B.frame(xt=[(i, "") for i in range(5)], yt="auto", grid="y")
    for k, (when, mu) in enumerate(true.items()):
        reps = np.array(mu)[:, None] * rng.lognormal(0, 0.12, (5, 4))
        m, s = reps.mean(1), reps.std(1)
        B.bars(np.arange(5), m, width=0.74, col=cols[when], group=(k, 2), labels=False, opacity=85)
        xk = np.arange(5) + (k - 0.5) * 0.37
        B.lines([([x, x], [lo, hi]) for x, lo, hi in zip(xk, m - s, m + s)], col="#212529", w=0.7)
        B.lines([([x - 0.07, x + 0.07], [hi, hi]) for x, hi in zip(xk, m + s)], col="#212529", w=0.7)
        B.dots(np.repeat(xk, 4) + rng.uniform(-0.05, 0.05, 20), reps.ravel(), r=0.9, col="#212529", opacity=70)
    base = B.parts[0]
    base.line([-0.6, 4.6], [1, 1], col="#868E96", w=0.6, dash=[3, 2])
    for i, gname in enumerate(genes):
        sx.tex(rf"\textit{{{gname}}}", float(base.X(i)), 190, 7, anchor="center")
    sx.legend([(w, c, "box") for w, c in cols.items()] + [("no change", "#868E96", "dash")], 150, 16, row=True)
    sx.rotate(lambda: sx.tex(r"Fold change ($2^{-\Delta\Delta C_t}$)", 16, 101, 7.5, anchor="center",
                             valign="middle"), -90)()
