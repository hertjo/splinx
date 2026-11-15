from splinx import draw as sx

# The share of the way e(x) against the share of the time x for the built-in eases (left) and for two cubic-Bézier
# eases whose handles leave [0, 1] (right). The dashed diagonal is Linear.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
U, LO, HI = 150, -0.15, 1.15

def bezier_ease(x1, y1, x2, y2):
    def bx(s):
        return 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s * s * x2 + s ** 3
    def dbx(s):
        return 3 * (1 - s) ** 2 * x1 + 6 * (1 - s) * s * (x2 - x1) + 3 * s * s * (1 - x2)
    def e(x):
        s = x
        for _ in range(8):
            d = dbx(s)
            if abs(d) < 1e-6:
                break
            s = min(1.0, max(0.0, s - (bx(s) - x) / d))
        return 3 * (1 - s) ** 2 * s * y1 + 3 * (1 - s) * s * s * y2 + s ** 3
    return e

def panel(x0, curves):
    X = lambda v: x0 + U * v
    Y = lambda v: 10 + U * (HI - v)
    for level in (0, 1):
        sx.line(X(0), Y(level), X(1), Y(level), stroke=DIM, width=0.8, dash=[1, 2])
    sx.line(X(0), Y(LO), X(0), Y(HI), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(1), Y(1), stroke=DIM, width=0.8, dash=[3, 2])
    for i, (f, col, label) in enumerate(curves):
        sx.poly([(X(k / 120), Y(f(k / 120))) for k in range(121)], stroke=col, width=1.6)
        ly = Y(1) + 22 * i
        sx.line(X(1) + 26, ly, X(1) + 46, ly, stroke=col, width=1.6)
        sx.text(label, X(1) + 54, ly, 13, INK, valign="middle")
    sx.tex("$x$", X(1), Y(LO) + 16, 13, INK, anchor="center")

with sx.doc("bg-easing-curves", 680, 230):
    panel(56, [(lambda x: 3 * x * x - 2 * x ** 3, BLUE, "Smooth"),
               (lambda x: x ** 3, INK, "Ease in"),
               (lambda x: 1 - (1 - x) ** 3, ORANGE, "Ease out")])
    panel(380, [(bezier_ease(0.34, 1.56, 0.64, 1.0), BLUE, "Overshoot"),
                (bezier_ease(0.36, 0.0, 0.66, -0.56), ORANGE, "Anticipate")])
    sx.tex("$e(x)$", 48, 10 + U * (HI - 1), 13, INK, anchor="right", valign="middle")
