import math
import random
from splinx import draw as sx

random.seed(7)
# a hand-drawn wave: noisy samples, as a pointer would deliver them
pts = [(150 + 3.4 * i, 45 + 24 * math.sin(i / 9) + random.uniform(-1.2, 1.2)) for i in range(100)]

with sx.doc("drawing-pencil-and-brushes", 500, 250):
    s = sx.session()
    sx.dots(pts, r=1.0, col="#9C9AE8")                       # the raw samples
    fitted = s.ex("path.freehand", points=pts, fidelity=4)    # fitted with a few smooth curves
    s.ex("stroke.set", ids=[fitted["id"]], weight=1.5)
    for i, brush in enumerate(["Tapered Stroke", "Dots"]):    # the same stroke through two brushes
        p = s.ex("path.freehand", points=[(x, y + 80 * (i + 1)) for x, y in pts], fidelity=4)
        s.ex("paint.setStroke", ids=[p["id"]], color="#3B5BDB")
        s.ex("brush.apply", name=brush, ids=[p["id"]])
    for y, label in [(48, "pencil"), (128, "Tapered Stroke"), (208, "Dots")]:
        sx.text(label, 20, y, 11, "#1f2a5c")
