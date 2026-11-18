# lint-ok: the faults are drawn on purpose, for View › Check Layout to find; the outlines are its results
from splinx import draw as sx

# A small diagram built from the engine's own objects (text objects, a box, an axis line), as a hand-drawn
# document would be, with four faults. sx.check_layout() runs View › Check Layout on it; each issue it returns
# is outlined here as the app outlines it, with its number.
INK, BLUE, ORANGE, PALE = "#16143C", "#3B5BDB", "#E8590C", "#EEF1FB"
with sx.doc("science-figures-check-layout", 440, 230):
    s = sx.session()

    def label(text, x, y, size=13):
        s.ex("text.create", x=x, y=y, text=text, size=size, color=INK)

    sx.rect(40, 40, 150, 60, fill=PALE, stroke=BLUE, width=1.0)
    label("Encoder", 82, 76)                      # inside its box: fine
    sx.rect(250, 40, 150, 60, fill=PALE, stroke=BLUE, width=1.0)
    label("Decoder output", 205, 132)             # fine, below the boxes
    label("Latent code", 330, 108)                # half over the second box: covered
    sx.arrow((190, 70), (250, 70), col=INK, w=1.0)
    sx.line(30, 180, 410, 180, stroke=INK, width=1.0)
    label("time (s)", 360, 185)                   # on the axis: crossed
    label("loss", 60, 150)
    label("loss curve", 66, 153)                  # on top of "loss": overlap
    label("n = 4096 samples", 300, 222, size=3.5)  # fine print: tiny
    tabs: dict = {}
    for i, issue in enumerate(sx.check_layout(), 1):
        x0, y0, x1, y1 = issue["bounds"]
        sx.rect(x0 - 3, y0 - 3, x1 - x0 + 6, y1 - y0 + 6, fill=None, stroke=ORANGE, width=1.0, dash=[3, 2])
        k = tabs.setdefault((round(x0), round(y0)), [])   # two issues on one label: their numbers side by side
        k.append(i)
        sx.text(", ".join(map(str, k)) if len(k) > 1 else str(i), x0 - 3, y0 - 5, 8, ORANGE)
