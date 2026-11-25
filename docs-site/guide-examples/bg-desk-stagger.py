import numpy as np

from splinx import draw as sx

# Left: smoothstep 3x^2 - 2x^3 (blue) and smootherstep 6x^5 - 15x^4 + 10x^3 (ink), solid, with their speeds, dashed,
# on one axis. Both start and stop at speed 0; smootherstep's speed also starts and stops flat (no jolt).
# Right: the relief flowing into the spiral, b = smoothstep((t - 13 - 2.1 q) / 2.2), for points at five places q along
# the curve (sky q = 0 to orange q = 1), against time in seconds and frames. Each point takes 2.2 s; their starts are
# spread over 2.1 s by q, so neighbours on the curve move almost together and the strands stay smooth.
INK, DIM, FAINT, BLUE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB"
QCOL = ["#1EAAF3", "#4F86F0", "#6B67EE", "#A8608F", "#E8590C"]
S3 = lambda x: 3 * x ** 2 - 2 * x ** 3
D3 = lambda x: 6 * x - 6 * x ** 2
S5 = lambda x: 6 * x ** 5 - 15 * x ** 4 + 10 * x ** 3
D5 = lambda x: 30 * x ** 4 - 60 * x ** 3 + 30 * x ** 2

y0, H = 30, 160
with sx.doc("bg-desk-stagger", 800, 250):
    x0, W = 50, 220
    X = lambda x: x0 + W * x
    Y = lambda v: y0 + H * (1 - v / 2.0)
    xs = np.linspace(0, 1, 121)
    sx.poly([(X(x), Y(S3(x))) for x in xs], stroke=BLUE, width=1.6)
    sx.poly([(X(x), Y(S5(x))) for x in xs], stroke=INK, width=1.6)
    sx.poly([(X(x), Y(D3(x))) for x in xs], stroke=BLUE, width=1.2, dash=[4, 3])
    sx.poly([(X(x), Y(D5(x))) for x in xs], stroke=INK, width=1.2, dash=[4, 3])
    sx.line(x0, y0 + H, x0 + W, y0 + H, stroke=INK, width=0.9)
    sx.line(x0, y0, x0, y0 + H, stroke=INK, width=0.9)
    for v in (0, 0.5, 1, 1.5, 2):
        sx.line(x0 - 4, Y(v), x0, Y(v), stroke=INK, width=0.8)
        sx.text(f"{v:g}", x0 - 7, Y(v), 11, DIM, anchor="right", valign="middle")
    for x in (0, 0.5, 1):
        sx.line(X(x), y0 + H, X(x), y0 + H + 4, stroke=INK, width=0.8)
        sx.text(f"{x:g}", X(x), y0 + H + 15, 11, DIM, anchor="center")
    sx.tex(r"$x$", x0 + W + 8, y0 + H, 12, INK, valign="middle")
    sx.text("1.5", X(0.5) + 6, Y(1.5) - 7, 10, BLUE)
    sx.text("1.875", X(0.5) + 6, Y(1.875) - 7, 10, INK)
    # right: the stagger
    x1, W1, T0, T1 = 380, 380, 12.5, 17.5
    TX = lambda t: x1 + W1 * (t - T0) / (T1 - T0)
    YB = lambda v: y0 + H * (1 - v)
    ts = np.linspace(T0, T1, 300)
    for q, c in zip((0, 0.25, 0.5, 0.75, 1.0), QCOL):
        b = S3(np.clip((ts - 13.0 - 2.1 * q) / 2.2, 0, 1))
        sx.poly([(TX(t), YB(v)) for t, v in zip(ts, b)], stroke=c, width=1.6)
        if q in (0, 1):
            sx.tex(rf"$q = {q:g}$", TX(13.0 + 2.1 * q + 1.1) + (8 if q else -8), YB(0.5), 11, c, anchor="left" if q else "right", valign="middle")
    sx.line(x1, y0 + H, x1 + W1, y0 + H, stroke=INK, width=0.9)
    sx.line(x1, y0, x1, y0 + H, stroke=INK, width=0.9)
    for v in (0, 0.5, 1):
        sx.line(x1 - 4, YB(v), x1, YB(v), stroke=INK, width=0.8)
        sx.text(f"{v:g}", x1 - 7, YB(v), 11, DIM, anchor="right", valign="middle")
    sx.tex(r"$b$", x1, y0 - 12, 12, INK, valign="middle")
    for t in range(13, 18):
        sx.line(TX(t), y0 + H, TX(t), y0 + H + 4, stroke=INK, width=0.8)
        sx.text(f"{t} s", TX(t), y0 + H + 15, 11, DIM, anchor="center")
        sx.text(f"{30 * t + 1}", TX(t), y0 + H + 29, 10, DIM, anchor="center")
    sx.text("frame", x1 - 7, y0 + H + 29, 10, DIM, anchor="right")
