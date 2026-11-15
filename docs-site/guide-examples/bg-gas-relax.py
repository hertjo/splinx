import numpy as np
from splinx import draw as sx

# The speeds of Splinx's hard-disc gas (sx.Gas, 300 discs all starting at 100 pt/s) at four moments, as histograms,
# against the two-dimensional Maxwell-Boltzmann density p(v) = (v/a) exp(-v^2/2a) with a = <v^2>/2, which has no
# free parameter. Collisions spread the single starting speed into the Rayleigh shape within about a second.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
g = sx.Gas(n=300, box=(0, 0, 190, 190), radius=3.2, speed=100, seed=4).run(4, fps=30)
a = g.temperature(3.0)
v = np.linspace(0, 300, 200)
edges = np.arange(0, 301, 15)
MOMENTS = [(0.0, [0.0]), (0.15, [0.1, 0.133, 0.167, 0.2]), (0.5, [0.433, 0.467, 0.5, 0.533, 0.567]),
           (3.0, list(np.arange(2.0, 4.0, 0.1)))]
PW, PH, TOP = 132, 130, 18
YMAX = 0.012

with sx.doc("bg-gas-relax", 660, 210):
    for k, (t, ts) in enumerate(MOMENTS):
        x0 = 30 + 160 * k
        X = lambda s: x0 + PW * s / 300
        Y = lambda d: TOP + PH * (1 - min(d, YMAX) / YMAX)
        sp = np.concatenate([g.speeds(tt) for tt in ts])
        h = np.histogram(sp, edges, density=True)[0]
        for e0, hv in zip(edges[:-1], h):
            if hv > 0:
                sx.rect(X(e0) + 0.5, Y(hv), PW * 15 / 300 - 1, Y(0) - Y(hv), fill="#C9D3F5", stroke=None)
        sx.poly([(X(s), Y(d)) for s, d in zip(v, sx.Gas.maxwell(v, a))], stroke=ORANGE, width=1.5)
        sx.line(X(0), Y(0), X(300), Y(0), stroke=INK, width=0.9)
        for s in (0, 100, 200):
            sx.line(X(s), Y(0), X(s), Y(0) + 3, stroke=INK, width=0.9)
            sx.tex(f"${s}$", X(s), Y(0) + 17, 12, INK, anchor="center")
        label = "at the start" if t == 0 else (f"after {t:g} s" if k < 3 else "from 2 to 4 s")
        sx.text(label, X(150), Y(0) + 42, 13, INK, anchor="center")
