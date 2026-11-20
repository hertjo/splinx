from splinx import draw as sx
from splinx.client import Session

# wiggle evaluated by the engine (anim.valueAt) on a property whose value is 0: one octave, then four
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
T1, N = 6.0, 1200


def samples(expr):
    s = Session()
    try:
        s.ex("file.new", width=100, height=100)
        dot = s.ex("shape.ellipse", x=0, y=0, width=10, height=10)["id"]
        s.ex("anim.settings", duration=T1)
        s.ex("anim.setExpression", ids=[dot], prop="x", expr=expr)
        return [(k * T1 / N, s.ex("anim.valueAt", id=dot, prop="x", t=k * T1 / N)) for k in range(N + 1)]
    finally:
        s.close()


ROWS = [("(a)", "wiggle(1, 10)", 10.0, BLUE), ("(b)", "wiggle(1, 10, 4, 0.5)", 18.75, ORANGE)]
X0, UX, UY = 80, 100, 2.6
X = lambda t: X0 + UX * t

with sx.doc("bg-expr-wiggle", 700, 300):
    for i, (tag, expr, bound, col) in enumerate(ROWS):
        y0 = 75 + 150 * i
        Y = lambda v: y0 - UY * v
        sx.line(X(0), y0, X(T1), y0, stroke="#D9D7E2", width=0.8)
        for b in (bound, -bound):
            sx.line(X(0), Y(b), X(T1), Y(b), stroke=DIM, width=0.9, dash=[3, 2.5])
            sx.text(f"{b:+g}", X(0) - 8, Y(b), 11, DIM, anchor="right", valign="middle")
        sx.text("0", X(0) - 8, y0, 11, DIM, anchor="right", valign="middle")
        sx.poly([(X(t), Y(v)) for t, v in samples(expr)], stroke=col, width=1.5)
        sx.text(tag, X(0), Y(bound) - 12, 13, INK)
        sx.text(expr, X(0) + 26, Y(bound) - 12, 12, col)
    for s_ in range(7):
        sx.line(X(s_), 278, X(s_), 282, stroke=INK, width=0.9)
        sx.text(f"{s_} s", X(s_), 295, 11, DIM, anchor="center")
    sx.line(X(0), 278, X(T1), 278, stroke=INK, width=0.9)
