from splinx import draw as sx
from splinx.anim.timeline import EASINGS

# The Timeline's Smooth (the cubic 3u^2 - 2u^3) and the scripts' "smooth" (the quintic EASINGS["smooth"]): the share of
# the way (left) and the speed, its slope (right). Both start and stop at rest; the quintic also starts and stops
# with no jolt, since its speed leaves zero flat, and peaks higher in the middle to make up for it.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
cubic = lambda u: u * u * (3 - 2 * u)
quintic = EASINGS["smooth"]
U = 150


def deriv(f, u, h=1e-4):
    return (f(min(1, u + h)) - f(max(0, u - h))) / (min(1, u + h) - max(0, u - h))


def panel(x0, top, f_of, label_y):
    X = lambda u: x0 + U * u
    Y = lambda v: 30 + U * (top - v) / top
    sx.line(X(0), Y(0), X(1), Y(0), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(0), Y(top), stroke=INK, width=0.9)
    for f, col in ((cubic, BLUE), (quintic, ORANGE)):
        sx.poly([(X(k / 200), Y(f_of(f, k / 200))) for k in range(201)], stroke=col, width=1.6)
    sx.tex("$u$", X(1) + 8, Y(0) + 4, 13, INK)
    sx.tex(label_y, X(0), Y(top) - 10, 13, INK, anchor="center")
    return X, Y


with sx.doc("bg-smooth-speed", 640, 240):
    panel(60, 1.0, lambda f, u: f(u), "$e(u)$")
    X, Y = panel(400, 2.0, lambda f, u: deriv(f, u), "$e'(u)$")
    sx.tex("$1.5$", X(0) - 8, Y(1.5) + 4, 13, DIM, anchor="right")
    sx.tex("$1.875$", X(0) - 8, Y(1.875) + 4, 13, DIM, anchor="right")
    sx.line(X(0), Y(1.5), X(0.5), Y(1.5), stroke=DIM, width=0.7, dash=[1, 2])
    sx.line(X(0), Y(1.875), X(0.5), Y(1.875), stroke=DIM, width=0.7, dash=[1, 2])
    sx.line(80, 222, 100, 222, stroke=BLUE, width=1.6)
    sx.tex("$3u^2 - 2u^3$", 108, 226, 13, INK)
    sx.text("Timeline", 200, 222, 13, DIM, valign="middle")
    sx.line(330, 222, 350, 222, stroke=ORANGE, width=1.6)
    sx.tex("$6u^5 - 15u^4 + 10u^3$", 358, 226, 13, INK)
    sx.text("scripts", 492, 222, 13, DIM, valign="middle")
