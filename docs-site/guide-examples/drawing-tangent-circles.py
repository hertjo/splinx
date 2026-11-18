from splinx import draw as sx

INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
SHAPE = "#E9EBF2"
# A disc, an ellipse and a rounded square, and every circle that touches all three: what the Tangent Circle tool
# draws with the three shapes picked (path.tangentCircle).
look = dict(fill=SHAPE, stroke=INK, width=1.2)
disc = lambda: sx.circle(158, 136, 20, **look)                # noqa: E731
oval = lambda: sx.ellipse(252, 128, 30, 14, **look)           # noqa: E731
block = lambda: sx.rect(186, 176, 36, 26, radius=6, **look)  # noqa: E731

with sx.doc("drawing-tangent-circles", 400, 256):
    found = sx.tangent_circles(disc, oval, block)
    for x, y, r in found:
        sx.circle(x, y, r, fill=None, stroke=BLUE, width=0.8)
    for shape in (disc, oval, block):
        shape()
    sx.text(f"{len(found)} circles touch all three shapes", 200, 246, 10, DIM, anchor="center")
