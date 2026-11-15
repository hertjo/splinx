import numpy as np
from scipy.optimize import curve_fit
from splinx import draw as sx

# a leaky integrate-and-fire neuron driven by noisy current: four views of the same simulation
rng = np.random.default_rng(4)
dt, T = 1e-4, 2.0
def lif(I, n_trials=1, tau=0.02, v_th=1.0, sigma=0.35):
    trains = []
    for _ in range(n_trials):
        v, spikes = 0.0, []
        noise = rng.normal(0, sigma * np.sqrt(dt / tau), int(T / dt))
        for k in range(int(T / dt)):
            v += dt / tau * (I - v) + noise[k]
            if v >= v_th:
                spikes.append(k * dt)
                v = 0.0
        trains.append(np.array(spikes))
    return trains

trials = lif(1.15, n_trials=30)
currents = np.linspace(0.6, 2.0, 15)
rates = np.array([np.mean([len(s) / T for s in lif(I, 6)]) for I in currents])
isi = np.concatenate([np.diff(s) for s in trials]) * 1e3
f_I = lambda I, a, I0, b: a * np.clip(I - I0, 0, None) ** b
popt, _ = curve_fit(f_I, currents, rates, p0=(60, 0.8, 0.6), bounds=([0, 0, 0.1], [500, 1.2, 2]))

INK, BLUE, ORANGE = "#212529", "#3B5BDB", "#E8590C"
FS = 8          # tick numbers; axis titles are drawn 1 pt larger
W, H = 480, 330
panels = {"a": (44, 26, 180, 110), "b": (290, 26, 164, 110), "c": (44, 196, 180, 100), "d": (290, 196, 164, 100)}

with sx.doc("science-figures-multi-panel", W, H):
    # one label per panel, all at the same offset from their plot box
    for name, (x, y, w, h) in panels.items():
        sx.tex(rf"\textbf{{{name}}}", x - 38, y - 10, 12)

    a = sx.Plot(*panels["a"], xlim=(0, 1), ylim=(0, 31))
    a.frame(xt="auto", yt=[(1, "$1$"), (10, "$10$"), (20, "$20$"), (30, "$30$")], grid=False, xl=r"$t$ (s)",
            yl="Trial", size=FS)
    a.lines([([s, s], [i + 0.6, i + 1.4]) for i, tr in enumerate(trials) for s in tr[tr < 1]], col=INK, w=0.5)

    b = sx.Plot(*panels["b"], xlim=(0, 1), ylim=(0, 75))
    edges = np.arange(0, 1.0001, 0.02)
    psth = np.histogram(np.concatenate(trials), edges)[0] / (len(trials) * 0.02)
    b.frame(xt="auto", yt="auto", grid="y", xl=r"$t$ (s)", yl=r"Rate (s$^{-1}$)", size=FS)
    b.steps(edges, psth, col=BLUE, w=0.8, fill=BLUE, fill_op=25)
    mean = len(np.concatenate(trials)) / (len(trials) * T)
    b.line([0, 1], [mean, mean], col=ORANGE, w=1.0, dash=[3, 2])
    b.text(rf"mean ${mean:.0f}$ s$^{{-1}}$", 0.98, 62, size=9, col=ORANGE, anchor="right", bg="#FFFFFF")

    c = sx.Plot(*panels["c"], xlim=(0, 120), ylim=(0, 0.035))
    h, e = np.histogram(isi, np.arange(0, 121, 4), density=True)
    c.frame(xt="auto", yt=[(0, "$0$"), (0.01, "$0.01$"), (0.02, "$0.02$"), (0.03, "$0.03$")], grid="y",
            xl="ISI (ms)", yl="Density", size=FS)
    c.steps(e, h, col=INK, w=0.6, fill="#ADB5BD", fill_op=60)
    cv = isi.std() / isi.mean()
    c.text(rf"$\mathrm{{CV}} = {cv:.2f}$", 115, 0.03, size=9, anchor="right")

    d = sx.Plot(*panels["d"], xlim=(0.5, 2.1), ylim=(0, 100))
    d.frame(xt="auto", yt="auto", grid=True, xl=r"$I$", yl=r"Rate (s$^{-1}$)", size=FS)
    g = np.linspace(0.5, 2.1, 200)
    d.line(g, f_I(g, *popt), col=ORANGE, w=1.2)
    d.dots(currents, rates, r=2, col=BLUE)
    d.text(rf"$r = a\,(I - I_0)^{{{popt[2]:.2f}}}$", 0.6, 82, size=9, bg="#FFFFFF")
