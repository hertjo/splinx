import numpy as np
import splinx.math as sm
from splinx import draw as sx

# The error of the trapezoidal rule for the argument-principle integral of the example, against the number of
# points n on the circle (log scale), with the predicted rate rho^n: rho = 0.85 is the distance of the farthest
# zero or pole inside, -1, from the centre, over the radius. Machine precision is reached near n = 200.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
fp = lambda z: 2 * z / (z ** 2 - 1) + 2 / (z - 1 - 1j) - 1 / (z + 1j)
c, r = 0.3 + 0.2j, 1.55
g = sm.circle_contour(c, r)
ns = np.arange(8, 257, 4)
err = np.array([abs(sm.contour_integral(fp, g, n=int(n)) / (2j * np.pi) - 3) for n in ns])
rho = max(abs(p - c) for p in (-1, 1, 1 + 1j, -1j)) / r

with sx.doc("bg-trapezoid-error", 660, 250):
    P = sx.Plot(90, 16, 470, 190, (0, 256), (-16.5, 0.5))
    sx.line(P.x0, P.y0 + P.h, P.x0 + P.w, P.y0 + P.h, stroke=INK, width=0.9)
    sx.line(P.x0, P.y0, P.x0, P.y0 + P.h, stroke=INK, width=0.9)
    for e in (0, -4, -8, -12, -16):
        sx.line(P.x0, P.Y(e), P.x0 + P.w, P.Y(e), stroke="#E3E6EE", width=0.6)
        sx.tex(f"$10^{{{e}}}$", P.x0 - 8, P.Y(e), 13, INK, anchor="right", valign="middle")
    for n in (0, 64, 128, 192, 256):
        sx.tex(f"${n}$", P.X(n), P.y0 + P.h + 18, 13, INK, anchor="center")
    sx.tex("points $n$ on the circle", P.X(128), P.y0 + P.h + 38, 13, DIM, anchor="center")
    k = 2 * ns.size // 3
    P.line(ns, np.log10(err[0] / rho ** ns[0] * rho ** ns.astype(float)), col=ORANGE, w=1.0, dash=[4, 3])
    good = err > 0
    P.line(ns[good], np.log10(np.maximum(err[good], 1e-17)), col=BLUE, w=1.8)
    P.dots(ns[good][::4], np.log10(err[good][::4]), r=2.4, col=BLUE)
    sx.tex(r"$\rho^{\,n},\ \rho = 0.85$", P.X(150), P.Y(-6.5), 13, ORANGE)
    sx.tex(r"error $\lvert I_n - 3 \rvert$", P.X(40), P.Y(-11), 13, BLUE)
