import numpy as np
from splinx import draw as sx

# The driven oscillator's amplitude A(w) / (F / w0^2) and phase lag for Q = 2, 5 and 10 (gamma = w0 / Q). Dots mark
# the peaks at w_r = w0 sqrt(1 - gamma^2 / 2 w0^2); for Q = 5 the half-power level A_max / sqrt 2 and its width.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
QS = [(2, "#9AA8E8"), (5, BLUE), (10, ORANGE)]
w = np.linspace(0.0, 2.0, 600)

def amp(w, g):
    return 1.0 / np.sqrt((1 - w * w) ** 2 + (g * w) ** 2)

def phase(w, g):
    return np.degrees(np.arctan2(g * w, 1 - w * w))

x0, y0, W, H = 52, 18, 250, 170
X = lambda v: x0 + W * v / 2
Y = lambda v: y0 + H * (1 - v / 10.5)
x1 = 400
X2 = lambda v: x1 + W * v / 2
Y2 = lambda v: y0 + H * (1 - v / 180)

with sx.doc("bg-resonance-q", 680, 236):
    for xa, ya in ((X, Y), (X2, Y2)):
        sx.line(xa(0), ya(0) if ya is Y else Y2(0), xa(2), ya(0) if ya is Y else Y2(0), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(0), Y(10.5), stroke=INK, width=0.9)
    sx.line(X2(0), Y2(0), X2(0), Y2(180), stroke=INK, width=0.9)
    for q, col in QS:
        g = 1.0 / q
        sx.poly([(X(a), Y(min(amp(a, g), 10.5))) for a in w], stroke=col, width=1.5)
        sx.poly([(X2(a), Y2(phase(a, g))) for a in w], stroke=col, width=1.5)
        wr = np.sqrt(1 - g * g / 2)
        sx.dot(X(wr), Y(amp(wr, g)), 2.6, col=col)
    # Q = 5: half-power width
    g = 0.2
    wr = np.sqrt(1 - g * g / 2)
    half = amp(wr, g) / np.sqrt(2)
    lo = w[np.argmax(amp(w, g) > half)]
    hi = w[len(w) - 1 - np.argmax(amp(w, g)[::-1] > half)]
    sx.line(X(lo), Y(half), X(hi), Y(half), stroke=BLUE, width=1.0, dash=[2, 2])
    sx.tex(r"$\Delta\omega \approx \gamma$", X(1.25), Y(half), 13, BLUE, valign="middle")
    for v, lab in ((0, "$0$"), (1, r"$\omega_0$"), (2, r"$2\omega_0$")):
        sx.tex(lab, X(v), Y(0) + 18, 13, INK, anchor="center")
        sx.tex(lab, X2(v), Y2(0) + 18, 13, INK, anchor="center")
    sx.line(X2(0), Y2(90), X2(2), Y2(90), stroke=DIM, width=0.7, dash=[3, 2])
    for v, lab in ((0, r"$0^\circ$"), (90, r"$90^\circ$"), (180, r"$180^\circ$")):
        sx.tex(lab, X2(0) - 6, Y2(v), 13, INK, anchor="right", valign="middle")
    for v in (1, 5, 10):
        sx.tex(f"${v}$", X(0) - 6, Y(v), 13, INK, anchor="right", valign="middle")
    sx.tex(r"$A\,\omega_0^2/F$", X(0) + 6, Y(10.5) + 4, 13, DIM)
    sx.tex(r"$\varphi$", X2(0) + 6, Y2(180) + 4, 13, DIM)
    sx.tex(r"$Q = 10$", X(1.12), Y(8.6), 13, ORANGE)
    sx.tex(r"$Q = 5$", X(0.9), Y(5.3), 13, BLUE, anchor="right")
    sx.tex(r"$Q = 2$", X(1.5), Y(1.6), 13, "#7F8FD8")
