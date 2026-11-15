from splinx import draw as sx

# The context meter's estimate for one picture, T = min(max(k^2 W H / 750, 85), 1600) with k = min(1, 2000 / max(W, H)),
# against the picture's long side, for three shapes of picture. The same formula as the panel's meter.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, Y0, PW, PH = 70, 230, 470, 190   # plot origin (bottom left) and size
XMAX, YMAX = 3000.0, 1800.0

def tokens(w, h):
    k = min(1.0, 2000.0 / max(w, h))
    return min(max(k * w * k * h / 750.0, 85.0), 1600.0)

def P(x, y):
    return (X0 + PW * x / XMAX, Y0 - PH * y / YMAX)

with sx.doc("bg-picture-tokens", 660, 280):
    sx.line(X0, Y0, X0 + PW, Y0, stroke=INK, width=0.9)
    sx.line(X0, Y0, X0, Y0 - PH, stroke=INK, width=0.9)
    for x in (0, 1000, 2000, 3000):
        sx.line(*P(x, 0), P(x, 0)[0], Y0 + 4, stroke=INK, width=0.9)
        sx.text(f"{x:,}", P(x, 0)[0], Y0 + 18, 13, DIM, anchor="center")
    sx.text("long side of the picture (pixels)", X0 + PW / 2, Y0 + 40, 13, DIM, anchor="center")
    for y in (0, 500, 1000, 1500):
        sx.line(X0 - 4, P(0, y)[1], X0, P(0, y)[1], stroke=INK, width=0.9)
        sx.text(f"{y:,}", X0 - 8, P(0, y)[1], 13, DIM, anchor="right", valign="middle")
    sx.text("tokens", X0 - 8, Y0 - PH - 14, 13, DIM, anchor="right", valign="middle")
    # the cap, the floor and the 2000 px fit
    sx.line(*P(0, 1600), *P(XMAX, 1600), stroke=DIM, width=0.8, dash=[3, 3])
    sx.line(*P(2000, 0), *P(2000, YMAX), stroke=DIM, width=0.8, dash=[3, 3])
    sx.text("cap 1,600", P(150, 1600)[0], P(0, 1600)[1] - 8, 13, DIM)
    sx.text("scaled to fit 2,000 px", P(2040, 0)[0], P(0, 1760)[1], 13, DIM)
    for aspect, col, lab in ((1.0, BLUE, "square"), (9 / 16, INK, "16 : 9"), (0.25, ORANGE, "4 : 1 banner")):
        pts = [P(w, tokens(w, w * aspect)) for w in range(20, 3001, 10)]
        sx.polyline(pts, stroke=col, width=1.8)
    sx.text("square", *P(870, 1150), 13, BLUE, anchor="right", valign="middle")
    sx.text("16 : 9", *P(1260, 950), 13, INK, valign="middle")
    sx.text("4 : 1 banner", *P(2080, 1250), 13, ORANGE, valign="middle")
