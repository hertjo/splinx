"""Layout: a row of cards arranged around the centre, labels placed under them, a tag that follows a moving dot.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/layout.py (writes figs/*.mp4).
"""
from splinx import draw as sx

x = sx.Value(40.0)
cols = ["#3B5BDB", "#E8862A", "#0500B5", "#B9C3F7"]
cards = [(lambda c=c: sx.rect(0, 0, 54, 40, radius=6, fill=c, stroke=None)) for c in cols]
row = sx.arrange(*cards, buff=14, at=(190, 70))
labels = [sx.next_to(lambda k=k: sx.tex(rf"$c_{k}$", 0, 0, 11), card, "below", buff=5) for k, card in enumerate(row)]
dot = lambda: sx.circle(x(), 165, 6, fill="#1B2A4A", stroke=None)
tag = sx.next_to(lambda: sx.tex(r"$x$", 0, 0, 11), dot, "above", buff=3)

sx.play(sx.Lagged(*[sx.Grow(r) for r in row]), duration=1.2)
sx.play(sx.Lagged(*[sx.FadeIn(l, shift=(0, -6)) for l in labels]), duration=0.8)
sx.add(dot, tag)
sx.play(x.to(340), sx.Rotate(row[1], 90), duration=2)
sx.play(x.to(40), sx.Rotate(row[1], -90), duration=1.5)
sx.wait(0.3)
sx.Anim("layout", 380, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
