import numpy as np

from splinx import draw as sx
import splinx.math as sm
from splinx.math.theme import phase_lut

# Figure style v2: the picture and its values on one axis, short labels only; the maths is in the caption.
# f(z) = (z^2 - 1)/(z^2 + 1) natively coloured over [-2.4, 2.4] x [-0.9, 0.9]; along the dashed line y = 0.35 the phase
# arg f (with the colour it picks) and log2|f| (dots where a ring crosses: whole numbers) share the x axis.
INK, DIM, FAINT, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#E8590C"
F = "(z^2 - 1)/(z^2 + 1)"
X0, W = 70, 720
XA, XB, Y = -2.4, 2.4, 0.35
X = lambda x: X0 + (x - XA) / (XB - XA) * W

xs = np.linspace(XA, XB, 1200)
z = xs + 1j * Y
w = (z ** 2 - 1) / (z ** 2 + 1)
ph = np.angle(w)
l2 = np.log2(np.abs(w))

with sx.doc("bg-complex-phase-modulus", 860, 520):
    # the picture
    P = sx.Plot(X0, 20, W, 270, (XA, XB), (-0.9, 0.9))
    sm.live_domain(P, F)
    yl = P.Y(Y)
    sx.line(X0, yl, X0 + W, yl, stroke="#FFFFFF", width=1.1, dash=[5, 4])
    # phase row
    top, h = 312, 80
    Yp = lambda a: top + h / 2 - a / np.pi * h / 2
    lut = phase_lut(256)
    for i in range(len(xs) - 1):
        if abs(ph[i + 1] - ph[i]) > np.pi:
            continue
        k = int((ph[i] % (2 * np.pi)) / (2 * np.pi) * 256) % 256
        sx.line(X(xs[i]), Yp(ph[i]), X(xs[i + 1]), Yp(ph[i + 1]), stroke="#%02X%02X%02X" % tuple(lut[k]), width=2.6)
    for a, lab in ((np.pi, "π"), (0, "0"), (-np.pi, "−π")):
        sx.line(X0 - 4, Yp(a), X0, Yp(a), stroke=INK, width=0.8)
        sx.text(lab, X0 - 8, Yp(a), 11, DIM, anchor="right", valign="middle")
    sx.text("arg f", X0 + W + 10, top + h / 2, 12, INK, valign="middle")
    # modulus row
    top2, h2, lo, hi = 420, 80, -2.0, 1.0
    Yl = lambda v: top2 + h2 - (np.clip(v, lo, hi) - lo) / (hi - lo) * h2
    for v in range(-2, 2):
        sx.line(X0, Yl(v), X0 + W, Yl(v), stroke=FAINT, width=0.6)
    for v in (-2, -1, 0, 1):
        sx.text(str(v), X0 - 8, Yl(v), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(xs), Yl(l2))), stroke=INK, width=1.6, fill=None)
    # where a ring crosses the line: log2|f| passes a whole number
    for i in range(len(xs) - 1):
        a, b = l2[i], l2[i + 1]
        if np.isfinite(a) and np.isfinite(b) and np.floor(a) != np.floor(b) and abs(a - b) < 1:
            n = max(np.floor(a), np.floor(b))
            if lo <= n <= hi:
                x = xs[i] + (n - a) / (b - a) * (xs[i + 1] - xs[i])
                sx.circle(X(x), Yl(n), 3.2, fill=ORANGE, stroke="#FFFFFF", width=1)
                sx.line(X(x), yl, X(x), Yl(n), stroke=ORANGE, width=0.6, opacity=35)
    sx.text("log₂|f|", X0 + W + 10, top2 + h2 / 2, 12, INK, valign="middle")
    for t in (-2, -1, 0, 1, 2):
        sx.line(X(t), top2 + h2, X(t), top2 + h2 + 4, stroke=INK, width=0.8)
        sx.text(str(t), X(t), top2 + h2 + 16, 11, DIM, anchor="center")
    sx.text("x", X0 + W + 10, top2 + h2 + 12, 12, INK)
