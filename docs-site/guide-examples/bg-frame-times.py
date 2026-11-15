import math
from splinx import draw as sx
from splinx.anim.export import Anim

# The moments Anim.t(k, n) gives to frames k = 1..n of the scene's time t in [0, 1]. Looping, the last frame stops
# one step short of 1, because t = 1 is frame 1 again; played once, the first and last frames are both ends.
# A quick preview records ceil(n / 3) frames over the same span.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
N = 12
X0, W = 130, 370
loop = Anim("a", 10, 10, scene=lambda t: None, loop=True)
once = Anim("b", 10, 10, scene=lambda t: None, loop=False)
q = max(2, math.ceil(N / 3))
rows = [("looping", loop, N, BLUE), ("played once", once, N, ORANGE), ("quick preview", once, q, INK)]

with sx.doc("bg-frame-times", 680, 200):
    for r, (label, a, n, col) in enumerate(rows):
        y = 34 + 50 * r
        sx.line(X0, y, X0 + W, y, stroke=DIM, width=0.9)
        sx.text(label, X0 - 16, y, 13, INK, anchor="right", valign="middle")
        for k in range(1, n + 1):
            x = X0 + W * a.t(k, n)
            sx.line(x, y - 8, x, y + 8, stroke=col, width=1.6)
        if a.loop:
            sx.line(X0 + W, y - 8, X0 + W, y + 8, stroke=col, width=1.6, dash=[2, 2])
            sx.text("12 frames, then 1 again", X0 + W + 10, y, 13, DIM, valign="middle")
        else:
            sx.text(f"{n} frames", X0 + W + 10, y, 13, DIM, valign="middle")
    yb = 34 + 50 * 2 + 30
    for v in (0, 1):
        sx.tex(f"$t = {v}$", X0 + W * v, yb + 14, 13, INK, anchor="center")
