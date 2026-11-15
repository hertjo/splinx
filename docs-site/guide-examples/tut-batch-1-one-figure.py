import csv
from pathlib import Path

import numpy as np
from scipy.optimize import curve_fit
from splinx import draw as sx

# ---- step 1: a folder of plate-reader exports, one CSV per strain (simulated here)
plates = Path("plates")
plates.mkdir(exist_ok=True)
rng = np.random.default_rng(3)
hours = np.arange(0, 24.01, 0.5)

def logistic(t, K, mu, lag):                         # Zwietering's logistic: plateau K, top rate mu, lag time
    return K / (1 + np.exp(4 * mu / K * (lag - t) + 2))

for k in range(1, 41):
    K, mu, lag = rng.uniform(0.6, 1.4), rng.uniform(0.05, 0.25), rng.uniform(1, 6)
    with open(plates / f"strain-{k:02d}.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["time_h", "od600_rep1", "od600_rep2", "od600_rep3"])
        for t in hours:
            w.writerow([t] + [f"{0.04 + logistic(t, K, mu, lag) * rng.normal(1, 0.03) + rng.normal(0, 0.008):.4f}"
                              for _ in range(3)])

def read(path):
    with open(path) as f:
        rows = list(csv.reader(f))[1:]
    data = np.array(rows, float)
    return data[:, 0], data[:, 1:] - 0.04           # time, replicates minus the blank well

def fit(t, reps):
    tt, yy = np.repeat(t, reps.shape[1]), reps.ravel()
    p, cov = curve_fit(logistic, tt, yy, p0=(1.0, 0.1, 3.0), bounds=([0.05, 0.001, 0], [3, 2, 20]))
    return p, np.sqrt(np.diag(cov))

# ---- the style every figure shares: sizes in pt, one accent, fixed axes so figures compare
STYLE = dict(W=252, H=150, ink="#212529", muted="#6C757D", accent="#0C8599", reps="#ADB5BD", label=7, tick=6.5)

def growth_figure(path, out=None, name=None):
    t, reps = read(path)
    (K, mu, lag), err = fit(t, reps)
    s = STYLE
    with sx.doc(name or path.stem, s["W"], s["H"], out=out):
        p = sx.Plot(34, 22, 200, 96, xlim=(0, 24), ylim=(0, 1.6))
        p.frame(xt=[(v, f"${v}$") for v in (0, 6, 12, 18, 24)], yt=[(v, f"${v:g}$") for v in (0, 0.5, 1, 1.5)],
                grid="y", size=s["tick"])
        p.dots(np.repeat(t, 3), reps.ravel(), r=0.9, col=s["reps"])
        g = np.linspace(0, 24, 300)
        p.line(g, logistic(g, K, mu, lag), col=s["accent"], w=1.1)
        ti = lag + K / (2 * mu)                        # the inflection, where the rate is mu
        p.line([lag, ti + K / (2 * mu)], [0, K], col=s["accent"], w=0.5, dash=[2, 1.5])
        sx.tex(rf"\textbf{{{path.stem}}}", 34, 12, s["label"], s["ink"])
        sx.tex(rf"$\mu_\mathrm{{max}} = {mu:.3f}$ h$^{{-1}}$, $\lambda = {lag:.1f}$ h", 234, 12, s["tick"],
               s["muted"], anchor="right")
        sx.tex("Time (h)", 134, 142, s["label"], s["ink"], anchor="center")
        sx.rotate(lambda: sx.tex(r"OD$_{600}$", 12, 70, s["label"], s["ink"], anchor="center", valign="middle"),
                  -90)()
        issues = sx.check()
    return {"strain": path.stem, "K": K, "mu": mu, "lag": lag, "mu_err": err[1], "issues": issues}

print(len(list(plates.glob("*.csv"))), "files")
print(growth_figure(plates / "strain-01.csv", name="tut-batch-1-one-figure"))
