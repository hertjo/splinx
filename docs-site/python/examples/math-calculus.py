# Examples for splinx.math.calculus. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% fplot
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-calculus-fplot", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 380, 200, (-6, 6), (-4, 4))
    sx.multi([[(P.X(-6), P.Y(0)), (P.X(6), P.Y(0))], [(P.X(0), P.Y(-4)), (P.X(0), P.Y(4))]], stroke=t.major, width=0.8)
    sm.fplot(P, np.tan, color=t.sky, width=1.6)                      # cut cleanly at every pole
    sm.fplot(P, lambda x: 1 / x, color=t.violet, width=1.6)
    sm.fplot(P, lambda x: np.sin(1 / x), color=t.lilac, width=1.2)   # dense samples near 0
    sx.tex(r"$\tan x$", P.X(-3.3), P.Y(3.3), 11, t.sky, anchor="center")
    sx.tex(r"$1/x$", P.X(4.6), P.Y(1.4), 11, t.violet, anchor="center")
    sx.tex(r"$\sin(1/x)$", P.X(3.2), P.Y(-1.6), 11, t.lilac, anchor="center")

# %% derivative
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x: np.sin(x) * np.exp(-0.15 * x * x) * 2
with sx.doc("math-calculus-derivative", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 380, 200, (-4, 4), (-2.4, 2.4))
    sx.multi([[(P.X(-4), P.Y(0)), (P.X(4), P.Y(0))], [(P.X(0), P.Y(-2.4)), (P.X(0), P.Y(2.4))]], stroke=t.major, width=0.8)
    sm.fplot(P, f, color=t.ink, width=1.6)
    sm.fplot(P, lambda x: sm.derivative(f, x), color=t.sky, width=1.4)          # f'
    sm.fplot(P, lambda x: sm.derivative(f, x, n=2), color=t.violet, width=1.2)   # f''
    sx.tex(r"$f$", P.X(1.35), P.Y(1.95), 11, t.ink, anchor="center")
    sx.tex(r"$f'$", P.X(0.5), P.Y(2.2), 11, t.sky, anchor="center")
    sx.tex(r"$f''$", P.X(1.05), P.Y(-2.2), 11, t.violet, anchor="center")
    sx.text(f"f'(0) = {sm.derivative(f, 0.0):.6f}", 28, 36, 10, t.soft)

# %% Tangent
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x: 0.35 * x**3 - 1.1 * x**2 + 0.9 * x + 1.0
P = sx.Plot(20, 20, 380, 200, (-1.0, 3.6), (-0.6, 3.0))
tg = sm.Tangent(P, f, x=0.6, h=1.4)     # the secant through x and x + h; tg.approach(0) turns it into the tangent
sx.background(t.bg)
sx.add(lambda: sx.multi([[(P.X(-1), P.Y(0)), (P.X(3.6), P.Y(0))], [(P.X(0), P.Y(-0.6)), (P.X(0), P.Y(3))]],
                        stroke=t.major, width=0.8), tg)
sx.wait(0.3)
sx.play(tg.approach(0.0), duration=2.0)
sx.wait(0.5)
sx.Anim("math-calculus-Tangent", 420, 240, fps=20).mp4(scale=1.3, bg=t.bg)

# %% EpsilonDelta
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = lambda x: 0.5 * x**2 + 0.4
with sx.doc("math-calculus-EpsilonDelta", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 380, 200, (-1.0, 3.0), (-0.4, 2.6))
    sx.multi([[(P.X(-1), P.Y(0)), (P.X(3), P.Y(0))], [(P.X(0), P.Y(-0.4)), (P.X(0), P.Y(2.6))]], stroke=t.major, width=0.8)
    ed = sm.EpsilonDelta(P, g, a=1.2, eps=0.45)   # the ε band, the largest δ that keeps the graph inside it
    ed()

