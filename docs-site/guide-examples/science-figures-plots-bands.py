import numpy as np
from scipy.ndimage import gaussian_filter1d
from splinx import draw as sx

# calcium imaging: 40 cells per condition, a 1 s stimulus at t = 0
rng = np.random.default_rng(7)
t = np.linspace(-1, 4, 251)
GROUPS = [("Control", 62, 1.2, "#3B5BDB"), ("Drug A", 41, 0.9, "#E8590C"), ("Drug B", 24, 1.6, "#2B8A3E")]

def cells(amp, tau, n=40):
    on = np.clip(t, 0, None)
    gain = rng.lognormal(0, 0.3, (n, 1))
    clean = gain * amp * (1 - np.exp(-on / 0.15)) * np.exp(-on / tau) * (t > 0)
    return clean + gaussian_filter1d(rng.normal(0, 6, (n, t.size)), 2, axis=1)

def axis_titles(p, xl, yl):                     # axis titles centred on their axes
    if xl:
        sx.tex(xl, p.x0 + p.w / 2, p.y0 + p.h + 22, 7.5, anchor="center")
    sx.rotate(lambda: sx.tex(yl, p.x0 - 30, p.y0 + p.h / 2, 7.5, anchor="center", valign="middle"), -90)()

with sx.doc("science-figures-plots-bands", 480, 200):
    # (a) mean trace with a 95 % confidence band
    a = sx.Plot(50, 24, 250, 136, xlim=(-1, 4), ylim=(-10, 50))
    a.area(np.array([0.0, 1.0]), np.array([-10.0, -10.0]), np.array([50.0, 50.0]), "#F1F3F5")
    a.frame(xt="auto", yt="auto", grid="y")
    peaks = []
    for name, amp, tau, col in GROUPS:
        F = cells(amp, tau)
        m, sem = F.mean(0), F.std(0) / np.sqrt(len(F))
        a.area(t, m - 1.96 * sem, m + 1.96 * sem, col, op=25)
        a.line(t, m, col=col, w=1.2)
        peaks.append(F[:, (t > 0) & (t < 1)].max(1))
    a.text("stimulus", 0.5, 44, col="#6B7080", anchor="center")
    sx.legend([(n, c, "line") for n, *_, c in GROUPS], 150, 12, row=True)   # above the data, never over it
    axis_titles(a, "Time from stimulus onset (s)", r"$\Delta F/F_0$ (\%)")

    # (b) the peak of every cell, with mean and s.d.
    b = sx.Plot(372, 24, 96, 136, xlim=(-0.6, 2.6), ylim=(0, 120))
    b.frame(xt=[(i, "") for i in range(3)], yt="auto", grid="y")
    for i, ((name, *_, col), pk) in enumerate(zip(GROUPS, peaks)):
        jitter = rng.uniform(-0.18, 0.18, pk.size)
        b.dots(i + jitter, pk, r=1.3, col=col, opacity=55)
        m, s = pk.mean(), pk.std()
        b.lines([([i - 0.3, i + 0.3], [m, m]), ([i, i], [m - s, m + s])], col="#212529", w=1.0)
        b.text(name, i, -12, anchor="center")
    for (i, j, y, stars) in [(0, 1, 92, "***"), (0, 2, 108, "***")]:      # Welch t-tests, bracketed
        b.lines([([i, i, j, j], [y - 3, y, y, y - 3])], col="#212529", w=0.6)
        b.text(stars, (i + j) / 2, y + 1.5, anchor="center")
    axis_titles(b, None, r"Peak $\Delta F/F_0$ (\%)")

    sx.tex(r"\textbf{a}", 8, 14, 10)
    sx.tex(r"\textbf{b}", 330, 14, 10)
