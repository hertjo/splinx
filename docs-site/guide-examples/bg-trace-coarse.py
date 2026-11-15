import math
from splinx import draw as sx

# The block size l of a moving ray-traced view, l = clamp(sqrt(w h c / P), 1, 6), against the cost c of one sample
# of one pixel, for a 1600 x 1000 pixel view. On the CPU a pass should take P = 120 ms; on the GPU the budget is
# four samples in 60 % of a 24 ms frame, P = 3.6 ms per sample (the constants of the renderer's trace module).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, Y0, PW, PH = 80, 220, 470, 180
CMIN, CMAX, LMAX = 0.001, 10.0, 7.0
WH = 1600 * 1000

def P(c, l):
    return (X0 + PW * math.log10(c / CMIN) / math.log10(CMAX / CMIN), Y0 - PH * l / LMAX)

def level(c, pass_us):
    return min(max(math.sqrt(WH * c / pass_us), 1.0), 6.0)

with sx.doc("bg-trace-coarse", 680, 270):
    sx.line(X0, Y0, X0 + PW, Y0, stroke=INK, width=0.9)
    sx.line(X0, Y0, X0, Y0 - PH, stroke=INK, width=0.9)
    for c, lab in ((0.001, "0.001"), (0.01, "0.01"), (0.1, "0.1"), (1, "1"), (10, "10")):
        sx.line(P(c, 0)[0], Y0, P(c, 0)[0], Y0 + 4, stroke=INK, width=0.9)
        sx.text(lab, P(c, 0)[0], Y0 + 18, 13, DIM, anchor="center")
    sx.text("cost of one sample of one pixel, c (microseconds)", X0 + PW / 2, Y0 + 40, 13, DIM, anchor="center")
    for l in (1, 2, 4, 6):
        sx.line(X0 - 4, P(CMIN, l)[1], X0, P(CMIN, l)[1], stroke=INK, width=0.9)
        sx.text(str(l), X0 - 8, P(CMIN, l)[1], 13, DIM, anchor="right", valign="middle")
    sx.text("block side, l (pixels)", X0 - 8, Y0 - PH - 12, 13, DIM, valign="middle")
    cs = [CMIN * (CMAX / CMIN) ** (i / 400) for i in range(401)]
    sx.polyline([P(c, level(c, 0.6 * 24000 / 4)) for c in cs], stroke=ORANGE, width=1.8)
    sx.polyline([P(c, level(c, 120000)) for c in cs], stroke=BLUE, width=1.8)
    sx.text("GPU", *P(0.0035, 3.2), 13, ORANGE, anchor="right", valign="middle")
    sx.text("CPU", *P(0.5, 4.6), 13, BLUE, anchor="right", valign="middle")
    sx.line(*P(1.5, 0), *P(1.5, level(1.5, 120000)), stroke=DIM, width=0.8, dash=[3, 3])
    sx.text("first guess, 1.5", P(1.5, 0)[0] + 6, P(CMIN, 1.0)[1] - 10, 13, DIM, valign="middle")
    sx.text("full resolution", P(CMIN, 0)[0] + 8, P(CMIN, 0.5)[1], 13, DIM, valign="middle")
    sx.text("at most 6", P(3, 0)[0], P(CMIN, 6)[1] - 12, 13, DIM, anchor="center", valign="middle")
