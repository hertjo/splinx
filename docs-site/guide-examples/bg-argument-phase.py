import numpy as np
from splinx import draw as sx

# Left: the contour of the example, a circle round the zeros -1, 1 and the double zero 1 + i (rings) and the pole -i
# (cross). Right: the phase of f along the contour, unwrapped, as t runs once round. It climbs by three full turns,
# Z - P = 4 - 1, which is the value of the argument-principle integral.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
f = lambda z: (z ** 2 - 1) * (z - 1 - 1j) ** 2 / (z + 1j)
c, r = 0.3 + 0.2j, 1.55
t = np.linspace(0, 1, 2001)
z = c + r * np.exp(2j * np.pi * t)
ph = np.unwrap(np.angle(f(z)))
ph -= ph[0]

with sx.doc("bg-argument-phase", 660, 260):
    ox, oy, k = 125, 120, 52           # the z-plane: 52 pt per unit, y up
    Z = lambda w: (ox + k * w.real, oy - k * w.imag)
    sx.line(ox - 2.4 * k, oy, ox + 2.4 * k, oy, stroke="#D5D8E3", width=0.6)
    sx.poly([Z(w) for w in z[::10]], closed=True, stroke=BLUE, width=1.6)
    a = Z(c + r * np.exp(0.35j))
    b = Z(c + r * np.exp(0.5j))
    sx.arrow(a, b, col=BLUE, w=1.6, head=7)
    for w, lab, dx, dy, an in [(-1, "$-1$", 8, 18, "left"), (1, "$1$", 8, -8, "left"),
                               (1 + 1j, "$1+i$, double", -8, -8, "right")]:
        x, y = Z(complex(w))
        sx.poly([(x + 4 * np.cos(u), y + 4 * np.sin(u)) for u in np.linspace(0, 2 * np.pi, 24)], closed=True,
                fill="#FFFFFF", stroke=INK, width=1.3)
        sx.tex(lab, x + dx, y + dy, 13, INK, anchor=an)
    x, y = Z(-1j)
    sx.line(x - 4, y - 4, x + 4, y + 4, stroke=ORANGE, width=1.5)
    sx.line(x - 4, y + 4, x + 4, y - 4, stroke=ORANGE, width=1.5)
    sx.tex("$-i$", x - 9, y, 13, ORANGE, anchor="right", valign="middle")
    sx.tex(r"$\gamma$", *Z(c + 1.12 * r * np.exp(2.4j)), 13, BLUE, anchor="center")

    P = sx.Plot(340, 16, 280, 200, (0, 1), (-0.3, 3.6))
    sx.line(P.x0, P.y0 + P.h, P.x0 + P.w, P.y0 + P.h, stroke=INK, width=0.9)
    sx.line(P.x0, P.y0, P.x0, P.y0 + P.h, stroke=INK, width=0.9)
    for m in range(4):
        sx.line(P.x0, P.Y(m), P.x0 + P.w, P.Y(m), stroke="#D5D8E3", width=0.6, dash=[3, 2])
        sx.tex(f"${m}$" if m else "$0$", P.x0 - 8, P.Y(m), 13, INK, anchor="right", valign="middle")
    P.line(t, ph / (2 * np.pi), col=BLUE, w=1.8)
    sx.tex(r"$\arg f(\gamma(t)) / 2\pi$", P.x0 + 8, P.y0 + 6, 13, INK, valign="top")
    sx.tex("$0$", P.X(0), P.y0 + P.h + 18, 13, INK, anchor="center")
    sx.tex("$1$", P.X(1), P.y0 + P.h + 18, 13, INK, anchor="center")
    sx.tex("$t$", P.X(0.5), P.y0 + P.h + 18, 13, DIM, anchor="center")
    sx.tex(r"$Z - P = 3$", P.X(0.75), P.Y(2.8), 13, BLUE, anchor="right", valign="middle")
