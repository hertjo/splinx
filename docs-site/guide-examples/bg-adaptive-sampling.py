import numpy as np
from splinx import draw as sx
from splinx.math.sampling import sample_function

# tan x drawn from 25 even samples joined straight (left) and from Splinx's adaptive sampler (right). Under the left plot
# a tick marks each sample; under the right one, bars count the samples in each eighth of a unit, crowded into the
# steep parts. The even samples
# join across the poles with near-vertical lines; the adaptive graph is cut there into separate branches.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
XL, YL = (-4.5, 4.5), (-4, 4)

with sx.doc("bg-adaptive-sampling", 660, 280):
    for i, name in enumerate(["even samples, joined straight", "adaptive, cut at the poles"]):
        P = sx.Plot(30 + 320 * i, 16, 280, 170, XL, YL)
        sx.rect(P.x0, P.y0, P.w, P.h, fill=None, stroke=DIM, width=0.6)
        sx.line(P.x0, P.Y(0), P.x0 + P.w, P.Y(0), stroke="#D5D8E3", width=0.6)
        for k in (-1, 1):
            sx.line(P.X(k * np.pi / 2), P.y0, P.X(k * np.pi / 2), P.y0 + P.h, stroke=DIM, width=0.6, dash=[2, 2])
        if i == 0:
            xs = np.linspace(*XL, 25)
            P.line(xs, np.tan(xs), col=ORANGE, w=1.5)
        else:
            pieces = sample_function(np.tan, *XL, P)
            xs = np.concatenate([p[0] for p in pieces])
            for px, py in pieces:
                P.line(px, py, col=BLUE, w=1.5)
        base = P.y0 + P.h + 34
        edges = np.arange(XL[0], XL[1] + 1e-9, 0.125)
        counts, _ = np.histogram(xs, edges)
        if i == 0:
            sx.multi([[(float(P.X(x)), base - 10), (float(P.X(x)), base)] for x in xs], stroke=DIM, width=0.8)
        for a, b, c in zip(edges[:-1], edges[1:], counts):
            if c and i == 1:
                hgt = 28 * c / 40
                sx.rect(float(P.X(a)), base - hgt, float(P.X(b) - P.X(a)), hgt, fill=DIM, stroke="#FFFFFF", width=0.3)
        sx.line(P.x0, base, P.x0 + P.w, base, stroke=DIM, width=0.6)
        sx.text(name, P.x0 + P.w / 2, base + 22, 13, INK, anchor="center")
        sx.text(f"{len(xs)} samples", P.x0 + P.w / 2, base + 42, 13, DIM, anchor="center")
