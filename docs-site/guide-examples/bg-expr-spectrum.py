import numpy as np

from splinx import draw as sx
from splinx.client import Session

# The power spectrum of wiggle(1, 10) with one and with four octaves (mult 0.5), from the engine's own values:
# 8 objects (8 seeds) sampled at 64 Hz for 64 s each, Hann-windowed periodograms averaged.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FS, SECS, SEEDS = 64, 64, 8
n = FS * SECS

s = Session()
try:
    s.ex("file.new", width=100, height=100)
    s.ex("anim.settings", duration=SECS)
    spectra = {}
    for expr in ("wiggle(1, 10)", "wiggle(1, 10, 4, 0.5)"):
        acc = None
        for _ in range(SEEDS):
            dot = s.ex("shape.ellipse", x=0, y=0, width=10, height=10)["id"]
            s.ex("anim.setExpression", ids=[dot], prop="x", expr=expr)
            pend = [s.queue("anim.valueAt", id=dot, prop="x", t=k / FS) for k in range(n)]
            s.flush()
            v = np.array([p.result for p in pend])
            w = np.hanning(n)
            p = np.abs(np.fft.rfft((v - v.mean()) * w)) ** 2 / (FS * (w ** 2).sum())
            acc = p if acc is None else acc + p
        spectra[expr] = acc / SEEDS
finally:
    s.close()
f = np.fft.rfftfreq(n, 1 / FS)

# log–log axes: 0.125 to 16 Hz across, power over 9 decades up
X0, X1, Y0, Y1 = 80, 640, 40, 250
LF0, LF1 = np.log2(0.125), np.log2(16)
top = np.log10(max(spec[(f > 0.1)].max() for spec in spectra.values())) + 0.5
bot = top - 9
X = lambda hz: X0 + (np.log2(hz) - LF0) / (LF1 - LF0) * (X1 - X0)
Y = lambda pw: Y1 - (np.log10(max(pw, 10 ** bot)) - bot) / (top - bot) * (Y1 - Y0)

with sx.doc("bg-expr-spectrum", 700, 300):
    sx.line(X0, Y1, X1, Y1, stroke=INK, width=0.9)
    sx.line(X0, Y1, X0, Y0, stroke=INK, width=0.9)
    for hz in (0.125, 0.25, 0.5, 1, 2, 4, 8, 16):
        sx.line(X(hz), Y1, X(hz), Y1 + 4, stroke=INK, width=0.9)
        sx.text(f"{hz:g}", X(hz), Y1 + 18, 11, DIM, anchor="center")
    for k, hz in enumerate((1, 2, 4, 8)):
        sx.line(X(hz), Y(10 ** (bot + 4.2)), X(hz), Y1, stroke="#D9D7E2", width=0.8, dash=[2, 3])
    sx.text("frequency (Hz)", (X0 + X1) / 2, Y1 + 38, 12, DIM, anchor="center")
    sx.text("power", X0 - 12, Y0 + 4, 12, DIM, anchor="right")
    for d in range(int(np.ceil(bot)), int(np.floor(top)) + 1, 3):
        sx.line(X0 - 4, Y(10 ** d), X0, Y(10 ** d), stroke=INK, width=0.9)
        sup = str(d).translate(str.maketrans("-0123456789", "⁻⁰¹²³⁴⁵⁶⁷⁸⁹"))
        sx.text(f"10{sup}", X0 - 8, Y(10 ** d), 11, DIM, anchor="right", valign="middle")
    for (expr, spec), col in zip(spectra.items(), (BLUE, ORANGE)):
        keep = (f >= 0.125) & (f <= 16)
        # one point per 1/24 octave (median), so the curve shows the trend rather than the periodogram's scatter
        edges = 2 ** np.arange(LF0, LF1 + 1e-9, 1 / 24)
        pts = []
        for a, b in zip(edges[:-1], edges[1:]):
            m = (f >= a) & (f < b) & keep
            if m.any():
                pts.append((X(np.sqrt(a * b)), Y(float(np.median(spec[m])))))
        sx.poly(pts, stroke=col, width=1.6)
    sx.text("wiggle(1, 10)", X(0.17), Y(spectra["wiggle(1, 10)"][(f > 0.15) & (f < 0.2)].mean()) - 14, 12, BLUE)
    sx.text("wiggle(1, 10, 4, 0.5)", X(5.2), Y0 + 14, 12, ORANGE)
