from splinx import draw as sx

# Where each line's first glyph starts, measured from its real layout (text.glyphGuides): the same lines in
# a frame without and with optical margin alignment. The frame's left edge is the dashed line; each orange tick
# is the left of a line's first ink, and the number how far it lies from the edge, in points.
INK, DIM, ORANGE = "#16143C", "#6B6F86", "#E8590C"
LINES = ["“Quotes", "Hanging", "Text", "-12 dashes", "Words", "(brackets)", "Values"]
SIZE = 16

with sx.doc("bg-optical-margin", 560, 230):
    s = sx.session()
    for x0, on, letter in ((70, False, "(a)"), (350, True, "(b)")):
        sx.text(letter, x0 - 56, 24, 13, INK)
        sx.line((x0, 34), (x0, 218), stroke=DIM, width=0.8, dash=[3, 2])
        t = s.ex("text.create", x=x0, y=40, size=SIZE, area={"width": 150, "height": 180}, text="\n".join(LINES))["id"]
        s.ex("text.setFormat", id=t, opticalMargin=on)
        g = s.ex("text.glyphGuides", id=t)
        first = {}
        for gl in g["glyphs"]:                       # the first glyph with ink on each line
            first.setdefault(gl["line"], gl)
        for i, line in enumerate(g["lines"]):
            xs, base = first[i]["x"], line["baseline"]
            sx.line((xs, base - SIZE * 0.75), (xs, base + 3), stroke=ORANGE, width=1.0)
            sx.text(f"{xs - x0:+.1f}", x0 - 8, base, 9, ORANGE if abs(xs - x0) > 0.05 else DIM, anchor="right")
