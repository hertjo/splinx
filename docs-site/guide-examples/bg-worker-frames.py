import numpy as np
from splinx import draw as sx

# Frames shared among 4 workers as the export does (worker i renders frames i+1, i+1+w, i+1+2w, ...), against
# contiguous blocks. The cost of a frame (top) is synthetic: a scene that gets busier half way. Each row is one
# worker's frames laid end to end; the export ends when the last worker does.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SHADES = ["#3B5BDB", "#8EA2EC", "#E8590C", "#F3A77C"]
N, WK = 48, 4
k = np.arange(1, N + 1)
cost = 0.4 + 0.6 / (1 + np.exp(-(k - 28) / 2.5)) + 0.08 * np.sin(k * 1.7) ** 2
ks = list(range(1, N + 1))
inter = [ks[i::WK] for i in range(WK)]
block = [ks[i * N // WK:(i + 1) * N // WK] for i in range(WK)]
X0, BW, UT = 140, 10.5, 22          # page x, bar width per frame, pt per unit of time

with sx.doc("bg-worker-frames", 680, 330):
    for f in ks:
        h = 50 * cost[f - 1]
        sx.rect(X0 + BW * (f - 1), 70 - h, BW - 1.5, h, fill="#C9CCDA", stroke=None)
    sx.line(X0, 70, X0 + BW * N, 70, stroke=INK, width=0.9)
    sx.text("cost per frame", X0 - 12, 50, 16, INK, anchor="right", valign="middle")
    sx.text("frame 1", X0, 88, 16, DIM)
    sx.text(f"frame {N}", X0 + BW * N, 88, 16, DIM, anchor="right")
    for r, (name, plan) in enumerate((("interleaved", inter), ("in blocks", block))):
        y0 = 130 + 100 * r
        sx.text(name, X0 - 12, y0 + 34, 16, INK, anchor="right", valign="middle")
        ends = []
        for i, fs in enumerate(plan):
            y, x = y0 + 17 * i, X0
            for f in fs:
                w = UT * cost[f - 1]
                sx.rect(x, y, w - 0.8, 13, fill=SHADES[i], stroke=None)
                x += w
            ends.append(x)
        end = max(ends)
        sx.line(end, y0 - 6, end, y0 + 72, stroke=INK, width=1.1, dash=[3, 2])
        sx.text("done", end + 6, y0 + 4, 16, INK)
