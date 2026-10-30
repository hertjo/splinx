"""The inscribed angle theorem: as P travels along the arc, the angle A P B it sees the chord under stays the same,
half the central angle A O B, read out live. (On the other, short arc it would be 180° minus that.)

Run from the app's Script panel to watch it on the timeline, or: python examples/math/inscribed_angle.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
P = sx.Plot(380, 30, 540, 480, (-3.0, 3.0), (-2.67, 2.67))
G = sm.Construction(P)
th = sx.Value(1.9)
O = G.point(0, 0, "O")
circ = G.circle(O, 2.2, col=t.violet, glow=True)
A = G.on(circ, -2.6, "A", offset=(-18, 14))
B = G.on(circ, -0.55, "B", offset=(8, 14))
X = G.on(circ, th, "P", col="#FFFFFF", glow={"color": t.sky, "size": 10}, offset=(8, -8))
legs = [G.segment(X, A, col=t.sky, glow=True), G.segment(X, B, col=t.sky, glow=True)]
spokes = [G.segment(O, A, col=t.lilac, dash=[4, 3]), G.segment(O, B, col=t.lilac, dash=[4, 3])]
inscribed = G.angle(A, X, B, radius=0.5, col=t.sky, readout=True)
central = G.angle(A, O, B, radius=0.45, col=t.lilac, readout=True)


def caption():
    sx.tex(r"$\angle APB = \tfrac12\,\angle AOB$", 40, 90, 28, t.ink)
    a, c = inscribed.degrees(), central.degrees()
    if a and c:
        sx.text(f"{a:.1f}°  =  ½ · {c:.1f}°", 42, 135, 18, t.lilac)


sx.background(t.bg)
sx.add(circ, *spokes, *legs, central, inscribed, O, A, B, X, caption)
# P stays on the long arc A…B (from B at −0.55 rad round to A at 2π − 2.6): there the angle is ½ ∠AOB
sx.play(th.to(3.45), duration=4, ease="smooth", label="towards A")
sx.play(th.to(-0.35), duration=6, ease="smooth", label="across to B")
sx.play(th.to(1.9), duration=3, ease="smooth", label="back")
sx.wait(1.0)
sx.Anim("inscribed_angle", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
