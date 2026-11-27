import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2: the picture and its values on one axis, short labels only; the maths is in the caption.
# f(z) = (z - 1)^2 (z + 1) / (z^2 + 1) (zeros and poles marked natively) and three circles round 0.6 - 0.1i. Right: the
# phase of f followed once round each circle (counter-clockwise, s from 0 to 1), unwrapped: it ends at 2π(Z − P).
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
COLS = ["#E8590C", "#2B8A3E", "#7048E8"]
F = "(z - 1)^2 * (z + 1) / (z^2 + 1)"
C0, RADII = 0.6 - 0.1j, (0.7, 1.15, 1.4)


def f(z):
    return (z - 1) ** 2 * (z + 1) / (z ** 2 + 1)


with sx.doc("bg-complex-argument-principle", 980, 380):
    P = sx.Plot(20, 20, 340, 340, (-2.2, 2.2), (-2.2, 2.2))
    sm.live_domain(P, F, marks=True, modulus="none", phase_lines=0)
    s = np.linspace(0, 1, 2000)
    Q = sx.Plot(450, 30, 400, 300, (0, 1), (-2.5, 2.5))
    for v in range(-2, 3):
        y = Q.Y(v)
        sx.line(Q.x0, y, Q.x0 + Q.w, y, stroke=FAINT if v else DIM, width=0.6 if v else 0.9)
        sx.text({0: "0", 1: "2π", -1: "−2π", 2: "4π", -2: "−4π"}[v], Q.x0 - 8, y, 11, DIM,
                anchor="right", valign="middle")
    for r, col in zip(RADII, COLS):
        g = C0 + r * np.exp(2j * np.pi * s)
        sx.poly(list(zip(P.X(g.real), P.Y(g.imag))), stroke=col, width=1.8, fill=None, closed=True)
        a = np.unwrap(np.angle(f(g)))
        a = (a - a[0]) / (2 * np.pi)
        sx.poly(list(zip(Q.X(s), Q.Y(a))), stroke=col, width=1.8, fill=None)
        n = int(round(a[-1]))
        zs, ps = sm.zeros_poles(F, (C0.real - r, C0.imag - r, C0.real + r, C0.imag + r))
        inside = lambda pts: sum(k for p, k in pts if abs(p - C0) < r)
        sx.text(f"Z − P = {inside(zs)} − {inside(ps)}", Q.x0 + Q.w + 8, Q.Y(n), 11, col, valign="middle")
    for t in (0, 0.5, 1):
        sx.line(Q.X(t), Q.y0 + Q.h, Q.X(t), Q.y0 + Q.h + 4, stroke=INK, width=0.8)
        sx.text(f"{t:g}", Q.X(t), Q.y0 + Q.h + 16, 11, DIM, anchor="center")
    sx.text("s", Q.x0 + Q.w + 8, Q.y0 + Q.h + 12, 12, INK)
    sx.text("arg f", Q.x0, Q.y0 - 10, 12, INK)
