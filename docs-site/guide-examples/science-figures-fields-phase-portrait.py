import numpy as np
from splinx import draw as sx
import splinx.math as sm

# the damped pendulum  θ'' + γ θ' + sin θ = 0,  as the flow of (θ, ω)
g = 0.25
def f(th, om):
    return om, -g * om - np.sin(th)
starts = [(-2 * np.pi + 0.3, 2.9), (-4.0, 2.5), (0.5, 2.35), (2.2, -2.9), (5.6, -2.0), (np.pi - 0.05, 0.0)]
cols = ["#E8590C", "#2B8A3E", "#7048E8", "#C2255C", "#1098AD", "#F08C00"]
INK = "#212529"

with sx.doc("science-figures-fields-phase-portrait", 500, 230):
    p = sx.Plot(40, 26, 270, 170, xlim=(-2 * np.pi, 2 * np.pi), ylim=(-3.2, 3.2))
    # stream lines and arrows, nullclines (dashed), the saddles' separatrices (blue), classified fixed points
    # (found by Newton's method from a grid of seeds) and six trajectories, integrated by Runge–Kutta
    pp = sm.phase_portrait(p, f, density=1.4, arrows=(17, 11), arrow="#748FFC", cap=7, starts=starts, t=40,
                           colors=cols, stream="#BAC8FF", null_u="#ADB5BD", null_v="#ADB5BD", sep="#4C6EF5", ink=INK,
                           bg="#FFFFFF", w=1.0, r=2.8)
    p.frame(xt=[(k * np.pi, s) for k, s in zip(range(-2, 3), [r"$-2\pi$", r"$-\pi$", "$0$", r"$\pi$", r"$2\pi$"])],
            yt="auto", grid=False, box=True, xl=r"$\theta$", yl=r"$\omega = \dot\theta$")

    # the angle against time for the same starts
    q = sx.Plot(360, 26, 130, 170, xlim=(0, 40), ylim=(-7, 14))
    q.frame(xt="auto", yt=[(k * np.pi, s) for k, s in zip(range(-2, 5), ["$-2\\pi$", "", "$0$", "", "$2\\pi$", "", "$4\\pi$"])],
            grid="y", xl="$t$", yl=r"$\theta(t)$")
    time = np.arange(pp["paths"].shape[0]) * 0.02
    for i, col in enumerate(cols):
        q.line(time, pp["paths"][:, i, 0], col=col, w=1.0)
    kinds = {fp.name: fp for fp in pp["points"]}
    for k, (name, x) in enumerate([("stable spiral", 50), ("saddle", 135)]):
        sm.fixed_point_mark(x, 213.8, kinds[name], r=2.4, ink=INK, bg="#FFFFFF")
        sx.tex(name, x + 7, 216, 6.5)
