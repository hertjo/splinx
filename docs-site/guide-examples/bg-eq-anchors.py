from splinx import draw as sx
from splinx.tex import render

# The box TeX reports for an equation (width, height and the baseline below the top), and the twelve anchor
# points an equation can be placed by: left, centre or right, at the top, middle, baseline or bottom.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SRC, SIZE = r"$f(x) = \dfrac{1}{1 + x^2}$", 34.0
t = render(SRC, 10.0)
k = SIZE / 10.0
w, h, base = t["width"] * k, t["height"] * k, t["baseline"] * k
X, Y = 150.0, 40.0

with sx.doc("bg-eq-anchors", 640, 250):
    sx.rect(X, Y, w, h, fill="#EEF1FB", stroke=DIM, width=0.8, dash=[3, 2])
    sx.tex(SRC, X, Y, SIZE, INK, valign="top")
    sx.line(X, Y + base, X + w + 14, Y + base, stroke=ORANGE, width=0.9)  # lint-ok: the baseline runs under the glyphs
    rows = [("top", 0.0), ("middle", h / 2), ("baseline", base), ("bottom", h)]
    cols = [("left", 0.0), ("centre", w / 2), ("right", w)]
    for name, dy in rows:
        if name != "baseline":
            sx.text(name, X - 24, Y + dy + 4.5, 13, DIM, anchor="right")
        for _, dx in cols:
            sx.circle(X + dx, Y + dy, 3.2, fill=BLUE, stroke="#FFFFFF", width=1.0)  # lint-ok: anchor dots sit on the box
    for name, dx in cols:
        sx.text(name, X + dx, Y + h + 26, 13, DIM, anchor="center")
    # Width and height.
    sx.arrow((X, Y + h + 46), (X + w, Y + h + 46), col=DIM, w=0.8, both=True)
    sx.tex(r"$w$", X + w / 2, Y + h + 64, 14, INK, anchor="center")
    sx.arrow((X + w + 100, Y), (X + w + 100, Y + h), col=DIM, w=0.8, both=True)
    sx.tex(r"$h$", X + w + 110, Y + h / 2 + 5, 14, INK)
    sx.arrow((X + w + 140, Y), (X + w + 140, Y + base), col=ORANGE, w=0.8, both=True)
    sx.text("top to baseline", X + w + 150, Y + base / 2 + 5, 13, ORANGE)
    sx.text("baseline", X + w + 24, Y + base + 4.5, 13, ORANGE)
