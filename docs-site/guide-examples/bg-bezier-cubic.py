from splinx import draw as sx

# A cubic Bézier segment with its control polygon and convex hull (left), and the four weights of the
# control points as t runs from 0 to 1 (right): non-negative, summing to 1, only P0 at t = 0 and only P3 at t = 1.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
P = [(40, 196), (88, 40), (262, 34), (300, 186)]

def bez(t):
    s = 1 - t
    w = (s ** 3, 3 * s * s * t, 3 * s * t * t, t ** 3)
    return (sum(wi * p[0] for wi, p in zip(w, P)), sum(wi * p[1] for wi, p in zip(w, P)))

with sx.doc("bg-bezier-cubic", 660, 240):
    sx.poly(P, closed=True, fill="#EEF1FB", stroke=None)
    sx.poly(P, stroke=DIM, width=1.0, dash=[3, 2])
    sx.poly([bez(k / 120) for k in range(121)], stroke=BLUE, width=1.6)
    for (x, y), c in zip(P, (INK, ORANGE, ORANGE, INK)):
        sx.dot(x, y, 3.2, col=c)
    sx.tex(r"$\mathbf{P}_0$", 40, 222, 14, INK, anchor="center")
    sx.tex(r"$\mathbf{P}_1$", 76, 30, 14, INK, anchor="center")
    sx.tex(r"$\mathbf{P}_2$", 276, 24, 14, INK, anchor="center")
    sx.tex(r"$\mathbf{P}_3$", 300, 212, 14, INK, anchor="center")
    sx.tex(r"$\mathbf{B}(t)$", 172, 100, 14, BLUE, anchor="center")

    # the Bernstein weights
    x0, y0, w, h = 400, 30, 236, 160
    X = lambda t: x0 + w * t
    Y = lambda v: y0 + h * (1 - v)
    sx.line(x0, Y(0), x0 + w, Y(0), stroke=INK, width=0.9)
    sx.line(x0, Y(0), x0, Y(1.0), stroke=INK, width=0.9)
    sx.line(x0 - 4, Y(1), x0, Y(1), stroke=INK, width=0.9)
    sx.tex("$1$", x0 - 9, Y(1), 13, INK, anchor="right", valign="middle")
    sx.tex("$0$", x0, Y(0) + 18, 13, INK, anchor="center")
    sx.tex("$1$", x0 + w, Y(0) + 18, 13, INK, anchor="center")
    sx.tex("$t$", x0 + w / 2, Y(0) + 18, 13, INK, anchor="center")
    ws = [lambda t: (1 - t) ** 3, lambda t: 3 * (1 - t) ** 2 * t, lambda t: 3 * (1 - t) * t * t, lambda t: t ** 3]
    cols = [INK, ORANGE, ORANGE, INK]
    dashes = [None, None, [4, 2], [4, 2]]
    for f, c, d in zip(ws, cols, dashes):
        sx.poly([(X(k / 100), Y(f(k / 100))) for k in range(101)], stroke=c, width=1.4, dash=d)
    sx.tex(r"$(1-t)^3$", X(0.13), Y(0.80), 13, INK)
    sx.tex(r"$t^3$", X(0.80), Y(0.80), 13, INK, anchor="right")
    sx.tex(r"$3(1-t)^2 t$", X(0.345), Y(0.575), 13, ORANGE, anchor="center")
    sx.tex(r"$3(1-t)t^2$", X(0.675), Y(0.575), 13, ORANGE, anchor="center")
