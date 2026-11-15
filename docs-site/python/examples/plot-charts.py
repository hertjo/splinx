# Examples for splinx.plot.charts. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Broken
import numpy as np
from splinx import draw as sx

with sx.doc("plot-charts-broken", 320, 220):
    # two y ranges, bottom first: the small bars and the one outlier both stay readable
    B = sx.Broken(40, 20, 240, 170, (0, 6), [(0, 12), (90, 100)], ratios=[2, 1])
    vals = [4, 7, 9, 96, 6]
    B.bars(np.arange(1, 6), vals, col="#3B5BDB", width=0.6)
    B.frame(xt=[(i, f"${i}$") for i in range(1, 6)], yt="auto", xl="group", yl="count")

# %% colorbar
import numpy as np
from splinx import draw as sx

with sx.doc("plot-charts-colorbar", 300, 220):
    P = sx.Plot(20, 20, 180, 180, (-2, 2), (-2, 2))
    xs = np.linspace(-2, 2, 60)
    X, Y = np.meshgrid(xs, xs[::-1])
    Z = np.exp(-(X**2 + Y**2) / 1.5)
    P.heat(Z, 0, 1)                                     # values 0…1 on the default sequential scale
    sx.colorbar(220, 20, 14, 180, 0, 1, label="density")  # the matching colour bar

# %% nice_ticks
from splinx import draw as sx

with sx.doc("plot-charts-nice-ticks", 340, 150):
    for row, (a, b) in enumerate([(0, 1), (-3.7, 12.2), (1200, 4860)]):
        y = 30 + row * 45
        ticks = sx.nice_ticks(a, b, n=5)                  # [(value, "$label$")] at round steps
        sx.line(20, y, 320, y, stroke="#16143C", width=0.8)
        for v, lab in ticks:
            x = 20 + (v - a) / (b - a) * 300
            sx.line(x, y - 3, x, y + 3, stroke="#16143C", width=0.8)
            sx.tex(lab, x, y + 6, 8, anchor="center", valign="top")
        sx.text(f"[{a:g}, {b:g}]", 20, y - 8, 8, "#6C6A8E")
