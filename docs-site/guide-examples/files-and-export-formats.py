import math
import os
from splinx import draw as sx

xs = [i / 20 for i in range(-60, 61)]

with sx.doc("files-and-export-formats", 220, 150):
    P = sx.Plot(30, 30, 170, 90, (-3, 3), (0, 1.1))
    P.frame(xt=[(-2, "-2"), (0, "0"), (2, "2")], yt=[(0, "0"), (1, "1")], grid=False)
    P.line(xs, [math.exp(-x * x) for x in xs], col="#3B5BDB", w=1.4)
    sx.tex(r"$f(x) = e^{-x^2}$", 30, 18, 9)
    s = sx.session()

    s.ex("document.save", path=os.path.abspath("gaussian.splinx"))       # the editable original
    s.ex("file.saveCopy", path=os.path.abspath("gaussian.svg"))          # a copy; the document stays .splinx
    s.ex("file.saveAsTemplate", path=os.path.abspath("figure.sxtemplate"))

# Open the SVG again: it comes back as editable paths and text
opened = s.ex("document.open", path=os.path.abspath("gaussian.svg"))
print(opened["title"], len(s.ex("document.formats")["readable"]), "readable formats")
