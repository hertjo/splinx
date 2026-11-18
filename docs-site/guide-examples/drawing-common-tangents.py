from splinx import draw as sx

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SHAPE = "#E9EBF2"
# A disc and a wide ellipse, and the lines touching both (the Common Tangents tool): outer tangents in blue,
# inner ones in orange, with dots where each line touches.
disc = lambda: sx.circle(110, 96, 34, fill=SHAPE, stroke=INK, width=1.2)     # noqa: E731
oval = lambda: sx.ellipse(285, 92, 70, 40, fill=SHAPE, stroke=INK, width=1.2)  # noqa: E731

with sx.doc("drawing-common-tangents", 400, 190):
    lines = sx.common_tangents(disc, oval)
    for t in lines:
        col = BLUE if t.kind == "external" else ORANGE
        sx.line(t.start, t.end, stroke=col, width=1.3)
    disc()
    oval()
    for t in lines:
        for x, y in (t.start, t.end):
            sx.dot(x, y, 2.4, col=BLUE if t.kind == "external" else ORANGE)
    sx.text("outer tangents", 150, 172, 10, BLUE, anchor="center")
    sx.text("inner tangents", 250, 172, 10, ORANGE, anchor="center")
