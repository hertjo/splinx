from splinx import draw as sx

# The contrast modes as functions of the source colour s (horizontal), with Splinx's formulas, for a dark
# backdrop b = 0.3 (top row) and a light one, b = 0.7 (bottom row). The dashed diagonal is the source alone,
# the dotted line the backdrop. Overlay depends on which side of one half the backdrop lies, Hard Light on
# the source; Soft Light is the gentle version; Color Dodge and Color Burn saturate at 1 and 0.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def screen(b, s):
    return b + s - b * s

def hard(b, s):
    return b * 2 * s if s <= 0.5 else screen(b, 2 * s - 1)

def soft(b, s):
    if s <= 0.5:
        return b - (1 - 2 * s) * b * (1 - b)
    d = ((16 * b - 12) * b + 4) * b if b <= 0.25 else b ** 0.5
    return b + (2 * s - 1) * (d - b)

def dodge(b, s):
    return 0.0 if b <= 0 else 1.0 if s >= 1 else min(b / (1 - s), 1.0)

def burn(b, s):
    return 1.0 if b >= 1 else 0.0 if s <= 0 else 1 - min((1 - b) / s, 1.0)

modes = [("Overlay", lambda b, s: hard(s, b)), ("Hard Light", hard), ("Soft Light", soft),
         ("Color Dodge", dodge), ("Color Burn", burn)]
S = 82

with sx.doc("bg-blend-contrast", 640, 250):
    for row, b in enumerate((0.3, 0.7)):
        for i, (name, B) in enumerate(modes):
            x0, y0 = 70 + i * 114, 14 + row * 106
            X = lambda v: x0 + S * v
            Y = lambda v: y0 + S * (1 - v)
            sx.rect(x0, y0, S, S, fill=None, stroke=DIM, width=0.8)
            sx.line(X(0), Y(0), X(1), Y(1), stroke=DIM, width=0.8, dash=[3, 2])
            sx.line(X(0), Y(b), X(1), Y(b), stroke=ORANGE, width=0.9, dash=[1, 2])
            sx.poly([(X(k / 200), Y(B(b, k / 200))) for k in range(201)], stroke=BLUE, width=1.6)
            if row == 1:
                sx.text(name, x0 + S / 2, y0 + S + 22, 13, INK, anchor="center")
        sx.tex(f"$b = {b}$", 8, 14 + row * 106 + S / 2 + 5, 13, DIM)
