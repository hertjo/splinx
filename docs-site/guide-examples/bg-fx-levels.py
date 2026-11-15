import numpy as np
from splinx import draw as sx

# Levels with input black 40, input white 215, output black 20 and output white 235 (out of 255), at three gammas.
# The transfer function is the engine's (crates/effects/src/adjust.rs): t = clamp((v - b_i) / (w_i - b_i), 0, 1),
# v' = b_o + (w_o - b_o) t^(1/gamma), sampled into 256 entries and read back with linear interpolation. Right: a
# grey ramp from black to white before and after.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
IB, IW, OB, OW = 40 / 255, 215 / 255, 20 / 255, 235 / 255
GAMMAS = [(0.5, ORANGE), (1.0, INK), (2.0, BLUE)]


def levels(gamma):
    def f(x):
        t = np.clip((x - IB) / (IW - IB), 0, 1)
        return OB + t ** (1 / gamma) * (OW - OB)
    lut = np.clip(f(np.arange(256) / 255), 0, 1)
    return lambda v: np.interp(np.clip(v, 0, 1) * 255, np.arange(256), lut)


def grey(v):
    g = round(float(v) * 255)
    return "#%02X%02X%02X" % (g, g, g)


with sx.doc("bg-fx-levels", 640, 275):
    x0, y0, S = 60, 225, 190
    X = lambda v: x0 + S * v
    Y = lambda v: y0 - S * v
    sx.rect(x0, y0 - S, S, S, fill=None, stroke=DIM, width=0.8)
    for v in (IB, IW):
        sx.line(X(v), y0, X(v), y0 - S, stroke=DIM, width=0.6, dash=[3, 3])
    v = np.linspace(0, 1, 400)
    for g, col in GAMMAS:
        f = levels(g)
        sx.poly(np.c_[X(v), Y(f(v))], stroke=col, width=1.8)
    sx.tex(r"$\gamma = 2$", X(0.32), Y(0.8), 14, BLUE, anchor="center")
    sx.tex(r"$\gamma = 0.5$", X(0.64), Y(0.2), 14, ORANGE, anchor="center")
    sx.tex(r"$b_i$", X(IB), y0 + 20, 15, INK, anchor="center")
    sx.tex(r"$w_i$", X(IW), y0 + 20, 15, INK, anchor="center")
    sx.tex(r"$v$", X(0.5), y0 + 20, 15, DIM, anchor="center")
    sx.tex(r"$v'$", x0 - 12, Y(0.5), 15, DIM, anchor="right", valign="middle")
    sx.tex(r"$0$", x0 - 8, y0, 14, DIM, anchor="right", valign="middle")
    sx.tex(r"$1$", x0 - 8, y0 - S, 14, DIM, anchor="right", valign="middle")
    # ramps
    rx, rw, rh = 320, 290, 28
    rows = [("original", lambda u: u)] + [(rf"\gamma = {g:g}", levels(g)) for g, _ in GAMMAS]
    for k, (lab, f) in enumerate(rows):
        ry = 34 + k * 58
        n = 64
        for i in range(n):
            u = (i + 0.5) / n
            sx.rect(rx + rw * i / n, ry, rw / n + 0.4, rh, fill=grey(f(u)), stroke=None)
        sx.rect(rx, ry, rw, rh, fill=None, stroke=DIM, width=0.6)
        if k == 0:
            sx.text(lab, rx, ry - 7, 14, DIM)
        else:
            sx.tex(f"${lab}$", rx, ry - 7, 14, GAMMAS[k - 1][1])
