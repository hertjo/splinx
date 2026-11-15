from splinx import draw as sx

# Six blend modes as functions of the source s, for one backdrop value b = 0.3. The dashed diagonal is Normal
# (the source alone), the dotted line the backdrop.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
b = 0.3
modes = [("Multiply", lambda s: b * s), ("Screen", lambda s: 1 - (1 - b) * (1 - s)),
         ("Darken", lambda s: min(b, s)), ("Lighten", lambda s: max(b, s)),
         ("Difference", lambda s: abs(b - s)), ("Exclusion", lambda s: b + s - 2 * b * s)]
S = 82

with sx.doc("bg-blend-curves", 680, 150):
    for i, (name, B) in enumerate(modes):
        x0, y0 = 26 + i * 110, 24
        X = lambda v: x0 + S * v
        Y = lambda v: y0 + S * (1 - v)
        sx.rect(x0, y0, S, S, fill=None, stroke=DIM, width=0.8)
        sx.line(X(0), Y(0), X(1), Y(1), stroke=DIM, width=0.8, dash=[3, 2])
        sx.line(X(0), Y(b), X(1), Y(b), stroke=ORANGE, width=0.9, dash=[1, 2])
        sx.poly([(X(k / 100), Y(B(k / 100))) for k in range(101)], stroke=BLUE, width=1.6)
        sx.text(name, x0 + S / 2, y0 + S + 26, 13, INK, anchor="center")
