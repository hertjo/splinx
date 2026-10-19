"""Booleans: two discs and their union, intersection, difference and exclusion, morphing one into the next.

Run from the app's Script panel to watch it on the timeline, or: python examples/geo/booleans.py (writes figs/*.mp4).
"""
from splinx import draw as sx

a = lambda: sx.circle(95, 100, 55)
b = lambda: sx.circle(155, 100, 55)
outline = lambda: (sx.circle(95, 100, 55, fill=None, stroke="#C9CCDA", width=1),
                   sx.circle(155, 100, 55, fill=None, stroke="#C9CCDA", width=1))
look = dict(fill="#3B5BDB", stroke=None, opacity=85)
shapes = [sx.union(a, b, **look), sx.intersection(a, b, **look), sx.difference(a, b, **look), sx.exclusion(a, b, **look)]
names = ["union", "intersection", "difference", "exclusion"]
labels = [(lambda n=n: sx.tex(rf"\texttt{{sx.{n}(a, b)}}", 330, 104, 11, anchor="center")) for n in names]

sx.add(outline)
sx.play(sx.FadeIn(shapes[0]), sx.FadeIn(labels[0]), duration=0.8)
for i in range(1, 4):
    sx.wait(0.6)
    sx.play(sx.Transform(shapes[i - 1], shapes[i]), sx.CrossFade(labels[i - 1], labels[i]), duration=1)
sx.wait(0.6)
sx.play(sx.Transform(shapes[3], shapes[0]), sx.CrossFade(labels[3], labels[0]), duration=1)
sx.Anim("boolean", 420, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
