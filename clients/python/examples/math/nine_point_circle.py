"""The nine-point circle: for any triangle, the midpoints of the sides (sky), the feet of the altitudes (lilac) and
the midpoints between the orthocentre H and the vertices (violet) lie on one circle. Move a vertex and all nine
follow, still on it.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/nine_point_circle.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
P = sx.Plot(300, 20, 640, 500, (-3.2, 3.2), (-2.5, 2.5))
G = sm.Construction(P)
s = sx.Value(0.0)
A = G.point(-2.4, -1.7, "A", offset=(-16, 14))
B = G.point(2.6, -1.7, "B", offset=(8, 14))
C = G.point(lambda: (-0.6 + 1.6 * np.sin(2 * np.pi * s()), 1.9 + 0.35 * np.cos(2 * np.pi * s())), "C")
Hh = G.orthocenter(A, B, C, "H", col=t.soft)
tri = G.polygon(A, B, C, col=t.ink, w=1.6, fill=t.panel)
sides = [G.line(A, B), G.line(B, C), G.line(C, A)]
mids = [G.midpoint(A, B), G.midpoint(B, C), G.midpoint(C, A)]
feet = [G.foot(C, sides[0]), G.foot(A, sides[1]), G.foot(B, sides[2])]
halves = [G.midpoint(Hh, A), G.midpoint(Hh, B), G.midpoint(Hh, C)]
alts = [G.segment(C, feet[0], col=t.soft, dash=[3, 3]), G.segment(A, feet[1], col=t.soft, dash=[3, 3]),
        G.segment(B, feet[2], col=t.soft, dash=[3, 3])]
nine = G.circumcircle(*mids, col=t.sky, w=2.0, glow=True)
for p, c in [(m, t.sky) for m in mids] + [(f, t.lilac) for f in feet] + [(h, t.violet) for h in halves]:
    p.styled(col=c, glow={"color": c, "size": 7}, r=4.2)


def caption():
    sx.tex(r"\text{nine points, one circle}", 36, 80, 24, t.ink)
    sx.text("midpoints of the sides", 38, 122, 14, t.sky)
    sx.text("feet of the altitudes", 38, 146, 14, t.lilac)
    sx.text("midpoints of H to the vertices", 38, 170, 14, t.violet)


sx.background(t.bg)
sx.add(tri, *alts, nine, Hh, A, B, C, *mids, *feet, *halves, caption)
sx.play(s.to(1.0), duration=14, ease="linear", label="move C")
sx.Anim("nine_point_circle", W, H, fps=30, loop=True).mp4()   # from the app's Script panel: also its timeline
