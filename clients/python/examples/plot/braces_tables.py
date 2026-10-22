"""Braces and tables: a right triangle measured by braces between its corners (the slanted one too), whose
labels turn from letters into lengths; a table of Pythagorean triples in a plain font, a highlight walking down
its rows, a cell outlined, and a brace under a column.

Run from the app's Script panel to watch it on the timeline, or: python examples/plot/braces_tables.py
(writes figs/*.mp4).
"""
from splinx import draw as sx

W, H = 480, 270
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"

A, B, C = (50.0, 200.0), (210.0, 200.0), (210.0, 80.0)
tri = lambda: sx.poly([A, B, C], closed=True, fill="#14123F", stroke=INK, width=1.4)  # noqa: E731
look = dict(size=17, color=SOFT, label_color=LILAC, gap=6, width=1.3, depth=10)
braces = [sx.BraceBetweenPoints(A, B, "$a$", **look),    # left to right: points down
          sx.BraceBetweenPoints(B, C, "$b$", **look),    # upwards: points right
          sx.BraceBetweenPoints(C, A, "$c$", **look)]    # the hypotenuse: up and to the left
shapes = [b.brace for b in braces]
labels = [b.label for b in braces]
lengths = [b.with_label(s).label for b, s in zip(braces, ("$4$", "$3$", "$5$"))]

T = sx.Table([[3, 4, 5], [5, 12, 13], [8, 15, 17], [7, 24, 25]], 300, 56, size=15, font="Inter",
             col_labels=["a", "b", "c"], lines="header", color=INK, header_color=SKY, line_color=SOFT, pad=6)
rows = [T.row(i) for i in range(4)]
plates = [T.highlight_row(i, color=VIOLET, opacity=35) for i in range(4)]
ring = T.outline(2, 2, color=SKY)
under = sx.Brace(T.column_box(2), "bottom", text="c² = a² + b²", font="Inter", size=13, color=SOFT,
                 label_color=LILAC, gap=4)

sx.background(BG)
sx.add(lambda: sx.text("braces and tables", 20, 30, 15, INK, weight="semibold"))
sx.play(sx.Create(tri), duration=1.0)
sx.play(*(sx.Create(s) for s in shapes), duration=0.9)
sx.play(sx.Lagged(*(sx.Write(lab) for lab in labels), lag=0.3), duration=1.0)
sx.wait(0.4)
sx.play(*(sx.Transform(a, b) for a, b in zip(labels, lengths)), duration=1.0)
sx.play(sx.Create(T.grid), duration=0.6)
sx.play(sx.Lagged(*(sx.FadeIn(r, lag=0.1) for r in [T.row(-1)] + rows), lag=0.25), duration=1.4)
sx.play(sx.FadeIn(plates[0]), duration=0.5)
for i in range(3):
    sx.play(sx.Transform(plates[i], plates[i + 1]), duration=0.6)
    sx.wait(0.3)
sx.play(sx.Create(ring), duration=0.7)
sx.play(sx.Create(under.brace), duration=0.6)
sx.play(sx.Write(under.label), duration=0.9)
sx.wait(1.4)
sx.Anim("braces_tables", W, H, fps=30).mp4(bg=BG)   # from the app's Script panel: also its timeline
