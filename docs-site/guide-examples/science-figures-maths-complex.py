import numpy as np
import splinx.math as sm
from splinx import draw as sx

# the argument principle: f has zeros at ±1 and a double zero at 1 + i, a pole at −i
f = lambda z: (z ** 2 - 1) * (z - 1 - 1j) ** 2 / (z + 1j)
gamma = sm.circle_contour(0.3 + 0.2j, 1.55)
w = sm.winding_number([f(gamma(t)) for t in np.linspace(0, 1, 2000)], 0)
I = sm.contour_integral(lambda z: (2 * z / (z ** 2 - 1) + 2 / (z - 1 - 1j) - 1 / (z + 1j)), gamma)

def zero(x, y):          # a zero: an open ring
    sx.circle(x, y, 3.6, fill="#FFFFFF", stroke="#212529", width=1.4)

def pole(x, y):          # a pole: a cross, on a white halo so it reads on any colour
    for col, w in (("#FFFFFF", 3.4), ("#212529", 1.5)):
        sx.line(x - 4, y - 4, x + 4, y + 4, color=col, width=w)
        sx.line(x - 4, y + 4, x + 4, y - 4, color=col, width=w)

with sx.doc("science-figures-maths-complex", 460, 270):
    p = sx.Plot(30, 20, 240, 240, xlim=(-2.2, 2.2), ylim=(-2.2, 2.2))
    sm.domain_color(p, f, modulus="lines")                        # hue = arg f, lines where |f| is a power of 2
    t = np.linspace(0, 1, 400)
    z = gamma(t)
    p.line(z.real, z.imag, col="#FFFFFF", w=1.4)
    for x, y in [(-1, 0), (1, 0), (1, 1)]:
        zero(float(p.X(x)), float(p.Y(y)))
    pole(float(p.X(0)), float(p.Y(-1)))
    for (x, y), s in [((-1, 0), "$-1$"), ((1, 0), "$1$"), ((1, 1), r"$1+i$, double"), ((0, -1), "$-i$")]:
        p.text(s, x, y, size=10, col="#212529", dx=7, dy=-6, bg="#FFFFFF")
    sx.rect(30, 20, 240, 240, fill=None, stroke="#212529", width=0.6)

    # the counting, written out beside the picture
    sx.tex(r"$f(z) = \dfrac{(z^2 - 1)(z - 1 - i)^2}{z + i}$", 290, 50, 9)
    sx.tex(r"$\dfrac{1}{2\pi i}\oint_\gamma \dfrac{f'(z)}{f(z)}\,dz = Z - P$", 290, 110, 9)
    sx.tex(rf"$= {I.imag / (2 * np.pi):.3f} \approx {w}$", 336, 140, 9)
    sx.tex(r"$Z = 4$ zeros and $P = 1$ pole inside", 290, 172, 9, color="#495057")
    sx.tex(rf"winding number of $f \circ \gamma$ about $0$: ${w}$", 290, 192, 9, color="#495057")
    zero(296, 219)
    sx.tex("zero", 305, 222.5, 9)
    pole(356, 219)
    sx.tex("pole", 365, 222.5, 9)
