import os

import numpy as np
from splinx import draw as sx

x = np.linspace(-3, 3, 300)
rng = np.random.default_rng(7)

# a 2 x 2 figure across a two-column page: (a)-(d), each panel the same size
W, H = 506, 330
cells = [(40 + 245 * c, 24 + 160 * r) for r in range(2) for c in range(2)]
with sx.doc("automate-recipes-panels", W, H):
    for i, (x0, y0) in enumerate(cells):
        sx.tex(r"\textbf{(%s)}" % "abcd"[i], x0 - 30, y0 + 2, 8)
    # (a) densities
    P = sx.Plot(cells[0][0], cells[0][1], 200, 110, (-3, 3), (0, 0.85))
    P.frame(xt="auto", yt="auto", grid=False)
    for s, col in [(0.5, "#3B5BDB"), (1.0, "#E8590C")]:
        P.line(x, np.exp(-x**2 / (2 * s**2)) / (s * np.sqrt(2 * np.pi)), col=col, w=1.3)
    # (b) a scatter with its fit
    P = sx.Plot(cells[1][0], cells[1][1], 200, 110, (0, 1), (0, 1))
    P.frame(xt="auto", yt="auto", grid=False)
    u = rng.uniform(0, 1, 80)
    P.dots(u, np.clip(0.1 + 0.8 * u + 0.06 * rng.standard_normal(80), 0, 1), r=1.4, col="#2F9E44")
    P.line([0, 1], [0.1, 0.9], col="#16143C", w=1)
    # (c) a heat map
    P = sx.Plot(cells[2][0], cells[2][1], 200, 110, (0, 1), (0, 1))
    g = np.linspace(0, 1, 40)
    X, Y = np.meshgrid(g, g)
    P.heat(np.sin(6 * X) * np.cos(4 * Y), -1, 1)
    P.frame(xt="auto", yt="auto", grid=False)
    # (d) a damped oscillation
    P = sx.Plot(cells[3][0], cells[3][1], 200, 110, (0, 10), (-1, 1))
    P.frame(xt="auto", yt="auto", grid="y")
    t = np.linspace(0, 10, 400)
    P.line(t, np.exp(-0.3 * t) * np.cos(3 * t), col="#9C36B5", w=1.3)

    # the same figure as a 300 ppi PNG for slides, next to the PDF sx.doc writes
    sx.session().ex("document.export", path=os.path.abspath("panels.png"), ppi=300, background="white")
