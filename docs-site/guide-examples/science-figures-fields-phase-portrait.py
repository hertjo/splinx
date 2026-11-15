import numpy as np
from scipy.integrate import solve_ivp
from splinx import draw as sx

# the damped pendulum  θ'' + γ θ' + sin θ = 0,  as the flow of (θ, ω)
g = 0.25
def f(th, om):
    return om, -g * om - np.sin(th)
starts = [(-2 * np.pi + 0.3, 2.9), (-4.0, 2.5), (0.5, 2.35), (2.2, -2.9), (5.6, -2.0), (np.pi - 0.05, 0.0)]
cols = ["#E8590C", "#2B8A3E", "#7048E8", "#C2255C", "#1098AD", "#F08C00"]
runs = [solve_ivp(lambda t, y: f(*y), (0, 40), s, max_step=0.05) for s in starts]

with sx.doc("science-figures-fields-phase-portrait", 500, 230):
    p = sx.Plot(40, 26, 270, 170, xlim=(-2 * np.pi, 2 * np.pi), ylim=(-3.2, 3.2))
    p.streamlines(lambda x, y: f(x, y), density=1.4, col="#BAC8FF", w=0.6)       # evenly spaced stream lines
    X, Y = np.meshgrid(np.linspace(-6, 6, 17), np.linspace(-3, 3, 11))
    p.quiver(X, Y, *f(X, Y), col="#748FFC", compress="tanh", cap=7)            # the field, lengths compressed
    p.line(np.linspace(-7, 7, 2), [0, 0], col="#ADB5BD", w=0.6, dash=[3, 2])    # nullcline θ' = 0
    p.frame(xt=[(k * np.pi, s) for k, s in zip(range(-2, 3), [r"$-2\pi$", r"$-\pi$", "$0$", r"$\pi$", r"$2\pi$"])],
            yt="auto", grid=False, box=True, xl=r"$\theta$", yl=r"$\omega = \dot\theta$")
    for r, col in zip(runs, cols):
        p.line(*r.y, col=col, w=1.2)
        p.dots([r.y[0, 0]], [r.y[1, 0]], r=1.8, col=col)
    p.dots([-2 * np.pi, 0, 2 * np.pi], [0, 0, 0], r=2.8, col="#212529")                   # stable spirals
    for x in (-np.pi, np.pi):                                                               # saddles
        sx.circle(float(p.X(x)), float(p.Y(0)), 2.8, fill="#FFFFFF", stroke="#212529", width=1.0)

    # the angle against time for the same starts
    q = sx.Plot(360, 26, 130, 170, xlim=(0, 40), ylim=(-7, 14))
    q.frame(xt="auto", yt=[(k * np.pi, s) for k, s in zip(range(-2, 5), ["$-2\\pi$", "", "$0$", "", "$2\\pi$", "", "$4\\pi$"])],
            grid="y", xl="$t$", yl=r"$\theta(t)$")
    for r, col in zip(runs, cols):
        q.line(r.t, r.y[0], col=col, w=1.0)
    sx.legend([("stable spiral", "#212529", "dot")], 46, 216)
    sx.circle(118, 213.8, 2.4, fill="#FFFFFF", stroke="#212529", width=1.0)
    sx.tex("saddle", 125, 216, 6.5)
