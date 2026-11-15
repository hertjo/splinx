# Examples for splinx.math.conformal. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% ConformalGrid
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-conformal-ConformalGrid", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    # the grid of the rectangle seen through z ↦ z²; the right-angle marks stay square except at 0
    G = sm.ConformalGrid(P, lambda z: z**2, domain=(-1.6, -1.2, 1.6, 1.2), marks=[0, 0.5 + 0.5j, -0.8 + 0.4j])
    G()
    sx.tex(r"$w = z^2$", 14, 26, 13, t.ink)

# %% ApplyConformal
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-2.4, 2.4), (-1.35, 1.35))
G = sm.ConformalGrid(P, domain=(-3.0, -2.0, 3.0, 2.0))
sx.background(t.bg)
sx.add(G)
sx.wait(0.3)
sx.play(sm.ApplyConformal(G, lambda z: 1 / z), duration=2.0)   # 1/z of what is there: lines become circles
sx.wait(0.5)
sx.Anim("math-conformal-ApplyConformal", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% power_path
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-2.4, 2.4), (-1.35, 1.35))
G = sm.ConformalGrid(P, domain=(-3.6, -2.4, 3.6, 2.4), marks=[0, 0.5 + 0.5j])
sx.background(t.bg)
sx.add(G)
sx.wait(0.3)
sx.play(G.to(lambda z: z**2, path=sm.power_path(2)), duration=2.2)   # z^(1+u): the angle at 0 opens evenly
sx.wait(0.5)
sx.Anim("math-conformal-power_path", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% critical_points
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: z**3 - 1.5 * z + 0.3j * z**2
crit = sm.critical_points(f, (-2, -1.2, 2, 1.2))    # the zeros of f′ in the box
with sx.doc("math-conformal-critical_points", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.0, 2.0), (-1.125, 1.125))
    sm.domain_color(P, f, brightness=0.6, modulus=None)
    sm.phase_net(P, f, n=12, color=t.ink, opacity=55, width=0.6)   # net lines meet at right angles except at f′ = 0
    for c in crit:   # the level line |f| = |f(c)| crosses itself there
        P.implicit(lambda x, y, c=c: np.abs(f(x + 1j * y)) - abs(f(c)), col=t.lilac, w=1.2, n=200)
        sx.circle(P.X(c.real), P.Y(c.imag), 6, stroke=t.ink, width=1.6)
    sx.tex(r"$f(z) = z^3 - 1.5z + 0.3iz^2$", 14, 26, 12, t.ink, bg=t.bg)
    sx.text("f′ = 0 at " + ",  ".join(f"{c.real:+.2f} {c.imag:+.2f}i" for c in crit), 14, 258, 10, t.ink, bg=t.bg)

# %% cderiv
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: z**3 - z
with sx.doc("math-conformal-cderiv", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.0, 2.0), (-1.125, 1.125))
    # |f′(z)| is the local scale factor of the map: paint it as density, shade the zeros of f′
    rows = np.linspace(1.125, -1.125, 135)
    cols = np.linspace(-2.0, 2.0, 240)
    Z = cols[None, :] + 1j * rows[:, None]
    s = np.abs(sm.cderiv(f, Z))
    P.heat(np.log1p(s), 0, np.log1p(s).max(), stops=[(0, t.bg), (0.5, t.deep), (1, t.violet)])
    for c in sm.critical_points(f, (-2, -1.1, 2, 1.1)):
        sx.circle(P.X(c.real), P.Y(c.imag), 4, stroke=t.sky, width=1.4)
    sx.tex(r"$|f'(z)|,\ f(z) = z^3 - z$", 14, 26, 12, t.ink, bg=t.bg)
    d = sm.cderiv(f, 1 + 1j)
    sx.text(f"f′(1 + i) = {d.real:.4f} {d.imag:+.4f}i", 14, 258, 10, t.ink, bg=t.bg)
