import csv
from pathlib import Path

import numpy as np
from splinx import draw as sx

# Three result files, standing in for a folder of your own CSVs
data = Path("results")
data.mkdir(exist_ok=True)
rng = np.random.default_rng(1)
for name, k in [("run-a", 0.9), ("run-b", 0.6), ("run-c", 0.35)]:
    with open(data / f"{name}.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["epoch", "loss"])
        for e in range(1, 41):
            w.writerow([e, round(2.2 * np.exp(-k * e / 10) + 0.1 + 0.03 * rng.standard_normal(), 4)])


def read(path):
    rows = list(csv.DictReader(open(path)))
    return np.array([float(r["epoch"]) for r in rows]), np.array([float(r["loss"]) for r in rows])


def loss_plot(P, x, y, col):
    P.line(x, y, col=col, w=1.3)


ticks = dict(xt=[(v, str(v)) for v in (0, 10, 20, 30, 40)], yt=[(v, f"{v:g}") for v in (0, 1, 2)], grid="y")
colours = ["#3B5BDB", "#E8590C", "#2F9E44"]

# one figure per file, named after it: figs/run-a.pdf, figs/run-b.pdf, …
files = sorted(data.glob("*.csv"))
for path, col in zip(files, colours):
    with sx.doc(path.stem, 241, 150):
        P = sx.Plot(34, 14, 195, 110, (0, 40), (0, 2.4))
        P.frame(**ticks, yl="Loss")
        loss_plot(P, *read(path), col)
        sx.tex("Epoch", 131, 145, 7.5, anchor="center")

# and all of them together, with a legend
with sx.doc("automate-recipes-folder", 241, 150):
    P = sx.Plot(34, 14, 195, 110, (0, 40), (0, 2.4))
    P.frame(**ticks, yl="Loss")
    for path, col in zip(files, colours):
        loss_plot(P, *read(path), col)
    sx.legend([(p.stem, c, "line") for p, c in zip(files, colours)], 170, 26)
    sx.tex("Epoch", 131, 145, 7.5, anchor="center")
