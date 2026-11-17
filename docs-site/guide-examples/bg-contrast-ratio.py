import math

from splinx import draw as sx
from splinx.deck.color import contrast, luminance
from splinx.deck.palettes import CHECKS, derive

# The WCAG contrast ratio of a colour of relative luminance Y against white, (1.05) / (Y + 0.05), and against black,
# (Y + 0.05) / 0.05, on a log scale, with the thresholds the deck checks use (the "needs" column: CHECKS). The two curves cross at
# Y = sqrt(1.05 * 0.05) - 0.05: no colour reaches 4.5 on both. The dots are the text roles of the light palette
# derived from #0E7A6D (sx.deck.palette(main="#0E7A6D", theme="light")), with their luminance and ratio.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
P = derive("#0E7A6D", "light")
NEED = {a: n for a, b, n, _ in CHECKS if b == "bg"}
ROLES = ["ink", "title", "main", "muted", "accent"]

X0, W, Y0, H = 66, 330, 22, 200
X = lambda y: X0 + W * y
Y = lambda c: Y0 + H * (1 - math.log(c) / math.log(21))
on_white = lambda y: 1.05 / (y + 0.05)
on_black = lambda y: (y + 0.05) / 0.05

with sx.doc("bg-contrast-ratio", 660, 268):
    for c in (3, 4.5, 7):
        sx.line(X0, Y(c), X0 + W, Y(c), stroke=FAINT, width=0.7, dash=[3, 2])
    sx.line(X0, Y(1), X0 + W, Y(1), stroke=INK, width=0.9)
    sx.line(X0, Y(1), X0, Y(21), stroke=INK, width=0.9)
    for c in (1, 3, 4.5, 7, 21):
        sx.line(X0 - 4, Y(c), X0, Y(c), stroke=INK, width=0.9)
        sx.tex(f"${c:g}$", X0 - 8, Y(c), 12, INK, anchor="right", valign="middle")
    for v in (0, 0.25, 0.5, 0.75, 1):
        sx.line(X(v), Y(1), X(v), Y(1) + 4, stroke=INK, width=0.9)
        sx.tex(f"${v:g}$", X(v), Y(1) + 18, 12, INK, anchor="center")
    sx.tex("$Y$", X(0.5), Y(1) + 40, 13, INK, anchor="center")
    sx.tex("$C$", X0 - 8, Y0 - 12, 13, INK, anchor="right", valign="middle")
    ys = [k / 400 for k in range(401)]
    sx.poly([(X(y), Y(on_white(y))) for y in ys], stroke=INK, width=1.5)
    sx.poly([(X(y), Y(on_black(y))) for y in ys], stroke=BLUE, width=1.5)
    sx.text("on white", X(0.66), Y(on_white(0.66)) - 16, 12, INK, anchor="center")
    sx.text("on black", X(0.62), Y(on_black(0.62)) + 22, 12, BLUE, anchor="left")
    ys_ = math.sqrt(1.05 * 0.05) - 0.05
    cx, cy, ly = X(ys_), Y(on_white(ys_)), (Y(4.5) + Y(7)) / 2
    sx.line(cx + 7, cy - 2, X(0.40) - 6, ly, stroke=ORANGE, width=0.7)
    sx.tex(f"$C = {on_white(ys_):.2f}$ on both at $Y = {ys_:.3f}$", X(0.40), ly, 12, ORANGE, valign="middle")
    # main and muted have almost the same luminance: muted is drawn as the ring around main
    for r in ("ink", "title", "muted", "main", "accent"):
        c = getattr(P, r)
        y = luminance(c)
        sx.circle(X(y), Y(on_white(y)), 6.0 if r == "muted" else 4.0, fill=c, stroke="#FFFFFF", width=1.2)
    sx.circle(cx, cy, 7, fill=None, stroke=ORANGE, width=1.0)

    # the roles of the palette: luminance, ratio on the white slide, and what the check needs
    TX = 452
    for name, x in (("$Y$", TX + 112), ("$C$", TX + 156), ("needs", TX + 200)):
        (sx.tex if name.startswith("$") else sx.text)(name, x, 34, 12, DIM, anchor="right")
    for i, r in enumerate(ROLES):
        c = getattr(P, r)
        yb = 62 + 30 * i
        sx.rect(TX, yb - 11, 14, 14, radius=2, fill=c, stroke=None)
        sx.text(r, TX + 22, yb, 12, INK)
        sx.text(f"{luminance(c):.3f}", TX + 112, yb, 12, INK, anchor="right")
        sx.text(f"{contrast(c, P.bg):.2f}", TX + 156, yb, 12, INK, anchor="right")
        sx.text(f"{NEED[r]:g}", TX + 200, yb, 12, DIM, anchor="right")
