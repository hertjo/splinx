"""The Frenet–Serret frame riding a trefoil knot: the tangent T, the principal normal N (towards the centre of
curvature) and the binormal B = T × N. Curvature κ (how fast T turns) and torsion τ (how fast the osculating plane
twists) are plotted as the frame goes round.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/frenet_frame.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
C = sm.SpaceCurve(lambda t: (np.sin(t) + 2 * np.sin(2 * t), np.cos(t) - 2 * np.cos(2 * t), -np.sin(3 * t)))
TS = np.linspace(0, 2 * np.pi, 900)
XYZ = C.points(TS)
KAPPA = np.array([C.curvature(t) for t in TS])
TAU = np.array([C.torsion(t) for t in TS])
u = sx.Value(0.0)


def knot():
    S = sx.Scene3D(600, H, camera=sx.orbit(0.12 * u(), az0=-55, el=28, zoom=1.15), box=((-3.3, 3.3),) * 2 + ((-1.4, 1.4),),
                   aspect=(1, 1, 0.45), ox=330, res=0.25)
    sx_, sy_, _ = S.proj(XYZ[:, 0], XYZ[:, 1], XYZ[:, 2])
    sx.poly(np.c_[sx_, sy_], True, stroke=th.deep, width=2.4, fill=None, glow={"size": 6, "opacity": 70})
    sm.frenet_arrows(S, C, 2 * np.pi * u(), length=1.1)


def plots():
    k = max(2, int(u() * len(TS)))
    for i, (vals, lab, col, lo, hi) in enumerate([(KAPPA, r"\kappa", th.sky, 0, 1.4), (TAU, r"\tau", th.violet, -1.2, 1.2)]):
        P = sx.Plot(40, 250 + 140 * i, 260, 100, (0, 2 * np.pi), (lo, hi))
        P.frame(xt=[(0, "0"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")], yt="auto", grid=False, size=9)
        P.line(TS, vals, col=th.ghost, w=1.0)
        P.line(TS[:k], vals[:k], col=col, w=1.6, decimate=False, glow=True)
        sx.decimal(vals[k - 1], 44, 236 + 140 * i, 16, digits=2, color=col, prefix=f"${lab} = $", sign=True)


def caption():
    sx.tex(r"$T,\ N,\ B$ \text{ on a trefoil}", 40, 80, 24, th.ink)
    sx.tex(r"$T' = \kappa N,\quad B' = -\tau N$", 40, 125, 18, th.lilac)


sx.background(th.bg)
sx.add(knot, plots, caption)
sx.play(u.to(1.0), duration=16, ease="linear", label="once round")
sx.Anim("frenet_frame", W, H, fps=30, loop=True).mp4()   # from the app's Script panel: also its timeline
