import numpy as np
from scipy.optimize import curve_fit
from splinx import draw as sx

# The tutorial's plate data (same seed and order as its script, values rounded as in its CSV files), fitted with
# Zwietering's logistic. (a) strain-01 with the geometry of the parameters: the plateau K, the tangent at the
# inflection t_m whose slope is mu_max, and the lag lambda where that tangent meets zero; strain-40, which is still
# rising at 24 h, in grey. (b) The joint 95 % confidence regions of K and mu_max for both strains, from the
# covariance sigma^2 (J^T J)^-1 of the fit, as percentage deviations from the estimates.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(3)
hours = np.arange(0, 24.01, 0.5)


def logistic(t, K, mu, lag):
    return K / (1 + np.exp(4 * mu / K * (lag - t) + 2))


fits = {}
for k in range(1, 41):
    K, mu, lag = rng.uniform(0.6, 1.4), rng.uniform(0.05, 0.25), rng.uniform(1, 6)
    reps = np.array([[float(f"{0.04 + logistic(t, K, mu, lag) * rng.normal(1, 0.03) + rng.normal(0, 0.008):.4f}")
                      for _ in range(3)] for t in hours]) - 0.04
    if k in (1, 40):
        p, cov = curve_fit(logistic, np.repeat(hours, 3), reps.ravel(), p0=(1.0, 0.1, 3.0),
                           bounds=([0.05, 0.001, 0], [3, 2, 20]))
        fits[k] = (reps, p, cov)

with sx.doc("bg-growth-fit", 660, 272):
    P = sx.Plot(48, 22, 330, 196, (0, 24), (0, 1.2))
    P.frame(xt=[(v, f"${v}$") for v in (0, 12, 24)] + [(v, "") for v in (6, 18)], yt=[(v, f"${v:g}$") for v in (0, 0.5, 1)],
            grid=False, size=12)
    g = np.linspace(0, 24, 400)
    reps, (K4, mu4, lag4), _ = fits[40]
    P.dots(np.repeat(hours, 3), reps.ravel(), r=1.1, col=FAINT)
    P.line(g, logistic(g, K4, mu4, lag4), col=DIM, w=1.2)
    sx.text("strain-40", P.X(24) - 2, P.Y(logistic(24, K4, mu4, lag4)) - 9, 12, DIM, anchor="right")
    reps, (K, mu, lag), _ = fits[1]
    tm = lag + K / (2 * mu)
    sx.line(P.x0, P.Y(K), P.x0 + P.w, P.Y(K), stroke=DIM, width=0.8, dash=[3, 2])
    P.line([lag, lag + K / mu], [0, K], col=ORANGE, w=1.0)
    P.dots(np.repeat(hours, 3), reps.ravel(), r=1.1, col="#AEB6EE")
    P.line(g, logistic(g, K, mu, lag), col=BLUE, w=1.6)
    P.dots([tm], [K / 2], r=3.0, col=ORANGE)
    P.dots([lag], [0], r=3.0, col=ORANGE)
    sx.line(P.X(tm), P.Y(K / 2), P.X(tm), P.Y(0), stroke=FAINT, width=0.8, dash=[2, 2])
    sx.tex(r"$\lambda$", P.X(lag), P.Y(0) + 19, 13, ORANGE, anchor="center")
    sx.tex(r"$t_m$", P.X(tm), P.Y(0) + 19, 13, DIM, anchor="center")
    sx.tex(rf"slope $\mu_{{\max}} = {mu:.3f}$ h$^{{-1}}$", P.X(12.5), P.Y(0.42), 12, ORANGE)
    sx.tex(rf"$K = {K:.2f}$", P.x0 + 6, P.Y(K) - 7, 12, DIM)
    sx.text("strain-01", P.X(24) - 2, P.Y(K) + 17, 12, BLUE, anchor="right")
    sx.text("hours", P.x0 + P.w + 6, P.y0 + P.h + 4, 12, DIM)
    sx.text("(a) the parameters on the curve", P.x0 + P.w / 2, 264, 13, DIM, anchor="center")

    Q = sx.Plot(450, 22, 160, 196, (-4.5, 4.5), (-4.5, 4.5))
    Q.frame(xt=[(v, f"${v}$") for v in (-4, 0, 4)], yt=[(v, f"${v}$") for v in (-4, 0, 4)], grid=False, size=12)
    sx.line(Q.X(0), Q.y0, Q.X(0), Q.y0 + Q.h, stroke=FAINT, width=0.6)
    sx.line(Q.x0, Q.Y(0), Q.x0 + Q.w, Q.Y(0), stroke=FAINT, width=0.6)
    a = np.linspace(0, 2 * np.pi, 200)
    r95 = np.sqrt(5.991)                              # chi-square, 2 degrees of freedom, 95 %
    for k, col in ((40, DIM), (1, BLUE)):
        _, p, cov = fits[k]
        C = cov[:2, :2] / np.outer(p[:2], p[:2]) * 1e4  # in percent squared
        L = np.linalg.cholesky(C)
        e = r95 * L @ np.vstack([np.cos(a), np.sin(a)])
        pts = [(float(Q.X(x)), float(Q.Y(y))) for x, y in e.T]
        sx.poly(pts, closed=True, fill=col, opacity=12, stroke=None)
        sx.poly(pts, closed=True, fill=None, stroke=col, width=1.3)
    sx.text("strain-40", Q.X(1.6), Q.Y(-3.4), 12, DIM)
    sx.text("strain-01", Q.X(0.9), Q.Y(3.4), 12, BLUE)
    sx.tex(r"$K$ (\%)", Q.x0 + Q.w + 6, Q.y0 + Q.h + 4, 12, DIM)
    sx.tex(r"$\mu_{\max}$ (\%)", Q.x0 + 6, Q.y0 + 6, 12, INK)
    sx.text("(b) joint 95 % regions", Q.x0 + Q.w / 2, 264, 13, DIM, anchor="center")
