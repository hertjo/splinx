# Examples for splinx.math.prob.sde. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% integrate
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
ts = np.linspace(0, 4, 401)
x0 = np.full((12, 1), 2.0)
ou = sp.integrate(x0, lambda x, s: -x, 0.7, ts, seed=1)       # Ornstein–Uhlenbeck: dX = −X dt + 0.7 dW
ode = sp.integrate(x0[:1], lambda x, s: -x, 0.0, ts)           # g = 0: the deterministic solution
P = sx.Plot(40, 20, 400, 180, (0, 4), (-2, 2.6))
with sx.doc("math-prob-sde-integrate", 480, 230):
    sx.background(t.bg)
    for i in range(ou.shape[1]):
        P.line(ts, ou[:, i, 0], col=t.violet, w=0.7)
    P.line(ts, ode[:, 0, 0], col=t.sky, w=1.8)
    P.frame(xt="auto", yt="auto", xl="$t$", yl="$X_t$")

# %% Schedule
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
ts = np.linspace(0, 1, 200)
scheds = [("VP linear", sp.Schedule.vp_linear(), t.sky), ("VP cosine", sp.Schedule.vp_cosine(), t.violet)]
P = sx.Plot(40, 20, 320, 180, (0, 1), (0, 1.05))
with sx.doc("math-prob-sde-Schedule", 480, 230):
    sx.background(t.bg)
    for i, (name, s, col) in enumerate(scheds):
        P.line(ts, s.alpha(ts), col=col, w=1.6)                  # signal α(t)
        P.line(ts, s.sigma(ts), col=col, w=1.2, dash=[4, 3])     # noise σ(t)
        sx.text(name, 385, 40 + 14 * i, 9, col)
    sx.text("solid: α(t)", 385, 76, 8, t.soft)
    sx.text("dashed: σ(t)", 385, 88, 8, t.soft)
    P.frame(xt="auto", yt="auto", xl="$t$")
