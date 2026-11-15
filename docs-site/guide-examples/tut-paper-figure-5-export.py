import csv
import os

import numpy as np
from scipy import stats
from scipy.ndimage import gaussian_filter1d
from scipy.optimize import curve_fit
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

# ---- step 4: the house style, in one place: palette, type sizes as printed, line weights
INK, MUTED = "#212529", "#6C757D"
COLOUR = {"Vehicle": "#868E96", "Agonist": "#C2255C", "Agonist + antagonist": "#1971C2"}
LABEL, TICK, LETTER = 7, 6.5, 9                       # pt: axis titles, numbers, panel letters
LINE, THIN = 1.1, 0.6                                 # pt: data lines, error bars and brackets

def axis_titles(p, xl, yl, dy=20, dx=26):             # titles centred on their axes
    if xl:
        sx.tex(xl, p.x0 + p.w / 2, p.y0 + p.h + dy, LABEL, INK, anchor="center")
    sx.rotate(lambda: sx.tex(yl, p.x0 - dx, p.y0 + p.h / 2, LABEL, INK, anchor="center", valign="middle"), -90)()

def stars(p):
    return "***" if p < 1e-3 else "**" if p < 1e-2 else "*" if p < 0.05 else "n.s."

W, H = 519, 200                                       # 183 x 70.6 mm: the width of a double-column figure
with sx.doc("tut-paper-figure-5-export", W, H):
    # ---- step 2: (a) the mean of each condition with its 95 % confidence band
    a = sx.Plot(40, 26, 200, 128, xlim=(0, 30), ylim=(-8, 56))
    a.frame(xt=[(v, f"${v}$") for v in (0, 10, 20, 30)], yt=[(v, f"${v}$") for v in (0, 20, 40)], grid=False,
            size=TICK)
    for name, F in traces.items():
        n = len(F)                                    # cells; the band is the t interval of the mean
        m, ci = F.mean(0), stats.t.ppf(0.975, n - 1) * F.std(0, ddof=1) / np.sqrt(n)
        a.area(t, m - ci, m + ci, COLOUR[name], op=22)
        a.line(t, m, col=COLOUR[name], w=LINE)
    a.lines([([2, 2], [-8, 56])], col=MUTED, w=0.5, dash=[2, 1.5])
    a.text("agonist", 2.6, 52, size=TICK, col=MUTED)
    sx.legend([(n, COLOUR[n], "line") for n, _ in CONDITIONS], 40, 13, size=TICK, row=True)
    axis_titles(a, "Time (min)", r"$\Delta R/R_0$ (\%)")

    # ---- step 3: an inset on the onset, (b) the peaks with statistics, (c) the dose-response
    a.lines([([1.5, 5, 5, 1.5, 1.5], [-5, -5, 45, 45, -5])], col=MUTED, w=0.5)     # the region the inset shows
    z = sx.Plot(158, 32, 74, 44, xlim=(1.5, 5), ylim=(-5, 45))
    sx.rect(z.x0 - 20, z.y0 - 6, z.w + 26, z.h + 18, fill="#FFFFFF", stroke=None)   # a plate under the inset
    z.frame(xt=[(2, "$2$"), (3, "$3$"), (4, "$4$"), (5, "$5$")], yt=[(0, "$0$"), (40, "$40$")], grid=False,
            box=True, size=5.5)
    k = (t >= 1.5) & (t <= 5)
    for name, F in traces.items():
        z.line(t[k], F.mean(0)[k], col=COLOUR[name], w=0.9)
        z.dots(t[k], F.mean(0)[k], r=0.9, col=COLOUR[name])

    b = sx.Plot(300, 26, 82, 128, xlim=(-0.6, 2.6), ylim=(0, 72))
    b.frame(xt=[(i, "") for i in range(3)], yt=[(v, f"${v}$") for v in (0, 20, 40, 60)], grid=False, size=TICK)
    peaks = {n: F[:, t > 2].max(1) for n, F in traces.items()}
    for i, (name, pk) in enumerate(peaks.items()):
        m, sem = pk.mean(), pk.std(ddof=1) / np.sqrt(pk.size)
        b.bars([i], [m], width=0.62, col=COLOUR[name], opacity=30, labels=False)
        b.lines([([i, i], [m - sem, m + sem]), ([i - 0.12, i + 0.12], [m + sem, m + sem])], col=INK, w=THIN)
        b.dots(i + rng.uniform(-0.17, 0.17, pk.size), pk, r=1.2, col=COLOUR[name])
    for (i, j, y) in [(0, 1, 58), (1, 2, 66)]:                       # Welch's t-test for each bracket
        p = stats.ttest_ind(peaks[CONDITIONS[i][0]], peaks[CONDITIONS[j][0]], equal_var=False).pvalue
        b.lines([([i, i, j, j], [y - 2, y, y, y - 2])], col=INK, w=THIN)
        b.text(stars(p), (i + j) / 2, y + 1, size=TICK, anchor="center")
    for i, lab in enumerate(["Veh.", "Ago.", "Ago.+Ant."]):
        b.text(lab, i, -7, size=TICK, anchor="center", col=MUTED)
    axis_titles(b, "", r"Peak $\Delta R/R_0$ (\%)")

    hill = lambda lc, top, lec, n: top / (1 + 10 ** ((lec - lc) * n))       # lc = log10 of the concentration
    (top, lec, n), _ = curve_fit(hill, np.log10(dc), dy, p0=(40, -7.5, 1))
    c = sx.Plot(420, 26, 90, 128, xlim=(-10.3, -4.7), ylim=(-4, 48))
    c.frame(xt=[(v, f"$10^{{{v}}}$") for v in (-10, -8, -6)], yt=[(v, f"${v}$") for v in (0, 20, 40)], grid=False,
            size=TICK)
    g = np.linspace(-10.3, -4.7, 200)
    c.line(g, hill(g, top, lec, n), col=COLOUR["Agonist"], w=LINE)
    levels = np.unique(dc)
    mean = np.array([dy[dc == v].mean() for v in levels])
    sem = np.array([dy[dc == v].std(ddof=1) / np.sqrt((dc == v).sum()) for v in levels])
    c.lines([([x, x], [mi - si, mi + si]) for x, mi, si in zip(np.log10(levels), mean, sem)], col=INK, w=THIN)
    c.dots(np.log10(levels), mean, r=1.5, col=INK)
    c.lines([([lec, lec], [-4, top / 2])], col=MUTED, w=0.5, dash=[2, 1.5])
    c.text(rf"$\mathrm{{EC}}_{{50}} = {10 ** lec * 1e9:.0f}$ nM", lec + 0.2, 3, size=TICK, col=MUTED)
    axis_titles(c, "Agonist (M)", r"Peak $\Delta R/R_0$ (\%)")

    for letter, p in [("a", a), ("b", b), ("c", c)]:  # panel letters, all at one offset from their plots
        sx.tex(rf"\textbf{{{letter}}}", p.x0 - 34, 12, LETTER, INK)

    # ---- step 4: the layout check: no label overlaps, is crossed, is covered or runs off the page
    assert sx.check() == [], sx.check()

    # ---- step 5: the file for the journal: PDF/X-4, type as outlines, at its printed size
    out = sx.session().ex("document.exportPdf", path=os.path.abspath("figure-1.pdf"), standard="pdfX4")
    print(f"figure-1.pdf: {W / 72 * 25.4:.0f} x {H / 72 * 25.4:.1f} mm, {out['bytes']} bytes", out["warnings"])
