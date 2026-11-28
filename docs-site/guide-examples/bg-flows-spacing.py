import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2. Even spacing (Jobard–Lefer) on the rotation field [-y, x] with lines 0.2 apart. Left: the lines.
# Right: for points along every line, the distance to the nearest other line, in units of the spacing: they gather
# at 1, and none falls below the stopping distance 0.5.
INK, DIM, FAINT, SKY, VIOLET, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#E8590C"
SEP = 0.2
lines = sm.field_streamlines("[-y, x]", (-2.0, -1.5, 2.0, 1.5), spacing=SEP)

with sx.doc("bg-flows-spacing", 900, 340):
    P = sx.Plot(20, 30, 360, 270, (-2, 2), (-1.5, 1.5))
    sx.rect(20, 30, 360, 270, fill=None, stroke=FAINT, width=0.6)
    for k, L in enumerate(lines):
        sx.poly([(P.X(x), P.Y(y)) for x, y in L], stroke=VIOLET, width=1.0, fill=None)
    # nearest other line, per sample
    pts = [(k, p) for k, L in enumerate(lines) for p in L[::3]]
    allp = np.vstack(lines)
    owner = np.concatenate([np.full(len(L), k) for k, L in enumerate(lines)])
    near = []
    for k, p in pts:
        d = np.hypot(*(allp[owner != k] - p).T)
        if p[0] ** 2 + p[1] ** 2 > 0.3 ** 2:
            near.append(d.min() / SEP)
    bins = np.linspace(0.0, 1.6, 33)
    hist, _ = np.histogram(near, bins)
    X0, Y0, W, H = 470, 30, 400, 270
    X = lambda v: X0 + v / 1.6 * W
    Y = lambda c: Y0 + H - c / max(hist.max(), 1) * (H - 24)
    for v in (0.0, 0.5, 1.0, 1.5):
        sx.line(X(v), Y0 + H, X(v), Y0 + H + 4, stroke=INK, width=0.8)
        sx.text(f"{v:g}", X(v), Y0 + H + 16, 11, DIM, anchor="center")
    sx.line(X0, Y0 + H, X0 + W, Y0 + H, stroke=DIM, width=0.8)
    for c, a, b in zip(hist, bins[:-1], bins[1:]):
        if c:
            sx.rect(X(a) + 1, Y(c), X(b) - X(a) - 2, Y0 + H - Y(c), fill=SKY, stroke=None)
    sx.line(X(0.5), Y0, X(0.5), Y0 + H, stroke=ORANGE, width=1.2, dash=[4, 3])
    sx.text("stop", X(0.5) + 6, Y0 + 10, 11, ORANGE)
    sx.line(X(1.0), Y0 + 20, X(1.0), Y0 + H, stroke=DIM, width=0.8, dash=[2, 3])
    sx.text("spacing", X(1.0), Y0 + 10, 11, DIM, anchor="center")
    sx.text("distance / spacing", X0 + W, Y0 + H + 34, 12, INK, anchor="right")
