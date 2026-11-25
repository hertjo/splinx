import numpy as np

from splinx import draw as sx
from splinx.math import number as nb

# zeta(1/2 + it) for 0 <= t <= 42: left, the curve in the complex plane; right, its size |zeta| against t. The colour
# is t on both sides (sky at 0, violet at 21, orange at 42). Every zero is a pass of the curve through 0 (left, the
# ring) and a touch of |zeta| down to the t axis (right, labelled with its height).
INK, DIM, FAINT = "#16143C", "#6B6F86", "#C9CCDA"
STOPS = [(0.0, (0x1E, 0xAA, 0xF3)), (0.5, (0x6B, 0x67, 0xEE)), (1.0, (0xE8, 0x59, 0x0C))]


def col(u):
    for (u0, c0), (u1, c1) in zip(STOPS, STOPS[1:]):
        if u <= u1:
            f = (u - u0) / (u1 - u0)
            return "#%02X%02X%02X" % tuple(int(a + (b - a) * f) for a, b in zip(c0, c1))
    return "#E8590C"


ts = np.linspace(0.0, 42.0, 3000)
z = np.asarray(nb.zeta(0.5 + 1j * ts), complex)
zeros = nb.zeta_zeros(12)
zeros = zeros[zeros < 42.0]
SEG = 60

with sx.doc("bg-desk-spiral", 800, 260):
    # left: the complex plane
    cx, cy, k = 110, 125, 44.0
    re0, re1, im0, im1 = -1.7, 3.3, -2.1, 2.2
    PX = lambda w: cx + k * w.real
    PY = lambda w: cy - k * w.imag
    sx.line(cx + k * re0, cy, cx + k * re1, cy, stroke=FAINT, width=0.8)
    sx.line(cx, cy - k * im1, cx, cy - k * im0, stroke=FAINT, width=0.8)
    for i in range(SEG):
        a, b = i * len(ts) // SEG, (i + 1) * len(ts) // SEG + 1
        sx.poly([(PX(w), PY(w)) for w in z[a:b]], stroke=col((i + 0.5) / SEG), width=1.3)
    sx.circle(cx, cy, 5.0, fill=None, stroke=INK, width=1.4)
    sx.tex(r"$0$", cx - 8, cy + 12, 11, INK, anchor="right")
    for v in (1, 2):
        sx.line(cx + k * v, cy, cx + k * v, cy + 4, stroke=INK, width=0.8)
        sx.text(str(v), cx + k * v, cy + 15, 10, DIM, anchor="center")
    sx.tex(r"$\mathrm{Re}\,\zeta$", cx + k * re1 + 6, cy, 12, INK, valign="middle")
    sx.tex(r"$\mathrm{Im}\,\zeta$", cx + 6, cy - k * im1 + 4, 12, INK, valign="top")
    w0 = complex(z[0])
    sx.dot(PX(w0), PY(w0), 2.6, col=col(0.0))
    sx.tex(r"$t = 0$", PX(w0) - 6, PY(w0) - 8, 11, INK, anchor="right")
    # right: |zeta| against t
    x0, y0, W, H = 360, 30, 410, 170
    TX = lambda t: x0 + W * t / 42.0
    MY = lambda m: y0 + H * (1 - m / 3.0)
    a_ = np.abs(z)
    for i in range(SEG):
        a, b = i * len(ts) // SEG, (i + 1) * len(ts) // SEG + 1
        sx.poly([(TX(t), MY(m)) for t, m in zip(ts[a:b], a_[a:b])], stroke=col((i + 0.5) / SEG), width=1.4)
    sx.line(x0, y0 + H, x0 + W, y0 + H, stroke=INK, width=0.9)
    sx.line(x0, y0, x0, y0 + H, stroke=INK, width=0.9)
    for m in (0, 1, 2, 3):
        sx.line(x0 - 4, MY(m), x0, MY(m), stroke=INK, width=0.8)
        sx.text(str(m), x0 - 7, MY(m), 11, DIM, anchor="right", valign="middle")
    sx.tex(r"$|\zeta(\tfrac12 + it)|$", x0, y0 - 14, 12, INK, valign="middle")
    for i, g in enumerate(zeros):
        sx.circle(TX(g), MY(0), 3.0, fill="#FFFFFF", stroke=INK, width=1.0)
        sx.line(TX(g), y0 + H + 4, TX(g), y0 + H + 8, stroke=INK, width=0.8)
        sx.text(f"{g:.2f}", TX(g), y0 + H + (19 if i % 2 == 0 else 32), 10, DIM, anchor="center")
    sx.tex(r"$t$", x0 + W + 10, y0 + H, 12, INK, valign="middle")
