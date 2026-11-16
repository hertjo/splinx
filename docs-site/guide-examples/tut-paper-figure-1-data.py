import csv

import numpy as np
from scipy.ndimage import gaussian_filter1d
from splinx import draw as sx

# ---- step 1: the data, simulated here and written as CSV files, as an instrument would write them
rng = np.random.default_rng(11)
t = np.arange(0, 30.01, 0.25)                         # minutes; the agonist is added at t = 2
CONDITIONS = [("Vehicle", 0.0), ("Agonist", 38.0), ("Agonist + antagonist", 15.0)]
with open("timecourse.csv", "w", newline="") as f:    # 3 conditions x 8 cells, a cAMP biosensor's ratio
    w = csv.writer(f)
    w.writerow(["condition", "cell", "time_min", "dR_R0_pct"])
    for name, amp in CONDITIONS:
        for cell in range(1, 9):
            on = np.clip(t - 2, 0, None)
            clean = rng.lognormal(0, 0.25) * amp * (1 - np.exp(-on / 0.6)) * np.exp(-on / 12)
            trace = clean + gaussian_filter1d(rng.normal(0, 4, t.size), 1.5)
            w.writerows([name, cell, f"{ti:g}", f"{yi:.3f}"] for ti, yi in zip(t, trace))
with open("dose.csv", "w", newline="") as f:          # the peak at 11 concentrations, 3 wells each
    w = csv.writer(f)
    w.writerow(["conc_M", "replicate", "peak_pct"])
    for c in 10.0 ** np.arange(-10, -4.99, 0.5):
        for r in range(1, 4):
            w.writerow([f"{c:.3g}", r, f"{40 / (1 + (3e-8 / c) ** 1.1) + rng.normal(0, 2.2):.3f}"])

def load(path):
    with open(path) as f:
        return list(csv.DictReader(f))

rows = load("timecourse.csv")
traces = {name: np.array([[float(r["dR_R0_pct"]) for r in rows if r["condition"] == name and r["cell"] == str(c)]
                          for c in range(1, 9)]) for name, _ in CONDITIONS}
dose = load("dose.csv")
dc = np.array([float(r["conc_M"]) for r in dose])
dy = np.array([float(r["peak_pct"]) for r in dose])
print(len(rows), "rows,", {k: v.shape for k, v in traces.items()}, len(dose), "dose rows")

# a quick look at every cell before any statistics: one thin line per cell, one colour per condition
COL = {"Vehicle": "#868E96", "Agonist": "#E8590C", "Agonist + antagonist": "#3B5BDB"}
with sx.doc("tut-paper-figure-1-data", 300, 190):
    p = sx.Plot(36, 26, 250, 130, xlim=(0, 30), ylim=(-15, 70))
    p.frame(xt="auto", yt="auto", grid="y")
    for name, F in traces.items():
        for trace in F:
            p.line(t, trace, col=COL[name], w=0.4)
    sx.legend([(n, COL[n], "line") for n in traces], 36, 14, row=True)
    sx.tex("Time (min)", 161, 180, 7.5, anchor="center")
    sx.rotate(lambda: sx.tex(r"$\Delta R/R_0$ (\%)", 12, 91, 7.5, anchor="center", valign="middle"), -90)()
