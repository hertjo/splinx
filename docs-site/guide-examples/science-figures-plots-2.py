import numpy as np
from splinx import draw as sx

t = np.linspace(0, 10, 400)

with sx.doc("science-figures-plots-2", 300, 190):
    p = sx.Plot(40, 24, 220, 130, xlim=(0, 10), ylim=(-1.1, 1.1))
    p.frame(xt="auto", yt="auto", xl="$t$", yl="$x(t)$")         # round ticks: 1, 2, 2.5 or 5 × 10^k
    p.line(t, np.exp(-0.25 * t) * np.cos(2 * t), col="#3B5BDB", w=1.2)
    p.line(t, np.exp(-0.25 * t), col="#9AA0B5", dash=[3, 2])
    p.line(t, -np.exp(-0.25 * t), col="#9AA0B5", dash=[3, 2])
    p.text(r"$\pm e^{-t/4}$", 7.3, 0.36, col="#6B7080", bg="#ffffff")
