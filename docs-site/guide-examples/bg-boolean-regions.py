from splinx import draw as sx

# Two overlapping discs a and b, and the four Pathfinder results: each keeps the regions whose inside flags pass
# its truth table.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R, GAP = 32, 34

with sx.doc("bg-boolean-regions", 680, 200):
    cols = [76, 208, 340, 472, 604]
    x = cols[0]
    sx.circle(x - GAP / 2, 90, R, fill=None, stroke=BLUE, width=1.4)
    sx.circle(x + GAP / 2, 90, R, fill=None, stroke=ORANGE, width=1.4)
    sx.tex("$a$", x - GAP / 2 - 14, 90, 14, BLUE, anchor="center", valign="middle")
    sx.tex("$b$", x + GAP / 2 + 14, 90, 14, ORANGE, anchor="center", valign="middle")
    sx.text("the two shapes", x, 172, 13, DIM, anchor="center")
    ops = [(sx.union, r"$a \lor b$", "unite"), (sx.intersection, r"$a \land b$", "intersect"),
           (sx.difference, r"$a \land \lnot b$", "minus front"), (sx.exclusion, r"$a \oplus b$", "exclude")]
    for x, (op, formula, name) in zip(cols[1:], ops):
        a = lambda x=x: sx.ellipse(x - GAP / 2, 90, R, R)
        b = lambda x=x: sx.ellipse(x + GAP / 2, 90, R, R)
        op(a, b, fill="#EEF1FB", stroke=BLUE, width=1.4)()
        sx.circle(x - GAP / 2, 90, R, fill=None, stroke=DIM, width=0.8, dash=[2, 2])
        sx.circle(x + GAP / 2, 90, R, fill=None, stroke=DIM, width=0.8, dash=[2, 2])
        sx.tex(formula, x, 150, 14, INK, anchor="center")
        sx.text(name, x, 172, 13, DIM, anchor="center")
