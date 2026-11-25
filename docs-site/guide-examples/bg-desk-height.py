import numpy as np

from splinx import draw as sx
from splinx.math import number as nb

# The relief's height from |zeta|, in cm above its floor (the relief is 8 cm tall). Left, against |zeta| on a log
# scale: ln(1 + |zeta|) / 3.2 grows without bound (dotted), tanh of it stays under 1 (dashed), and the second squash,
# 0.62 tanh(h / 0.62), flattens the top so the pole and the far left of the window do not stand as a wall (solid).
# Right, the same height along two lines of the window, on the same height axis: Re s = 1/2 drops to the floor at
# each zero; sigma = -3 rises with t.
INK, DIM, FAINT, BLUE, ORANGE, VIOLET = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C", "#6B67EE"
HT = 8.0


def h1(m):
    return np.tanh(np.log1p(m) / 3.2)


def h2(m):
    return 0.62 * np.tanh(h1(m) / 0.62)


y0, H = 30, 170
Y = lambda cm: y0 + H * (1 - cm / 8.0)
with sx.doc("bg-desk-height", 820, 260):
    x0, W = 50, 300
    lo, hi = -3, 5
    LX = lambda m: x0 + W * (np.log10(m) - lo) / (hi - lo)
    ms = np.logspace(lo, hi, 400)
    raw = HT * np.log1p(ms) / 3.2
    keep = raw <= 8.0
    sx.poly([(LX(m), Y(v)) for m, v in zip(ms[keep], raw[keep])], stroke=DIM, width=1.2, dash=[1, 2])
    sx.poly([(LX(m), Y(HT * h1(m))) for m in ms], stroke=BLUE, width=1.3, dash=[4, 3])
    sx.poly([(LX(m), Y(HT * h2(m))) for m in ms], stroke=INK, width=1.8)
    sx.line(x0, y0 + H, x0 + W, y0 + H, stroke=INK, width=0.9)
    sx.line(x0, y0, x0, y0 + H, stroke=INK, width=0.9)
    for e in range(lo, hi + 1, 2):
        sx.line(LX(10.0 ** e), y0 + H, LX(10.0 ** e), y0 + H + 4, stroke=INK, width=0.8)
        sx.tex(rf"$10^{{{e}}}$", LX(10.0 ** e), y0 + H + 16, 11, DIM, anchor="center")
    sx.tex(r"$|\zeta(s)|$", x0 + W + 8, y0 + H, 12, INK, valign="middle")
    for cm in (0, 2, 4, 6, 8):
        sx.line(x0 - 4, Y(cm), x0, Y(cm), stroke=INK, width=0.8)
        sx.text(f"{cm} cm", x0 - 7, Y(cm), 11, DIM, anchor="right", valign="middle")
    sx.text(f"{HT * h2(1e5):.2f} cm", LX(1e5) - 4, Y(HT * h2(1e5)) + 14, 11, INK, anchor="right")
    # right: along two lines
    x1, W1 = 430, 310
    TX = lambda t: x1 + W1 * t / 42.0
    ts = np.linspace(0.0, 42.0, 1500)
    for sg, c in ((0.5, VIOLET), (-3.0, ORANGE)):
        m = np.abs(np.asarray(nb.zeta(sg + 1j * ts), complex))
        sx.poly([(TX(t), Y(HT * h2(v))) for t, v in zip(ts, m)], stroke=c, width=1.5)
    sx.line(x1, y0 + H, x1 + W1, y0 + H, stroke=INK, width=0.9)
    sx.line(x1, y0, x1, y0 + H, stroke=INK, width=0.9)
    for cm in (0, 2, 4, 6, 8):
        sx.line(x1 - 4, Y(cm), x1, Y(cm), stroke=INK, width=0.8)
    for t in range(0, 43, 10):
        sx.line(TX(t), y0 + H, TX(t), y0 + H + 4, stroke=INK, width=0.8)
        sx.text(str(t), TX(t), y0 + H + 15, 11, DIM, anchor="center")
    sx.tex(r"$t$", x1 + W1 + 8, y0 + H, 12, INK, valign="middle")
    sx.tex(r"$\sigma = \tfrac12$", TX(42) + 6, Y(HT * h2(abs(complex(nb.zeta(0.5 + 42j))))), 11, VIOLET, valign="middle")
    sx.tex(r"$\sigma = -3$", TX(42) + 6, Y(HT * h2(abs(complex(nb.zeta(-3 + 42j))))), 11, ORANGE, valign="middle")
