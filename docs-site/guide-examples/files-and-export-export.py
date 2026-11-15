import math
import os
from splinx import draw as sx

xs = [i / 20 for i in range(-60, 61)]

# A two-panel figure for a paper, 360 x 150 pt
with sx.doc("files-and-export-export", 360, 150):
    for i, sigma in enumerate([0.6, 1.4]):
        P = sx.Plot(30 + 175 * i, 30, 140, 90, (-3, 3), (0, 0.7))
        P.frame(xt=[(-2, "-2"), (0, "0"), (2, "2")], yt=[(0, "0"), (0.5, "0.5")], grid=False)
        P.line(xs, [math.exp(-x * x / (2 * sigma**2)) / (sigma * math.sqrt(2 * math.pi)) for x in xs],
               col=["#3B5BDB", "#E8590C"][i], w=1.4)
        sx.tex(r"\textbf{(%s)} $\sigma = %g$" % ("ab"[i], sigma), 30 + 175 * i, 18, 9)
    s = sx.session()

    # PDF with real, searchable text instead of outlines
    s.ex("document.export", path=os.path.abspath("figure.pdf"), advanced={"outlineText": False})
    # SVG for a web page
    s.ex("document.export", path=os.path.abspath("figure.svg"))
    # PNG at 300 pixels per inch, on white, for slides or a journal's upload form
    png = s.ex("document.export", path=os.path.abspath("figure.png"), ppi=300, background="white")
    print(png["bytes"], "bytes")