# %% epsilon_delta
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = lambda x: 0.5 * x**2 + 0.4
eps = np.geomspace(1.0, 0.01, 40)
delta = [sm.epsilon_delta(g, 1.2, e) for e in eps]     # δ(ε) for the limit of g at 1.2
with sx.doc("math-calculus-epsilon_delta", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(50, 20, 350, 190, (0, 1.0), (0, 0.8))
    sx.multi([[(P.X(0), P.Y(0)), (P.X(1), P.Y(0))], [(P.X(0), P.Y(0)), (P.X(0), P.Y(0.8))]], stroke=t.major, width=0.8)
    sx.text("ε", P.X(1.0), P.Y(0) + 14, 11, t.soft, anchor="center")
    sx.text("δ(ε)", P.X(0) - 6, P.Y(0.8) + 4, 11, t.soft, anchor="right")
    P.line(eps, delta, col=t.sky, w=1.6)
    P.dots(eps[::4], delta[::4], r=2, col=t.lilac)
    sx.text("δ(ε) ≈ ε / 1.2 near a = 1.2 (slope of g there)", 60, 232, 10, t.soft)

# %% taylor_coeffs
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
c = sm.taylor_coeffs(np.exp, 0.0, n=8)   # 1, 1, 1/2, 1/6, …
with sx.doc("math-calculus-taylor_coeffs", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(40, 50, 360, 160, (-0.6, 8.6), (0, 1.15))
    P.bars(np.arange(9), c, width=0.6, col=t.sky, labels=False)
    for k, a in enumerate(c):
        sx.text(f"{a:.4f}", P.X(k), P.Y(a) - 6, 8, t.lilac, anchor="center")
        sx.text(f"a{k}", P.X(k), P.Y(0) + 14, 9, t.soft, anchor="center")
    sx.tex(r"$e^x = \sum_k a_k x^k,\quad a_k = 1/k!$", 210, 32, 12, t.ink, anchor="center")

# %% convergence_radius
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x: 1 / (1 + x**2)
R = sm.convergence_radius(f, 0.0)            # from the coefficients: 1, the distance to the poles ±i
with sx.doc("math-calculus-convergence_radius", 420, 240):
    sx.background(t.bg)
    Q = sx.Plot(110, 20, 200, 200, (-2, 2), (-2, 2))
    sx.multi([[(Q.X(-2), Q.Y(0)), (Q.X(2), Q.Y(0))], [(Q.X(0), Q.Y(-2)), (Q.X(0), Q.Y(2))]], stroke=t.major, width=0.8)
    sx.circle(Q.X(0), Q.Y(0), Q.X(R) - Q.X(0), fill=t.sky, opacity=18, stroke=t.lilac, width=1.2, dash=[4, 3])
    for p in (1j, -1j):
        sx.circle(Q.X(p.real), Q.Y(p.imag), 4, stroke=t.violet, width=1.4)
    sx.tex(r"$f(z) = \dfrac{1}{1+z^2}$", 24, 60, 14, t.ink)
    sx.text(f"R = {R:.4f}", 330, 118, 12, t.sky)

# %% TaylorSeries
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-calculus-TaylorSeries", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 380, 200, (-2.2, 2.2), (-0.6, 1.6))
    sx.multi([[(P.X(-2.2), P.Y(0)), (P.X(2.2), P.Y(0))], [(P.X(0), P.Y(-0.6)), (P.X(0), P.Y(1.6))]], stroke=t.major, width=0.8)
    ts = sm.TaylorSeries(P, lambda x: 1 / (1 + x**2), order=10, poles=[1j, -1j])   # T_10, converging on (−1, 1)
    ts()
    sx.tex(rf"$T_{{10}}(x) = {ts.tex(10, terms=4)}$", 30, 228, 10, t.ink)

# %% integrate
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x: np.exp(-x * x)
I = sm.integrate(f, -2.0, 2.0)
with sx.doc("math-calculus-integrate", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(20, 40, 380, 170, (-3, 3), (-0.1, 1.15))
    xs = np.linspace(-2, 2, 200)
    P.area(xs, np.zeros_like(xs), f(xs), t.sky, op=35)
    sx.multi([[(P.X(-3), P.Y(0)), (P.X(3), P.Y(0))]], stroke=t.major, width=0.8)
    sm.fplot(P, f, color=t.ink, width=1.6)
    sx.tex(rf"$\int_{{-2}}^{{2}} e^{{-x^2}}\,dx = {I:.12f}$", 210, 28, 12, t.ink, anchor="center")

# %% Accumulation
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x: np.sin(x) + 0.25
with sx.doc("math-calculus-Accumulation", 480, 240):
    sx.background(t.bg)
    P = sx.Plot(16, 20, 220, 200, (-0.2, 6.6), (-1.4, 1.4))
    Q = sx.Plot(256, 20, 210, 200, (-0.2, 6.6), (-0.4, 3.4))
    for p in (P, Q):
        sx.multi([[(p.X(p.xa), p.Y(0)), (p.X(p.xb), p.Y(0))], [(p.X(0), p.Y(p.ya)), (p.X(0), p.Y(p.yb))]], stroke=t.major, width=0.8)
    acc = sm.Accumulation(P, f, a=0.0, x=4.4, panel=Q)   # area from 0 to x on the left, F(x) on the right
    acc()

# %% darboux
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = lambda x: 0.5 + 0.35 * np.sin(2 * x) + 0.1 * x
ns = [2, 4, 8, 16, 32, 64, 128]
LU = [sm.darboux(g, 0.0, 3.2, n) for n in ns]   # (lower, upper) for each partition
with sx.doc("math-calculus-darboux", 420, 240):
    sx.background(t.bg)
    P = sx.Plot(50, 30, 350, 170, (0.5, 7.5), (1.2, 2.8))
    sx.multi([[(P.X(0.5), P.Y(1.2)), (P.X(7.5), P.Y(1.2))]], stroke=t.major, width=0.8)
    k = np.arange(1, 8)
    P.line(k, [l for l, _ in LU], col=t.sky, w=1.6)
    P.line(k, [u for _, u in LU], col=t.violet, w=1.6)
    P.line([0.5, 7.5], [sm.integrate(g, 0, 3.2)] * 2, col=t.lilac, w=0.8, dash=[4, 3])
    sx.text("lower sum", P.X(1.2), P.Y(LU[0][0]) + 14, 10, t.sky)
    sx.text("upper sum", P.X(1.2), P.Y(LU[0][1]) - 8, 10, t.violet)
    sx.text("n = 2, 4, 8, … 128 cells", 210, 230, 10, t.soft, anchor="center")

# %% Darboux
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
P = sx.Plot(20, 20, 380, 200, (-0.2, 3.4), (-0.15, 1.4))
D = sm.Darboux(P, lambda x: 0.5 + 0.35 * np.sin(2 * x) + 0.1 * x, 0.0, 3.2, n=2)
sx.background(t.bg)
sx.add(lambda: sx.multi([[(P.X(-0.2), P.Y(0)), (P.X(3.4), P.Y(0))]], stroke=t.major, width=0.8), D)
sx.wait(0.2)
for _ in range(3):
    sx.play(D.refine(), duration=0.7)   # every cell splits in two: L rises, U falls
sx.wait(0.4)
sx.Anim("math-calculus-Darboux", 420, 240, fps=20).mp4(scale=1.3, bg=t.bg)
