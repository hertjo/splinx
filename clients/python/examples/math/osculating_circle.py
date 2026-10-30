"""The osculating circle: at each point the circle that hugs the curve best (its radius 1/κ). As it rolls round the
ellipse its centre traces the evolute, an astroid-like curve with cusps where the curvature is extreme.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/osculating_circle.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
f = lambda t: (2.6 * np.cos(t), 1.5 * np.sin(t))  # noqa: E731
TS = np.linspace(0, 2 * np.pi, 600)
CURVE = np.array([f(t) for t in TS])
EV = sm.evolute(f, TS)
u = sx.Value(0.0)
P = sx.Plot(320, 30, 600, 480, (-3.4, 3.4), (-2.72, 2.72))


def figure():
    t = 2 * np.pi * u()
    P.line(CURVE[:, 0], CURVE[:, 1], col=th.sky, w=2.0, decimate=False, glow=True)
    k = max(2, int(u() * len(TS)))
    P.line(EV[:k, 0], EV[:k, 1], col=th.lilac, w=1.6, decimate=False, glow=True)
    c, r = sm.osculating_circle(f, t)
    a = np.linspace(0, 2 * np.pi, 160)
    P.line(c[0] + r * np.cos(a), c[1] + r * np.sin(a), col=th.violet, w=1.4, decimate=False)
    p = np.array(f(t))
    P.line([p[0], c[0]], [p[1], c[1]], col=th.soft, w=1.0, dash=[3, 3], decimate=False)
    sx.circle(float(P.X(p[0])), float(P.Y(p[1])), 4.5, fill="#FFFFFF", stroke=None, glow={"color": th.sky, "size": 10})
    sx.circle(float(P.X(c[0])), float(P.Y(c[1])), 3.5, fill=th.lilac, stroke=None)


def caption():
    t = 2 * np.pi * u()
    _, r = sm.osculating_circle(f, t)
    sx.tex(r"\text{osculating circle}", 40, 80, 24, th.ink)
    sx.decimal(1 / r, 40, 125, 18, digits=3, color=th.violet, prefix=r"$\kappa = 1/r = $")
    sx.text("its centre traces the evolute", 42, 165, 14, th.lilac)


sx.background(th.bg)
sx.add(figure, caption)
sx.play(u.to(1.0), duration=14, ease="linear", label="round the ellipse")
sx.wait(1.0)
sx.Anim("osculating_circle", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
