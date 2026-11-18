import numpy as np
from splinx import draw as sx

# Pad, Repeat and Reflect with three runs. Top: the position along the stops, s, that the gradient parameter t
# samples (t = 0 at the vector's start, 1 at its end; the vector is marked). Below: the same gradient drawn by
# Splinx, its vector over the middle of the strip, so the strip's colours are the stops at s(t). Beside each plot, the
# stops along s.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
STOPS = ["#1F2A5C", "#3B5BDB", "#F59F00"]
N = 3


def s_of(spread, t):
    if spread == "pad":
        return np.clip(t, 0, 1)
    w = t * N
    if spread == "repeat":
        return w - np.floor(w)
    w = np.mod(w, 2)
    return np.where(w > 1, 2 - w, w)


with sx.doc("bg-grad-spread", 680, 250):
    for k, (spread, title) in enumerate([("pad", "Pad"), ("repeat", "Repeat, 3 runs"), ("reflect", "Reflect, 3 runs")]):
        x0, w = 40 + k * 218, 186
        t0, t1 = -0.25, 1.25
        X = lambda t: x0 + w * (t - t0) / (t1 - t0)
        y0, h = 34, 110
        Y = lambda s: y0 + h * (1 - s)
        sx.text(title, x0, 22, 13, INK)
        sx.rect(x0, y0, w, h, fill=None, stroke="#D9DBE5", width=0.6)
        for tv in (0, 1):
            sx.line(X(tv), y0, X(tv), y0 + h, stroke="#D9DBE5", width=0.6, dash=[2, 2])
        # the curve, broken where Repeat jumps
        t = np.linspace(t0, t1, 1201)
        s = s_of(spread, t)
        jumps = np.where(np.abs(np.diff(s)) > 0.5)[0]
        start = 0
        for j in list(jumps) + [len(t) - 1]:
            sx.polyline([(X(a), Y(b)) for a, b in zip(t[start:j + 1], s[start:j + 1])], stroke=BLUE, width=1.6)
            start = j + 1
        sx.tex("$t$", x0 + w + 6, y0 + h + 4, 13, DIM)
        # the stops along s, bottom (0) to top (1): the colour each height of the curve picks
        sx.rect(x0 - 10, y0, 6, h, fill=sx.gradient(STOPS, start=(x0 - 7, y0 + h), end=(x0 - 7, y0)), stroke=None)
        sx.tex("$s$", x0 - 24, y0 + h / 2 + 4, 13, DIM)
        # the strip, drawn by Splinx: the vector from t = 0 to t = 1
        sy = 168
        g = sx.gradient(STOPS, start=(X(0), sy), end=(X(1), sy), spread=spread if spread != "pad" else None,
                        repeats=N if spread != "pad" else None)
        sx.rect(x0, sy, w, 34, fill=g, stroke=None)
        sx.arrow((X(0), sy + 46), (X(1), sy + 46), col=INK, w=0.9, head=4)
        sx.tex("$0$", X(0), sy + 66, 12, DIM, anchor="center")
        sx.tex("$1$", X(1), sy + 66, 12, DIM, anchor="center")
