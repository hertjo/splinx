import numpy as np
from splinx import draw as sx

# (a) a kymograph: a travelling calcium wave along a 60 µm line scan, with noise
rng = np.random.default_rng(2)
x, t = np.linspace(0, 60, 240), np.linspace(0, 4, 200)
T, Xg = np.meshgrid(t, x, indexing="ij")
front = 8 + 14 * T
wave = np.exp(-((Xg - front) / 4.0) ** 2) * (Xg < front + 6) + 0.45 * np.exp(-(front - Xg) / 12) * (Xg < front)
img = wave + rng.normal(0, 0.06, wave.shape)

# (b) a confusion matrix of a six-class cell classifier (rows: true class, normalised)
names = ["T", "B", "NK", "Mono", "DC", "Plt"]
C = np.array([[94, 3, 2, 1, 0, 0], [4, 90, 1, 3, 2, 0], [6, 1, 88, 3, 2, 0],
              [0, 1, 1, 91, 7, 0], [1, 3, 0, 14, 80, 2], [0, 0, 0, 1, 2, 97]]) / 100

MAGMA = [(0, "#000004"), (0.25, "#51127C"), (0.5, "#B63679"), (0.75, "#FB8861"), (1, "#FCFDBF")]
BLUES = [(0, "#F8F9FA"), (0.5, "#74C0FC"), (1, "#1B3A8C")]

with sx.doc("science-figures-fields-heatmap", 480, 220):
    a = sx.Plot(40, 26, 180, 160, xlim=(0, 60), ylim=(4, 0))          # time runs down, as in a line scan
    a.heat(img[::-1], -0.1, 1.1, MAGMA)
    a.frame(xt="auto", yt="auto", grid=False, box=True)
    a.text(r"$v = 14\ \mu$m s$^{-1}$", 44, 2.2, size=6.5, col="#FFFFFF")
    sx.colorbar(228, 26, 6, 160, -0.1, 1.1, MAGMA, ticks=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], label=r"$\Delta F/F_0$")
    sx.tex(r"Position ($\mu$m)", 130, 208, 7, anchor="center")
    sx.rotate(lambda: sx.tex("Time (s)", 18, 106, 7, anchor="center", valign="middle"), -90)()

    b = sx.Plot(316, 26, 150, 150, xlim=(0, 6), ylim=(0, 6))
    b.cells(C[::-1], 0, 1, BLUES, fmt=lambda v: f"${100 * v:.0f}$" if v >= 0.005 else "", size=6, gap=1)
    for i, n in enumerate(names):
        sx.tex(n, float(b.X(i + 0.5)), 186, 6.5, anchor="center")
        sx.tex(n, 312, float(b.Y(5.5 - i)), 6.5, anchor="right", valign="middle")
    sx.tex(r"Predicted class (\% of each true class)", 391, 206, 7, anchor="center")
    sx.rotate(lambda: sx.tex(r"True class", 282, 101, 7, anchor="center", valign="middle"), -90)()
    sx.tex(r"\textbf{a}", 8, 16, 10)
    sx.tex(r"\textbf{b}", 270, 16, 10)
