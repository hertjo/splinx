import numpy as np

from splinx import draw as sx
from splinx.math import number as nb

# The Euler product cut off after the primes up to P, against P (log scale), at s = 2 and s = 3 (left; dashed: zeta(2)
# and zeta(3)) and its size at the first zero s = 1/2 + 14.1347i (right; zeta is 0 there). Right of Re s = 1 the cut
# products settle within a few hundred primes; on the critical line, after 1,229 primes, the size is still 0.023, so
# the scene computes zeta by Euler-Maclaurin summation instead.
INK, DIM, BLUE, ORANGE, VIOLET = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#6B67EE"
PR = nb.primes(10000)
LX = lambda p, x0, w: x0 + w * (np.log10(p) - np.log10(2)) / (4 - np.log10(2))


def partial(s):
    return np.cumprod(1.0 / (1.0 - PR.astype(complex) ** (-s)))


def axes(x0, y0, w, h, lo, hi, ticks, ylab):
    Y = lambda v: y0 + h * (hi - v) / (hi - lo)
    sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=INK, width=0.9)
    sx.line(x0, y0, x0, y0 + h, stroke=INK, width=0.9)
    for e in (1, 2, 3, 4):
        sx.line(LX(10 ** e, x0, w), y0 + h, LX(10 ** e, x0, w), y0 + h + 4, stroke=INK, width=0.8)
        sx.tex(rf"$10^{e}$", LX(10 ** e, x0, w), y0 + h + 16, 11, DIM, anchor="center")
    sx.tex(r"$P$", x0 + w + 10, y0 + h, 12, INK, valign="middle")
    for v in ticks:
        sx.line(x0 - 4, Y(v), x0, Y(v), stroke=INK, width=0.8)
        sx.text(f"{v:g}", x0 - 7, Y(v), 11, DIM, anchor="right", valign="middle")
    sx.tex(ylab, x0, y0 - 14, 12, INK, valign="middle")
    return Y


with sx.doc("bg-desk-euler", 760, 230):
    x0, y0, w, h = 50, 30, 280, 150
    Y = axes(x0, y0, w, h, 1.0, 1.7, (1.0, 1.2, 1.4, 1.6), r"$\prod_{p \le P} (1 - p^{-s})^{-1}$")
    for s, col in ((2.0, BLUE), (3.0, ORANGE)):
        v = partial(s).real
        sx.poly([(LX(p, x0, w), Y(q)) for p, q in zip(PR, v)], stroke=col, width=1.6)
        z = float(np.real(nb.zeta(s)))
        sx.line(x0, Y(z), x0 + w, Y(z), stroke=col, width=0.8, dash=[3, 2])
        sx.tex(rf"$\zeta({s:g}) = {z:.4f}$", x0 + w - 4, Y(z) + (14 if s == 2.0 else -8), 11, col, anchor="right")
    x1 = 440
    Y2 = axes(x1, y0, w, h, 0.0, 0.7, (0, 0.2, 0.4, 0.6), r"$|\prod_{p \le P} (1 - p^{-s})^{-1}|$")
    s1 = 0.5 + 14.134725j
    v = np.abs(partial(s1))
    sx.poly([(LX(p, x1, w), Y2(q)) for p, q in zip(PR, v)], stroke=VIOLET, width=1.2)
    sx.line(x1, Y2(0.0), x1 + w, Y2(0.0), stroke=INK, width=0.9)
    sx.tex(r"$s = \tfrac12 + 14.1347i$", x1 + w - 4, y0 + 6, 11, VIOLET, anchor="right", valign="top")
