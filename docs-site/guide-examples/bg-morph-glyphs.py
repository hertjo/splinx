from splinx import draw as sx
# lint-ok: the dashed boxes mark the fading parentheses on purpose
from splinx.anim.morphs import Morph

# How Morph pairs the glyphs of (x+y)=z with those of y+x=z, from its real correspondence. Glyphs that keep
# their place drop straight down (blue); x and y swap places (orange); the parentheses have no partner and fade
# (dashed boxes).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
A = lambda: sx.tex(r"$(x + y) = z$", 160, 58, 30, INK)
B = lambda: sx.tex(r"$y + x = z$", 172, 196, 30, INK)

m = Morph(A, B)
with sx.doc("bg-morph-glyphs", 520, 230):
    top = max(it.bbox()[3] for it in m.a.items) + 8
    bottom = min(it.bbox()[1] for it in m.b.items) - 8
    for j, i, _ in m.pairs:
        a, b = m.a.items[i].bbox(), m.b.items[j].bbox()
        x0, x1 = (a[0] + a[2]) / 2, (b[0] + b[2]) / 2
        moved = abs(x1 - x0) > 20
        sx.line(x0, top, x1, bottom, stroke=ORANGE if moved else BLUE, width=1.3)
    A()
    B()
    for it, _ in m.gone + m.new:
        x0, y0, x1, y1 = it.bbox()
        sx.rect(x0 - 3, y0 - 3, x1 - x0 + 6, y1 - y0 + 6, fill=None, stroke=ORANGE, width=1.0, dash=[3, 2])
    sx.text("before", 30, 58, 13, DIM)
    sx.text("after", 30, 196, 13, DIM)
