"""The logistic map x ↦ r x (1 − x): on the left the cobweb of one orbit for the current r, on the right the
bifurcation diagram (where orbits settle for every r) with a marker sweeping along it. As r grows the fixed point
splits into a 2-cycle, a 4-cycle, … and then chaos, with windows of order inside it.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/logistic_map.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
r = sx.Value(2.8)


def cobweb():
    P = sx.Plot(60, 70, 330, 330, (0, 1), (0, 1))
    P.frame(xt="auto", yt="auto", xl="$x_n$", yl="$x_{n+1}$", grid=False)
    sm.Cobweb(P, sm.logistic(r()), 0.12, steps=60).draw(upto=60)
    sx.tex(r"$x \mapsto r\,x(1 - x)$", 60, 470, 22, t.ink)
    sx.text(f"r = {r():.3f}", 62, 505, 16, t.lilac)


def diagram():
    B = sx.Plot(470, 70, 450, 330, (2.8, 4.0), (0, 1))
    sm.bifurcation(B, name="bifurcation")
    B.frame(xt="auto", yt="auto", xl="$r$", yl="$x$", grid=False)
    x = float(B.X(r()))
    sx.line(x, 70, x, 400, stroke=t.sky, width=1.4, glow=True)


sx.background(t.bg)
sx.add(diagram, cobweb)
sx.play(r.to(3.99), duration=14, ease="smooth", label="order to chaos")
sx.wait(1.0)
sx.Anim("logistic_map", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
