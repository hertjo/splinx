"""Shapes: polygons, a star, a pie of sectors, a ring, arrows with options and angle marks on a triangle.

Run from the app's Script panel to watch it on the timeline, or: python examples/geo/shapes.py (writes figs/*.mp4).
"""
from splinx import draw as sx

hexa = lambda: sx.polygon(50, 55, 30, 6, fill="#B9C3F7", stroke="#3B5BDB", width=1.5)
tri = lambda: sx.polygon(120, 60, 30, 3, fill="#F6D58A", stroke="#E8862A", width=1.5)
st = lambda: sx.star(190, 58, 32, 5, fill="#0500B5", stroke=None)
pie = lambda: [sx.sector(265, 58, 32, a, b, fill=c, stroke="#FFFFFF", width=1.2)
               for a, b, c in [(90, 200, "#3B5BDB"), (200, 300, "#E8862A"), (300, 450, "#B9C3F7")]]
ring = lambda: sx.annulus(340, 58, 30, 18, fill="#1B2A4A", stroke=None)
arrows = lambda: (sx.arrow((30, 120), (130, 120), col="#1B2A4A", w=1.5, head=8, both=True),
                  sx.arrow((30, 165), (130, 165), col="#3B5BDB", w=1.5, head=8, bend=70, tip="stealth"),
                  sx.arrow((30, 185), (130, 185), col="#E8862A", w=1.5, head=6, tip="dot"))
A, B, C = (190, 190), (340, 190), (190, 110)
triangle = lambda: sx.poly([A, B, C], closed=True, stroke="#1B2A4A", width=1.2)
marks = lambda: (sx.angle(A, B, C, r=14), sx.angle(B, C, A, r=22, label=r"$\alpha$", col="#E8862A"),
                 sx.angle(C, A, B, r=16, label=r"$\beta$", col="#3B5BDB"))

sx.play(sx.Lagged(*[sx.Grow(f) for f in (hexa, tri, st, pie, ring)], lag=0.3), duration=1.6)
sx.play(sx.Create(arrows, lag=0.3), duration=1.4)
sx.play(sx.Create(triangle), duration=0.8)
sx.play(sx.FadeIn(marks, lag=0.4), duration=1)
sx.wait(1.2)
sx.Anim("shapes", 380, 210, fps=30).mp4()   # from the app's Script panel: also its timeline
