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

# ---- step 2: every file, the same way: one PDF per strain in figs/, the fits in one table, the check's messages
figs = Path("figs")
results = [growth_figure(path, out=str(figs)) for path in sorted(plates.glob("*.csv"))]
with open("growth-summary.csv", "w", newline="") as f:
    w = csv.DictWriter(f, ["strain", "K", "mu", "lag", "mu_err"], extrasaction="ignore")
    w.writeheader()
    w.writerows(results)
problems = [(r["strain"], m) for r in results for m in r["issues"]]
print(len(results), "figures,", len(problems), "layout problems")
assert not problems, problems

# one overview: the top growth rate of every strain, fastest first, with the fit's 95 % interval
ranked = sorted(results, key=lambda r: r["mu"], reverse=True)
s = STYLE
with sx.doc("tut-batch-overview", 252, 356):
    p = sx.Plot(52, 26, 186, 300, xlim=(0, 0.3), ylim=(40.5, 0.5))
    p.frame(xt=[(v, f"${v:g}$") for v in (0, 0.1, 0.2, 0.3)], yt=[], grid="x", size=s["tick"])
    for i, r in enumerate(ranked, start=1):
        p.lines([([r["mu"] - 1.96 * r["mu_err"], r["mu"] + 1.96 * r["mu_err"]], [i, i])], col=s["reps"], w=1.2)
        sx.tex(r["strain"], 48, float(p.Y(i)) + 2, 5.5, s["muted"], anchor="right")
    p.dots([r["mu"] for r in ranked], np.arange(1, 41), r=1.4, col=s["accent"])
    sx.tex(r"Top growth rate $\mu_\mathrm{max}$ (h$^{-1}$)", 145, 350, s["label"], s["ink"], anchor="center")
    sx.tex(r"\textbf{40 strains, fastest first}", 52, 14, s["label"], s["ink"])

# ---- step 3: the files for submission, made by an engine driven over the control protocol
import json
import os
import subprocess

cli = os.environ.get("SPLINX_CLI", "splinx-cli")
engine = subprocess.Popen([cli, "serve", "--stdio"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

def request(method, **params):
    engine.stdin.write(json.dumps({"id": 1, "method": method, "params": params}) + "\n")
    engine.stdin.flush()
    reply = json.loads(engine.stdout.readline())
    if not reply["ok"]:
        raise RuntimeError(reply["error"])
    return reply["result"]

def ex(command, **params):
    return {"method": "engine.execute", "params": {"command": command, "params": params}}

submit = Path("submission").resolve()
submit.mkdir(exist_ok=True)
calls = []
for pdf in sorted(figs.glob("strain-*.pdf")):        # each figure reopens editable from its own PDF
    calls += [ex("document.open", path=str(pdf.resolve())),
              ex("document.exportPdf", path=str(submit / f"{pdf.stem}.pdf"), standard="pdfX4"),
              ex("document.export", path=str(submit / f"{pdf.stem}.png"), ppi=300, background="white"),
              ex("file.close")]
done = request("batch", calls=calls, label="Export for submission")
failed = [r.get("error") for r in done["results"] if not r["ok"]]
warned = [w for r in done["results"] if r["ok"] and r["result"] for w in r["result"].get("warnings", [])]
print(len(calls), "calls,", len(failed), "failed,", len(warned), "warnings")
assert not failed, failed
engine.stdin.close()
engine.wait()

# ---- step 4: a contact sheet of the files as they will be sent, slow growers outlined for a second look
from PIL import Image

COLS, TW, TH, GAP = 5, 120, 120 * 150 / 252, 8
slow = {r["strain"] for r in results if r["mu"] < 0.08}
rows = (len(results) + COLS - 1) // COLS
W, H = 2 * 16 + COLS * TW + (COLS - 1) * GAP, 44 + rows * (TH + GAP)
with sx.doc("tut-batch-4-contact-sheet", W, H):
    sx.tex(r"\textbf{Growth curves, 40 strains}", 16, 20, 8, s["ink"])
    sx.legend([(r"$\mu_\mathrm{max} < 0.08$ h$^{-1}$: check", "#E8590C", "box")], W - 130, 20, size=6.5)
    for k, png in enumerate(sorted(submit.glob("strain-*.png"))):
        x, y = 16 + (k % COLS) * (TW + GAP), 34 + (k // COLS) * (TH + GAP)
        im = Image.open(png).convert("RGB")
        im = im.resize((int(TW * 3), int(TH * 3)), Image.LANCZOS)    # 3 px per pt: sharp on screen, small file
        sx.image(np.asarray(im), x, y, TW, TH, name=png.stem, smooth=True)
        flagged = png.stem in slow
        sx.rect(x, y, TW, TH, fill=None, stroke="#E8590C" if flagged else "#DEE2E6", width=1.2 if flagged else 0.5)
