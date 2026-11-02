"""Curvature of plane curves, as in a discrete differential geometry lecture, from a Penrose trio. Left, a smooth
curve (a spline through points the optimiser places: first round and convex, then dented, Penrose's layout
stages); a point glides along it with its tangent T, normal N and osculating circle, of radius 1/κ. Right, a
discrete curve: at the vertex p_i the turning angle θ_i, from the previous edge carried on to the next, and the
circle through p_i and its neighbours (θ_i, 2 sin(θ_i/2), 2 tan(θ_i/2) and one over that circle's radius are the
usual discrete curvatures).

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_curvature.py (writes figs/*.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1000, 560
th = sm.math_theme()
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "curvature" + e)).read() for e in (".domain", ".substance", ".style"))
D = sx.penrose(domain, substance, style, x=40, y=70, seed=3)
settle, glide = sx.Value(0.0), sx.Value(0.0)
N = 12 * 16   # samples along the drawn spline


def text():
    sx.text("curvature of plane curves", 40, 50, 24, th.ink)
    sx.tex(r"$\kappa = 1/r$", 250, 540, 18, th.sky, anchor="center")
    sx.tex(r"$\kappa_i = \theta_i,\ 2\sin\frac{\theta_i}{2},\ 2\tan\frac{\theta_i}{2},\ \frac1{r_i}$", 730, 540, 18,
           th.sky, anchor="center")


def figure():
    D.params["s"] = glide() * N
    D.settle(settle())


sx.background(th.bg)
sx.add(text, figure)
sx.play(settle.to(1.0), duration=3, ease="out_cubic", label="settle: round, then dented")
sx.wait(0.5)
sx.play(glide.to(1.0), duration=9, ease="linear", label="the osculating circle along the curve")
sx.wait(1)
sx.Anim("penrose_curvature", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
