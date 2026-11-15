from splinx import draw as sx

# The default size of axis numbers against the shorter side s of the canvas, as draw.label_size computes it:
# 6.5 pt times max(1, s / 300). Marked: a journal column, the knee at 300 pt, and two video frames.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def size_on(s):
    return 6.5 * max(1.0, s / 300.0)       # draw.type_scale with a canvas of short side s

with sx.doc("bg-type-scale", 660, 262):
    xs = list(range(0, 1201, 10))
    P = sx.Plot(80, 22, 520, 180, (0, 1200), (0, 29))
    sx.line(P.x0, P.y0 + P.h, P.x0 + P.w, P.y0 + P.h, stroke=INK, width=0.9)
    sx.line(P.x0, P.y0, P.x0, P.y0 + P.h, stroke=INK, width=0.9)
    for v in (6.5, 11.7, 23.4):
        sx.line(P.x0, P.Y(v), P.x0 + P.w, P.Y(v), stroke="#E3E6EE", width=0.6)
    for v in (0, 6.5, 11.7, 23.4):
        sx.tex(f"${v:g}$", P.x0 - 8, P.Y(v), 13, INK, anchor="right", valign="middle")
    for s in (0, 300, 600, 900, 1200):
        sx.tex(f"${s}$", P.X(s), P.y0 + P.h + 18, 13, INK, anchor="center")
    P.line(xs, [size_on(s) for s in xs], col=BLUE, w=1.8)
    for s, name, dx, dy, an in [(240, "journal column", 0, -14, "center"), (540, "960 × 540 video", 10, 16, "left"),
                                (1080, "1920 × 1080", -10, -4, "right")]:
        v = size_on(s)
        sx.dot(float(P.X(s)), float(P.Y(v)), 3.4, col=ORANGE)
        sx.text(name, float(P.X(s)) + dx, float(P.Y(v)) + dy, 13, ORANGE, anchor=an)
    sx.text("shorter side of the canvas (pt)", P.X(600), P.y0 + P.h + 40, 13, DIM, anchor="center")
    sx.text("axis numbers (pt)", P.x0 + 8, P.y0 - 4, 13, DIM, valign="top")
