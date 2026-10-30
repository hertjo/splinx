"""Euclid, Elements I.1: on a given segment A B, an equilateral triangle. Draw the circle about A through B and the
circle about B through A; where they cross is C, and A C = A B = B C, each a radius of one of the circles.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/euclid_i1.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
P = sx.Plot(300, 20, 640, 500, (-3.4, 3.4), (-2.66, 2.66))
G = sm.Construction(P)
A = G.point(-1.0, -0.7, "A", offset=(-16, 16))
B = G.point(1.0, -0.7, "B", offset=(8, 16))
ab = G.segment(A, B, col=t.ink, w=2.2)
ca = G.circle(A, B, col=t.violet, glow=True)
cb = G.circle(B, A, col=t.violet, glow=True)
C = G.intersect(ca, cb, 0, "C", col="#FFFFFF", glow={"color": t.sky, "size": 10}, offset=(-4, -10), anchor="center")
ac, bc = G.segment(A, C, col=t.sky, w=2.2, glow=True), G.segment(B, C, col=t.sky, w=2.2, glow=True)
tri = G.polygon(A, B, C, col=t.sky, w=0.1, fill=t.sky, opacity=18)


def caption():
    sx.tex(r"\text{Elements I.1}", 36, 80, 24, t.ink)
    sx.text("AC = AB = BC: radii of the two circles", 38, 120, 15, t.lilac)


sx.background(t.bg)
sx.add(caption, A, B)
sx.play(sx.Create(ab), duration=1.0, label="the segment")
sx.wait(0.4)
sx.play(sx.Create(ca), duration=1.6, label="circle about A")
sx.play(sx.Create(cb), duration=1.6, label="circle about B")
sx.play(sx.FadeIn(C), duration=0.6, label="they meet at C")
sx.play(sx.Create(ac), sx.Create(bc), duration=1.2, label="join")
sx.play(sx.FadeIn(tri), duration=0.8)
sx.wait(1.5)
sx.Anim("euclid_i1", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
