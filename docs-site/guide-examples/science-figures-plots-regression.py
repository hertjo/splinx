import numpy as np
from splinx import draw as sx

# Kleiber's law: resting metabolic rate B against body mass M, three groups, fitted on log axes
rng = np.random.default_rng(3)
TAXA = [("Mammals", 70, (-2.0, 3.5), 0.00, "#3B5BDB"),
        ("Birds", 45, (-2.0, 1.2), 0.12, "#E8590C"),
        ("Reptiles", 35, (-1.5, 2.5), -0.75, "#2B8A3E")]
xs, ys = [], []
for name, n, (lo, hi), shift, col in TAXA:
    logM = rng.uniform(lo, hi, n)
    xs.append(logM)
    ys.append(0.55 + shift + 0.75 * logM + rng.normal(0, 0.12, n))

# ordinary least squares on the endotherms, with the 95 % confidence band of the mean
x, y = np.r_[xs[0], xs[1]], np.r_[ys[0], ys[1]]
X = np.c_[np.ones_like(x), x]
beta, res, *_ = np.linalg.lstsq(X, y, rcond=None)
s2 = res[0] / (len(x) - 2)
cov = s2 * np.linalg.inv(X.T @ X)
r2 = 1 - res[0] / ((y - y.mean()) ** 2).sum()
g = np.linspace(-2.2, 3.7, 120)
G = np.c_[np.ones_like(g), g]
half = 1.98 * np.sqrt(np.einsum("ij,jk,ik->i", G, cov, G))

decades = lambda a, b: [(k, rf"$10^{{{k}}}$") for k in range(a, b + 1)]   # log axes: one tick per decade

with sx.doc("science-figures-plots-regression", 360, 300):
    top = sx.Plot(56, 28, 270, 168, xlim=(-2.2, 3.7), ylim=(-2.4, 3.8))
    top.frame(xt=[(k, "") for k in range(-2, 4)], yt=decades(-2, 3), grid=True)
    top.area(g, beta[0] + beta[1] * g - half, beta[0] + beta[1] * g + half, "#495057", op=18)
    top.line(g, beta[0] + beta[1] * g, col="#212529", w=1.0)
    for (name, *_, col), lx, ly in zip(TAXA, xs, ys):
        top.dots(lx, ly, r=1.7, col=col, opacity=80)
    key = lambda: sx.legend([(name, col, "dot") for name, *_, col in TAXA], 64, 42)
    sx.backdrop(key, pad=4)          # a white plate keeps the grid lines out of the legend
    key()
    top.text(rf"$B = {10 ** beta[0]:.2f}\,M^{{{beta[1]:.2f} \pm {1.98 * np.sqrt(cov[1, 1]):.2f}}}$", 3.5, -1.4,
             size=7.5, anchor="right", bg="#FFFFFF")
    top.text(rf"$R^2 = {r2:.3f},\ n = {len(x)}$", 3.5, -2.0, size=6.5, anchor="right", col="#495057", bg="#FFFFFF")
    sx.rotate(lambda: sx.tex("Metabolic rate (W)", 22, 112, 7.5, anchor="center", valign="middle"), -90)()

    # residuals of the endotherms against the fit, on the same mass axis
    bot = sx.Plot(56, 214, 270, 50, xlim=(-2.2, 3.7), ylim=(-0.4, 0.4))
    bot.frame(xt=decades(-2, 3), yt=[(-0.3, "$-0.3$"), (0, "$0$"), (0.3, "$0.3$")], grid="y")
    bot.line([-2.2, 3.7], [0, 0], col="#212529", w=0.6, dash=[3, 2])
    for (name, *_, col), lx, ly in list(zip(TAXA, xs, ys))[:2]:
        bot.dots(lx, ly - beta[0] - beta[1] * lx, r=1.4, col=col, opacity=80)
    sx.rotate(lambda: sx.tex("Residual", 22, 239, 7.5, anchor="center", valign="middle"), -90)()
    sx.tex("Body mass (kg)", 191, 292, 7.5, anchor="center")
