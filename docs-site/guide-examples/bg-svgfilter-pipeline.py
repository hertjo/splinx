import numpy as np
from splinx import draw as sx

# The default "Drop Shadow" SVG filter, cut after each primitive: every panel is the same star drawn through the
# filter's first k primitives by the app's own filter interpreter, so the pictures are the intermediate results the
# filter computes. The checkerboard shows where the result is transparent. Scale 2 doubles the filter's lengths
# (standard deviation 5 pt, offset (6, 8) pt).
INK, DIM, BLUE, ORANGE, CHECK = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#EEF0F6"
HEAD = '<filter id="Drop Shadow" x="-25%" y="-25%" width="160%" height="160%" color-interpolation-filters="sRGB">'
STEPS = [
    '<feGaussianBlur in="SourceAlpha" stdDeviation="2.5"/>',
    '<feOffset dx="3" dy="4" result="offset"/>',
    '<feFlood flood-color="#1b1f2a" flood-opacity="0.42"/><feComposite in2="offset" operator="in"/>',
    '<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>',
]
TITLES = ["SourceGraphic", "feGaussianBlur", "feOffset", "feFlood, feComposite", "feMerge"]
NOTES = ["the object", "in = SourceAlpha", "dx = 6, dy = 8", "in2 = the offset", "the object on top"]
MATHS = [r"$I$", r"$G_\sigma * \alpha_I$", r"$S(x - \Delta)$", r"$c\,a\;\alpha_S(x - \Delta)$", r"$I + (1 - \alpha_I)\,C$"]
P, GAP, TOP = 132, 46, 58                          # panel size, gap between panels, panel top


def star(cx, cy, r1, r2, n=5):
    t = -np.pi / 2 + np.arange(2 * n) * np.pi / n
    r = np.where(np.arange(2 * n) % 2 == 0, r1, r2)
    return np.c_[cx + r * np.cos(t), cy + r * np.sin(t)]


W = 5 * P + 4 * GAP + 40
with sx.doc("bg-svgfilter-pipeline", W, 262):
    for k in range(5):
        x0 = 20 + k * (P + GAP)
        cells = 11
        c = P / cells
        sx.rect(x0, TOP, P, P, fill="#FFFFFF", stroke=None)
        for i in range(cells):
            for j in range(cells):
                if (i + j) % 2 == 0:
                    sx.rect(x0 + i * c, TOP + j * c, c, c, fill=CHECK, stroke=None)
        sx.rect(x0, TOP, P, P, fill=None, stroke="#C9CCDA", width=0.7)
        fx = [] if k == 0 else [sx.svg_filter("Drop Shadow", xml=HEAD + "".join(STEPS[:k]) + "</filter>", scale=2)]
        sx.poly(star(x0 + P / 2 - 6, TOP + P / 2 - 7, 44, 19), closed=True, fill=BLUE, stroke=None, effects=fx)
        sx.text(TITLES[k], x0 + P / 2, TOP - 26, 12.5, INK, anchor="center")
        sx.text(NOTES[k], x0 + P / 2, TOP - 9, 10.5, DIM, anchor="center")
        sx.tex(MATHS[k], x0 + P / 2, TOP + P + 30, 14, ORANGE if k == 4 else INK, anchor="center")
        if k < 4:
            y = TOP + P / 2
            sx.arrow((x0 + P + 8, y), (x0 + P + GAP - 8, y), col=DIM, w=0.9, head=5)
