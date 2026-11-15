from splinx import draw as sx

# A custom ease cubic-bezier(0.75, -0.35, 0.25, 1.35). Left: the curve, its two handles, and points at equal steps
# of its parameter s, which are not equal steps of time x. Right: B_x(s) against s, and the engine's Newton steps
# solving B_x(s) = x for x = 0.42, started at s0 = x.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X1, Y1, X2, Y2 = 0.75, -0.35, 0.25, 1.35
coord = lambda t, a, b: 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t ** 3
slope = lambda t, a, b: 3 * a * (1 - t) ** 2 + 6 * (b - a) * t * (1 - t) + 3 * (1 - b) * t * t
U = 140

with sx.doc("bg-bezier-newton", 660, 290):
    # left: the curve in the (x, y) plane
    ox, oy = 70, 225
    P = lambda x, y: (ox + U * x, oy - U * y)
    sx.line(*P(0, -0.42), *P(0, 1.42), stroke=INK, width=0.9)
    sx.line(*P(0, 0), *P(1.08, 0), stroke=INK, width=0.9)
    sx.line(*P(0, 1), *P(1, 1), stroke=DIM, width=0.8, dash=[1, 2])
    sx.line(*P(0, 0), *P(X1, Y1), stroke=DIM, width=0.9, dash=[3, 2])
    sx.line(*P(1, 1), *P(X2, Y2), stroke=DIM, width=0.9, dash=[3, 2])
    sx.poly([P(coord(k / 200, X1, X2), coord(k / 200, Y1, Y2)) for k in range(201)], stroke=BLUE, width=1.6)
    for k in range(11):
        s = k / 10
        sx.dot(*P(coord(s, X1, X2), coord(s, Y1, Y2)), 2.8, col=ORANGE)
        sx.line(P(coord(s, X1, X2), 0)[0], oy - 3, P(coord(s, X1, X2), 0)[0], oy + 3, stroke=ORANGE, width=1)
    for (x, y), lab, dx in (((X1, Y1), "$\\mathbf{P}_1$", 8), ((X2, Y2), "$\\mathbf{P}_2$", -8)):
        sx.dot(*P(x, y), 3.2, col=INK)
        sx.tex(lab, P(x, y)[0] + dx, P(x, y)[1] + 4, 13, INK, anchor="left" if dx > 0 else "right")
    sx.tex("$x$", P(1.08, 0)[0] + 6, oy + 4, 13, INK)
    sx.tex("$y$", ox - 8, P(0, 1.42)[1] + 10, 13, INK, anchor="right")
    sx.text("equal steps of s", P(0.56, 0)[0], oy + 18, 13, ORANGE)

    # right, magnified: B_x(s) near the solution and Newton's steps for x = 0.42, from s0 = x
    ox2, S0, S1, V0, V1, WS, HS = 405, 0.28, 0.45, 0.36, 0.49, 190, 175
    Q = lambda s, v: (ox2 + WS * (s - S0) / (S1 - S0), oy - HS * (v - V0) / (V1 - V0))
    x = 0.42
    sx.line(*Q(S0, V0), *Q(S1, V0), stroke=INK, width=0.9)
    sx.line(*Q(S0, V0), *Q(S0, V1), stroke=INK, width=0.9)
    sx.line(*Q(S0, x), *Q(S1, x), stroke=DIM, width=0.9, dash=[3, 2])
    sx.poly([Q(S0 + (S1 - S0) * k / 200, coord(S0 + (S1 - S0) * k / 200, X1, X2)) for k in range(201)], stroke=BLUE, width=1.6)
    s = x
    pts = [s]
    for _ in range(3):
        s = s - (coord(s, X1, X2) - x) / slope(s, X1, X2)
        pts.append(s)
    for k in range(2):
        a, b = pts[k], pts[k + 1]
        sx.line(*Q(a, x), *Q(a, coord(a, X1, X2)), stroke=ORANGE, width=0.9, dash=[1.5, 1.5])
        sx.line(*Q(a, coord(a, X1, X2)), *Q(b, x), stroke=ORANGE, width=1.3)
        sx.dot(*Q(a, coord(a, X1, X2)), 3, col=ORANGE)
    for k in range(3):
        sx.line(Q(pts[k], V0)[0], oy - 3, Q(pts[k], V0)[0], oy + 3, stroke=INK, width=0.9)
        sx.line(Q(pts[k], V0)[0], oy, Q(pts[k], x)[0], Q(pts[k], x)[1], stroke=DIM, width=0.6, dash=[1, 2])
    sx.tex("$s_0$", Q(pts[0], V0)[0], oy + 20, 13, INK, anchor="center")
    sx.tex("$s_1$", Q(pts[1], V0)[0] - 8, oy + 20, 13, INK, anchor="center")
    sx.tex("$s_2$", Q(pts[2], V0)[0] + 8, oy + 20, 13, INK, anchor="center")
    sx.tex("$s$", Q(S1, V0)[0] + 8, oy + 4, 13, INK)
    sx.tex("$B_x(s)$", ox2 - 8, Q(S0, V1)[1] + 10, 13, INK, anchor="right")
    sx.tex("$x = 0.42$", Q(S1, x)[0] + 6, Q(S1, x)[1] + 4, 13, DIM)
    sx.text("magnified", Q(S0, V1)[0] + 10, Q(S0, V1)[1] + 6, 13, DIM)
