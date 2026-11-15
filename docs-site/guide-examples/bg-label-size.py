import numpy as np
from splinx import draw as sx

# The label size u a document starts with, against the shorter side s of its first artboard: u = 0.55 sqrt(s),
# kept between 6 and 72 pt and rounded to half a point (crates/doc), unless a paper preset sets its venue's size
# (orange). The stroke width of inserted pieces follows as w = max(0.11 u, 0.5 pt).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def u_of(s):
    return round(min(max(0.55 * np.sqrt(max(s, 1.0)), 6.0), 72.0) * 2) / 2

MM = 72 / 25.4
PRESETS = [("ACM column", 180.0, 8.0), ("NeurIPS text width", 200.0, 9.0), ("16:9 slide", 90 * MM, 11.0),
           ("A0 poster", 841 * MM, 28.0)]
PLAIN = [("Letter", 612.0, -10), ("1920 x 1080", 1080.0, 18)]

x0, y0, W, H = 70, 16, 520, 190
lo, hi, umax = np.log10(100), np.log10(4000), 36
X = lambda s: x0 + W * (np.log10(s) - lo) / (hi - lo)
Y = lambda u: y0 + H * (1 - u / umax)

with sx.doc("bg-label-size", 660, 262):
    sx.line(X(100), Y(0), X(4000), Y(0), stroke=INK, width=0.9)
    sx.line(X(100), Y(0), X(100), Y(umax), stroke=INK, width=0.9)
    for s in (100, 200, 500, 1000, 2000, 4000):
        sx.line(X(s), Y(0), X(s), Y(0) + 4, stroke=INK, width=0.9)
        sx.tex(f"${s}$", X(s), Y(0) + 20, 13, INK, anchor="center")
    for u in (0, 10, 20, 30):
        sx.line(X(100) - 4, Y(u), X(100), Y(u), stroke=INK, width=0.9)
        sx.tex(f"${u}$", X(100) - 8, Y(u), 13, INK, anchor="right", valign="middle")
        if u:
            sx.line(X(100), Y(u), X(4000), Y(u), stroke="#ECEEF4", width=0.6)
    ss = np.logspace(lo, hi, 800)
    sx.poly([(float(X(s)), float(Y(u_of(s)))) for s in ss], stroke=BLUE, width=1.5)
    for name, s, dy in PLAIN:
        sx.dot(float(X(s)), float(Y(u_of(s))), 3.0, col=BLUE)
        sx.text(f"{name}: {u_of(s):g}", float(X(s)) + (8 if dy > 0 else -8), float(Y(u_of(s))) + dy, 12, BLUE, anchor="left" if dy > 0 else "right")
    for k, (name, s, u) in enumerate(PRESETS):
        sx.dot(float(X(s)), float(Y(u)), 3.0, col=ORANGE)
    for name, s, (lx, lu, anchor) in zip([p[0] + ": %g" % p[2] for p in PRESETS], [p[1] for p in PRESETS],
                                         [(150, 15, "center"), (200, 4, "left"), (300, 21, "left"),
                                          (2400 - 300, 28, "right")]):
        u = dict((q[1], q[2]) for q in PRESETS)[s]
        if anchor != "right":
            yl = float(Y(lu)) + (-6 if lu > u else 12)
            sx.line(float(X(s)), float(Y(u)) + (-4 if lu > u else 4), float(X(lx)) if anchor == "center" else float(X(lx)) - 2,
                    yl + (4 if lu > u else -16), stroke=ORANGE, width=0.7)
            sx.text(name, float(X(lx)), yl + (0 if lu > u else 0), 12, ORANGE, anchor=anchor)
        else:
            sx.text(name, float(X(lx)), float(Y(lu)) + 4, 12, ORANGE, anchor="right")
    sx.tex(r"shorter side $s$ (pt)", X(4000), Y(0) + 42, 13, DIM, anchor="right")
    sx.tex(r"$u$ (pt)", X(100) + 8, Y(umax) + 8, 13, DIM)
