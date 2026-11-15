# Examples for splinx.math.contour. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% contour_integral
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: np.exp(z) / z**2
gamma = sm.circle_contour(0, 1)
I = sm.contour_integral(f, gamma)     # 2πi · Res(f, 0) = 2πi
with sx.doc("math-contour-contour_integral", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(10, 10, 280, 250, (-1.6, 1.6), (-1.43, 1.43))
    sm.domain_color(P, f, brightness=0.7, strength=0.45)
    z = gamma(np.linspace(0, 1, 200))
    sx.poly([(P.X(w.real), P.Y(w.imag)) for w in z], stroke=t.ink, width=1.6, closed=True, fill=None)
    sx.tex(r"$\oint_{|z|=1} \frac{e^z}{z^2}\,dz$", 310, 110, 14, t.ink)
    sx.text(f"= {I.real:+.6f} {I.imag:+.6f}i", 310, 150, 12, t.sky)
    sx.text(f"2πi = {2 * np.pi:.6f}i", 310, 172, 11, t.soft)

# %% residue
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: 1 / (z**2 + 1)
with sx.doc("math-contour-residue", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(10, 10, 280, 250, (-1.8, 1.8), (-1.6, 1.6))
    sm.domain_color(P, f, brightness=0.7, strength=0.45)
    for k, p in enumerate((1j, -1j)):
        r = sm.residue(f, p)        # −i/2 at i, i/2 at −i
        r = complex(round(r.real, 6) + 0.0, round(r.imag, 6) + 0.0)
        sx.circle(P.X(p.real), P.Y(p.imag), 0.25 * P.w / 3.6, stroke=t.ink, width=1.2, dash=[3, 2])
        sx.text(f"Res at {p.imag:+.0f}i = {r.real:+.3f} {r.imag:+.3f}i", 310, 120 + 26 * k, 11, t.sky)
    sx.tex(r"$f(z) = \frac{1}{z^2+1}$", 310, 80, 13, t.ink)

# %% winding_number
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
s = np.linspace(0, 1, 400, endpoint=False)
curve = 1.05 * (0.45 + np.cos(2 * np.pi * s)) * np.exp(2j * np.pi * s) - 0.5   # a limaçon: its inner loop winds twice
with sx.doc("math-contour-winding_number", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(105, 5, 270, 260, (-1.7, 1.7), (-1.64, 1.64))
    xs = np.linspace(-1.6, 1.6, 33)
    pts = (xs[None, :] + 1j * xs[:, None]).ravel()
    w = sm.winding_number(curve, pts)           # one int per point
    cols = {0: t.ghost, 1: t.sky, 2: t.lilac, -1: t.violet}
    for z, k in zip(pts, w):
        sx.dot(P.X(z.real), P.Y(z.imag), 1.6 if k == 0 else 2.2, col=cols.get(int(k), t.ink))
    sx.poly([(P.X(z.real), P.Y(z.imag)) for z in curve], stroke=t.ink, width=1.2, closed=True, fill=None)
    for k, lab in [(0, "0"), (1, "1"), (2, "2")]:
        sx.dot(400, 100 + 22 * k, 3, col=cols[k]); sx.text(f"winds {lab}×", 410, 104 + 22 * k, 10, t.soft)

# %% circle_contour
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-contour-circle_contour", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(105, 5, 270, 260, (-1.7, 1.7), (-1.64, 1.64))
    sx.multi([[(P.X(-1.7), P.Y(0)), (P.X(1.7), P.Y(0))], [(P.X(0), P.Y(-1.64)), (P.X(0), P.Y(1.64))]], stroke=t.major, width=0.8)
    for c, r, col in [(0, 1.2, t.sky), (0.5 + 0.4j, 0.5, t.violet), (-0.6 - 0.5j, 0.35, t.lilac)]:
        g = sm.circle_contour(c, r)               # γ(t) = c + r e^{2πit}, with γ.d its derivative
        z = g(np.linspace(0, 1, 120))
        sx.poly([(P.X(w.real), P.Y(w.imag)) for w in z], stroke=col, width=1.4, closed=True, fill=None)
        for tt in (0.0, 0.25, 0.5, 0.75):          # arrows along γ′: counter-clockwise
            a, d = g(tt), g.d(tt) / abs(g.d(tt)) * 0.18
            sx.arrow((P.X(a.real), P.Y(a.imag)), (P.X((a + d).real), P.Y((a + d).imag)), col=col, w=1.2)

# %% ellipse_contour
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: 1 / (z * (z - 1))
g = sm.ellipse_contour(0.5, a=1.0, b=0.5, angle=0.3)
I = sm.contour_integral(f, g)       # both poles inside: the residues 1 and −1 cancel
with sx.doc("math-contour-ellipse_contour", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(10, 10, 300, 250, (-0.9, 1.9), (-1.17, 1.17))
    sm.domain_color(P, f, brightness=0.7, strength=0.45)
    z = g(np.linspace(0, 1, 200))
    sx.poly([(P.X(w.real), P.Y(w.imag)) for w in z], stroke=t.ink, width=1.6, closed=True, fill=None)
    sx.tex(r"$\oint \frac{dz}{z(z-1)}$", 330, 110, 14, t.ink)
    sx.text(f"= {abs(I):.2e}", 330, 150, 12, t.sky)

# %% ContourIntegral
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(12, 15, 270, 240, (-2.25, 2.25), (-2.0, 2.0))
Q = sx.Plot(300, 55, 168, 160, (-4.2, 4.2), (-2.0, 6.0))
f = lambda z: np.exp(z) / (z**2 + 1)
C = sm.ContourIntegral(P, f, sm.circle_contour(1j, 0.7), panel=Q, poles=[1j, -1j])
sx.background(t.bg)
sx.add(lambda: sx.rect(Q.x0, Q.y0, Q.w, Q.h, fill=t.panel, stroke=t.ghost, width=0.8), C)
sx.wait(0.3)
sx.play(C.trace(), duration=2.3)    # I(s) grows along the walk, ending at 2πi·Res(f, i)
sx.wait(0.4)
sx.Anim("math-contour-ContourIntegral", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
